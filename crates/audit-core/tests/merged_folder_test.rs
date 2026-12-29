//! LNK-003 (CR-044 §3): "Thư mục Excel" set to "Gộp các ngày" reads several
//! files into one table. Synthetic files; no accounting rule is tested here.

mod common;

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

use audit_core::finding::{Finding, Severity};
use audit_core::workflow_store::{
    EditorRun, RunOptions, create_workflow, rerun, run_detail, run_draft, run_from_editor,
    run_with, save_editor_run,
};
use rust_xlsxwriter::Workbook;
use serde_json::{Value, json};

const DAY: &str = "2026-12-02";

/// An "hdct" file: (invoice, item, total) per line, from Excel row 2.
fn invoices(dir: &Path, name: &str, lines: &[(&str, &str, i32)]) -> PathBuf {
    let path = dir.join(name);
    let mut workbook = Workbook::new();
    let sheet = workbook.add_worksheet();
    for (col, label) in (0..).zip(["Mã hóa đơn", "Tên hàng", "Tổng tiền hàng"]) {
        sheet.write_string(0, col, label).unwrap();
    }
    for (row, (invoice, item, total)) in (1..).zip(lines) {
        sheet.write_string(row, 0, *invoice).unwrap();
        sheet.write_string(row, 1, *item).unwrap();
        sheet.write_number(row, 2, *total).unwrap();
    }
    workbook.save(&path).unwrap();
    path
}

/// start → folder (merged, codes in `invoice`) → check "Có áo".
fn definition() -> Value {
    let edge = |from: &str, port: &str, to: &str, input: &str| json!({ "from": { "node": from, "port": port }, "to": { "node": to, "port": input } });
    json!({
        "schema_version": 1,
        "name": "Nhiều ngày",
        "nodes": [
            { "id": "start", "type": "trigger.manual", "params": {}, "position": { "x": 0, "y": 0 } },
            { "id": "days", "type": "source.folder", "params": { "schema": "hdct", "mode": "merged", "code_column": "invoice" }, "position": { "x": 200, "y": 0 } },
            { "id": "ao", "type": "check.criteria", "params": { "criteria": "ao" }, "position": { "x": 400, "y": 0 } }
        ],
        "edges": [edge("start", "start", "days", "start"), edge("days", "table", "ao", "table")]
    })
}

fn files(paths: &[&PathBuf]) -> BTreeMap<String, Vec<PathBuf>> {
    [(
        "days".to_string(),
        paths.iter().map(|p| (*p).clone()).collect(),
    )]
    .into()
}

fn draft(definition: &Value, paths: &[&PathBuf]) -> EditorRun {
    let mut conn = common::database();
    common::save_user_definitions(&mut conn);
    run_draft(&mut conn, &definition.to_string(), DAY, &files(paths)).unwrap()
}

/// (record, [(file, rows)]) of the findings of one definition.
fn found(run: &EditorRun, rule: &str) -> Vec<(String, Vec<(String, Value)>)> {
    let sources = |finding: &Finding| {
        finding.evidence["sources"]
            .as_array()
            .unwrap()
            .iter()
            .map(|s| (s["file_name"].as_str().unwrap().into(), s["rows"].clone()))
            .collect()
    };
    run.findings
        .iter()
        .filter(|f| f.rule_code == rule)
        .map(|f| (f.message.clone(), sources(f)))
        .collect()
}

fn error_of<'a>(run: &'a EditorRun, node: &str) -> Option<&'a str> {
    run.nodes
        .iter()
        .find(|n| n.node_id == node)
        .and_then(|n| n.error_code.as_deref())
}

