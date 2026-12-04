//! Real `.xlsx` workbooks with the `KiotViet` layouts, imported through the
//! import engine exactly like the desktop app does.

#![allow(dead_code)]

use std::path::{Path, PathBuf};

use audit_infrastructure::{apply_migrations, open_in_memory};
use rust_xlsxwriter::{ExcelDateTime, Format, Workbook};

/// One invoice-detail line. Header values repeat on every line of a bill.
pub struct DetailLine<'a> {
    pub code: &'a str,
    pub product: &'a str,
    pub unit_price: f64,
    pub unit_discount: f64,
    pub discount_percent: f64,
    pub quantity: f64,
    /// `Giảm giá hóa đơn` of the bill.
    pub invoice_discount: f64,
}

const DETAIL_HEADERS: [&str; 17] = [
    "Mã hóa đơn",
    "Thời gian",
    "Trạng thái",
    "Tổng tiền hàng",
    "Giảm giá hóa đơn",
    "Thu khác",
    "Khách cần trả",
    "Khách đã trả",
    "Tiền mặt",
    "Tên hàng",
    "Số lượng",
    "Đơn giá",
    "Giảm giá %",
    "Giảm giá",
    "Giá bán",
    "Thành tiền",
    "Mã hàng",
];

/// Writes an invoice-detail workbook. Bill totals are computed from its
/// lines the way `KiotViet` prints them.
pub fn detail_workbook(dir: &Path, name: &str, lines: &[DetailLine<'_>]) -> PathBuf {
    let mut workbook = Workbook::new();
    let sheet = workbook.add_worksheet();
    for (col, header) in DETAIL_HEADERS.iter().enumerate() {
        sheet
            .write_string(0, u16::try_from(col).unwrap(), *header)
            .unwrap();
    }
    let time = ExcelDateTime::parse_from_str("2026-12-03 09:15:00").unwrap();
    let date_format = Format::new().set_num_format("dd/mm/yyyy hh:mm:ss");

    for (index, line) in lines.iter().enumerate() {
        let gross: f64 = lines
            .iter()
            .filter(|other| other.code == line.code)
            .map(|other| (other.unit_price - other.unit_discount) * other.quantity)
            .sum();
        let payable = gross - line.invoice_discount;
        let row = u32::try_from(index).unwrap() + 1;
        let net_price = line.unit_price - line.unit_discount;
        sheet.write_string(row, 0, line.code).unwrap();
        sheet
            .write_datetime_with_format(row, 1, &time, &date_format)
            .unwrap();
        sheet.write_string(row, 2, "Hoàn thành").unwrap();
        sheet.write_number(row, 3, gross).unwrap();
        sheet.write_number(row, 4, line.invoice_discount).unwrap();
        sheet.write_number(row, 5, 0.0).unwrap();
        sheet.write_number(row, 6, payable).unwrap();
        sheet.write_number(row, 7, payable).unwrap();
        sheet.write_number(row, 8, payable).unwrap();
        sheet.write_string(row, 9, line.product).unwrap();
        sheet.write_number(row, 10, line.quantity).unwrap();
        sheet.write_number(row, 11, line.unit_price).unwrap();
        sheet.write_number(row, 12, line.discount_percent).unwrap();
        sheet.write_number(row, 13, line.unit_discount).unwrap();
        sheet.write_number(row, 14, net_price).unwrap();
        sheet
            .write_number(row, 15, net_price * line.quantity)
            .unwrap();
        sheet.write_string(row, 16, format!("SP{row:04}")).unwrap();
    }
    let path = dir.join(name);
    workbook.save(&path).unwrap();
    path
}

/// One document row of the end-of-day report.
pub struct ReportRow<'a> {
    pub code: &'a str,
    pub gross: f64,
    /// Positive amount; the report prints it negative.
    pub discount: f64,
    pub paid: f64,
}

/// Writes an end-of-day report with the real column layout. Returns the path
/// and the 1-based Excel row of each document row, in order.
pub fn report_workbook(dir: &Path, name: &str, rows: &[ReportRow<'_>]) -> (PathBuf, Vec<i64>) {
    let mut workbook = Workbook::new();
    let sheet = workbook.add_worksheet();
    sheet
        .write_string(1, 1, "Ngày lập: 04/12/2026 10:13")
        .unwrap();
    sheet.write_string(4, 1, "Ngày bán:  03/12/2026").unwrap();
    sheet
        .write_string(5, 1, "Ngày thanh toán:  03/12/2026")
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
    sheet.write_string(11, 1, "TM").unwrap();

    let mut excel_rows = Vec::new();
    for (index, item) in rows.iter().enumerate() {
        let row = u32::try_from(index).unwrap() + 12;
        sheet.write_string(row, 1, item.code).unwrap();
        sheet.write_number(row, 10, 1.0).unwrap();
        sheet.write_number(row, 12, item.gross).unwrap();
        sheet.write_number(row, 13, -item.discount).unwrap();
        sheet
            .write_number(row, 15, item.gross - item.discount)
            .unwrap();
        sheet.write_number(row, 16, 0.0).unwrap();
        sheet.write_number(row, 20, item.paid).unwrap();
        sheet.write_number(row, 21, 0.0).unwrap();
        excel_rows.push(i64::from(row) + 1);
    }
    let path = dir.join(name);
    workbook.save(&path).unwrap();
    (path, excel_rows)
}

pub fn database() -> rusqlite::Connection {
    let mut conn = open_in_memory().unwrap();
    apply_migrations(&mut conn).unwrap();
    conn
}
