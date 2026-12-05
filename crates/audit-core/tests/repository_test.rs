//! Running the CR-001 audit for one business day from the ledger.

mod common;

use std::path::Path;

use audit_core::Severity;
use audit_core::repository::{AuditError, business_days, run_audit};
use common::{DetailLine, ReportRow, database, detail_workbook, report_workbook};
use import_engine::persist::{import_daily_summary, import_invoice_detail};

const DAY: &str = "2026-12-03";

/// (rule, invoice code, report rows, detail rows)
type Located<'a> = (&'a str, Option<&'a str>, Vec<i64>, Vec<i64>);

fn line<'a>(
    code: &'a str,
    product: &'a str,
    unit_discount: f64,
    invoice_discount: f64,
) -> DetailLine<'a> {
    DetailLine {
        code,
        product,
        unit_price: 100_000.0,
        unit_discount,
        discount_percent: if unit_discount == 0.0 { 0.0 } else { 5.0 },
        quantity: 1.0,
        invoice_discount,
    }
}

/// HD1 clean; HD2 SALE product discounted (DG06); HD3 both discounts (DG01);
/// HD4 only in the detail (BC01); HD5 only in the report (BC01);
/// HD6 paid differently in the report (BC05).
fn scenario(dir: &Path, conn: &mut rusqlite::Connection) -> Vec<i64> {
    let detail = detail_workbook(
        dir,
        "HOA DON NGAY 3.12.26.xlsx",
        &[
            line("HD1", "Kem thường", 0.0, 0.0),
            line("HD2", "Kem dưỡng SALE", 5_000.0, 0.0),
            line("HD3", "Sữa A", 5_000.0, 10_000.0),
            line("HD3", "Sữa B", 0.0, 10_000.0),
            line("HD4", "Bánh", 0.0, 0.0),
            line("HD6", "Kẹo", 0.0, 0.0),
        ],
    );
    let (report, rows) = report_workbook(
        dir,
        "BAO CAO CUOI NGAY 3.12.26.xlsx",
        &[
            ReportRow {
                code: "HD1",
                gross: 100_000.0,
                discount: 0.0,
                paid: 100_000.0,
            },
            ReportRow {
                code: "HD2",
                gross: 95_000.0,
                discount: 0.0,
                paid: 95_000.0,
            },
            ReportRow {
                code: "HD3",
                gross: 195_000.0,
                discount: 10_000.0,
                paid: 185_000.0,
            },
            ReportRow {
                code: "HD5",
                gross: 50_000.0,
                discount: 0.0,
                paid: 50_000.0,
            },
            ReportRow {
                code: "HD6",
                gross: 100_000.0,
                discount: 0.0,
                paid: 90_000.0,
            },
        ],
    );
    import_invoice_detail(conn, &detail).unwrap();
    import_daily_summary(conn, &report).unwrap();
    rows
}

#[test]
fn the_audit_finds_each_problem_with_its_row_and_invoice_code() {
    let dir = tempfile::tempdir().unwrap();
    let mut conn = database();
    let report_rows = scenario(dir.path(), &mut conn);

    let run = run_audit(&mut conn, DAY).unwrap();
    assert_eq!(run.business_date, DAY);
    assert!(run.daily_batch_id.is_some());

    let found: Vec<Located<'_>> = run
        .findings
        .iter()
        .map(|f| {
            (
                f.rule_code.as_str(),
                f.invoice_code.as_deref(),
                f.daily_rows.clone(),
                f.detail_rows.clone(),
            )
        })
        .collect();

    // Detail rows: HD1=2, HD2=3, HD3=4,5, HD4=6, HD6=7.
    assert!(
        found.contains(&("DG06", Some("HD2"), vec![], vec![3])),
        "{found:#?}"
    );
    assert!(
        found.contains(&("DG01", Some("HD3"), vec![], vec![4])),
        "{found:#?}"
    );
    assert!(
        found.contains(&("BC01", Some("HD4"), vec![], vec![6])),
        "{found:#?}"
    );
    assert!(
        found.contains(&("BC01", Some("HD5"), vec![report_rows[3]], vec![])),
        "{found:#?}"
    );
    assert!(
        found.contains(&("BC05", Some("HD6"), vec![report_rows[4]], vec![7])),
        "{found:#?}"
    );
    assert!(
        !run.findings
            .iter()
            .any(|f| f.invoice_code.as_deref() == Some("HD1")),
        "HD1 is clean: {found:#?}"
    );
    assert_eq!(run.findings.len(), 5, "{found:#?}");

    let sale = run.findings.iter().find(|f| f.rule_code == "DG06").unwrap();
    assert_eq!(sale.product_name.as_deref(), Some("Kem dưỡng SALE"));
    let paid = run.findings.iter().find(|f| f.rule_code == "BC05").unwrap();
    assert_eq!(
        (paid.expected, paid.actual, paid.difference),
        (Some(90_000), Some(100_000), Some(10_000))
    );
}

