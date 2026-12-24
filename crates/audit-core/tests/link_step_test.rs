//! CR-044 §4 "Ghép bảng" (`table.link`, LNK-006): each left line with every
//! right line that meets the conditions; it never picks one and never says
//! right or wrong (AC-4, AC-5). The names here are test data (AC-8).

mod common;

use std::collections::BTreeMap;
use std::path::PathBuf;

use audit_core::criteria::CriteriaSet;
use audit_core::definition_store::{self, DefinitionKind, LOCAL_USER};
use audit_core::link::{self, TableLink};
use audit_core::reconcile_tables::{self, ReconcileSet, Side};
use audit_core::user_steps::{
    DefRef, FileRef, TableGroup, UserTable, check_file, group_table, totals_table,
};
use audit_core::workflow_store::{
    EditorRun, create_workflow, preview_link, rerun, run_draft, run_from_editor,
};
use import_engine::source_schema::{ColumnSpec, ColumnType, SourceSchema};
use import_engine::source_table::{CellValue, SourceRow, SourceTable, TableCell, TableRecord};
use rusqlite::Connection;
use rust_xlsxwriter::Workbook;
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

/// `at` is `HH:MM:SS` on 03/12, or `4 HH:MM:SS` on 04/12.
fn at(text: &str) -> CellValue {
    let (day, time) = text.split_once(' ').unwrap_or(("3", text));
    CellValue::DateTime(format!("2026-12-0{day}T{time}").parse().unwrap())
}

fn text(value: &str) -> CellValue {
    if value.is_empty() {
        CellValue::Missing
    } else {
        CellValue::Text(value.into())
    }
}

fn table(name: &str, columns: &[(&str, ColumnType)], rows: &[Vec<CellValue>]) -> UserTable {
    let columns: Vec<ColumnSpec> = columns.iter().map(|(k, t)| column(k, *t)).collect();
    let schema: SourceSchema = serde_json::from_value(json!({
        "name": name, "code": name,
        "sheet": { "kind": "FIRST" },
        "layout": { "kind": "HEADER", "header_row": null },
        "columns": columns,
    }))
    .unwrap();
    let records = rows
        .iter()
        .enumerate()
        .map(|(i, cells)| TableRecord {
            row: u32::try_from(i + 2).unwrap().into(),
            cells: columns
                .iter()
                .zip(cells)
                .map(|(c, value)| {
                    let cell = TableCell {
                        raw: match value {
                            CellValue::Missing => None,
                            CellValue::Text(t) => Some(t.clone()),
                            // What an invalid cell says is still there.
                            other => Some(format!("{other:?}")),
                        },
                        value: value.clone(),
                        column: "A".into(),
                        row: None,
                    };
                    (c.key.clone(), cell)
                })
                .collect::<BTreeMap<_, _>>(),
            group_rows: Vec::new(),
            parts: Vec::new(),
        })
        .collect();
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

const SALE: [(&str, ColumnType); 4] = [
    ("code", ColumnType::Code),
    ("who", ColumnType::Text),
    ("time", ColumnType::DateTime),
    ("money", ColumnType::Money),
];

fn sale(code: &str, who: &str, time: CellValue, money: i64) -> Vec<CellValue> {
    vec![text(code), text(who), time, CellValue::Money(money)]
}

fn left() -> UserTable {
    table(
        "phieu",
        &SALE,
        &[
            sale("P1", "a", at("10:00:00"), 100),
            sale("P2", "b", at("10:00:00"), 200),
            sale("P3", "", at("10:00:00"), 300),
        ],
    )
}

fn right() -> UserTable {
    table(
        "don",
        &SALE,
        &[
            sale("D1", "A ", at("09:59:00"), 90),
            sale("D2", "a", at("10:03:00"), 150),
            sale("D3", "c", at("10:00:00"), 300),
        ],
    )
}

fn link(extra: &Value) -> TableLink {
    let mut value = json!({
        "id": "k1",
        "name": "Đơn mua",
        "keys": [{ "left": "who", "right": "who" }],
        "columns": [
            { "side": "left", "column": "code", "key": "code", "name": "Mã phiếu" },
            { "side": "right", "column": "code", "key": "new_code", "name": "Mã đơn" },
            { "side": "right", "column": "money", "key": "new_money", "name": "Tiền đơn" }
        ]
    });
    for (key, v) in extra.as_object().unwrap() {
        value[key] = v.clone();
    }
    serde_json::from_value(value).unwrap()
}

fn cell<'a>(table: &'a UserTable, row: usize, key: &str) -> &'a CellValue {
    &table.table.records[row].cells[key].value
}

