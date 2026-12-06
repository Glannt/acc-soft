//! DATA-010 / FR-IMPORT-003 — validation report shown before an import.
//!
//! Each issue must tell the accountant the sheet, row and column (AC-IMPORT-004)
//! and an invalid file must be refused with its reason (AC-IMPORT-002).

use calamine::{Cell, Data, ExcelDateTime, ExcelDateTimeType, Range};

use import_engine::daily_summary;
use import_engine::invoice_detail;
use import_engine::validation::{IssueCode, Severity, ValidationIssue, ValidationReport};

// ---------------------------------------------------------------------------
// Invoice detail fixture
// ---------------------------------------------------------------------------

const INVOICE_SHEET: &str = "DanhSachChiTietHoaDon";
const INVOICE_FILE: &str = "HOA DON NGAY 3.12.26.xlsx";

const HEADERS: [&str; 15] = [
    "Mã hóa đơn",
    "Thời gian",
    "Tên khách hàng",
    "Tổng tiền hàng",
    "Giảm giá hóa đơn",
    "Khách cần trả",
    "Khách đã trả",
    "Tiền mặt",
    "Tên hàng",
    "Số lượng",
    "Đơn giá",
    "Giảm giá %",
    "Giá bán",
    "Thành tiền",
    "Ngày cập nhật",
];

/// 2026-12-03 09:15 in the Excel 1900 date system.
const DEC_3_MORNING: f64 = 46_359.385_416_666_7;
/// 2026-12-04 09:15.
const DEC_4_MORNING: f64 = 46_360.385_416_666_7;

fn col(name: &str) -> u32 {
    let index = HEADERS
        .iter()
        .position(|header| *header == name)
        .unwrap_or_else(|| panic!("unknown header {name}"));
    u32::try_from(index).unwrap()
}

fn text(row: u32, col: u32, value: &str) -> Cell<Data> {
    Cell::new((row, col), Data::String(value.to_string()))
}

fn int(row: u32, col: u32, value: i64) -> Cell<Data> {
    Cell::new((row, col), Data::Int(value))
}

fn datetime(row: u32, col: u32, serial: f64) -> Cell<Data> {
    let value = ExcelDateTime::new(serial, ExcelDateTimeType::DateTime, false);
    Cell::new((row, col), Data::DateTime(value))
}

fn headers_without(missing: &[&str]) -> Vec<Cell<Data>> {
    HEADERS
        .iter()
        .filter(|header| !missing.contains(header))
        .enumerate()
        .map(|(index, header)| text(0, u32::try_from(index).unwrap(), header))
        .collect()
}

fn invoice_line(row: u32, code: &str) -> Vec<Cell<Data>> {
    vec![
        text(row, col("Mã hóa đơn"), code),
        datetime(row, col("Thời gian"), DEC_3_MORNING),
        text(row, col("Tên khách hàng"), "KHÁCH LẺ"),
        int(row, col("Tổng tiền hàng"), 228_000),
        int(row, col("Giảm giá hóa đơn"), 0),
        int(row, col("Khách cần trả"), 228_000),
        int(row, col("Khách đã trả"), 228_000),
        int(row, col("Tiền mặt"), 228_000),
        text(row, col("Tên hàng"), "Sản phẩm mẫu"),
        int(row, col("Số lượng"), 1),
        int(row, col("Đơn giá"), 228_000),
        text(row, col("Giảm giá %"), "0"),
        int(row, col("Giá bán"), 228_000),
        int(row, col("Thành tiền"), 228_000),
    ]
}

fn invoice_range(rows: Vec<Vec<Cell<Data>>>) -> Range<Data> {
    let mut cells = headers_without(&[]);
    for row in rows {
        cells.extend(row);
    }
    Range::from_sparse(cells).unwrap()
}

