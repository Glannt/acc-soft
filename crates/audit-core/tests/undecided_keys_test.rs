//! AGENTS.md §7: "nothing could be compared" is not "nothing differs". A run
//! counts the keys its "Đối soát" steps could not compare, kept with the run
//! and told in the exported list. Synthetic files.

mod common;

use std::path::{Path, PathBuf};

use audit_core::workflow_store::{
    EditorRun, RunOptions, create_workflow, run_detail, run_with, save_editor_run,
};
use calamine::{Data, Reader, open_workbook_auto};
use common::{database, save_user_definitions, user_files, user_workflow_definition};
use rusqlite::Connection;
use rust_xlsxwriter::Workbook;
use serde_json::json;

const DAY: &str = "2026-12-03";

/// The invoice lines ("hdct") and the report ("bc"); a `None` amount is blank.
fn files(dir: &Path, report: &[(&str, Option<i32>)]) -> (PathBuf, PathBuf) {
    let mut book = Workbook::new();
    let sheet = book.add_worksheet();
    for (col, label) in (0..).zip(["Mã hóa đơn", "Tên hàng", "Tổng tiền hàng"]) {
        sheet.write_string(0, col, label).unwrap();
    }
    // HD9 is never in the report: known to be on one side, not in doubt.
    for (row, code) in (1..).zip(["HD1", "HD2", "HD9"]) {
        sheet.write_string(row, 0, code).unwrap();
        sheet.write_string(row, 1, "mũ").unwrap();
        sheet.write_number(row, 2, 100).unwrap();
    }
    let left = dir.join("hdct.xlsx");
    book.save(&left).unwrap();
    let mut book = Workbook::new();
    let sheet = book.add_worksheet();
    sheet.write_string(0, 0, "Báo cáo").unwrap();
    for (row, (code, amount)) in (2..).zip(report) {
        sheet.write_string(row, 1, *code).unwrap();
        if let Some(amount) = amount {
            sheet.write_number(row, 2, *amount).unwrap();
        }
    }
    let right = dir.join("bc.xlsx");
    book.save(&right).unwrap();
    (left, right)
}

/// The reconcile step alone, with "Xuất Excel" behind it.
fn workflow(conn: &mut Connection) -> String {
    save_user_definitions(conn);
    let mut definition = user_workflow_definition();
    let kept = |id: &str| ["start", "lines", "report", "pair", "out"].contains(&id);
    let nodes = definition["nodes"].as_array_mut().unwrap();
    nodes.push(json!({ "id": "out", "type": "output.excel", "params": { "name": "KQ" }, "position": { "x": 0, "y": 0 } }));
    nodes.retain(|n| kept(n["id"].as_str().unwrap()));
    let edges = definition["edges"].as_array_mut().unwrap();
    edges.push(json!({ "from": { "node": "pair", "port": "findings" }, "to": { "node": "out", "port": "findings" } }));
    edges.retain(|e| {
        kept(e["from"]["node"].as_str().unwrap()) && kept(e["to"]["node"].as_str().unwrap())
    });
    create_workflow(conn, "LOCAL_USER", "Đối soát", &definition.to_string()).unwrap()
}

/// The run, its counts, and the first cell of the exported list.
fn run(report: &[(&str, Option<i32>)]) -> (Connection, EditorRun, String) {
    let dir = tempfile::tempdir().unwrap();
    let (left, right) = files(dir.path(), report);
    let mut conn = database();
    let key = workflow(&mut conn);
    let out = tempfile::tempdir().unwrap();
    let options = RunOptions {
        store: true,
        output_dir: Some(out.path().to_path_buf()),
        ..RunOptions::default()
    };
    let run = run_with(&mut conn, &key, 1, DAY, &user_files(&left, &right), options).unwrap();
    let mut book = open_workbook_auto(&run.exported[0]).unwrap();
    let list = book.worksheet_range_at(0).unwrap().unwrap();
    let cells = list
        .used_cells()
        .map(|(_, _, cell): (_, _, &Data)| cell.to_string());
    let notice = cells.filter(|c| c.starts_with("Chưa đầy đủ")).collect();
    // "Lưu" stores the same counts.
    let inputs = run.inputs.clone().unwrap();
    let again = save_editor_run(&mut conn, &key, 1, DAY, &inputs).unwrap();
    assert_eq!(again.branches, run.branches);
    (conn, run, notice)
}

#[test]
fn keys_that_cannot_be_compared_are_counted_and_told() {
    let (conn, run, notice) = run(&[("HD1", None), ("HD2", None)]);
    assert_eq!(run.findings.len(), 0);
    let counted = &run.branches["pair"];
    assert_eq!(counted.len(), 1);
    assert_eq!(
        (counted[0].port.as_str(), counted[0].records),
        ("undecided_keys", 2)
    );
    assert_eq!(notice, "Chưa đầy đủ: 2 mã chưa đủ dữ liệu để đối soát.");
    let kept = run_detail(&conn, &run.workflow_run_id.unwrap()).unwrap();
    let step = kept.nodes.iter().find(|n| n.node_id == "pair").unwrap();
    assert_eq!(step.branches, *counted, "history keeps the count");
}

/// A key in one file only was looked for in all of the other: it does not take
/// the "nothing found" away, as a run with returns always has such keys.
#[test]
fn a_key_known_to_be_on_one_side_is_not_in_doubt() {
    let (_, run, notice) = run(&[("HD1", Some(100)), ("HD2", Some(90)), ("TH1", Some(5))]);
    assert!(!run.branches.contains_key("pair"));
    assert_eq!(notice, "");
}