/// `left code > right code: result, matches of the left, uses of the right`.
fn shown(table: &UserTable) -> Vec<String> {
    let plain = |value: &CellValue| match value {
        CellValue::Missing => "-".to_string(),
        CellValue::Text(t) | CellValue::Decimal(t) => t.clone(),
        CellValue::Invalid(code) => format!("!{code}"),
        other => format!("{other:?}"),
    };
    (0..table.table.records.len())
        .map(|i| {
            let of = |key: &str| plain(cell(table, i, key));
            format!(
                "{} > {}: {}, {}, {}",
                of("code"),
                of("new_code"),
                of("k1_result"),
                of("k1_matches"),
                of("k1_uses")
            )
        })
        .collect()
}

fn linked(left: &UserTable, right: &UserTable, extra: &Value) -> UserTable {
    link::link_table(left, right, &link(extra)).unwrap()
}

fn error(left: &UserTable, right: &UserTable, link: &TableLink) -> &'static str {
    link::link_table(left, right, link).unwrap_err()[0].code
}

#[test]
fn every_match_is_a_line_and_no_left_line_is_lost() {
    let out = linked(&left(), &right(), &json!({}));
    assert_eq!(
        shown(&out),
        [
            "P1 > D1: Có khớp, 2, 1",
            "P1 > D2: Có khớp, 2, 1",
            "P2 > -: Không tìm thấy, 0, -",
            // A blank key is not "not found".
            "P3 > -: Không ghép được, -, -",
        ]
    );
    let labels: Vec<_> = out
        .columns
        .iter()
        .map(|c| c.label.clone().unwrap())
        .collect();
    assert_eq!(
        labels,
        [
            "Mã phiếu",
            "Mã đơn",
            "Tiền đơn",
            "Đơn mua · Kết quả ghép",
            "Đơn mua · Số dòng khớp",
            "Đơn mua · Số lần dùng"
        ]
    );
    assert_eq!(out.columns[2].data_type, ColumnType::Money);
    let issue = &out.table.issues[0];
    assert_eq!(issue.code, "LINK_KEY_MISSING");
    assert_eq!(issue.rows, [SourceRow::from(4)]);
    assert!(!issue.blocking);
}

#[test]
fn a_right_line_used_twice_says_so() {
    let mut twice = left();
    twice.table.records[1].cells.get_mut("who").unwrap().value = text("A");
    let out = linked(&twice, &right(), &json!({}));
    assert_eq!(shown(&out)[0], "P1 > D1: Có khớp, 2, 2");
    assert_eq!(shown(&out)[2], "P2 > D1: Có khớp, 2, 2");
}

#[test]
fn the_time_difference_is_exact_at_both_ends_and_across_midnight() {
    let one = |l: CellValue, r: CellValue, time: Value| {
        let l = table("phieu", &SALE, &[sale("P1", "a", l, 1)]);
        let r = table("don", &SALE, &[sale("D1", "a", r, 1)]);
        let mut time = time;
        time["left"] = json!("time");
        time["right"] = json!("time");
        shown(&linked(&l, &r, &json!({ "time": time })))[0].contains("Có khớp")
    };
    let five = || json!({ "before_minutes": 5, "after_minutes": 5 });
    let noon = || at("12:00:00");
    assert!(one(noon(), at("12:05:00"), five()));
    assert!(!one(noon(), at("12:05:01"), five()));
    assert!(one(noon(), at("11:55:00"), five()));
    assert!(!one(noon(), at("11:54:59"), five()));
    assert!(one(at("23:58:00"), at("4 00:03:00"), five()));
    assert!(one(at("4 00:03:00"), at("23:58:00"), five()));
    // The two sides are separate; blank = no limit; 0 = not at all.
    assert!(one(
        noon(),
        at("4 12:00:00"),
        json!({ "before_minutes": 0 })
    ));
    assert!(!one(noon(), at("11:59:59"), json!({ "before_minutes": 0 })));
    assert!(one(noon(), at("00:00:00"), json!({ "after_minutes": 0 })));
    assert!(!one(noon(), at("12:00:01"), json!({ "after_minutes": 0 })));
}

