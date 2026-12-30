//! WF-078: a workflow of "Tệp Excel", "Đối soát" and "Kiểm tra" steps runs
//! from the editor. With draft definitions it is a trial run that stores
//! nothing; once every definition is active it is stored, each finding and
//! outcome traces back to its file, sheet, rows and definition version, and
//! running it again gives the same result (or refuses a changed file).

mod common;

use std::collections::BTreeMap;
use std::path::PathBuf;

use audit_core::definition_store::{self, DefinitionKind, DefinitionStatus, RunMode};
use audit_core::repository::{finding_detail, load_run};
use audit_core::workflow_store::{rerun, run_from_editor};
use audit_core::{Finding, Severity};
use common::{criteria_check, database, user_workbooks, user_workflow};
use rusqlite::Connection;
use serde_json::{Value, json};
use workflow_engine::execute::RunStatus;

const DAY: &str = "2026-12-03";
/// The workflow is created from the six CR-005 step kinds; version 1 runs.
const VERSION: i64 = 1;

fn activate_definitions(conn: &mut Connection) {
    for (kind, key) in [
        (DefinitionKind::SourceSchema, "hdct"),
        (DefinitionKind::SourceSchema, "bc"),
        (DefinitionKind::ReconcileSet, "hdct-bc"),
        (DefinitionKind::CriteriaSet, "ao"),
        (DefinitionKind::CriteriaSet, "one-side"),
    ] {
        for to in [
            DefinitionStatus::Validated,
            DefinitionStatus::Approved,
            DefinitionStatus::Active,
        ] {
            definition_store::transition(conn, "LOCAL_USER", kind, key, 1, to, None).unwrap();
        }
    }
}

/// What a finding says, without its random id.
fn summary(findings: &[Finding]) -> Vec<(String, Severity, String, Value)> {
    let mut rows: Vec<_> = findings
        .iter()
        .map(|f| {
            (
                f.rule_code.clone(),
                f.severity,
                f.evidence["record"]
                    .as_str()
                    .unwrap_or_default()
                    .to_string(),
                f.evidence["sources"].clone(),
            )
        })
        .collect();
    rows.sort_by(|a, b| format!("{a:?}").cmp(&format!("{b:?}")));
    rows
}

fn count(conn: &Connection, sql: &str) -> i64 {
    conn.query_row(sql, [], |row| row.get(0)).unwrap()
}

