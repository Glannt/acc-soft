//! CR-027 "Gom nhóm" (`table.group`, like SQL GROUP BY): values taken once,
//! summed or joined; disagreeing lines and blanks are unknown, never 0;
//! keyless lines are listed; every group keeps its source rows. Synthetic
//! tables; the expected values follow from the cells below, not from
//! accounting rules.

mod common;

use std::collections::BTreeMap;

use audit_core::user_steps::{CountOf, Split, SplitHow, SplitValue, TableGroup, group_table};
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
        ..TableGroup::default()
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
        codes(by(&["invoice", "item", "note", "total", "line", "qty"])),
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

// --- CR-046 §3.5: count, smallest, largest, day and month --------------------

fn at(text: &str) -> CellValue {
    CellValue::DateTime(chrono::NaiveDateTime::parse_from_str(text, "%Y-%m-%d %H:%M:%S").unwrap())
}

fn keys(names: &[&str]) -> Vec<String> {
    names.iter().map(|k| (*k).to_string()).collect()
}

/// AC-17: exact on amounts, quantities of different scales, negatives; one
/// blank or invalid line gives no number.
#[test]
fn the_smallest_and_largest_are_exact_and_never_skip_a_blank() {
    let mut input = lines();
    input[2].cells.get_mut("line").unwrap().value = money(-7);
    input[5].cells.get_mut("line").unwrap().value = CellValue::Invalid("MONEY_NOT_A_NUMBER");
    let group = TableGroup {
        by: keys(&["invoice"]),
        sum: keys(&["line"]),
        min: keys(&["line", "qty"]),
        max: keys(&["line", "qty"]),
        count: Some(CountOf::Lines),
        ..TableGroup::default()
    };
    let (columns, grouped) = group_table(&columns(), &table(input), &group).unwrap();
    let shape: Vec<(&str, &str, ColumnType)> = columns
        .iter()
        .map(|c| (c.key.as_str(), c.label.as_deref().unwrap(), c.data_type))
        .collect();
    assert_eq!(
        shape,
        [
            ("invoice", "invoice", ColumnType::Code),
            ("line", "line", ColumnType::Money),
            ("line_min", "line (nhỏ nhất)", ColumnType::Money),
            ("line_max", "line (lớn nhất)", ColumnType::Money),
            ("qty_min", "qty (nhỏ nhất)", ColumnType::Quantity),
            ("qty_max", "qty (lớn nhất)", ColumnType::Quantity),
            ("row_count", "Số dòng", ColumnType::Quantity),
        ]
    );
    let hd1 = &grouped.records[0];
    assert_eq!(value(hd1, "line_min"), &money(-7));
    assert_eq!(value(hd1, "line_max"), &money(300_000));
    assert_eq!(value(hd1, "qty_min"), &dec("0.25"));
    assert_eq!(value(hd1, "qty_max"), &dec("1.5"));
    assert_eq!(value(hd1, "row_count"), &dec("3"));
    // The value keeps the row it was read from.
    assert_eq!(hd1.cells["line_min"].row, Some(SourceRow::from(4)));
    // HD2 has a blank amount, HD3 an unreadable one.
    assert_eq!(value(&grouped.records[1], "line_min"), &CellValue::Missing);
    assert_eq!(value(&grouped.records[1], "row_count"), &dec("1"));
    assert_eq!(
        value(&grouped.records[2], "line_max"),
        &CellValue::Invalid("MONEY_NOT_A_NUMBER")
    );
}

/// AC-18: 00:00 and 23:59 of one day together, the last day of a month not
/// with the next month; a blank or unreadable date joins no group.
#[test]
fn dates_group_by_calendar_day_or_month() {
    let columns = vec![
        column("at", ColumnType::DateTime),
        column("line", ColumnType::Money),
    ];
    let input = table(vec![
        record(2, &[("at", at("2026-11-30 00:00:00")), ("line", money(1))]),
        record(3, &[("at", at("2026-11-30 23:59:59")), ("line", money(2))]),
        record(4, &[("at", at("2026-12-01 00:00:00")), ("line", money(4))]),
        record(5, &[("at", at("2026-12-31 08:00:00")), ("line", money(8))]),
        record(6, &[("line", money(16))]),
        record(
            7,
            &[
                ("at", CellValue::Invalid("NOT_A_DATE_TIME")),
                ("line", money(32)),
            ],
        ),
    ]);
    let by = |by_day: &[&str], by_month: &[&str]| TableGroup {
        by: keys(&["at"]),
        sum: keys(&["line"]),
        by_day: keys(by_day),
        by_month: keys(by_month),
        ..TableGroup::default()
    };
    let shape = |group: &TableGroup| {
        let (columns, grouped) = group_table(&columns, &input, group).unwrap();
        let rows: Vec<(String, CellValue, CellValue)> = grouped
            .records
            .iter()
            .map(|r| {
                let cell = &r.cells["at"];
                (
                    cell.raw.clone().unwrap(),
                    cell.value.clone(),
                    value(r, "line").clone(),
                )
            })
            .collect();
        let left_out: Vec<SourceRow> = grouped
            .issues
            .iter()
            .filter(|i| i.code == "GROUP_KEY_MISSING")
            .flat_map(|i| i.rows.clone())
            .collect();
        assert_eq!(left_out, [SourceRow::from(6), SourceRow::from(7)]);
        (columns[0].data_type, rows)
    };
    assert_eq!(
        shape(&by(&["at"], &[])),
        (
            ColumnType::DateTime,
            vec![
                ("30/11/2026".into(), at("2026-11-30 00:00:00"), money(3)),
                ("01/12/2026".into(), at("2026-12-01 00:00:00"), money(4)),
                ("31/12/2026".into(), at("2026-12-31 00:00:00"), money(8)),
            ]
        )
    );
    assert_eq!(
        shape(&by(&[], &["at"])),
        (
            ColumnType::Text,
            vec![
                ("11/2026".into(), text("11/2026"), money(3)),
                ("12/2026".into(), text("12/2026"), money(12)),
            ]
        )
    );

    // A second step can group by the made day again.
    let (columns_1, days) = group_table(&columns, &input, &by(&["at"], &[])).unwrap();
    let (_, months) = group_table(&columns_1, &days, &by(&[], &["at"])).unwrap();
    assert_eq!(months.records.len(), 2);
    assert_eq!(value(&months.records[1], "line"), &money(12));

    let code = |group: TableGroup| group_table(&columns, &input, &group).unwrap_err()[0].code;
    assert_eq!(code(by(&["at"], &["at"])), "GROUP_DATE_UNIT");
    assert_eq!(code(by(&["line"], &[])), "GROUP_DATE_UNIT");
    assert_eq!(
        code(TableGroup {
            min: keys(&["at"]),
            ..by(&["at"], &[])
        }),
        "GROUP_EXTREME_TYPE"
    );
}

