//! CMB-003 (CR-046 §3.1, §3.2, §4): "Lấy cả thư mục" and "Gộp các tệp".
//! Synthetic files; the duplicate policy is the owner's (28/12/2026), no
//! accountant-approved fixture exists yet.

mod common;

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

use audit_core::combine::{Choice, Subject};
use audit_core::definition_store::{DefinitionKind, save_draft};
use audit_core::skipped::{FolderRest, LeftOut, SkipReason};
use audit_core::workflow::Days;
use audit_core::workflow_store::{
    EditorRun, FilterTable, RunOptions, create_workflow, list_runs, preview_link, rerun,
    run_detail, run_with, save_editor_run,
};
use calamine::{Reader, open_workbook_auto};
use import_engine::source_table::{CellValue, TableRecord};
use rusqlite::Connection;
use rust_xlsxwriter::Workbook;
use serde_json::{Value, json};
use workflow_engine::execute::RunStatus;

const DAY: &str = "2026-12-06";
const HEAD: [&str; 4] = ["Mã đơn", "Thời gian", "Tên hàng", "Tiền"];

fn workbook(dir: &Path, name: &str, header: &[&str], lines: &[Vec<&str>]) -> PathBuf {
    let path = dir.join(name);
    let mut book = Workbook::new();
    let sheet = book.add_worksheet();
    for (row, cells) in (0..).zip(std::iter::once(&header.to_vec()).chain(lines)) {
        for (col, text) in (0..).zip(cells) {
            match text.parse::<f64>() {
                Ok(number) => sheet.write_number(row, col, number).unwrap(),
                Err(_) => sheet.write_string(row, col, *text).unwrap(),
            };
        }
    }
    book.save(&path).unwrap();
    path
}

fn line<'a>(code: &'a str, time: &'a str, item: &'a str, amount: &'a str) -> Vec<&'a str> {
    vec![code, time, item, amount]
}

/// files → combine → total per order (and the grand total), and a second
/// branch that writes a workbook.
fn setup(conn: &mut Connection) -> String {
    let schema = json!({
        "name": "Hóa đơn", "code": "HD", "sheet": { "kind": "FIRST" },
        "layout": { "kind": "HEADER", "header_row": null },
        "columns": [
            { "key": "code", "label": "Mã đơn", "type": "CODE" },
            { "key": "time", "label": "Thời gian", "type": "DATE_TIME" },
            { "key": "item", "label": "Tên hàng", "type": "TEXT" },
            { "key": "amount", "label": "Tiền", "type": "MONEY" }
        ]
    });
    save_draft(
        conn,
        "LOCAL_USER",
        DefinitionKind::SourceSchema,
        "hd",
        &schema,
        None,
    )
    .unwrap();
    let edge = |from: &str, port: &str, to: &str, input: &str| json!({ "from": { "node": from, "port": port }, "to": { "node": to, "port": input } });
    let definition = json!({
        "schema_version": 1, "name": "Gộp",
        "nodes": [
            { "id": "start", "type": "trigger.manual", "params": {} },
            { "id": "files", "type": "source.files", "params": { "schema": "hd" } },
            { "id": "all", "type": "table.combine", "params": { "date_column": "time", "duplicate_key": ["code"] } },
            { "id": "by", "type": "table.group", "params": { "group_by": ["code"], "sum": ["amount"] } }
        ],
        "edges": [
            edge("start", "start", "files", "start"), edge("files", "files", "all", "files"),
            edge("all", "table", "by", "table")
        ]
    });
    create_workflow(conn, "LOCAL_USER", "Gộp", &definition.to_string()).unwrap()
}

struct Case {
    dir: tempfile::TempDir,
    conn: Connection,
    key: String,
}

fn case() -> Case {
    let mut conn = common::database();
    let key = setup(&mut conn);
    Case {
        dir: tempfile::tempdir().unwrap(),
        conn,
        key,
    }
}

impl Case {
    fn file(&self, name: &str, lines: &[Vec<&str>]) -> PathBuf {
        workbook(self.dir.path(), name, &HEAD, lines)
    }

    fn run(&mut self, files: &[&PathBuf], choices: Vec<Choice>, store: bool) -> EditorRun {
        let files: BTreeMap<String, Vec<PathBuf>> =
            [("files".into(), files.iter().map(|p| (*p).clone()).collect())].into();
        let options = RunOptions {
            store,
            choices: if choices.is_empty() {
                BTreeMap::new()
            } else {
                [("all".to_string(), choices)].into()
            },
            ..RunOptions::default()
        };
        run_with(&mut self.conn, &self.key, 1, DAY, &files, options).unwrap()
    }
}

fn shown<'a>(run: &'a EditorRun, node: &str, port: &str) -> &'a FilterTable {
    let mut tables = run.filters.iter();
    tables
        .find(|t| t.node_id == node && t.port == port)
        .unwrap_or_else(|| panic!("{node}.{port}: {:?}", run.nodes))
}

