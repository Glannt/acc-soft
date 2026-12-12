//! FOUND-009 — security tests for untrusted workbooks (AGENTS.md §9.1:
//! malformed workbooks and malicious cell content; plan.md §10: "File Excel
//! được xem là dữ liệu không tin cậy").
//!
//! A hostile file must produce an error, never a panic, and cell text is read
//! verbatim: nothing in a cell is evaluated. Since CR-011 the workflow's
//! "Tệp Excel" step is the only reader, through `workbook::read_sheet`.

mod common;

use std::path::Path;

use calamine::Data;
use common::{Line, invoice_workbook};
use import_engine::source_schema::SheetSelector;
use import_engine::workbook::read_sheet;
use rust_xlsxwriter::Workbook;

fn assert_unreadable(path: &Path) {
    assert!(read_sheet(path, &SheetSelector::First).is_err());
}

#[test]
fn an_empty_file_is_refused_without_panicking() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("HOA DON NGAY 3.12.26.xlsx");
    std::fs::write(&path, b"").unwrap();
    assert_unreadable(&path);
}

#[test]
fn a_truncated_workbook_is_refused_without_panicking() {
    let dir = tempfile::tempdir().unwrap();
    let good = invoice_workbook(
        dir.path(),
        "source.xlsx",
        &[Line {
            code: "HD1",
            time: "2026-12-03 09:15:00",
            amount: 1.0,
        }],
    );
    let bytes = std::fs::read(&good).unwrap();
    let truncated = dir.path().join("HOA DON NGAY 3.12.26.xlsx");
    std::fs::write(&truncated, &bytes[..bytes.len() / 2]).unwrap();
    assert_unreadable(&truncated);
}

#[test]
fn random_bytes_with_an_excel_extension_are_refused() {
    let dir = tempfile::tempdir().unwrap();
    let noise: Vec<u8> = (0..4096u32)
        .map(|i| u8::try_from((i * 7919) % 251).unwrap())
        .collect();
    for name in ["BAO CAO CUOI NGAY 3.12.26.xls", "HOA DON NGAY 3.12.26.xlsx"] {
        let path = dir.path().join(name);
        std::fs::write(&path, &noise).unwrap();
        assert_unreadable(&path);
    }
}

#[test]
fn a_missing_file_is_refused_without_panicking() {
    let dir = tempfile::tempdir().unwrap();
    assert_unreadable(&dir.path().join("HOA DON NGAY 3.12.26.xlsx"));
}

#[test]
fn formula_looking_text_is_read_verbatim_and_never_evaluated() {
    // Classic spreadsheet-injection payloads typed into ordinary text cells.
    let payloads = [
        "=HYPERLINK(\"http://example.invalid\",\"bấm vào đây\")",
        "=cmd|' /C calc'!A0",
        "+SUM(1,2)",
        "-2+3",
        "@SUM(1)",
    ];

    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("HOA DON NGAY 3.12.26.xlsx");
    let mut workbook = Workbook::new();
    let sheet = workbook.add_worksheet();
    sheet.write_string(0, 0, "Ghi chú").unwrap();
    for (index, payload) in payloads.iter().enumerate() {
        let row = u32::try_from(index).unwrap() + 1;
        sheet.write_string(row, 0, *payload).unwrap();
    }
    workbook.save(&path).unwrap();

    let (_, range) = read_sheet(&path, &SheetSelector::First).unwrap();
    for (index, payload) in payloads.iter().enumerate() {
        let row = u32::try_from(index).unwrap() + 1;
        assert_eq!(
            range.get_value((row, 0)),
            Some(&Data::String((*payload).to_string()))
        );
    }
}
