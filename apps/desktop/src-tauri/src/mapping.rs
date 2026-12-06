//! Commands for the mapping settings (WF-003): which column of each export
//! holds which field, and which fields of the two exports are compared.

use std::path::PathBuf;

use audit_core::reconcile_profile::{
    DetailField, MAX_PAIRS, RESERVED_CODES, ReconcileProfile, ReportField,
};
use audit_core::repository;
use import_engine::daily_summary;
use import_engine::invoice_detail;
use import_engine::persist::file_name_of;
use import_engine::profile::{
    DailyField, DailyProfile, INVOICE_FIELDS, InvoiceFieldSpec, InvoiceProfile, ReturnProfile,
    SOURCE_CODE_DEFAULTS, SourceCodes, return_field_catalog,
};
use import_engine::profile_store::{
    self, ProfileKind, ProfileStoreError, StoredProfile, save_daily, save_invoice, save_return,
    save_source_codes,
};
use import_engine::return_detail;
use import_engine::validation::ValidationReport;
use import_engine::workbook::{header_labels, read_first_sheet};
use rusqlite::Connection;
use serde::de::DeserializeOwned;
use serde_json::Value;
use tauri::State;

use crate::AppState;
use crate::commands::{CommandError, lock_database, report_view};
use crate::views::{
    FieldView, HeaderCellView, MappingCatalogView, MappingView, ProfileSetView, ProfileVersionView,
    SourceKindView, ValidationReportView, WorkbookHeadersView,
};

fn parse_kind(kind: &str) -> Result<ProfileKind, CommandError> {
    match kind {
        "DAILY_SUMMARY" => Ok(ProfileKind::DailySummary),
        "INVOICE_DETAIL" => Ok(ProfileKind::InvoiceDetail),
        "RECONCILE" => Ok(ProfileKind::Reconcile),
        "RETURN_DETAIL" => Ok(ProfileKind::ReturnDetail),
        "SOURCE_CODES" => Ok(ProfileKind::SourceCodes),
        _ => Err(CommandError {
            code: "INVALID_INPUT",
            message: format!("Loại cấu hình không hợp lệ: “{kind}”."),
        }),
    }
}

fn store_error(error: &ProfileStoreError) -> CommandError {
    match error {
        ProfileStoreError::Sqlite(inner) => {
            CommandError::database("Không đọc/ghi được cấu hình mapping", inner)
        }
        ProfileStoreError::Invalid(details) => CommandError {
            code: error.code(),
            message: details
                .iter()
                .map(|detail| detail.message.as_str())
                .collect::<Vec<_>>()
                .join("\n"),
        },
        _ => CommandError {
            code: error.code(),
            message: error.to_string(),
        },
    }
}

/// A definition that does not fit the profile's shape at all.
fn shape_error(error: &serde_json::Error) -> CommandError {
    CommandError {
        code: "PROFILE_INVALID",
        message: format!("Cấu hình không đúng cấu trúc: {error}"),
    }
}

fn parse<T: DeserializeOwned>(definition: Value) -> Result<T, CommandError> {
    serde_json::from_value(definition).map_err(|error| shape_error(&error))
}

fn version_view(stored: StoredProfile) -> ProfileVersionView {
    ProfileVersionView {
        version: stored.version,
        definition: stored.definition,
        note: stored.note,
        created_at: stored.created_at,
    }
}

/// Stored definitions round-tripped through their type, so fields added
/// after a version was saved (e.g. `return_pairing`) reach the UI with their
/// built-in value. A definition this build cannot read is passed as stored.
fn normalized(kind: ProfileKind, definition: Value) -> Value {
    fn through<T: DeserializeOwned + serde::Serialize>(definition: Value) -> Value {
        match serde_json::from_value::<T>(definition.clone()) {
            Ok(typed) => serde_json::to_value(typed).unwrap_or(definition),
            Err(_) => definition,
        }
    }
    match kind {
        ProfileKind::DailySummary => through::<DailyProfile>(definition),
        ProfileKind::InvoiceDetail => through::<InvoiceProfile>(definition),
        ProfileKind::Reconcile => through::<ReconcileProfile>(definition),
        ProfileKind::ReturnDetail => through::<ReturnProfile>(definition),
        ProfileKind::SourceCodes => through::<SourceCodes>(definition),
    }
}

fn profile_set(conn: &Connection, kind: ProfileKind) -> Result<ProfileSetView, CommandError> {
    let history: Vec<ProfileVersionView> = profile_store::history(conn, kind)
        .map_err(|error| CommandError::database("Không đọc được cấu hình mapping", &error))?
        .into_iter()
        .map(|stored| {
            let mut view = version_view(stored);
            view.definition = normalized(kind, view.definition);
            view
        })
        .collect();
    let Some(newest) = history.first() else {
        return Err(CommandError {
            code: "PROFILE_CORRUPT",
            message: format!("Chưa có cấu hình mapping {}.", kind.as_str()),
        });
    };
    let active = ProfileVersionView {
        version: newest.version,
        definition: newest.definition.clone(),
        note: newest.note.clone(),
        created_at: newest.created_at.clone(),
    };
    Ok(ProfileSetView {
        kind: kind.as_str(),
        active,
        history,
    })
}

fn field(
    key: &'static str,
    label: &'static str,
    description: &'static str,
    required: bool,
) -> FieldView {
    FieldView {
        key,
        label,
        description,
        required,
        level: "",
    }
}

fn spec_view(spec: &InvoiceFieldSpec) -> FieldView {
    FieldView {
        key: spec.key,
        label: spec.label,
        description: "",
        required: spec.required,
        level: spec.level,
    }
}

