//! Audit rules. Pure functions: no I/O, no database (AGENTS.md §10).
//!
//! CR-001 rules, kept for tests only; replaced by user-built workflows (`docs/history.md` §12).

use std::collections::{BTreeMap, BTreeSet, HashSet};

use serde_json::json;

use crate::finding::{Finding, Severity};
use crate::input::{DailyDocument, DocumentKind, InvoiceInput, LineInput};
use crate::reconcile_profile::{ComparisonPair, ReconcileProfile, ReturnPairing, terms_total};

/// Version of the rule definitions in CR-001.
pub const POLICY_VERSION: &str = "CR-001/1";

/// The versioned keyword list DG06 looks for in product names (AC-DG-001).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SaleKeywords {
    /// `sale_keyword_set.version` the list came from.
    pub version: i64,
    /// Upper-case keywords, already validated.
    pub keywords: Vec<String>,
}

impl Default for SaleKeywords {
    /// Version 1, seeded by migration 0003: `["SALE"]` (CR-001).
    fn default() -> Self {
        Self {
            version: 1,
            keywords: vec!["SALE".to_string()],
        }
    }
}

/// Where a keyword was found in a product name.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SaleMatch {
    /// The configured keyword that matched.
    pub keyword: String,
    /// The text exactly as written in the product name (for evidence).
    pub matched_text: String,
    pub byte_start: usize,
}

fn same_letter(a: char, b: char) -> bool {
    a == b || a.to_lowercase().eq(b.to_lowercase())
}

/// Finds the first configured keyword in `name` as a whole word, ignoring
/// case (business-rules.md DG04 guardrail). A letter or digit right before
/// or after it makes it part of another word: `SALEM`, `WHOLESALE`, `SALES`
/// do not match `SALE`, while `)SALE`, `SALE-OFF` and `(Sale)` do.
#[must_use]
pub fn sale_keyword(name: &str, keywords: &SaleKeywords) -> Option<SaleMatch> {
    keywords.keywords.iter().find_map(|keyword| {
        let wanted: Vec<char> = keyword.chars().collect();
        name.char_indices().find_map(|(start, _)| {
            let mut chars = name[start..].char_indices();
            let mut end = start;
            for &expected in &wanted {
                let (offset, actual) = chars.next()?;
                if !same_letter(actual, expected) {
                    return None;
                }
                end = start + offset + actual.len_utf8();
            }
            let before_ok = name[..start]
                .chars()
                .next_back()
                .is_none_or(|c| !c.is_alphanumeric());
            let after_ok = name[end..]
                .chars()
                .next()
                .is_none_or(|c| !c.is_alphanumeric());
            (before_ok && after_ok).then(|| SaleMatch {
                keyword: keyword.clone(),
                matched_text: name[start..end].to_string(),
                byte_start: start,
            })
        })
    })
}

/// Why a keyword list cannot be saved.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum KeywordError {
    Empty,
    TooMany,
    Blank,
    TooLong(String),
    InvalidCharacter(String),
    Duplicate(String),
}

impl KeywordError {
    /// Stable machine-readable code.
    #[must_use]
    pub fn code(&self) -> &'static str {
        match self {
            Self::Empty => "KEYWORDS_EMPTY",
            Self::TooMany => "KEYWORDS_TOO_MANY",
            Self::Blank => "KEYWORD_BLANK",
            Self::TooLong(_) => "KEYWORD_TOO_LONG",
            Self::InvalidCharacter(_) => "KEYWORD_INVALID_CHARACTER",
            Self::Duplicate(_) => "KEYWORD_DUPLICATE",
        }
    }

    /// Vietnamese explanation for the accountant.
    #[must_use]
    pub fn message(&self) -> String {
        match self {
            Self::Empty => "Cần ít nhất một từ khóa SALE.".to_string(),
            Self::TooMany => format!("Tối đa {MAX_KEYWORDS} từ khóa."),
            Self::Blank => "Có từ khóa để trống.".to_string(),
            Self::TooLong(k) => format!("Từ khóa “{k}” dài quá {MAX_KEYWORD_CHARS} ký tự."),
            Self::InvalidCharacter(k) => {
                format!("Từ khóa “{k}” chỉ được chứa chữ, số, khoảng trắng hoặc dấu gạch ngang.")
            }
            Self::Duplicate(k) => format!("Từ khóa “{k}” bị lặp."),
        }
    }
}

