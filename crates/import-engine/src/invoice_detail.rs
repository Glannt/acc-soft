//! Parser for the `KiotViet` invoice-detail export (`HOA DON NGAY`).
//!
//! Each product line repeats its invoice header, so rows are grouped back into
//! one [`InvoiceRecord`] per invoice code with a list of lines and the payment
//! methods the source actually reports.

use std::collections::HashMap;
use std::path::Path;

use calamine::{Data, Range};

use crate::cell;
use crate::error::ImportError;
use crate::profile::InvoiceLayout;
use crate::time::{date_to_iso, parse_file_name_date, to_vietnam_iso};
use crate::validation::{
    IssueCode, Severity, ValidationReport, display, dmy, excel_row, is_plain_decimal, is_present,
    is_whole_amount,
};
use crate::workbook::read_first_sheet;

pub use crate::model::PaymentMethod;

/// One payment method total reported by the export.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PaymentRecord {
    pub payment_method: PaymentMethod,
    pub amount: i64,
    pub source_row: i64,
}

/// One product line of an invoice.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct InvoiceLineRecord {
    pub product_barcode: Option<String>,
    pub product_code: Option<String>,
    pub product_name: String,
    pub category_name: Option<String>,
    pub brand_name: Option<String>,
    pub unit_name: Option<String>,
    pub line_note: Option<String>,
    pub quantity: String,
    pub unit_price: Option<i64>,
    pub discount_percent: Option<String>,
    pub unit_discount: Option<i64>,
    pub net_unit_price: Option<i64>,
    pub line_total: Option<i64>,
    pub source_row: i64,
}

/// One invoice header with its lines and payments.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct InvoiceRecord {
    pub invoice_code: String,
    pub invoice_date: String,
    pub source_created_at: Option<String>,
    pub source_updated_at: Option<String>,
    pub return_code: Option<String>,
    pub customer_code: Option<String>,
    pub customer_name: Option<String>,
    pub price_list: Option<String>,
    pub seller_name: Option<String>,
    pub creator_name: Option<String>,
    pub note: Option<String>,
    pub status: Option<String>,
    pub gross_amount: Option<i64>,
    pub discount_amount: Option<i64>,
    pub other_income_amount: Option<i64>,
    pub payable_amount: Option<i64>,
    pub paid_amount: Option<i64>,
    pub debt_amount: Option<i64>,
    pub source_sheet: String,
    pub source_row: i64,
    pub lines: Vec<InvoiceLineRecord>,
    pub payments: Vec<PaymentRecord>,
}

/// Opens an invoice-detail workbook and parses its first worksheet.
///
/// # Errors
///
/// Returns [`ImportError`] when the workbook cannot be opened, the header row
/// is missing, or a required invoice or line field cannot be read.
pub fn parse_file(path: &Path) -> Result<Vec<InvoiceRecord>, ImportError> {
    let (sheet, range) = read_first_sheet(path)?;
    parse_range(&range, &sheet)
}

/// Parses an already-loaded worksheet range.
///
/// # Errors
///
/// Returns [`ImportError`] when the header row is missing or a required invoice
/// or line field cannot be read.
pub fn parse_range(
    range: &Range<Data>,
    sheet_name: &str,
) -> Result<Vec<InvoiceRecord>, ImportError> {
    parse_range_with(range, sheet_name, &InvoiceLayout::builtin())
}