#[test]
fn conditions_compare_a_left_with_a_right_column() {
    let with = |op: &str| {
        let extra = json!({ "conditions": [{ "left": "money", "op": op, "right": "money" }] });
        shown(&linked(&left(), &right(), &extra))
            .iter()
            .filter(|l| l.starts_with("P1 > D"))
            .map(|l| l[5..7].to_string())
            .collect::<Vec<_>>()
    };
    assert_eq!(with("GT"), ["D1"]);
    assert_eq!(with("LT"), ["D2"]);
    assert_eq!(with("NE"), ["D1", "D2"]);
    assert_eq!(with("EQ"), Vec::<String>::new());
    // Text: without case and outer spaces, as the keys.
    let same = json!({ "conditions": [{ "left": "who", "op": "NE", "right": "who" }] });
    assert_eq!(
        shown(&linked(&left(), &right(), &same))[0],
        "P1 > -: Không tìm thấy, 0, -"
    );
}

#[test]
fn a_blank_compared_cell_is_undecided_not_a_mismatch() {
    let time = json!({ "time": { "left": "time", "right": "time",
        "before_minutes": 5, "after_minutes": 5 } });
    let mut blank = right();
    blank.table.records[1].cells.get_mut("time").unwrap().value = CellValue::Missing;
    // D1 holds, D2 cannot be told: the counts are not known.
    assert_eq!(
        shown(&linked(&left(), &blank, &time))[0],
        "P1 > D1: Có khớp, !LINK_UNDECIDED, 1"
    );
    // Only undecided candidates: not "not found".
    blank.table.records[0].cells.get_mut("time").unwrap().value =
        CellValue::Invalid("DATE_INVALID");
    let out = linked(&left(), &blank, &time);
    assert_eq!(shown(&out)[0], "P1 > -: Không ghép được, -, -");
    let issue = out
        .table
        .issues
        .iter()
        .find(|i| i.code == "LINK_UNDECIDED")
        .unwrap();
    assert_eq!(issue.rows, [SourceRow::from(2)]);
    // Another condition already says no: decided.
    let mut both = time;
    both["conditions"] = json!([{ "left": "money", "op": "EQ", "right": "money" }]);
    assert_eq!(
        shown(&linked(&left(), &blank, &both))[0],
        "P1 > -: Không tìm thấy, 0, -"
    );
}

#[test]
fn an_undecided_pair_leaves_the_uses_of_the_right_line_unknown() {
    let mut l = left();
    l.table.records[1].cells.get_mut("who").unwrap().value = text("a");
    l.table.records[1].cells.get_mut("money").unwrap().value = CellValue::Missing;
    let extra = json!({ "conditions": [{ "left": "money", "op": "GT", "right": "money" }] });
    assert_eq!(
        shown(&linked(&l, &right(), &extra))[0],
        "P1 > D1: Có khớp, 1, !LINK_UNDECIDED"
    );
}

#[test]
fn keys_are_compared_by_value_and_an_invalid_cell_is_no_key() {
    let two = json!({ "keys": [
        { "left": "who", "right": "who" }, { "left": "money", "right": "money" }
    ] });
    let mut l = left();
    let mut r = right();
    r.table.records[1].cells.get_mut("money").unwrap().value = CellValue::Money(100);
    assert_eq!(shown(&linked(&l, &r, &two))[0], "P1 > D2: Có khớp, 1, 1");
    // The same unreadable text on both sides says nothing.
    for t in [&mut l, &mut r] {
        for record in &mut t.table.records {
            record.cells.get_mut("money").unwrap().value = CellValue::Invalid("NOT_MONEY");
        }
    }
    let out = linked(&l, &r, &two);
    assert!(
        shown(&out)
            .iter()
            .all(|line| line.contains("Không ghép được"))
    );
    // The issue of the right table's lines names its own rows.
    assert!(
        out.table
            .issues
            .iter()
            .any(|i| i.code == "LINK_KEY_MISSING" && i.rows.iter().all(|r| r.file == 1))
    );
}