const MAX_KEYWORDS: usize = 30;
const MAX_KEYWORD_CHARS: usize = 40;

/// Validates a keyword list before it becomes a new version (spec §10.2):
/// trims, upper-cases, and rejects empty, too long, duplicate (ignoring
/// case) or unsupported keywords.
///
/// # Errors
///
/// Returns the first [`KeywordError`] found.
pub fn validate_keywords(input: &[String]) -> Result<Vec<String>, KeywordError> {
    if input.is_empty() {
        return Err(KeywordError::Empty);
    }
    if input.len() > MAX_KEYWORDS {
        return Err(KeywordError::TooMany);
    }
    let mut keywords: Vec<String> = Vec::with_capacity(input.len());
    for raw in input {
        let keyword = raw
            .split_whitespace()
            .collect::<Vec<_>>()
            .join(" ")
            .to_uppercase();
        if keyword.is_empty() {
            return Err(KeywordError::Blank);
        }
        if keyword.chars().count() > MAX_KEYWORD_CHARS {
            return Err(KeywordError::TooLong(keyword));
        }
        if !keyword
            .chars()
            .all(|c| c.is_alphanumeric() || c == ' ' || c == '-')
        {
            return Err(KeywordError::InvalidCharacter(keyword));
        }
        if keywords.contains(&keyword) {
            return Err(KeywordError::Duplicate(keyword));
        }
        keywords.push(keyword);
    }
    Ok(keywords)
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
/// - DG06: a line whose product name carries a SALE keyword has a line discount
///   (`Giảm giá` or `Giảm giá %` not zero).
/// - DG01: one invoice has both a line discount and a `Giảm giá hóa đơn`.
#[must_use]
pub fn check_discounts(invoices: &[InvoiceInput], keywords: &SaleKeywords) -> Vec<Finding> {
    let mut findings = Vec::new();

    for invoice in invoices {
        let discounted: Vec<&LineInput> = invoice
            .lines
            .iter()
            .filter(|line| has_line_discount(line))
            .collect();

        for line in &discounted {
            let Some(sale) = sale_keyword(&line.product_name, keywords) else {
                continue;
            };
            findings.push(Finding {
                rule_code: "DG06".to_string(),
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
                    "keyword": sale.keyword,
                    "keyword_set_version": keywords.version,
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
                rule_code: "DG01".to_string(),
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
    reconcile_with(daily, invoices, &ReconcileProfile::default())
}

/// BC01 plus the enabled comparison pairs of `profile` (WF-003). Amounts of a
/// document listed in several payment sections are summed per invoice code
/// before comparing.
#[must_use]
pub fn reconcile_with(
    daily: &[DailyDocument],
    invoices: &[InvoiceInput],
    profile: &ReconcileProfile,
) -> Vec<Finding> {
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
        for pair in profile.pairs.iter().filter(|pair| pair.enabled) {
            if let Some(finding) = compare(document, invoice, pair) {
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
        rule_code: "BC01".to_string(),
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
        rule_code: "BC01".to_string(),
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
    pair: &ComparisonPair,
) -> Option<Finding> {
    let expected = pair.report_total(&document.rows);
    let actual = pair.detail.pick(invoice);
    let label = pair.label.trim();
    let rows = daily_rows(document);
    let (severity, title, message, difference) = match (expected, actual) {
        (Some(expected), Some(actual)) if expected == actual => return None,
        (Some(expected), Some(actual)) => (
            Severity::Error,
            format!("{label} lệch giữa báo cáo cuối ngày và chi tiết hóa đơn"),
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
            format!("{label}: không đủ dữ liệu để đối chiếu"),
            format!(
                "{}: Không đủ dữ liệu. Báo cáo cuối ngày ghi {}, chi tiết hóa đơn ghi {}; ô trống không được coi là 0.",
                invoice.code,
                money(expected),
                money(actual)
            ),
            None,
        ),
    };

    Some(Finding {
        rule_code: pair.code.clone(),
        severity,
        title,
        message,
        invoice_code: Some(invoice.code.clone()),
        daily_rows: rows,
        detail_rows: vec![invoice.source_row],
        product_name: None,
        expected,
        actual,
        difference,
        evidence: json!({
            "policy_version": POLICY_VERSION,
            "field": label,
            "pair": pair,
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

// ---------------------------------------------------------------------------
// RT01 — the end-of-day report pairs each return with a sale
// ---------------------------------------------------------------------------

/// Names compared without case and extra spaces (`  loan   h ` = `Loan H`).
fn same_name(a: Option<&str>, b: Option<&str>) -> bool {
    let norm = |value: &str| {
        value
            .split_whitespace()
            .collect::<Vec<_>>()
            .join(" ")
            .to_lowercase()
    };
    matches!((a, b), (Some(a), Some(b)) if norm(a) == norm(b))
}

/// Seconds between two document times, `None` when either is unknown.
fn seconds_apart(a: Option<&str>, b: Option<&str>) -> Option<i64> {
    let parse = |value: &str| chrono::DateTime::parse_from_rfc3339(value).ok();
    let (a, b) = (parse(a?)?, parse(b?)?);
    Some((a - b).num_seconds().abs())
}

struct Sale<'a> {
    document: &'a DailyDocument,
    amount: Option<i64>,
}

/// RT01 (owner directive 04/12/2026): every return (`CHHD…`, `TH…`) of the
/// end-of-day report needs a sale (`HD…`) of the same customer and staff
/// whose amount cancels it, sale + return = 0. Which columns make up each
/// amount is configurable; built-in is `Tổng tiền hàng` only (shipping in
/// `Thu khác` left out).
///
/// Pairing: among unused sales with the same customer/staff, a sale whose
/// amount cancels the return; several → the closest in time. A sale pairs
/// with one return only. Returns are handled in time order.
///
/// - ERROR: same customer/staff sales exist but none cancels the return
///   (compared with the closest one).
/// - WARNING: no unused sale of the same customer/staff (a return without
///   an exchange, or the sale is on another day): needs review.
/// - INFO: a name or amount is missing, nothing is guessed.
#[must_use]
pub fn check_returns(daily: &[DailyDocument], pairing: &ReturnPairing) -> Vec<Finding> {
    if !pairing.enabled {
        return Vec::new();
    }
    let sales: Vec<Sale<'_>> = daily
        .iter()
        .filter(|document| document.kind == DocumentKind::Invoice)
        .map(|document| Sale {
            document,
            amount: terms_total(&pairing.sale, &document.rows),
        })
        .collect();
    let mut returns: Vec<&DailyDocument> = daily
        .iter()
        .filter(|document| document.kind == DocumentKind::Return)
        .collect();
    returns.sort_by(|a, b| (&a.time, &a.code).cmp(&(&b.time, &b.code)));

    let mut used: HashSet<&str> = HashSet::new();
    let mut findings = Vec::new();
    for ret in returns {
        let missing_name = (pairing.match_customer && ret.customer.is_none())
            || (pairing.match_staff && ret.staff.is_none());
        let amount = terms_total(&pairing.return_terms, &ret.rows);
        let Some(amount) = amount.filter(|_| !missing_name) else {
            findings.push(return_finding(
                ret,
                None,
                Severity::Info,
                "Đơn trả: không đủ dữ liệu để ghép đơn bán",
                format!(
                    "{} (dòng {}): thiếu tên khách hàng, nhân viên hoặc số tiền nên không ghép với đơn bán. \
                     Ô trống không được coi là 0.",
                    ret.code,
                    join(&daily_rows(ret))
                ),
                (None, None),
                pairing,
            ));
            continue;
        };

        let candidates: Vec<&Sale<'_>> = sales
            .iter()
            .filter(|sale| !used.contains(sale.document.code.as_str()))
            .filter(|sale| same_keys(sale.document, ret, pairing))
            .collect();
        if let Some(sale) = closest(
            candidates
                .iter()
                .copied()
                .filter(|sale| sale.amount.is_some_and(|value| value + amount == 0)),
            ret,
        ) {
            used.insert(sale.document.code.as_str());
            continue;
        }

        let who = describe_keys(ret, pairing);
        match closest(candidates.iter().copied(), ret) {
            None => findings.push(return_finding(
                ret,
                None,
                Severity::Warning,
                "Đơn trả không có đơn bán đi kèm",
                format!(
                    "{} (dòng {}) trả {}, nhưng trong báo cáo không còn đơn bán nào {who}. \
                     Cần xem lại: trả hàng không đổi, hay đơn bán ở ngày khác?",
                    ret.code,
                    join(&daily_rows(ret)),
                    money(Some(amount)),
                ),
                (Some(-amount), None),
                pairing,
            )),
            Some(sale) => {
                let difference = sale.amount.map(|value| value + amount);
                findings.push(return_finding(
                    ret,
                    Some(sale.document),
                    Severity::Error,
                    "Đơn trả lệch tiền với đơn bán cùng khách",
                    format!(
                        "{} (dòng {}) trả {}; đơn bán gần nhất {who} là {} (dòng {}) ghi {}. \
                         Cộng lại còn {}, phải bằng 0.",
                        ret.code,
                        join(&daily_rows(ret)),
                        money(Some(amount)),
                        sale.document.code,
                        join(&daily_rows(sale.document)),
                        money(sale.amount),
                        money(difference),
                    ),
                    (Some(-amount), sale.amount),
                    pairing,
                ));
            }
        }
    }
    sort(&mut findings);
    findings
}

/// Same customer and/or staff, as the pairing asks.
fn same_keys(sale: &DailyDocument, ret: &DailyDocument, pairing: &ReturnPairing) -> bool {
    (!pairing.match_customer || same_name(sale.customer.as_deref(), ret.customer.as_deref()))
        && (!pairing.match_staff || same_name(sale.staff.as_deref(), ret.staff.as_deref()))
}

/// The sale closest in time to the return (unknown times last), then by code.
fn closest<'s, 'a>(
    sales: impl Iterator<Item = &'s Sale<'a>>,
    ret: &DailyDocument,
) -> Option<&'s Sale<'a>> {
    sales.min_by_key(|sale| {
        (
            seconds_apart(sale.document.time.as_deref(), ret.time.as_deref()).unwrap_or(i64::MAX),
            sale.document.code.clone(),
        )
    })
}

fn describe_keys(ret: &DailyDocument, pairing: &ReturnPairing) -> String {
    let mut keys = Vec::new();
    if pairing.match_customer {
        keys.push(format!("khách “{}”", ret.customer.as_deref().unwrap_or("")));
    }
    if pairing.match_staff {
        keys.push(format!(
            "nhân viên “{}”",
            ret.staff.as_deref().unwrap_or("")
        ));
    }
    format!("cùng {}", keys.join(", "))
}

fn return_finding(
    ret: &DailyDocument,
    sale: Option<&DailyDocument>,
    severity: Severity,
    title: &str,
    message: String,
    (expected, actual): (Option<i64>, Option<i64>),
    pairing: &ReturnPairing,
) -> Finding {
    let mut rows: Vec<i64> = sale.map(daily_rows).unwrap_or_default();
    rows.extend(daily_rows(ret));
    rows.sort_unstable();
    rows.dedup();
    Finding {
        rule_code: "RT01".to_string(),
        severity,
        title: title.to_string(),
        message,
        invoice_code: Some(ret.code.clone()),
        daily_rows: rows,
        detail_rows: Vec::new(),
        product_name: None,
        expected,
        actual,
        difference: expected
            .zip(actual)
            .map(|(expected, actual)| actual - expected),
        evidence: json!({
            "policy_version": POLICY_VERSION,
            "return_code": ret.code,
            "sale_code": sale.map(|document| document.code.clone()),
            "pairing": pairing,
        }),
    }
}

/// Findings in a stable order: rule, invoice code, rows.
pub fn sort_findings(findings: &mut [Finding]) {
    sort(findings);
}

fn sort(findings: &mut [Finding]) {
    findings.sort_by(|a, b| {
        (
            &a.rule_code,
            &a.invoice_code,
            a.detail_rows.first(),
            a.daily_rows.first(),
        )
            .cmp(&(
                &b.rule_code,
                &b.invoice_code,
                b.detail_rows.first(),
                b.daily_rows.first(),
            ))
    });
}
