//! Validation report produced before an import (DATA-010, FR-IMPORT-003).
//!
//! Validation only describes what is wrong with a workbook. It never edits the
//! source file and never decides accounting meaning: an `Error` blocks the
//! import, a `Warning` is shown for review but does not block it.

use calamine::Data;

use crate::cell;

/// How serious an issue is.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum Severity {
    /// The workbook cannot be imported until this is fixed.
    Error,
    /// The import can proceed, but a person should review this.
    Warning,
}

impl Severity {
    #[must_use]
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Error => "ERROR",
            Self::Warning => "WARNING",
        }
    }
}

/// Machine-readable kind of a validation issue.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum IssueCode {
    FileUnreadable,
    HeaderMissing,
    ColumnMissing,
    RequiredValueMissing,
    InvalidValue,
    FileDateMismatch,
    RowWithoutKey,
    DuplicateKeyConflict,
    /// Same content (SHA-256) as a completed import (DATA-011).
    DuplicateFile,
    /// Same file name as a completed import, but different content.
    FileNameReused,
    /// A completed import of the same file type already covers this day.
    PeriodAlreadyImported,
    /// Invoice codes that already exist in the ledger from another import.
    InvoiceCodeAlreadyImported,
    /// A header label the source profile anchors is not where it should be:
    /// the export layout changed (WF-003).
    ProfileHeaderMismatch,
}

impl IssueCode {
    #[must_use]
    pub fn as_str(self) -> &'static str {
        match self {
            Self::FileUnreadable => "FILE_UNREADABLE",
            Self::HeaderMissing => "HEADER_MISSING",
            Self::ColumnMissing => "COLUMN_MISSING",
            Self::RequiredValueMissing => "REQUIRED_VALUE_MISSING",
            Self::InvalidValue => "INVALID_VALUE",
            Self::FileDateMismatch => "FILE_DATE_MISMATCH",
            Self::RowWithoutKey => "ROW_WITHOUT_KEY",
            Self::DuplicateKeyConflict => "DUPLICATE_KEY_CONFLICT",
            Self::DuplicateFile => "DUPLICATE_FILE",
            Self::FileNameReused => "FILE_NAME_REUSED",
            Self::PeriodAlreadyImported => "PERIOD_ALREADY_IMPORTED",
            Self::InvoiceCodeAlreadyImported => "INVOICE_CODE_ALREADY_IMPORTED",
            Self::ProfileHeaderMismatch => "PROFILE_HEADER_MISMATCH",
        }
    }
}

/// One located problem. `row` is the 1-based Excel row number; `column` is the
/// source header label when the export has one, otherwise the Excel letter.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ValidationIssue {
    pub severity: Severity,
    pub code: IssueCode,
    pub sheet: Option<String>,
    pub row: Option<i64>,
    pub column: Option<String>,
    /// Vietnamese explanation shown to the accountant.
    pub message: String,
}

/// Everything found while checking one workbook.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ValidationReport {
    pub file_name: String,
    pub sheet: Option<String>,
    /// Rows that carry a record key and will be imported.
    pub data_rows: usize,
    /// Completely empty rows below the header.
    pub blank_rows: usize,
    /// Business day read from the `d.m.yy` token in the file name.
    pub file_date: Option<String>,
    pub issues: Vec<ValidationIssue>,
}

impl ValidationReport {
    #[must_use]
    pub fn new(file_name: &str, sheet: Option<&str>) -> Self {
        Self {
            file_name: file_name.to_string(),
            sheet: sheet.map(str::to_string),
            data_rows: 0,
            blank_rows: 0,
            file_date: None,
            issues: Vec::new(),
        }
    }

    /// A report for a workbook that could not be opened at all.
    #[must_use]
    pub fn unreadable(file_name: &str, reason: &str) -> Self {
        let mut report = Self::new(file_name, None);
        report.push(
            Severity::Error,
            IssueCode::FileUnreadable,
            None,
            None,
            format!("Không đọc được tệp Excel: {reason}"),
        );
        report
    }