/// Replaces (or removes, with `None`) one cell of a fixture row.
fn with(mut line: Vec<Cell<Data>>, row: u32, name: &str, value: Option<Data>) -> Vec<Cell<Data>> {
    let column = col(name);
    line.retain(|cell| cell.get_position() != (row, column));
    if let Some(value) = value {
        line.push(Cell::new((row, column), value));
    }
    line
}

fn validate_invoices(range: &Range<Data>, file_name: &str) -> ValidationReport {
    invoice_detail::validate_range(range, INVOICE_SHEET, file_name)
}

fn only_issue(report: &ValidationReport, code: IssueCode) -> &ValidationIssue {
    let matching: Vec<_> = report.issues.iter().filter(|i| i.code == code).collect();
    assert_eq!(
        matching.len(),
        1,
        "expected one {code:?}, got {:#?}",
        report.issues
    );
    matching[0]
}

#[test]
fn a_clean_invoice_file_is_importable_without_issues() {
    let range = invoice_range(vec![invoice_line(1, "HD1"), invoice_line(2, "HD2")]);
    let report = validate_invoices(&range, INVOICE_FILE);

    assert!(report.issues.is_empty(), "{:#?}", report.issues);
    assert!(report.is_importable());
    assert_eq!(report.data_rows, 2);
    assert_eq!(report.sheet.as_deref(), Some(INVOICE_SHEET));
    assert_eq!(report.file_date.as_deref(), Some("2026-12-03"));
}

#[test]
fn a_sheet_without_the_invoice_header_is_refused() {
    let range = Range::from_sparse(vec![text(0, 0, "Báo cáo khác"), int(1, 0, 1)]).unwrap();
    let report = validate_invoices(&range, INVOICE_FILE);

    let issue = only_issue(&report, IssueCode::HeaderMissing);
    assert_eq!(issue.severity, Severity::Error);
    assert_eq!(issue.sheet.as_deref(), Some(INVOICE_SHEET));
    assert!(!report.is_importable());
}

#[test]
fn each_missing_required_column_is_named() {
    let mut cells = headers_without(&["Số lượng", "Tên hàng"]);
    cells.push(text(1, 0, "HD1"));
    let range = Range::from_sparse(cells).unwrap();
    let report = validate_invoices(&range, INVOICE_FILE);

    let mut missing: Vec<_> = report
        .issues
        .iter()
        .filter(|issue| issue.code == IssueCode::ColumnMissing)
        .map(|issue| (issue.column.clone().unwrap(), issue.row))
        .collect();
    missing.sort();
    assert_eq!(
        missing,
        vec![
            ("Số lượng".to_string(), Some(1)),
            ("Tên hàng".to_string(), Some(1))
        ]
    );
    assert!(!report.is_importable());
}

#[test]
fn a_money_cell_that_is_not_a_number_is_an_error_not_a_silent_null() {
    let line = with(
        invoice_line(1, "HD1"),
        1,
        "Khách cần trả",
        Some(Data::String("228.000đ".to_string())),
    );
    let report = validate_invoices(&invoice_range(vec![line]), INVOICE_FILE);

    let issue = only_issue(&report, IssueCode::InvalidValue);
    assert_eq!(issue.severity, Severity::Error);
    assert_eq!(issue.row, Some(2), "Excel row numbers are 1-based");
    assert_eq!(issue.column.as_deref(), Some("Khách cần trả"));
    assert!(issue.message.contains("228.000đ"), "{}", issue.message);
    assert!(!report.is_importable());
}

#[test]
fn quantity_and_percent_must_be_plain_decimals() {
    let line = with(
        invoice_line(1, "HD1"),
        1,
        "Số lượng",
        Some(Data::String("hai".to_string())),
    );
    let line = with(line, 1, "Giảm giá %", Some(Data::String("10%".to_string())));
    let report = validate_invoices(&invoice_range(vec![line]), INVOICE_FILE);

    let mut columns: Vec<_> = report
        .issues
        .iter()
        .filter(|issue| issue.code == IssueCode::InvalidValue)
        .filter_map(|issue| issue.column.clone())
        .collect();
    columns.sort();
    assert_eq!(columns, vec!["Giảm giá %", "Số lượng"]);
}