#[test]
fn what_does_not_fit_is_refused() {
    let (l, r) = (left(), right());
    let bad = |extra: Value| error(&l, &r, &link(&extra));
    assert_eq!(bad(json!({ "keys": [] })), "LINK_KEYS_INVALID");
    assert_eq!(
        bad(json!({ "keys": [{ "left": "who", "right": "gone" }] })),
        "LINK_COLUMN_UNKNOWN"
    );
    assert_eq!(
        bad(json!({ "keys": [{ "left": "who", "right": "money" }] })),
        "LINK_TYPE_MISMATCH"
    );
    assert_eq!(
        bad(json!({ "conditions": [{ "left": "who", "op": "GT", "right": "who" }] })),
        "LINK_TYPE_MISMATCH"
    );
    assert_eq!(
        bad(json!({ "time": { "left": "time", "right": "money" } })),
        "LINK_TYPE_MISMATCH"
    );
    // Two output columns with one key or one name would hide one another.
    let col = |key: &str, name: &str| json!({ "side": "left", "column": "code", "key": key, "name": name });
    for columns in [
        json!([col("a", "A"), col("a", "B")]),
        json!([col("a", "A"), col("b", " a")]),
        json!([col("k1_uses", "A")]),
        json!([col("a", "Đơn mua · Số lần dùng")]),
    ] {
        assert_eq!(bad(json!({ "columns": columns })), "LINK_COLUMN_DUPLICATE");
    }
}

#[test]
fn too_many_lines_stop_the_step_and_are_never_cut() {
    let many =
        |name: &str, n: usize| table(name, &SALE, &vec![sale("X", "a", at("10:00:00"), 1); n]);
    let half = link::MAX_LINK_ROWS / 100;
    assert_eq!(
        linked(&many("phieu", 100), &many("don", half), &json!({}))
            .table
            .records
            .len(),
        link::MAX_LINK_ROWS
    );
    assert_eq!(
        error(
            &many("phieu", 100),
            &many("don", half + 1),
            &link(&json!({}))
        ),
        "LINK_TOO_MANY_ROWS"
    );
}

#[test]
fn a_linked_line_knows_the_rows_of_each_table() {
    let out = linked(&left(), &right(), &json!({}));
    let names: Vec<_> = out.files.iter().map(|f| f.file_name.as_str()).collect();
    assert_eq!(names, ["phieu.xlsx", "don.xlsx"]);
    assert_eq!(out.parts, ["phieu", "Đơn mua"]);
    let row = |file, row| SourceRow { file, row };
    let first = &out.table.records[1];
    assert_eq!(first.row, row(0, 2));
    assert_eq!(first.group_rows, [row(0, 2), row(1, 3)]);
    assert_eq!(first.parts, [1, 1]);
    // A right cell points at its own line.
    assert_eq!(first.cells["new_code"].row, Some(row(1, 3)));
    assert_eq!(first.cells["code"].row, None);
    // Without a match the right part is there, empty.
    assert_eq!(out.table.records[2].parts, [1, 0]);

    // Linked again: three parts, in order.
    let again: TableLink = serde_json::from_value(json!({
        "id": "k2", "name": "Lần hai",
        "keys": [{ "left": "new_code", "right": "code" }],
        "columns": [{ "side": "left", "column": "code", "key": "code", "name": "Mã phiếu" }]
    }))
    .unwrap();
    let twice = link::link_table(&out, &right(), &again).unwrap();
    assert_eq!(twice.files.len(), 2, "the same file is listed once");
    assert_eq!(twice.parts, ["phieu", "Đơn mua", "Lần hai"]);
    assert_eq!(
        twice.table.records[1].group_rows,
        [row(0, 2), row(1, 3), row(1, 3)]
    );
    assert_eq!(twice.table.records[1].parts, [1, 1, 1]);
    assert_eq!(
        twice.table.records[1].source_rows(),
        [row(0, 2), row(1, 3)],
        "each source row once"
    );
}