/// AC-1: two day files and one file of both days find the same.
#[test]
fn day_files_give_what_one_file_of_all_days_gives() {
    let dir = tempfile::tempdir().unwrap();
    let first = [("HD1", "áo thun", 10), ("HD2", "quần", 20)];
    let second = [("HD3", "mũ", 30), ("HD4", "áo len", 40)];
    let one = invoices(dir.path(), "HD 1.12.26.xlsx", &first);
    let two = invoices(dir.path(), "HD 2.12.26.xlsx", &second);
    let all = invoices(dir.path(), "HD 1-2.12.26.xlsx", &[first, second].concat());

    let days = draft(&definition(), &[&one, &two]);
    let whole = draft(&definition(), &[&all]);

    let messages = |run: &EditorRun| -> Vec<String> {
        run.findings.iter().map(|f| f.message.clone()).collect()
    };
    assert_eq!(days.findings.len(), 2);
    assert_eq!(messages(&days), messages(&whole));
    // Row 3 of the second day's file, not row 5 of a joined table.
    let at: Vec<_> = found(&days, "ao").into_iter().map(|f| f.1).collect();
    assert_eq!(
        at,
        [
            vec![("HD 1.12.26.xlsx".to_string(), json!([2]))],
            vec![("HD 2.12.26.xlsx".to_string(), json!([3]))],
        ]
    );
    assert_eq!(days.nodes[1].records_in, 2);
    assert_eq!(days.nodes[1].records_out, 4);
}

/// A code in two files is reported, and no line is merged or dropped.
#[test]
fn a_code_in_two_files_is_reported_and_every_line_kept() {
    let dir = tempfile::tempdir().unwrap();
    // HD1 twice in one file is an ordinary detail file, not a repeat.
    let one = invoices(
        dir.path(),
        "a.xlsx",
        &[("HD1", "áo", 10), ("HD1", "mũ", 10), ("HD2", "x", 1)],
    );
    let two = invoices(dir.path(), "b.xlsx", &[("HD3", "x", 1), ("hd1 ", "x", 1)]);
    let run = draft(&definition(), &[&one, &two]);
    let repeats: Vec<_> = run
        .findings
        .iter()
        .filter(|f| f.rule_code == "hdct")
        .collect();
    assert_eq!(repeats.len(), 1);
    assert_eq!(repeats[0].severity, Severity::Warning);
    assert_eq!(repeats[0].evidence["reason_code"], "CODE_IN_SEVERAL_FILES");
    assert_eq!(
        found(&run, "hdct")[0].1,
        [
            ("a.xlsx".to_string(), json!([2, 3])),
            ("b.xlsx".to_string(), json!([3]))
        ]
    );
    assert_eq!(run.nodes[1].records_out, 5);
}

#[test]
fn the_same_file_twice_stops_the_step() {
    let dir = tempfile::tempdir().unwrap();
    let one = invoices(dir.path(), "a.xlsx", &[("HD1", "áo", 10)]);
    let copy = dir.path().join("a (1).xlsx");
    std::fs::copy(&one, &copy).unwrap();
    let run = draft(&definition(), &[&one, &copy]);
    assert_eq!(error_of(&run, "days"), Some("SOURCE_FILES_IDENTICAL"));
    assert_eq!(run.problem_files["days"], "a.xlsx + a (1).xlsx");
    assert_eq!(run.findings.len(), 0);
}

/// One bad file stops the step and is named; the good one is not used alone.
#[test]
fn a_file_that_cannot_be_read_stops_the_step_and_is_named() {
    let dir = tempfile::tempdir().unwrap();
    let good = invoices(dir.path(), "a.xlsx", &[("HD1", "áo", 10)]);
    let bad = dir.path().join("b.xlsx");
    let mut workbook = Workbook::new();
    workbook.add_worksheet().write_string(0, 0, "Khác").unwrap();
    workbook.save(&bad).unwrap();

    let mut conn = common::database();
    common::save_user_definitions(&mut conn);
    let key =
        create_workflow(&conn, "LOCAL_USER", "Nhiều ngày", &definition().to_string()).unwrap();
    let run = run_from_editor(&mut conn, &key, 1, DAY, &files(&[&good, &bad]), true).unwrap();
    assert!(error_of(&run, "days").is_some());
    assert_eq!(run.problem_files["days"], "b.xlsx");
    assert_eq!(run.findings.len(), 0);
    // The stored run names it too, and holds no part of the files to run again.
    let id = run.workflow_run_id.unwrap();
    let stored = run_detail(&conn, &id).unwrap();
    let days = stored.nodes.iter().find(|n| n.node_id == "days").unwrap();
    assert_eq!(days.error_file.as_deref(), Some("b.xlsx"));
    assert_eq!(run.inputs.unwrap()["excel_files"], json!({}));
}

