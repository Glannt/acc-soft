//! CR-023 §3.3: "Lọc bảng" keeps the columns and lines asked for, never
//! changes a value, keeps each line's source row, and feeds a check.

mod common;

use std::collections::BTreeMap;

use audit_core::workflow_store::{create_workflow, run_draft};
use common::{save_user_definitions, user_files, user_workbooks};
use serde_json::{Value, json};
use workflow_engine::execute::RunStatus;

const DAY: &str = "2026-12-03";

/// Tệp Excel `lines` → Lọc bảng `keep` → Kiểm tra "Có áo".
fn filtered(params: &Value) -> Value {
    json!({
        "schema_version": 1,
        "name": "Lọc rồi kiểm tra",
        "nodes": [
            { "id": "start", "type": "trigger.manual", "params": {}, "position": { "x": 0, "y": 0 } },
            { "id": "lines", "type": "source.excel", "params": { "schema": "hdct", "schema_version": 1 }, "position": { "x": 200, "y": 0 } },
            { "id": "keep", "type": "table.filter", "params": params, "position": { "x": 400, "y": 0 } },
            { "id": "ao", "type": "check.criteria", "params": { "criteria": "ao", "criteria_version": 1 }, "position": { "x": 600, "y": 0 } }
        ],
        "edges": [
            { "from": { "node": "start", "port": "start" }, "to": { "node": "lines", "port": "start" } },
            { "from": { "node": "lines", "port": "table" }, "to": { "node": "keep", "port": "table" } },
            { "from": { "node": "keep", "port": "table" }, "to": { "node": "ao", "port": "table" } }
        ]
    })
}

fn node<'a>(
    run: &'a audit_core::workflow_store::EditorRun,
    id: &str,
) -> &'a workflow_engine::execute::NodeRun {
    run.nodes.iter().find(|n| n.node_id == id).unwrap()
}

#[test]
fn a_filter_keeps_lines_by_value_and_the_check_sees_only_those() {
    let dir = tempfile::tempdir().unwrap();
    let (left, right) = user_workbooks(dir.path());
    let mut conn = common::database();
    save_user_definitions(&mut conn);
    let files = user_files(&left, &right);

    // Every line of HD1 (Áo, Quần): the check finds the "Áo" line, row 2.
    let hd1 = filtered(
        &json!({ "columns": ["invoice", "item"], "row_column": "invoice", "row_values": [" hd1 "] }),
    );
    let run = run_draft(&mut conn, &hd1.to_string(), DAY, &files).unwrap();
    assert_eq!(run.status, RunStatus::Completed, "{:?}", run.nodes);
    assert_eq!(
        (
            node(&run, "keep").records_in,
            node(&run, "keep").records_out
        ),
        (4, 2)
    );
    assert_eq!(run.findings.len(), 1);
    assert_eq!(run.findings[0].evidence["sources"][0]["rows"], json!([2]));
    // The run shows what the step kept: its columns and lines, with their rows.
    let shown = &run.filters[0];
    assert_eq!(shown.node_id, "keep");
    let keys: Vec<_> = shown.columns.iter().map(|c| c.key.as_str()).collect();
    assert_eq!(keys, ["invoice", "item"]);
    assert_eq!((shown.total, shown.rows.len()), (2, 2));
    assert_eq!(shown.rows[0].row, 2);
    assert!(
        shown.rows[0]
            .cells
            .keys()
            .all(|k| k == "invoice" || k == "item")
    );

    // The check step shows its input lines and every record's result, passed ones too.
    let check = run.check_tables.iter().find(|t| t.node_id == "ao").unwrap();
    assert_eq!(check.input.as_ref().map(|t| t.total), Some(2));
    assert_eq!(check.total, 2);
    assert_eq!(check.results.iter().filter(|r| r.has_finding).count(), 1);

    // Only HD2: no "Áo", nothing found.
    let hd2 =
        filtered(&json!({ "columns": ["item"], "row_column": "invoice", "row_values": ["HD2"] }));
    let run = run_draft(&mut conn, &hd2.to_string(), DAY, &files).unwrap();
    assert_eq!(node(&run, "keep").records_out, 1);
    assert_eq!(run.findings.len(), 0);
}

#[test]
fn dropping_a_column_the_check_reads_stops_the_check_and_unknown_columns_stop_the_filter() {
    let dir = tempfile::tempdir().unwrap();
    let (left, right) = user_workbooks(dir.path());
    let mut conn = common::database();
    save_user_definitions(&mut conn);
    let files = user_files(&left, &right);

    let no_item = filtered(&json!({ "columns": ["invoice", "total"] }));
    let run = run_draft(&mut conn, &no_item.to_string(), DAY, &files).unwrap();
    assert_eq!(node(&run, "keep").error_code, None);
    assert_eq!(
        node(&run, "ao").error_code.as_deref(),
        Some("DEFINITION_COLUMNS_MISMATCH")
    );

    let unknown = filtered(&json!({ "columns": ["nope"] }));
    let run = run_draft(&mut conn, &unknown.to_string(), DAY, &files).unwrap();
    assert_eq!(
        node(&run, "keep").error_code.as_deref(),
        Some("FILTER_COLUMN_UNKNOWN")
    );

    let half = filtered(&json!({ "columns": ["item"], "row_column": "invoice" }));
    let run = run_draft(&mut conn, &half.to_string(), DAY, &files).unwrap();
    assert_eq!(
        node(&run, "keep").error_code.as_deref(),
        Some("FILTER_ROWS_INCOMPLETE")
    );
}

#[test]
fn a_workflow_with_a_filter_step_is_saved_and_stored_like_any_other() {
    let dir = tempfile::tempdir().unwrap();
    let (left, right) = user_workbooks(dir.path());
    let mut conn = common::database();
    save_user_definitions(&mut conn);
    let definition = filtered(&json!({ "columns": ["invoice", "item"] }));
    let key = create_workflow(&conn, "LOCAL_USER", "Có lọc", &definition.to_string()).unwrap();
    let files: BTreeMap<_, _> = user_files(&left, &right);
    let run =
        audit_core::workflow_store::run_from_editor(&mut conn, &key, 1, DAY, &files, true).unwrap();
    assert_eq!(run.status, RunStatus::Completed, "{:?}", run.nodes);
    assert!(run.audit_run_id.is_some());
}
