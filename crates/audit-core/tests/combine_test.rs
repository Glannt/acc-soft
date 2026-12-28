//! CMB-003 (CR-046 §3.1, §3.2, §4): "Lấy cả thư mục" and "Gộp các tệp".
//! Synthetic files; the duplicate policy is the owner's (28/12/2026), no
//! accountant-approved fixture exists yet.

mod common;

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

use audit_core::combine::{Choice, Subject};
use audit_core::definition_store::{DefinitionKind, save_draft};
use audit_core::skipped::SkipReason;
use audit_core::workflow_store::{
    EditorRun, FilterTable, RunOptions, create_workflow, list_runs, rerun, run_detail, run_with,
    save_editor_run,
};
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