#[test]
fn decimal_quantities_from_the_source_are_accepted() {
    let line = with(
        invoice_line(1, "HD1"),
        1,
        "Số lượng",
        Some(Data::String("1.25".to_string())),
    );
    let line = with(line, 1, "Giảm giá %", Some(Data::Float(12.5)));
    let report = validate_invoices(&invoice_range(vec![line]), INVOICE_FILE);

    assert!(report.issues.is_empty(), "{:#?}", report.issues);
}

#[test]
fn a_required_value_missing_on_a_line_is_located() {
    let line = with(invoice_line(1, "HD1"), 1, "Tên hàng", None);
    let report = validate_invoices(&invoice_range(vec![line]), INVOICE_FILE);

    let issue = only_issue(&report, IssueCode::RequiredValueMissing);
    assert_eq!(issue.row, Some(2));
    assert_eq!(issue.column.as_deref(), Some("Tên hàng"));
    assert!(!report.is_importable());
}

#[test]
fn an_unreadable_invoice_time_is_an_error() {
    let line = with(
        invoice_line(1, "HD1"),
        1,
        "Thời gian",
        Some(Data::String("hôm qua".to_string())),
    );
    let line = with(
        line,
        1,
        "Ngày cập nhật",
        Some(Data::String("??".to_string())),
    );
    let report = validate_invoices(&invoice_range(vec![line]), INVOICE_FILE);

    let mut columns: Vec<_> = report
        .issues
        .iter()
        .filter(|issue| issue.code == IssueCode::InvalidValue)
        .filter_map(|issue| issue.column.clone())
        .collect();
    columns.sort();
    assert_eq!(columns, vec!["Ngày cập nhật", "Thời gian"]);
}

#[test]
fn every_problem_is_reported_not_only_the_first() {
    let first = with(invoice_line(1, "HD1"), 1, "Tên hàng", None);
    let second = with(invoice_line(2, "HD2"), 2, "Tên hàng", None);
    let report = validate_invoices(&invoice_range(vec![first, second]), INVOICE_FILE);

    let rows: Vec<_> = report
        .issues
        .iter()
        .filter(|issue| issue.code == IssueCode::RequiredValueMissing)
        .map(|issue| issue.row)
        .collect();
    assert_eq!(rows, vec![Some(2), Some(3)]);
    assert_eq!(report.error_count(), 2);
}

#[test]
fn blank_rows_are_counted_and_rows_without_a_code_are_warnings() {
    let orphan = vec![
        text(2, col("Tên hàng"), "Dòng lạc"),
        int(2, col("Số lượng"), 1),
    ];
    let range = invoice_range(vec![invoice_line(1, "HD1"), orphan, invoice_line(4, "HD2")]);
    let report = validate_invoices(&range, INVOICE_FILE);

    let issue = only_issue(&report, IssueCode::RowWithoutKey);
    assert_eq!(issue.severity, Severity::Warning);
    assert_eq!(issue.row, Some(3));
    assert_eq!(issue.column.as_deref(), Some("Mã hóa đơn"));
    assert_eq!(report.blank_rows, 1);
    assert_eq!(report.data_rows, 2);
    assert!(report.is_importable(), "warnings must not block the import");
}

#[test]
fn the_same_code_with_a_different_time_needs_review_but_is_not_merged_silently() {
    let first = invoice_line(1, "HD1");
    let second = with(
        invoice_line(2, "HD1"),
        2,
        "Thời gian",
        Some(Data::DateTime(ExcelDateTime::new(
            DEC_3_MORNING + 0.1,
            ExcelDateTimeType::DateTime,
            false,
        ))),
    );
    let report = validate_invoices(&invoice_range(vec![first, second]), INVOICE_FILE);

    let issue = only_issue(&report, IssueCode::DuplicateKeyConflict);
    assert_eq!(issue.severity, Severity::Warning);
    assert_eq!(issue.row, Some(3));
    assert_eq!(issue.column.as_deref(), Some("Thời gian"));
}

