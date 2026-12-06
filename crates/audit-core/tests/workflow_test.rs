//! WF-012: the "Đối soát ngày" workflow imports the two files and gives
//! exactly the findings of `run_audit` (the audit before workflows).

mod common;

use std::path::{Path, PathBuf};

use audit_core::repository::{load_run, run_audit};
use audit_core::workflow::{DayRequest, Pins, run_workflow};
use audit_core::{Finding, Severity};
use common::{DetailLine, ReportRow, database, detail_workbook, report_workbook};
use workflow_engine::execute::{NodeRunStatus, RunStatus, SkipReason};
use workflow_engine::template::DAILY_AUDIT;
use workflow_engine::validate_json;

const DAY: &str = "2026-12-03";

/// (rule, invoice, severity, report rows, detail rows, expected, actual)
type Key = (
    String,
    Option<String>,
    Severity,
    Vec<i64>,
    Vec<i64>,
    Option<i64>,
    Option<i64>,
);

fn keys<'a>(findings: impl IntoIterator<Item = &'a Finding>) -> Vec<Key> {
    let mut keys: Vec<Key> = findings
        .into_iter()
        .map(|f| {
            (
                f.rule_code.clone(),
                f.invoice_code.clone(),
                f.severity,
                f.daily_rows.clone(),
                f.detail_rows.clone(),
                f.expected,
                f.actual,
            )
        })
        .collect();
    keys.sort_by(|a, b| format!("{a:?}").cmp(&format!("{b:?}")));
    keys
}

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

/// HD2 SALE discounted (DG06), HD3 both discounts (DG01), HD4 only in the
/// detail and HD5 only in the report (BC01), HD6 paid differently (BC05).
fn files(dir: &Path) -> (PathBuf, PathBuf) {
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
    let row = |code, gross: f64, discount: f64, paid: f64| ReportRow {
        code,
        gross,
        discount,
        paid,
    };
    let (report, _) = report_workbook(
        dir,
        "BAO CAO CUOI NGAY 3.12.26.xlsx",
        &[
            row("HD1", 100_000.0, 0.0, 100_000.0),
            row("HD2", 95_000.0, 0.0, 95_000.0),
            row("HD3", 195_000.0, 10_000.0, 185_000.0),
            row("HD5", 50_000.0, 0.0, 50_000.0),
            row("HD6", 100_000.0, 0.0, 90_000.0),
        ],
    );
    (report, detail)
}

fn request(daily: &Path, invoices: &Path) -> DayRequest {
    DayRequest {
        date: DAY.to_string(),
        daily_file: Some(daily.to_path_buf()),
        invoice_file: Some(invoices.to_path_buf()),
        pins: Pins::default(),
        ..DayRequest::default()
    }
}

#[test]
fn the_daily_audit_workflow_gives_the_same_findings_as_run_audit() {
    let dir = tempfile::tempdir().unwrap();
    let (daily, invoices) = files(dir.path());
    let mut conn = database();
    let workflow = validate_json(DAILY_AUDIT).unwrap();

    let run = run_workflow(&mut conn, &workflow, &request(&daily, &invoices));
    assert_eq!(
        run.report.status,
        RunStatus::Completed,
        "{:#?}",
        run.report.nodes
    );
    let stored = load_run(&conn, run.audit_run_id.as_deref().unwrap()).unwrap();
    assert_eq!(stored.business_date, DAY);
    assert!(stored.daily_batch_id.is_some());

    // The workflow imported both files; run_audit now audits the same batches.
    let reference = run_audit(&mut conn, DAY).unwrap();
    assert_eq!(
        keys(stored.findings.iter().map(|f| &f.finding)),
        keys(reference.findings.iter().map(|f| &f.finding))
    );
    let rules: Vec<String> = keys(stored.findings.iter().map(|f| &f.finding))
        .into_iter()
        .map(|k| k.0)
        .collect();
    for rule in ["DG06", "DG01", "BC01", "BC05"] {
        assert!(rules.contains(&rule.to_string()), "{rule} in {rules:?}");
    }
    assert_eq!(stored.keyword_set_version, reference.keyword_set_version);
    assert_eq!(
        stored.reconcile_profile_version,
        reference.reconcile_profile_version
    );

    // Node records: counts only, no cell values.
    let validate = run.report.node("daily_validate").unwrap();
    assert_eq!(validate.status, NodeRunStatus::Succeeded);
    // Five documents and the "TM" payment-method subtotal row.
    assert_eq!(validate.records_out, 6);
    assert_eq!(run.report.node("invoice_store").unwrap().records_out, 5);
}