#[test]
#[allow(clippy::too_many_lines)]
fn excel_steps_run_from_drafts_and_store_traceable_results() {
    let dir = tempfile::tempdir().unwrap();
    let (left, right) = user_workbooks(dir.path());
    let mut conn = database();
    let key = user_workflow(&mut conn);
    let files: BTreeMap<String, Vec<PathBuf>> = [
        ("lines".to_string(), vec![left.clone()]),
        ("report".to_string(), vec![right]),
    ]
    .into();

    // CR-005: drafts run and are stored; no trial, no activation needed.
    let real = run_from_editor(&mut conn, &key, VERSION, DAY, &files, true).unwrap();
    assert_eq!(real.mode, RunMode::Production);
    assert_eq!(real.trial_reasons, Vec::<String>::new());
    assert_eq!(real.status, RunStatus::Completed, "{:?}", real.nodes);
    assert!(real.workflow_run_id.is_some());
    assert_eq!(real.findings.len(), 3);
    let run_id = real.audit_run_id.clone().unwrap();

    let stored = load_run(&conn, &run_id).unwrap();
    let findings: Vec<Finding> = stored.findings.iter().map(|f| f.finding.clone()).collect();
    assert_eq!(summary(&findings), summary(&real.findings));
    assert_eq!(stored.business_date, DAY);

    // The keyword finding points at row 2 of the file, with the versions used.
    let ao = stored
        .findings
        .iter()
        .find(|f| f.rule_code == "ao")
        .unwrap();
    assert_eq!(ao.severity, Severity::Error);
    assert_eq!(ao.evidence["origin"], "USER_DEFINED");
    assert_eq!(ao.evidence["record"], "HD1 · Dòng 2");
    assert_eq!(ao.evidence["criteria_set"]["version"], 1);
    assert_eq!(
        ao.evidence["criteria_set"]["sha256"]
            .as_str()
            .unwrap()
            .len(),
        64
    );
    let source = &ao.evidence["sources"][0];
    assert_eq!(source["file_name"], "hdct.xlsx");
    assert_eq!(source["rows"], json!([2]));
    assert_eq!(source["schema"]["key"], "hdct");
    assert_eq!(source["sha256"].as_str().unwrap().len(), 64);

    // A check on the reconciliation table points at both files' rows.
    let mut one_side: Vec<(String, Value, Value)> = stored
        .findings
        .iter()
        .filter(|f| f.rule_code == "one-side")
        .map(|f| {
            (
                f.evidence["record"].as_str().unwrap().to_string(),
                f.evidence["sources"][0]["rows"].clone(),
                f.evidence["sources"][1]["rows"].clone(),
            )
        })
        .collect();
    one_side.sort_by(|a, b| a.0.cmp(&b.0));
    assert_eq!(
        one_side,
        vec![
            ("CHHD9".to_string(), json!([]), json!([6])),
            ("HD3".to_string(), json!([5]), json!([])),
        ]
    );
    assert_eq!(
        stored
            .findings
            .iter()
            .find(|f| f.rule_code == "one-side")
            .unwrap()
            .evidence["reconcile_set"]["key"],
        "hdct-bc"
    );

    // One outcome per record per check and reconcile step; criteria per check.
    assert_eq!(count(&conn, "SELECT COUNT(*) FROM record_outcome"), 12);
    assert_eq!(
        count(
            &conn,
            "SELECT COUNT(*) FROM record_outcome WHERE def_kind = 'RECONCILE_SET'"
        ),
        4
    );
    assert_eq!(
        count(
            &conn,
            "SELECT COUNT(*) FROM record_outcome WHERE finding_id IS NOT NULL"
        ),
        3
    );
    assert_eq!(count(&conn, "SELECT COUNT(*) FROM criterion_result"), 8);
    assert_eq!(
        count(
            &conn,
            "SELECT COUNT(*) FROM record_outcome o JOIN audit_finding f ON f.id = o.finding_id
             WHERE f.audit_run_id = o.audit_run_id"
        ),
        3
    );
    // Review works on a workflow run.
    let detail = finding_detail(&conn, &ao.id).unwrap();
    assert_eq!(detail.run.id, run_id);
    assert_eq!(detail.events, []);

    // The run log names each file with its SHA-256 and schema version.
    let inputs: Value = serde_json::from_str(
        &conn
            .query_row(
                "SELECT inputs_json FROM workflow_run WHERE id = ?1",
                [real.workflow_run_id.as_ref().unwrap()],
                |row| row.get::<_, String>(0),
            )
            .unwrap(),
    )
    .unwrap();
    assert_eq!(inputs["sources"].as_array().unwrap().len(), 2);
    assert_eq!(inputs["definitions"].as_array().unwrap().len(), 5);

    // Running it again gives the same findings, as a new stored run.
    let again = rerun(&mut conn, real.workflow_run_id.as_ref().unwrap()).unwrap();
    assert_ne!(again.run.id, run_id);
    let again_findings: Vec<Finding> = again
        .run
        .findings
        .iter()
        .map(|f| f.finding.clone())
        .collect();
    assert_eq!(summary(&again_findings), summary(&findings));

    // A file that changed since is refused, not read.
    std::fs::write(&left, b"changed").unwrap();
    let error = rerun(&mut conn, real.workflow_run_id.as_ref().unwrap()).unwrap_err();
    assert_eq!(error.code(), "WORKFLOW_FAILED", "{error:?}");
    assert!(
        format!("{error:?}").contains("SOURCE_FILE_CHANGED"),
        "{error:?}"
    );
}

