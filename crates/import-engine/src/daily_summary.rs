//! Parser for the `KiotViet` "end of day" report (`BAO CAO CUOI NGAY`).
//!
//! The sheet is not one row per date. It contains metadata, document-type
//! subtotals, payment-method subtotals, "Khác" rows, and per-document detail
//! rows. Column letters in the export are shifted by merged header cells, so
//! the mapping below was verified against the real file.

use std::path::Path;

use calamine::{Data, Range};

use crate::cell;
use crate::error::ImportError;
use crate::profile::{DailyField, DailyLayout};
use crate::time::{date_to_iso, parse_dmy_datetime, parse_file_name_date, to_vietnam_iso};
use crate::validation::{
    IssueCode, Severity, ValidationReport, display, dmy, excel_column, excel_row, is_plain_decimal,
    is_present, is_whole_amount,
};
use crate::workbook::read_first_sheet;

pub use crate::model::{PaymentMethod, RecordType};

/// One imported row of the end-of-day report.
#[derive(Debug, Clone, PartialEq)]
pub struct DailySummaryRow {
    pub report_date: String,
    pub payment_date: Option<String>,
    pub generated_at: Option<String>,
    pub branch_name: Option<String>,
    pub record_type: RecordType,
    pub payment_method: PaymentMethod,
    pub document_code: Option<String>,
    pub document_count: Option<i64>,
    pub quantity: Option<String>,
    pub gross_amount: Option<i64>,
    pub discount_amount: Option<i64>,
    pub net_revenue_amount: Option<i64>,
    pub other_income_amount: Option<i64>,
    pub vat_amount: Option<i64>,
    pub rounding_amount: Option<i64>,
    pub return_fee_amount: Option<i64>,
    pub paid_amount: Option<i64>,
    pub debt_amount: Option<i64>,
    /// Document rows only (`HD…`, `CHHD…`, `TH…`).
    pub customer_name: Option<String>,
    pub staff_name: Option<String>,
    /// `YYYY-MM-DDTHH:MM:SS+07:00`, document rows only.
    pub document_time: Option<String>,
    pub source_sheet: String,
    pub source_row: i64,
}

/// Opens a daily-summary workbook and parses its first worksheet.
///
/// # Errors
///
/// Returns [`ImportError`] when the workbook cannot be opened, the metadata
/// header is missing, or a required field cannot be read.
pub fn parse_file(path: &Path) -> Result<Vec<DailySummaryRow>, ImportError> {
    let (sheet, range) = read_first_sheet(path)?;
    parse_range(&range, &sheet)
}

/// Parses an already-loaded worksheet range. `sheet_name` is stored on every
/// row for traceability back to the source.
///
/// # Errors
///
/// Returns [`ImportError`] when the report header or `Ngày bán` metadata is
/// missing.
pub fn parse_range(
    range: &Range<Data>,
    sheet_name: &str,
) -> Result<Vec<DailySummaryRow>, ImportError> {
    parse_range_with(range, sheet_name, &DailyLayout::builtin())
}

