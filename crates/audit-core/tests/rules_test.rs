//! CR-001 audit rules (owner directive 04/12/2026).
//!
//! BC01–BC05: end-of-day report vs invoice detail, per invoice code.
//! DG01: an invoice must not have both line and invoice-level discounts.
//! DG06: a product whose name carries `SALE` must not get a line discount.

use audit_core::input::{DailyDocument, DailyRow, DocumentKind, InvoiceInput, LineInput};
use audit_core::rules::{POLICY_VERSION, SaleKeywords, reconcile};
use audit_core::{Finding, Severity};

fn sale_keyword(name: &str) -> Option<audit_core::rules::SaleMatch> {
    audit_core::rules::sale_keyword(name, &SaleKeywords::default())
}

fn check_discounts(invoices: &[InvoiceInput]) -> Vec<Finding> {
    audit_core::rules::check_discounts(invoices, &SaleKeywords::default())
}

// ---------------------------------------------------------------------------
// Builders
// ---------------------------------------------------------------------------

fn line(row: i64, name: &str, unit_discount: i64, percent: &str) -> LineInput {
    LineInput {
        source_row: row,
        product_name: name.to_string(),
        unit_discount: Some(unit_discount),
        discount_percent: Some(percent.to_string()),
    }
}

fn invoice(code: &str, row: i64, gross: i64, discount: i64, lines: Vec<LineInput>) -> InvoiceInput {
    InvoiceInput {
        code: code.to_string(),
        source_row: row,
        status: Some("Hoàn thành".to_string()),
        gross: Some(gross),
        discount: Some(discount),
        other_income: Some(0),
        payable: Some(gross - discount),
        paid: Some(gross - discount),
        debt: Some(0),
        lines,
    }
}

fn daily_row(row: i64, gross: i64, discount: i64, paid: i64) -> DailyRow {
    DailyRow {
        source_row: row,
        gross: Some(gross),
        discount: Some(-discount),
        net_revenue: Some(gross - discount),
        other_income: Some(0),
        vat: Some(0),
        rounding: Some(0),
        return_fee: Some(0),
        paid: Some(paid),
        debt: Some(gross - discount - paid),
    }
}

fn daily(code: &str, rows: Vec<DailyRow>) -> DailyDocument {
    DailyDocument {
        code: code.to_string(),
        kind: DocumentKind::Invoice,
        customer: None,
        staff: None,
        time: None,
        rows,
    }
}

/// A daily document that matches `invoice(code, _, gross, discount, _)`.
fn matching_daily(code: &str, row: i64, gross: i64, discount: i64) -> DailyDocument {
    daily(
        code,
        vec![daily_row(row, gross, discount, gross - discount)],
    )
}

fn by_rule<'a>(findings: &'a [Finding], rule: &str) -> Vec<&'a Finding> {
    findings.iter().filter(|f| f.rule_code == rule).collect()
}

fn plain(code: &str, row: i64) -> InvoiceInput {
    invoice(
        code,
        row,
        100_000,
        0,
        vec![line(row, "Sản phẩm thường", 0, "0")],
    )
}

// ---------------------------------------------------------------------------
// SALE keyword (business-rules.md DG04 guardrail: case-insensitive, boundary-aware)
// ---------------------------------------------------------------------------

#[test]
fn sale_is_found_as_a_whole_word_in_any_case() {
    for name in [
        "DẦU VÀNG EAGLE BRAND 24ML SALE",
        "Ensure bản nội địa 397G (25/5/26 L.7)SALE",
        "sale 50% kem dưỡng",
        "Kem SALE-OFF",
        "Sữa (Sale) 900g",
    ] {
        let found = sale_keyword(name).unwrap_or_else(|| panic!("{name}"));
        assert_eq!(found.matched_text.to_uppercase(), "SALE", "{name}");
        assert_eq!(
            &name[found.byte_start..found.byte_start + 4],
            found.matched_text
        );
    }
}

#[test]
fn sale_inside_another_word_is_not_a_match() {
    for name in [
        "Bánh SALEM",
        "WHOLESALE PACK",
        "KHO HÀNG HIỆU SALES",
        "SALEĐ",
        "ĐSALE",
    ] {
        assert_eq!(sale_keyword(name), None, "{name}");
    }
}

// ---------------------------------------------------------------------------
// DG06 — SALE product with a line discount
// ---------------------------------------------------------------------------

