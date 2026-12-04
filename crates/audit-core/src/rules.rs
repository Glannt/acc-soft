//! Audit rules. Pure functions: no I/O, no database (AGENTS.md §10).
//!
//! Definitions and approval: `docs/change-requests/CR-001-owner-directed-audit-rules.md`.

use std::collections::{BTreeMap, BTreeSet};

use serde_json::json;

use crate::finding::{Finding, Severity};
use crate::input::{DailyDocument, DocumentKind, InvoiceInput, LineInput};

/// Version of the rule definitions in CR-001.
pub const POLICY_VERSION: &str = "CR-001/1";

/// The keyword DG06 looks for in product names.
pub const SALE_KEYWORD: &str = "SALE";

/// Where `SALE` was found in a product name.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SaleMatch {
    /// The text exactly as written in the product name (for evidence).
    pub matched_text: String,
    pub byte_start: usize,
}

/// Finds `SALE` as a whole word, ignoring case (business-rules.md DG04
/// guardrail). Letters or digits right before or after it make it part of
/// another word, so `SALEM`, `WHOLESALE` and `SALES` do not match, while
/// `)SALE`, `SALE-OFF` and `(Sale)` do.
#[must_use]
pub fn sale_keyword(name: &str) -> Option<SaleMatch> {
    let keyword_len = SALE_KEYWORD.len();
    name.char_indices().find_map(|(start, _)| {
        let candidate = name.get(start..start + keyword_len)?;
        if !candidate.eq_ignore_ascii_case(SALE_KEYWORD) {
            return None;
        }
        let before_ok = name[..start]
            .chars()
            .next_back()
            .is_none_or(|c| !c.is_alphanumeric());
        let after_ok = name[start + keyword_len..]
            .chars()
            .next()
            .is_none_or(|c| !c.is_alphanumeric());
        (before_ok && after_ok).then(|| SaleMatch {
            matched_text: candidate.to_string(),
            byte_start: start,
        })
    })
}

// ---------------------------------------------------------------------------
// DG01, DG06 — discounts
// ---------------------------------------------------------------------------

fn has_line_discount(line: &LineInput) -> bool {
    let unit = line.unit_discount.is_some_and(|amount| amount != 0);
    let percent = line
        .discount_percent
        .as_deref()
        .is_some_and(|text| text.trim().parse::<f64>().is_ok_and(|value| value != 0.0));
    unit || percent
}

/// DG01 and DG06 on the invoice detail.
///
/// - DG06: a line whose product name carries `SALE` has a line discount
///   (`Giảm giá` or `Giảm giá %` not zero).
/// - DG01: one invoice has both a line discount and a `Giảm giá hóa đơn`.
#[must_use]
pub fn check_discounts(invoices: &[InvoiceInput]) -> Vec<Finding> {
    let mut findings = Vec::new();

    for invoice in invoices {
        let discounted: Vec<&LineInput> = invoice
            .lines
            .iter()
            .filter(|line| has_line_discount(line))
            .collect();

        for line in &discounted {
            let Some(sale) = sale_keyword(&line.product_name) else {
                continue;
            };
            findings.push(Finding {
                rule_code: "DG06",
                severity: Severity::Error,
                title: "Sản phẩm SALE vẫn được giảm giá dòng".to_string(),
                message: format!(
                    "Hóa đơn {} dòng {}: sản phẩm “{}” có chữ “{}” nhưng vẫn giảm {} (Giảm giá %: {}). \
                     Sản phẩm SALE không được giảm giá thêm.",
                    invoice.code,
                    line.source_row,
                    line.product_name,
                    sale.matched_text,
                    money(line.unit_discount),
                    line.discount_percent.as_deref().unwrap_or("—")
                ),
                invoice_code: Some(invoice.code.clone()),
                daily_rows: Vec::new(),
                detail_rows: vec![line.source_row],
                product_name: Some(line.product_name.clone()),
                expected: None,
                actual: None,
                difference: None,
                evidence: json!({
                    "policy_version": POLICY_VERSION,
                    "keyword": SALE_KEYWORD,
                    "matched_text": sale.matched_text,
                    "match_policy": "case-insensitive, whole word (letters/digits around it break the match)",
                    "unit_discount": line.unit_discount,
                    "discount_percent": line.discount_percent,
                }),
            });
        }

        let invoice_discount = invoice.discount.filter(|amount| *amount != 0);
        if let (Some(header_discount), false) = (invoice_discount, discounted.is_empty()) {
            let mut rows = vec![invoice.source_row];
            rows.extend(discounted.iter().map(|line| line.source_row));
            rows.dedup();
            findings.push(Finding {
                rule_code: "DG01",
                severity: Severity::Error,
                title: "Bill vừa giảm giá dòng vừa giảm giá hóa đơn".to_string(),
                message: format!(
                    "Hóa đơn {} có {} dòng giảm giá sản phẩm và đồng thời giảm {} ở tổng hóa đơn. \
                     Mỗi bill chỉ được giảm ở một nơi.",
                    invoice.code,
                    discounted.len(),
                    money(Some(header_discount))
                ),
                invoice_code: Some(invoice.code.clone()),
                daily_rows: Vec::new(),
                detail_rows: rows,
                product_name: None,
                expected: None,
                actual: None,
                difference: None,
                evidence: json!({
                    "policy_version": POLICY_VERSION,
                    "invoice_discount": header_discount,
                    "discounted_lines": discounted.iter().map(|line| json!({
                        "row": line.source_row,
                        "product_name": line.product_name,
                        "unit_discount": line.unit_discount,
                        "discount_percent": line.discount_percent,
                    })).collect::<Vec<_>>(),
                }),
            });
        }
    }

    sort(&mut findings);
    findings
}