/// Parses a worksheet with the columns of `layout` (WF-003).
///
/// # Errors
///
/// Returns [`ImportError`] when the report header or `Ngày bán` metadata is
/// missing.
pub fn parse_range_with(
    range: &Range<Data>,
    sheet_name: &str,
    layout: &DailyLayout,
) -> Result<Vec<DailySummaryRow>, ImportError> {
    let code_col = layout.code_column;
    let (start_row, _) = range
        .start()
        .ok_or(ImportError::Missing("worksheet data"))?;
    let (end_row, _) = range.end().ok_or(ImportError::Missing("worksheet data"))?;

    let header_row = find_header(range, layout, start_row, end_row)
        .ok_or(ImportError::Missing("Mã chứng từ"))?;

    let metadata = read_metadata(range, start_row, end_row, code_col)?;

    let mut rows = Vec::new();
    for row in (header_row + 1)..=end_row {
        let Some(code) = text_at(range, row, code_col) else {
            // Wrapped subtotal values (for example the discount printed on the
            // line below a subtotal) belong to the previous row.
            if let Some(last) = rows.last_mut() {
                merge_amounts(last, range, row, layout);
            }
            continue;
        };

        let (record_type, payment_method) = classify(&code);
        let is_detail = is_document_detail(&code);
        let quantity_col = if is_detail {
            layout.column(DailyField::QuantityDetail)
        } else {
            layout
                .columns(DailyField::QuantityAggregate)
                .iter()
                .copied()
                .find(|&col| text_at(range, row, col).is_some())
        };
        let amount = |field| {
            layout
                .column(field)
                .and_then(|col| amount_at(range, row, col))
        };
        let detail_text = |field| {
            layout
                .column(field)
                .filter(|_| is_detail)
                .and_then(|col| text_at(range, row, col))
        };
        let document_time = layout
            .column(DailyField::DocumentTime)
            .filter(|_| is_detail)
            .and_then(|col| range.get_value((row, col)))
            .and_then(cell::datetime)
            .map(to_vietnam_iso);

        rows.push(DailySummaryRow {
            report_date: metadata.report_date.clone(),
            payment_date: metadata.payment_date.clone(),
            generated_at: metadata.generated_at.clone(),
            branch_name: metadata.branch_name.clone(),
            record_type,
            payment_method,
            document_code: Some(code.clone()),
            document_count: document_count_from_label(&code),
            quantity: quantity_col.and_then(|col| decimal_at(range, row, col)),
            gross_amount: amount(DailyField::Gross),
            discount_amount: amount(DailyField::Discount),
            net_revenue_amount: amount(DailyField::NetRevenue),
            other_income_amount: amount(DailyField::OtherIncome),
            vat_amount: amount(DailyField::Vat),
            rounding_amount: amount(DailyField::Rounding),
            return_fee_amount: amount(DailyField::ReturnFee),
            paid_amount: amount(DailyField::Paid),
            debt_amount: amount(DailyField::Debt),
            customer_name: detail_text(DailyField::Customer),
            staff_name: detail_text(DailyField::Staff),
            document_time,
            source_sheet: sheet_name.to_string(),
            source_row: i64::from(row) + 1,
        });
    }

    Ok(rows)
}

struct Metadata {
    report_date: String,
    payment_date: Option<String>,
    generated_at: Option<String>,
    branch_name: Option<String>,
}

fn find_header(
    range: &Range<Data>,
    layout: &DailyLayout,
    start_row: u32,
    end_row: u32,
) -> Option<u32> {
    (start_row..=end_row).find(|&row| {
        text_at(range, row, layout.code_column).as_deref() == Some(layout.header_label.as_str())
    })
}

fn read_metadata(
    range: &Range<Data>,
    start_row: u32,
    end_row: u32,
    code_col: u32,
) -> Result<Metadata, ImportError> {
    let mut report_date = None;
    let mut payment_date = None;
    let mut generated_at = None;
    let mut branch_name = None;

    for row in start_row..=end_row {
        let Some(text) = text_at(range, row, code_col) else {
            continue;
        };

        if let Some(value) = after_label(&text, "Ngày lập:") {
            generated_at = parse_optional_datetime(value);
        } else if let Some(value) = after_label(&text, "Ngày bán:") {
            report_date = parse_optional_date(value);
        } else if let Some(value) = after_label(&text, "Ngày thanh toán:") {
            payment_date = parse_optional_date(value);
        } else if let Some(value) = after_label(&text, "Chi nhánh:") {
            let value = value.trim();
            branch_name = (!value.is_empty()).then(|| value.to_string());
        }
    }

    Ok(Metadata {
        report_date: report_date.ok_or(ImportError::Missing("Ngày bán"))?,
        payment_date,
        generated_at,
        branch_name,
    })
}

