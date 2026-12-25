//! CR-034 "Tính tổng" (`table.totals`): totals of Tiền / Số lượng columns over
//! one or two tables; a blank or invalid cell leaves a total unknown, never 0;
//! a table without lines sums to 0 and is listed (Q-34.2 pending); the check
//! after it cites both files. Synthetic tables; the expected values follow
//! from the cells below, not from accounting rules (no golden fixture yet,
//! TOT-008).

mod common;

use std::collections::BTreeMap;

use audit_core::definition_store::{self, DefinitionKind};
use audit_core::user_steps::{
    DefRef, FileRef, TotalColumn, TotalSide, TotalSpec, UserTable, totals_table,
};
use audit_core::workflow_store::run_draft;
use common::{criteria_check, save_user_definitions, user_files, user_workbooks};
use import_engine::source_schema::{ColumnSpec, ColumnType, SourceSchema};
use import_engine::source_table::{CellValue, SourceTable, TableCell, TableRecord};
use serde_json::{Value, json};
use workflow_engine::execute::RunStatus;

fn column(key: &str, data_type: ColumnType) -> ColumnSpec {
    ColumnSpec {
        key: key.into(),
        label: Some(key.into()),
        letter: None,
        data_type,
        required: false,
    }
}

fn record(row: u32, cells: &[(&str, CellValue)]) -> TableRecord {
    TableRecord {
        row: row.into(),
        cells: cells
            .iter()
            .map(|(key, value)| {
                (
                    (*key).to_string(),
                    TableCell {
                        raw: None,
                        value: value.clone(),
                        column: "A".into(),
                        row: None,
                    },
                )
            })
            .collect::<BTreeMap<_, _>>(),
        group_rows: Vec::new(),
        parts: Vec::new(),
    }
}

fn user_table(name: &str, columns: Vec<ColumnSpec>, records: Vec<TableRecord>) -> UserTable {
    let schema: SourceSchema = serde_json::from_value(json!({
        "name": name, "code": name,
        "sheet": { "kind": "FIRST" },
        "layout": { "kind": "HEADER", "header_row": null },
        "columns": columns,
    }))
    .unwrap();
    UserTable {
        files: vec![FileRef {
            file_name: format!("{name}.xlsx"),
            sha256: name.repeat(64).chars().take(64).collect(),
            sheet: "Sheet1".into(),
            schema: DefRef {
                key: name.into(),
                version: 1,
                sha256: "s".repeat(64),
            },
        }],
        schema,
        columns,
        table: SourceTable {
            sheet: "Sheet1".into(),
            header_row: Some(1),
            records,
            blank_rows: 0,
            filtered_rows: 0,
            issues: Vec::new(),
        },
        group_by: Vec::new(),
        parts: Vec::new(),
    }
}

/// HDCT: line amount and quantity on rows 2–4.
fn left() -> UserTable {
    user_table(
        "hdct",
        vec![
            column("code", ColumnType::Code),
            column("line", ColumnType::Money),
            column("ship", ColumnType::Money),
            column("qty", ColumnType::Quantity),
        ],
        vec![
            record(
                2,
                &[
                    ("code", CellValue::Text("HD1".into())),
                    ("line", CellValue::Money(100_000)),
                    ("ship", CellValue::Money(5_000)),
                    ("qty", CellValue::Decimal("1.5".into())),
                ],
            ),
            record(
                3,
                &[
                    ("code", CellValue::Text("HD1".into())),
                    ("line", CellValue::Money(-20_000)),
                    ("ship", CellValue::Money(0)),
                    ("qty", CellValue::Decimal("2".into())),
                ],
            ),
            record(
                4,
                &[
                    ("code", CellValue::Text("HD2".into())),
                    ("line", CellValue::Money(50_000)),
                    ("ship", CellValue::Money(5_000)),
                    ("qty", CellValue::Decimal("0.25".into())),
                ],
            ),
        ],
    )
}