#[test]
fn a_missing_file_fails_its_step_and_nothing_is_stored() {
    let mut conn = database();
    let key = user_workflow(&mut conn);
    activate_definitions(&mut conn);
    let run = run_from_editor(&mut conn, &key, VERSION, DAY, &BTreeMap::new(), true).unwrap();
    assert_eq!(run.mode, RunMode::Production);
    assert_eq!(run.status, RunStatus::Failed);
    let lines = run.nodes.iter().find(|n| n.node_id == "lines").unwrap();
    assert_eq!(lines.error_code.as_deref(), Some("SOURCE_FILE_NOT_GIVEN"));
    assert_eq!(run.audit_run_id, None);
    assert_eq!(count(&conn, "SELECT COUNT(*) FROM audit_run"), 0);
}

/// The record and criteria set version of the keyword check's findings.
fn ao_findings(findings: &[Finding]) -> Vec<(String, i64)> {
    findings
        .iter()
        .filter(|f| f.rule_code == "ao")
        .map(|f| {
            (
                f.evidence["record"].as_str().unwrap().to_string(),
                f.evidence["criteria_set"]["version"].as_i64().unwrap(),
            )
        })
        .collect()
}

#[test]
fn a_run_follows_the_pinned_version_and_a_rerun_replays_the_old_one() {
    let dir = tempfile::tempdir().unwrap();
    let (left, right) = user_workbooks(dir.path());
    let mut conn = database();
    let key = user_workflow(&mut conn);
    let files: BTreeMap<String, Vec<PathBuf>> = [
        ("lines".to_string(), vec![left]),
        ("report".to_string(), vec![right]),
    ]
    .into();
    let first = run_from_editor(&mut conn, &key, VERSION, DAY, &files, true).unwrap();
    assert_eq!(
        ao_findings(&first.findings),
        [("HD1 · Dòng 2".to_string(), 1)]
    );

    // Version 2 looks for "quần". The step pins version 1, so saving version
    // 2 does not change what this workflow version runs (CR-005).
    let v2 = criteria_check(
        "Có quần",
        &json!([{ "id": "c1", "column": "item", "test": { "op": "CONTAINS_KEYWORD", "keywords": ["quần"] } }]),
    );
    let version = definition_store::save_draft(
        &mut conn,
        "LOCAL_USER",
        DefinitionKind::CriteriaSet,
        "ao",
        &v2,
        None,
    )
    .unwrap();
    assert_eq!(version, 2);
    let second = run_from_editor(&mut conn, &key, VERSION, DAY, &files, true).unwrap();
    assert_eq!(second.mode, RunMode::Production);
    assert_eq!(
        ao_findings(&second.findings),
        [("HD1 · Dòng 2".to_string(), 1)]
    );

    // Running the first run again uses what it used.
    let again = rerun(&mut conn, first.workflow_run_id.as_ref().unwrap()).unwrap();
    let again: Vec<Finding> = again
        .run
        .findings
        .iter()
        .map(|f| f.finding.clone())
        .collect();
    assert_eq!(ao_findings(&again), [("HD1 · Dòng 2".to_string(), 1)]);
}