fn cell(record: &TableRecord, key: &str) -> String {
    match &record.cells[key].value {
        CellValue::Text(text) | CellValue::Decimal(text) => text.clone(),
        CellValue::Money(amount) => amount.to_string(),
        CellValue::DateTime(at) => at.to_string(),
        CellValue::Missing => "-".into(),
        CellValue::Invalid(code) => format!("!{code}"),
    }
}

fn column(table: &FilterTable, key: &str) -> Vec<String> {
    table.rows.iter().map(|r| cell(r, key)).collect()
}

const ONE: [&str; 4] = ["HD1", "01/12/2026 23:59", "Áo", "10"];
const TWO: [&str; 4] = ["HD2", "02/12/2026 00:00", "Quần", "20"];
const TWO_B: [&str; 4] = ["HD2", "02/12/2026 00:00", "Mũ", "5"];
const THREE: [&str; 4] = ["HD3", "03/12/2026 09:00", "Áo", "30"];

/// AC-1, AC-3, AC-8, AC-10: a day file inside a period file changes no total;
/// what is left out is listed, nothing is lost, and names decide nothing.
#[test]
fn an_order_in_two_files_counts_once() {
    let mut case = case();
    let period = case.file(
        "ky.xlsx",
        &[ONE.into(), TWO.into(), TWO_B.into(), THREE.into()],
    );
    // The lines of HD2 in another order are the same order.
    let day = case.file("ngay.xlsx", &[TWO_B.into(), TWO.into()]);
    let alone = case.run(&[&period], vec![], false);
    let both = case.run(&[&period, &day], vec![], false);
    assert_eq!(both.status, RunStatus::Completed);
    let totals = |run: &EditorRun| {
        let table = shown(run, "by", "table");
        let codes = column(table, "code").into_iter();
        codes.zip(column(table, "amount")).collect::<Vec<_>>()
    };
    assert_eq!(totals(&alone), totals(&both));
    assert_eq!(totals(&both)[1], ("HD2".into(), "25".into()));
    let left = shown(&both, "all", "duplicates");
    assert_eq!(column(left, "ly_do"), ["Giống hệt, đã bỏ"; 2]);
    assert_eq!(column(left, "giu_o_tep"), ["ky.xlsx"; 2]);
    assert_eq!(column(left, "ten_tep"), ["ngay.xlsx"; 2]);
    let table = shown(&both, "all", "table");
    assert_eq!(table.total + left.total, 6, "rows read = kept + left out");
    assert_eq!(
        column(table, "ngay_giao_dich"),
        [
            "2026-12-01 00:00:00",
            "2026-12-02 00:00:00",
            "2026-12-02 00:00:00",
            "2026-12-03 00:00:00"
        ]
    );
    let did = &both.combined["all"];
    assert_eq!(
        (did.files, did.identical, did.keyless, did.undated),
        (2, 1, 0, 0)
    );

    // Other names: the copy kept is another, the numbers are not.
    let renamed = case.file("a.xlsx", &[TWO_B.into(), TWO.into()]);
    let other = case.run(&[&period, &renamed], vec![], false);
    let sorted = |run| {
        let mut all = totals(run);
        all.sort();
        all
    };
    assert_eq!(sorted(&other), totals(&both));
    assert_eq!(
        column(shown(&other, "all", "duplicates"), "ten_tep"),
        ["ky.xlsx"; 2]
    );
}

/// AC-4: a line repeated within one file is an ordinary order, and how often
/// it repeats is part of the content.
#[test]
fn repeated_lines_of_one_file_stay_and_count_as_content() {
    let mut case = case();
    let twice = case.file("a.xlsx", &[ONE.into(), ONE.into()]);
    let run = case.run(&[&twice], vec![], false);
    assert_eq!(shown(&run, "all", "table").total, 2);
    let once = case.file("b.xlsx", &[ONE.into()]);
    let run = case.run(&[&twice, &once], vec![], false);
    assert_eq!(run.conflicts["all"].len(), 1);
}

