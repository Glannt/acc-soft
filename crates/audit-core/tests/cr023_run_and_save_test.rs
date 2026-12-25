//! CR-023: a run keeps its results in memory only; "Lưu lần đối soát"
//! stores exactly what was shown (same files, same definition versions),
//! and a workflow needs no "Gộp kết quả" / "Lưu lần đối soát" step.

mod common;

use std::collections::BTreeMap;
use std::path::PathBuf;

use audit_core::Finding;
use audit_core::definition_store::RunMode;
use audit_core::repository::load_run;
use audit_core::workflow_store::{create_workflow, run_from_editor, save_editor_run};
use common::{
    save_user_definitions, user_files, user_workbooks, user_workflow, user_workflow_definition,
};
use rusqlite::Connection;
use workflow_engine::execute::RunStatus;

const DAY: &str = "2026-12-03";

fn count(conn: &Connection, sql: &str) -> i64 {
    conn.query_row(sql, [], |row| row.get(0)).unwrap()
}

/// What a finding says, without its random id, in a stable order.
fn said(findings: &[Finding]) -> Vec<String> {
    let mut rows: Vec<String> = findings
        .iter()
        .map(|f| {
            format!(
                "{}|{:?}|{}|{}",
                f.rule_code, f.severity, f.message, f.evidence["sources"]
            )
        })
        .collect();
    rows.sort();
    rows
}

#[test]
fn a_run_stores_nothing_until_saved_and_the_save_stores_what_was_shown() {
    let dir = tempfile::tempdir().unwrap();
    let (left, right) = user_workbooks(dir.path());
    let mut conn = common::database();
    let key = user_workflow(&mut conn);
    let files: BTreeMap<String, Vec<PathBuf>> = user_files(&left, &right);

    let shown = run_from_editor(&mut conn, &key, 1, DAY, &files, false).unwrap();
    assert_eq!(shown.mode, RunMode::Trial);
    assert_eq!(shown.status, RunStatus::Completed, "{:?}", shown.nodes);
    assert_ne!(shown.findings.len(), 0);
    assert_eq!(shown.workflow_run_id, None);
    assert_eq!(shown.audit_run_id, None);
    assert_eq!(count(&conn, "SELECT COUNT(*) FROM audit_run"), 0);
    assert_eq!(count(&conn, "SELECT COUNT(*) FROM workflow_run"), 0);
    let inputs = shown
        .inputs
        .clone()
        .expect("a saved version's run can be stored");

    let saved = save_editor_run(&mut conn, &key, 1, DAY, &inputs).unwrap();
    assert_eq!(saved.mode, RunMode::Production);
    assert!(saved.workflow_run_id.is_some());
    let stored = load_run(&conn, saved.audit_run_id.as_ref().unwrap()).unwrap();
    let stored: Vec<Finding> = stored.findings.into_iter().map(|f| f.finding).collect();
    assert_eq!(said(&stored), said(&shown.findings));
    assert_eq!(count(&conn, "SELECT COUNT(*) FROM audit_run"), 1);
}

#[test]
fn saving_refuses_a_file_changed_since_the_run() {
    let dir = tempfile::tempdir().unwrap();
    let (left, right) = user_workbooks(dir.path());
    let mut conn = common::database();
    let key = user_workflow(&mut conn);
    let shown =
        run_from_editor(&mut conn, &key, 1, DAY, &user_files(&left, &right), false).unwrap();

    std::fs::write(&left, b"not the same workbook").unwrap();
    let saved = save_editor_run(&mut conn, &key, 1, DAY, shown.inputs.as_ref().unwrap());
    // The changed file's step fails; what depends on it is not stored.
    let run = saved.unwrap();
    let lines = run.nodes.iter().find(|n| n.node_id == "lines").unwrap();
    assert!(lines.error_code.is_some(), "{lines:?}");
    assert_eq!(
        count(
            &conn,
            "SELECT COUNT(*) FROM audit_finding WHERE rule_code = 'ao'"
        ),
        0
    );
}

#[test]
fn a_workflow_without_merge_or_store_steps_runs_and_stores_every_step() {
    let dir = tempfile::tempdir().unwrap();
    let (left, right) = user_workbooks(dir.path());
    let mut conn = common::database();
    save_user_definitions(&mut conn);
    let mut definition = user_workflow_definition();
    definition["nodes"]
        .as_array_mut()
        .unwrap()
        .retain(|n| n["id"] != "merge" && n["id"] != "save");
    definition["edges"]
        .as_array_mut()
        .unwrap()
        .retain(|e| e["to"]["node"] != "merge" && e["to"]["node"] != "save");
    let key = create_workflow(&conn, "LOCAL_USER", "Không ô Lưu", &definition.to_string())
        .unwrap_or_else(|error| panic!("{error:?}"));

    let with_store = create_workflow(
        &conn,
        "LOCAL_USER",
        "Có ô Lưu",
        &user_workflow_definition().to_string(),
    )
    .unwrap();
    let files = user_files(&left, &right);
    let old = run_from_editor(&mut conn, &with_store, 1, DAY, &files, true).unwrap();
    let new = run_from_editor(&mut conn, &key, 1, DAY, &files, true).unwrap();
    assert_eq!(new.status, RunStatus::Completed, "{:?}", new.nodes);
    // Same findings as the version with merge and store steps, stored once.
    assert_eq!(said(&new.findings), said(&old.findings));
    let stored = load_run(&conn, new.audit_run_id.as_ref().unwrap()).unwrap();
    assert_eq!(stored.findings.len(), new.findings.len());
}

/// Review of CR-023: `inputs` comes back from the UI, so a file without its
/// hash or a definition whose content differs from the run is refused.
#[test]
fn saving_refuses_unpinned_files_and_changed_definitions() {
    let dir = tempfile::tempdir().unwrap();
    let (left, right) = user_workbooks(dir.path());
    let mut conn = common::database();
    let key = user_workflow(&mut conn);
    let shown =
        run_from_editor(&mut conn, &key, 1, DAY, &user_files(&left, &right), false).unwrap();
    let inputs = shown.inputs.unwrap();
    let code = |inputs: &serde_json::Value, conn: &mut Connection| match save_editor_run(
        conn, &key, 1, DAY, inputs,
    ) {
        Err(audit_core::repository::AuditError::Workflow { code }) => code,
        other => panic!("{:?}", other.map(|run| run.status)),
    };

    let mut unpinned = inputs.clone();
    unpinned["excel_files"]["lines"]
        .as_object_mut()
        .unwrap()
        .remove("sha256");
    assert_eq!(code(&unpinned, &mut conn), "RERUN_NOT_POSSIBLE");

    let mut changed = inputs.clone();
    changed["definitions"][0]["sha256"] = serde_json::json!("0".repeat(64));
    assert_eq!(code(&changed, &mut conn), "DEFINITION_CHANGED");
    assert_eq!(count(&conn, "SELECT COUNT(*) FROM audit_run"), 0);
}
