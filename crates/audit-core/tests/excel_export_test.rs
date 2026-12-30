//! CR-042 §5: "Xuất Excel" writes new workbooks with the right rows filled
//! and noted, and never touches a source file.

mod common;

use std::collections::BTreeMap;
use std::io::Read;
use std::path::{Path, PathBuf};

use audit_core::workflow_store::{
    EditorRun, RunOptions, create_workflow, run_draft, run_with, save_editor_run,
};
use calamine::{Data, Range, Reader, open_workbook_auto};
use common::{
    database, save_user_definitions, user_files, user_workbooks, user_workflow_definition,
};
use import_engine::persist::file_sha256;
use rusqlite::Connection;
use serde_json::{Value, json};

const DAY: &str = "2026-12-03";

/// The usual workflow with "Xuất Excel" fed by the check on lines ("áo", a
/// row of the file) and the one-sided check of the reconciliation.
fn definition(params: &Value) -> Value {
    let mut definition = user_workflow_definition();
    definition["nodes"]
        .as_array_mut()
        .unwrap()
        .push(json!({ "id": "xlsx", "type": "output.excel", "params": params }));
    for from in ["ao", "side"] {
        definition["edges"].as_array_mut().unwrap().push(json!({
            "from": { "node": from, "port": "findings" },
            "to": { "node": "xlsx", "port": "findings" }
        }));
    }
    definition
}

fn export(
    conn: &mut Connection,
    params: &Value,
    files: &BTreeMap<String, Vec<PathBuf>>,
    to: &Path,
) -> EditorRun {
    let definition = definition(params).to_string();
    let count: i64 = conn
        .query_row("SELECT count(*) FROM workflow", [], |row| row.get(0))
        .unwrap();
    let name = format!("Xuất {count}");
    let key = create_workflow(conn, "LOCAL_USER", &name, &definition).unwrap();
    run_with(conn, &key, 1, DAY, files, stored_to(to)).unwrap()
}

fn stored_to(folder: &Path) -> RunOptions {
    RunOptions {
        store: true,
        output_dir: Some(folder.to_path_buf()),
        ..RunOptions::default()
    }
}

fn sheet(path: &Path, name: &str) -> Range<Data> {
    let mut workbook = open_workbook_auto(path).unwrap();
    workbook.worksheet_range(name).unwrap()
}

fn at(range: &Range<Data>, row: u32, col: u32) -> String {
    range
        .get_value((row - 1, col))
        .map(ToString::to_string)
        .unwrap_or_default()
}

fn part(path: &Path, name: &str) -> String {
    let mut zip = zip::ZipArchive::new(std::fs::File::open(path).unwrap()).unwrap();
    let mut text = String::new();
    zip.by_name(name)
        .unwrap()
        .read_to_string(&mut text)
        .unwrap();
    text
}

/// The fill of cell `reference` in the n-th sheet, `None` for no fill.
fn fill(path: &Path, sheet: usize, reference: &str) -> Option<String> {
    let between = |text: &str, from: &str, to: &str| -> Option<String> {
        let rest = &text[text.find(from)? + from.len()..];
        Some(rest[..rest.find(to)?].to_string())
    };
    let xml = part(path, &format!("xl/worksheets/sheet{sheet}.xml"));
    let cell = between(&xml, &format!("<c r=\"{reference}\""), ">")?;
    let style: usize = between(&cell, "s=\"", "\"")?.parse().unwrap();
    let styles = part(path, "xl/styles.xml");
    let formats = between(&styles, "<cellXfs", "</cellXfs>")?;
    let id: usize = between(formats.split("<xf ").nth(style + 1)?, "fillId=\"", "\"")?
        .parse()
        .unwrap();
    let fills = between(&styles, "<fills", "</fills>")?;
    between(fills.split("<fill>").nth(id + 1)?, "<fgColor rgb=\"", "\"")
}

fn names(dir: &Path) -> Vec<String> {
    let mut names: Vec<String> = std::fs::read_dir(dir)
        .unwrap()
        .map(|entry| entry.unwrap().file_name().to_string_lossy().into_owned())
        .collect();
    names.sort();
    names
}