#[test]
fn a_report_with_errors_stops_its_branch_and_the_run_is_partial() {
    let dir = tempfile::tempdir().unwrap();
    let (daily, invoices) = files(dir.path());
    // Same report, but the file name says another day: validation error.
    let wrong_day = dir.path().join("BAO CAO CUOI NGAY 4.12.26.xlsx");
    std::fs::copy(&daily, &wrong_day).unwrap();
    let mut conn = database();
    let workflow = validate_json(DAILY_AUDIT).unwrap();

    let run = run_workflow(&mut conn, &workflow, &request(&wrong_day, &invoices));
    assert_eq!(run.report.status, RunStatus::Partial);
    assert_eq!(
        run.report.node("step2_reconcile").unwrap().skip,
        Some(SkipReason::Blocked {
            node: "daily_validate".to_string(),
            port: "file".to_string()
        })
    );
    let stored = load_run(&conn, run.audit_run_id.as_deref().unwrap()).unwrap();
    assert!(
        stored.daily_batch_id.is_none(),
        "nothing imported from the report"
    );
    let rules: Vec<&str> = stored
        .findings
        .iter()
        .map(|f| f.rule_code.as_str())
        .collect();
    assert!(
        rules.contains(&"DG06") && rules.contains(&"DG01"),
        "{rules:?}"
    );
    assert!(
        !rules.iter().any(|r| r.starts_with("BC") || *r == "RT01"),
        "{rules:?}"
    );
    let count: i64 = conn
        .query_row("SELECT COUNT(*) FROM daily_summary", [], |row| row.get(0))
        .unwrap();
    assert_eq!(count, 0);
}

#[test]
fn the_same_files_twice_are_not_imported_or_audited_again() {
    let dir = tempfile::tempdir().unwrap();
    let (daily, invoices) = files(dir.path());
    let mut conn = database();
    let workflow = validate_json(DAILY_AUDIT).unwrap();
    run_workflow(&mut conn, &workflow, &request(&daily, &invoices));

    let again = run_workflow(&mut conn, &workflow, &request(&daily, &invoices));
    assert_eq!(again.report.status, RunStatus::Failed);
    assert!(again.audit_run_id.is_none());
    for node in ["daily_duplicates", "invoice_duplicates"] {
        assert_eq!(
            again.report.node(node).unwrap().status,
            NodeRunStatus::Succeeded
        );
    }
    assert_eq!(
        again.report.node("daily_map").unwrap().skip,
        Some(SkipReason::Blocked {
            node: "daily_duplicates".to_string(),
            port: "file".to_string()
        })
    );
    let batches: i64 = conn
        .query_row("SELECT COUNT(*) FROM import_batch", [], |row| row.get(0))
        .unwrap();
    assert_eq!(batches, 2);
}

#[test]
fn a_source_file_not_given_fails_its_node_with_a_stable_code() {
    let dir = tempfile::tempdir().unwrap();
    let (_, invoices) = files(dir.path());
    let mut conn = database();
    let workflow = validate_json(DAILY_AUDIT).unwrap();
    let run = run_workflow(
        &mut conn,
        &workflow,
        &DayRequest {
            date: DAY.to_string(),
            daily_file: None,
            invoice_file: Some(invoices),
            pins: Pins::default(),
            ..DayRequest::default()
        },
    );
    let source = run.report.node("daily_file").unwrap();
    assert_eq!(source.status, NodeRunStatus::Failed);
    assert_eq!(source.error_code.as_deref(), Some("SOURCE_FILE_NOT_GIVEN"));
    assert_eq!(run.report.status, RunStatus::Partial);
}

#[test]
fn the_real_3_12_26_files_give_the_same_findings_through_the_workflow() {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../samples/local");
    let daily = root.join("BAO CAO CUOI NGAY 3.12.26.xls");
    let detail = root.join("HOA DON NGAY 3.12.26.xlsx");
    if !daily.exists() || !detail.exists() {
        eprintln!("skipping: real samples not present");
        return;
    }
    let mut conn = database();
    let workflow = validate_json(DAILY_AUDIT).unwrap();
    let run = run_workflow(&mut conn, &workflow, &request(&daily, &detail));
    assert_eq!(
        run.report.status,
        RunStatus::Completed,
        "{:#?}",
        run.report.nodes
    );
    let stored = load_run(&conn, run.audit_run_id.as_deref().unwrap()).unwrap();
    let reference = run_audit(&mut conn, DAY).unwrap();
    assert_eq!(
        keys(stored.findings.iter().map(|f| &f.finding)),
        keys(reference.findings.iter().map(|f| &f.finding))
    );
    eprintln!(
        "real 3.12.26 via workflow: {} findings, {} errors",
        stored.findings.len(),
        stored
            .findings
            .iter()
            .filter(|f| f.severity == Severity::Error)
            .count()
    );
}