/// AC-5: nothing runs or is stored until a file is picked; the choice is kept
/// with the run, for "Lưu" and "Chạy lại".
#[test]
fn an_order_that_differs_waits_for_the_user() {
    let mut case = case();
    let a = case.file("a.xlsx", &[ONE.into(), TWO.into()]);
    let changed = line("HD2", "02/12/2026 00:00", "Quần", "99");
    let b = case.file("b.xlsx", &[changed, THREE.into()]);
    let run = case.run(&[&a, &b], vec![], true);
    assert_eq!(run.status, RunStatus::Failed);
    assert!(run.workflow_run_id.is_none() && run.inputs.is_none());
    assert_eq!(list_runs(&case.conn, &case.key, 10).unwrap().len(), 0);
    let conflict = &run.conflicts["all"][0];
    assert_eq!(
        (conflict.subject, &conflict.key),
        (Subject::Order, &vec!["HD2".to_string()])
    );
    let differs: Vec<_> = conflict.columns.iter().filter(|c| c.differs).collect();
    assert_eq!(differs.len(), 1);
    assert_eq!(differs[0].label, "Tiền");
    let names: Vec<_> = conflict
        .files
        .iter()
        .map(|f| f.file_name.as_str())
        .collect();
    assert_eq!(names, ["a.xlsx", "b.xlsx"]);
    assert_eq!(conflict.files[1].rows[0].row, 2);
    assert!(!conflict.files[1].rows[0].same);

    let pick = |sha256: &str| Choice {
        subject: Subject::Order,
        key: vec!["HD2".into()],
        sha256: sha256.into(),
    };
    let chosen = pick(&conflict.files[1].sha256);
    let run = case.run(&[&a, &b], vec![chosen.clone()], false);
    assert_eq!(
        column(shown(&run, "by", "table"), "amount"),
        ["10", "99", "30"]
    );
    let left = shown(&run, "all", "duplicates");
    assert_eq!(column(left, "ly_do"), ["Khác nội dung, bạn chọn b.xlsx"]);
    assert_eq!(column(left, "cot_khac"), ["Tiền"]);
    assert_eq!(run.combined["all"].chosen[0].file_name, "b.xlsx");

    let inputs: Value = run.inputs.clone().unwrap();
    let saved = save_editor_run(&mut case.conn, &case.key, 1, DAY, &inputs).unwrap();
    assert_eq!(saved.combined, run.combined);
    let id = saved.workflow_run_id.unwrap();
    let again = rerun(&mut case.conn, &id);
    // No check step: a rerun stores no findings, but its log has the choice.
    assert!(again.is_err());
    for logged in list_runs(&case.conn, &case.key, 10).unwrap() {
        let kept = run_detail(&case.conn, &logged.id).unwrap().inputs.unwrap();
        assert_eq!(kept.combined, run.combined);
    }

    // A file that is not one of the order's, or an order with nothing to pick.
    let error = |run: &EditorRun| {
        let step = run.nodes.iter().find(|n| n.node_id == "all").unwrap();
        step.error_code.clone()
    };
    let wrong = case.run(&[&a, &b], vec![pick("khac")], false);
    assert_eq!(error(&wrong).as_deref(), Some("COMBINE_CHOICE_INVALID"));
    let stale = case.run(&[&a], vec![chosen], false);
    assert_eq!(error(&stale).as_deref(), Some("COMBINE_CHOICE_INVALID"));
}

/// AC-9, UX-06: a column some files lack is added; the cell of the others is
/// neither blank nor zero, and is not a difference between copies.
#[test]
fn a_column_of_some_files_is_added_and_never_blank_elsewhere() {
    let mut case = case();
    let a = case.file("a.xlsx", &[ONE.into(), TWO.into()]);
    let b = workbook(
        case.dir.path(),
        "b.xlsx",
        &["Mã đơn", "Thời gian", "Tên hàng", "Tiền", "Ghi chú"],
        &[
            [&TWO[..], &["đã sửa"]].concat(),
            [&THREE[..], &["mới"]].concat(),
        ],
    );
    // Without its amount: declared, not required.
    let c = workbook(
        case.dir.path(),
        "c.xlsx",
        &["Mã đơn", "Thời gian", "Tên hàng"],
        &[vec!["HD4", "04/12/2026 08:00", "Áo"]],
    );
    let run = case.run(&[&a, &b, &c], vec![], false);
    let table = shown(&run, "all", "table");
    let extra = &run.combined["all"].extra;
    assert_eq!(
        (extra[0].label.as_str(), &extra[0].files),
        ("Ghi chú", &vec!["b.xlsx".to_string()])
    );
    assert_eq!(column(table, "code"), ["HD1", "HD2", "HD3", "HD4"]);
    assert_eq!(
        column(table, "+ghi chú"),
        ["!COLUMN_ABSENT", "đã sửa", "mới", "!COLUMN_ABSENT"],
        "HD2 is kept from the file with more columns"
    );
    assert_eq!(
        column(shown(&run, "by", "table"), "amount").last().unwrap(),
        "!COLUMN_ABSENT",
        "no amount column is not an amount of zero"
    );
}

/// AC-12: lines without a code or a day stay, are listed apart, and the run
/// does not show as complete.
#[test]
fn lines_without_a_code_or_a_day_are_kept_and_told() {
    let mut case = case();
    let nameless = line("", "02/12/2026 10:00", "Áo", "7");
    let a = case.file("a.xlsx", &[ONE.into(), nameless.clone()]);
    let undated = line("HD5", "hôm qua", "Áo", "8");
    let b = case.file("b.xlsx", &[nameless, undated, THREE.into()]);
    let run = case.run(&[&a, &b], vec![], false);
    assert_eq!(run.status, RunStatus::Partial);
    assert_eq!(shown(&run, "all", "table").total, 5);
    assert_eq!(
        column(shown(&run, "all", "keyless"), "ten_tep"),
        ["a.xlsx", "b.xlsx"]
    );
    assert_eq!(column(shown(&run, "all", "undated"), "code"), ["HD5"]);
    let did = &run.combined["all"];
    assert_eq!((did.keyless, did.undated), (2, 1));
}