#[test]
fn a_right_table_of_several_files_keeps_its_rows() {
    let mut r = right();
    let mut second = r.files[0].clone();
    second.file_name = "don2.xlsx".into();
    second.sha256 = "2".repeat(64);
    // The left file is among them too, at another place.
    r.files = vec![second, left().files[0].clone()];
    r.table.records[1].row = SourceRow { file: 1, row: 9 };
    let mut l = left();
    l.files[0].schema = r.files[1].schema.clone();
    let out = linked(&l, &r, &json!({}));
    assert_eq!(out.files.len(), 2);
    assert_eq!(
        out.table.records[0].group_rows[1],
        SourceRow { file: 1, row: 2 }
    );
    assert_eq!(
        out.table.records[1].group_rows[1],
        SourceRow { file: 0, row: 9 }
    );
}

fn criteria(value: Value) -> CriteriaSet {
    serde_json::from_value(value).unwrap()
}

fn def() -> DefRef {
    DefRef {
        key: "kt".into(),
        version: 1,
        sha256: "c".repeat(64),
    }
}

/// A table linked to itself has the pairs (A, B) and (B, A): the same rows,
/// two results. History keeps one result per `record_ref`.
#[test]
fn two_pairs_of_the_same_rows_stay_two_results() {
    let t = table(
        "don",
        &SALE,
        &[
            sale("D1", "a", at("10:00:00"), 100),
            sale("D2", "a", at("10:00:00"), 200),
        ],
    );
    let out = linked(
        &t,
        &t,
        &json!({ "conditions": [{ "left": "code", "op": "NE", "right": "code" }] }),
    );
    assert_eq!(out.table.records.len(), 2);
    let set = criteria(json!({
        "name": "Lớn", "message": "Cần kiểm tra", "severity": { "FULL_MATCH": "WARNING" },
        "criteria": [{ "id": "c", "column": "new_money", "test": { "op": "GT", "value": "0" } }],
        "combination": { "kind": "EXPRESSION", "expr": { "op": "CRITERION", "id": "c" } }
    }));
    let (_, outcomes) = check_file("n", &def(), &set, &out).unwrap();
    assert_eq!(outcomes.len(), 2);
    assert_ne!(outcomes[0].record_ref, outcomes[1].record_ref);
}

/// Several pairs share their left row: a pair in the middle that cannot be
/// concluded must still stop the run (CR-014 §3.7).
#[test]
fn an_undetermined_pair_in_the_middle_still_stops() {
    let mut r = right();
    r.table.records[0].cells.get_mut("money").unwrap().value = CellValue::Missing;
    let out = linked(&left(), &r, &json!({}));
    let set = criteria(json!({
        "name": "Có tiền", "message": "Cần kiểm tra", "severity": {},
        "criteria": [
            { "id": "co", "label": "Có khớp", "column": "k1_result", "test": { "op": "EQUALS", "value": "Có khớp" } },
            { "id": "tien", "label": "Có tiền", "column": "new_money", "test": { "op": "GT", "value": "0" } }
        ],
        "combination": { "kind": "CONDITIONAL", "rules": [{
            "id": "r1", "name": "R1", "severity": "WARNING",
            "when": [{ "criterion": "co", "holds": true }],
            "then": [{ "criterion": "tien", "action": "REQUIRE", "message": "Cần kiểm tra" }]
        }] }
    }));
    let errors = check_file("n", &def(), &set, &out).unwrap_err();
    assert_eq!(errors[0].code, "CONDITIONAL_CELL_BLANK");
}

