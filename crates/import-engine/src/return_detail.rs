//! `KiotViet` returns list export (`TRẢ HÀNG`), WF-060 first part.
//!
//! Standard export: the owner's `DanhSachChiTietTraHang` file of 05/12/2026,
//! one row per returned product (return-level values repeat on each line).
//! Only the workbook is checked here: header labels per the profile, required
//! values, money cells and times. Import into the ledger and the comparison
//! with the end-of-day report are separate tasks (WF-060, WF-062).

use std::collections::HashMap;
use std::path::Path;

use calamine::{Data, Range};

use crate::cell;
use crate::profile::{InvoiceLayout, return_field_catalog};
use crate::time::{date_to_iso, parse_file_name_date};
use crate::validation::{
    IssueCode, Severity, ValidationReport, display, dmy, excel_row, is_present, is_whole_amount,
};
use crate::workbook::read_first_sheet;

const AMOUNTS: [&str; 15] = [
    "Tổng tiền hàng trả",
    "Giảm giá phiếu trả",
    "Tổng sau giảm giá",
    "Thu khác hoàn lại",
    "Phí trả hàng",
    "Cần trả khách",
    "Đã trả khách",
    "Tiền mặt",
    "Thẻ",
    "Chuyển khoản",
    "Ví",
    "Giá bán",
    "Giảm giá",
    "Giá nhập lại",
    "Giảm thuế hoàn lại",
];
const TIMES: [&str; 2] = ["Thời gian", "Thời gian tạo"];

fn text_at(range: &Range<Data>, row: u32, col: u32) -> Option<String> {
    range.get_value((row, col)).and_then(cell::string)
}

/// Opens a returns workbook and checks its first worksheet.
#[must_use]
pub fn validate_file(path: &Path, layout: &InvoiceLayout) -> ValidationReport {
    let file_name = crate::persist::file_name_of(path);
    match read_first_sheet(path) {
        Ok((sheet, range)) => validate_range_with(&range, &sheet, &file_name, layout),
        Err(error) => ValidationReport::unreadable(&file_name, &error.to_string()),
    }
}

/// Checks a returns worksheet against `layout` without importing it.
///
/// A required column missing from the export is an error; an optional one is
/// a warning (that field will simply not be read).
#[must_use]
pub fn validate_range_with(
    range: &Range<Data>,
    sheet_name: &str,
    file_name: &str,
    layout: &InvoiceLayout,
) -> ValidationReport {
    let mut report = ValidationReport::new(file_name, Some(sheet_name));
    report.file_date = parse_file_name_date(file_name).map(date_to_iso);
    let code_label = layout.source_label("Mã trả hàng").unwrap_or("Mã trả hàng");

    let (Some((start_row, start_col)), Some((end_row, end_col))) = (range.start(), range.end())
    else {
        missing_header(&mut report, code_label);
        return report;
    };
    let Some(header_row) = (start_row..=end_row).find(|&row| {
        (start_col..=end_col)
            .any(|col| text_at(range, row, col).is_some_and(|t| t.trim() == code_label))
    }) else {
        missing_header(&mut report, code_label);
        return report;
    };

    let mut in_file: HashMap<String, u32> = HashMap::new();
    for col in start_col..=end_col {
        if let Some(label) = text_at(range, header_row, col) {
            in_file.entry(label.trim().to_string()).or_insert(col);
        }
    }
    let mut columns: HashMap<&'static str, u32> = HashMap::new();
    let mut required_missing = false;
    for spec in return_field_catalog() {
        let Some(label) = layout.source_label(spec.label) else {
            continue;
        };
        if let Some(&col) = in_file.get(label) {
            columns.insert(spec.label, col);
        } else {
            required_missing |= spec.required;
            report.push(
                if spec.required {
                    Severity::Error
                } else {
                    Severity::Warning
                },
                IssueCode::ColumnMissing,
                Some(excel_row(header_row)),
                Some(label),
                if spec.required {
                    format!("Thiếu cột bắt buộc “{label}” trong dòng tiêu đề.")
                } else {
                    format!("Không có cột “{label}” trong tệp; trường này sẽ không được đọc.")
                },
            );
        }
    }
    if required_missing {
        return report;
    }

    let code_col = columns["Mã trả hàng"];
    for row in (header_row + 1)..=end_row {
        if !(start_col..=end_col).any(|col| range.get_value((row, col)).is_some_and(is_present)) {
            report.blank_rows += 1;
            continue;
        }
        if text_at(range, row, code_col).is_none() {
            report.push(
                Severity::Warning,
                IssueCode::RowWithoutKey,
                Some(excel_row(row)),
                Some(code_label),
                format!("Dòng có dữ liệu nhưng thiếu “{code_label}”; dòng này sẽ không được đọc."),
            );
            continue;
        }
        report.data_rows += 1;
        check_row(&mut report, range, &columns, layout, row);
    }
    report
}

fn check_row(
    report: &mut ValidationReport,
    range: &Range<Data>,
    columns: &HashMap<&'static str, u32>,
    layout: &InvoiceLayout,
    row: u32,
) {
    let at = Some(excel_row(row));
    let value = |standard: &str| {
        columns
            .get(standard)
            .and_then(|&col| range.get_value((row, col)))
            .filter(|data| is_present(data))
    };
    let label = |standard: &'static str| layout.source_label(standard).unwrap_or(standard);

    match value("Thời gian") {
        None => report.push(
            Severity::Error,
            IssueCode::RequiredValueMissing,
            at,
            Some(label("Thời gian")),
            format!("Thiếu giá trị bắt buộc ở cột “{}”.", label("Thời gian")),
        ),
        Some(data) => {
            if let (Some(dt), Some(file_date)) = (cell::datetime(data), report.file_date.clone()) {
                let content_date = date_to_iso(dt.date());
                if content_date != file_date {
                    report.push(
                        Severity::Error,
                        IssueCode::FileDateMismatch,
                        at,
                        Some(label("Thời gian")),
                        format!(
                            "Đơn trả thuộc ngày {} nhưng tên tệp ghi ngày {}.",
                            dmy(&content_date),
                            dmy(&file_date)
                        ),
                    );
                }
            }
        }
    }
    for standard in TIMES {
        if let Some(data) = value(standard)
            && cell::datetime(data).is_none()
        {
            report.push(
                Severity::Error,
                IssueCode::InvalidValue,
                at,
                Some(label(standard)),
                format!(
                    "Giá trị “{}” ở cột “{}” không đọc được thành ngày giờ.",
                    display(data),
                    label(standard)
                ),
            );
        }
    }
    for standard in AMOUNTS {
        if let Some(data) = value(standard)
            && !is_whole_amount(data)
        {
            report.push(
                Severity::Error,
                IssueCode::InvalidValue,
                at,
                Some(label(standard)),
                format!(
                    "Giá trị “{}” ở cột “{}” không phải số tiền nguyên (VND).",
                    display(data),
                    label(standard)
                ),
            );
        }
    }
}

fn missing_header(report: &mut ValidationReport, code_label: &str) {
    report.push(
        Severity::Error,
        IssueCode::HeaderMissing,
        None,
        None,
        format!(
            "Không tìm thấy dòng tiêu đề có cột “{code_label}”. Tệp có thể không phải danh sách \
             trả hàng KiotViet, hoặc cấu hình mapping không khớp."
        ),
    );
}
