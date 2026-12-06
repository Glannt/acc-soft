//! WF-078: a workflow of "Tệp Excel", "Đối soát" and "Kiểm tra" steps runs
//! from the editor. With draft definitions it is a trial run that stores
//! nothing; once every definition is active it is stored, each finding and
//! outcome traces back to its file, sheet, rows and definition version, and
//! running it again gives the same result (or refuses a changed file).

mod common;

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

use audit_core::definition_store::{self, DefinitionKind, DefinitionStatus, RunMode};
use audit_core::repository::{finding_detail, list_runs, load_run};
use audit_core::workflow_store::{
    activate, ensure_builtin_workflows, rerun, run_from_editor, save_draft,
};
use audit_core::{Finding, Severity};
use common::database;
use rusqlite::Connection;
use serde_json::{Value, json};
use workflow_engine::execute::RunStatus;

const DAY: &str = "2026-12-03";
/// The editor saves user steps as a new version of a stored workflow; the
/// "from files" one accepts file steps (the ledger one does not).
const KEY: &str = "daily-audit-files";
const VERSION: i64 = 2;

fn workbooks(dir: &Path) -> (PathBuf, PathBuf) {
    use rust_xlsxwriter::Workbook;

    let mut lines = Workbook::new();
    let sheet = lines.add_worksheet();
    for (col, label) in ["Mã hóa đơn", "Tên hàng", "Tổng tiền hàng"]
        .iter()
        .enumerate()
    {
        sheet
            .write_string(0, u16::try_from(col).unwrap(), *label)
            .unwrap();
    }
    let rows = [
        ("HD1", "Áo", 500_000.0),
        ("HD1", "Quần", 500_000.0),
        ("HD2", "Mũ", 300_000.0),
        ("HD3", "Giày", 150_000.0),
    ];
    for (index, (code, item, total)) in rows.iter().enumerate() {
        let row = u32::try_from(index + 1).unwrap();
        sheet.write_string(row, 0, *code).unwrap();
        sheet.write_string(row, 1, *item).unwrap();
        sheet.write_number(row, 2, *total).unwrap();
    }
    let left = dir.join("hdct.xlsx");
    lines.save(&left).unwrap();

    let mut report = Workbook::new();
    let sheet = report.add_worksheet();
    sheet.write_string(0, 0, "Báo cáo").unwrap();
    let rows = [
        ("HD1", 300_000.0),
        ("HD1", 200_000.0),
        ("HD2", 280_000.0),
        ("CHHD9", 100_000.0),
    ];
    for (index, (code, amount)) in rows.iter().enumerate() {
        let row = u32::try_from(index + 2).unwrap();
        sheet.write_string(row, 1, *code).unwrap();
        sheet.write_number(row, 2, *amount).unwrap();
    }
    let right = dir.join("bc.xlsx");
    report.save(&right).unwrap();
    (left, right)
}

fn check(name: &str, criteria: &Value) -> Value {
    json!({
        "name": name,
        "grain": { "kind": "ROW" },
        "criteria": criteria,
        "combination": { "kind": "EXPRESSION", "expr": { "op": "CRITERION", "id": "c1" } },
        "severity": { "FULL_MATCH": "ERROR", "INSUFFICIENT_DATA": "INFO" },
        "message": "Chênh lệch cần kiểm tra"
    })
}