#[test]
fn repeated_header_rows_of_one_invoice_are_normal() {
    // Several product lines of the same invoice repeat its header unchanged.
    let range = invoice_range(vec![invoice_line(1, "HD1"), invoice_line(2, "HD1")]);
    let report = validate_invoices(&range, INVOICE_FILE);
    assert!(report.issues.is_empty(), "{:#?}", report.issues);
}

#[test]
fn an_invoice_from_another_day_than_the_file_name_is_an_error() {
    let late = with(
        invoice_line(2, "HD2"),
        2,
        "Thời gian",
        Some(Data::DateTime(ExcelDateTime::new(
            DEC_4_MORNING,
            ExcelDateTimeType::DateTime,
            false,
        ))),
    );
    let range = invoice_range(vec![invoice_line(1, "HD1"), late]);
    let report = validate_invoices(&range, INVOICE_FILE);

    let issue = only_issue(&report, IssueCode::FileDateMismatch);
    assert_eq!(issue.severity, Severity::Error);
    assert_eq!(issue.row, Some(3));
    assert_eq!(issue.column.as_deref(), Some("Thời gian"));
    assert!(!report.is_importable());
}

#[test]
fn a_file_name_without_a_date_skips_the_date_check() {
    let range = invoice_range(vec![invoice_line(1, "HD1")]);
    let report = validate_invoices(&range, "invoice-detail.xlsx");
    assert_eq!(
        report.issues,
        [] as [import_engine::validation::ValidationIssue; 0]
    );
    assert_eq!(report.file_date, None);
}

// ---------------------------------------------------------------------------
// End-of-day report fixture (same layout as daily_summary_test.rs)
// ---------------------------------------------------------------------------

const DAILY_SHEET: &str = "EndOfDayDocumentLC";
const DAILY_FILE: &str = "BAO CAO CUOI NGAY 3.12.26.xls";

fn daily_header(report_date: Option<&str>) -> Vec<Cell<Data>> {
    let mut cells = vec![
        text(1, 1, "Ngày lập: 04/12/2026 10:13"),
        text(5, 1, "Ngày thanh toán:  03/12/2026"),
        text(9, 1, "Mã chứng từ"),
    ];
    // Column labels of the real export, where the default profile expects them.
    for anchor in &import_engine::profile::DailyLayout::builtin().anchors {
        cells.push(text(9, anchor.header_column, &anchor.label));
    }
    if let Some(date) = report_date {
        cells.push(text(4, 1, &format!("Ngày bán:  {date}")));
    }
    cells
}

fn daily_detail(row: u32, code: &str) -> Vec<Cell<Data>> {
    vec![
        text(row, 1, code),
        int(row, 10, 1),
        int(row, 12, 125_000),
        int(row, 15, 125_000),
        int(row, 20, 125_000),
    ]
}

fn daily_range(header: Vec<Cell<Data>>, rows: Vec<Vec<Cell<Data>>>) -> Range<Data> {
    let mut cells = header;
    for row in rows {
        cells.extend(row);
    }
    Range::from_sparse(cells).unwrap()
}

fn validate_daily(range: &Range<Data>, file_name: &str) -> ValidationReport {
    daily_summary::validate_range(range, DAILY_SHEET, file_name)
}

#[test]
fn a_clean_daily_report_is_importable() {
    let range = daily_range(
        daily_header(Some("03/12/2026")),
        vec![daily_detail(11, "HD1"), daily_detail(12, "HD2")],
    );
    let report = validate_daily(&range, DAILY_FILE);

    assert!(report.issues.is_empty(), "{:#?}", report.issues);
    assert_eq!(report.data_rows, 2);
    assert_eq!(report.file_date.as_deref(), Some("2026-12-03"));
}