/// The report's "Ngày bán": its 0-based row, the text after the label and the
/// day, as [`read_metadata`] takes it.
pub(crate) fn sale_day(
    range: &Range<Data>,
    code_col: u32,
) -> Option<(u32, String, chrono::NaiveDateTime)> {
    let (start_row, _) = range.start()?;
    let (end_row, _) = range.end()?;
    let (row, text) = (start_row..=end_row).rev().find_map(|row| {
        let text = text_at(range, row, code_col)?;
        after_label(&text, "Ngày bán:").map(|value| (row, value.to_string()))
    })?;
    let day = parse_dmy_datetime(&text)?.date().and_hms_opt(0, 0, 0)?;
    Some((row, text, day))
}

/// The report's "Chi nhánh", as [`read_metadata`] takes it.
pub(crate) fn branch(range: &Range<Data>, code_col: u32) -> Option<String> {
    let (start_row, _) = range.start()?;
    let (end_row, _) = range.end()?;
    (start_row..=end_row).rev().find_map(|row| {
        let text = text_at(range, row, code_col)?;
        after_label(&text, "Chi nhánh:").map(str::to_string)
    })
}

fn after_label<'a>(value: &'a str, label: &str) -> Option<&'a str> {
    value
        .strip_prefix(label)
        .map(str::trim)
        .filter(|rest| !rest.is_empty())
}

fn parse_optional_date(value: &str) -> Option<String> {
    parse_dmy_datetime(value).map(|dt| date_to_iso(dt.date()))
}

fn parse_optional_datetime(value: &str) -> Option<String> {
    let dt = parse_dmy_datetime(value)?;
    if value.contains(':') {
        Some(to_vietnam_iso(dt))
    } else {
        Some(date_to_iso(dt.date()))
    }
}

fn classify(code: &str) -> (RecordType, PaymentMethod) {
    let code = code.trim();
    if code.starts_with("HD") {
        (RecordType::Invoice, PaymentMethod::All)
    } else if code.starts_with("CHHD") || code.starts_with("TH") {
        (RecordType::Return, PaymentMethod::All)
    } else if code.starts_with("Hóa đơn") {
        (RecordType::Invoice, PaymentMethod::All)
    } else if code.starts_with("Trả hàng") {
        (RecordType::Return, PaymentMethod::All)
    } else if code == "TM" {
        (RecordType::PaymentMethod, PaymentMethod::Cash)
    } else if code == "CK" {
        (RecordType::PaymentMethod, PaymentMethod::Transfer)
    } else if code == "Ví" {
        (RecordType::PaymentMethod, PaymentMethod::Wallet)
    } else if code == "Thẻ" {
        (RecordType::PaymentMethod, PaymentMethod::Card)
    } else if code == "Khác" {
        (RecordType::Other, PaymentMethod::Other)
    } else if code.contains("Vietcombank") || code.contains("Ngân hàng") {
        (RecordType::PaymentMethod, PaymentMethod::Transfer)
    } else {
        (RecordType::Other, PaymentMethod::Other)
    }
}

/// `true` for a per-document detail row (`HD…`, `CHHD…`, `TH…`) as opposed to
/// a subtotal or payment-method row.
#[must_use]
pub fn is_document_detail(code: &str) -> bool {
    let code = code.trim();
    code.starts_with("HD") || code.starts_with("CHHD") || code.starts_with("TH")
}

fn document_count_from_label(code: &str) -> Option<i64> {
    code.rsplit(':').next()?.trim().parse().ok()
}

