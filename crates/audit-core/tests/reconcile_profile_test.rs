//! WF-003: the user decides which end-of-day field is compared with which
//! invoice-detail field. The built-in profile is exactly CR-001 BC02–BC05.

use audit_core::input::{DailyDocument, DailyRow, DocumentKind, InvoiceInput};
use audit_core::reconcile_profile::{
    ComparisonPair, DetailField, ReconcileProfile, ReportField, ReportTerm,
};
use audit_core::rules::{reconcile, reconcile_with};
use audit_core::{Finding, Severity};

/// (code, report terms with their sign, detail field)
type PairSummary<'a> = (&'a str, Vec<(ReportField, bool)>, DetailField);

fn document(code: &str, row: DailyRow) -> DailyDocument {
    DailyDocument {
        code: code.to_string(),
        kind: DocumentKind::Invoice,
        customer: None,
        staff: None,
        time: None,
        rows: vec![row],
    }
}

/// HD300227 on 3.12.26: 367 000 goods, 25 000 shipping, all on debt.
fn report_row() -> DailyRow {
    DailyRow {
        source_row: 28,
        gross: Some(367_000),
        discount: Some(0),
        net_revenue: Some(367_000),
        other_income: Some(25_000),
        vat: Some(0),
        rounding: Some(0),
        return_fee: Some(0),
        paid: Some(0),
        debt: Some(392_000),
    }
}

fn detail() -> InvoiceInput {
    InvoiceInput {
        code: "HD300227".to_string(),
        source_row: 40,
        status: Some("Hoàn thành".to_string()),
        gross: Some(367_000),
        discount: Some(0),
        other_income: Some(25_000),
        payable: Some(392_000),
        paid: Some(0),
        debt: Some(392_000),
        lines: Vec::new(),
    }
}

fn codes(findings: &[Finding]) -> Vec<&str> {
    findings.iter().map(|f| f.rule_code.as_str()).collect()
}

fn term(field: ReportField) -> ReportTerm {
    ReportTerm {
        field,
        negate: false,
    }
}

fn error_codes(profile: &ReconcileProfile) -> Vec<&'static str> {
    profile
        .validate()
        .unwrap_err()
        .iter()
        .map(|error| error.code)
        .collect()
}

#[test]
fn the_builtin_profile_is_bc02_to_bc05() {
    let profile = ReconcileProfile::default();
    let summary: Vec<PairSummary<'_>> = profile
        .pairs
        .iter()
        .map(|pair| {
            (
                pair.code.as_str(),
                pair.report.iter().map(|t| (t.field, t.negate)).collect(),
                pair.detail,
            )
        })
        .collect();
    assert_eq!(
        summary,
        vec![
            (
                "BC02",
                vec![(ReportField::Gross, false)],
                DetailField::Gross
            ),
            (
                "BC03",
                vec![(ReportField::Discount, true)],
                DetailField::Discount
            ),
            (
                "BC04",
                vec![
                    (ReportField::NetRevenue, false),
                    (ReportField::OtherIncome, false)
                ],
                DetailField::Payable
            ),
            ("BC05", vec![(ReportField::Paid, false)], DetailField::Paid),
        ]
    );
    assert!(profile.pairs.iter().all(|pair| pair.enabled));
    assert!(profile.validate().is_ok());
}

#[test]
fn the_builtin_profile_gives_the_same_findings_as_before() {
    let mut inv = detail();
    inv.gross = Some(370_000);
    inv.paid = Some(1_000);
    let daily = [document("HD300227", report_row())];
    let invoices = [inv];

    assert_eq!(
        reconcile_with(&daily, &invoices, &ReconcileProfile::default()),
        reconcile(&daily, &invoices)
    );
}

#[test]
fn a_disabled_pair_is_not_checked() {
    let mut inv = detail();
    inv.discount = Some(5_000);
    let mut profile = ReconcileProfile::default();
    profile.pairs[1].enabled = false; // BC03

    let findings = reconcile_with(&[document("HD300227", report_row())], &[inv], &profile);
    assert!(findings.is_empty(), "{findings:#?}");
}

