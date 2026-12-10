//! WF-104 (CR-008 §3, phần A): a reconcile set may report the keys found on
//! one side only, one finding per key, with the side's severity and the
//! source rows of the key. Synthetic tables; the counts follow the approved
//! CR, not an accounting rule.

mod common;

use std::collections::BTreeMap;
use std::fmt::Write;
use std::path::PathBuf;

use audit_core::definition_store::{self, DefinitionKind};
use audit_core::reconcile_tables::{
    Aggregation, KeyPair, MissingReport, ReconcileSet, Side, reconcile,
};
use audit_core::repository::{load_reconcile_results, load_run};
use audit_core::user_steps::{DefRef, FileRef, UserReconciled, missing_findings};
use audit_core::workflow_store::{check_with_definitions, create_workflow, run_from_editor};
use audit_core::{Finding, Severity};
use import_engine::source_schema::{ColumnSpec, ColumnType};
use import_engine::source_table::{CellValue, TableCell, TableRecord};
use serde_json::{Value, json};
use sha2::Digest;
use workflow_engine::execute::RunStatus;

fn column(key: &str) -> ColumnSpec {
    ColumnSpec {
        key: key.into(),
        label: Some(key.into()),
        letter: None,
        data_type: ColumnType::Code,
        required: false,
        group_value: false,
    }
}

/// A record keyed `code` (blank = keyless); `group_rows` as an order-table
/// record spanning several lines.
fn record(row: u32, code: &str, group_rows: &[u32]) -> TableRecord {
    let cell = TableCell {
        raw: Some(code.into()),
        value: if code.is_empty() {
            CellValue::Missing
        } else {
            CellValue::Text(code.into())
        },
        column: "A".into(),
        row: None,
    };
    TableRecord {
        row,
        cells: BTreeMap::from([("code".to_string(), cell)]),
        group_rows: group_rows.to_vec(),
    }
}

fn file(name: &str, schema: &str) -> FileRef {
    FileRef {
        file_name: name.into(),
        sha256: "a".repeat(64),
        sheet: "Sheet1".into(),
        schema: DefRef {
            key: schema.into(),
            version: 1,
            sha256: "b".repeat(64),
        },
    }
}

fn set(missing: MissingReport, left: Aggregation) -> ReconcileSet {
    ReconcileSet {
        name: "HDCT ↔ BC".into(),
        keys: vec![KeyPair {
            left: "code".into(),
            right: "code".into(),
            trim: true,
            ignore_case: false,
        }],
        left_aggregation: left,
        right_aggregation: Aggregation::SumByKey,
        comparisons: Vec::new(),
        left_table: None,
        right_table: None,
        missing,
    }
}

/// Left (order table): HD1 (rows 2–3), HD3 (rows 5–7, left only), a keyless
/// order (row 8). Right: HD1 (row 4), CHHD9 (rows 5 and 6, right only), a
/// keyless row (7).
fn reconciled(missing: MissingReport) -> UserReconciled {
    let columns = vec![column("code")];
    let left = vec![
        record(2, "HD1", &[2, 3]),
        record(5, "HD3", &[5, 6, 7]),
        record(8, "", &[8, 9]),
    ];
    let right = vec![
        record(4, "HD1", &[]),
        record(5, "CHHD9", &[]),
        record(6, "CHHD9", &[]),
        record(7, " ", &[]),
    ];
    let definition = set(missing, Aggregation::None);
    let table = reconcile(
        &definition,
        Side {
            columns: &columns,
            records: &left,
        },
        Side {
            columns: &columns,
            records: &right,
        },
    )
    .unwrap();
    assert_eq!(table.keyless_left, vec![8, 9]);
    assert_eq!(table.keyless_right, vec![7]);
    UserReconciled {
        node: "pair".into(),
        set: DefRef {
            key: "hdct-bc".into(),
            version: 2,
            sha256: "c".repeat(64),
        },
        columns: definition.table_columns(&columns),
        definition,
        table,
        left: file("hdct.xlsx", "hdct"),
        right: file("bc.xlsx", "bc"),
        left_name: "Hóa đơn chi tiết".into(),
        right_name: "Báo cáo cuối ngày".into(),
        comparison_names: std::collections::BTreeMap::new(),
    }
}

