//! Tauri commands and the local SQLite state for the desktop shell.
//!
//! The shell owns no audit logic. It opens the database, calls the import
//! engine, and maps rows into small read-only views for the React UI.

mod commands;
mod db;
mod views;

use std::sync::Mutex;

use tauri::Manager;

use crate::db::Database;

/// Process-wide desktop state. SQLite is single-writer, so one guarded
/// connection is enough for the MVP.
pub struct AppState {
    database: Mutex<Database>,
}

/// Starts the Tauri application.
pub fn run() {
    tauri::Builder::default()
        .plugin(tauri_plugin_dialog::init())
        .setup(|app| {
            let data_dir = app.path().app_data_dir().map_err(|error| {
                std::io::Error::other(format!("cannot resolve app data directory: {error}"))
            })?;
            let database =
                Database::open(data_dir.join("audit.sqlite")).map_err(std::io::Error::other)?;
            app.manage(AppState {
                database: Mutex::new(database),
            });
            Ok(())
        })
        .invoke_handler(tauri::generate_handler![
            commands::app_status,
            commands::validate_daily_summary,
            commands::validate_invoice_detail,
            commands::import_daily_summary,
            commands::import_invoice_detail,
            commands::list_daily_summary,
            commands::list_invoices,
            commands::list_import_batches,
        ])
        .run(tauri::generate_context!())
        .expect("failed to run the desktop application");
}