#[test]
fn grouping_and_totals_after_a_link_list_each_source_row_once() {
    let out = linked(&left(), &right(), &json!({}));
    let by = TableGroup {
        by: vec!["code".into()],
        sum: vec!["new_money".into()],
        ..TableGroup::default()
    };
    let (_, grouped) = group_table(&out.columns, &out.table, &by).unwrap();
    let first = &grouped.records[0];
    assert_eq!(first.cells["new_money"].value, CellValue::Money(240));
    let row = |file, row| SourceRow { file, row };
    assert_eq!(first.group_rows, [row(0, 2), row(1, 2), row(1, 3)]);
    assert_eq!(first.parts, Vec::<u32>::new());
    let totals = serde_json::from_value::<Vec<_>>(json!([
        { "id": "t", "name": "T", "columns": [{ "side": "left", "column": "new_money" }] }
    ]))
    .unwrap();
    let rows = totals_table(&out, None, &totals).unwrap().left_rows;
    assert_eq!(
        rows,
        [row(0, 2), row(1, 2), row(1, 3), row(0, 3), row(0, 4)]
    );
}

#[test]
fn a_reconciliation_after_a_link_lists_each_source_row_once() {
    let out = linked(&left(), &right(), &json!({}));
    let set: ReconcileSet = serde_json::from_value(json!({
        "name": "x",
        "keys": [{ "left": "code", "right": "code", "trim": true, "ignore_case": true }],
        "left_aggregation": "NONE", "right_aggregation": "NONE",
        "comparisons": [{ "id": "m", "left": [{ "column": "new_money", "negate": false }], "right": [{ "column": "new_money", "negate": false }] }]
    }))
    .unwrap();
    let side = Side {
        columns: &out.columns,
        records: &out.table.records,
    };
    let table = reconcile_tables::reconcile(&set, side, side).unwrap();
    // A left line with several matches gives several lines of one key.
    assert!(table.rows.iter().any(|row| row.left_duplicate));
    for row in table.rows {
        for rows in [row.left_rows, row.right_rows] {
            let once: std::collections::BTreeSet<_> = rows.iter().copied().collect();
            assert_eq!(rows.len(), once.len(), "{rows:?}");
        }
    }
}

#[test]
fn a_group_keeps_its_name_after_a_link() {
    let mut l = left();
    l.group_by = vec!["code".into()];
    assert_eq!(linked(&l, &right(), &json!({})).group_by, ["code"]);
    // The column is not taken: the record is named by its row.
    let without = json!({ "columns": [
        { "side": "right", "column": "code", "key": "new_code", "name": "Mã đơn" }
    ] });
    assert_eq!(
        linked(&l, &right(), &without).group_by,
        Vec::<String>::new()
    );
}

#[test]
fn a_preview_says_why_each_candidate_is_left_out() {
    let extra = json!({
        "conditions": [{ "left": "money", "op": "GT", "right": "money" }],
        "time": { "left": "time", "right": "time", "before_minutes": 5, "after_minutes": 2 }
    });
    let seen = link::explain(&left(), &right(), &link(&extra), "").unwrap();
    assert_eq!((seen.total, seen.lines.len()), (3, 3));
    let p1 = &seen.lines[0];
    assert_eq!((p1.result, p1.candidates.len()), ("Có khớp", 2));
    // The match first, then the others with each check that failed.
    assert_eq!(p1.candidates[0].reasons, Vec::<String>::new());
    assert!(p1.candidates[0].matched);
    assert_eq!(
        p1.candidates[1].reasons,
        [
            "Không đạt: money lớn hơn money",
            "Lệch giờ: sau 3 phút 0 giây"
        ]
    );
    assert_eq!(seen.lines[1].candidates.len(), 0);
    assert_eq!(seen.lines[2].result, "Không ghép được");
    // The search finds a line by what its cells say.
    let one = link::explain(&left(), &right(), &link(&extra), "p2").unwrap();
    assert_eq!((one.total, one.lines.len()), (1, 1));
}

// --- In a workflow -----------------------------------------------------------

type Line<'a> = (&'a str, &'a str, &'a str, f64);