#[test]
fn a_made_column_never_takes_the_key_of_another() {
    let mut columns = columns();
    columns.push(column("line_max", ColumnType::Money));
    let group = TableGroup {
        by: keys(&["invoice"]),
        once: keys(&["line_max"]),
        max: keys(&["line"]),
        ..TableGroup::default()
    };
    let errors = group_table(&columns, &table(lines()), &group).unwrap_err();
    assert_eq!(errors[0].code, "GROUP_COLUMN_EXISTS");
}

/// AC-19, UX-13: one column per listed value and one for the rest; together
/// they are the sum of the group, and the values not listed are named.
#[test]
fn a_column_splits_into_one_per_listed_value_and_the_rest() {
    let columns = vec![
        column("invoice", ColumnType::Code),
        column("method", ColumnType::Text),
        column("paid", ColumnType::Money),
    ];
    let line = |row: u32, invoice: &str, method: Option<&str>, paid: Option<i64>| {
        let mut cells = vec![("invoice", text(invoice))];
        cells.extend(method.map(|m| ("method", text(m))));
        cells.extend(paid.map(|p| ("paid", money(p))));
        record(row, &cells)
    };
    let input = table(vec![
        line(2, "HD1", Some("TM"), Some(100)),
        line(3, "HD1", Some(" tm "), Some(20)),
        line(4, "HD1", Some("Ví"), Some(3)),
        line(5, "HD1", Some("COD"), Some(4)),
        line(6, "HD1", Some("ví"), Some(5)),
        // No method: it could be any of them.
        line(7, "HD2", Some("TM"), Some(1)),
        line(8, "HD2", None, Some(2)),
        // No amount: its column is unknown, not blank (a blank may count as 0).
        line(9, "HD3", Some("CK"), None),
        line(10, "HD3", Some("TM"), Some(7)),
    ]);
    let split = |how: SplitHow, measure: Option<&str>| TableGroup {
        by: keys(&["invoice"]),
        sum: keys(&["paid"]),
        split: Some(Split {
            column: "method".into(),
            values: [("tm", "TM"), ("ck", "CK")]
                .map(|(id, value)| SplitValue {
                    id: id.into(),
                    value: value.into(),
                })
                .to_vec(),
            how,
            measure: measure.map(str::to_string),
        }),
        ..TableGroup::default()
    };
    let (made, grouped) =
        group_table(&columns, &input, &split(SplitHow::Sum, Some("paid"))).unwrap();
    let shape: Vec<(&str, &str, ColumnType)> = made[2..]
        .iter()
        .map(|c| (c.key.as_str(), c.label.as_deref().unwrap(), c.data_type))
        .collect();
    assert_eq!(
        shape,
        [
            ("split_tm", "TM", ColumnType::Money),
            ("split_ck", "CK", ColumnType::Money),
            ("split_other", "Ngoài danh sách", ColumnType::Money),
        ]
    );
    let cells = |at: usize| {
        ["split_tm", "split_ck", "split_other"].map(|key| value(&grouped.records[at], key).clone())
    };
    assert_eq!(cells(0), [money(120), CellValue::Missing, money(12)]);
    assert_eq!(value(&grouped.records[0], "paid"), &money(132));
    let unplaced = CellValue::Invalid("SPLIT_VALUE_MISSING");
    assert_eq!(cells(1), [unplaced.clone(), unplaced.clone(), unplaced]);
    assert_eq!(
        cells(2),
        [
            money(7),
            CellValue::Invalid("SPLIT_AMOUNT_MISSING"),
            CellValue::Missing
        ]
    );
    let others = grouped
        .issues
        .iter()
        .find(|i| i.code == "GROUP_SPLIT_OTHER")
        .unwrap();
    assert_eq!(others.values, ["Ví", "COD"]);
    assert_eq!(others.rows, [4, 5, 6].map(SourceRow::from));

    let (made, counted) = group_table(&columns, &input, &split(SplitHow::Count, None)).unwrap();
    assert_eq!(made[2].data_type, ColumnType::Quantity);
    assert_eq!(value(&counted.records[0], "split_other"), &dec("3"));

    let code = |group: TableGroup| group_table(&columns, &input, &group).unwrap_err()[0].code;
    assert_eq!(code(split(SplitHow::Sum, None)), "GROUP_SPLIT_INVALID");
    assert_eq!(
        code(split(SplitHow::Sum, Some("method"))),
        "GROUP_SPLIT_TYPE"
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