#[test]
fn the_same_file_twice_is_read_once_and_a_broken_one_is_named() {
    let mut case = case();
    let a = case.file("a.xlsx", &[ONE.into()]);
    let copy = case.dir.path().join("b.xlsx");
    std::fs::copy(&a, &copy).unwrap();
    let run = case.run(&[&a, &copy], vec![], false);
    assert_eq!(run.status, RunStatus::Completed);
    assert_eq!(run.combined["all"].files, 1);
    let skipped = &run.skipped["files"][0];
    assert_eq!(
        (skipped.file_name.as_str(), skipped.reason),
        ("b.xlsx", SkipReason::Identical)
    );
    assert!(!skipped.affects);

    let broken = case.dir.path().join("loi.xlsx");
    std::fs::write(&broken, "không phải Excel").unwrap();
    let run = case.run(&[&a, &broken], vec![], false);
    assert_eq!(run.problem_files["files"], "loi.xlsx");
    assert!(run.combined.is_empty());
}

/// An end-of-day report of `day`: documents under one "TM" heading `gap` rows
/// further down, and the section total printed as `total`.
fn report(dir: &Path, name: &str, day: &str, gap: u32, total: f64, codes: &[&str]) -> PathBuf {
    let mut book = Workbook::new();
    let sheet = book.add_worksheet();
    sheet
        .write_string(4, 1, format!("Ngày bán:  {day}"))
        .unwrap();
    sheet.write_string(5, 1, "Chi nhánh: Quận 1").unwrap();
    sheet.write_string(9, 1, "Mã chứng từ").unwrap();
    sheet
        .write_string(11, 1, format!("Hóa đơn: {}", codes.len()))
        .unwrap();
    sheet.write_number(11, 12, total).unwrap();
    sheet.write_string(12 + gap, 1, "TM").unwrap();
    for (row, code) in (13 + gap..).zip(codes) {
        sheet.write_string(row, 1, *code).unwrap();
        sheet.write_number(row, 12, 100).unwrap();
    }
    let path = dir.join(name);
    book.save(&path).unwrap();
    path
}

fn run_reports(files: &[PathBuf], choices: Vec<Choice>) -> EditorRun {
    let mut conn = common::database();
    let schema = json!({
        "name": "Báo cáo", "code": "BC", "sheet": { "kind": "FIRST" },
        "layout": { "kind": "KIOTVIET_DAILY_REPORT" }, "columns": []
    });
    let kind = DefinitionKind::SourceSchema;
    save_draft(&mut conn, "LOCAL_USER", kind, "bc", &schema, None).unwrap();
    let edge = |from: &str, port: &str, to: &str, input: &str| json!({ "from": { "node": from, "port": port }, "to": { "node": to, "port": input } });
    let totals = json!({ "table": "section_totals", "columns": ["label", "gross_amount"] });
    let definition = json!({
        "schema_version": 1, "name": "Báo cáo",
        "nodes": [
            { "id": "start", "type": "trigger.manual", "params": {} },
            { "id": "files", "type": "source.files", "params": { "schema": "bc" } },
            { "id": "all", "type": "table.combine", "params": {} },
            { "id": "totals", "type": "table.filter", "params": totals }
        ],
        "edges": [
            edge("start", "start", "files", "start"), edge("files", "files", "all", "files"),
            edge("all", "table", "totals", "table")
        ]
    });
    let key = create_workflow(&conn, "LOCAL_USER", "BC", &definition.to_string()).unwrap();
    let options = RunOptions {
        choices: [("all".to_string(), choices)].into(),
        ..RunOptions::default()
    };
    let files = [("files".to_string(), files.to_vec())].into();
    run_with(&mut conn, &key, 1, DAY, &files, options).unwrap()
}

/// AC-7: one code in the reports of two days is two documents. Two exports of
/// one day are one report, also when a line above moved its rows.
#[test]
fn reports_are_told_apart_by_branch_and_day() {
    let dir = tempfile::tempdir().unwrap();
    let at = |name: &str, day: &str, gap: u32| {
        report(dir.path(), name, day, gap, 200.0, &["HD1", "HD2"])
    };
    let files = [
        at("a.xlsx", "03/12/2026", 0),
        at("b.xlsx", "03/12/2026", 2),
        at("c.xlsx", "04/12/2026", 0),
    ];
    let run = run_reports(&files, vec![]);
    let documents = shown(&run, "all", "table");
    assert_eq!(
        column(documents, "document_code"),
        ["HD1", "HD2", "HD1", "HD2"]
    );
    assert_eq!(
        column(documents, "ten_tep"),
        ["a.xlsx", "a.xlsx", "c.xlsx", "c.xlsx"]
    );
    assert_eq!(run.combined["all"].identical, 2);
    assert_eq!(
        column(shown(&run, "totals", "table"), "gross_amount"),
        ["200", "200"]
    );
}

