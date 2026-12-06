//! WF-013 / WF-014: built-in workflows are stored with their SHA-256, every
//! run is logged node by node, and the Đối soát tab runs through the
//! "from the ledger" workflow with the same results as before.

mod common;

use std::path::Path;

use audit_core::repository::{AuditError, run_audit};
use audit_core::workflow_store::{
    BUILTIN_LEDGER, active_workflow, ensure_builtin_workflows, run_day,
};
use audit_core::{Finding, Severity};
use common::{DetailLine, ReportRow, database, detail_workbook, report_workbook};
use import_engine::persist::{import_daily_summary, import_invoice_detail};
use rusqlite::Connection;
use workflow_engine::execute::RunStatus;
use workflow_engine::template::DAILY_AUDIT_LEDGER;

const DAY: &str = "2026-12-03";

type Key = (String, Option<String>, Severity, Vec<i64>, Vec<i64>);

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
            )
        })
        .collect();
    keys.sort_by(|a, b| format!("{a:?}").cmp(&format!("{b:?}")));
    keys
}

fn line(code: &str) -> DetailLine<'_> {
    DetailLine {
        code,
        product: if code == "HD2" {
            "Kem dưỡng SALE"
        } else {
            "Kem"
        },
        unit_price: 100_000.0,
        unit_discount: if code == "HD2" { 5_000.0 } else { 0.0 },
        discount_percent: if code == "HD2" { 5.0 } else { 0.0 },
        quantity: 1.0,
        invoice_discount: 0.0,
    }
}

fn import(conn: &mut Connection, dir: &Path, with_report: bool) {
    let detail = detail_workbook(
        dir,
        "HOA DON NGAY 3.12.26.xlsx",
        &[line("HD1"), line("HD2"), line("HD4")],
    );
    import_invoice_detail(conn, &detail).unwrap();
    if with_report {
        let row = |code, gross: f64, paid: f64| ReportRow {
            code,
            gross,
            discount: 0.0,
            paid,
        };
        let (report, _) = report_workbook(
            dir,
            "BAO CAO CUOI NGAY 3.12.26.xlsx",
            &[
                row("HD1", 100_000.0, 100_000.0),
                row("HD2", 95_000.0, 90_000.0),
            ],
        );
        import_daily_summary(conn, &report).unwrap();
    }
}

fn count(conn: &Connection, sql: &str) -> i64 {
    conn.query_row(sql, [], |row| row.get(0)).unwrap()
}

#[test]
fn built_in_workflows_are_stored_once_with_their_sha256() {
    let conn = database();
    ensure_builtin_workflows(&conn).unwrap();
    ensure_builtin_workflows(&conn).unwrap();
    assert_eq!(count(&conn, "SELECT COUNT(*) FROM workflow"), 2);
    assert_eq!(count(&conn, "SELECT COUNT(*) FROM workflow_version"), 2);

    let active = active_workflow(&conn, BUILTIN_LEDGER).unwrap();
    assert_eq!(active.version, 1);
    let stored: String = conn
        .query_row(
            "SELECT definition_json FROM workflow_version WHERE workflow_id = ?1",
            [&active.workflow_id],
            |row| row.get(0),
        )
        .unwrap();
    assert_eq!(stored, DAILY_AUDIT_LEDGER);
    assert_eq!(active.sha256.len(), 64);
    assert_eq!(
        active.validated.workflow.name,
        "Đối soát ngày từ dữ liệu đã nhập"
    );
}

#[test]
fn a_changed_built_in_definition_becomes_a_new_version() {
    let conn = database();
    ensure_builtin_workflows(&conn).unwrap();
    let id = active_workflow(&conn, BUILTIN_LEDGER).unwrap().workflow_id;
    // An older build stored another definition as version 2.
    conn.execute(
        "INSERT INTO workflow_version (workflow_id, version, status, schema_version,
                                       definition_json, sha256, note, created_at)
         VALUES (?1, 2, 'ACTIVE', 1, '{}', 'old', NULL, 'x')",
        [&id],
    )
    .unwrap();
    ensure_builtin_workflows(&conn).unwrap();
    let active = active_workflow(&conn, BUILTIN_LEDGER).unwrap();
    assert_eq!(
        active.version, 3,
        "this build's definition is added, old ones kept"
    );
}