#[test]
fn the_run_and_its_findings_are_stored_for_review() {
    let dir = tempfile::tempdir().unwrap();
    let mut conn = database();
    scenario(dir.path(), &mut conn);
    let run = run_audit(&mut conn, DAY).unwrap();

    let (status, date, version, daily_batch): (String, String, String, Option<String>) = conn
        .query_row(
            "SELECT status, business_date, rule_policy_version, daily_batch_id FROM audit_run WHERE id = ?1",
            [&run.id],
            |row| Ok((row.get(0)?, row.get(1)?, row.get(2)?, row.get(3)?)),
        )
        .unwrap();
    assert_eq!(
        (status.as_str(), date.as_str(), version.as_str()),
        ("COMPLETED", DAY, "CR-001/1")
    );
    assert_eq!(daily_batch, run.daily_batch_id);

    let stored: i64 = conn
        .query_row(
            "SELECT COUNT(*) FROM audit_finding WHERE audit_run_id = ?1 AND status = 'OPEN'",
            [&run.id],
            |row| row.get(0),
        )
        .unwrap();
    assert_eq!(stored, 5);

    let (evidence, expected, currency): (String, Option<i64>, Option<String>) = conn
        .query_row(
            "SELECT evidence_json, expected_amount, expected_amount_currency FROM audit_finding
             WHERE audit_run_id = ?1 AND rule_code = 'BC05'",
            [&run.id],
            |row| Ok((row.get(0)?, row.get(1)?, row.get(2)?)),
        )
        .unwrap();
    let evidence: serde_json::Value = serde_json::from_str(&evidence).unwrap();
    assert_eq!(evidence["invoice_code"], "HD6");
    assert_eq!(evidence["detail_rows"], serde_json::json!([7]));
    assert_eq!((expected, currency.as_deref()), (Some(90_000), Some("VND")));
}

#[test]
fn without_an_end_of_day_report_only_discount_rules_run_and_the_gap_is_noted() {
    let dir = tempfile::tempdir().unwrap();
    let mut conn = database();
    let detail = detail_workbook(
        dir.path(),
        "HOA DON NGAY 3.12.26.xlsx",
        &[line("HD2", "Kem SALE", 5_000.0, 0.0)],
    );
    import_invoice_detail(&mut conn, &detail).unwrap();

    let run = run_audit(&mut conn, DAY).unwrap();
    assert_eq!(run.daily_batch_id, None);
    let rules: Vec<_> = run
        .findings
        .iter()
        .map(|f| (f.rule_code.as_str(), f.severity))
        .collect();
    assert_eq!(
        rules,
        vec![
            ("DG06", Severity::Error),
            ("SOURCE_MISSING", Severity::Info)
        ]
    );
}

#[test]
fn a_day_without_invoice_detail_cannot_be_audited() {
    let mut conn = database();
    let error = run_audit(&mut conn, DAY).unwrap_err();
    assert!(
        matches!(error, AuditError::MissingInvoiceDetail { .. }),
        "{error:?}"
    );
    assert_eq!(error.code(), "AUDIT_INVOICE_DETAIL_MISSING");
}

#[test]
fn business_days_list_which_sources_are_imported() {
    let dir = tempfile::tempdir().unwrap();
    let mut conn = database();
    scenario(dir.path(), &mut conn);

    let days = business_days(&conn).unwrap();
    assert_eq!(days.len(), 1);
    assert_eq!(days[0].date, DAY);
    assert_eq!(
        days[0].invoice_file.as_deref(),
        Some("HOA DON NGAY 3.12.26.xlsx")
    );
    assert_eq!(
        days[0].daily_file.as_deref(),
        Some("BAO CAO CUOI NGAY 3.12.26.xlsx")
    );
}

