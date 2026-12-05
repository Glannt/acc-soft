//! User-defined definitions for the canvas (CR-002): Excel file schemas
//! ("Tệp Excel", WF-073) and reconcile sets ("Đối soát", WF-077), saved as
//! versioned drafts in the definition store. Approval and activation come
//! with WF-079. Definitions hold column labels and settings typed by the
//! user, never cell values.

use std::path::PathBuf;

use audit_core::definition_store::{self, DefinitionError, DefinitionKind, StoredDefinition};
use audit_core::reconcile_tables::{self, ReconcileSet, ReconcileTable, Side};
use import_engine::persist::file_name_of;
use import_engine::source_schema::{ColumnSpec, SourceSchema};
use import_engine::source_table::{self, TableIssue};
use import_engine::workbook::read_sheet;
use serde::{Deserialize, Serialize};
use tauri::State;

use crate::AppState;
use crate::commands::{CommandError, lock_database};

/// One stored version of a definition.
#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct DefinitionView {
    pub key: String,
    pub version: i64,
    pub status: &'static str,
    /// The validated definition as saved (its own snake_case JSON format).
    pub definition: serde_json::Value,
    pub sha256: String,
    pub change_reason: Option<String>,
    pub created_at: String,
    /// Excel file schemas only: every column the file gives, including the
    /// fixed columns of the end-of-day preset.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub columns: Option<Vec<ColumnSpec>>,
}

fn view(stored: StoredDefinition) -> DefinitionView {
    DefinitionView {
        key: stored.key,
        version: stored.version,
        status: stored.status.as_str(),
        definition: stored.definition,
        sha256: stored.sha256,
        change_reason: stored.change_reason,
        created_at: stored.created_at,
        columns: None,
    }
}

fn with_columns(mut view: DefinitionView) -> DefinitionView {
    view.columns = serde_json::from_value::<SourceSchema>(view.definition.clone())
        .ok()
        .map(|schema| schema.effective_columns());
    view
}

fn store_error(error: &DefinitionError) -> CommandError {
    if let DefinitionError::Sqlite(inner) = error {
        return CommandError::database("Không đọc được định nghĩa", inner);
    }
    CommandError {
        code: error.code(),
        message: error.to_string(),
    }
}

fn list(
    state: &State<'_, AppState>,
    kind: DefinitionKind,
) -> Result<Vec<DefinitionView>, CommandError> {
    let database = lock_database(state)?;
    definition_store::latest(&database.conn, kind)
        .map(|all| all.into_iter().map(view).collect())
        .map_err(|error| store_error(&error))
}

/// Saves a new draft version and returns it. The same content as the
/// newest version saves nothing and returns that one.
fn save(
    state: &State<'_, AppState>,
    kind: DefinitionKind,
    key: &str,
    definition: &serde_json::Value,
    reason: Option<&str>,
) -> Result<DefinitionView, CommandError> {
    let key = key.trim();
    let mut database = lock_database(state)?;
    let version =
        match definition_store::save_draft(&mut database.conn, kind, key, definition, reason) {
            Ok(version) | Err(DefinitionError::Unchanged { version }) => version,
            Err(error) => return Err(store_error(&error)),
        };
    log::info!(
        "definition saved: kind={} key={key} version={version}",
        kind.as_str()
    );
    definition_store::load(&database.conn, kind, key, version)
        .map(view)
        .map_err(|error| store_error(&error))
}

/// The newest version of every Excel file schema.
#[tauri::command]
pub fn list_source_schemas(
    state: State<'_, AppState>,
) -> Result<Vec<DefinitionView>, CommandError> {
    list(&state, DefinitionKind::SourceSchema)
        .map(|all| all.into_iter().map(with_columns).collect())
}

/// Saves an Excel file schema as a new draft version.
#[tauri::command]
pub fn save_source_schema(
    key: String,
    definition: serde_json::Value,
    reason: Option<String>,
    state: State<'_, AppState>,
) -> Result<DefinitionView, CommandError> {
    save(
        &state,
        DefinitionKind::SourceSchema,
        &key,
        &definition,
        reason.as_deref(),
    )
    .map(with_columns)
}