/// BC: one amount per row 5–6.
fn right(rows: Vec<TableRecord>) -> UserTable {
    user_table(
        "bc",
        vec![
            column("amount", ColumnType::Money),
            column("note", ColumnType::Text),
        ],
        rows,
    )
}

fn right_rows() -> Vec<TableRecord> {
    vec![
        record(5, &[("amount", CellValue::Money(120_000))]),
        record(6, &[("amount", CellValue::Money(10_000))]),
    ]
}

fn total(id: &str, columns: &[(TotalSide, &str)]) -> TotalSpec {
    TotalSpec {
        id: id.into(),
        name: format!("Tổng {id}"),
        columns: columns
            .iter()
            .map(|(side, column)| TotalColumn {
                side: *side,
                column: (*column).into(),
            })
            .collect(),
    }
}

fn value<'a>(totals: &'a audit_core::user_steps::UserTotals, id: &str) -> &'a CellValue {
    &totals.table.records[0].cells[id].value
}

#[test]
fn several_totals_from_one_or_both_tables_in_one_record() {
    use TotalSide::{Left, Right};
    let made = totals_table(
        &left(),
        Some(&right(right_rows())),
        &[
            total("hang", &[(Left, "line")]),
            total("hang_ship", &[(Left, "line"), (Left, "ship")]),
            total("bc", &[(Right, "amount")]),
            total("ca_hai", &[(Left, "line"), (Right, "amount")]),
            total("sl", &[(Left, "qty")]),
        ],
    )
    .unwrap();
    assert_eq!(made.table.records.len(), 1);
    // 100 000 − 20 000 + 50 000; negative lines count as they are.
    assert_eq!(value(&made, "hang"), &CellValue::Money(130_000));
    assert_eq!(value(&made, "hang_ship"), &CellValue::Money(140_000));
    assert_eq!(value(&made, "bc"), &CellValue::Money(130_000));
    assert_eq!(value(&made, "ca_hai"), &CellValue::Money(260_000));
    assert_eq!(value(&made, "sl"), &CellValue::Decimal("3.75".into()));
    // Columns: key = id, label = name, type of the summed columns.
    let types: Vec<_> = made
        .columns
        .iter()
        .map(|c| (c.key.as_str(), c.data_type))
        .collect();
    assert_eq!(types[4], ("sl", ColumnType::Quantity));
    assert_eq!(made.columns[0].label.as_deref(), Some("Tổng hang"));
    // Every summed line is cited, per side.
    assert_eq!(
        (made.left_rows.clone(), made.right_rows.clone()),
        (vec![2.into(), 3.into(), 4.into()], vec![5.into(), 6.into()])
    );
    assert_eq!(made.table.issues.len(), 0, "{:?}", made.table.issues);
}

#[test]
fn one_table_is_enough() {
    let made = totals_table(
        &left(),
        None,
        &[total("hang", &[(TotalSide::Left, "line")])],
    )
    .unwrap();
    assert_eq!(value(&made, "hang"), &CellValue::Money(130_000));
    assert!(made.right.is_none() && made.right_rows.is_empty());
}

#[test]
fn a_blank_or_invalid_cell_leaves_the_total_unknown_with_its_rows() {
    let rows = vec![
        record(5, &[("amount", CellValue::Money(120_000))]),
        record(6, &[]),
        record(7, &[("amount", CellValue::Invalid("NOT_A_NUMBER"))]),
    ];
    let made = totals_table(
        &left(),
        Some(&right(rows)),
        &[
            total("bc", &[(TotalSide::Right, "amount")]),
            total("hang", &[(TotalSide::Left, "line")]),
        ],
    )
    .unwrap();
    assert!(matches!(
        value(&made, "bc"),
        CellValue::Missing | CellValue::Invalid(_)
    ));
    assert_eq!(value(&made, "hang"), &CellValue::Money(130_000));
    let issue = &made.table.issues[0];
    assert_eq!(
        (issue.code, issue.column.as_deref()),
        ("TOTALS_VALUE_UNKNOWN", Some("bc"))
    );
    assert_eq!(issue.rows, vec![6, 7]);
    assert!(issue.message.contains("bảng bc"), "{}", issue.message);
}

