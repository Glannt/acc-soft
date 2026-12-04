//! FOUND-009 — security tests for untrusted workbooks (AGENTS.md §9.1:
//! malformed workbooks and malicious cell content; plan.md §10: "File Excel
//! được xem là dữ liệu không tin cậy").
//!
//! A hostile file must produce a report or an error, never a panic, and cell
//! text is stored verbatim: nothing in a cell is evaluated.

mod common;

use std::path::Path;

use common::{Line, count, database, invoice_workbook};
use import_engine::persist::{
    import_invoice_detail, preflight_daily_summary, preflight_invoice_detail,
};
use import_engine::validation::IssueCode;
use rust_xlsxwriter::{ExcelDateTime, Format, Workbook};

fn assert_unreadable(path: &Path) {
    let conn = database();
    for report in [
        preflight_invoice_detail(&conn, path).unwrap(),
        preflight_daily_summary(&conn, path).unwrap(),
    ] {
        assert!(!report.is_importable());
        assert_eq!(
            report.issues[0].code,
            IssueCode::FileUnreadable,
            "{:#?}",
            report.issues
        );
    }
    let mut conn = conn;
    assert!(import_invoice_detail(&mut conn, path).is_err());
    assert_eq!(count(&conn, "import_batch"), 0);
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
fn formula_looking_text_is_stored_verbatim_and_never_evaluated() {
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
    let headers = [
        "Mã hóa đơn",
        "Thời gian",
        "Tên khách hàng",
        "Ghi chú",
        "Tên hàng",
        "Số lượng",
    ];
    for (col, header) in headers.iter().enumerate() {
        sheet
            .write_string(0, u16::try_from(col).unwrap(), *header)
            .unwrap();
    }
    let time = ExcelDateTime::parse_from_str("2026-12-03 09:15:00").unwrap();
    let date_format = Format::new().set_num_format("dd/mm/yyyy hh:mm:ss");
    for (index, payload) in payloads.iter().enumerate() {
        let row = u32::try_from(index).unwrap() + 1;
        sheet.write_string(row, 0, format!("HD{row}")).unwrap();
        sheet
            .write_datetime_with_format(row, 1, &time, &date_format)
            .unwrap();
        sheet.write_string(row, 2, *payload).unwrap();
        sheet.write_string(row, 3, *payload).unwrap();
        sheet.write_string(row, 4, *payload).unwrap();
        sheet.write_number(row, 5, 1.0).unwrap();
    }
    workbook.save(&path).unwrap();

    let mut conn = database();
    let result = import_invoice_detail(&mut conn, &path).unwrap();
    assert_eq!(result.row_count, payloads.len());

    for (index, payload) in payloads.iter().enumerate() {
        let code = format!("HD{}", index + 1);
        let (customer, note, product): (String, String, String) = conn
            .query_row(
                "SELECT i.customer_name, i.note, l.product_name
                 FROM invoice i JOIN invoice_line l ON l.invoice_id = i.id
                 WHERE i.invoice_code = ?1",
                [&code],
                |row| Ok((row.get(0)?, row.get(1)?, row.get(2)?)),
            )
            .unwrap();
        assert_eq!(customer, *payload);
        assert_eq!(note, *payload);
        assert_eq!(product, *payload);
    }
}
