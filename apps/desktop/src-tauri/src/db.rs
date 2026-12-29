//! Local SQLite ownership for the desktop shell.

use std::path::PathBuf;

use audit_infrastructure::{open_at, upgrade};
use rusqlite::Connection;

use crate::views::AppStatus;

/// One open, migrated database file.
pub struct Database {
    path: PathBuf,
    pub conn: Connection,
}

impl Database {
    /// Opens (or creates) the database and applies every pending migration,
    /// after a copy into `backup/` beside it when there is data to upgrade.
    ///
    /// # Errors
    ///
    /// Returns a human-readable message when the parent directory cannot be
    /// created, SQLite cannot open the file, or a migration fails.
    pub fn open(path: PathBuf) -> Result<Self, String> {
        if let Some(parent) = path.parent() {
            std::fs::create_dir_all(parent).map_err(|error| {
                format!(
                    "cannot create the database directory {}: {error}",
                    parent.display()
                )
            })?;
        }

        let mut conn = open_at(&path)
            .map_err(|error| format!("cannot open the database {}: {error}", path.display()))?;
        let backup = upgrade(&mut conn, &path.with_file_name("backup"))
            .map_err(|error| format!("cannot migrate the database {}: {error}", path.display()))?;
        if backup.is_some() {
            log::info!("database upgraded; the copy taken before it is kept");
        }
        // CR-027: grouping moves from the file declaration to "Gom nhóm" steps.
        let moved = audit_core::grouping_migration::migrate(&conn)
            .map_err(|error| format!("cannot migrate the database {}: {error}", path.display()))?;
        if moved != audit_core::grouping_migration::Migrated::default() {
            log::info!(
                "grouping migration: definitions={} workflows={}",
                moved.definitions,
                moved.workflows
            );
        }

        Ok(Self { path, conn })
    }

    /// Another connection to the same file. WAL lets it read and write beside
    /// the shared one, so a long run does not hold up the other commands.
    ///
    /// # Errors
    ///
    /// SQLite cannot open the file.
    pub fn connect(&self) -> rusqlite::Result<Connection> {
        open_at(&self.path)
    }

    /// Where the database file lives (CR-011: the old import counts are gone).
    #[must_use]
    pub fn status(&self) -> AppStatus {
        AppStatus {
            database_path: self.path.display().to_string(),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::Database;

    #[test]
    fn creates_nested_database_and_reports_its_path() {
        let dir = tempfile::tempdir().expect("temp dir");
        let path = dir.path().join("nested").join("audit.sqlite");

        let database = Database::open(path.clone()).expect("open database");

        assert!(path.exists());
        assert_eq!(database.status().database_path, path.display().to_string());
    }

    #[test]
    fn reopening_the_same_file_is_safe() {
        let dir = tempfile::tempdir().expect("temp dir");
        let path = dir.path().join("audit.sqlite");

        drop(Database::open(path.clone()).expect("first open"));
        let database = Database::open(path).expect("second open");

        let foreign_keys: i64 = database
            .conn
            .query_row("PRAGMA foreign_keys", [], |row| row.get(0))
            .expect("read pragma");
        assert_eq!(foreign_keys, 1);
    }
}