/// Saves the four definitions as drafts and the workflow as a draft.
fn setup(conn: &mut Connection) {
    let definitions = [
        (
            DefinitionKind::SourceSchema,
            "hdct",
            json!({
                "name": "Hóa đơn chi tiết", "code": "HDCT",
                "sheet": { "kind": "FIRST" },
                "layout": { "kind": "HEADER", "header_row": null },
                "columns": [
                    { "key": "invoice", "label": "Mã hóa đơn", "type": "CODE", "required": true },
                    { "key": "item", "label": "Tên hàng", "type": "TEXT" },
                    { "key": "total", "label": "Tổng tiền hàng", "type": "MONEY", "group_value": true }
                ],
                "group_key": ["invoice"]
            }),
        ),
        (
            DefinitionKind::SourceSchema,
            "bc",
            json!({
                "name": "Báo cáo", "code": "BC",
                "sheet": { "kind": "FIRST" },
                "layout": { "kind": "POSITION", "first_data_row": 3 },
                "columns": [
                    { "key": "code", "letter": "B", "type": "CODE", "required": true },
                    { "key": "amount", "letter": "C", "type": "MONEY" }
                ],
                "group_key": []
            }),
        ),
        (
            DefinitionKind::ReconcileSet,
            "hdct-bc",
            json!({
                "name": "HDCT ↔ BC",
                "keys": [{ "left": "invoice", "right": "code", "trim": true, "ignore_case": false }],
                "left_aggregation": "SUM_BY_KEY",
                "right_aggregation": "SUM_BY_KEY",
                "comparisons": [{ "id": "total", "left": [{ "column": "total" }], "right": [{ "column": "amount" }] }]
            }),
        ),
        (
            DefinitionKind::CriteriaSet,
            "ao",
            check(
                "Có áo",
                &json!([{ "id": "c1", "column": "item", "test": { "op": "CONTAINS_KEYWORD", "keywords": ["áo"] } }]),
            ),
        ),
        (
            DefinitionKind::CriteriaSet,
            "one-side",
            check(
                "Chỉ có ở một bên",
                &json!([{ "id": "c1", "column": "presence", "test": { "op": "IN_LIST", "values": ["LEFT_ONLY", "RIGHT_ONLY"] } }]),
            ),
        ),
    ];
    for (kind, key, definition) in definitions {
        definition_store::save_draft(conn, kind, key, &definition, None)
            .unwrap_or_else(|error| panic!("{key}: {error}"));
    }
    let workflow = json!({
        "schema_version": 1,
        "name": "Kiểm tra tệp Excel",
        "nodes": [
            { "id": "start", "type": "trigger.manual", "params": {} },
            { "id": "lines", "type": "source.excel", "params": { "schema": "hdct", "schema_version": 1 } },
            { "id": "report", "type": "source.excel", "params": { "schema": "bc", "schema_version": 1 } },
            { "id": "pair", "type": "reconcile.tables", "params": { "set": "hdct-bc", "set_version": 1 } },
            { "id": "ao", "type": "check.criteria", "params": { "criteria": "ao", "criteria_version": 1 } },
            { "id": "side", "type": "check.criteria", "params": { "criteria": "one-side", "criteria_version": 1 } },
            { "id": "merge", "type": "flow.merge_findings", "params": {} },
            { "id": "save", "type": "output.store_run", "params": {} }
        ],
        "edges": [
            { "from": { "node": "start", "port": "start" }, "to": { "node": "lines", "port": "start" } },
            { "from": { "node": "start", "port": "start" }, "to": { "node": "report", "port": "start" } },
            { "from": { "node": "lines", "port": "table" }, "to": { "node": "pair", "port": "left" } },
            { "from": { "node": "report", "port": "table" }, "to": { "node": "pair", "port": "right" } },
            { "from": { "node": "lines", "port": "table" }, "to": { "node": "ao", "port": "table" } },
            { "from": { "node": "pair", "port": "table" }, "to": { "node": "side", "port": "reconcile" } },
            { "from": { "node": "ao", "port": "findings" }, "to": { "node": "merge", "port": "findings" } },
            { "from": { "node": "side", "port": "findings" }, "to": { "node": "merge", "port": "findings" } },
            { "from": { "node": "merge", "port": "findings" }, "to": { "node": "save", "port": "findings" } }
        ]
    });
    ensure_builtin_workflows(conn).unwrap();
    let version = save_draft(conn, KEY, &workflow.to_string(), None)
        .unwrap_or_else(|error| panic!("{error:?}"));
    assert_eq!(version, VERSION);
}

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
            definition_store::transition(conn, kind, key, 1, to, None).unwrap();
        }
    }
    activate(conn, KEY, VERSION, None).unwrap();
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
fn excel_steps_run_as_a_trial_with_drafts_then_store_traceable_results() {
    let dir = tempfile::tempdir().unwrap();
    let (left, right) = workbooks(dir.path());
    let mut conn = database();
    setup(&mut conn);
    let files: BTreeMap<String, PathBuf> = [
        ("lines".to_string(), left.clone()),
        ("report".to_string(), right),
    ]
    .into();

    // Drafts: a trial run shows the findings and writes nothing.
    let trial = run_from_editor(&mut conn, KEY, VERSION, DAY, &files).unwrap();
    assert_eq!(trial.mode, RunMode::Trial);
    assert_eq!(trial.status, RunStatus::Completed, "{:?}", trial.nodes);
    assert!(
        trial
            .trial_reasons
            .iter()
            .any(|r| r.contains("Quy trình bản 2"))
    );
    assert!(trial.trial_reasons.iter().any(|r| r.contains("“ao”")));
    assert_eq!(trial.workflow_run_id, None);
    assert_eq!(trial.audit_run_id, None);
    assert_eq!(trial.findings.len(), 3);
    for table in [
        "audit_run",
        "workflow_run",
        "record_outcome",
        "criterion_result",
    ] {
        assert_eq!(
            count(&conn, &format!("SELECT COUNT(*) FROM {table}")),
            0,
            "{table}"
        );
    }

    // Everything active: the run is stored without an invoice batch.
    activate_definitions(&mut conn);
    let real = run_from_editor(&mut conn, KEY, VERSION, DAY, &files).unwrap();
    assert_eq!(real.mode, RunMode::Production);
    assert_eq!(real.trial_reasons, Vec::<String>::new());
    assert_eq!(real.status, RunStatus::Completed, "{:?}", real.nodes);
    assert!(real.workflow_run_id.is_some());
    let run_id = real.audit_run_id.clone().unwrap();
    assert_eq!(summary(&real.findings), summary(&trial.findings));

    let stored = load_run(&conn, &run_id).unwrap();
    assert_eq!(stored.invoice_batch_id, None);
    assert_eq!(stored.keyword_set_version, None);
    assert_eq!(stored.reconcile_profile_version, None);
    let findings: Vec<Finding> = stored.findings.iter().map(|f| f.finding.clone()).collect();
    assert_eq!(summary(&findings), summary(&real.findings));
    assert_eq!(list_runs(&conn, DAY).unwrap().len(), 1);

    // The keyword finding points at row 2 of the file, with the versions used.
    let ao = stored
        .findings
        .iter()
        .find(|f| f.rule_code == "ao")
        .unwrap();
    assert_eq!(ao.severity, Severity::Error);
    assert_eq!(ao.evidence["origin"], "USER_DEFINED");
    assert_eq!(ao.evidence["record"], "Dòng 2");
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
    // Review works on a run without an invoice batch.
    let detail = finding_detail(&conn, &ao.id).unwrap();
    assert!(detail.bill.is_none());
    assert_eq!(detail.run.invoice_file, None);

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
    setup(&mut conn);
    activate_definitions(&mut conn);
    let run = run_from_editor(&mut conn, KEY, VERSION, DAY, &BTreeMap::new()).unwrap();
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
fn a_real_run_follows_the_active_version_and_a_rerun_replays_the_old_one() {
    let dir = tempfile::tempdir().unwrap();
    let (left, right) = workbooks(dir.path());
    let mut conn = database();
    setup(&mut conn);
    activate_definitions(&mut conn);
    let files: BTreeMap<String, PathBuf> =
        [("lines".to_string(), left), ("report".to_string(), right)].into();
    let first = run_from_editor(&mut conn, KEY, VERSION, DAY, &files).unwrap();
    assert_eq!(ao_findings(&first.findings), [("Dòng 2".to_string(), 1)]);

    // Version 2 looks for "quần"; activating it retires version 1. The step
    // still names version 1, but a real run uses the active one.
    let v2 = check(
        "Có quần",
        &json!([{ "id": "c1", "column": "item", "test": { "op": "CONTAINS_KEYWORD", "keywords": ["quần"] } }]),
    );
    let version =
        definition_store::save_draft(&mut conn, DefinitionKind::CriteriaSet, "ao", &v2, None)
            .unwrap();
    assert_eq!(version, 2);
    for to in [
        DefinitionStatus::Validated,
        DefinitionStatus::Approved,
        DefinitionStatus::Active,
    ] {
        definition_store::transition(
            &mut conn,
            DefinitionKind::CriteriaSet,
            "ao",
            2,
            to,
            Some("Đổi từ khóa"),
        )
        .unwrap();
    }
    let second = run_from_editor(&mut conn, KEY, VERSION, DAY, &files).unwrap();
    assert_eq!(
        second.mode,
        RunMode::Production,
        "{:?}",
        second.trial_reasons
    );
    assert_eq!(ao_findings(&second.findings), [("Dòng 3".to_string(), 2)]);

    // Running the first run again uses what it used, though v1 is retired.
    let again = rerun(&mut conn, first.workflow_run_id.as_ref().unwrap()).unwrap();
    let again: Vec<Finding> = again
        .run
        .findings
        .iter()
        .map(|f| f.finding.clone())
        .collect();
    assert_eq!(ao_findings(&again), [("Dòng 2".to_string(), 1)]);

    // Going back to version 1 (DEPRECATED → ACTIVE) retires version 2.
    definition_store::transition(
        &mut conn,
        DefinitionKind::CriteriaSet,
        "ao",
        1,
        DefinitionStatus::Active,
        None,
    )
    .unwrap();
    let statuses: Vec<(i64, DefinitionStatus)> =
        definition_store::versions(&conn, DefinitionKind::CriteriaSet, "ao")
            .unwrap()
            .into_iter()
            .map(|v| (v.version, v.status))
            .collect();
    assert_eq!(
        statuses,
        [
            (2, DefinitionStatus::Deprecated),
            (1, DefinitionStatus::Active)
        ]
    );
    let third = run_from_editor(&mut conn, KEY, VERSION, DAY, &files).unwrap();
    assert_eq!(ao_findings(&third.findings), [("Dòng 2".to_string(), 1)]);
}