fn workbook(dir: &std::path::Path, name: &str, lines: &[Line]) -> PathBuf {
    let mut book = Workbook::new();
    let sheet = book.add_worksheet();
    for (col, header) in ["Mã", "Khách", "Giờ", "Tiền"].iter().enumerate() {
        sheet
            .write_string(0, u16::try_from(col).unwrap(), *header)
            .unwrap();
    }
    for (i, (code, who, time, money)) in lines.iter().enumerate() {
        let row = u32::try_from(i + 1).unwrap();
        sheet.write_string(row, 0, *code).unwrap();
        if !who.is_empty() {
            sheet.write_string(row, 1, *who).unwrap();
        }
        sheet
            .write_string(row, 2, format!("03/12/2026 {time}"))
            .unwrap();
        sheet.write_number(row, 3, *money).unwrap();
    }
    let path = dir.join(name);
    book.save(&path).unwrap();
    path
}

fn schema(name: &str) -> Value {
    json!({
        "name": name, "code": name.to_uppercase(),
        "sheet": { "kind": "FIRST" }, "layout": { "kind": "HEADER", "header_row": null },
        "columns": [
            { "key": "code", "label": "Mã", "type": "CODE", "required": true },
            { "key": "who", "label": "Khách", "type": "TEXT", "required": false },
            { "key": "time", "label": "Giờ", "type": "DATE_TIME", "required": false },
            { "key": "money", "label": "Tiền", "type": "MONEY", "required": false }
        ]
    })
}

fn definition() -> Value {
    json!({
        "schema_version": 1, "name": "Ghép",
        "nodes": [
            { "id": "start", "type": "trigger.manual", "position": { "x": 0, "y": 0 }, "params": {} },
            { "id": "a", "type": "source.excel", "position": { "x": 1, "y": 0 }, "params": { "schema": "phieu" } },
            { "id": "b", "type": "source.excel", "position": { "x": 1, "y": 1 }, "params": { "schema": "don" } },
            { "id": "g", "type": "table.link", "position": { "x": 2, "y": 0 }, "params": { "link": {
                "id": "k1", "name": "Đơn mua",
                "keys": [{ "left": "who", "right": "who" }],
                "time": { "left": "time", "right": "time", "before_minutes": 5, "after_minutes": 5 },
                "columns": [
                    { "side": "left", "column": "code", "key": "code", "name": "Mã phiếu" },
                    { "side": "right", "column": "code", "key": "new_code", "name": "Mã đơn" },
                    { "side": "right", "column": "money", "key": "new_money", "name": "Tiền đơn" }
                ]
            } } },
            { "id": "k", "type": "check.criteria", "position": { "x": 3, "y": 0 }, "params": { "criteria": "nhieu" } },
            { "id": "luu", "type": "output.store_run", "position": { "x": 4, "y": 0 }, "params": {} }
        ],
        "edges": [
            { "from": { "node": "start", "port": "start" }, "to": { "node": "a", "port": "start" } },
            { "from": { "node": "start", "port": "start" }, "to": { "node": "b", "port": "start" } },
            { "from": { "node": "a", "port": "table" }, "to": { "node": "g", "port": "left" } },
            { "from": { "node": "b", "port": "table" }, "to": { "node": "g", "port": "right" } },
            { "from": { "node": "g", "port": "table" }, "to": { "node": "k", "port": "table" } },
            { "from": { "node": "k", "port": "findings" }, "to": { "node": "luu", "port": "findings" } }
        ]
    })
}

fn save(conn: &mut Connection, kind: DefinitionKind, key: &str, value: &Value) {
    definition_store::save_draft(conn, LOCAL_USER, kind, key, value, None).unwrap();
}

fn files(dir: &std::path::Path) -> BTreeMap<String, Vec<PathBuf>> {
    BTreeMap::from([
        (
            "a".to_string(),
            vec![workbook(
                dir,
                "phieu.xlsx",
                &[("P1", "a", "10:00:00", 100.0), ("P2", "b", "10:00:00", 1.0)],
            )],
        ),
        (
            "b".to_string(),
            vec![workbook(
                dir,
                "don.xlsx",
                &[
                    ("D1", "a", "09:59:37", 90.0),
                    ("D2", "a", "10:04:00", 150.0),
                    ("D3", "a", "11:00:00", 150.0),
                ],
            )],
        ),
    ])
}