fn both(left: Severity, right: Severity) -> MissingReport {
    MissingReport {
        left_only: Some(left),
        right_only: Some(right),
    }
}

#[test]
fn one_finding_per_one_sided_key_with_its_source_rows() {
    let input = reconciled(both(Severity::Warning, Severity::Error));
    let (findings, outcomes) = missing_findings(&input);
    assert_eq!(findings.len(), 2, "keyless rows are not reported");
    let by_reason: BTreeMap<&str, &Finding> = findings
        .iter()
        .map(|f| (f.evidence["reason_code"].as_str().unwrap(), f))
        .collect();

    let left = by_reason["LEFT_ONLY"];
    assert_eq!(left.severity, Severity::Warning);
    assert_eq!(left.rule_code, "hdct-bc");
    assert_eq!(left.evidence["key"], json!(["HD3"]));
    assert_eq!(left.evidence["origin"], "USER_DEFINED");
    assert_eq!(left.evidence["node"], "pair");
    assert_eq!(left.evidence["reconcile_set"]["version"], 2);
    assert_eq!(left.evidence["found_in"], "Hóa đơn chi tiết");
    assert_eq!(left.evidence["missing_in"], "Báo cáo cuối ngày");
    // Every line of the order, from the order table's source rows.
    let source = &left.evidence["sources"][0];
    assert_eq!(source["rows"], json!([5, 6, 7]));
    assert_eq!(source["file_name"], "hdct.xlsx");
    assert_eq!(source["sheet"], "Sheet1");
    assert_eq!(source["schema"]["key"], "hdct");
    assert_eq!(
        left.message,
        "Đơn HD3 có ở Hóa đơn chi tiết nhưng không thấy ở Báo cáo cuối ngày — cần xác minh với chứng từ nguồn"
    );

    let right = by_reason["RIGHT_ONLY"];
    assert_eq!(right.severity, Severity::Error);
    assert_eq!(right.evidence["key"], json!(["CHHD9"]));
    assert_eq!(right.evidence["sources"][0]["rows"], json!([5, 6]));
    assert_eq!(right.evidence["sources"][0]["file_name"], "bc.xlsx");
    assert_eq!(right.evidence["found_in"], "Báo cáo cuối ngày");

    // One outcome per table row; the reported ones point at their finding.
    assert_eq!(outcomes.len(), 3);
    let flagged: Vec<(Value, Option<Severity>)> = outcomes
        .iter()
        .filter(|o| o.has_finding)
        .map(|o| (o.record_ref.clone(), o.severity))
        .collect();
    assert_eq!(
        flagged,
        vec![
            (json!({ "key": ["HD3"] }), Some(Severity::Warning)),
            (json!({ "key": ["CHHD9"] }), Some(Severity::Error)),
        ]
    );
    for finding in &findings {
        assert!(
            outcomes
                .iter()
                .any(|o| o.record_ref == finding.evidence["record_ref"])
        );
    }
}

#[test]
fn a_side_left_off_reports_nothing() {
    let only_right = MissingReport {
        left_only: None,
        right_only: Some(Severity::Info),
    };
    let (findings, _) = missing_findings(&reconciled(only_right));
    assert_eq!(findings.len(), 1);
    assert_eq!(findings[0].evidence["reason_code"], "RIGHT_ONLY");
    assert_eq!(findings[0].severity, Severity::Info);

    let (findings, outcomes) = missing_findings(&reconciled(MissingReport::default()));
    assert_eq!(findings.len(), 0);
    assert!(
        outcomes
            .iter()
            .all(|o| !o.has_finding && o.severity.is_none())
    );
}

#[test]
fn a_duplicate_one_sided_key_is_one_finding_and_stays_a_duplicate() {
    let columns = vec![column("code")];
    let left = vec![record(2, "HD7", &[]), record(3, "HD7", &[])];
    let right: Vec<TableRecord> = Vec::new();
    let definition = set(
        both(Severity::Warning, Severity::Warning),
        Aggregation::None,
    );
    let table = reconcile(
        &definition,
        Side {
            columns: &columns,
            records: &left,
        },
        Side {
            columns: &columns,
            records: &right,
        },
    )
    .unwrap();
    assert!(table.rows[0].left_duplicate);
    let mut input = reconciled(MissingReport::default());
    input.definition = definition;
    input.table = table;
    let (findings, _) = missing_findings(&input);
    assert_eq!(findings.len(), 1);
    assert_eq!(findings[0].evidence["sources"][0]["rows"], json!([2, 3]));
}

