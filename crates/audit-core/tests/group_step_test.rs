//! CR-027 "Gom nhóm" (`table.group`, like SQL GROUP BY): values taken once,
//! summed or joined; disagreeing lines and blanks are unknown, never 0;
//! keyless lines are listed; every group keeps its source rows. Synthetic
//! tables; the expected values follow from the cells below, not from
//! accounting rules.

mod common;

use std::collections::BTreeMap;

use audit_core::user_steps::{TableGroup, group_table};
use audit_core::workflow_store::run_draft;
use common::{save_user_definitions, user_files, user_workbooks};
use import_engine::source_schema::{ColumnSpec, ColumnType};
use import_engine::source_table::{CellValue, SourceRow, SourceTable, TableCell, TableRecord};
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

/// Invoice lines: code, product, invoice total (repeated on each line), line
/// amount, quantity and a note no step keeps.
fn columns() -> Vec<ColumnSpec> {
    vec![
        column("invoice", ColumnType::Code),
        column("item", ColumnType::Text),
        column("total", ColumnType::Money),
        column("line", ColumnType::Money),
        column("qty", ColumnType::Quantity),
        column("note", ColumnType::Text),
    ]
}

fn text(value: &str) -> CellValue {
    CellValue::Text(value.into())
}

fn money(amount: i64) -> CellValue {
    CellValue::Money(amount)
}

fn dec(value: &str) -> CellValue {
    CellValue::Decimal(value.into())
}

fn record(row: u32, cells: &[(&str, CellValue)]) -> TableRecord {
    let cells: BTreeMap<String, TableCell> = cells
        .iter()
        .map(|(key, value)| {
            let raw = match value {
                CellValue::Text(t) | CellValue::Decimal(t) => Some(t.clone()),
                CellValue::Money(m) => Some(m.to_string()),
                _ => None,
            };
            (
                (*key).to_string(),
                TableCell {
                    raw,
                    value: value.clone(),
                    column: "A".into(),
                    row: None,
                },
            )
        })
        .collect();
    TableRecord {
        row: row.into(),
        cells,
        group_rows: Vec::new(),
        parts: Vec::new(),
    }
}

fn table(records: Vec<TableRecord>) -> SourceTable {
    SourceTable {
        sheet: "Sheet1".into(),
        header_row: Some(1),
        records,
        blank_rows: 0,
        filtered_rows: 0,
        issues: Vec::new(),
    }
}

fn lines() -> Vec<TableRecord> {
    vec![
        record(
            2,
            &[
                ("invoice", text("HD1")),
                ("item", text("Áo")),
                ("total", money(500_000)),
                ("line", money(300_000)),
                ("qty", dec("1.5")),
                ("note", text("x")),
            ],
        ),
        record(
            3,
            &[
                ("invoice", text("HD1")),
                ("item", text("Quần")),
                ("total", money(500_000)),
                ("line", money(200_000)),
                ("qty", dec("0.25")),
            ],
        ),
        // Same product again: joined once.
        record(
            4,
            &[
                ("invoice", text("HD1")),
                ("item", text("Áo")),
                ("total", money(500_000)),
                ("line", money(1)),
                ("qty", dec("1")),
            ],
        ),
        // A blank line amount: the sum is unknown, not 0.
        record(
            5,
            &[
                ("invoice", text("HD2")),
                ("item", text("Mũ")),
                ("total", money(300_000)),
                ("qty", dec("2")),
            ],
        ),
        // Two totals for one invoice: the value of the group is unknown.
        record(
            6,
            &[
                ("invoice", text("HD3")),
                ("total", money(150_000)),
                ("line", money(10)),
                ("qty", dec("1")),
            ],
        ),
        record(
            7,
            &[
                ("invoice", text("HD3")),
                ("total", money(160_000)),
                ("line", money(20)),
                ("qty", dec("1")),
            ],
        ),
        // No invoice code: joins no group.
        record(
            8,
            &[
                ("item", text("Giày")),
                ("total", money(1)),
                ("line", money(1)),
            ],
        ),
    ]
}

