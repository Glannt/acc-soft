//! LNK-002 (CR-044 §3): one table may hold rows of several files. Two rows
//! with the same number in two files stay apart in findings, outcomes and
//! messages. Synthetic tables; no accounting rule is tested here.

mod common;

use std::collections::BTreeMap;

use audit_core::criteria::CriteriaSet;
use audit_core::reconcile_tables::{ReconcileSet, Side, reconcile};
use audit_core::user_steps::{
    DefRef, FileRef, TableGroup, TotalColumn, TotalSide, TotalSpec, UserReconciled, UserTable,
    check_file, check_reconciled, check_totals, group_table, missing_findings, totals_table,
};
use import_engine::source_schema::{ColumnSpec, ColumnType, SourceSchema};
use import_engine::source_table::{CellValue, SourceRow, SourceTable, TableCell, TableRecord};
use serde_json::{Value, json};

fn def(key: &str) -> DefRef {
    DefRef {
        key: key.into(),
        version: 1,
        sha256: "d".repeat(64),
    }
}

fn columns() -> Vec<ColumnSpec> {
    [("code", ColumnType::Code), ("amount", ColumnType::Money)]
        .map(|(key, data_type)| ColumnSpec {
            key: key.into(),
            label: Some(key.into()),
            letter: None,
            data_type,
            required: false,
        })
        .to_vec()
}

fn cell(value: CellValue) -> TableCell {
    TableCell {
        raw: match &value {
            CellValue::Text(text) => Some(text.clone()),
            _ => None,
        },
        value,
        column: "A".into(),
        row: None,
    }
}

/// A line of file `file` (0 = 1.12, 1 = 2.12).
fn line(file: u16, row: u32, code: &str, amount: Option<i64>) -> TableRecord {
    let amount = amount.map_or(CellValue::Missing, CellValue::Money);
    TableRecord {
        row: SourceRow { file, row },
        cells: BTreeMap::from([
            ("code".to_string(), cell(CellValue::Text(code.into()))),
            ("amount".to_string(), cell(amount)),
        ]),
        group_rows: Vec::new(),
        parts: Vec::new(),
    }
}

fn file(name: &str, sha: &str) -> FileRef {
    FileRef {
        file_name: name.into(),
        sha256: sha.repeat(64),
        sheet: "Sheet1".into(),
        schema: def("hdct"),
    }
}