#[test]
fn the_real_3_12_26_files_reconcile_and_pair_their_returns() {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../samples/local");
    let daily = root.join("BAO CAO CUOI NGAY 3.12.26.xls");
    let detail = root.join("HOA DON NGAY 3.12.26.xlsx");
    if !daily.exists() || !detail.exists() {
        eprintln!("skipping: real samples not present");
        return;
    }
    let mut conn = database();
    import_daily_summary(&mut conn, &daily).unwrap();
    import_invoice_detail(&mut conn, &detail).unwrap();

    let run = run_audit(&mut conn, DAY).unwrap();
    let errors: Vec<_> = run
        .findings
        .iter()
        .filter(|f| f.severity == Severity::Error && f.rule_code != "RT01")
        .collect();
    assert!(errors.is_empty(), "{errors:#?}");

    // RT01 on the real day: 5 of 8 returns pair with a sale of the same
    // customer and staff; TH008608 (−139 000) meets a 278 000 sale, and
    // TH008607 / TH008609 have no sale of the same customer and staff.
    let mut paired: Vec<(String, Severity)> = run
        .findings
        .iter()
        .filter(|f| f.rule_code == "RT01")
        .map(|f| (f.invoice_code.clone().unwrap(), f.severity))
        .collect();
    paired.sort_by(|a, b| a.0.cmp(&b.0));
    assert_eq!(
        paired,
        [
            ("TH008607".to_string(), Severity::Warning),
            ("TH008608".to_string(), Severity::Error),
            ("TH008609".to_string(), Severity::Warning),
        ]
    );
    let returns: Vec<_> = run
        .findings
        .iter()
        .filter(|f| f.rule_code == "BC01" && f.severity == Severity::Info)
        .map(|f| f.invoice_code.clone().unwrap())
        .collect();
    assert_eq!(returns.len(), 8, "{returns:?}");
    eprintln!(
        "real 3.12.26: {} findings, returns {returns:?}",
        run.findings.len()
    );
}

// ---------------------------------------------------------------------------
// WF-003: comparison pairs chosen by the user
// ---------------------------------------------------------------------------

#[test]
fn version_1_of_the_comparison_pairs_is_cr_001() {
    let conn = database();
    let (version, profile) = audit_core::repository::active_reconcile(&conn).unwrap();
    assert_eq!(version, 1);
    assert_eq!(
        profile,
        audit_core::reconcile_profile::ReconcileProfile::default()
    );
}

#[test]
fn a_run_uses_and_records_the_active_comparison_pairs() {
    let dir = tempfile::tempdir().unwrap();
    let mut conn = database();
    scenario(dir.path(), &mut conn);

    let first = run_audit(&mut conn, DAY).unwrap();
    assert_eq!(first.reconcile_profile_version, Some(1));
    assert!(first.findings.iter().any(|f| f.rule_code == "BC05"));

    let mut profile = audit_core::reconcile_profile::ReconcileProfile::default();
    profile
        .pairs
        .iter_mut()
        .find(|pair| pair.code == "BC05")
        .unwrap()
        .enabled = false;
    let saved = audit_core::repository::save_reconcile(&conn, &profile, Some("Tắt BC05")).unwrap();
    assert_eq!(saved.version, 2);

    let second = run_audit(&mut conn, DAY).unwrap();
    assert_eq!(second.reconcile_profile_version, Some(2));
    assert!(!second.findings.iter().any(|f| f.rule_code == "BC05"));

    // Old runs keep the pairs they used.
    let reopened = audit_core::repository::load_run(&conn, &first.id).unwrap();
    assert_eq!(reopened.reconcile_profile_version, Some(1));
    assert!(reopened.findings.iter().any(|f| f.rule_code == "BC05"));
}

#[test]
fn invalid_comparison_pairs_are_not_saved() {
    let conn = database();
    let mut profile = audit_core::reconcile_profile::ReconcileProfile::default();
    profile.pairs[0].code = "DG01".to_string();
    let error = audit_core::repository::save_reconcile(&conn, &profile, None).unwrap_err();
    assert_eq!(error.code(), "PROFILE_INVALID");
    assert_eq!(error.details()[0].code, "PAIR_CODE_RESERVED");
}