/// A set saved before WF-104 reads, writes and hashes as it did.
#[test]
fn an_old_set_keeps_its_content_and_hash() {
    let old = json!({
        "name": "HDCT ↔ BC",
        "keys": [{ "left": "invoice", "right": "code", "trim": true, "ignore_case": false }],
        "left_aggregation": "SUM_BY_KEY",
        "right_aggregation": "SUM_BY_KEY",
        "comparisons": [{ "id": "total", "left": [{ "column": "total", "negate": false }], "right": [{ "column": "amount", "negate": false }], "blank_as": "UNKNOWN" }]
    });
    let parsed: ReconcileSet = serde_json::from_value(old.clone()).unwrap();
    assert!(parsed.missing.is_off());
    assert_eq!(serde_json::to_value(&parsed).unwrap(), old);
    // Both sides off is the same as absent.
    let mut off = old.clone();
    off["missing"] = json!({});
    let off: ReconcileSet = serde_json::from_value(off).unwrap();
    assert_eq!(serde_json::to_value(&off).unwrap(), old);

    let canonical =
        definition_store::validate_definition(DefinitionKind::ReconcileSet, &old).unwrap();
    assert_eq!(canonical, old);
    let mut conn = common::database();
    definition_store::save_draft(&mut conn, DefinitionKind::ReconcileSet, "s", &old, None).unwrap();
    let stored = definition_store::load(&conn, DefinitionKind::ReconcileSet, "s", 1).unwrap();
    assert_eq!(stored.definition, old);
    let expected = sha2::Sha256::digest(old.to_string().as_bytes())
        .iter()
        .fold(String::new(), |mut hex, b| {
            let _ = write!(hex, "{b:02x}");
            hex
        });
    assert_eq!(stored.sha256, expected);

    // The severity chosen is kept.
    let mut on = old;
    on["missing"] = json!({ "right_only": "ERROR" });
    let on: ReconcileSet = serde_json::from_value(on).unwrap();
    assert_eq!(on.missing.right_only, Some(Severity::Error));
    assert_eq!(on.missing.left_only, None);
}

/// The common workflow with the reconcile set's version 2 (it reports
/// one-sided keys) and, when `connected`, its findings port into the merge.
fn missing_workflow(connected: bool) -> Value {
    let mut workflow = common::user_workflow_definition();
    workflow["nodes"][3]["params"]["set_version"] = json!(2);
    if connected {
        workflow["edges"].as_array_mut().unwrap().push(json!({
            "from": { "node": "pair", "port": "findings" },
            "to": { "node": "merge", "port": "findings" }
        }));
    }
    workflow
}

fn save_missing_set(conn: &mut rusqlite::Connection) {
    common::save_user_definitions(conn);
    let set = json!({
        "name": "HDCT ↔ BC",
        "keys": [{ "left": "invoice", "right": "code", "trim": true, "ignore_case": false }],
        "left_aggregation": "NONE",
        "right_aggregation": "SUM_BY_KEY",
        "left_table": "ORDER",
        "comparisons": [{ "id": "total", "left": [{ "column": "total" }], "right": [{ "column": "amount" }] }],
        "missing": { "left_only": "WARNING", "right_only": "ERROR" }
    });
    assert_eq!(
        definition_store::save_draft(conn, DefinitionKind::ReconcileSet, "hdct-bc", &set, None)
            .unwrap(),
        2
    );
}