fn ready() -> (
    Connection,
    tempfile::TempDir,
    BTreeMap<String, Vec<PathBuf>>,
) {
    let mut conn = common::database();
    let dir = tempfile::tempdir().unwrap();
    save(
        &mut conn,
        DefinitionKind::SourceSchema,
        "phieu",
        &schema("phieu"),
    );
    save(
        &mut conn,
        DefinitionKind::SourceSchema,
        "don",
        &schema("don"),
    );
    save(
        &mut conn,
        DefinitionKind::CriteriaSet,
        "nhieu",
        &json!({
            "name": "Nhiều đơn phù hợp", "message": "Cần kiểm tra", "severity": { "FULL_MATCH": "WARNING" },
            "criteria": [{ "id": "n", "column": "k1_matches", "test": { "op": "GT", "value": "1" } }],
            "combination": { "kind": "EXPRESSION", "expr": { "op": "CRITERION", "id": "n" } }
        }),
    );
    let files = files(dir.path());
    (conn, dir, files)
}

#[test]
fn a_link_runs_in_a_workflow_is_stored_and_runs_again() {
    let (mut conn, _dir, files) = ready();
    let key = create_workflow(&conn, LOCAL_USER, "Ghép", &definition().to_string()).unwrap();
    let run: EditorRun = run_from_editor(&mut conn, &key, 1, "2026-12-03", &files, true).unwrap();
    assert_eq!(run.status, RunStatus::Completed);
    let shown = run.filters.iter().find(|f| f.node_id == "g").unwrap();
    assert_eq!((shown.total, shown.parts.len()), (3, 2));
    assert_eq!(shown.files, ["phieu.xlsx", "don.xlsx"]);
    let sources: Vec<_> = shown
        .sources
        .iter()
        .map(|s| (s.path.as_str(), s.schema.as_str()))
        .collect();
    let path = |step: &str| files[step][0].to_string_lossy().into_owned();
    assert_eq!(
        sources,
        [(path("a").as_str(), "phieu"), (path("b").as_str(), "don")]
    );
    let stored: Vec<String> = conn
        .prepare("SELECT record_ref FROM record_outcome")
        .unwrap()
        .query_map([], |r| r.get(0))
        .unwrap()
        .collect::<Result<_, _>>()
        .unwrap();
    assert_eq!(stored.len(), 3, "one result per pair is stored");
    let id: String = conn
        .query_row("SELECT id FROM workflow_run", [], |r| r.get(0))
        .unwrap();
    rerun(&mut conn, &id).unwrap();
}

#[test]
fn a_link_that_does_not_fit_fails_with_its_code() {
    let (mut conn, _dir, files) = ready();
    let mut broken = definition();
    broken["nodes"][3]["params"]["link"]["keys"][0]["right"] = json!("gone");
    let run = run_draft(&mut conn, &broken.to_string(), "2026-12-03", &files).unwrap();
    let node = run.nodes.iter().find(|n| n.node_id == "g").unwrap();
    assert_eq!(node.error_code.as_deref(), Some("LINK_COLUMN_UNKNOWN"));
}

/// The preview reads the tables that reach the step, through whatever steps
/// come before it, and runs nothing after.
#[test]
fn a_preview_runs_only_the_steps_before_the_link() {
    let (mut conn, _dir, files) = ready();
    let mut draft = definition();
    // A later step that is not set up does not matter.
    draft["nodes"][4]["params"] = json!({});
    let seen = preview_link(&mut conn, &draft.to_string(), "g", &files, "").unwrap();
    assert_eq!(seen.total, 2);
    let reasons: Vec<_> = seen.lines[0]
        .candidates
        .iter()
        .map(|c| (c.matched, c.reasons.join("; ")))
        .collect();
    assert_eq!(
        reasons,
        [
            (true, String::new()),
            (true, String::new()),
            (false, "Lệch giờ: sau 60 phút 0 giây".to_string())
        ]
    );
}