/// Parses a worksheet whose header labels follow `layout` (WF-003).
///
/// # Errors
///
/// Returns [`ImportError`] when the header row is missing or a required invoice
/// or line field cannot be read.
pub fn parse_range_with(
    range: &Range<Data>,
    sheet_name: &str,
    layout: &InvoiceLayout,
) -> Result<Vec<InvoiceRecord>, ImportError> {
    let (start_row, start_col) = range
        .start()
        .ok_or(ImportError::Missing("worksheet data"))?;
    let (end_row, end_col) = range.end().ok_or(ImportError::Missing("worksheet data"))?;

    let header_row = find_header(range, layout, (start_row, start_col), (end_row, end_col))
        .ok_or(ImportError::Missing("Mã hóa đơn"))?;
    let columns = HeaderIndex::read(range, header_row, start_col, end_col, layout);

    let mut invoices: Vec<InvoiceRecord> = Vec::new();
    let mut positions: HashMap<String, usize> = HashMap::new();

    for row in (header_row + 1)..=end_row {
        let Some(invoice_code) = text_field(range, &columns, row, "Mã hóa đơn") else {
            continue;
        };

        let position = if let Some(&position) = positions.get(&invoice_code) {
            position
        } else {
            let invoice = build_invoice(range, &columns, row, &invoice_code, sheet_name)?;
            invoices.push(invoice);
            positions.insert(invoice_code.clone(), invoices.len() - 1);
            invoices.len() - 1
        };

        let line = build_line(range, &columns, row)?;
        invoices[position].lines.push(line);
    }

    Ok(invoices)
}

fn build_invoice(
    range: &Range<Data>,
    columns: &HeaderIndex,
    row: u32,
    invoice_code: &str,
    sheet_name: &str,
) -> Result<InvoiceRecord, ImportError> {
    let invoice_date = to_vietnam_iso(
        datetime_field(range, columns, row, "Thời gian")
            .ok_or(ImportError::Missing("Thời gian"))?,
    );

    let payable_amount = amount_field(range, columns, row, "Khách cần trả");
    let paid_amount = amount_field(range, columns, row, "Khách đã trả");
    let debt_amount = payable_amount
        .zip(paid_amount)
        .map(|(payable, paid)| payable - paid);

    let mut invoice = InvoiceRecord {
        invoice_code: invoice_code.to_string(),
        invoice_date,
        source_created_at: datetime_field(range, columns, row, "Thời gian tạo").map(to_vietnam_iso),
        source_updated_at: datetime_field(range, columns, row, "Ngày cập nhật").map(to_vietnam_iso),
        return_code: text_field(range, columns, row, "Mã trả hàng"),
        customer_code: text_field(range, columns, row, "Mã khách hàng"),
        customer_name: text_field(range, columns, row, "Tên khách hàng"),
        price_list: text_field(range, columns, row, "Bảng giá"),
        seller_name: text_field(range, columns, row, "Người bán"),
        creator_name: text_field(range, columns, row, "Người tạo"),
        note: text_field(range, columns, row, "Ghi chú"),
        status: text_field(range, columns, row, "Trạng thái"),
        gross_amount: amount_field(range, columns, row, "Tổng tiền hàng"),
        discount_amount: amount_field(range, columns, row, "Giảm giá hóa đơn"),
        other_income_amount: amount_field(range, columns, row, "Thu khác"),
        payable_amount,
        paid_amount,
        debt_amount,
        source_sheet: sheet_name.to_string(),
        source_row: i64::from(row) + 1,
        lines: Vec::new(),
        payments: build_payments(range, columns, row),
    };

    invoice
        .payments
        .sort_by_key(|payment| payment.payment_method.as_str());
    Ok(invoice)
}

fn build_payments(range: &Range<Data>, columns: &HeaderIndex, row: u32) -> Vec<PaymentRecord> {
    const METHODS: [(&str, PaymentMethod); 4] = [
        ("Tiền mặt", PaymentMethod::Cash),
        ("Thẻ", PaymentMethod::Card),
        ("Ví", PaymentMethod::Wallet),
        ("Chuyển khoản", PaymentMethod::Transfer),
    ];

    METHODS
        .into_iter()
        .filter_map(|(label, payment_method)| {
            let amount = amount_field(range, columns, row, label)?;
            // A zero cell means the source reports no payment of that method.
            (amount != 0).then(|| PaymentRecord {
                payment_method,
                amount,
                source_row: i64::from(row) + 1,
            })
        })
        .collect()
}