#[test]
fn a_daily_report_without_its_column_header_is_refused() {
    let range = Range::from_sparse(vec![text(4, 1, "Ngày bán:  03/12/2026")]).unwrap();
    let report = validate_daily(&range, DAILY_FILE);

    only_issue(&report, IssueCode::HeaderMissing);
    assert!(!report.is_importable());
}

#[test]
fn a_daily_report_without_its_sale_date_is_refused() {
    let range = daily_range(daily_header(None), vec![daily_detail(11, "HD1")]);
    let report = validate_daily(&range, DAILY_FILE);

    let issue = only_issue(&report, IssueCode::RequiredValueMissing);
    assert!(issue.message.contains("Ngày bán"), "{}", issue.message);
    assert!(!report.is_importable());
}

#[test]
fn a_daily_amount_that_is_not_a_number_is_located_by_column_letter() {
    let mut row = daily_detail(11, "HD1");
    row.retain(|cell| cell.get_position() != (11, 12));
    row.push(text(11, 12, "125k"));
    let range = daily_range(daily_header(Some("03/12/2026")), vec![row]);
    let report = validate_daily(&range, DAILY_FILE);

    let issue = only_issue(&report, IssueCode::InvalidValue);
    assert_eq!(issue.row, Some(12));
    assert_eq!(issue.column.as_deref(), Some("M"));
    assert!(!report.is_importable());
}

#[test]
fn a_daily_report_of_another_day_than_its_file_name_is_refused() {
    let range = daily_range(
        daily_header(Some("03/12/2026")),
        vec![daily_detail(11, "HD1")],
    );
    let report = validate_daily(&range, "BAO CAO CUOI NGAY 4.12.26.xls");

    let issue = only_issue(&report, IssueCode::FileDateMismatch);
    assert_eq!(issue.severity, Severity::Error);
    assert_eq!(report.file_date.as_deref(), Some("2026-12-04"));
    assert!(!report.is_importable());
}

#[test]
fn a_detail_document_listed_in_two_sections_is_not_flagged() {
    // The real 3.12.26 report lists some documents twice (for example HD300293
    // on rows 127 and 288), one per section. Until DISC-009 confirms what that
    // means, repetition in the end-of-day report is not treated as a problem.
    let range = daily_range(
        daily_header(Some("03/12/2026")),
        vec![daily_detail(11, "HD1"), daily_detail(40, "HD1")],
    );
    let report = validate_daily(&range, DAILY_FILE);
    assert!(report.issues.is_empty(), "{:#?}", report.issues);
}

#[test]
fn a_detail_row_keeps_its_document_time_in_column_h() {
    // Real layout: on HD/CHHD/TH detail rows column H holds the document time
    // (an Excel date serial) and the quantity sits in column K.
    let mut row = daily_detail(11, "HD1");
    row.push(Cell::new(
        (11, 7),
        Data::DateTime(ExcelDateTime::new(
            46_359.663_992_673_61,
            ExcelDateTimeType::DateTime,
            false,
        )),
    ));
    let range = daily_range(daily_header(Some("03/12/2026")), vec![row]);
    let report = validate_daily(&range, DAILY_FILE);
    assert!(report.issues.is_empty(), "{:#?}", report.issues);
}

#[test]
fn a_subtotal_quantity_that_is_not_a_number_is_an_error() {
    let subtotal = vec![
        text(11, 1, "Hóa đơn: 12"),
        text(11, 7, "nhiều"),
        int(11, 12, 9_000_000),
    ];
    let range = daily_range(daily_header(Some("03/12/2026")), vec![subtotal]);
    let report = validate_daily(&range, DAILY_FILE);

    let issue = only_issue(&report, IssueCode::InvalidValue);
    assert_eq!(issue.column.as_deref(), Some("H"));
    assert_eq!(issue.row, Some(12));
}