#[test]
fn a_table_without_lines_sums_to_zero_and_is_listed() {
    let made = totals_table(
        &left(),
        Some(&right(Vec::new())),
        &[total("bc", &[(TotalSide::Right, "amount")])],
    )
    .unwrap();
    assert_eq!(value(&made, "bc"), &CellValue::Money(0));
    assert_eq!(made.table.issues[0].code, "TOTALS_NO_ROWS");
}

#[test]
fn the_order_of_the_lines_does_not_change_a_total() {
    let mut reversed = left();
    reversed.table.records.reverse();
    let spec = [total(
        "hang",
        &[(TotalSide::Left, "line"), (TotalSide::Left, "ship")],
    )];
    let a = totals_table(&left(), None, &spec).unwrap();
    let b = totals_table(&reversed, None, &spec).unwrap();
    assert_eq!(value(&a, "hang"), value(&b, "hang"));
}

#[test]
fn a_step_that_does_not_fit_the_columns_is_refused_with_stable_codes() {
    use TotalSide::{Left, Right};
    let codes = |spec: &[TotalSpec], with_right: bool| {
        let right = right(right_rows());
        totals_table(&left(), with_right.then_some(&right), spec)
            .err()
            .unwrap_or_default()
            .into_iter()
            .map(|e| e.code)
            .collect::<Vec<_>>()
    };
    assert_eq!(
        codes(&[total("x", &[(Left, "nope")])], true),
        ["TOTALS_COLUMN_UNKNOWN"]
    );
    assert_eq!(
        codes(&[total("x", &[(Left, "code")])], true),
        ["TOTALS_COLUMN_TYPE"]
    );
    assert_eq!(
        codes(&[total("x", &[(Right, "note")])], true),
        ["TOTALS_COLUMN_TYPE"]
    );
    assert_eq!(
        codes(&[total("x", &[(Left, "line"), (Left, "qty")])], true),
        ["TOTALS_MIXED_TYPE"]
    );
    assert_eq!(
        codes(&[total("x", &[(Right, "amount")])], false),
        ["TOTALS_SIDE_NOT_CONNECTED"]
    );
}

// --- In a workflow: Tệp Excel ×2 → Tính tổng → Kiểm tra ----------------------

const DAY: &str = "2026-12-03";

fn totals_check(totals: &Value) -> Value {
    json!({
        "schema_version": 1,
        "name": "Tính tổng rồi so",
        "nodes": [
            { "id": "start", "type": "trigger.manual", "params": {}, "position": { "x": 0, "y": 0 } },
            { "id": "lines", "type": "source.excel", "params": { "schema": "hdct", "schema_version": 1 }, "position": { "x": 200, "y": 0 } },
            { "id": "report", "type": "source.excel", "params": { "schema": "bc", "schema_version": 1 }, "position": { "x": 200, "y": 200 } },
            { "id": "sum", "type": "table.totals", "params": { "totals": totals }, "position": { "x": 400, "y": 0 } },
            { "id": "same", "type": "check.criteria", "params": { "criteria": "tong", "criteria_version": 1 }, "position": { "x": 600, "y": 0 } }
        ],
        "edges": [
            { "from": { "node": "start", "port": "start" }, "to": { "node": "lines", "port": "start" } },
            { "from": { "node": "start", "port": "start" }, "to": { "node": "report", "port": "start" } },
            { "from": { "node": "lines", "port": "table" }, "to": { "node": "sum", "port": "left" } },
            { "from": { "node": "report", "port": "table" }, "to": { "node": "sum", "port": "right" } },
            { "from": { "node": "sum", "port": "table" }, "to": { "node": "same", "port": "table" } }
        ]
    })
}