fn two_days(records: Vec<TableRecord>) -> UserTable {
    let schema: SourceSchema = serde_json::from_value(json!({
        "name": "Hóa đơn", "code": "HDCT",
        "sheet": { "kind": "FIRST" },
        "layout": { "kind": "HEADER", "header_row": null },
        "columns": columns(),
    }))
    .unwrap();
    UserTable {
        files: vec![file("HD 1.12.xlsx", "a"), file("HD 2.12.xlsx", "b")],
        schema,
        columns: columns(),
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

/// Reports every record whose amount is filled.
fn has_amount() -> CriteriaSet {
    serde_json::from_value(common::criteria_check(
        "Có tiền",
        &json!([{ "id": "c1", "column": "amount", "test": { "op": "HAS_VALUE" }, "on_missing": "FALSE" }]),
    ))
    .unwrap()
}

/// (file name, rows) of each source of a finding.
fn sources(evidence: &Value) -> Vec<(String, Value)> {
    evidence["sources"]
        .as_array()
        .unwrap()
        .iter()
        .map(|s| {
            (
                s["file_name"].as_str().unwrap().to_string(),
                s["rows"].clone(),
            )
        })
        .collect()
}

fn on(name: &str, rows: &[u32]) -> (String, Value) {
    (name.to_string(), json!(rows))
}

#[test]
fn a_row_of_the_first_file_is_stored_as_its_plain_number() {
    let second = SourceRow { file: 1, row: 5 };
    assert_eq!(
        serde_json::to_value([SourceRow::from(5), second]).unwrap(),
        json!([5, [1, 5]])
    );
    assert_eq!(
        (SourceRow::from(5).to_string(), second.to_string()),
        ("5".to_string(), "5 (tệp 2)".to_string())
    );
}

#[test]
fn the_same_row_number_in_two_files_gives_two_separate_findings() {
    let input = two_days(vec![
        line(0, 2, "HD1", Some(10)),
        line(1, 2, "HD2", Some(20)),
    ]);
    let (findings, outcomes) = check_file("check", &def("c"), &has_amount(), &input).unwrap();
    assert_eq!(
        findings
            .iter()
            .map(|f| sources(&f.evidence))
            .collect::<Vec<_>>(),
        [
            vec![on("HD 1.12.xlsx", &[2])],
            vec![on("HD 2.12.xlsx", &[2])]
        ]
    );
    // The result table joins records by label.
    assert_eq!(findings[0].evidence["record"], "HD1 · Dòng 2");
    assert_eq!(findings[1].evidence["record"], "HD2 · Dòng 2 (tệp 2)");
    assert_ne!(outcomes[0].record_ref, outcomes[1].record_ref);
    assert_eq!(
        outcomes[1].record_ref,
        json!({ "file": "b".repeat(64), "sheet": "Sheet1", "rows": [2], "group": null, "code": "HD2" })
    );
}

#[test]
fn a_group_over_two_files_lists_the_rows_of_each_file() {
    let mut input = two_days(vec![
        line(0, 2, "HD1", Some(10)),
        line(0, 3, "HD1", Some(10)),
        line(1, 2, "HD1", Some(10)),
    ]);
    let group = TableGroup {
        by: vec!["code".into()],
        once: Vec::new(),
        sum: vec!["amount".into()],
        join: Vec::new(),
        ..TableGroup::default()
    };
    let (columns, table) = group_table(&input.columns, &input.table, &group).unwrap();
    (input.columns, input.table, input.group_by) = (columns, table, group.by);
    let (findings, _) = check_file("check", &def("c"), &has_amount(), &input).unwrap();
    assert_eq!(findings.len(), 1);
    assert_eq!(
        sources(&findings[0].evidence),
        [on("HD 1.12.xlsx", &[2, 3]), on("HD 2.12.xlsx", &[2])]
    );
    assert_eq!(
        findings[0].evidence["record_ref"],
        json!({
            "files": [
                { "file": "a".repeat(64), "sheet": "Sheet1", "rows": [2, 3] },
                { "file": "b".repeat(64), "sheet": "Sheet1", "rows": [2] }
            ],
            "group": ["HD1"]
        })
    );
}

#[test]
fn a_value_taken_from_another_file_of_the_group_keeps_its_file() {
    let input = two_days(vec![line(0, 2, "HD1", None), line(1, 2, "HD1", Some(10))]);
    let group = TableGroup {
        by: vec!["code".into()],
        once: vec!["amount".into()],
        sum: Vec::new(),
        join: Vec::new(),
        ..TableGroup::default()
    };
    let (_, table) = group_table(&input.columns, &input.table, &group).unwrap();
    assert_eq!(
        table.records[0].cells["amount"].row,
        Some(SourceRow { file: 1, row: 2 })
    );
}

#[test]
fn a_reconcile_finding_names_the_file_of_the_key() {
    let left = two_days(vec![line(0, 2, "HD1", Some(1)), line(1, 2, "HD2", Some(1))]);
    let mut right = two_days(Vec::new());
    right.files = vec![file("BC.xlsx", "c")];
    let definition: ReconcileSet = serde_json::from_value(json!({
        "name": "Đối soát",
        "keys": [{ "left": "code", "right": "code", "trim": true, "ignore_case": false }],
        "left_aggregation": "NONE", "right_aggregation": "NONE",
        "comparisons": [],
        "missing": { "left_only": "WARNING" }
    }))
    .unwrap();
    let side = |t: &UserTable| (t.columns.clone(), t.table.records.clone());
    let ((lc, lr), (rc, rr)) = (side(&left), side(&right));
    let table = reconcile(
        &definition,
        Side {
            columns: &lc,
            records: &lr,
        },
        Side {
            columns: &rc,
            records: &rr,
        },
    )
    .unwrap();
    let input = UserReconciled {
        node: "pair".into(),
        set: def("pair"),
        columns: definition.table_columns(&lc),
        definition,
        table,
        left: left.files,
        right: right.files,
        left_name: "HĐ".into(),
        right_name: "BC".into(),
        comparison_names: BTreeMap::new(),
    };
    let (findings, _) = missing_findings(&input);
    assert_eq!(findings.len(), 2);
    assert_eq!(sources(&findings[1].evidence), [on("HD 2.12.xlsx", &[2])]);

    let set: CriteriaSet = serde_json::from_value(common::criteria_check(
        "Chỉ có bên trái",
        &json!([{ "id": "c1", "column": "presence", "test": { "op": "IN_LIST", "values": ["LEFT_ONLY"] }, "on_missing": "FALSE" }]),
    ))
    .unwrap();
    let (findings, _) = check_reconciled("check", &def("c"), &set, &input).unwrap();
    assert!(sources(&findings[1].evidence).contains(&on("HD 2.12.xlsx", &[2])));
}

#[test]
fn a_total_lists_the_rows_of_every_file_it_summed() {
    let input = two_days(vec![
        line(0, 2, "HD1", Some(10)),
        line(1, 2, "HD2", Some(20)),
    ]);
    let total = TotalSpec {
        id: "amount".into(),
        name: "Tổng".into(),
        columns: vec![TotalColumn {
            side: TotalSide::Left,
            column: "amount".into(),
        }],
    };
    let totals = totals_table(&input, None, &[total]).unwrap();
    let (findings, _) = check_totals("check", &def("c"), &has_amount(), &totals).unwrap();
    assert_eq!(
        sources(&findings[0].evidence),
        [on("HD 1.12.xlsx", &[2]), on("HD 2.12.xlsx", &[2])]
    );
}

/// The rules cannot conclude on row 2 of the second file; row 2 of the first
/// file is fine and must not hide it.
#[test]
fn an_undecided_row_of_the_second_file_stops_the_run_and_is_named() {
    let set: CriteriaSet = serde_json::from_value(json!({
        "name": "Nếu thì",
        "criteria": [
            { "id": "hd", "label": "Có mã", "column": "code", "test": { "op": "HAS_VALUE" }, "on_missing": "UNKNOWN" },
            { "id": "tien", "label": "Có tiền", "column": "amount", "test": { "op": "HAS_VALUE" }, "on_missing": "UNKNOWN" }
        ],
        "combination": { "kind": "CONDITIONAL", "rules": [{
            "id": "r1", "name": "R1",
            "when": [{ "criterion": "hd", "holds": true }],
            "then": [{ "criterion": "tien", "action": "FORBID", "message": "Có tiền" }],
            "severity": "WARNING"
        }] },
        "severity": {},
        "message": "Dữ liệu chưa đủ để kết luận"
    }))
    .unwrap();
    for undecided_first in [true, false] {
        let mut undecided = line(1, 2, "HD2", None);
        let invalid = cell(CellValue::Invalid("MONEY_INVALID"));
        undecided.cells.insert("amount".into(), invalid);
        let mut records = vec![undecided, line(0, 2, "HD1", Some(1))];
        if !undecided_first {
            records.reverse();
        }
        let errors = check_file("check", &def("c"), &set, &two_days(records)).unwrap_err();
        assert!(
            errors.iter().any(|e| e.message.contains("Dòng 2 (tệp 2)")),
            "{errors:?}"
        );
    }
}
