//! Tauri commands and the local SQLite state for the desktop shell.
//!
//! The shell owns no audit logic. It opens the database, calls the import
//! engine, and maps rows into small read-only views for the React UI.

mod commands;
mod db;
mod definitions;
mod license_client;
mod license_gate;
mod run_files;
mod transfers;
mod views;
mod window;
mod workflows;

#[cfg(test)]
mod smoke_tests;

use std::sync::{Arc, Mutex};

use tauri::Manager;

use audit_core::read_files::ReadCache;
use licensing::Session;

use crate::db::Database;

/// Process-wide desktop state. SQLite is single-writer, so one guarded
/// connection is enough for the MVP.
pub struct AppState {
    database: Mutex<Database>,
    /// Held while a workflow runs: one at a time, for the memory it takes.
    running: Mutex<()>,
    /// CMB-002: the folders the run dialog is reading, and the files it read.
    readings: run_files::Readings,
    read_cache: Arc<ReadCache>,
    /// Signed-in license session; `None` until sign-in (LIC-005).
    session: Mutex<Option<Session>>,
    /// Largest time seen this run, seeded from the stored clock watermark.
    watermark: Mutex<chrono::DateTime<chrono::Utc>>,
    /// Watermark last written to `license_clock`; the gate re-persists when memory runs ahead.
    persisted: Mutex<chrono::DateTime<chrono::Utc>>,
}

impl AppState {
    fn seed_watermark(&self, at: chrono::DateTime<chrono::Utc>) {
        if let Ok(mut watermark) = self.watermark.lock() {
            *watermark = (*watermark).max(at);
        }
        if let Ok(mut persisted) = self.persisted.lock() {
            *persisted = (*persisted).max(at);
        }
    }

    fn new(database: Database, session: Option<Session>) -> Self {
        Self {
            database: Mutex::new(database),
            running: Mutex::new(()),
            readings: run_files::Readings::default(),
            read_cache: Arc::default(),
            session: Mutex::new(session),
            watermark: Mutex::new(chrono::Utc::now()),
            persisted: Mutex::new(chrono::DateTime::<chrono::Utc>::MIN_UTC),
        }
    }
}

/// Registers every command the UI may call. The real shell and the FOUND-010
/// smoke test both go through this one list, so they cannot drift apart.
fn with_commands<R: tauri::Runtime>(builder: tauri::Builder<R>) -> tauri::Builder<R> {
    builder.invoke_handler(tauri::generate_handler![
        commands::app_status,
        license_client::license_status,
        license_client::license_refresh,
        commands::load_audit_run,
        commands::get_finding_detail,
        commands::set_finding_status,
        commands::rerun_workflow_run,
        commands::scan_run_folder,
        run_files::read_run_files,
        run_files::close_run_files,
        workflows::run_workflow_from_editor,
        workflows::save_workflow_run,
        workflows::run_workflow_draft,
        workflows::preview_link,
        commands::list_workflow_versions,
        workflows::list_workflows,
        workflows::get_workflow_graph,
        workflows::list_workflow_runs,
        workflows::get_workflow_stats,
        workflows::get_workflow_run,
        workflows::load_run_results,
        workflows::load_run_records,
        workflows::get_workflow_catalog,
        workflows::open_step_guide,
        workflows::check_workflow,
        workflows::overwrite_workflow_version,
        workflows::get_version_draft,
        workflows::save_version_draft,
        workflows::discard_version_draft,
        workflows::create_workflow,
        workflows::rename_workflow,
        workflows::archive_workflow,
        workflows::restore_workflow,
        transfers::sharing_settings,
        transfers::prepare_workflow_copy,
        transfers::find_recipient,
        transfers::send_workflow_copy,
        transfers::list_received_workflows,
        transfers::receive_workflow,
        transfers::dismiss_received_workflow,
        definitions::inspect_workbook_columns,
        definitions::list_source_schemas,
        definitions::save_source_schema,
        definitions::list_reconcile_sets,
        definitions::save_reconcile_set,
        definitions::preview_reconcile,
        definitions::preview_source_table,
        definitions::read_source_rows,
        definitions::read_card_lines,
        definitions::list_criteria_sets,
        definitions::list_operators,
        definitions::report_table_catalog,
        definitions::save_criteria_set,
        definitions::list_classifications,
        definitions::save_classification,
        definitions::preview_classification,
        definitions::list_criteria_library,
        definitions::save_library_criterion,
        definitions::criterion_usage,
        definitions::archive_library_criterion,
        definitions::reconcile_table_columns,
        definitions::preview_criteria,
    ])
}

/// File log for support (FOUND-008): Info and above, written to the app's
/// log directory, rotated at 5 MB keeping five files, local (Vietnam) time.
/// Engine and command logs never carry cell values or customer data.
fn logging() -> tauri::plugin::TauriPlugin<tauri::Wry> {
    use tauri_plugin_log::{RotationStrategy, Target, TargetKind, TimezoneStrategy};

    tauri_plugin_log::Builder::new()
        .clear_targets()
        .target(Target::new(TargetKind::LogDir {
            file_name: Some("acc-soft".to_string()),
        }))
        .target(Target::new(TargetKind::Stdout))
        .level(log::LevelFilter::Info)
        .max_file_size(5_000_000)
        .rotation_strategy(RotationStrategy::KeepSome(5))
        .timezone_strategy(TimezoneStrategy::UseLocal)
        .build()
}

/// Where `tauri dev` keeps the database: in the repository (`samples/local`,
/// ignored by git), so development never touches the data of the app installed
/// on the same machine.
#[cfg(dev)]
fn database_dir(_app_data: &std::path::Path) -> std::path::PathBuf {
    std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../../samples/local/app-data")
}

/// Where the installed app keeps the database.
#[cfg(not(dev))]
fn database_dir(app_data: &std::path::Path) -> std::path::PathBuf {
    app_data.to_path_buf()
}

/// Starts the Tauri application.
pub fn run() {
    with_commands(tauri::Builder::default())
        .plugin(tauri_plugin_dialog::init())
        .plugin(logging())
        // Main window restores in window::fit_and_show, after it is sized.
        .plugin(
            tauri_plugin_window_state::Builder::default()
                .with_state_flags(window::SAVED_STATE)
                .skip_initial_state("main")
                .build(),
        )
        .setup(|app| {
            log::info!("app started: version={}", env!("CARGO_PKG_VERSION"));
            let data_dir = app.path().app_data_dir().map_err(|error| {
                std::io::Error::other(format!("cannot resolve app data directory: {error}"))
            })?;
            let database = Database::open(database_dir(&data_dir).join("audit.sqlite"))
                .map_err(std::io::Error::other)?;
            // The path holds the Windows user name, so it is not logged.
            log::info!("database ready");
            let (session, watermark) =
                license_gate::startup_session(&database.conn, chrono::Utc::now());
            let state = AppState::new(database, session);
            state.seed_watermark(watermark);
            app.manage(state);
            // The launcher always delivers tickets to the app data directory.
            license_client::start(
                &app.handle().clone(),
                &data_dir.join("licenses").join("inbox"),
            );
            // Opened hidden (tauri.conf.json) so it appears once, already
            // sized for this screen or restored from the last close.
            if let Some(main) = app.get_webview_window("main") {
                window::fit_and_show(&main);
            }
            Ok(())
        })
        .build(tauri::generate_context!())
        .expect("failed to build the desktop application")
        .run(|app, event| {
            // Last chance to save the clock watermark of this run.
            if matches!(event, tauri::RunEvent::Exit) {
                license_gate::persist_now(&app.state::<AppState>());
            }
        });
}
