//! RT01: the end-of-day report checks itself. Every return (`CHHD…`, `TH…`)
//! needs a sale (`HD…`) of the same customer and staff whose amount cancels
//! it: sale (positive) + return (negative) = 0. Owner directive 04/12/2026.

use audit_core::input::{DailyDocument, DailyRow, DocumentKind};
use audit_core::reconcile_profile::{ReportField, ReportTerm, ReturnPairing};
use audit_core::rules::check_returns;
use audit_core::{Finding, Severity};

fn row(source_row: i64, gross: i64, other_income: i64) -> DailyRow {
    DailyRow {
        source_row,
        gross: Some(gross),
        discount: Some(0),
        net_revenue: Some(gross),
        other_income: Some(other_income),
        vat: Some(0),
        rounding: Some(0),
        return_fee: Some(0),
        paid: Some(0),
        debt: Some(gross + other_income),
    }
}

fn doc(code: &str, customer: &str, staff: &str, time: &str, rows: Vec<DailyRow>) -> DailyDocument {
    DailyDocument {
        code: code.to_string(),
        kind: if code.starts_with("HD") {
            DocumentKind::Invoice
        } else {
            DocumentKind::Return
        },
        customer: Some(customer.to_string()),
        staff: Some(staff.to_string()),
        time: Some(format!("2026-12-03T{time}:00.000+07:00")),
        rows,
    }
}

/// HD300227 / CHHD299974 on 3.12.26: an exchange with 25 000 shipping.
fn exchange() -> Vec<DailyDocument> {
    vec![
        doc(
            "HD300227",
            "Loan H",
            "ONLINE (Đức)",
            "11:57",
            vec![row(28, 367_000, 25_000)],
        ),
        doc(
            "CHHD299974",
            "Loan H",
            "ONLINE (Đức)",
            "11:54",
            vec![row(330, -367_000, 0)],
        ),
    ]
}

fn rt01(findings: &[Finding]) -> Vec<&Finding> {
    findings.iter().filter(|f| f.rule_code == "RT01").collect()
}

fn term(field: ReportField) -> ReportTerm {
    ReportTerm {
        field,
        negate: false,
    }
}

#[test]
fn an_exchange_whose_goods_totals_cancel_passes() {
    let findings = check_returns(&exchange(), &ReturnPairing::default());
    assert!(findings.is_empty(), "{findings:#?}");
}

#[test]
fn shipping_on_the_sale_is_ignored_unless_the_user_adds_it() {
    let mut pairing = ReturnPairing::default();
    pairing.sale.push(term(ReportField::OtherIncome));
    let findings = check_returns(&exchange(), &pairing);
    let found = rt01(&findings);
    assert_eq!(found.len(), 1, "{findings:#?}");
    let f = found[0];
    assert_eq!(f.severity, Severity::Error);
    assert_eq!(f.invoice_code.as_deref(), Some("CHHD299974"));
    assert_eq!(f.expected, Some(367_000), "the sale should carry 367 000");
    assert_eq!(f.actual, Some(392_000));
    assert_eq!(f.difference, Some(25_000));
    assert_eq!(f.daily_rows, vec![28, 330]);
    assert!(f.message.contains("HD300227"), "{}", f.message);
}

#[test]
fn among_several_sales_the_one_with_the_matching_amount_is_chosen() {
    let docs = vec![
        doc("HD1", "An", "NV", "11:55", vec![row(10, 100_000, 0)]),
        doc("HD2", "An", "NV", "15:00", vec![row(11, 200_000, 0)]),
        doc("CHHD9", "An", "NV", "11:50", vec![row(90, -200_000, 0)]),
    ];
    let findings = check_returns(&docs, &ReturnPairing::default());
    assert!(
        findings.is_empty(),
        "HD2 matches even though HD1 is closer: {findings:#?}"
    );
}