fn build_line(
    range: &Range<Data>,
    columns: &HeaderIndex,
    row: u32,
) -> Result<InvoiceLineRecord, ImportError> {
    let product_name =
        text_field(range, columns, row, "Tên hàng").ok_or(ImportError::Missing("Tên hàng"))?;
    let quantity =
        decimal_field(range, columns, row, "Số lượng").ok_or(ImportError::Missing("Số lượng"))?;

    Ok(InvoiceLineRecord {
        product_barcode: text_field(range, columns, row, "Mã vạch"),
        product_code: text_field(range, columns, row, "Mã hàng"),
        product_name,
        category_name: text_field(range, columns, row, "Nhóm hàng"),
        brand_name: text_field(range, columns, row, "Thương hiệu"),
        unit_name: text_field(range, columns, row, "ĐVT"),
        line_note: text_field(range, columns, row, "Ghi chú hàng hóa"),
        quantity,
        unit_price: amount_field(range, columns, row, "Đơn giá"),
        discount_percent: decimal_field(range, columns, row, "Giảm giá %"),
        unit_discount: amount_field(range, columns, row, "Giảm giá"),
        net_unit_price: amount_field(range, columns, row, "Giá bán"),
        line_total: amount_field(range, columns, row, "Thành tiền"),
        source_row: i64::from(row) + 1,
    })
}

/// Header row: the first row with the mapped invoice-code label in any cell.
fn find_header(
    range: &Range<Data>,
    layout: &InvoiceLayout,
    (start_row, start_col): (u32, u32),
    (end_row, end_col): (u32, u32),
) -> Option<u32> {
    let label = layout.source_label("Mã hóa đơn")?;
    (start_row..=end_row).find(|&row| {
        (start_col..=end_col).any(|col| text_at(range, row, col).is_some_and(|t| t.trim() == label))
    })
}

/// Column of each field, keyed by the standard label the parser uses.
struct HeaderIndex {
    columns: HashMap<&'static str, u32>,
}

impl HeaderIndex {
    fn read(
        range: &Range<Data>,
        row: u32,
        start_col: u32,
        end_col: u32,
        layout: &InvoiceLayout,
    ) -> Self {
        let mut in_file: HashMap<String, u32> = HashMap::new();
        for col in start_col..=end_col {
            if let Some(name) = text_at(range, row, col) {
                in_file.entry(name.trim().to_string()).or_insert(col);
            }
        }
        let columns = layout
            .mapped()
            .filter_map(|(standard, label)| in_file.get(label).map(|&col| (standard, col)))
            .collect();
        Self { columns }
    }

    fn col(&self, name: &str) -> Option<u32> {
        self.columns.get(name).copied()
    }
}

fn text_at(range: &Range<Data>, row: u32, col: u32) -> Option<String> {
    range.get_value((row, col)).and_then(cell::string)
}

fn text_field(range: &Range<Data>, columns: &HeaderIndex, row: u32, name: &str) -> Option<String> {
    columns.col(name).and_then(|col| text_at(range, row, col))
}

fn amount_field(range: &Range<Data>, columns: &HeaderIndex, row: u32, name: &str) -> Option<i64> {
    columns
        .col(name)
        .and_then(|col| range.get_value((row, col)))
        .and_then(cell::integer)
}

fn decimal_field(
    range: &Range<Data>,
    columns: &HeaderIndex,
    row: u32,
    name: &str,
) -> Option<String> {
    columns
        .col(name)
        .and_then(|col| range.get_value((row, col)))
        .and_then(cell::decimal_text)
}

fn datetime_field(
    range: &Range<Data>,
    columns: &HeaderIndex,
    row: u32,
    name: &str,
) -> Option<chrono::NaiveDateTime> {
    columns
        .col(name)
        .and_then(|col| range.get_value((row, col)))
        .and_then(cell::datetime)
}

// ---------------------------------------------------------------------------
// Validation (DATA-010)
// ---------------------------------------------------------------------------

/// Columns without which an invoice line cannot be built.
const REQUIRED_COLUMNS: [&str; 4] = ["Mã hóa đơn", "Thời gian", "Tên hàng", "Số lượng"];
/// Values each data row must carry (the invoice code is checked separately).
const REQUIRED_VALUES: [&str; 3] = ["Thời gian", "Tên hàng", "Số lượng"];
const DATETIME_COLUMNS: [&str; 3] = ["Thời gian", "Thời gian tạo", "Ngày cập nhật"];
const DECIMAL_COLUMNS: [&str; 2] = ["Số lượng", "Giảm giá %"];
const AMOUNT_COLUMNS: [&str; 13] = [
    "Tổng tiền hàng",
    "Giảm giá hóa đơn",
    "Thu khác",
    "Khách cần trả",
    "Khách đã trả",
    "Tiền mặt",
    "Thẻ",
    "Ví",
    "Chuyển khoản",
    "Đơn giá",
    "Giảm giá",
    "Giá bán",
    "Thành tiền",
];