// ---------------------------------------------------------------------------
// BC01–BC05 — end-of-day report vs invoice detail
// ---------------------------------------------------------------------------

/// Sum of one amount over every row of a document, or `None` when no row
/// carries it. A document paid by several methods is listed once per payment
/// section, so amounts are summed per invoice code before comparing.
fn sum(
    document: &DailyDocument,
    pick: impl Fn(&crate::input::DailyRow) -> Option<i64>,
) -> Option<i64> {
    document
        .rows
        .iter()
        .filter_map(pick)
        .fold(None, |total, amount| Some(total.unwrap_or(0) + amount))
}

struct Comparison {
    rule: &'static str,
    label: &'static str,
    /// From the end-of-day report.
    expected: Option<i64>,
    /// From the invoice detail.
    actual: Option<i64>,
}

/// BC01–BC05: matches the end-of-day report with the invoice detail by
/// invoice code.
///
/// - BC01: an invoice code present in only one source. Returns (`CHHD…`,
///   `TH…`) are not part of the invoice-detail export and are listed as
///   information only.
/// - BC02 `Tổng tiền hàng`, BC03 `Giảm giá` (the report prints it negative),
///   BC04 payable (`Doanh thu + Thu khác` vs `Khách cần trả`), BC05 `Thực thu`
///   vs `Khách đã trả`. A side without a value gives an INFO "Không đủ dữ
///   liệu" finding instead of being treated as zero.
#[must_use]
pub fn reconcile(daily: &[DailyDocument], invoices: &[InvoiceInput]) -> Vec<Finding> {
    let mut findings = Vec::new();
    let reported: BTreeMap<&str, &DailyDocument> = daily
        .iter()
        .map(|document| (document.code.as_str(), document))
        .collect();
    let detailed: BTreeMap<&str, &InvoiceInput> = invoices
        .iter()
        .map(|invoice| (invoice.code.as_str(), invoice))
        .collect();

    for document in daily {
        if !detailed.contains_key(document.code.as_str()) {
            findings.push(missing_in_detail(document));
        }
    }

    for invoice in invoices {
        let Some(document) = reported.get(invoice.code.as_str()) else {
            findings.push(missing_in_report(invoice));
            continue;
        };

        let net = sum(document, |row| row.net_revenue);
        let other = sum(document, |row| row.other_income);
        let comparisons = [
            Comparison {
                rule: "BC02",
                label: "Tổng tiền hàng",
                expected: sum(document, |row| row.gross),
                actual: invoice.gross,
            },
            Comparison {
                rule: "BC03",
                label: "Giảm giá hóa đơn",
                expected: sum(document, |row| row.discount).map(|amount| -amount),
                actual: invoice.discount,
            },
            Comparison {
                rule: "BC04",
                label: "Khách cần trả (Doanh thu + Thu khác)",
                expected: net.zip(other).map(|(net, other)| net + other),
                actual: invoice.payable,
            },
            Comparison {
                rule: "BC05",
                label: "Thực thu / Khách đã trả",
                expected: sum(document, |row| row.paid),
                actual: invoice.paid,
            },
        ];

        for comparison in comparisons {
            if let Some(finding) = compare(document, invoice, &comparison) {
                findings.push(finding);
            }
        }
    }

    sort(&mut findings);
    findings
}