#[test]
fn with_several_matching_sales_the_closest_in_time_is_taken_and_used_once() {
    let docs = vec![
        doc("HD1", "An", "NV", "09:00", vec![row(10, 150_000, 0)]),
        doc("HD2", "An", "NV", "12:05", vec![row(11, 150_000, 0)]),
        doc("CHHD8", "An", "NV", "12:00", vec![row(80, -150_000, 0)]),
        doc("CHHD9", "An", "NV", "12:01", vec![row(90, -150_000, 0)]),
    ];
    let findings = check_returns(&docs, &ReturnPairing::default());
    assert!(
        findings.is_empty(),
        "each return takes its own sale: {findings:#?}"
    );

    let mut three = docs.clone();
    three.push(doc(
        "CHHD7",
        "An",
        "NV",
        "12:02",
        vec![row(70, -150_000, 0)],
    ));
    let findings = check_returns(&three, &ReturnPairing::default());
    let found = rt01(&findings);
    assert_eq!(
        found.len(),
        1,
        "a sale pairs with one return only: {findings:#?}"
    );
    assert_eq!(found[0].severity, Severity::Warning);
}

#[test]
fn a_return_without_a_sale_of_the_same_customer_and_staff_needs_review() {
    let docs = vec![
        doc("HD1", "An", "NV khác", "12:00", vec![row(10, 100_000, 0)]),
        doc("TH9", "An", "NV", "12:01", vec![row(90, -100_000, 0)]),
    ];
    let findings = check_returns(&docs, &ReturnPairing::default());
    let found = rt01(&findings);
    assert_eq!(found.len(), 1, "{findings:#?}");
    assert_eq!(found[0].severity, Severity::Warning);
    assert_eq!(found[0].invoice_code.as_deref(), Some("TH9"));

    let pairing = ReturnPairing {
        match_staff: false,
        ..ReturnPairing::default()
    };
    assert!(
        check_returns(&docs, &pairing).is_empty(),
        "staff not required"
    );
}

#[test]
fn names_match_ignoring_case_and_extra_spaces() {
    let docs = vec![
        doc(
            "HD1",
            "  loan   h ",
            "online (đức)",
            "12:00",
            vec![row(10, 100_000, 0)],
        ),
        doc(
            "CHHD9",
            "Loan H",
            "ONLINE (Đức)",
            "12:01",
            vec![row(90, -100_000, 0)],
        ),
    ];
    assert_eq!(
        check_returns(&docs, &ReturnPairing::default()),
        [] as [audit_core::Finding; 0]
    );
}

#[test]
fn missing_names_or_amounts_are_not_guessed() {
    let mut ret = doc("CHHD9", "An", "NV", "12:01", vec![row(90, -100_000, 0)]);
    ret.customer = None;
    let findings = check_returns(&[ret], &ReturnPairing::default());
    assert_eq!(rt01(&findings)[0].severity, Severity::Info);

    let mut ret = doc("CHHD9", "An", "NV", "12:01", vec![row(90, -100_000, 0)]);
    ret.rows[0].gross = None;
    let findings = check_returns(&[ret], &ReturnPairing::default());
    assert_eq!(rt01(&findings)[0].severity, Severity::Info);
}

#[test]
fn the_check_can_be_switched_off() {
    let docs = vec![doc(
        "CHHD9",
        "An",
        "NV",
        "12:01",
        vec![row(90, -100_000, 0)],
    )];
    let pairing = ReturnPairing {
        enabled: false,
        ..ReturnPairing::default()
    };
    assert_eq!(
        check_returns(&docs, &pairing),
        [] as [audit_core::Finding; 0]
    );
}

#[test]
fn an_invalid_pairing_is_refused() {
    let pairing = ReturnPairing {
        sale: Vec::new(),
        match_customer: false,
        match_staff: false,
        ..ReturnPairing::default()
    };
    let codes: Vec<&str> = pairing
        .validate()
        .unwrap_err()
        .iter()
        .map(|e| e.code)
        .collect();
    assert!(codes.contains(&"PAIRING_TERMS_EMPTY"), "{codes:?}");
    assert!(codes.contains(&"PAIRING_NO_MATCH_KEY"), "{codes:?}");
}
