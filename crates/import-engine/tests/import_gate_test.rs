//! DATA-010 — an import runs only when validation finds no error, and a
//! refused import writes nothing (AC-IMPORT-002, AC-IMPORT-005).

use std::path::{Path, PathBuf};

use audit_infrastructure::{apply_migrations, open_in_memory};
use import_engine::persist::{PersistError, import_invoice_detail};
use import_engine::validation::IssueCode;
use import_engine::{daily_summary, invoice_detail};
use rust_xlsxwriter::{ExcelDateTime, Format, Workbook};

const HEADERS: [&str; 8] = [
    "Mã hóa đơn",
    "Thời gian",
    "Khách cần trả",
    "Khách đã trả",
    "Tiền mặt",
    "Tên hàng",
    "Số lượng",
    "Thành tiền",
];

/// Writes a one-line invoice-detail workbook. `payable` is written as given,
/// so a test can put text in a money column.
fn write_invoice_workbook(dir: &Path, file_name: &str, payable: &str) -> PathBuf {
    let mut workbook = Workbook::new();
    let sheet = workbook.add_worksheet();
    sheet.set_name("DanhSachChiTietHoaDon").unwrap();
    for (col, header) in HEADERS.iter().enumerate() {
        sheet
            .write_string(0, u16::try_from(col).unwrap(), *header)
            .unwrap();
    }

    let time = ExcelDateTime::parse_from_str("2026-12-03 09:15:00").unwrap();
    let date_format = Format::new().set_num_format("dd/mm/yyyy hh:mm:ss");
    sheet.write_string(1, 0, "HD1").unwrap();
    sheet
        .write_datetime_with_format(1, 1, &time, &date_format)
        .unwrap();
    match payable.parse::<f64>() {
        Ok(amount) => sheet.write_number(1, 2, amount).unwrap(),
        Err(_) => sheet.write_string(1, 2, payable).unwrap(),
    };
    sheet.write_number(1, 3, 228_000.0).unwrap();
    sheet.write_number(1, 4, 228_000.0).unwrap();
    sheet.write_string(1, 5, "Sản phẩm mẫu").unwrap();
    sheet.write_number(1, 6, 1.0).unwrap();
    sheet.write_number(1, 7, 228_000.0).unwrap();

    let path = dir.join(file_name);
    workbook.save(&path).unwrap();
    path
}

fn database() -> rusqlite::Connection {
    let mut conn = open_in_memory().unwrap();
    apply_migrations(&mut conn).unwrap();
    conn
}

fn count(conn: &rusqlite::Connection, table: &str) -> i64 {
    conn.query_row(&format!("SELECT COUNT(*) FROM {table}"), [], |row| {
        row.get(0)
    })
    .unwrap()
}

#[test]
fn a_valid_workbook_is_validated_then_imported() {
    let dir = tempfile::tempdir().unwrap();
    let path = write_invoice_workbook(dir.path(), "HOA DON NGAY 3.12.26.xlsx", "228000");

    let report = invoice_detail::validate_file(&path);
    assert!(report.is_importable(), "{:#?}", report.issues);
    assert_eq!(report.data_rows, 1);

    let mut conn = database();
    let result = import_invoice_detail(&mut conn, &path).unwrap();
    assert_eq!(result.row_count, 1);
    assert_eq!(count(&conn, "invoice"), 1);
}

#[test]
fn a_workbook_with_validation_errors_is_refused_and_nothing_is_written() {
    let dir = tempfile::tempdir().unwrap();
    let path = write_invoice_workbook(dir.path(), "HOA DON NGAY 3.12.26.xlsx", "228.000đ");
    let before = std::fs::read(&path).unwrap();

    let mut conn = database();
    let error = import_invoice_detail(&mut conn, &path).unwrap_err();

    let PersistError::Validation(report) = error else {
        panic!("expected a validation refusal, got {error:?}");
    };
    assert_eq!(report.error_count(), 1);
    let issue = &report.issues[0];
    assert_eq!(issue.code, IssueCode::InvalidValue);
    assert_eq!(issue.row, Some(2));
    assert_eq!(issue.column.as_deref(), Some("Khách cần trả"));

    assert_eq!(count(&conn, "import_batch"), 0);
    assert_eq!(count(&conn, "invoice"), 0);
    assert_eq!(
        std::fs::read(&path).unwrap(),
        before,
        "source file must not change"
    );
}

#[test]
fn a_file_that_is_not_a_workbook_is_reported_as_unreadable() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("HOA DON NGAY 3.12.26.xlsx");
    std::fs::write(&path, "không phải tệp Excel").unwrap();

    let report = invoice_detail::validate_file(&path);
    assert!(!report.is_importable());
    assert_eq!(report.issues[0].code, IssueCode::FileUnreadable);
    assert_eq!(report.file_name, "HOA DON NGAY 3.12.26.xlsx");

    let daily = daily_summary::validate_file(&path);
    assert_eq!(daily.issues[0].code, IssueCode::FileUnreadable);
}