/// The totals of a report cannot be split by order: the user picks a report.
#[test]
fn reports_whose_totals_differ_wait_for_the_user() {
    let dir = tempfile::tempdir().unwrap();
    let day = "03/12/2026";
    let files = [
        report(dir.path(), "a.xlsx", day, 0, 200.0, &["HD1"]),
        report(dir.path(), "b.xlsx", day, 0, 300.0, &["HD1", "HD2"]),
    ];
    let run = run_reports(&files, vec![]);
    let conflicts = &run.conflicts["all"];
    assert_eq!(conflicts.len(), 1);
    assert_eq!(conflicts[0].subject, Subject::Report);
    assert_eq!(conflicts[0].key, ["Quận 1", "2026-12-03"]);
    let choice = Choice {
        subject: Subject::Report,
        key: conflicts[0].key.clone(),
        sha256: conflicts[0].files[1].sha256.clone(),
    };
    let run = run_reports(&files, vec![choice]);
    assert_eq!(
        column(shown(&run, "totals", "table"), "gross_amount"),
        ["300"]
    );
    assert_eq!(
        column(shown(&run, "all", "table"), "document_code"),
        ["HD1", "HD2"]
    );
}

/// M-01: the files go to "Gộp các tệp" only.
#[test]
fn the_files_of_a_folder_go_only_to_the_combine_step() {
    let edge = |from: &str, port: &str, to: &str, input: &str| json!({ "from": { "node": from, "port": port }, "to": { "node": to, "port": input } });
    let definition = json!({
        "schema_version": 1, "name": "Sai",
        "nodes": [
            { "id": "start", "type": "trigger.manual", "params": {} },
            { "id": "files", "type": "source.files", "params": { "schema": "hd" } },
            { "id": "by", "type": "table.group", "params": { "group_by": ["code"] } }
        ],
        "edges": [edge("start", "start", "files", "start"), edge("files", "files", "by", "table")]
    });
    let errors = audit_core::workflow_store::check(&definition.to_string());
    assert_eq!(
        errors[0].message,
        "Lấy cả thư mục chỉ nối được vào Gộp các tệp."
    );
}

/// A code made of a day: one file has the day as text, the other as an Excel
/// date. It is one order, not two (its money would count twice).
#[test]
fn a_date_in_the_key_is_compared_by_its_value() {
    let mut case = case();
    let kind = DefinitionKind::SourceSchema;
    let schema = json!({
        "name": "Phiếu", "code": "P", "sheet": { "kind": "FIRST" },
        "layout": { "kind": "HEADER", "header_row": null },
        "columns": [
            { "key": "code", "label": "Mã đơn", "type": "CODE" },
            { "key": "time", "label": "Thời gian", "type": "DATE_TIME" }
        ]
    });
    save_draft(&mut case.conn, "LOCAL_USER", kind, "p", &schema, None).unwrap();
    let edge = |from: &str, port: &str, to: &str, input: &str| json!({ "from": { "node": from, "port": port }, "to": { "node": to, "port": input } });
    let definition = json!({
        "schema_version": 1, "name": "Phiếu",
        "nodes": [
            { "id": "start", "type": "trigger.manual", "params": {} },
            { "id": "files", "type": "source.files", "params": { "schema": "p" } },
            { "id": "all", "type": "table.combine", "params": { "date_column": "time", "duplicate_key": ["code", "time"] } }
        ],
        "edges": [edge("start", "start", "files", "start"), edge("files", "files", "all", "files")]
    });
    case.key = create_workflow(&case.conn, "LOCAL_USER", "P", &definition.to_string()).unwrap();
    let text = case.file("a.xlsx", &[ONE.into()]);
    let real = case.dir.path().join("b.xlsx");
    let mut book = Workbook::new();
    let sheet = book.add_worksheet();
    for (col, label) in (0..).zip(HEAD) {
        sheet.write_string(0, col, label).unwrap();
    }
    let at = rust_xlsxwriter::ExcelDateTime::parse_from_str("2026-12-01T23:59:00").unwrap();
    let format = rust_xlsxwriter::Format::new().set_num_format("dd/mm/yyyy hh:mm");
    sheet.write_string(1, 0, "HD1").unwrap();
    sheet
        .write_datetime_with_format(1, 1, &at, &format)
        .unwrap();
    sheet.write_string(1, 2, "Áo").unwrap();
    sheet.write_number(1, 3, 10).unwrap();
    book.save(&real).unwrap();
    let run = case.run(&[&text, &real], vec![], false);
    assert_eq!(shown(&run, "all", "table").total, 1, "{:?}", run.conflicts);
    assert_eq!(shown(&run, "all", "duplicates").total, 1);
}

