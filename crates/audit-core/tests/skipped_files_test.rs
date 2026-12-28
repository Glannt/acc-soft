//! CR-046 §3.1 (Q-47.4, AC-20): the files of a folder a run did not read are
//! named, and the days they hold are never shown as complete. Synthetic files.

mod common;

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

use audit_core::criteria::Outcome;
use audit_core::definition_store::{DefinitionKind, save_draft};
use audit_core::skipped::{FolderRest, LeftOut, SkipReason};
use audit_core::user_steps::UserReconciled;
use audit_core::workflow_store::{
    EditorRun, RunOptions, create_workflow, rerun, run_detail, run_with, save_editor_run,
};
use calamine::{Data, Reader, open_workbook_auto};
use import_engine::source_table::CellValue;
use rusqlite::Connection;
use rust_xlsxwriter::Workbook;
use serde_json::{Value, json};
use workflow_engine::execute::RunStatus;

const DAY: &str = "2026-12-02";

/// A workbook with a header row and text cells; amounts are whole numbers.
fn workbook(dir: &Path, name: &str, header: &[&str], lines: &[(&str, &str, i32)]) -> PathBuf {
    let path = dir.join(name);
    let mut book = Workbook::new();
    let sheet = book.add_worksheet();
    for (col, label) in (0..).zip(header) {
        sheet.write_string(0, col, *label).unwrap();
    }
    for (row, (code, day, amount)) in (1..).zip(lines) {
        sheet.write_string(row, 0, *code).unwrap();
        sheet.write_string(row, 1, *day).unwrap();
        sheet.write_number(row, 2, *amount).unwrap();
    }
    book.save(&path).unwrap();
    path
}

const HEADER: [&str; 3] = ["Mã đơn", "Thời gian", "Tiền"];

/// invoices (folder) ↔ report (folder), one-sided keys reported.
fn setup(conn: &mut Connection) -> String {
    let schema = |name: &str, code: &str| {
        json!({
            "name": name, "code": code, "sheet": { "kind": "FIRST" },
            "layout": { "kind": "HEADER", "header_row": null },
            "columns": [
                { "key": "code", "label": "Mã đơn", "type": "CODE", "required": true },
                { "key": "time", "label": "Thời gian", "type": "DATE_TIME" },
                { "key": "amount", "label": "Tiền", "type": "MONEY" }
            ]
        })
    };
    let set = json!({
        "name": "Đối soát",
        "keys": [{ "left": "code", "right": "code", "trim": true, "ignore_case": false }],
        "left_aggregation": "SUM_BY_KEY", "right_aggregation": "SUM_BY_KEY",
        "comparisons": [{ "id": "total", "left": [{ "column": "amount" }], "right": [{ "column": "amount" }] }],
        "missing": { "left_only": "WARNING", "right_only": "WARNING" }
    });
    // "Chỉ có ở một bên" or a blank invoice amount.
    let side = json!({
        "name": "Một phía", "criteria": [
            { "id": "c1", "column": "presence", "test": { "op": "IN_LIST", "values": ["LEFT_ONLY", "RIGHT_ONLY"] } }
        ],
        "combination": { "kind": "EXPRESSION", "expr": { "op": "CRITERION", "id": "c1" } },
        "severity": { "FULL_MATCH": "ERROR" }, "message": "Chênh lệch cần kiểm tra"
    });
    for (kind, key, definition) in [
        (DefinitionKind::SourceSchema, "hd", schema("Hóa đơn", "HD")),
        (DefinitionKind::SourceSchema, "bc", schema("Báo cáo", "BC")),
        (DefinitionKind::ReconcileSet, "pair", set),
        (DefinitionKind::CriteriaSet, "side", side),
    ] {
        save_draft(conn, "LOCAL_USER", kind, key, &definition, None).unwrap();
    }
    let edge = |from: &str, port: &str, to: &str, input: &str| json!({ "from": { "node": from, "port": port }, "to": { "node": to, "port": input } });
    let definition = json!({
        "schema_version": 1, "name": "Tệp không đọc",
        "nodes": [
            { "id": "start", "type": "trigger.manual", "params": {} },
            { "id": "hd", "type": "source.folder", "params": { "schema": "hd" } },
            { "id": "bc", "type": "source.folder", "params": { "schema": "bc" } },
            { "id": "pair", "type": "reconcile.tables", "params": { "set": "pair" } },
            { "id": "side", "type": "check.criteria", "params": { "criteria": "side" } }
        ],
        "edges": [
            edge("start", "start", "hd", "start"), edge("start", "start", "bc", "start"),
            edge("hd", "table", "pair", "left"), edge("bc", "table", "pair", "right"),
            edge("pair", "table", "side", "reconcile")
        ]
    });
    create_workflow(conn, "LOCAL_USER", "Tệp không đọc", &definition.to_string()).unwrap()
}