#[test]
fn a_sale_product_with_a_line_discount_is_flagged_with_row_code_and_product() {
    let inv = invoice(
        "HD300381",
        5,
        2_000_000,
        0,
        vec![
            line(5, "NUBEST 10+", 32_950, "5"),
            line(9, "DẦU VÀNG EAGLE BRAND 24ML SALE", 4_950, "5"),
        ],
    );
    let findings = check_discounts(&[inv]);

    let dg06 = by_rule(&findings, "DG06");
    assert_eq!(dg06.len(), 1, "{findings:#?}");
    let f = dg06[0];
    assert_eq!(f.severity, Severity::Error);
    assert_eq!(f.invoice_code.as_deref(), Some("HD300381"));
    assert_eq!(f.detail_rows, vec![9]);
    assert_eq!(
        f.product_name.as_deref(),
        Some("DẦU VÀNG EAGLE BRAND 24ML SALE")
    );
    assert_eq!(f.evidence["matched_text"], "SALE");
    assert_eq!(f.evidence["policy_version"], POLICY_VERSION);
    assert_eq!(f.evidence["unit_discount"], 4_950);
    assert_eq!(f.evidence["discount_percent"], "5");
}

#[test]
fn a_percent_only_discount_on_a_sale_product_is_flagged() {
    let inv = invoice("HD1", 2, 100_000, 0, vec![line(2, "Kem SALE", 0, "10")]);
    assert_eq!(by_rule(&check_discounts(&[inv]), "DG06").len(), 1);
}

#[test]
fn a_sale_product_without_discount_and_a_normal_discounted_product_pass() {
    let inv = invoice(
        "HD1",
        2,
        200_000,
        0,
        vec![
            line(2, "Kem SALE", 0, "0"),
            line(3, "Kem thường", 5_000, "5"),
        ],
    );
    assert_eq!(
        by_rule(&check_discounts(&[inv]), "DG06"),
        [] as [&audit_core::Finding; 0]
    );
}

// ---------------------------------------------------------------------------
// DG01 — line discount and invoice discount on the same bill
// ---------------------------------------------------------------------------

#[test]
fn a_bill_with_both_line_and_invoice_discounts_is_flagged() {
    let inv = invoice(
        "HD300310",
        16,
        612_000,
        30_600,
        vec![
            line(16, "Sản phẩm A", 0, "0"),
            line(17, "Sản phẩm B", 6_000, "5"),
            line(18, "Sản phẩm C", 2_000, "2"),
        ],
    );
    let findings = check_discounts(&[inv]);

    let dg01 = by_rule(&findings, "DG01");
    assert_eq!(dg01.len(), 1, "{findings:#?}");
    let f = dg01[0];
    assert_eq!(f.severity, Severity::Error);
    assert_eq!(f.invoice_code.as_deref(), Some("HD300310"));
    assert_eq!(
        f.detail_rows,
        vec![16, 17, 18],
        "header row then discounted lines"
    );
    assert_eq!(f.evidence["invoice_discount"], 30_600);
    assert_eq!(f.evidence["discounted_lines"].as_array().unwrap().len(), 2);
}

#[test]
fn only_one_kind_of_discount_or_none_is_allowed() {
    let line_only = invoice("HD1", 2, 100_000, 0, vec![line(2, "A", 5_000, "5")]);
    let invoice_only = invoice("HD2", 3, 100_000, 10_000, vec![line(3, "A", 0, "0")]);
    let none = plain("HD3", 4);
    assert_eq!(
        check_discounts(&[line_only, invoice_only, none]),
        [] as [audit_core::Finding; 0]
    );
}

#[test]
fn one_bill_can_break_both_discount_rules() {
    let inv = invoice(
        "HD1",
        2,
        100_000,
        10_000,
        vec![line(2, "Kem SALE", 5_000, "5")],
    );
    let findings = check_discounts(&[inv]);
    assert_eq!(by_rule(&findings, "DG01").len(), 1);
    assert_eq!(by_rule(&findings, "DG06").len(), 1);
}

// ---------------------------------------------------------------------------
// BC01 — the same invoices in both sources
// ---------------------------------------------------------------------------

#[test]
fn matching_sources_produce_no_findings() {
    let invoices = [
        invoice("HD1", 2, 612_000, 30_600, vec![line(2, "A", 0, "0")]),
        plain("HD2", 3),
    ];
    let daily = [
        matching_daily("HD1", 16, 612_000, 30_600),
        matching_daily("HD2", 17, 100_000, 0),
    ];
    let findings = reconcile(&daily, &invoices);
    assert!(findings.is_empty(), "{findings:#?}");
}

#[test]
fn an_invoice_missing_from_the_end_of_day_report_is_flagged() {
    let findings = reconcile(
        &[matching_daily("HD1", 16, 100_000, 0)],
        &[plain("HD1", 2), plain("HD9", 7)],
    );
    let bc01 = by_rule(&findings, "BC01");
    assert_eq!(bc01.len(), 1, "{findings:#?}");
    assert_eq!(bc01[0].severity, Severity::Error);
    assert_eq!(bc01[0].invoice_code.as_deref(), Some("HD9"));
    assert_eq!(bc01[0].detail_rows, vec![7]);
    assert_eq!(bc01[0].daily_rows, [] as [i64; 0]);
}

