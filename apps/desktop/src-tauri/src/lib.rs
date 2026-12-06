//! Tauri commands and the local SQLite state for the desktop shell.
//!
//! The shell owns no audit logic. It opens the database, calls the import
//! engine, and maps rows into small read-only views for the React UI.

mod commands;
mod db;
mod definitions;
mod mapping;
mod views;
mod window;
mod workflows;

#[cfg(test)]
mod smoke_tests;

use std::sync::Mutex;

use tauri::Manager;

use crate::db::Database;

/// Process-wide desktop state. SQLite is single-writer, so one guarded
/// connection is enough for the MVP.
pub struct AppState {
    database: Mutex<Database>,
}

impl AppState {
    fn new(database: Database) -> Self {
        Self {
            database: Mutex::new(database),
        }
    }
}

/// Registers every command the UI may call. The real shell and the FOUND-010
/// smoke test both go through this one list, so they cannot drift apart.
fn with_commands<R: tauri::Runtime>(builder: tauri::Builder<R>) -> tauri::Builder<R> {
    builder.invoke_handler(tauri::generate_handler![
        commands::app_status,
        commands::validate_daily_summary,
        commands::validate_invoice_detail,
        commands::import_daily_summary,
        commands::import_invoice_detail,
        commands::list_daily_summary,
        commands::list_invoices,
        commands::list_import_batches,
        commands::list_business_days,
        commands::run_audit,
        commands::list_audit_runs,
        commands::load_audit_run,
        commands::get_finding_detail,
        commands::set_finding_status,
        commands::get_sale_keywords,
        commands::save_sale_keywords,
        mapping::get_mapping,
        mapping::save_mapping,
        mapping::check_with_mapping,
        mapping::read_workbook_headers,
        commands::rerun_workflow_run,
        workflows::run_workflow_from_editor,
        definitions::definition_lifecycle,
        definitions::set_definition_status,
        commands::list_workflow_versions,
        workflows::list_workflows,
        workflows::get_workflow_graph,
        workflows::list_workflow_runs,
        workflows::get_workflow_run,
        workflows::get_workflow_catalog,
        workflows::check_workflow,
        workflows::save_workflow_draft,
        workflows::create_workflow,
        workflows::activate_workflow_version,
        definitions::inspect_workbook_columns,
        definitions::list_source_schemas,
        definitions::save_source_schema,
        definitions::list_reconcile_sets,
        definitions::save_reconcile_set,
        definitions::preview_reconcile,
        definitions::preview_source_table,
        definitions::list_criteria_sets,
        definitions::save_criteria_set,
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

/// Starts the Tauri application.
pub fn run() {
    with_commands(tauri::Builder::default())
        .plugin(tauri_plugin_dialog::init())
        .plugin(logging())
        .setup(|app| {
            log::info!("app started: version={}", env!("CARGO_PKG_VERSION"));
            let data_dir = app.path().app_data_dir().map_err(|error| {
                std::io::Error::other(format!("cannot resolve app data directory: {error}"))
            })?;
            let database =
                Database::open(data_dir.join("audit.sqlite")).map_err(std::io::Error::other)?;
            // The path holds the Windows user name, so it is not logged.
            log::info!("database ready");
            app.manage(AppState::new(database));
            // Opened hidden (tauri.conf.json) so it appears once, already
            // sized for this screen and its scale factor.
            if let Some(main) = app.get_webview_window("main") {
                window::fit_and_show(&main);
            }
            Ok(())
        })
        .run(tauri::generate_context!())
        .expect("failed to run the desktop application");
}