#[test]
fn an_unconnected_findings_port_is_a_problem_when_the_set_reports() {
    let mut conn = common::database();
    save_missing_set(&mut conn);
    let problems = check_with_definitions(&conn, &missing_workflow(false).to_string());
    let codes: Vec<(&str, Option<&str>)> = problems
        .iter()
        .map(|p| (p.code, p.node.as_deref()))
        .collect();
    assert_eq!(codes, vec![("FINDINGS_NOT_STORED", Some("pair"))]);
    assert!(create_workflow(&conn, "x", &missing_workflow(false).to_string()).is_err());
    assert_eq!(
        check_with_definitions(&conn, &missing_workflow(true).to_string()).len(),
        0
    );

    // The set's version 1 reports nothing: the old workflow is fine as is.
    assert_eq!(
        check_with_definitions(&conn, &common::user_workflow_definition().to_string()).len(),
        0
    );
}

#[test]
fn reconcile_findings_are_stored_through_merge_and_store() {
    let dir = tempfile::tempdir().unwrap();
    let (left, right) = common::user_workbooks(dir.path());
    let mut conn = common::database();
    save_missing_set(&mut conn);
    let key = create_workflow(&conn, "Đơn thiếu", &missing_workflow(true).to_string())
        .unwrap_or_else(|error| panic!("{error:?}"));
    let files: BTreeMap<String, PathBuf> = common::user_files(&left, &right);
    let run = run_from_editor(&mut conn, &key, 1, "2026-12-03", &files).unwrap();
    assert_eq!(run.status, RunStatus::Completed, "{:?}", run.nodes);
    // CR-022: the editor sees each reconcile step's table, as the stored run keeps it.
    assert_eq!(run.reconciles.len(), 1);
    assert_ne!(run.reconciles[0].table.rows.len(), 0);

    let stored = load_run(&conn, run.audit_run_id.as_ref().unwrap()).unwrap();
    let mut missing: Vec<(String, Severity, String, Value)> = stored
        .findings
        .iter()
        .filter(|f| f.rule_code == "hdct-bc")
        .map(|f| {
            (
                f.evidence["reason_code"].as_str().unwrap().to_string(),
                f.severity,
                f.evidence["record"].as_str().unwrap().to_string(),
                f.evidence["sources"][0]["rows"].clone(),
            )
        })
        .collect();
    missing.sort_by(|a, b| a.0.cmp(&b.0));
    assert_eq!(
        missing,
        vec![
            (
                "LEFT_ONLY".to_string(),
                Severity::Warning,
                "HD3".to_string(),
                json!([5])
            ),
            (
                "RIGHT_ONLY".to_string(),
                Severity::Error,
                "CHHD9".to_string(),
                json!([6])
            ),
        ]
    );
    // The check on the same table still makes its own findings.
    assert_eq!(
        stored
            .findings
            .iter()
            .filter(|f| f.rule_code == "one-side")
            .count(),
        2
    );

    // record_outcome: one RECONCILE_SET row per key, the two one-sided ones
    // pointing at their stored finding with its severity.
    let count = |sql: &str| -> i64 { conn.query_row(sql, [], |row| row.get(0)).unwrap() };
    assert_eq!(
        count("SELECT COUNT(*) FROM record_outcome WHERE def_kind = 'RECONCILE_SET'"),
        4
    );
    assert_eq!(
        count(
            "SELECT COUNT(*) FROM record_outcome o JOIN audit_finding f ON f.id = o.finding_id
             WHERE o.def_kind = 'RECONCILE_SET' AND f.audit_run_id = o.audit_run_id
               AND o.severity IS NOT NULL"
        ),
        2
    );
}