    /// Records an issue on this report's sheet.
    pub fn push(
        &mut self,
        severity: Severity,
        code: IssueCode,
        row: Option<i64>,
        column: Option<&str>,
        message: String,
    ) {
        self.issues.push(ValidationIssue {
            severity,
            code,
            sheet: self.sheet.clone(),
            row,
            column: column.map(str::to_string),
            message,
        });
    }

    #[must_use]
    pub fn error_count(&self) -> usize {
        self.count(Severity::Error)
    }

    #[must_use]
    pub fn warning_count(&self) -> usize {
        self.count(Severity::Warning)
    }

    /// `true` when no issue blocks the import.
    #[must_use]
    pub fn is_importable(&self) -> bool {
        self.error_count() == 0
    }

    fn count(&self, severity: Severity) -> usize {
        self.issues
            .iter()
            .filter(|issue| issue.severity == severity)
            .count()
    }
}

/// 1-based Excel row number of a 0-based range row.
#[must_use]
pub fn excel_row(row: u32) -> i64 {
    i64::from(row) + 1
}

/// Excel column letters for a 0-based column index (`0` → `A`, `27` → `AB`).
#[must_use]
pub fn excel_column(col: u32) -> String {
    let mut n = col + 1;
    let mut letters = Vec::new();
    while n > 0 {
        let rem = (n - 1) % 26;
        letters.push(char::from(b'A' + u8::try_from(rem).unwrap_or(0)));
        n = (n - 1) / 26;
    }
    letters.iter().rev().collect()
}

/// `dd/mm/yyyy` for an ISO `YYYY-MM-DD` date, used in messages.
#[must_use]
pub fn dmy(iso_date: &str) -> String {
    let mut parts = iso_date.splitn(3, '-');
    match (parts.next(), parts.next(), parts.next()) {
        (Some(year), Some(month), Some(day)) => format!("{day}/{month}/{year}"),
        _ => iso_date.to_string(),
    }
}

/// `dd/mm/yyyy HH:MM` for a stored `YYYY-MM-DDTHH:MM:SS…+07:00` timestamp.
/// The stored value is already Vietnam time, so no conversion happens here.
#[must_use]
pub fn dmy_hm(iso_timestamp: &str) -> String {
    match (iso_timestamp.get(..10), iso_timestamp.get(11..16)) {
        (Some(date), Some(time)) => format!("{} {time}", dmy(date)),
        _ => iso_timestamp.to_string(),
    }
}

/// A cell that holds something, as opposed to an empty or whitespace cell.
#[must_use]
pub fn is_present(data: &Data) -> bool {
    matches!(data, Data::Error(_)) || cell::string(data).is_some()
}

/// How a cell value is shown in a message.
#[must_use]
pub fn display(data: &Data) -> String {
    match data {
        Data::Error(error) => format!("#{error:?}"),
        other => cell::string(other).unwrap_or_default(),
    }
}

/// `true` when a present cell is a whole-number money amount.
///
/// Fractional floats are rejected rather than rounded, because every
/// `KiotViet` amount is in whole `VND` minor units.
#[must_use]
pub fn is_whole_amount(data: &Data) -> bool {
    match data {
        Data::Float(value) => value.is_finite() && value.fract() == 0.0,
        other => cell::integer(other).is_some(),
    }
}

/// `true` when a present cell is a plain decimal such as `1`, `1.25` or `-3`.
#[must_use]
pub fn is_plain_decimal(data: &Data) -> bool {
    match data {
        Data::Int(_) => true,
        Data::Float(value) => value.is_finite(),
        Data::String(value) => {
            let value = value.trim();
            let digits = value.strip_prefix('-').unwrap_or(value);
            let all_digits =
                |part: &str| !part.is_empty() && part.chars().all(|c| c.is_ascii_digit());
            match digits.split_once('.') {
                None => all_digits(digits),
                Some((whole, fraction)) => all_digits(whole) && all_digits(fraction),
            }
        }
        _ => false,
    }
}