/// The screen shows where the files differ, also when only the number of
/// times a line repeats does; and the order's day.
#[test]
fn a_conflict_shows_the_line_too_many() {
    let mut case = case();
    let twice = case.file("a.xlsx", &[ONE.into(), ONE.into()]);
    let once = case.file("b.xlsx", &[ONE.into()]);
    let run = case.run(&[&twice, &once], vec![], false);
    let conflict = &run.conflicts["all"][0];
    let same = |file: usize| {
        let rows = conflict.files[file].rows.iter();
        rows.map(|r| (r.row, r.same)).collect::<Vec<_>>()
    };
    assert_eq!(same(0), [(3, false), (2, true)], "what differs comes first");
    assert_eq!(same(1), [(2, true)]);
    assert_eq!(conflict.day.as_deref(), Some("2026-12-01"));
}

/// A row with nothing but a note or a line number is blank, as "Lấy một tệp
/// Excel" reads it; a second column of the same header is seen.
#[test]
fn undeclared_columns_make_no_lines_and_none_is_missed() {
    let mut case = case();
    let head = [
        "Mã đơn",
        "Thời gian",
        "Tên hàng",
        "Tiền",
        "Ghi chú",
        "Ghi chú",
    ];
    let wide = |name: &str, second: &str| {
        let order = [&ONE[..], &["x", second]].concat();
        let footer = vec!["", "", "", "", "Tổng cộng", ""];
        workbook(case.dir.path(), name, &head, &[order, footer])
    };
    let (a, b) = (wide("a.xlsx", "một"), wide("b.xlsx", "hai"));
    let run = case.run(&[&a], vec![], false);
    assert_eq!(run.status, RunStatus::Completed);
    assert_eq!(shown(&run, "all", "table").total, 1);
    let labels: Vec<_> = run.combined["all"]
        .extra
        .iter()
        .map(|c| c.label.as_str())
        .collect();
    assert_eq!(labels, ["Ghi chú", "Ghi chú (2)"]);
    let run = case.run(&[&a, &b], vec![], false);
    let differs = run.conflicts["all"][0].columns.iter().filter(|c| c.differs);
    assert_eq!(
        differs.map(|c| c.label.as_str()).collect::<Vec<_>>(),
        ["Ghi chú (2)"]
    );
}

/// The combined files reconciled with one file, blanks as zero, and exported.
fn reconciled_and_exported(conn: &mut Connection) -> String {
    let set = json!({
        "name": "So", "keys": [{ "left": "code", "right": "code", "trim": true, "ignore_case": false }],
        "left_aggregation": "SUM_BY_KEY", "right_aggregation": "SUM_BY_KEY",
        "comparisons": [{ "id": "t", "blank_as": "ZERO", "left": [{ "column": "amount" }], "right": [{ "column": "amount" }] }],
        "missing": { "left_only": "WARNING", "right_only": "WARNING" }
    });
    let kind = DefinitionKind::ReconcileSet;
    save_draft(conn, "LOCAL_USER", kind, "so", &set, None).unwrap();
    let edge = |from: &str, port: &str, to: &str, input: &str| json!({ "from": { "node": from, "port": port }, "to": { "node": to, "port": input } });
    let definition = json!({
        "schema_version": 1, "name": "So",
        "nodes": [
            { "id": "start", "type": "trigger.manual", "params": {} },
            { "id": "files", "type": "source.files", "params": { "schema": "hd" } },
            { "id": "other", "type": "source.excel", "params": { "schema": "hd" } },
            { "id": "all", "type": "table.combine", "params": { "date_column": "time", "duplicate_key": ["code"] } },
            { "id": "pair", "type": "reconcile.tables", "params": { "set": "so" } },
            { "id": "out", "type": "output.excel", "params": { "name": "KQ" } }
        ],
        "edges": [
            edge("start", "start", "files", "start"), edge("start", "start", "other", "start"),
            edge("files", "files", "all", "files"), edge("all", "table", "pair", "left"),
            edge("other", "table", "pair", "right"), edge("pair", "findings", "out", "findings")
        ]
    });
    create_workflow(conn, "LOCAL_USER", "So", &definition.to_string()).unwrap()
}

