//! WF-020: versions go DRAFT → ACTIVE → RETIRED, one ACTIVE per workflow,
//! a draft never runs in production, restoring makes a new version.
//! WF-021: a run records everything it used and can be run again with the
//! same result, even after the configuration or the ledger changed.

mod common;

use std::path::Path;

use audit_core::reconcile_profile::ReconcileProfile;
use audit_core::repository::{save_keywords, save_reconcile};
use audit_core::workflow_store::{
    BUILTIN_LEDGER, Origin, VersionStatus, activate, active_workflow, ensure_builtin_with,
    ensure_builtin_workflows, rerun, restore, run_day, save_draft, versions,
};
use audit_core::{Finding, Severity};
use common::{DetailLine, ReportRow, database, detail_workbook, report_workbook};
use import_engine::persist::{import_daily_summary, import_invoice_detail};
use rusqlite::Connection;
use serde_json::Value;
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

/// The ledger template without step 4.
fn without_step4() -> String {
    let mut definition: Value = serde_json::from_str(DAILY_AUDIT_LEDGER).unwrap();
    definition["nodes"]
        .as_array_mut()
        .unwrap()
        .retain(|node| node["id"] != "step4_returns");
    definition["edges"].as_array_mut().unwrap().retain(|edge| {
        edge["from"]["node"] != "step4_returns" && edge["to"]["node"] != "step4_returns"
    });
    definition.to_string()
}

fn statuses(conn: &Connection) -> Vec<(i64, VersionStatus, Origin)> {
    versions(conn, BUILTIN_LEDGER)
        .unwrap()
        .into_iter()
        .map(|v| (v.version, v.status, v.origin))
        .collect()
}

// ---------------------------------------------------------------------------
// WF-020
// ---------------------------------------------------------------------------

#[test]
fn a_draft_does_not_run_until_it_is_activated() {
    let conn = database();
    ensure_builtin_workflows(&conn).unwrap();
    assert_eq!(
        statuses(&conn),
        [(1, VersionStatus::Active, Origin::Builtin)]
    );

    let draft = save_draft(&conn, BUILTIN_LEDGER, &without_step4(), Some("Bỏ bước 4")).unwrap();
    assert_eq!(draft, 2);
    assert_eq!(
        statuses(&conn),
        [
            (2, VersionStatus::Draft, Origin::User),
            (1, VersionStatus::Active, Origin::Builtin)
        ]
    );
    assert_eq!(active_workflow(&conn, BUILTIN_LEDGER).unwrap().version, 1);

    activate(&conn, BUILTIN_LEDGER, 2, Some("Dùng bản không có bước 4")).unwrap();
    assert_eq!(
        statuses(&conn),
        [
            (2, VersionStatus::Active, Origin::User),
            (1, VersionStatus::Retired, Origin::Builtin)
        ]
    );
    let active = active_workflow(&conn, BUILTIN_LEDGER).unwrap();
    assert_eq!(active.version, 2);
    assert!(
        !active
            .validated
            .order
            .contains(&"step4_returns".to_string())
    );
}

#[test]
fn restoring_an_old_version_makes_it_a_new_active_version() {
    let conn = database();
    ensure_builtin_workflows(&conn).unwrap();
    save_draft(&conn, BUILTIN_LEDGER, &without_step4(), None).unwrap();
    activate(&conn, BUILTIN_LEDGER, 2, None).unwrap();

    let restored = restore(&conn, BUILTIN_LEDGER, 1, Some("Khôi phục bản gốc")).unwrap();
    assert_eq!(restored, 3);
    assert_eq!(
        statuses(&conn),
        [
            (3, VersionStatus::Active, Origin::User),
            (2, VersionStatus::Retired, Origin::User),
            (1, VersionStatus::Retired, Origin::Builtin)
        ]
    );
    let definition: String = conn
        .query_row(
            "SELECT definition_json FROM workflow_version WHERE version = 3",
            [],
            |row| row.get(0),
        )
        .unwrap();
    assert_eq!(definition, DAILY_AUDIT_LEDGER);
}