#[test]
fn a_workflow_sums_two_files_then_a_check_compares_the_totals() {
    let dir = tempfile::tempdir().unwrap();
    let (left, right) = user_workbooks(dir.path());
    let mut conn = common::database();
    save_user_definitions(&mut conn);
    // A finding when the two totals differ.
    let set = criteria_check(
        "Hai tổng phải bằng nhau",
        &json!([{ "id": "c1", "column": "hdct", "test": { "op": "COMPARE", "cmp": "NE", "right": { "column": "bc" } } }]),
    );
    definition_store::save_draft(
        &mut conn,
        "LOCAL_USER",
        DefinitionKind::CriteriaSet,
        "tong",
        &set,
        None,
    )
    .unwrap();
    let files = user_files(&left, &right);

    let totals = json!([
        { "id": "hdct", "name": "Tổng HDCT", "columns": [{ "side": "left", "column": "total" }] },
        { "id": "bc", "name": "Tổng BC", "columns": [{ "side": "right", "column": "amount" }] }
    ]);
    let run = run_draft(&mut conn, &totals_check(&totals).to_string(), DAY, &files).unwrap();
    assert_eq!(run.status, RunStatus::Completed, "{:?}", run.nodes);
    let sum = run.nodes.iter().find(|n| n.node_id == "sum").unwrap();
    assert_eq!((sum.records_in, sum.records_out), (8, 1));
    // 1 450 000 (HDCT) ≠ 880 000 (BC): one finding, citing both files.
    assert_eq!(run.findings.len(), 1);
    let sources = &run.findings[0].evidence["sources"];
    assert_eq!(sources.as_array().unwrap().len(), 2);
    assert_eq!(sources[0]["rows"], json!([2, 3, 4, 5]));
    assert_eq!(sources[1]["rows"], json!([3, 4, 5, 6]));

    // A total on a text column stops at the step, with its code.
    let wrong =
        json!([{ "id": "x", "name": "X", "columns": [{ "side": "left", "column": "item" }] }]);
    let run = run_draft(&mut conn, &totals_check(&wrong).to_string(), DAY, &files).unwrap();
    let sum = run.nodes.iter().find(|n| n.node_id == "sum").unwrap();
    assert_eq!(sum.error_code.as_deref(), Some("TOTALS_COLUMN_TYPE"));
}

/// The run shows the totals record as the step's table, and the check's input.
#[test]
fn a_run_shows_the_totals_table_with_the_step_and_its_check() {
    let dir = tempfile::tempdir().unwrap();
    let (left, right) = user_workbooks(dir.path());
    let mut conn = common::database();
    save_user_definitions(&mut conn);
    let set = criteria_check(
        "Hai tổng phải bằng nhau",
        &json!([{ "id": "c1", "column": "hdct", "test": { "op": "COMPARE", "cmp": "NE", "right": { "column": "bc" } } }]),
    );
    definition_store::save_draft(
        &mut conn,
        "LOCAL_USER",
        DefinitionKind::CriteriaSet,
        "tong",
        &set,
        None,
    )
    .unwrap();
    let totals = json!([
        { "id": "hdct", "name": "Tổng HDCT", "columns": [{ "side": "left", "column": "total" }] },
        { "id": "bc", "name": "Tổng BC", "columns": [{ "side": "right", "column": "amount" }] }
    ]);
    let run = run_draft(
        &mut conn,
        &totals_check(&totals).to_string(),
        DAY,
        &user_files(&left, &right),
    )
    .unwrap();
    let table = run.filters.iter().find(|t| t.node_id == "sum").unwrap();
    assert_eq!(table.file_name, "hdct.xlsx + bc.xlsx");
    assert_eq!(
        table.rows[0].cells["hdct"].value,
        CellValue::Money(1_450_000)
    );
    assert_eq!(table.rows[0].cells["bc"].value, CellValue::Money(880_000));
    let check = run
        .check_tables
        .iter()
        .find(|c| c.node_id == "same")
        .unwrap();
    assert_eq!(check.input.as_ref().map(|t| t.columns.len()), Some(2));
}