/// A workflow saved before its set turned reporting on (no pinned set
/// version, findings port unconnected): the run fails the reconcile step
/// with `FINDINGS_NOT_STORED` instead of dropping its findings; nothing
/// that depends on it is stored.
#[test]
fn a_set_that_starts_reporting_after_the_save_fails_the_run_step() {
    let dir = tempfile::tempdir().unwrap();
    let (left, right) = common::user_workbooks(dir.path());
    let mut conn = common::database();
    common::save_user_definitions(&mut conn);
    let mut workflow = common::user_workflow_definition();
    workflow["nodes"][3]["params"]
        .as_object_mut()
        .unwrap()
        .remove("set_version");
    let key = create_workflow(&conn, "Đơn thiếu sau", &workflow.to_string())
        .unwrap_or_else(|error| panic!("{error:?}"));
    // Version 2 of the set reports one-sided keys; the workflow is unchanged.
    let mut set: Value = definition_store::load(&conn, DefinitionKind::ReconcileSet, "hdct-bc", 1)
        .unwrap()
        .definition;
    set["missing"] = json!({ "right_only": "WARNING" });
    assert_eq!(
        definition_store::save_draft(
            &mut conn,
            DefinitionKind::ReconcileSet,
            "hdct-bc",
            &set,
            None
        )
        .unwrap(),
        2
    );

    let files: BTreeMap<String, PathBuf> = common::user_files(&left, &right);
    let run = run_from_editor(&mut conn, &key, 1, "2026-12-03", &files).unwrap();
    // Logged as PARTIAL: the merge keeps the independent keyword check (by
    // design, one failed step does not hide independent findings) and names
    // the steps it missed.
    assert_eq!(run.status, RunStatus::Partial, "{:?}", run.nodes);
    let pair = run.nodes.iter().find(|n| n.node_id == "pair").unwrap();
    assert_eq!(pair.error_code.as_deref(), Some("FINDINGS_NOT_STORED"));
    let side = run.nodes.iter().find(|n| n.node_id == "side").unwrap();
    assert!(side.skip.is_some(), "{side:?}");
    let merge = run.nodes.iter().find(|n| n.node_id == "merge").unwrap();
    assert_eq!(merge.missing_inputs, vec!["side".to_string()]);
    // Nothing of the reconcile step or of the check on its table is stored.
    let count = |sql: &str| -> i64 { conn.query_row(sql, [], |row| row.get(0)).unwrap() };
    assert_eq!(
        count("SELECT COUNT(*) FROM audit_finding WHERE rule_code IN ('hdct-bc', 'one-side')"),
        0
    );
    assert_eq!(
        count("SELECT COUNT(*) FROM record_outcome WHERE def_kind = 'RECONCILE_SET'"),
        0
    );
    assert_eq!(
        count("SELECT COUNT(*) FROM audit_finding WHERE rule_code = 'ao'"),
        1
    );
}

/// WF-093: the reconciliation table is stored once with the run, though
/// both the reconcile step and a check on it carry it to the store; it keeps
/// each comparison's values and the source rows on both sides. An older run
/// without the table loads an empty list.
#[test]
fn the_reconcile_table_is_stored_once_with_its_values_and_source_rows() {
    let dir = tempfile::tempdir().unwrap();
    let (left, right) = common::user_workbooks(dir.path());
    let mut conn = common::database();
    save_missing_set(&mut conn);
    let key = create_workflow(&conn, "Đơn thiếu", &missing_workflow(true).to_string())
        .unwrap_or_else(|error| panic!("{error:?}"));
    let files: BTreeMap<String, PathBuf> = common::user_files(&left, &right);
    let run = run_from_editor(&mut conn, &key, 1, "2026-12-03", &files).unwrap();
    let run_id = run.audit_run_id.unwrap();

    let tables = load_reconcile_results(&conn, &run_id).unwrap();
    assert_eq!(tables.len(), 1, "one table per reconcile step");
    let stored = &tables[0];
    assert_eq!(
        (
            stored.node_id.as_str(),
            stored.def_key.as_str(),
            stored.def_version
        ),
        ("pair", "hdct-bc", 2)
    );
    assert!(stored.left["file_name"].is_string() && stored.left["sheet"].is_string());
    assert!(stored.right["sha256"].is_string());
    let rows = stored.table["rows"].as_array().unwrap();
    assert_eq!(rows.len(), 4, "one row per key");
    let only_right = rows
        .iter()
        .find(|row| row["presence"] == "RIGHT_ONLY")
        .unwrap();
    assert_eq!(only_right["key"], json!(["CHHD9"]));
    assert_eq!(only_right["right_rows"], json!([6]));
    let both = rows.iter().find(|row| row["presence"] == "BOTH").unwrap();
    let comparison = &both["comparisons"][0];
    assert_eq!(comparison["id"], "total");
    assert!(comparison["left"]["kind"].is_string() && comparison["truth"].is_string());

    assert_eq!(
        load_reconcile_results(&conn, "no-such-run").unwrap(),
        vec![]
    );
}