/// Saving and running again read every file, each with the SHA-256 it had.
#[test]
fn a_stored_run_pins_every_file() {
    let dir = tempfile::tempdir().unwrap();
    let one = invoices(dir.path(), "a.xlsx", &[("HD1", "áo", 10)]);
    let two = invoices(
        dir.path(),
        "b.xlsx",
        &[("HD1", "áo", 10), ("HD2", "áo", 10)],
    );
    let mut conn = common::database();
    common::save_user_definitions(&mut conn);
    let key =
        create_workflow(&conn, "LOCAL_USER", "Nhiều ngày", &definition().to_string()).unwrap();
    let shown = run_from_editor(&mut conn, &key, 1, DAY, &files(&[&one, &two]), false).unwrap();
    let inputs = shown.inputs.unwrap();
    assert_eq!(inputs["excel_files"]["days"].as_array().unwrap().len(), 2);
    assert_eq!(inputs["sources"].as_array().unwrap().len(), 2);

    let saved = save_editor_run(&mut conn, &key, 1, DAY, &inputs).unwrap();
    assert_eq!(saved.findings.len(), 4);
    let id = saved.workflow_run_id.unwrap();
    // The repeated code is stored like any other result.
    assert_eq!(rerun(&mut conn, &id).unwrap().run.findings.len(), 4);

    invoices(dir.path(), "b.xlsx", &[("HD9", "áo", 10)]);
    let changed = save_editor_run(&mut conn, &key, 1, DAY, &inputs).unwrap();
    assert_eq!(error_of(&changed, "days"), Some("SOURCE_FILE_CHANGED"));
    assert_eq!(changed.problem_files["days"], "b.xlsx");
}

#[test]
fn the_export_marks_each_file_of_the_folder() {
    use calamine::{Reader, open_workbook_auto};
    let (dir, out) = (tempfile::tempdir().unwrap(), tempfile::tempdir().unwrap());
    let one = invoices(dir.path(), "HD 1.12.26.xlsx", &[("HD1", "áo", 10)]);
    let two = invoices(dir.path(), "HD 2.12.26.xlsx", &[("HD2", "áo", 10)]);
    let mut with_export = definition();
    with_export["nodes"].as_array_mut().unwrap().push(
        json!({ "id": "xlsx", "type": "output.excel", "params": {}, "position": { "x": 600, "y": 0 } }),
    );
    let edges = with_export["edges"].as_array_mut().unwrap();
    for from in ["ao", "days"] {
        edges.push(json!({ "from": { "node": from, "port": "findings" }, "to": { "node": "xlsx", "port": "findings" } }));
    }
    let mut conn = common::database();
    common::save_user_definitions(&mut conn);
    let key = create_workflow(&conn, "LOCAL_USER", "Xuất", &with_export.to_string()).unwrap();
    let picked = files(&[&one, &two]);
    let options = RunOptions {
        output_dir: Some(out.path().to_path_buf()),
        ..RunOptions::default()
    };
    let run = run_with(&mut conn, &key, 1, DAY, &picked, options).unwrap();
    let book = open_workbook_auto(&run.exported[0]).unwrap();
    // The list, then one sheet per day.
    assert_eq!(book.sheet_names().len(), 3);
}

