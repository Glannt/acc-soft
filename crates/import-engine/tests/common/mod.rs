//! Builders for small but real `.xlsx` workbooks with the `KiotViet` layouts,
//! so tests that go through the file system also run in CI (the real exports
//! in `samples/local/` are not committed).

#![allow(dead_code)]

use std::path::{Path, PathBuf};

use audit_infrastructure::{apply_migrations, open_in_memory};
use rust_xlsxwriter::{ExcelDateTime, Format, Workbook};

/// One invoice-detail line: code, `YYYY-MM-DD HH:MM:SS` time, payable amount.
pub struct Line<'a> {
    pub code: &'a str,
    pub time: &'a str,
    pub amount: f64,
}

const INVOICE_HEADERS: [&str; 8] = [
    "Mã hóa đơn",
    "Thời gian",
    "Khách cần trả",
    "Khách đã trả",
    "Tiền mặt",
    "Tên hàng",
    "Số lượng",
    "Thành tiền",
];

/// Writes an invoice-detail workbook named `file_name` into `dir`.
pub fn invoice_workbook(dir: &Path, file_name: &str, lines: &[Line<'_>]) -> PathBuf {
    let mut workbook = Workbook::new();
    let sheet = workbook.add_worksheet();
    sheet.set_name("DanhSachChiTietHoaDon").unwrap();
    for (col, header) in INVOICE_HEADERS.iter().enumerate() {
        sheet
            .write_string(0, u16::try_from(col).unwrap(), *header)
            .unwrap();
    }

    let date_format = Format::new().set_num_format("dd/mm/yyyy hh:mm:ss");
    for (index, line) in lines.iter().enumerate() {
        let row = u32::try_from(index).unwrap() + 1;
        let time = ExcelDateTime::parse_from_str(line.time).unwrap();
        sheet.write_string(row, 0, line.code).unwrap();
        sheet
            .write_datetime_with_format(row, 1, &time, &date_format)
            .unwrap();
        sheet.write_number(row, 2, line.amount).unwrap();
        sheet.write_number(row, 3, line.amount).unwrap();
        sheet.write_number(row, 4, line.amount).unwrap();
        sheet.write_string(row, 5, "Sản phẩm mẫu").unwrap();
        sheet.write_number(row, 6, 1.0).unwrap();
        sheet.write_number(row, 7, line.amount).unwrap();
    }

    let path = dir.join(file_name);
    workbook.save(&path).unwrap();
    path
}

/// Writes an end-of-day workbook with the real column layout: labels in
/// column B, header row `Mã chứng từ`, one detail row per document code.
pub fn daily_workbook(dir: &Path, file_name: &str, sale_date: &str, codes: &[&str]) -> PathBuf {
    let mut workbook = Workbook::new();
    let sheet = workbook.add_worksheet();
    sheet.set_name("EndOfDayDocumentLC").unwrap();
    sheet
        .write_string(1, 1, "Ngày lập: 04/12/2026 10:13")
        .unwrap();
    sheet
        .write_string(4, 1, format!("Ngày bán:  {sale_date}"))
        .unwrap();
    sheet
        .write_string(5, 1, format!("Ngày thanh toán:  {sale_date}"))
        .unwrap();
    sheet.write_string(9, 1, "Mã chứng từ").unwrap();
    // Column labels of the real export, where the default profile expects them.
    for anchor in &import_engine::profile::DailyLayout::builtin().anchors {
        sheet
            .write_string(
                9,
                u16::try_from(anchor.header_column).unwrap(),
                &anchor.label,
            )
            .unwrap();
    }
    for (index, code) in codes.iter().enumerate() {
        let row = u32::try_from(index).unwrap() + 11;
        sheet.write_string(row, 1, *code).unwrap();
        sheet.write_number(row, 10, 1.0).unwrap();
        sheet.write_number(row, 12, 125_000.0).unwrap();
        sheet.write_number(row, 15, 125_000.0).unwrap();
        sheet.write_number(row, 20, 125_000.0).unwrap();
    }

    let path = dir.join(file_name);
    workbook.save(&path).unwrap();
    path
}

pub fn database() -> rusqlite::Connection {
    let mut conn = open_in_memory().unwrap();
    apply_migrations(&mut conn).unwrap();
    conn
}

pub fn count(conn: &rusqlite::Connection, table: &str) -> i64 {
    conn.query_row(&format!("SELECT COUNT(*) FROM {table}"), [], |row| {
        row.get(0)
    })
    .unwrap()
}