fn catalog() -> MappingCatalogView {
    MappingCatalogView {
        daily_fields: DailyField::ALL
            .into_iter()
            .map(|f| field(f.as_str(), f.label(), f.description(), f.is_required()))
            .collect(),
        invoice_fields: INVOICE_FIELDS.iter().map(spec_view).collect(),
        return_fields: return_field_catalog().iter().map(spec_view).collect(),
        source_kinds: SOURCE_CODE_DEFAULTS
            .iter()
            .map(|(kind, code, name)| SourceKindView {
                kind,
                default_code: code,
                name,
            })
            .collect(),
        report_fields: ReportField::ALL
            .into_iter()
            .map(|f| field(f.as_str(), f.label(), f.description(), false))
            .collect(),
        detail_fields: DetailField::ALL
            .into_iter()
            .map(|f| field(f.as_str(), f.label(), f.description(), false))
            .collect(),
        reserved_codes: RESERVED_CODES.to_vec(),
        max_pairs: MAX_PAIRS,
    }
}

fn mapping(conn: &Connection) -> Result<MappingView, CommandError> {
    Ok(MappingView {
        daily: profile_set(conn, ProfileKind::DailySummary)?,
        invoice: profile_set(conn, ProfileKind::InvoiceDetail)?,
        reconcile: profile_set(conn, ProfileKind::Reconcile)?,
        returns: profile_set(conn, ProfileKind::ReturnDetail)?,
        source_codes: profile_set(conn, ProfileKind::SourceCodes)?,
        catalog: catalog(),
    })
}

/// Every mapping profile (active + history) and the field catalog.
#[tauri::command]
pub fn get_mapping(state: State<'_, AppState>) -> Result<MappingView, CommandError> {
    let database = lock_database(&state)?;
    mapping(&database.conn)
}

/// Validates and saves a new version of one profile. Imports and audit runs
/// from now on use it; earlier imports and runs keep the version they used.
#[tauri::command]
pub fn save_mapping(
    kind: String,
    definition: Value,
    note: Option<String>,
    state: State<'_, AppState>,
) -> Result<MappingView, CommandError> {
    let kind = parse_kind(&kind)?;
    let database = lock_database(&state)?;
    let conn = &database.conn;
    let note = note.as_deref();
    let saved = match kind {
        ProfileKind::DailySummary => save_daily(conn, &parse::<DailyProfile>(definition)?, note),
        ProfileKind::InvoiceDetail => {
            save_invoice(conn, &parse::<InvoiceProfile>(definition)?, note)
        }
        ProfileKind::Reconcile => {
            repository::save_reconcile(conn, &parse::<ReconcileProfile>(definition)?, note)
        }
        ProfileKind::ReturnDetail => save_return(conn, &parse::<ReturnProfile>(definition)?, note),
        ProfileKind::SourceCodes => {
            save_source_codes(conn, &parse::<SourceCodes>(definition)?, note)
        }
    };
    saved.map_err(|error| store_error(&error))?;
    mapping(conn)
}

fn invalid_profile(details: &[import_engine::profile::ProfileError]) -> CommandError {
    store_error(&ProfileStoreError::Invalid(details.to_vec()))
}

/// Checks a workbook with a draft source profile, before saving it. Only the
/// workbook is checked (no comparison with the ledger) and nothing is written.
#[tauri::command]
pub fn check_with_mapping(
    kind: String,
    path: String,
    definition: Value,
) -> Result<ValidationReportView, CommandError> {
    let kind = parse_kind(&kind)?;
    let path = PathBuf::from(path);
    let file_name = file_name_of(&path);
    let report = match read_first_sheet(&path) {
        Err(error) => ValidationReport::unreadable(&file_name, &error.to_string()),
        Ok((sheet, range)) => match kind {
            ProfileKind::DailySummary => {
                let layout = parse::<DailyProfile>(definition)?
                    .validate()
                    .map_err(|details| invalid_profile(&details))?;
                daily_summary::validate_range_with(&range, &sheet, &file_name, &layout)
            }
            ProfileKind::InvoiceDetail => {
                let layout = parse::<InvoiceProfile>(definition)?
                    .validate()
                    .map_err(|details| invalid_profile(&details))?;
                invoice_detail::validate_range_with(&range, &sheet, &file_name, &layout)
            }
            ProfileKind::ReturnDetail => {
                let layout = parse::<ReturnProfile>(definition)?
                    .validate()
                    .map_err(|details| invalid_profile(&details))?;
                return_detail::validate_range_with(&range, &sheet, &file_name, &layout)
            }
            ProfileKind::Reconcile | ProfileKind::SourceCodes => {
                return Err(CommandError {
                    code: "INVALID_INPUT",
                    message: "Cấu hình này không kiểm tra theo một tệp.".to_string(),
                });
            }
        },
    };
    Ok(report_view(report))
}

/// The header labels of a workbook's first sheet, so the user can map fields
/// to the columns the file really has. Labels and column letters only: no
/// data value leaves the file, and the file is not changed.
#[tauri::command]
pub fn read_workbook_headers(path: String) -> Result<WorkbookHeadersView, CommandError> {
    let path = PathBuf::from(path);
    let (sheet, range) = read_first_sheet(&path).map_err(|error| CommandError {
        code: error.code(),
        message: format!("Không đọc được tệp “{}”.", file_name_of(&path)),
    })?;
    let (header_row, cells) = header_labels(&range).ok_or_else(|| CommandError {
        code: "HEADER_NOT_FOUND",
        message: "Không tìm thấy dòng tiêu đề trong 20 dòng đầu của trang tính.".to_string(),
    })?;
    Ok(WorkbookHeadersView {
        file_name: file_name_of(&path),
        sheet,
        header_row,
        columns: cells
            .into_iter()
            .map(|cell| HeaderCellView {
                column: cell.column,
                label: cell.label,
            })
            .collect(),
    })
}