#[test]
fn invalid_unchanged_or_unknown_versions_are_refused() {
    let conn = database();
    ensure_builtin_workflows(&conn).unwrap();

    let error = save_draft(&conn, BUILTIN_LEDGER, "{\"schema_version\": 1}", None).unwrap_err();
    assert_eq!(error.code(), "WORKFLOW_INVALID");
    let mut cycle: Value = serde_json::from_str(DAILY_AUDIT_LEDGER).unwrap();
    cycle["edges"]
        .as_array_mut()
        .unwrap()
        .push(serde_json::json!({
            "from": { "node": "save", "port": "findings" },
            "to": { "node": "merge", "port": "findings" }
        }));
    let error = save_draft(&conn, BUILTIN_LEDGER, &cycle.to_string(), None).unwrap_err();
    assert_eq!(error.code(), "WORKFLOW_INVALID");
    assert!(error.details().iter().any(|d| d.code == "WORKFLOW_CYCLE"));

    let error = save_draft(&conn, BUILTIN_LEDGER, DAILY_AUDIT_LEDGER, None).unwrap_err();
    assert_eq!(error.code(), "WORKFLOW_UNCHANGED");
    assert_eq!(
        activate(&conn, BUILTIN_LEDGER, 9, None).unwrap_err().code(),
        "WORKFLOW_VERSION_NOT_FOUND"
    );
    assert_eq!(
        activate(&conn, BUILTIN_LEDGER, 1, None).unwrap_err().code(),
        "WORKFLOW_ALREADY_ACTIVE"
    );
    assert_eq!(statuses(&conn).len(), 1, "nothing was stored");
}

#[test]
fn a_new_built_in_definition_never_replaces_the_users_active_version() {
    let conn = database();
    ensure_builtin_workflows(&conn).unwrap();
    let mut newer: Value = serde_json::from_str(DAILY_AUDIT_LEDGER).unwrap();
    newer["description"] = Value::String("Bản mới của ứng dụng".into());
    let newer = newer.to_string();

    // While the built-in is active, a new build's definition takes over.
    ensure_builtin_with(&conn, &[(BUILTIN_LEDGER, &newer)]).unwrap();
    assert_eq!(
        statuses(&conn),
        [
            (2, VersionStatus::Active, Origin::Builtin),
            (1, VersionStatus::Retired, Origin::Builtin)
        ]
    );

    // Once the user activates their own, a later built-in waits as a draft.
    save_draft(&conn, BUILTIN_LEDGER, &without_step4(), None).unwrap();
    activate(&conn, BUILTIN_LEDGER, 3, None).unwrap();
    ensure_builtin_with(&conn, &[(BUILTIN_LEDGER, DAILY_AUDIT_LEDGER)]).unwrap();
    assert_eq!(
        statuses(&conn)[0],
        (4, VersionStatus::Draft, Origin::Builtin)
    );
    assert_eq!(active_workflow(&conn, BUILTIN_LEDGER).unwrap().version, 3);
}

// ---------------------------------------------------------------------------
// WF-021
// ---------------------------------------------------------------------------

fn line(code: &str) -> DetailLine<'_> {
    DetailLine {
        code,
        product: if code == "HD2" {
            "Kem dưỡng SALE"
        } else {
            "Kem"
        },
        unit_price: 100_000.0,
        unit_discount: if code == "HD3" || code == "HD2" {
            5_000.0
        } else {
            0.0
        },
        discount_percent: if code == "HD3" || code == "HD2" {
            5.0
        } else {
            0.0
        },
        quantity: 1.0,
        invoice_discount: 0.0,
    }
}

fn report(dir: &Path, name: &str, hd3_paid: f64) -> std::path::PathBuf {
    let row = |code, gross: f64, paid: f64| ReportRow {
        code,
        gross,
        discount: 0.0,
        paid,
    };
    report_workbook(
        dir,
        name,
        &[
            row("HD1", 100_000.0, 100_000.0),
            row("HD2", 95_000.0, 95_000.0),
            row("HD3", 95_000.0, hd3_paid),
        ],
    )
    .0
}