fn merge_amounts(
    row: &mut DailySummaryRow,
    range: &Range<Data>,
    source_row: u32,
    layout: &DailyLayout,
) {
    for field in DailyField::AMOUNTS {
        let slot = match field {
            DailyField::Gross => &mut row.gross_amount,
            DailyField::Discount => &mut row.discount_amount,
            DailyField::NetRevenue => &mut row.net_revenue_amount,
            DailyField::OtherIncome => &mut row.other_income_amount,
            DailyField::Vat => &mut row.vat_amount,
            DailyField::Rounding => &mut row.rounding_amount,
            DailyField::ReturnFee => &mut row.return_fee_amount,
            DailyField::Paid => &mut row.paid_amount,
            DailyField::Debt => &mut row.debt_amount,
            DailyField::QuantityDetail
            | DailyField::QuantityAggregate
            | DailyField::Customer
            | DailyField::Staff
            | DailyField::DocumentTime => continue,
        };
        if slot.is_none() {
            *slot = layout
                .column(field)
                .and_then(|col| amount_at(range, source_row, col));
        }
    }
}

fn text_at(range: &Range<Data>, row: u32, col: u32) -> Option<String> {
    range.get_value((row, col)).and_then(cell::string)
}

fn amount_at(range: &Range<Data>, row: u32, col: u32) -> Option<i64> {
    range.get_value((row, col)).and_then(cell::integer)
}

fn decimal_at(range: &Range<Data>, row: u32, col: u32) -> Option<String> {
    range.get_value((row, col)).and_then(cell::decimal_text)
}

// ---------------------------------------------------------------------------
// Validation (DATA-010)
// ---------------------------------------------------------------------------

/// Opens an end-of-day workbook and validates its first worksheet.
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

/// Validates an already-loaded end-of-day worksheet without importing it.
///
/// The export has no header labels above its amount columns, so issues are
/// located by Excel column letter. A document code listed more than once is
/// not flagged: the real report lists some documents in two sections, and its
/// meaning is still open (DISC-009).
#[must_use]
pub fn validate_range(range: &Range<Data>, sheet_name: &str, file_name: &str) -> ValidationReport {
    validate_range_with(range, sheet_name, file_name, &DailyLayout::builtin())
}

/// Validates a worksheet against the columns of `layout` (WF-003). Besides
/// the cell checks, every header label the profile anchors must be found at
/// its cell: a column inserted by a new export layout is reported here
/// instead of being read from the wrong place.
#[must_use]
pub fn validate_range_with(
    range: &Range<Data>,
    sheet_name: &str,
    file_name: &str,
    layout: &DailyLayout,
) -> ValidationReport {
    let mut report = ValidationReport::new(file_name, Some(sheet_name));
    report.file_date = parse_file_name_date(file_name).map(date_to_iso);

    let (Some((start_row, _)), Some((end_row, end_col))) = (range.start(), range.end()) else {
        daily_missing_header(&mut report, layout);
        return report;
    };

    let Some(header_row) = find_header(range, layout, start_row, end_row) else {
        daily_missing_header(&mut report, layout);
        return report;
    };

    check_anchors(&mut report, range, layout, header_row, start_row, end_col);

    match read_metadata(range, start_row, end_row, layout.code_column) {
        Ok(metadata) => {
            if let Some(file_date) = report.file_date.clone()
                && metadata.report_date != file_date
            {
                report.push(
                    Severity::Error,
                    IssueCode::FileDateMismatch,
                    None,
                    None,
                    format!(
                        "“Ngày bán” trong báo cáo là {} nhưng tên tệp ghi ngày {}.",
                        dmy(&metadata.report_date),
                        dmy(&file_date)
                    ),
                );
            }
        }
        Err(_) => report.push(
            Severity::Error,
            IssueCode::RequiredValueMissing,
            None,
            Some(&excel_column(layout.code_column)),
            "Không tìm thấy “Ngày bán:” hợp lệ (dd/mm/yyyy) ở phần đầu báo cáo.".to_string(),
        ),
    }

    for row in (header_row + 1)..=end_row {
        let has_any = (0..=end_col).any(|col| range.get_value((row, col)).is_some_and(is_present));
        if !has_any {
            report.blank_rows += 1;
            continue;
        }
        let code = text_at(range, row, layout.code_column);
        if code.is_some() {
            report.data_rows += 1;
        }
        validate_daily_cells(&mut report, range, layout, row, code.as_deref());
    }

    report
}