struct Case {
    _dir: tempfile::TempDir,
    conn: Connection,
    key: String,
    files: BTreeMap<String, Vec<PathBuf>>,
}

/// HD1 on both sides with a difference, HD2 only in the invoices, HD3 only in
/// the report.
fn case() -> (Case, PathBuf) {
    let dir = tempfile::tempdir().unwrap();
    let hd = workbook(
        dir.path(),
        "HD-A.xlsx",
        &HEADER,
        &[
            ("HD1", "02/12/2026 08:00", 10),
            ("HD2", "02/12/2026 09:00", 5),
        ],
    );
    let bc = workbook(
        dir.path(),
        "BC.xlsx",
        &HEADER,
        &[
            ("HD1", "02/12/2026 08:00", 11),
            ("HD3", "02/12/2026 10:00", 7),
        ],
    );
    let mut conn = common::database();
    let key = setup(&mut conn);
    let files = [("hd".to_string(), vec![hd]), ("bc".to_string(), vec![bc])].into();
    let folder = dir.path().to_path_buf();
    (
        Case {
            _dir: dir,
            conn,
            key,
            files,
        },
        folder,
    )
}

impl Case {
    fn run(&mut self, step: &str, path: &Path, reason: SkipReason, store: bool) -> EditorRun {
        let rest = FolderRest::Look {
            from: DAY.into(),
            to: DAY.into(),
            files: vec![LeftOut {
                path: path.to_path_buf(),
                reason,
            }],
        };
        let options = RunOptions {
            store,
            rest: [(step.to_string(), rest)].into(),
            ..RunOptions::default()
        };
        run_with(&mut self.conn, &self.key, 1, DAY, &self.files, options).unwrap()
    }
}

/// The records of findings of the reconcile step, by reason.
fn one_sided(run: &EditorRun) -> Vec<(String, String)> {
    run.findings
        .iter()
        .filter(|f| f.rule_code == "pair")
        .map(|f| {
            let text = |key: &str| f.evidence[key].as_str().unwrap_or_default().to_string();
            (text("reason_code"), text("record"))
        })
        .collect()
}

fn unread(table: &UserReconciled) -> Vec<&str> {
    let rows = table.table.rows.iter().filter(|r| r.other_side_unread);
    rows.map(|r| r.key[0].as_str()).collect()
}

#[test]
fn nothing_left_out_changes_nothing() {
    let (mut case, _) = case();
    let options = RunOptions::default();
    let run = run_with(&mut case.conn, &case.key, 1, DAY, &case.files, options).unwrap();
    assert_eq!(run.status, RunStatus::Completed);
    assert!(run.skipped.is_empty());
    assert!(run.inputs.unwrap().get("skipped").is_none());
    assert_eq!(run.reconciles[0].table.rows.len(), 3);
    assert_eq!(unread(&run.reconciles[0]), Vec::<&str>::new());
}

/// An unticked invoice file with a line of the day: a key only in the report
/// may be in it, one only in the invoices is not in doubt.
#[test]
fn a_file_with_the_day_makes_the_other_side_insufficient() {
    let (mut case, dir) = case();
    let left = workbook(
        &dir,
        "HD-B.xlsx",
        &HEADER,
        &[
            ("HD3", "02/12/2026 10:00", 7),
            ("HD9", "03/12/2026 10:00", 7),
        ],
    );
    let run = case.run("hd", &left, SkipReason::Unticked, false);
    assert_eq!(run.status, RunStatus::Partial);
    let file = &run.skipped["hd"][0];
    assert_eq!(file.file_name, "HD-B.xlsx");
    assert_eq!(
        file.days.as_deref().unwrap(),
        ["2026-12-02", "2026-12-03"].map(String::from)
    );
    assert!(file.affects && file.sha256.is_some());
    assert_eq!(unread(&run.reconciles[0]), ["HD3"]);
    assert_eq!(one_sided(&run), [("LEFT_ONLY".into(), "HD2".into())]);
    // The check behind it does not flag the key either, and says so.
    let side = run.check_tables.iter().find(|t| t.node_id == "side");
    let outcome = |key: &str| {
        let results = &side.unwrap().results;
        let of_key = |r: &&_| -> bool { check_key(r) == key };
        results.iter().find(of_key).unwrap().outcome
    };
    assert_eq!(outcome("HD2"), Outcome::FullMatch);
    assert_eq!(outcome("HD3"), Outcome::InsufficientData);
    assert_eq!(outcome("HD1"), Outcome::NoMatch);
}

fn check_key(result: &audit_core::user_steps::RecordOutcome) -> String {
    result.record_ref["keys"][0][0]
        .as_str()
        .unwrap()
        .to_string()
}