/// Opens an invoice-detail workbook and validates its first worksheet.
///
/// Never fails: an unreadable workbook yields a report with a
/// `FILE_UNREADABLE` error.
#[must_use]
pub fn validate_file(path: &Path) -> ValidationReport {
    let file_name = crate::persist::file_name_of(path);
    match read_first_sheet(path) {
        Ok((sheet, range)) => validate_range(&range, &sheet, &file_name),
        Err(error) => ValidationReport::unreadable(&file_name, &error.to_string()),
    }
}

/// Validates an already-loaded invoice-detail worksheet without importing it.
///
/// Reports every problem found, each located by sheet, 1-based row and source
/// column. Repeated header rows of one invoice are expected; a code whose
/// `Thời gian` differs between rows is only flagged for review, because no
/// duplicate-key rule has been approved yet.
#[must_use]
pub fn validate_range(range: &Range<Data>, sheet_name: &str, file_name: &str) -> ValidationReport {
    validate_range_with(range, sheet_name, file_name, &InvoiceLayout::builtin())
}

/// Validates a worksheet whose header labels follow `layout` (WF-003).
/// Messages name the label the profile expects in the file.
#[must_use]
pub fn validate_range_with(
    range: &Range<Data>,
    sheet_name: &str,
    file_name: &str,
    layout: &InvoiceLayout,
) -> ValidationReport {
    let mut report = ValidationReport::new(file_name, Some(sheet_name));
    report.file_date = parse_file_name_date(file_name).map(date_to_iso);

    let (Some((start_row, start_col)), Some((end_row, end_col))) = (range.start(), range.end())
    else {
        missing_header(&mut report, layout);
        return report;
    };

    let Some(header_row) = find_header(range, layout, (start_row, start_col), (end_row, end_col))
    else {
        missing_header(&mut report, layout);
        return report;
    };

    let columns = HeaderIndex::read(range, header_row, start_col, end_col, layout);
    let missing: Vec<&str> = REQUIRED_COLUMNS
        .into_iter()
        .filter(|name| columns.col(name).is_none())
        .map(|name| layout.source_label(name).unwrap_or(name))
        .collect();
    for name in &missing {
        report.push(
            Severity::Error,
            IssueCode::ColumnMissing,
            Some(excel_row(header_row)),
            Some(name),
            format!("Thiếu cột bắt buộc “{name}” trong dòng tiêu đề."),
        );
    }
    if !missing.is_empty() {
        return report;
    }

    let mut first_seen: HashMap<String, (i64, Option<chrono::NaiveDateTime>)> = HashMap::new();
    for row in (header_row + 1)..=end_row {
        let has_any =
            (start_col..=end_col).any(|col| range.get_value((row, col)).is_some_and(is_present));
        if !has_any {
            report.blank_rows += 1;
            continue;
        }

        let Some(code) = text_field(range, &columns, row, "Mã hóa đơn") else {
            report.push(
                Severity::Warning,
                IssueCode::RowWithoutKey,
                Some(excel_row(row)),
                Some("Mã hóa đơn"),
                "Dòng có dữ liệu nhưng thiếu “Mã hóa đơn”; dòng này sẽ không được nhập."
                    .to_string(),
            );
            continue;
        };

        report.data_rows += 1;
        validate_row(&mut report, range, &columns, row);
        check_repeated_code(&mut report, range, &columns, row, &code, &mut first_seen);
    }

    report
}