fn step() -> TableGroup {
    TableGroup {
        by: vec!["invoice".into()],
        once: vec!["total".into()],
        sum: vec!["line".into(), "qty".into()],
        join: vec!["item".into()],
    }
}

fn value<'a>(record: &'a TableRecord, key: &str) -> &'a CellValue {
    &record.cells[key].value
}

#[test]
fn values_are_taken_once_summed_or_joined_per_group() {
    let (columns, grouped) = group_table(&columns(), &table(lines()), &step()).unwrap();
    // The chosen columns in input order; a joined column is text; `note` dropped.
    let shape: Vec<(&str, ColumnType)> = columns
        .iter()
        .map(|c| (c.key.as_str(), c.data_type))
        .collect();
    assert_eq!(
        shape,
        [
            ("invoice", ColumnType::Code),
            ("item", ColumnType::Text),
            ("total", ColumnType::Money),
            ("line", ColumnType::Money),
            ("qty", ColumnType::Quantity),
        ]
    );
    // One record per group, in order of first line.
    let codes: Vec<&CellValue> = grouped
        .records
        .iter()
        .map(|r| value(r, "invoice"))
        .collect();
    assert_eq!(codes, [&text("HD1"), &text("HD2"), &text("HD3")]);

    let hd1 = &grouped.records[0];
    assert_eq!(value(hd1, "total"), &money(500_000));
    assert_eq!(value(hd1, "line"), &money(500_001));
    assert_eq!(value(hd1, "qty"), &dec("2.75"));
    assert_eq!(value(hd1, "item"), &text("Áo, Quần"));
    assert!(!hd1.cells.contains_key("note"));

    let hd2 = &grouped.records[1];
    assert_eq!(value(hd2, "total"), &money(300_000));
    assert_eq!(value(hd2, "line"), &CellValue::Missing);
    assert_eq!(value(hd2, "qty"), &dec("2"));
    assert_eq!(value(hd2, "item"), &text("Mũ"));

    let hd3 = &grouped.records[2];
    assert_eq!(
        value(hd3, "total"),
        &CellValue::Invalid("GROUP_VALUE_MISMATCH")
    );
    assert_eq!(value(hd3, "line"), &money(30));
    assert_eq!(value(hd3, "item"), &CellValue::Missing);
}

#[test]
fn every_group_keeps_its_source_rows() {
    let (_, grouped) = group_table(&columns(), &table(lines()), &step()).unwrap();
    let rows: Vec<(u32, Vec<SourceRow>)> = grouped
        .records
        .iter()
        .map(|r| (r.row.row, r.source_rows()))
        .collect();
    let on = |rows: &[u32]| rows.iter().map(|r| (*r).into()).collect();
    assert_eq!(rows, [(2, on(&[2, 3, 4])), (5, on(&[5])), (6, on(&[6, 7]))]);
}

#[test]
fn keyless_lines_and_unknown_group_values_are_listed() {
    let (_, grouped) = group_table(&columns(), &table(lines()), &step()).unwrap();
    let issues: Vec<(&str, Option<&str>, &[SourceRow], bool)> = grouped
        .issues
        .iter()
        .map(|i| (i.code, i.column.as_deref(), i.rows.as_slice(), i.blocking))
        .collect();
    assert_eq!(
        issues,
        [
            ("GROUP_KEY_MISSING", None, &[8.into()][..], false),
            ("GROUP_VALUE_UNKNOWN", Some("total"), &[6.into()][..], false),
        ]
    );
    // The keyless line is in no group.
    assert!(
        grouped
            .records
            .iter()
            .all(|r| !r.source_rows().contains(&8.into()))
    );
}