/// AC-20: a day the file does not touch stays as it was; the file is named.
#[test]
fn a_file_of_another_day_is_only_named() {
    let (mut case, dir) = case();
    let other = workbook(
        &dir,
        "HD-C.xlsx",
        &HEADER,
        &[("HD9", "05/12/2026 10:00", 7)],
    );
    let run = case.run("hd", &other, SkipReason::Unticked, false);
    assert_eq!(run.status, RunStatus::Completed);
    assert!(!run.skipped["hd"][0].affects);
    assert_eq!(one_sided(&run).len(), 2);
}

#[test]
fn a_broken_file_and_a_line_without_a_day_touch_every_day() {
    let (mut case, dir) = case();
    let broken = dir.join("HD-loi.xlsx");
    std::fs::write(&broken, "không phải Excel").unwrap();
    let run = case.run("hd", &broken, SkipReason::Unticked, false);
    let file = &run.skipped["hd"][0];
    assert_eq!((file.reason, &file.days), (SkipReason::Broken, &None));
    assert_eq!(run.status, RunStatus::Partial);

    let undated = workbook(
        &dir,
        "HD-D.xlsx",
        &HEADER,
        &[("HD8", "05/12/2026 10:00", 7), ("HD9", "", 7)],
    );
    let run = case.run("hd", &undated, SkipReason::Unticked, false);
    assert!(run.skipped["hd"][0].affects && run.skipped["hd"][0].days.is_none());
}

/// Two kinds of file in one folder: the one left out by its name that does
/// not fit the declaration is only named; one the user unticked is in doubt.
#[test]
fn a_file_of_another_kind_left_out_by_name_is_only_named() {
    let (mut case, dir) = case();
    let kind = workbook(&dir, "TH.xlsx", &["Phiếu", "Lúc", "Số"], &[("TH1", "x", 7)]);
    for reason in [
        SkipReason::NameFilter,
        SkipReason::NoDayInName,
        SkipReason::OtherPicked,
    ] {
        let run = case.run("hd", &kind, reason, false);
        assert!(run.skipped["hd"][0].other_kind);
        assert_eq!(run.status, RunStatus::Completed);
    }
    let run = case.run("hd", &kind, SkipReason::Unticked, false);
    assert_eq!(run.status, RunStatus::Partial);
}

/// "Lưu", history and "Chạy lại" keep the names and days as first seen, even
/// when the file left out is gone by then.
#[test]
fn stored_and_repeated_runs_keep_the_files_left_out() {
    let (mut case, dir) = case();
    let left = workbook(
        &dir,
        "HD-B.xlsx",
        &HEADER,
        &[("HD3", "02/12/2026 10:00", 7)],
    );
    let shown = case.run("hd", &left, SkipReason::Unticked, false);
    std::fs::remove_file(&left).unwrap();
    let inputs = shown.inputs.clone().unwrap();
    let saved = save_editor_run(&mut case.conn, &case.key, 1, DAY, &inputs).unwrap();
    assert_eq!(saved.skipped, shown.skipped);
    assert_eq!(one_sided(&saved), one_sided(&shown));

    let id = saved.workflow_run_id.unwrap();
    let again = rerun(&mut case.conn, &id).unwrap();
    for id in [id, again.workflow_run_id] {
        let detail = run_detail(&case.conn, &id).unwrap();
        assert_eq!(detail.run.status, "PARTIAL");
        assert_eq!(detail.inputs.unwrap().skipped, shown.skipped["hd"]);
    }

    let mut bad: Value = inputs;
    bad["skipped"] = json!({ "hd": [{ "file_name": "x" }] });
    assert!(save_editor_run(&mut case.conn, &case.key, 1, DAY, &bad).is_err());
}

/// A file named for another day is told only when its lines are of this day,
/// and not of the day of its name; one that cannot be opened always is.
#[test]
fn a_file_named_for_another_day_is_judged_by_its_lines() {
    let (mut case, dir) = case();
    let lines = |name: &str, day: &str| workbook(&dir, name, &HEADER, &[("HD3", day, 7)]);
    let honest = lines("HD 3.12.2026.xlsx", "03/12/2026 10:00");
    let run = case.run("hd", &honest, SkipReason::OtherDay, false);
    assert_eq!(run.skipped["hd"].len(), 0);
    assert_eq!(run.status, RunStatus::Completed);

    let wrong = lines("HD 4.12.2026.xlsx", "02/12/2026 10:00");
    let run = case.run("hd", &wrong, SkipReason::OtherDay, false);
    let file = &run.skipped["hd"][0];
    assert_eq!(file.days.as_deref().unwrap(), ["2026-12-02".to_string()]);
    assert_eq!(run.status, RunStatus::Partial);
    assert_eq!(unread(&run.reconciles[0]), ["HD3"]);

    let broken = dir.join("HD 5.12.2026.xlsx");
    std::fs::write(&broken, "không phải Excel").unwrap();
    let run = case.run("hd", &broken, SkipReason::OtherDay, false);
    assert_eq!(run.skipped["hd"][0].reason, SkipReason::Broken);
    assert_eq!(run.status, RunStatus::Partial);
}