#[test]
fn the_audit_tab_runs_through_the_workflow_with_the_same_findings() {
    let dir = tempfile::tempdir().unwrap();
    let mut conn = database();
    import(&mut conn, dir.path(), true);

    let via_workflow = run_day(&mut conn, DAY).unwrap();
    assert_eq!(via_workflow.status, RunStatus::Completed);
    let reference = run_audit(&mut conn, DAY).unwrap();
    assert_eq!(
        keys(via_workflow.run.findings.iter().map(|f| &f.finding)),
        keys(reference.findings.iter().map(|f| &f.finding))
    );
    assert_eq!(via_workflow.run.daily_batch_id, reference.daily_batch_id);

    // Logged: one run linked to the audit run, one row per node in order.
    let (status, audit_run, version): (String, String, i64) = conn
        .query_row(
            "SELECT status, audit_run_id, version FROM workflow_run WHERE id = ?1",
            [&via_workflow.workflow_run_id],
            |row| Ok((row.get(0)?, row.get(1)?, row.get(2)?)),
        )
        .unwrap();
    assert_eq!((status.as_str(), version), ("COMPLETED", 1));
    assert_eq!(audit_run, via_workflow.run.id);
    let nodes: Vec<(i64, String, String)> = conn
        .prepare(
            "SELECT seq, node_id, status FROM workflow_node_run WHERE run_id = ?1 ORDER BY seq",
        )
        .unwrap()
        .query_map([&via_workflow.workflow_run_id], |row| {
            Ok((row.get(0)?, row.get(1)?, row.get(2)?))
        })
        .unwrap()
        .collect::<Result<_, _>>()
        .unwrap();
    assert_eq!(nodes.len(), 9);
    assert_eq!(nodes[0], (0, "start".to_string(), "SUCCEEDED".to_string()));
    assert_eq!(nodes[8].1, "save");
}

#[test]
fn without_an_end_of_day_report_the_result_is_the_same_as_before() {
    let dir = tempfile::tempdir().unwrap();
    let mut conn = database();
    import(&mut conn, dir.path(), false);

    let via_workflow = run_day(&mut conn, DAY).unwrap();
    assert_eq!(via_workflow.status, RunStatus::Partial);
    let reference = run_audit(&mut conn, DAY).unwrap();
    let found = keys(via_workflow.run.findings.iter().map(|f| &f.finding));
    assert_eq!(found, keys(reference.findings.iter().map(|f| &f.finding)));
    assert!(found.iter().any(|k| k.0 == "SOURCE_MISSING"), "{found:?}");

    let (status, error_code): (String, String) = conn
        .query_row(
            "SELECT status, error_code FROM workflow_node_run
             WHERE run_id = ?1 AND node_id = 'daily'",
            [&via_workflow.workflow_run_id],
            |row| Ok((row.get(0)?, row.get(1)?)),
        )
        .unwrap();
    assert_eq!(status, "INSUFFICIENT_DATA");
    assert_eq!(error_code, "LEDGER_DAY_NOT_IMPORTED");
}

#[test]
fn a_day_without_invoice_detail_keeps_its_error_and_logs_a_failed_run() {
    let mut conn = database();
    let error = run_day(&mut conn, DAY).unwrap_err();
    assert!(
        matches!(error, AuditError::MissingInvoiceDetail { .. }),
        "{error:?}"
    );
    assert_eq!(error.code(), "AUDIT_INVOICE_DETAIL_MISSING");
    assert_eq!(
        count(
            &conn,
            "SELECT COUNT(*) FROM workflow_run WHERE status = 'FAILED' AND audit_run_id IS NULL"
        ),
        1
    );
    assert_eq!(count(&conn, "SELECT COUNT(*) FROM audit_run"), 0);
}

#[test]
fn the_real_3_12_26_day_runs_the_same_through_the_audit_tab_workflow() {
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
    let via_workflow = run_day(&mut conn, DAY).unwrap();
    assert_eq!(via_workflow.status, RunStatus::Completed);
    let reference = run_audit(&mut conn, DAY).unwrap();
    assert_eq!(
        keys(via_workflow.run.findings.iter().map(|f| &f.finding)),
        keys(reference.findings.iter().map(|f| &f.finding))
    );
    eprintln!(
        "real 3.12.26 via the audit tab workflow: {} findings",
        via_workflow.run.findings.len()
    );
}
