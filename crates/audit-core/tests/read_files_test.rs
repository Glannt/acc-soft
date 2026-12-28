//! CMB-002 (CR-046 §3.1): a folder read before the run. The days come from
//! the lines, never from the name (AC-1), and a file read is not parsed again
//! until it changes or the dialog closes.

use std::path::{Path, PathBuf};
use std::sync::Arc;

use audit_core::read_files::{Columns, FileSummary, ReadCache, read_file, summarize};
use import_engine::source_schema::SourceSchema;
use rust_xlsxwriter::Workbook;
use serde_json::json;

fn schema() -> SourceSchema {
    serde_json::from_value(json!({
        "name": "Hóa đơn", "code": "HD", "sheet": { "kind": "FIRST" },
        "layout": { "kind": "HEADER", "header_row": null },
        "columns": [
            { "key": "code", "label": "Mã đơn", "type": "CODE", "required": true },
            { "key": "time", "label": "Thời gian", "type": "DATE_TIME" }
        ]
    }))
    .unwrap()
}

fn workbook(path: &Path, header: &str, lines: &[(&str, &str)]) {
    let mut book = Workbook::new();
    let sheet = book.add_worksheet();
    sheet.write_string(0, 0, header).unwrap();
    sheet.write_string(0, 1, "Thời gian").unwrap();
    for (row, (code, time)) in (1..).zip(lines) {
        sheet.write_string(row, 0, *code).unwrap();
        sheet.write_string(row, 1, *time).unwrap();
    }
    book.save(path).unwrap();
}

const LINES: [(&str, &str); 4] = [
    ("HD1", "03/12/2026 00:00"),
    ("HD2", "01/12/2026 23:59"),
    ("HD3", "02/12/2026 08:00"),
    ("HD4", ""),
];

fn opened() -> ReadCache {
    let cache = ReadCache::default();
    cache.open();
    cache
}

#[test]
fn the_name_of_a_file_says_nothing_about_its_days() {
    let dir = tempfile::tempdir().unwrap();
    let read = |name: &str| {
        let path = dir.path().join(name);
        workbook(&path, "Mã đơn", &LINES);
        summarize(&path, &schema(), "v1", Columns::Declared, None, &opened())
    };
    let first = read("HD 9.9.2026.xlsx");
    assert_eq!(
        first,
        FileSummary {
            file_name: "HD 9.9.2026.xlsx".into(),
            first_day: Some("2026-12-01".into()),
            last_day: Some("2026-12-03".into()),
            rows: 4,
            undated: 1,
            error_code: None,
        }
    );
    let renamed = read("abc.xlsx");
    assert_eq!(
        FileSummary {
            file_name: first.file_name.clone(),
            ..renamed
        },
        first
    );
}

#[test]
fn a_file_that_cannot_be_used_says_why() {
    let dir = tempfile::tempdir().unwrap();
    let code = |path: PathBuf| {
        summarize(&path, &schema(), "v1", Columns::Declared, None, &opened()).error_code
    };
    let other = dir.path().join("TH.xlsx");
    workbook(&other, "Phiếu", &LINES);
    assert_eq!(code(other), Some("HEADER_NOT_FOUND"));
    let broken = dir.path().join("loi.xlsx");
    std::fs::write(&broken, "không phải Excel").unwrap();
    assert_eq!(code(broken), Some("IMPORT_SPREADSHEET_UNREADABLE"));
    assert_eq!(code(dir.path().join("mat.xlsx")), Some("FILE_IO_ERROR"));
}

#[test]
fn a_file_is_read_again_only_when_it_or_the_declaration_changed() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("a.xlsx");
    workbook(&path, "Mã đơn", &LINES);
    let cache = opened();
    let read = |version: &str| {
        read_file(
            &path,
            &schema(),
            version,
            Columns::Declared,
            None,
            Some(&cache),
        )
        .unwrap()
    };
    let first = read("v1");
    assert!(Arc::ptr_eq(&first, &read("v1")));
    assert!(!Arc::ptr_eq(&first, &read("v2")));

    workbook(&path, "Mã đơn", &LINES[..1]);
    let changed = read("v1");
    assert_eq!(changed.tables[0].table.records.len(), 1);
    // The run asked for the file as it was: it is refused, not read as is.
    let expected = Some(first.sha256.as_str());
    let refused = read_file(
        &path,
        &schema(),
        "v1",
        Columns::Declared,
        expected,
        Some(&cache),
    );
    assert_eq!(refused.unwrap_err(), "SOURCE_FILE_CHANGED");

    cache.close();
    let after = read("v1");
    assert!(!Arc::ptr_eq(&changed, &after));
    assert!(
        !Arc::ptr_eq(&after, &read("v1")),
        "a closed cache keeps nothing"
    );
}