/// Ordered on the 2nd, sold on the 3rd, in the file of the 3rd: no gap in the
/// run of the 2nd.
#[test]
fn an_earlier_date_on_a_line_of_the_named_day_is_no_gap() {
    use audit_core::skipped::resolve;
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("HD 3.12.2026.xlsx");
    let mut book = Workbook::new();
    let sheet = book.add_worksheet();
    for (col, (label, value)) in (0..).zip([
        ("Mã", "HD1"),
        ("Đặt", "02/12/2026 09:00"),
        ("Bán", "03/12/2026 09:00"),
    ]) {
        sheet.write_string(0, col, label).unwrap();
        sheet.write_string(1, col, value).unwrap();
    }
    book.save(&path).unwrap();
    let schema = serde_json::from_value(json!({
        "name": "S", "code": "S", "sheet": { "kind": "FIRST" },
        "layout": { "kind": "HEADER", "header_row": null },
        "columns": [
            { "key": "a", "label": "Đặt", "type": "DATE_TIME" },
            { "key": "b", "label": "Bán", "type": "DATE_TIME" }
        ]
    }))
    .unwrap();
    let left = |reason| {
        let rest = FolderRest::Look {
            from: DAY.into(),
            to: DAY.into(),
            files: vec![LeftOut {
                path: path.clone(),
                reason,
            }],
        };
        resolve(&rest, (&schema, "v1"), None)
    };
    assert_eq!(left(SkipReason::OtherDay), []);
    assert!(left(SkipReason::Unticked)[0].affects);
}

/// "Dò và ghép" behind the folder does not say "not found", and "Xuất Excel"
/// names the file.
#[test]
fn the_link_and_export_steps_know_of_the_file() {
    let (mut case, dir) = case();
    let left = workbook(
        &dir,
        "HD-B.xlsx",
        &HEADER,
        &[("HD3", "02/12/2026 10:00", 7)],
    );
    let edge = |from: &str, port: &str, to: &str, input: &str| json!({ "from": { "node": from, "port": port }, "to": { "node": to, "port": input } });
    let definition = json!({
        "schema_version": 1, "name": "Ghép",
        "nodes": [
            { "id": "start", "type": "trigger.manual", "params": {} },
            { "id": "hd", "type": "source.folder", "params": { "schema": "hd" } },
            { "id": "bc", "type": "source.folder", "params": { "schema": "bc" } },
            { "id": "link", "type": "table.link", "params": { "link": {
                "id": "k", "name": "Hóa đơn", "keys": [{ "left": "code", "right": "code" }],
                "columns": [{ "side": "left", "column": "code", "key": "code", "name": "Mã" }]
            } } },
            { "id": "pair", "type": "reconcile.tables", "params": { "set": "pair" } },
            { "id": "out", "type": "output.excel", "params": { "mode": "report", "name": "Kết quả" } }
        ],
        "edges": [
            edge("start", "start", "hd", "start"), edge("start", "start", "bc", "start"),
            edge("bc", "table", "link", "left"), edge("hd", "table", "link", "right"),
            edge("hd", "table", "pair", "left"), edge("bc", "table", "pair", "right"),
            edge("pair", "findings", "out", "findings")
        ]
    });
    case.key = create_workflow(&case.conn, "LOCAL_USER", "Ghép", &definition.to_string()).unwrap();
    let out = tempfile::tempdir().unwrap();
    let rest = FolderRest::Look {
        from: DAY.into(),
        to: DAY.into(),
        files: vec![LeftOut {
            path: left,
            reason: SkipReason::Unticked,
        }],
    };
    let options = RunOptions {
        rest: [("hd".to_string(), rest)].into(),
        output_dir: Some(out.path().to_path_buf()),
        ..RunOptions::default()
    };
    let run = run_with(&mut case.conn, &case.key, 1, DAY, &case.files, options).unwrap();
    let linked = run.filters.iter().find(|t| t.node_id == "link").unwrap();
    let results: Vec<_> = linked
        .rows
        .iter()
        .map(|row| match &row.cells["k_result"].value {
            CellValue::Text(text) => text.as_str(),
            other => panic!("{other:?}"),
        })
        .collect();
    assert_eq!(results, ["Có khớp", "Không ghép được"]);

    let mut book = open_workbook_auto(&run.exported[0]).unwrap();
    let list = book.worksheet_range_at(0).unwrap().unwrap();
    let says = |(_, _, cell): (usize, usize, &Data)| {
        cell.to_string()
            .starts_with("Chưa đầy đủ: không đọc tệp HD-B.xlsx")
    };
    assert!(list.used_cells().any(says));
}
