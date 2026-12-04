//! FOUND-008 — every error exposes a stable, machine-readable code
//! (AGENTS.md §10 "Use explicit error types and stable error codes").
//! These strings are part of the UI/support contract: never rename them.

use std::collections::HashSet;

use import_engine::ImportError;
use import_engine::persist::PersistError;
use import_engine::validation::ValidationReport;

fn all_errors() -> Vec<(PersistError, &'static str)> {
    vec![
        (
            PersistError::Validation(ValidationReport::new("a.xlsx", None)),
            "IMPORT_VALIDATION_FAILED",
        ),
        (
            PersistError::Import(ImportError::Spreadsheet("bad".to_string())),
            "IMPORT_SPREADSHEET_UNREADABLE",
        ),
        (
            PersistError::Import(ImportError::Missing("Ngày bán")),
            "IMPORT_REQUIRED_FIELD_MISSING",
        ),
        (
            PersistError::Import(ImportError::Invalid {
                field: "business date",
                value: "x".to_string(),
            }),
            "IMPORT_INVALID_VALUE",
        ),
        (
            PersistError::Import(ImportError::FileDateMismatch {
                file_date: "2026-12-04".to_string(),
                content_date: "2026-12-03".to_string(),
            }),
            "IMPORT_FILE_DATE_MISMATCH",
        ),
        (
            PersistError::Sqlite(rusqlite::Error::InvalidQuery),
            "DATABASE_ERROR",
        ),
        (
            PersistError::Io(std::io::Error::other("disk")),
            "FILE_IO_ERROR",
        ),
    ]
}

#[test]
fn each_error_has_its_documented_stable_code() {
    for (error, expected) in all_errors() {
        assert_eq!(error.code(), expected, "{error:?}");
    }
}

#[test]
fn an_import_error_keeps_its_own_code_inside_a_persist_error() {
    let inner = ImportError::Missing("Mã hóa đơn");
    let code = inner.code();
    assert_eq!(PersistError::Import(inner).code(), code);
}

#[test]
fn codes_are_unique_upper_snake_case() {
    let codes: Vec<&str> = all_errors().iter().map(|(error, _)| error.code()).collect();
    let unique: HashSet<&str> = codes.iter().copied().collect();
    assert_eq!(unique.len(), codes.len(), "duplicate code in {codes:?}");
    for code in codes {
        assert!(
            code.chars().all(|c| c.is_ascii_uppercase() || c == '_'),
            "not UPPER_SNAKE_CASE: {code}"
        );
    }
}
