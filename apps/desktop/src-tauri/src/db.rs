//! Local SQLite ownership for the desktop shell.

use std::path::PathBuf;

use audit_infrastructure::{apply_migrations, open_at};
use rusqlite::Connection;

use crate::views::AppStatus;

/// One open, migrated database file.
pub struct Database {
    path: PathBuf,
    pub conn: Connection,
}

impl Database {
    /// Opens (or creates) the database and applies every pending migration.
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
        apply_migrations(&mut conn)
            .map_err(|error| format!("cannot migrate the database {}: {error}", path.display()))?;

        Ok(Self { path, conn })
    }

    /// Counts the rows currently stored in the local database.
    ///
    /// # Errors
    ///
    /// Returns a SQLite error when any count query fails.
    pub fn status(&self) -> rusqlite::Result<AppStatus> {
        let count = |table: &str| -> rusqlite::Result<i64> {
            let sql = format!("SELECT COUNT(*) FROM {table}");
            self.conn.query_row(&sql, [], |row| row.get(0))
        };

        Ok(AppStatus {
            database_path: self.path.display().to_string(),
            daily_summary_rows: count("daily_summary")?,
            invoices: count("invoice")?,
            import_batches: count("import_batch")?,
        })
    }
}

#[cfg(test)]
mod tests {
    use rusqlite::Connection;

    use super::Database;

    #[test]
    fn creates_nested_database_and_reports_empty_counts() {
        let dir = tempfile::tempdir().expect("temp dir");
        let path = dir.path().join("nested").join("audit.sqlite");

        let database = Database::open(path.clone()).expect("open database");
        let status = database.status().expect("read status");

        assert!(path.exists());
        assert_eq!(status.database_path, path.display().to_string());
        assert_eq!(status.daily_summary_rows, 0);
        assert_eq!(status.invoices, 0);
        assert_eq!(status.import_batches, 0);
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
        assert_eq!(database.status().expect("status").invoices, 0);
    }

    #[test]
    fn status_counts_inserted_rows() {
        let dir = tempfile::tempdir().expect("temp dir");
        let database = Database::open(dir.path().join("audit.sqlite")).expect("open database");

        insert_batch(&database.conn, "batch-1");
        insert_source_file(&database.conn, "file-1", "batch-1");
        insert_daily_summary(&database.conn, "summary-1", "batch-1", "file-1");

        let status = database.status().expect("read status");
        assert_eq!(status.daily_summary_rows, 1);
        assert_eq!(status.import_batches, 1);
        assert_eq!(status.invoices, 0);
    }

    fn insert_batch(conn: &Connection, id: &str) {
        conn.execute(
            "INSERT INTO import_batch (id, status, created_at) VALUES (?1, 'COMPLETED', ?2)",
            rusqlite::params![id, "2026-12-03T00:00:00.000+07:00"],
        )
        .expect("insert batch");
    }

    fn insert_source_file(conn: &Connection, id: &str, batch_id: &str) {
        conn.execute(
            "INSERT INTO source_file (
                id, import_batch_id, file_name, file_type, file_hash, file_size,
                storage_status, imported_at
             ) VALUES (?1, ?2, 'sample.xls', 'DAILY_SUMMARY', 'hash', 1, 'NOT_STORED', ?3)",
            rusqlite::params![id, batch_id, "2026-12-03T00:00:00.000+07:00"],
        )
        .expect("insert source file");
    }

    fn insert_daily_summary(conn: &Connection, id: &str, batch_id: &str, file_id: &str) {
        conn.execute(
            "INSERT INTO daily_summary (
                id, import_batch_id, source_file_id, report_date, record_type,
                payment_method, created_at
             ) VALUES (?1, ?2, ?3, '2026-12-03', 'INVOICE', 'ALL', ?4)",
            rusqlite::params![id, batch_id, file_id, "2026-12-03T00:00:00.000+07:00"],
        )
        .expect("insert daily summary");
    }
}