fn missing_header(report: &mut ValidationReport, layout: &InvoiceLayout) {
    let label = layout.source_label("Mã hóa đơn").unwrap_or("Mã hóa đơn");
    report.push(
        Severity::Error,
        IssueCode::HeaderMissing,
        None,
        None,
        format!(
            "Không tìm thấy dòng tiêu đề có cột “{label}”. Tệp có thể không phải \
             danh sách chi tiết hóa đơn KiotViet, hoặc cấu hình mapping không khớp."
        ),
    );
}

fn cell_at<'a>(
    range: &'a Range<Data>,
    columns: &HeaderIndex,
    row: u32,
    name: &str,
) -> Option<&'a Data> {
    columns
        .col(name)
        .and_then(|col| range.get_value((row, col)))
        .filter(|data| is_present(data))
}

fn validate_row(
    report: &mut ValidationReport,
    range: &Range<Data>,
    columns: &HeaderIndex,
    row: u32,
) {
    let at = Some(excel_row(row));

    for name in REQUIRED_VALUES {
        if cell_at(range, columns, row, name).is_none() {
            report.push(
                Severity::Error,
                IssueCode::RequiredValueMissing,
                at,
                Some(name),
                format!("Thiếu giá trị bắt buộc ở cột “{name}”."),
            );
        }
    }

    for name in DATETIME_COLUMNS {
        let Some(data) = cell_at(range, columns, row, name) else {
            continue;
        };
        match cell::datetime(data) {
            None => report.push(
                Severity::Error,
                IssueCode::InvalidValue,
                at,
                Some(name),
                format!(
                    "Giá trị “{}” ở cột “{name}” không đọc được thành ngày giờ.",
                    display(data)
                ),
            ),
            Some(dt) if name == "Thời gian" => check_business_date(report, at, dt),
            Some(_) => {}
        }
    }

    for name in DECIMAL_COLUMNS {
        if let Some(data) = cell_at(range, columns, row, name)
            && !is_plain_decimal(data)
        {
            report.push(
                Severity::Error,
                IssueCode::InvalidValue,
                at,
                Some(name),
                format!(
                    "Giá trị “{}” ở cột “{name}” không phải số thập phân hợp lệ.",
                    display(data)
                ),
            );
        }
    }

    for name in AMOUNT_COLUMNS {
        if let Some(data) = cell_at(range, columns, row, name)
            && !is_whole_amount(data)
        {
            report.push(
                Severity::Error,
                IssueCode::InvalidValue,
                at,
                Some(name),
                format!(
                    "Giá trị “{}” ở cột “{name}” không phải số tiền nguyên (VND).",
                    display(data)
                ),
            );
        }
    }
}

fn check_business_date(report: &mut ValidationReport, at: Option<i64>, dt: chrono::NaiveDateTime) {
    let Some(file_date) = report.file_date.clone() else {
        return;
    };
    // Source times are Vietnam wall-clock values, so their date is the UTC+7 day.
    let content_date = date_to_iso(dt.date());
    if content_date != file_date {
        report.push(
            Severity::Error,
            IssueCode::FileDateMismatch,
            at,
            Some("Thời gian"),
            format!(
                "Hóa đơn thuộc ngày {} nhưng tên tệp ghi ngày {}.",
                dmy(&content_date),
                dmy(&file_date)
            ),
        );
    }
}

fn check_repeated_code(
    report: &mut ValidationReport,
    range: &Range<Data>,
    columns: &HeaderIndex,
    row: u32,
    code: &str,
    first_seen: &mut HashMap<String, (i64, Option<chrono::NaiveDateTime>)>,
) {
    let time = cell_at(range, columns, row, "Thời gian").and_then(cell::datetime);
    match first_seen.get(code) {
        None => {
            first_seen.insert(code.to_string(), (excel_row(row), time));
        }
        Some((first_row, first_time)) if *first_time != time => {
            report.push(
                Severity::Warning,
                IssueCode::DuplicateKeyConflict,
                Some(excel_row(row)),
                Some("Thời gian"),
                format!(
                    "Mã hóa đơn “{code}” đã có ở dòng {first_row} với “Thời gian” khác. \
                     Cần kế toán xem lại: chưa có quy tắc nhận diện trùng được duyệt."
                ),
            );
        }
        Some(_) => {}
    }
}
