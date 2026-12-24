//! CR-038 §3.2: a "Tệp Excel" read with the end-of-day preset gives several
//! tables; each later step reads the one named by its `table` parameter, or
//! "Chứng từ" when none is named. A name not in the file fails the step with
//! `TABLE_UNKNOWN`. Synthetic workbook; counts and codes only.

mod common;

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

use audit_core::definition_store::{self, DefinitionKind};
use audit_core::workflow_store::{create_workflow, run_from_editor};
use import_engine::source_schema::{Layout, SheetSelector, SourceSchema, default_daily_tables};
use rust_xlsxwriter::Workbook;
use serde_json::json;
use workflow_engine::execute::{NodeRunStatus, RunStatus};

fn report(dir: &Path) -> PathBuf {
    let mut workbook = Workbook::new();
    let sheet = workbook.add_worksheet();
    sheet.write_string(4, 1, "Ngày bán:  03/12/2026").unwrap();
    sheet.write_string(9, 1, "Mã chứng từ").unwrap();
    sheet.write_string(11, 1, "Hóa đơn: 2").unwrap();
    sheet.write_number(11, 12, 300.0).unwrap();
    sheet.write_string(12, 1, "TM").unwrap();
    sheet.write_number(12, 12, 300.0).unwrap();
    for (row, code) in [(13, "HD1"), (14, "HD2")] {
        sheet.write_string(row, 1, code).unwrap();
        sheet.write_number(row, 10, 1.0).unwrap();
        sheet.write_number(row, 12, 150.0).unwrap();
    }
    let path = dir.join("bc.xlsx");
    workbook.save(&path).unwrap();
    path
}

fn schema() -> SourceSchema {
    SourceSchema {
        name: "Báo cáo cuối ngày".into(),
        code: "BC".into(),
        sheet: SheetSelector::First,
        layout: Layout::KiotvietDailyReport,
        row_filter: None,
        columns: Vec::new(),
        tables: None,
        payment_methods: None,
    }
}

fn filter(id: &str, table: Option<&str>, y: i64) -> serde_json::Value {
    let mut params = json!({ "columns": ["record_type", "payment_method", "gross_amount"] });
    if let Some(table) = table {
        params["table"] = json!(table);
    }
    json!({ "id": id, "type": "table.filter", "params": params, "position": { "x": 440, "y": y } })
}

#[test]
fn each_step_reads_the_table_it_names() {
    let dir = tempfile::tempdir().unwrap();
    let file = report(dir.path());
    let mut conn = common::database();
    definition_store::save_draft(
        &mut conn,
        "LOCAL_USER",
        DefinitionKind::SourceSchema,
        "bc",
        &serde_json::to_value(schema()).unwrap(),
        None,
    )
    .unwrap();
    let mut documents = filter("documents", None, 0);
    documents["params"]["columns"] = json!(["document_code", "gross_amount"]);
    let workflow = json!({
        "schema_version": 1,
        "name": "Bảng của báo cáo",
        "nodes": [
            { "id": "start", "type": "trigger.manual", "params": {}, "position": { "x": 0, "y": 0 } },
            { "id": "report", "type": "source.excel", "params": { "schema": "bc", "schema_version": 1 }, "position": { "x": 220, "y": 0 } },
            documents,
            filter("methods", Some("payment_totals"), 120),
            filter("unknown", Some("no_such_table"), 240)
        ],
        "edges": [
            { "from": { "node": "start", "port": "start" }, "to": { "node": "report", "port": "start" } },
            { "from": { "node": "report", "port": "table" }, "to": { "node": "documents", "port": "table" } },
            { "from": { "node": "report", "port": "table" }, "to": { "node": "methods", "port": "table" } },
            { "from": { "node": "report", "port": "table" }, "to": { "node": "unknown", "port": "table" } }
        ]
    });
    let key = create_workflow(&conn, "LOCAL_USER", "Bảng", &workflow.to_string()).unwrap();
    let files = BTreeMap::from([("report".to_string(), vec![file])]);
    let run = run_from_editor(&mut conn, &key, 1, "2026-12-03", &files, false).unwrap();
    let node = |id: &str| run.nodes.iter().find(|n| n.node_id == id).unwrap();

    // Two documents, one section total and one method: four rows read.
    assert_eq!(node("report").records_out, 4);
    // No `table`: documents.
    assert_eq!(node("documents").status, NodeRunStatus::Succeeded);
    assert_eq!(node("documents").records_out, 2);
    // `payment_totals`: the "TM" row only.
    assert_eq!(node("methods").status, NodeRunStatus::Succeeded);
    assert_eq!(node("methods").records_out, 1);
    let methods = run.filters.iter().find(|f| f.node_id == "methods").unwrap();
    assert!(methods.columns.iter().any(|c| c.key == "payment_method"));
    // A name not in the file.
    assert_eq!(node("unknown").status, NodeRunStatus::Failed);
    assert_eq!(node("unknown").error_code.as_deref(), Some("TABLE_UNKNOWN"));
    assert_eq!(run.status, RunStatus::Partial);
}

/// Review of CR-038: with "Chứng từ" turned off, a step naming no table must
/// not fall to the next table in use (same column keys, other rows).
#[test]
fn no_table_named_with_documents_off_fails() {
    let dir = tempfile::tempdir().unwrap();
    let file = report(dir.path());
    let mut conn = common::database();
    let mut tables = default_daily_tables();
    tables[0].enabled = false;
    let schema = SourceSchema {
        tables: Some(tables),
        ..schema()
    };
    definition_store::save_draft(
        &mut conn,
        "LOCAL_USER",
        DefinitionKind::SourceSchema,
        "bc",
        &serde_json::to_value(schema).unwrap(),
        None,
    )
    .unwrap();
    let workflow = json!({
        "schema_version": 1,
        "name": "Chứng từ tắt",
        "nodes": [
            { "id": "start", "type": "trigger.manual", "params": {}, "position": { "x": 0, "y": 0 } },
            { "id": "report", "type": "source.excel", "params": { "schema": "bc", "schema_version": 1 }, "position": { "x": 220, "y": 0 } },
            filter("plain", None, 0)
        ],
        "edges": [
            { "from": { "node": "start", "port": "start" }, "to": { "node": "report", "port": "start" } },
            { "from": { "node": "report", "port": "table" }, "to": { "node": "plain", "port": "table" } }
        ]
    });
    let key = create_workflow(&conn, "LOCAL_USER", "Tắt", &workflow.to_string()).unwrap();
    let files = BTreeMap::from([("report".to_string(), vec![file])]);
    let run = run_from_editor(&mut conn, &key, 1, "2026-12-03", &files, false).unwrap();
    let plain = run.nodes.iter().find(|n| n.node_id == "plain").unwrap();
    assert_eq!(plain.status, NodeRunStatus::Failed);
    assert_eq!(plain.error_code.as_deref(), Some("TABLE_UNKNOWN"));
}