/// WF-089: a reconcile set reading the order table of the lines file runs in
/// a workflow; a check on its table points at every line of the code.
#[test]
fn a_reconcile_on_the_order_table_points_at_every_line_of_the_code() {
    let dir = tempfile::tempdir().unwrap();
    let (left, right) = user_workbooks(dir.path());
    let mut conn = database();
    common::save_user_definitions(&mut conn);
    for (kind, key, definition) in [
        (
            DefinitionKind::ReconcileSet,
            "hdct-bc",
            json!({
                "name": "HDCT theo đơn ↔ BC",
                "keys": [{ "left": "invoice", "right": "code", "trim": true, "ignore_case": false }],
                "left_aggregation": "NONE",
                "right_aggregation": "SUM_BY_KEY",
                "left_table": "ORDER",
                "comparisons": [{ "id": "total", "left": [{ "column": "total" }], "right": [{ "column": "amount" }] }]
            }),
        ),
        (
            DefinitionKind::CriteriaSet,
            "one-side",
            criteria_check(
                "Có ở hai bên",
                &json!([{ "id": "c1", "column": "presence", "test": { "op": "IN_LIST", "values": ["BOTH"] } }]),
            ),
        ),
    ] {
        assert_eq!(
            definition_store::save_draft(&mut conn, "LOCAL_USER", kind, key, &definition, None)
                .unwrap(),
            2
        );
    }
    let mut workflow = common::user_workflow_definition();
    workflow["nodes"][3]["params"]["set_version"] = json!(2);
    workflow["nodes"][5]["params"]["criteria_version"] = json!(2);
    let key = audit_core::workflow_store::create_workflow(
        &conn,
        "LOCAL_USER",
        "Theo đơn",
        &workflow.to_string(),
    )
    .unwrap_or_else(|error| panic!("{error:?}"));
    let files: BTreeMap<String, Vec<PathBuf>> = common::user_files(&left, &right);
    let run = run_from_editor(&mut conn, &key, VERSION, DAY, &files, true).unwrap();
    assert_eq!(run.status, RunStatus::Completed, "{:?}", run.nodes);
    let both: BTreeMap<String, (Value, Value)> = run
        .findings
        .iter()
        .filter(|f| f.rule_code == "one-side")
        .map(|f| {
            (
                f.evidence["record"].as_str().unwrap().to_string(),
                (
                    f.evidence["sources"][0]["rows"].clone(),
                    f.evidence["sources"][1]["rows"].clone(),
                ),
            )
        })
        .collect();
    assert_eq!(
        both,
        BTreeMap::from([
            ("HD1".to_string(), (json!([2, 3]), json!([3, 4]))),
            ("HD2".to_string(), (json!([4]), json!([5]))),
        ])
    );
}

// CR-019: the editor's unsaved definition runs as a trial; nothing is stored.
#[test]
fn a_draft_runs_as_a_trial_and_stores_nothing() {
    let dir = tempfile::tempdir().unwrap();
    let (left, right) = user_workbooks(dir.path());
    let mut conn = database();
    common::save_user_definitions(&mut conn);
    let definition = common::user_workflow_definition().to_string();
    let files = common::user_files(&left, &right);

    let run = audit_core::workflow_store::run_draft(&mut conn, &definition, DAY, &files).unwrap();
    assert_eq!(run.mode, RunMode::Trial);
    assert_eq!(run.status, RunStatus::Completed, "{:?}", run.nodes);
    assert_eq!(run.findings.len(), 3);
    assert_eq!(run.workflow_run_id, None);
    assert_eq!(run.audit_run_id, None);
    for table in [
        "workflow_run",
        "audit_run",
        "audit_finding",
        "record_outcome",
    ] {
        assert_eq!(
            count(&conn, &format!("SELECT COUNT(*) FROM {table}")),
            0,
            "{table}"
        );
    }

    // A missing file is a failed step, not an error.
    let one: BTreeMap<String, Vec<PathBuf>> = [("lines".to_string(), vec![left])].into();
    let partial = audit_core::workflow_store::run_draft(&mut conn, &definition, DAY, &one).unwrap();
    assert_ne!(partial.status, RunStatus::Completed);

    let error = audit_core::workflow_store::run_draft(&mut conn, r#"{"nodes":[]}"#, DAY, &files)
        .unwrap_err();
    assert!(
        matches!(&error, audit_core::repository::AuditError::Workflow { code } if code == "WORKFLOW_INVALID"),
        "{error:?}"
    );
}