#[test]
fn a_report_has_the_list_and_the_noted_filled_rows() {
    let (dir, out) = (tempfile::tempdir().unwrap(), tempfile::tempdir().unwrap());
    let (left, right) = user_workbooks(dir.path());
    let hashes = (file_sha256(&left).unwrap(), file_sha256(&right).unwrap());
    let mut conn = database();
    save_user_definitions(&mut conn);
    let params = json!({ "name": "Tháng 12: lỗi", "error_color": "#112233" });
    let run = export(&mut conn, &params, &user_files(&left, &right), out.path());

    assert_eq!(names(out.path()), ["Tháng 12_ lỗi 2026-12-03.xlsx"]);
    let path = &run.exported[0];
    let list = sheet(path, "Kết quả đối soát");
    assert_eq!(
        list.height(),
        run.findings
            .iter()
            .filter(|f| f.rule_code != "hdct-bc")
            .count()
            + 1
    );
    // Owner 30/12/2026: the code and the rows each have a column.
    let head: Vec<String> = (0..5).map(|col| at(&list, 1, col)).collect();
    assert_eq!(head, ["Mức độ", "Mã chứng từ", "Dòng", "Nội dung", "Nguồn"]);
    let named: Vec<(String, String)> = (2..=u32::try_from(list.height()).unwrap())
        .map(|row| (at(&list, row, 1), at(&list, row, 2)))
        .collect();
    assert!(named.contains(&("HD1".into(), "2".into())), "{named:?}");
    assert!(
        named.contains(&("HD3".into(), "Tất cả".into())),
        "{named:?}"
    );
    // Line 2 of the invoice file holds "Áo"; its data starts at column C.
    let lines = sheet(path, "hdct");
    assert_eq!([at(&lines, 1, 0), at(&lines, 1, 1)], ["Mức độ", "Ghi chú"]);
    assert_eq!([at(&lines, 2, 0), at(&lines, 2, 3)], ["Lỗi", "Áo"]);
    assert!(at(&lines, 2, 1).contains("Chênh lệch cần kiểm tra"));
    assert_eq!([at(&lines, 3, 0), at(&lines, 3, 3)], ["", "Quần"]);
    assert_eq!(lines.get_value((1, 4)), Some(&Data::Float(500_000.0)));
    assert_eq!(fill(path, 2, "E2").as_deref(), Some("FF112233"));
    assert_eq!(fill(path, 2, "E3"), None);
    // HD3 is on the invoice side only, CHHD9 on the report side only.
    assert_eq!([at(&lines, 5, 0), at(&lines, 5, 2)], ["Lỗi", "HD3"]);
    let report = sheet(path, "bc");
    assert_eq!([at(&report, 6, 0), at(&report, 6, 3)], ["Lỗi", "CHHD9"]);
    assert_eq!(at(&report, 5, 0), "");

    assert_eq!(
        hashes,
        (file_sha256(&left).unwrap(), file_sha256(&right).unwrap())
    );
}

#[test]
fn a_copy_keeps_every_cell_in_place_and_never_replaces_a_file() {
    let (dir, out) = (tempfile::tempdir().unwrap(), tempfile::tempdir().unwrap());
    let (left, right) = user_workbooks(dir.path());
    let dated = dir.path().join("hóa đơn 3.12.2026.xlsx");
    std::fs::rename(&left, &dated).unwrap();
    let mut conn = database();
    save_user_definitions(&mut conn);
    let files = user_files(&dated, &right);
    let params = json!({ "mode": "copy", "name": "Đã soát" });
    let run = export(&mut conn, &params, &files, out.path());
    assert_eq!(
        names(out.path()),
        [
            "Đã soát 2026-12-03 - bc.xlsx",
            "Đã soát 2026-12-03 - hóa đơn 3-12-2026.xlsx"
        ]
    );
    let copy = run
        .exported
        .iter()
        .find(|p| p.to_string_lossy().contains("hóa"))
        .unwrap();
    let source = |path: &Path| {
        sheet(path, "Sheet1")
            .rows()
            .map(<[Data]>::to_vec)
            .collect::<Vec<_>>()
    };
    assert_eq!(source(copy), source(&dated));
    assert_eq!(fill(copy, 1, "C2").as_deref(), Some("FFFFC7CE"));
    assert_eq!(fill(copy, 1, "C3"), None);

    // Again: new files beside the first ones. Storing the shown run: none.
    let again = export(&mut conn, &params, &files, out.path());
    assert_eq!(names(out.path()).len(), 4);
    let key: String = conn
        .query_row(
            "SELECT key FROM workflow ORDER BY rowid DESC LIMIT 1",
            [],
            |row| row.get(0),
        )
        .unwrap();
    save_editor_run(&mut conn, &key, 1, DAY, again.inputs.as_ref().unwrap()).unwrap();
    assert_eq!(names(out.path()).len(), 4);
}

