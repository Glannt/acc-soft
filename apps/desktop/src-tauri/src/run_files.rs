//! Reading a picked folder before the run (CMB-002, CR-046 §3.1): the run
//! dialog shows the days and lines of each file, and the run that follows uses
//! what was read.

use std::collections::BTreeMap;
use std::path::PathBuf;
use std::sync::{Mutex, PoisonError};

use audit_core::definition_store::{self, DefinitionKind, RunMode};
use audit_core::read_files::{Columns, FileSummary, summarize};
use import_engine::folder_scan::MAX_FILES;
use import_engine::source_schema::SourceSchema;
use serde::Serialize;
use tauri::{AppHandle, Emitter, Manager, State};

use crate::AppState;
use crate::commands::{CommandError, in_background};

/// Same name as `RUN_FILES_READ` in `api.ts`.
const RUN_FILES_READ_EVENT: &str = "run-files-read";

#[derive(Debug, Default)]
struct Turns {
    last: u64,
    of_step: BTreeMap<String, u64>,
}

/// The folder being read for each step: a number that a later read of the step
/// replaces, and that closing the dialog removes. No number is used twice.
#[derive(Debug, Default)]
pub struct Readings(Mutex<Turns>);

impl Readings {
    fn begin(&self, step: &str) -> u64 {
        let mut turns = self.0.lock().unwrap_or_else(PoisonError::into_inner);
        turns.last += 1;
        let turn = turns.last;
        turns.of_step.insert(step.to_string(), turn);
        turn
    }

    fn goes_on(&self, step: &str, turn: u64) -> bool {
        let turns = self.0.lock().unwrap_or_else(PoisonError::into_inner);
        turns.of_step.get(step) == Some(&turn)
    }

    fn stop(&self) {
        self.0
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .of_step
            .clear();
    }
}

#[derive(Debug, Clone, Serialize)]
struct Progress {
    step: String,
    done: usize,
}

/// Reads `paths` through the declaration of `step`, one after another, telling
/// the dialog after each. With `combine` ("Lấy cả thư mục") also the columns not
/// declared, as the run will read them; their days are those of `date_column`. Names, paths and cell values are not logged.
#[tauri::command]
pub async fn read_run_files<R: tauri::Runtime>(
    step: String,
    schema: String,
    schema_version: Option<i64>,
    paths: Vec<PathBuf>,
    combine: Option<bool>,
    date_column: Option<String>,
    app: AppHandle<R>,
) -> Result<Vec<FileSummary>, CommandError> {
    let turn = {
        let state = app.state::<AppState>();
        state.read_cache.open();
        state.readings.begin(&step)
    };
    let window = app.clone();
    in_background(app, move |state, conn| {
        crate::license_gate::require(state, licensing::Perm::WorkflowRun)?;
        if paths.len() > MAX_FILES {
            return Err(CommandError {
                code: "FOLDER_TOO_LARGE",
                message: format!("Thư mục có {} tệp, tối đa {MAX_FILES}.", paths.len()),
            });
        }
        let stored = definition_store::resolve_for_run(
            conn,
            DefinitionKind::SourceSchema,
            &schema,
            schema_version,
            RunMode::Trial,
        )
        .map_err(|error| crate::definitions::store_error(&error))?;
        let declared: SourceSchema =
            serde_json::from_value(stored.definition).map_err(|_| CommandError {
                code: "DEFINITION_CORRUPT",
                message: "Khai báo cột của bước này không đọc được.".to_string(),
            })?;
        let columns = if combine == Some(true) {
            Columns::All
        } else {
            Columns::Declared
        };
        let mut read = Vec::with_capacity(paths.len());
        for path in &paths {
            if !state.readings.goes_on(&step, turn) {
                return Err(CommandError {
                    code: "READ_STOPPED",
                    message: "Đã dừng đọc thư mục.".to_string(),
                });
            }
            read.push(summarize(
                path,
                &declared,
                &stored.sha256,
                columns,
                date_column.as_deref(),
                &state.read_cache,
            ));
            let progress = Progress {
                step: step.clone(),
                done: read.len(),
            };
            if let Err(error) = window.emit(RUN_FILES_READ_EVENT, progress) {
                log::warn!("read progress not sent to the UI: {error}");
            }
        }
        let unusable = read.iter().filter(|f| f.error_code.is_some()).count();
        log::info!("run files read: files={} unusable={unusable}", read.len());
        Ok(read)
    })
    .await
}

/// The run dialog closed: stops reading and forgets the files read.
#[tauri::command]
pub fn close_run_files(state: State<'_, AppState>) -> Result<(), CommandError> {
    crate::license_gate::require(&state, licensing::Perm::WorkflowRun)?;
    state.readings.stop();
    state.read_cache.close();
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::Readings;

    #[test]
    fn a_later_read_or_a_close_stops_the_one_before() {
        let readings = Readings::default();
        let first = readings.begin("a");
        let other = readings.begin("b");
        assert!(readings.goes_on("a", first));
        let second = readings.begin("a");
        assert!(!readings.goes_on("a", first));
        assert!(readings.goes_on("a", second) && readings.goes_on("b", other));
        readings.stop();
        assert!(!readings.goes_on("b", other));
        // A dialog opened again never revives a read from before.
        readings.begin("b");
        assert!(!readings.goes_on("b", other));
    }
}