/// AC-9, AC-12, AC-20 and "Chạy lại", through a reconcile step and "Xuất
/// Excel": what is not known is told, never counted as zero or as one-sided.
#[test]
fn later_steps_and_a_repeated_run_know_what_is_missing() {
    let mut case = case();
    case.key = reconciled_and_exported(&mut case.conn);
    // HD1 without an amount column, HD2 to choose, a line without a code.
    let a = workbook(
        case.dir.path(),
        "a.xlsx",
        &HEAD[..3],
        &[ONE[..3].to_vec(), vec!["", "01/12/2026 08:00", "Áo"]],
    );
    let b = case.file("b.xlsx", &[TWO.into()]);
    let c = case.file("c.xlsx", &[line("HD2", "02/12/2026 00:00", "Quần", "99")]);
    // HD3 is in the file the user unticks.
    let unticked = case.file("d.xlsx", &[THREE.into()]);
    let right = case.file(
        "bc.xlsx",
        &[
            line("HD1", "x", "x", "0"),
            line("HD2", "x", "x", "99"),
            THREE.into(),
        ],
    );
    let out = tempfile::tempdir().unwrap();
    let options = |choices: Vec<Choice>| RunOptions {
        store: true,
        output_dir: Some(out.path().to_path_buf()),
        rest: [(
            "files".to_string(),
            FolderRest::Look {
                from: "0001-01-01".into(),
                to: "9999-12-31".into(),
                files: vec![LeftOut {
                    path: unticked.clone(),
                    reason: SkipReason::Unticked,
                }],
            },
        )]
        .into(),
        choices: [("all".to_string(), choices)].into(),
        ..RunOptions::default()
    };
    let files: BTreeMap<String, Vec<PathBuf>> = [
        ("files".to_string(), vec![a, b, c]),
        ("other".to_string(), vec![right]),
    ]
    .into();
    let mut run = |choices: Vec<Choice>| {
        run_with(&mut case.conn, &case.key, 1, DAY, &files, options(choices)).unwrap()
    };
    let choice = |sha256: &str| Choice {
        subject: Subject::Order,
        key: vec!["HD2".into()],
        sha256: sha256.into(),
    };
    let waiting = run(vec![]);
    let picked = waiting.conflicts["all"][0].files[1].sha256.clone();
    // A choice of a file that changed: nothing is stored or written either.
    let stale = run(vec![choice("cũ")]);
    assert!(stale.workflow_run_id.is_none() && stale.exported.is_empty());
    assert_eq!(std::fs::read_dir(out.path()).unwrap().count(), 0);

    let done = run(vec![choice(&picked)]);
    assert_eq!(done.status, RunStatus::Partial);
    let did = &done.combined["all"];
    assert_eq!((did.files, did.left_out, did.keyless), (3, 1, 1));
    let rows = &done.reconciles[0].table.rows;
    let row = |code: &str| rows.iter().find(|r| r.key[0] == code).unwrap();
    let left = |code: &str| row(code).comparisons[0].left.clone();
    assert_eq!(left("HD1"), CellValue::Invalid("COLUMN_ABSENT"), "not zero");
    assert_eq!(left("HD2"), CellValue::Money(99));
    assert!(row("HD3").other_side_unread);
    assert!(done.findings.is_empty(), "{:?}", done.findings);
    let mut book = open_workbook_auto(&done.exported[0]).unwrap();
    let list = book.worksheet_range_at(0).unwrap().unwrap();
    let mut cells = list.used_cells().map(|(_, _, cell)| cell.to_string());
    let notice = cells.find(|c| c.starts_with("Chưa đầy đủ")).unwrap();
    assert!(
        notice.contains("không đọc tệp d.xlsx") && notice.contains("1 dòng trống mã đơn"),
        "{notice}"
    );

    let id = done.workflow_run_id.unwrap();
    let again = rerun(&mut case.conn, &id).unwrap();
    for id in [id, again.workflow_run_id] {
        let kept = run_detail(&case.conn, &id).unwrap();
        assert_eq!(kept.run.status, "PARTIAL");
        let inputs = kept.inputs.unwrap();
        assert_eq!(inputs.combined["all"], *did);
        assert_eq!(inputs.skipped[0].file_name, "d.xlsx");
    }
}

/// files → combine → "Lọc dòng" by a range of days → total per order.
fn ranged_case() -> Case {
    let mut case = case();
    let edge = |from: &str, port: &str, to: &str, input: &str| json!({ "from": { "node": from, "port": port }, "to": { "node": to, "port": input } });
    let definition = json!({
        "schema_version": 1, "name": "Khoảng ngày",
        "nodes": [
            { "id": "start", "type": "trigger.manual", "params": {} },
            { "id": "files", "type": "source.files", "params": { "schema": "hd" } },
            { "id": "all", "type": "table.combine", "params": { "date_column": "time", "duplicate_key": ["code"] } },
            { "id": "days", "type": "table.filter", "params": { "columns": ["code", "amount"], "range_column": "ngay_giao_dich" } },
            { "id": "by", "type": "table.group", "params": { "group_by": ["code"], "sum": ["amount"] } }
        ],
        "edges": [
            edge("start", "start", "files", "start"), edge("files", "files", "all", "files"),
            edge("all", "table", "days", "table"), edge("days", "table", "by", "table")
        ]
    });
    case.key = create_workflow(&case.conn, "LOCAL_USER", "K", &definition.to_string()).unwrap();
    case
}

fn run_days(case: &mut Case, file: &Path, days: Option<(&str, &str)>, store: bool) -> EditorRun {
    let files = [("files".to_string(), vec![file.to_path_buf()])].into();
    let ranges = days.map(|(from, to)| {
        let (from, to) = (from.to_string(), to.to_string());
        ("days".to_string(), Days { from, to })
    });
    let options = RunOptions {
        store,
        ranges: ranges.into_iter().collect(),
        ..RunOptions::default()
    };
    run_with(&mut case.conn, &case.key, 1, DAY, &files, options).unwrap()
}