#[test]
fn a_run_records_what_it_used_and_reruns_with_the_same_result() {
    let dir = tempfile::tempdir().unwrap();
    let mut conn = database();
    let detail = detail_workbook(
        dir.path(),
        "HOA DON NGAY 3.12.26.xlsx",
        &[line("HD1"), line("HD2"), line("HD3")],
    );
    import_invoice_detail(&mut conn, &detail).unwrap();
    // HD3 paid 90 000 in the report: BC05.
    import_daily_summary(
        &mut conn,
        &report(dir.path(), "BAO CAO CUOI NGAY 3.12.26.xlsx", 90_000.0),
    )
    .unwrap();

    let first = run_day(&mut conn, DAY).unwrap();
    let first_keys = keys(first.run.findings.iter().map(|f| &f.finding));
    assert!(first_keys.iter().any(|k| k.0 == "BC05"), "{first_keys:?}");

    let inputs: Value = serde_json::from_str(
        &conn
            .query_row(
                "SELECT inputs_json FROM workflow_run WHERE id = ?1",
                [&first.workflow_run_id],
                |row| row.get::<_, String>(0),
            )
            .unwrap(),
    )
    .unwrap();
    assert_eq!(inputs["keyword_version"], 1);
    assert_eq!(inputs["reconcile_profile_version"], 1);
    let sources = inputs["sources"].as_array().unwrap();
    assert_eq!(sources.len(), 2);
    assert!(
        sources
            .iter()
            .all(|s| s["sha256"].as_str().unwrap().len() == 64)
    );

    // Everything changes afterwards: keywords, comparison pairs, a corrected
    // end-of-day report for the same day.
    save_keywords(&conn, &["SALE".to_string(), "KEM".to_string()], None).unwrap();
    let mut pairs = ReconcileProfile::default();
    pairs.pairs.retain(|pair| pair.code != "BC05");
    save_reconcile(&conn, &pairs, None).unwrap();
    import_daily_summary(
        &mut conn,
        &report(dir.path(), "BAO CAO CUOI NGAY 3.12.26 (sua).xlsx", 95_000.0),
    )
    .unwrap();

    let today = run_day(&mut conn, DAY).unwrap();
    assert_ne!(
        keys(today.run.findings.iter().map(|f| &f.finding)),
        first_keys
    );

    let again = rerun(&mut conn, &first.workflow_run_id).unwrap();
    assert_eq!(
        keys(again.run.findings.iter().map(|f| &f.finding)),
        first_keys
    );
    assert_eq!(again.run.keyword_set_version, Some(1));
    assert_eq!(again.run.reconcile_profile_version, Some(1));
    assert_eq!(again.run.daily_batch_id, first.run.daily_batch_id);
    let rerun_of: String = conn
        .query_row(
            "SELECT rerun_of FROM workflow_run WHERE id = ?1",
            [&again.workflow_run_id],
            |row| row.get(0),
        )
        .unwrap();
    assert_eq!(rerun_of, first.workflow_run_id);
}

#[test]
fn a_rerun_uses_the_workflow_version_of_the_original_run() {
    let dir = tempfile::tempdir().unwrap();
    let mut conn = database();
    let detail = detail_workbook(dir.path(), "HOA DON NGAY 3.12.26.xlsx", &[line("HD1")]);
    import_invoice_detail(&mut conn, &detail).unwrap();
    let first = run_day(&mut conn, DAY).unwrap();
    assert_eq!(first.workflow_version, 1);

    save_draft(&conn, BUILTIN_LEDGER, &without_step4(), None).unwrap();
    activate(&conn, BUILTIN_LEDGER, 2, None).unwrap();

    let again = rerun(&mut conn, &first.workflow_run_id).unwrap();
    assert_eq!(again.workflow_version, 1, "a retired version still re-runs");
}

#[test]
fn an_unknown_run_cannot_be_rerun() {
    let mut conn = database();
    assert_eq!(
        rerun(&mut conn, "nope").unwrap_err().code(),
        "WORKFLOW_RUN_NOT_FOUND"
    );
}