/// The newest version of every reconcile set.
#[tauri::command]
pub fn list_reconcile_sets(
    state: State<'_, AppState>,
) -> Result<Vec<DefinitionView>, CommandError> {
    list(&state, DefinitionKind::ReconcileSet)
}

/// Saves a reconcile set as a new draft version.
#[tauri::command]
pub fn save_reconcile_set(
    key: String,
    definition: serde_json::Value,
    reason: Option<String>,
    state: State<'_, AppState>,
) -> Result<DefinitionView, CommandError> {
    save(
        &state,
        DefinitionKind::ReconcileSet,
        &key,
        &definition,
        reason.as_deref(),
    )
}

/// One side of a preview: a sample file read through a schema.
#[derive(Debug, Deserialize)]
pub struct PreviewSource {
    pub path: String,
    pub schema: serde_json::Value,
}

/// How a sample file was read.
#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct PreviewSide {
    pub file_name: String,
    pub sheet: String,
    pub records: usize,
    pub issues: Vec<TableIssue>,
}

/// A reconciliation table built from two sample files, not stored (WF-077).
/// `table` is `None` when a file has a blocking issue.
#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ReconcilePreview {
    pub left: PreviewSide,
    pub right: PreviewSide,
    pub table: Option<ReconcileTable>,
}

fn invalid(details: Vec<import_engine::profile::ProfileError>) -> CommandError {
    store_error(&DefinitionError::Invalid(details))
}

fn read_source(
    source: &PreviewSource,
) -> Result<(SourceSchema, PreviewSide, source_table::SourceTable), CommandError> {
    let schema: SourceSchema =
        serde_json::from_value(source.schema.clone()).map_err(|_| CommandError {
            code: "DEFINITION_INVALID",
            message: "Khai báo cột không đúng định dạng.".to_string(),
        })?;
    schema.validate().map_err(invalid)?;
    let path = PathBuf::from(&source.path);
    let file_name = file_name_of(&path);
    let (sheet, range) = read_sheet(&path, &schema.sheet).map_err(|error| CommandError {
        code: error.code(),
        message: format!("Không đọc được tệp “{file_name}”."),
    })?;
    let table = source_table::read_table(&range, &sheet, &schema);
    let side = PreviewSide {
        file_name,
        sheet,
        records: table.records.len(),
        issues: table.issues.clone(),
    };
    Ok((schema, side, table))
}

/// Reads two sample files through their schemas and builds the
/// reconciliation table of a set being edited. Nothing is written; the
/// workbooks are not changed. Logs carry counts only.
#[tauri::command]
pub fn preview_reconcile(
    left: PreviewSource,
    right: PreviewSource,
    definition: serde_json::Value,
) -> Result<ReconcilePreview, CommandError> {
    let set: ReconcileSet = serde_json::from_value(definition).map_err(|_| CommandError {
        code: "DEFINITION_INVALID",
        message: "Cấu hình đối soát không đúng định dạng.".to_string(),
    })?;
    set.validate().map_err(invalid)?;
    let (left_schema, left_side, left_table) = read_source(&left)?;
    let (right_schema, right_side, right_table) = read_source(&right)?;
    let left_columns = left_schema.effective_columns();
    let right_columns = right_schema.effective_columns();
    set.check_columns(&left_columns, &right_columns)
        .map_err(invalid)?;
    let table = if left_table.is_usable() && right_table.is_usable() {
        let table = reconcile_tables::reconcile(
            &set,
            Side {
                columns: &left_columns,
                records: &left_table.records,
            },
            Side {
                columns: &right_columns,
                records: &right_table.records,
            },
        )
        .map_err(invalid)?;
        log::info!("reconcile preview: rows={}", table.rows.len());
        Some(table)
    } else {
        None
    };
    Ok(ReconcilePreview {
        left: left_side,
        right: right_side,
        table,
    })
}