fn daily_missing_header(report: &mut ValidationReport, layout: &DailyLayout) {
    report.push(
        Severity::Error,
        IssueCode::HeaderMissing,
        None,
        None,
        format!(
            "Không tìm thấy dòng tiêu đề “{}” ở cột {}. Tệp có thể không phải \
             báo cáo cuối ngày KiotViet, hoặc cấu hình mapping không khớp.",
            layout.header_label,
            excel_column(layout.code_column)
        ),
    );
}

/// Header labels sit on the header row or the row above it (`Doanh thu`,
/// `Phí trả hàng` are printed one row higher).
fn check_anchors(
    report: &mut ValidationReport,
    range: &Range<Data>,
    layout: &DailyLayout,
    header_row: u32,
    start_row: u32,
    end_col: u32,
) {
    let rows: Vec<u32> = if header_row > start_row {
        vec![header_row, header_row - 1]
    } else {
        vec![header_row]
    };
    let has_label = |col: u32, label: &str| {
        rows.iter()
            .any(|&row| text_at(range, row, col).is_some_and(|text| text.trim() == label))
    };

    for anchor in &layout.anchors {
        if has_label(anchor.header_column, &anchor.label) {
            continue;
        }
        let expected = format!(
            "{}{}",
            excel_column(anchor.header_column),
            excel_row(header_row)
        );
        let now = (0..=end_col)
            .find(|&col| has_label(col, &anchor.label))
            .map(|col| format!(" Tiêu đề này hiện nằm ở cột {}.", excel_column(col)))
            .unwrap_or_default();
        report.push(
            Severity::Error,
            IssueCode::ProfileHeaderMismatch,
            Some(excel_row(header_row)),
            Some(&excel_column(anchor.header_column)),
            format!(
                "Không thấy tiêu đề “{}” ở ô {expected} như cấu hình mapping \
                 (trường “{}” đọc ở cột {}).{now} Mẫu xuất KiotViet có thể đã đổi; \
                 kiểm tra lại cấu hình mapping trước khi nhập.",
                anchor.label,
                anchor.field.label(),
                excel_column(anchor.data_column),
            ),
        );
    }
}

fn validate_daily_cells(
    report: &mut ValidationReport,
    range: &Range<Data>,
    layout: &DailyLayout,
    row: u32,
    code: Option<&str>,
) {
    let present = |col: u32| range.get_value((row, col)).filter(|data| is_present(data));

    for col in DailyField::AMOUNTS
        .into_iter()
        .filter_map(|field| layout.column(field))
    {
        if let Some(data) = present(col)
            && !is_whole_amount(data)
        {
            let letter = excel_column(col);
            report.push(
                Severity::Error,
                IssueCode::InvalidValue,
                Some(excel_row(row)),
                Some(&letter),
                format!(
                    "Giá trị “{}” ở cột {letter} không phải số tiền nguyên (VND).",
                    display(data)
                ),
            );
        }
    }

    // Same column choice as `parse_range`: detail rows keep their quantity in K
    // (column H holds the document time there); subtotal rows use H or I.
    // Wrapped continuation rows carry no quantity.
    let quantity_columns: &[u32] = match code {
        Some(code) if is_document_detail(code) => layout.columns(DailyField::QuantityDetail),
        Some(_) => layout.columns(DailyField::QuantityAggregate),
        None => &[],
    };
    for &col in quantity_columns {
        if let Some(data) = present(col)
            && !is_plain_decimal(data)
        {
            let letter = excel_column(col);
            report.push(
                Severity::Error,
                IssueCode::InvalidValue,
                Some(excel_row(row)),
                Some(&letter),
                format!(
                    "Giá trị “{}” ở cột {letter} không phải số lượng hợp lệ.",
                    display(data)
                ),
            );
        }
    }
}