#[test]
fn a_trial_writes_nothing_and_a_bad_folder_only_fails_its_step() {
    let dir = tempfile::tempdir().unwrap();
    let (left, right) = user_workbooks(dir.path());
    let mut conn = database();
    save_user_definitions(&mut conn);
    let files = user_files(&left, &right);
    let run = run_draft(&mut conn, &definition(&json!({})).to_string(), DAY, &files).unwrap();
    assert_eq!(run.exported, Vec::<PathBuf>::new());
    assert_eq!(names(dir.path()), ["bc.xlsx", "hdct.xlsx"]);

    let run = export(&mut conn, &json!({}), &files, &dir.path().join("none"));
    let step = run.nodes.iter().find(|n| n.node_id == "xlsx").unwrap();
    assert_eq!(step.error_code.as_deref(), Some("EXPORT_WRITE_FAILED"));
    assert!(run.audit_run_id.is_some(), "the results are stored anyway");

    // One file missing: what there is, said to be incomplete.
    let one = BTreeMap::from([("lines".to_string(), vec![left])]);
    let out = tempfile::tempdir().unwrap();
    let run = export(&mut conn, &json!({}), &one, out.path());
    let list = sheet(&run.exported[0], "Kết quả đối soát");
    assert!(at(&list, 1, 0).starts_with("Chưa đầy đủ: 2 bước"));

    // The same through "Gộp kết quả", which succeeds with what arrived.
    let mut merged = definition(&json!({}));
    let edges = merged["edges"].as_array_mut().unwrap();
    edges.retain(|edge| edge["to"]["node"] != "xlsx");
    edges.push(json!({
        "from": { "node": "merge", "port": "findings" },
        "to": { "node": "xlsx", "port": "findings" }
    }));
    let key = create_workflow(&conn, "LOCAL_USER", "Gộp", &merged.to_string()).unwrap();
    let run = run_with(&mut conn, &key, 1, DAY, &one, stored_to(out.path())).unwrap();
    let list = sheet(&run.exported[0], "Kết quả đối soát");
    assert!(at(&list, 1, 0).starts_with("Chưa đầy đủ: 2 bước"));
}

/// CR-042 §4: "Thư mục Excel" reads the day's file as "Tệp Excel" does.
#[test]
fn a_folder_step_gives_the_same_result_as_a_file_step() {
    let dir = tempfile::tempdir().unwrap();
    let (left, right) = user_workbooks(dir.path());
    let files = user_files(&left, &right);
    let mut conn = database();
    save_user_definitions(&mut conn);
    let mut folder = user_workflow_definition();
    folder["nodes"][1]["type"] = json!("source.folder");
    let mut texts = |definition: &Value| -> Vec<String> {
        let run = run_draft(&mut conn, &definition.to_string(), DAY, &files).unwrap();
        assert_eq!(run.status.as_str(), "COMPLETED");
        run.findings.iter().map(|f| f.message.clone()).collect()
    };
    assert_eq!(texts(&folder), texts(&user_workflow_definition()));
}

#[test]
fn cell_text_never_becomes_a_formula_and_dates_stay_dates() {
    use rust_xlsxwriter::{ExcelDateTime, Format, Workbook};
    let (dir, out) = (tempfile::tempdir().unwrap(), tempfile::tempdir().unwrap());
    let (_, right) = user_workbooks(dir.path());
    let left = dir.path().join("evil.xlsx");
    let mut workbook = Workbook::new();
    let sheet1 = workbook.add_worksheet();
    for (col, label) in (0..).zip(["Mã hóa đơn", "Tên hàng", "Tổng tiền hàng", "Ngày"])
    {
        sheet1.write_string(0, col, label).unwrap();
    }
    sheet1.write_string(1, 0, "HD1").unwrap();
    sheet1
        .write_string(1, 1, "=HYPERLINK(\"http://x\",\"áo\")")
        .unwrap();
    sheet1.write_number(1, 2, 1.0).unwrap();
    let day = ExcelDateTime::from_ymd(2026, 12, 3).unwrap();
    let format = Format::new().set_num_format("dd/mm/yyyy");
    sheet1
        .write_datetime_with_format(1, 3, &day, &format)
        .unwrap();
    workbook.save(&left).unwrap();
    let mut conn = database();
    save_user_definitions(&mut conn);
    let run = export(
        &mut conn,
        &json!({}),
        &user_files(&left, &right),
        out.path(),
    );
    for n in 1..=3 {
        assert!(!part(&run.exported[0], &format!("xl/worksheets/sheet{n}.xml")).contains("<f>"));
    }
    assert!(part(&run.exported[0], "xl/styles.xml").contains("quotePrefix=\"1\""));
    let lines = sheet(&run.exported[0], "evil");
    assert_eq!(
        lines.get_value((1, 5)),
        sheet(&left, "Sheet1").get_value((1, 3))
    );
}
