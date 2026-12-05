//! User-defined definitions for the canvas (CR-002, WF-073): Excel file
//! schemas ("Tệp Excel"), saved as versioned drafts in the definition store.
//! Approval and activation come with WF-079. Definitions hold column labels
//! and settings typed by the user, never cell values.

use audit_core::definition_store::{self, DefinitionError, DefinitionKind, StoredDefinition};
use serde::Serialize;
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
    }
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

/// The newest version of every Excel file schema.
#[tauri::command]
pub fn list_source_schemas(
    state: State<'_, AppState>,
) -> Result<Vec<DefinitionView>, CommandError> {
    let database = lock_database(&state)?;
    definition_store::latest(&database.conn, DefinitionKind::SourceSchema)
        .map(|all| all.into_iter().map(view).collect())
        .map_err(|error| store_error(&error))
}

/// Saves an Excel file schema as a new draft version and returns it. The
/// same content as the newest version saves nothing and returns that one.
#[tauri::command]
pub fn save_source_schema(
    key: String,
    definition: serde_json::Value,
    reason: Option<String>,
    state: State<'_, AppState>,
) -> Result<DefinitionView, CommandError> {
    let kind = DefinitionKind::SourceSchema;
    let mut database = lock_database(&state)?;
    let version = match definition_store::save_draft(
        &mut database.conn,
        kind,
        key.trim(),
        &definition,
        reason.as_deref(),
    ) {
        Ok(version) | Err(DefinitionError::Unchanged { version }) => version,
        Err(error) => return Err(store_error(&error)),
    };
    log::info!("source schema saved: key={} version={version}", key.trim());
    definition_store::load(&database.conn, kind, key.trim(), version)
        .map(view)
        .map_err(|error| store_error(&error))
}
