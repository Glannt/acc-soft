//! Errors surfaced while reading `KiotViet` workbooks.

use std::fmt;

/// A recoverable import failure.
#[derive(Debug)]
pub enum ImportError {
    /// The workbook could not be opened or read.
    Spreadsheet(String),
    /// A required header label or metadata field was not found.
    Missing(&'static str),
    /// A cell held a value that could not be interpreted.
    Invalid { field: &'static str, value: String },
    /// The `d.m.yy` date in the file name differs from the business day found
    /// in the workbook content (both are Vietnam-local `YYYY-MM-DD`).
    FileDateMismatch {
        file_date: String,
        content_date: String,
    },
}

impl ImportError {
    /// Stable machine-readable code (part of the UI/support contract).
    #[must_use]
    pub fn code(&self) -> &'static str {
        match self {
            Self::Spreadsheet(_) => "IMPORT_SPREADSHEET_UNREADABLE",
            Self::Missing(_) => "IMPORT_REQUIRED_FIELD_MISSING",
            Self::Invalid { .. } => "IMPORT_INVALID_VALUE",
            Self::FileDateMismatch { .. } => "IMPORT_FILE_DATE_MISMATCH",
        }
    }
}

impl fmt::Display for ImportError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Spreadsheet(message) => write!(f, "spreadsheet error: {message}"),
            Self::Missing(field) => write!(f, "missing required field: {field}"),
            Self::Invalid { field, value } => {
                write!(f, "invalid value for {field}: {value:?}")
            }
            Self::FileDateMismatch {
                file_date,
                content_date,
            } => write!(
                f,
                "file name date {file_date} does not match workbook date {content_date}"
            ),
        }
    }
}

impl std::error::Error for ImportError {}

impl From<calamine::Error> for ImportError {
    fn from(error: calamine::Error) -> Self {
        Self::Spreadsheet(error.to_string())
    }
}

impl From<std::io::Error> for ImportError {
    fn from(error: std::io::Error) -> Self {
        Self::Spreadsheet(error.to_string())
    }
}
