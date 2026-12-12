//! File identity helpers shared by the workbook readers and the workflow.
//!
//! The import ledger these helpers once fed (`import_batch`, `source_file`,
//! `invoice`, …) was dropped by CR-011: the workflow reads Excel files
//! directly and records each file's name and SHA-256 with the run.

use std::fmt;
use std::path::Path;

use sha2::{Digest, Sha256};

use crate::error::ImportError;
use crate::time::{date_to_iso, parse_file_name_date, vietnam_business_date};
use crate::validation::{Severity, ValidationReport};

/// Failure while persisting an import.
#[derive(Debug)]
pub enum PersistError {
    /// Validation found errors; nothing was written (DATA-010).
    Validation(ValidationReport),
    Import(ImportError),
    Sqlite(rusqlite::Error),
    Io(std::io::Error),
    /// The active source profile cannot be loaded (WF-003).
    Profile(crate::profile_store::ProfileStoreError),
}

impl PersistError {
    /// Stable machine-readable code (part of the UI/support contract).
    /// An import error keeps its own, more specific code.
    #[must_use]
    pub fn code(&self) -> &'static str {
        match self {
            Self::Validation(_) => "IMPORT_VALIDATION_FAILED",
            Self::Import(error) => error.code(),
            Self::Sqlite(_) => "DATABASE_ERROR",
            Self::Io(_) => "FILE_IO_ERROR",
            Self::Profile(error) => error.code(),
        }
    }
}

impl fmt::Display for PersistError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Validation(report) => {
                write!(
                    f,
                    "validation failed with {} error(s)",
                    report.error_count()
                )?;
                if let Some(issue) = report
                    .issues
                    .iter()
                    .find(|issue| issue.severity == Severity::Error)
                {
                    write!(f, ": {}", issue.message)?;
                }
                Ok(())
            }
            Self::Import(error) => write!(f, "{error}"),
            Self::Sqlite(error) => write!(f, "database error: {error}"),
            Self::Io(error) => write!(f, "file error: {error}"),
            Self::Profile(error) => write!(f, "{error}"),
        }
    }
}

impl std::error::Error for PersistError {}

impl From<ImportError> for PersistError {
    fn from(error: ImportError) -> Self {
        Self::Import(error)
    }
}

impl From<rusqlite::Error> for PersistError {
    fn from(error: rusqlite::Error) -> Self {
        Self::Sqlite(error)
    }
}

impl From<crate::profile_store::ProfileStoreError> for PersistError {
    fn from(error: crate::profile_store::ProfileStoreError) -> Self {
        Self::Profile(error)
    }
}

impl From<std::io::Error> for PersistError {
    fn from(error: std::io::Error) -> Self {
        Self::Io(error)
    }
}

/// Maps the `d.m.yy` date in `file_name` to a business day and checks that
/// every content date falls on that same Vietnam-local day.
///
/// Content dates may be date-only (`YYYY-MM-DD`) or timestamps with an offset;
/// timestamps are compared on their `UTC+7` calendar day, never their UTC day.
/// Returns the file date, or `None` when the name carries no date.
///
/// # Errors
///
/// Returns [`ImportError::FileDateMismatch`] for the first content date that
/// belongs to another day, and [`ImportError::Invalid`] for a content date
/// that cannot be read.
pub fn check_file_date<'a>(
    file_name: &str,
    content_dates: impl IntoIterator<Item = &'a str>,
) -> Result<Option<String>, ImportError> {
    let Some(file_date) = parse_file_name_date(file_name).map(date_to_iso) else {
        return Ok(None);
    };

    for value in content_dates {
        let content_date = vietnam_business_date(value).ok_or_else(|| ImportError::Invalid {
            field: "business date",
            value: value.to_string(),
        })?;
        if content_date != file_date {
            return Err(ImportError::FileDateMismatch {
                file_date,
                content_date,
            });
        }
    }

    Ok(Some(file_date))
}

/// The file name of `path` (without directories), never the full path.
#[must_use]
pub fn file_name_of(path: &Path) -> String {
    path.file_name()
        .map(|name| name.to_string_lossy().into_owned())
        .unwrap_or_default()
}

/// SHA-256 (lowercase hex) of a file's bytes.
///
/// # Errors
///
/// Returns [`PersistError`] when the file cannot be read.
pub fn file_sha256(path: &Path) -> Result<String, PersistError> {
    let mut hasher = Sha256::new();
    hasher.update(std::fs::read(path)?);
    Ok(format!("{:x}", hasher.finalize()))
}