#[test]
fn a_step_that_does_not_fit_the_columns_is_refused_with_stable_codes() {
    let codes = |group: TableGroup| -> Vec<&'static str> {
        group_table(&columns(), &table(lines()), &group)
            .unwrap_err()
            .iter()
            .map(|e| e.code)
            .collect()
    };
    let by = |keys: &[&str]| TableGroup {
        by: keys.iter().map(|k| (*k).to_string()).collect(),
        ..TableGroup::default()
    };
    assert_eq!(codes(by(&[])), ["GROUP_BY_INVALID"]);
    assert_eq!(
        codes(by(&["invoice", "item", "note", "total"])),
        ["GROUP_BY_INVALID"]
    );
    assert_eq!(
        codes(TableGroup {
            once: vec!["total".into()],
            sum: vec!["total".into()],
            ..by(&["invoice"])
        }),
        ["GROUP_COLUMN_TWICE"]
    );
    assert_eq!(
        codes(TableGroup {
            sum: vec!["item".into()],
            ..by(&["invoice"])
        }),
        ["GROUP_SUM_TYPE"]
    );
    assert_eq!(
        codes(TableGroup {
            join: vec!["total".into()],
            ..by(&["invoice"])
        }),
        ["GROUP_JOIN_TYPE"]
    );
    assert_eq!(
        codes(TableGroup {
            once: vec!["nope".into()],
            ..by(&["invoice"])
        }),
        ["FILTER_COLUMN_UNKNOWN"]
    );
}

// --- In a workflow: Tệp Excel → Gom nhóm → Kiểm tra --------------------------

const DAY: &str = "2026-12-03";

/// `lines` → Gom nhóm `orders` → Kiểm tra "Có áo" on the joined product names.
fn grouped_check(params: &Value) -> Value {
    json!({
        "schema_version": 1,
        "name": "Gom nhóm rồi kiểm tra",
        "nodes": [
            { "id": "start", "type": "trigger.manual", "params": {}, "position": { "x": 0, "y": 0 } },
            { "id": "lines", "type": "source.excel", "params": { "schema": "hdct", "schema_version": 1 }, "position": { "x": 200, "y": 0 } },
            { "id": "orders", "type": "table.group", "params": params, "position": { "x": 400, "y": 0 } },
            { "id": "ao", "type": "check.criteria", "params": { "criteria": "ao", "criteria_version": 1 }, "position": { "x": 600, "y": 0 } }
        ],
        "edges": [
            { "from": { "node": "start", "port": "start" }, "to": { "node": "lines", "port": "start" } },
            { "from": { "node": "lines", "port": "table" }, "to": { "node": "orders", "port": "table" } },
            { "from": { "node": "orders", "port": "table" }, "to": { "node": "ao", "port": "table" } }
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
fn a_workflow_groups_the_lines_then_checks_each_order() {
    let dir = tempfile::tempdir().unwrap();
    let (left, right) = user_workbooks(dir.path());
    let mut conn = common::database();
    save_user_definitions(&mut conn);
    let files = user_files(&left, &right);

    // HD1 (Áo, Quần), HD2 (Mũ), HD3 (Giày): the order HD1 has "Áo".
    let workflow =
        grouped_check(&json!({ "group_by": ["invoice"], "once": ["total"], "join": ["item"] }));
    let run = run_draft(&mut conn, &workflow.to_string(), DAY, &files).unwrap();
    assert_eq!(run.status, RunStatus::Completed, "{:?}", run.nodes);
    let orders = node(&run, "orders");
    assert_eq!((orders.records_in, orders.records_out), (4, 3));
    assert_eq!(run.findings.len(), 1);
    assert_eq!(run.findings[0].evidence["record"], "HD1");
    assert_eq!(
        run.findings[0].evidence["sources"][0]["rows"],
        json!([2, 3])
    );

    // A step that does not fit the file stops at the step, with its code.
    let wrong = grouped_check(&json!({ "group_by": ["invoice"], "sum": ["item"] }));
    let run = run_draft(&mut conn, &wrong.to_string(), DAY, &files).unwrap();
    assert_eq!(
        node(&run, "orders").error_code.as_deref(),
        Some("GROUP_SUM_TYPE")
    );
}