#[test]
fn an_invoice_missing_from_the_invoice_detail_is_flagged() {
    let daily = [
        matching_daily("HD1", 16, 100_000, 0),
        matching_daily("HD8", 40, 100_000, 0),
    ];
    let findings = reconcile(&daily, &[plain("HD1", 2)]);
    let bc01 = by_rule(&findings, "BC01");
    assert_eq!(bc01.len(), 1, "{findings:#?}");
    assert_eq!(bc01[0].invoice_code.as_deref(), Some("HD8"));
    assert_eq!(bc01[0].daily_rows, vec![40]);
    assert_eq!(bc01[0].detail_rows, [] as [i64; 0]);
}

#[test]
fn returns_in_the_report_are_listed_as_information_not_as_missing_invoices() {
    let ret = DailyDocument {
        code: "CHHD300181".to_string(),
        kind: DocumentKind::Return,
        customer: None,
        staff: None,
        time: None,
        rows: vec![daily_row(300, -240_000, 0, -240_000)],
    };
    let findings = reconcile(&[ret], &[]);
    assert_eq!(findings.len(), 1, "{findings:#?}");
    assert_eq!(findings[0].rule_code, "BC01");
    assert_eq!(findings[0].severity, Severity::Info);
    assert_eq!(findings[0].invoice_code.as_deref(), Some("CHHD300181"));
    assert_eq!(findings[0].daily_rows, vec![300]);
}

// ---------------------------------------------------------------------------
// BC02–BC05 — amounts per invoice
// ---------------------------------------------------------------------------

#[test]
fn a_split_payment_listed_in_two_sections_is_summed_before_comparing() {
    // HD300293 on 3.12.26: TM row has 0 goods and 10 000 paid; Ví row has the
    // 379 000 goods and 369 000 paid.
    let daily = [daily(
        "HD300293",
        vec![
            daily_row(127, 0, 0, 10_000),
            daily_row(288, 379_000, 0, 369_000),
        ],
    )];
    let findings = reconcile(
        &daily,
        &[invoice(
            "HD300293",
            198,
            379_000,
            0,
            vec![line(198, "A", 0, "0")],
        )],
    );
    assert!(findings.is_empty(), "{findings:#?}");
}

#[test]
fn each_amount_mismatch_shows_report_value_recomputed_value_and_difference() {
    let mut inv = invoice("HD1", 2, 612_000, 30_600, vec![line(2, "A", 0, "0")]);
    inv.gross = Some(620_000); // BC02
    inv.discount = Some(20_000); // BC03
    inv.payable = Some(590_000); // BC04
    inv.paid = Some(500_000); // BC05
    let findings = reconcile(&[matching_daily("HD1", 16, 612_000, 30_600)], &[inv]);

    let check = |rule: &str, expected: i64, actual: i64| {
        let found = by_rule(&findings, rule);
        assert_eq!(found.len(), 1, "{rule}: {findings:#?}");
        let f = found[0];
        assert_eq!(f.severity, Severity::Error, "{rule}");
        assert_eq!(f.invoice_code.as_deref(), Some("HD1"), "{rule}");
        assert_eq!(f.daily_rows, vec![16], "{rule}");
        assert_eq!(f.detail_rows, vec![2], "{rule}");
        assert_eq!(f.expected, Some(expected), "{rule}");
        assert_eq!(f.actual, Some(actual), "{rule}");
        assert_eq!(f.difference, Some(actual - expected), "{rule}");
    };
    check("BC02", 612_000, 620_000);
    check("BC03", 30_600, 20_000);
    check("BC04", 581_400, 590_000);
    check("BC05", 581_400, 500_000);
}

#[test]
fn a_missing_value_is_reported_as_insufficient_data_not_as_zero() {
    let mut inv = plain("HD1", 2);
    inv.paid = None;
    let findings = reconcile(&[matching_daily("HD1", 16, 100_000, 0)], &[inv]);
    let bc05 = by_rule(&findings, "BC05");
    assert_eq!(bc05.len(), 1, "{findings:#?}");
    assert_eq!(bc05[0].severity, Severity::Info);
    assert_eq!(bc05[0].actual, None);
    assert!(
        bc05[0].message.contains("Không đủ dữ liệu"),
        "{}",
        bc05[0].message
    );
}

#[test]
fn findings_are_ordered_by_rule_then_invoice_code() {
    let daily = [
        matching_daily("HD2", 17, 100_000, 0),
        matching_daily("HD8", 40, 100_000, 0),
    ];
    let findings = reconcile(&daily, &[plain("HD9", 9), plain("HD2", 3)]);
    let codes: Vec<_> = findings
        .iter()
        .map(|f| f.invoice_code.clone().unwrap())
        .collect();
    assert_eq!(codes, vec!["HD8", "HD9"]);
}