#[test]
fn a_step_of_one_file_never_reads_two() {
    let dir = tempfile::tempdir().unwrap();
    let one = invoices(dir.path(), "a.xlsx", &[("HD1", "áo", 10)]);
    let two = invoices(dir.path(), "b.xlsx", &[("HD2", "áo", 10)]);
    let mut each_day = definition();
    each_day["nodes"][1]["params"] = json!({ "schema": "hdct" });
    let run = draft(&each_day, &[&one, &two]);
    assert_eq!(error_of(&run, "days"), Some("SOURCE_FILE_NOT_ONE"));
    // CR-042: one file a day, as before; no result of its own.
    let run = draft(&each_day, &[&one]);
    assert_eq!(run.findings.len(), 1);
}

#[test]
fn a_code_column_the_file_does_not_have_stops_the_step() {
    let dir = tempfile::tempdir().unwrap();
    let one = invoices(dir.path(), "a.xlsx", &[("HD1", "áo", 10)]);
    let mut wrong = definition();
    wrong["nodes"][1]["params"]["code_column"] = json!("khac");
    let run = draft(&wrong, &[&one]);
    assert_eq!(error_of(&run, "days"), Some("CODE_COLUMN_UNKNOWN"));
}

/// A run whose only check failed is not stored as "0 results"; codes in
/// several files are a result of their own, so they still are.
#[test]
fn a_failed_check_is_not_stored_as_a_clean_run() {
    let dir = tempfile::tempdir().unwrap();
    let one = invoices(dir.path(), "a.xlsx", &[("HD1", "áo", 10)]);
    let other = invoices(dir.path(), "b.xlsx", &[("HD2", "áo", 10)]);
    let repeat = invoices(dir.path(), "c.xlsx", &[("HD1", "mũ", 10)]);
    let mut broken = definition();
    broken["nodes"][2]["params"]["criteria"] = json!("khong_co");
    let mut conn = common::database();
    common::save_user_definitions(&mut conn);
    let key = create_workflow(&conn, "LOCAL_USER", "Nhiều ngày", &broken.to_string()).unwrap();
    let mut store =
        |paths: &[&PathBuf]| run_from_editor(&mut conn, &key, 1, DAY, &files(paths), true).unwrap();
    let clean = store(&[&one, &other]);
    assert!(error_of(&clean, "ao").is_some());
    assert_eq!(clean.audit_run_id, None);
    assert!(store(&[&one, &repeat]).audit_run_id.is_some());
}

/// "Chạy lại" names the file that stopped it, not one of the older run.
#[test]
fn a_rerun_names_its_own_problem_file() {
    let dir = tempfile::tempdir().unwrap();
    let one = invoices(dir.path(), "a.xlsx", &[("HD1", "áo", 10)]);
    let two = invoices(dir.path(), "b.xlsx", &[("HD2", "áo", 10)]);
    let mut conn = common::database();
    common::save_user_definitions(&mut conn);
    let key =
        create_workflow(&conn, "LOCAL_USER", "Nhiều ngày", &definition().to_string()).unwrap();
    let mut store = |paths: &[&PathBuf]| {
        run_from_editor(&mut conn, &key, 1, DAY, &files(paths), true)
            .unwrap()
            .workflow_run_id
            .unwrap()
    };
    let good = store(&[&one, &two]);
    let failed = store(&[&one, &one]);
    invoices(dir.path(), "b.xlsx", &[("HD9", "áo", 10)]);
    let mut file_of_rerun = |id: &str| {
        assert!(rerun(&mut conn, id).is_err());
        let last: String = conn
            .query_row(
                "SELECT id FROM workflow_run WHERE rerun_of = ?1",
                [id],
                |row| row.get(0),
            )
            .unwrap();
        let nodes = run_detail(&conn, &last).unwrap().nodes;
        let days = nodes.into_iter().find(|n| n.node_id == "days").unwrap();
        (days.error_code.unwrap(), days.error_file)
    };
    assert_eq!(
        file_of_rerun(&good),
        (
            "SOURCE_FILE_CHANGED".to_string(),
            Some("b.xlsx".to_string())
        )
    );
    // Its files were never stored, so no file is to blame.
    assert_eq!(
        file_of_rerun(&failed),
        ("SOURCE_FILE_NOT_GIVEN".to_string(), None)
    );
}