/// BC01: a document of the end-of-day report without an invoice-detail match.
fn missing_in_detail(document: &DailyDocument) -> Finding {
    let rows = daily_rows(document);
    let (severity, title, message) = match document.kind {
        DocumentKind::Return => (
            Severity::Info,
            "Chứng từ trả hàng chỉ có trong báo cáo cuối ngày",
            format!(
                "{} (dòng {}) là chứng từ trả hàng; tệp chi tiết hóa đơn không chứa trả hàng nên không đối chiếu.",
                document.code,
                join(&rows)
            ),
        ),
        DocumentKind::Invoice => (
            Severity::Error,
            "Hóa đơn có trong báo cáo cuối ngày nhưng thiếu trong chi tiết hóa đơn",
            format!(
                "{} có ở báo cáo cuối ngày (dòng {}) nhưng không có trong tệp chi tiết hóa đơn.",
                document.code,
                join(&rows)
            ),
        ),
    };
    Finding {
        rule_code: "BC01",
        severity,
        title: title.to_string(),
        message,
        invoice_code: Some(document.code.clone()),
        daily_rows: rows,
        detail_rows: Vec::new(),
        product_name: None,
        expected: None,
        actual: None,
        difference: None,
        evidence: json!({ "policy_version": POLICY_VERSION, "source": "end_of_day_report" }),
    }
}

/// BC01: an invoice of the detail export missing from the end-of-day report.
fn missing_in_report(invoice: &InvoiceInput) -> Finding {
    Finding {
        rule_code: "BC01",
        severity: Severity::Error,
        title: "Hóa đơn có trong chi tiết hóa đơn nhưng thiếu trong báo cáo cuối ngày".to_string(),
        message: format!(
            "{} có trong tệp chi tiết hóa đơn (dòng {}) nhưng không có ở báo cáo cuối ngày.",
            invoice.code, invoice.source_row
        ),
        invoice_code: Some(invoice.code.clone()),
        daily_rows: Vec::new(),
        detail_rows: vec![invoice.source_row],
        product_name: None,
        expected: None,
        actual: None,
        difference: None,
        evidence: json!({ "policy_version": POLICY_VERSION, "source": "invoice_detail" }),
    }
}

fn compare(
    document: &DailyDocument,
    invoice: &InvoiceInput,
    comparison: &Comparison,
) -> Option<Finding> {
    let rows = daily_rows(document);
    let (severity, title, message, difference) = match (comparison.expected, comparison.actual) {
        (Some(expected), Some(actual)) if expected == actual => return None,
        (Some(expected), Some(actual)) => (
            Severity::Error,
            format!(
                "{} lệch giữa báo cáo cuối ngày và chi tiết hóa đơn",
                comparison.label
            ),
            format!(
                "{}: báo cáo cuối ngày (dòng {}) ghi {}, chi tiết hóa đơn (dòng {}) ghi {}, chênh lệch {}.",
                invoice.code,
                join(&rows),
                money(Some(expected)),
                invoice.source_row,
                money(Some(actual)),
                money(Some(actual - expected))
            ),
            Some(actual - expected),
        ),
        _ => (
            Severity::Info,
            format!("{}: không đủ dữ liệu để đối chiếu", comparison.label),
            format!(
                "{}: Không đủ dữ liệu. Báo cáo cuối ngày ghi {}, chi tiết hóa đơn ghi {}; ô trống không được coi là 0.",
                invoice.code,
                money(comparison.expected),
                money(comparison.actual)
            ),
            None,
        ),
    };

    Some(Finding {
        rule_code: comparison.rule,
        severity,
        title,
        message,
        invoice_code: Some(invoice.code.clone()),
        daily_rows: rows,
        detail_rows: vec![invoice.source_row],
        product_name: None,
        expected: comparison.expected,
        actual: comparison.actual,
        difference,
        evidence: json!({
            "policy_version": POLICY_VERSION,
            "field": comparison.label,
            "invoice_status": invoice.status,
        }),
    })
}

fn daily_rows(document: &DailyDocument) -> Vec<i64> {
    let rows: BTreeSet<i64> = document.rows.iter().map(|row| row.source_row).collect();
    rows.into_iter().collect()
}

fn join(rows: &[i64]) -> String {
    rows.iter()
        .map(i64::to_string)
        .collect::<Vec<_>>()
        .join(", ")
}

/// `1.234.567 ₫`, or `trống` for a missing value.
fn money(amount: Option<i64>) -> String {
    let Some(amount) = amount else {
        return "trống".to_string();
    };
    let digits = amount.unsigned_abs().to_string();
    let mut grouped = String::new();
    for (index, digit) in digits.chars().enumerate() {
        if index > 0 && (digits.len() - index) % 3 == 0 {
            grouped.push('.');
        }
        grouped.push(digit);
    }
    let sign = if amount < 0 { "-" } else { "" };
    format!("{sign}{grouped} ₫")
}

fn sort(findings: &mut [Finding]) {
    findings.sort_by(|a, b| {
        (
            a.rule_code,
            &a.invoice_code,
            a.detail_rows.first(),
            a.daily_rows.first(),
        )
            .cmp(&(
                b.rule_code,
                &b.invoice_code,
                b.detail_rows.first(),
                b.daily_rows.first(),
            ))
    });
}