#[test]
fn a_pair_added_by_the_user_is_checked_under_its_own_code() {
    let mut profile = ReconcileProfile::default();
    profile.pairs.push(ComparisonPair {
        code: "NO01".to_string(),
        label: "Ghi nợ".to_string(),
        enabled: true,
        report: vec![term(ReportField::Debt)],
        detail: DetailField::Debt,
    });
    let mut inv = detail();
    inv.debt = Some(367_000);

    let findings = reconcile_with(&[document("HD300227", report_row())], &[inv], &profile);
    assert_eq!(codes(&findings), ["NO01"], "{findings:#?}");
    let finding = &findings[0];
    assert_eq!(finding.severity, Severity::Error);
    assert_eq!(finding.expected, Some(392_000));
    assert_eq!(finding.actual, Some(367_000));
    assert_eq!(finding.difference, Some(-25_000));
    assert!(finding.title.starts_with("Ghi nợ"), "{}", finding.title);
    assert_eq!(finding.evidence["pair"]["detail"], "debt");
    assert_eq!(finding.evidence["pair"]["report"][0]["field"], "debt");
}

#[test]
fn changing_the_report_side_of_a_pair_changes_what_is_compared() {
    // Compare payable with revenue only (shipping left out): HD300227 then
    // differs by the 25 000 shipping fee.
    let mut profile = ReconcileProfile::default();
    profile.pairs[2].report = vec![term(ReportField::NetRevenue)];

    let findings = reconcile_with(&[document("HD300227", report_row())], &[detail()], &profile);
    assert_eq!(codes(&findings), ["BC04"], "{findings:#?}");
    assert_eq!(findings[0].difference, Some(25_000));
}

#[test]
fn a_missing_value_on_either_side_is_not_treated_as_zero() {
    let mut profile = ReconcileProfile::default();
    profile.pairs.push(ComparisonPair {
        code: "VAT1".to_string(),
        label: "VAT".to_string(),
        enabled: true,
        report: vec![term(ReportField::Vat)],
        detail: DetailField::Debt,
    });
    let mut row = report_row();
    row.vat = None;

    let findings = reconcile_with(&[document("HD300227", row)], &[detail()], &profile);
    assert_eq!(codes(&findings), ["VAT1"]);
    assert_eq!(findings[0].severity, Severity::Info);
}

#[test]
fn an_invalid_profile_is_refused_with_every_reason() {
    let mut profile = ReconcileProfile::default();
    profile.pairs[1].code = "BC02".to_string();
    profile.pairs[2].code = "bc 4".to_string();
    profile.pairs[3].code = "DG06".to_string();
    profile.pairs[0].label = "   ".to_string();
    profile.pairs.push(ComparisonPair {
        code: "X1".to_string(),
        label: "Trống".to_string(),
        enabled: true,
        report: Vec::new(),
        detail: DetailField::Paid,
    });
    profile.pairs.push(ComparisonPair {
        code: "X2".to_string(),
        label: "Lặp".to_string(),
        enabled: true,
        report: vec![term(ReportField::Paid), term(ReportField::Paid)],
        detail: DetailField::Paid,
    });

    let codes = error_codes(&profile);
    for expected in [
        "PAIR_CODE_DUPLICATE",
        "PAIR_CODE_INVALID",
        "PAIR_CODE_RESERVED",
        "PAIR_LABEL_BLANK",
        "PAIR_TERMS_EMPTY",
        "PAIR_TERM_DUPLICATE",
    ] {
        assert!(codes.contains(&expected), "{expected} in {codes:?}");
    }
}

#[test]
fn a_profile_has_a_bounded_number_of_pairs() {
    let mut profile = ReconcileProfile::default();
    for n in 0..20 {
        profile.pairs.push(ComparisonPair {
            code: format!("U{n:02}"),
            label: format!("Cặp {n}"),
            enabled: true,
            report: vec![term(ReportField::Paid)],
            detail: DetailField::Paid,
        });
    }
    assert!(error_codes(&profile).contains(&"PAIRS_TOO_MANY"));
}

#[test]
fn the_profile_survives_a_json_round_trip() {
    let profile = ReconcileProfile::default();
    let json = serde_json::to_value(&profile).unwrap();
    assert_eq!(json["pairs"][1]["report"][0]["negate"], true);
    assert_eq!(
        serde_json::from_value::<ReconcileProfile>(json).unwrap(),
        profile
    );
}

#[test]
fn field_keys_match_the_stored_json() {
    for field in ReportField::ALL {
        assert_eq!(serde_json::to_value(field).unwrap(), field.as_str());
    }
    for field in DetailField::ALL {
        assert_eq!(serde_json::to_value(field).unwrap(), field.as_str());
    }
}