/// CR-046 §3.3, AC-10: both ends are in the range by the calendar day; what is
/// outside is counted and listed, and a line without a day is in no range.
#[test]
fn a_range_of_days_keeps_both_ends_and_tells_the_rest() {
    let mut case = ranged_case();
    let clean = case.file("a.xlsx", &[ONE.into(), TWO.into(), THREE.into()]);
    let run = run_days(&mut case, &clean, Some(("2026-12-01", "2026-12-02")), false);
    assert_eq!(run.status, RunStatus::Completed, "outside is not a gap");
    // 23:59 of the first day, 00:00 of the last.
    assert_eq!(column(shown(&run, "by", "table"), "code"), ["HD1", "HD2"]);
    assert_eq!(column(shown(&run, "days", "outside"), "code"), ["HD3"]);
    let told = &run.ranged["days"];
    assert_eq!((told.kept, told.outside, told.undated), (2, 1, 0));
    assert_eq!(told.first.as_deref(), Some("2026-12-01"));
    assert_eq!(told.last.as_deref(), Some("2026-12-03"));

    let gaps = [
        ONE.into(),
        line("HD8", "", "Áo", "1"),
        line("HD9", "32/12/2026", "Áo", "1"),
    ];
    let gaps = case.file("b.xlsx", &gaps);
    let run = run_days(&mut case, &gaps, Some(("2026-12-01", "2026-12-31")), false);
    assert_eq!(run.status, RunStatus::Partial);
    assert_eq!(
        column(shown(&run, "days", "undated"), "code"),
        ["HD8", "HD9"]
    );
}

/// The days are of the run: without them the step stops, and a stored run is
/// saved and repeated with its own.
#[test]
fn a_run_keeps_the_days_it_was_asked_for() {
    let mut case = ranged_case();
    let file = case.file("a.xlsx", &[ONE.into(), TWO.into(), THREE.into()]);
    let code = |run: &EditorRun| {
        let step = run.nodes.iter().find(|n| n.node_id == "days").unwrap();
        step.error_code.clone().unwrap_or_default()
    };
    assert_eq!(
        code(&run_days(&mut case, &file, None, false)),
        "FILTER_RANGE_MISSING"
    );
    for days in [("2026-12-03", "2026-12-01"), ("2026-12-01", "31/12/2026")] {
        assert_eq!(
            code(&run_days(&mut case, &file, Some(days), false)),
            "FILTER_RANGE_INVALID"
        );
    }
    let run = run_days(&mut case, &file, Some(("2026-12-02", "2026-12-03")), false);
    let inputs = run.inputs.clone().unwrap();
    let saved = save_editor_run(&mut case.conn, &case.key, 1, DAY, &inputs).unwrap();
    assert_eq!(column(shown(&saved, "by", "table"), "code"), ["HD2", "HD3"]);
    // It has no check to store, but its log keeps the days.
    let kept = run_detail(&case.conn, &saved.workflow_run_id.unwrap()).unwrap();
    assert_eq!(kept.inputs.unwrap().ranged, run.ranged);
    // "Chạy lại" says it has nothing to store, after logging what it did.
    assert!(rerun(&mut case.conn, &kept.run.id).is_err());
    let again = list_runs(&case.conn, &case.key, 10).unwrap();
    let again = again.iter().find(|r| r.id != kept.run.id).unwrap();
    let again = run_detail(&case.conn, &again.id).unwrap();
    assert_eq!(again.inputs.unwrap().ranged, run.ranged);
}

/// The preview of "Dò và ghép bảng" has no days to ask for: it looks at all.
#[test]
fn the_link_preview_works_behind_a_range_of_days() {
    let mut case = ranged_case();
    let edge = |from: &str, port: &str, to: &str, input: &str| json!({ "from": { "node": from, "port": port }, "to": { "node": to, "port": input } });
    let column = |side: &str| json!({ "side": side, "column": "code", "key": side, "name": side });
    let definition = json!({
        "schema_version": 1, "name": "Xem trước",
        "nodes": [
            { "id": "start", "type": "trigger.manual", "params": {} },
            { "id": "one", "type": "source.excel", "params": { "schema": "hd" } },
            { "id": "days", "type": "table.filter", "params": { "columns": ["code"], "range_column": "time" } },
            { "id": "link", "type": "table.link", "params": { "link": {
                "id": "don", "name": "Đơn", "keys": [{ "left": "code", "right": "code" }], "conditions": [],
                "columns": [column("left"), column("right")]
            } } }
        ],
        "edges": [
            edge("start", "start", "one", "start"), edge("one", "table", "days", "table"),
            edge("days", "table", "link", "left"), edge("one", "table", "link", "right")
        ]
    });
    let file = case.file("a.xlsx", &[ONE.into(), THREE.into()]);
    let files = [("one".to_string(), vec![file])].into();
    let shown = preview_link(
        &mut case.conn,
        &definition.to_string(),
        "link",
        &files,
        "HD3",
    );
    assert!(shown.is_ok(), "{shown:?}");
}
