//! Persistence foundation for the `KiotViet` invoice audit MVP.
//!
//! The crate owns the physical SQLite schema and the versioned migration
//! runner. Business rules must not live here.

use std::error::Error;
use std::fmt;
use std::path::Path;

use rusqlite::{Connection, params};

pub mod license_store;

/// One immutable, ordered database migration.
#[derive(Debug, Clone, Copy)]
pub struct Migration {
    pub version: i64,
    pub name: &'static str,
    pub sql: &'static str,
}

/// Every migration this build knows about, in ascending version order.
pub const MIGRATIONS: &[Migration] = &[
    Migration {
        version: 1,
        name: "0001_init",
        sql: include_str!("../migrations/0001_init.sql"),
    },
    Migration {
        version: 2,
        name: "0002_audit_run_business_day",
        sql: include_str!("../migrations/0002_audit_run_business_day.sql"),
    },
    Migration {
        version: 3,
        name: "0003_review_history_and_sale_keywords",
        sql: include_str!("../migrations/0003_review_history_and_sale_keywords.sql"),
    },
    Migration {
        version: 4,
        name: "0004_mapping_profiles",
        sql: include_str!("../migrations/0004_mapping_profiles.sql"),
    },
    Migration {
        version: 5,
        name: "0005_daily_customer_staff_time",
        sql: include_str!("../migrations/0005_daily_customer_staff_time.sql"),
    },
    Migration {
        version: 6,
        name: "0006_workflow_runs",
        sql: include_str!("../migrations/0006_workflow_runs.sql"),
    },
    Migration {
        version: 7,
        name: "0007_workflow_lifecycle",
        sql: include_str!("../migrations/0007_workflow_lifecycle.sql"),
    },
    Migration {
        version: 8,
        name: "0008_return_standard_and_source_codes",
        sql: include_str!("../migrations/0008_return_standard_and_source_codes.sql"),
    },
    Migration {
        version: 9,
        name: "0009_config_definition",
        sql: include_str!("../migrations/0009_config_definition.sql"),
    },
    Migration {
        version: 10,
        name: "0010_user_rule_results",
        sql: include_str!("../migrations/0010_user_rule_results.sql"),
    },
    Migration {
        version: 11,
        name: "0011_workflow_draft",
        sql: include_str!("../migrations/0011_workflow_draft.sql"),
    },
    Migration {
        version: 12,
        name: "0012_reconcile_result",
        sql: include_str!("../migrations/0012_reconcile_result.sql"),
    },
    Migration {
        version: 13,
        name: "0013_drop_legacy_import",
        sql: include_str!("../migrations/0013_drop_legacy_import.sql"),
    },
    Migration {
        version: 14,
        name: "0014_workflow_event",
        sql: include_str!("../migrations/0014_workflow_event.sql"),
    },
    Migration {
        version: 15,
        name: "0015_overwrite_on_save",
        sql: include_str!("../migrations/0015_overwrite_on_save.sql"),
    },
    Migration {
        version: 16,
        name: "0016_license",
        sql: include_str!("../migrations/0016_license.sql"),
    },
    Migration {
        version: 17,
        name: "0017_license_issued_and_blocked",
        sql: include_str!("../migrations/0017_license_issued_and_blocked.sql"),
    },
    Migration {
        version: 18,
        name: "0018_criterion_library",
        sql: include_str!("../migrations/0018_criterion_library.sql"),
    },
    Migration {
        version: 19,
        name: "0019_self_contained_history",
        sql: include_str!("../migrations/0019_self_contained_history.sql"),
    },
];

/// Failure while applying a migration.
#[derive(Debug)]
pub enum MigrationError {
    Sqlite(rusqlite::Error),
}

impl MigrationError {
    /// Stable machine-readable code (part of the UI/support contract).
    #[must_use]
    pub fn code(&self) -> &'static str {
        match self {
            Self::Sqlite(_) => "DATABASE_MIGRATION_FAILED",
        }
    }
}

impl fmt::Display for MigrationError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Sqlite(error) => write!(f, "database migration failed: {error}"),
        }
    }
}

impl Error for MigrationError {
    fn source(&self) -> Option<&(dyn Error + 'static)> {
        match self {
            Self::Sqlite(error) => Some(error),
        }
    }
}

impl From<rusqlite::Error> for MigrationError {
    fn from(error: rusqlite::Error) -> Self {
        Self::Sqlite(error)
    }
}

/// Opens an in-memory SQLite connection with the same safety pragmas used by
/// the application.
///
/// # Errors
///
/// Returns an error when SQLite cannot open the in-memory database or when
/// enabling foreign-key enforcement fails.
pub fn open_in_memory() -> rusqlite::Result<Connection> {
    let conn = Connection::open_in_memory()?;
    conn.pragma_update(None, "foreign_keys", "ON")?;
    Ok(conn)
}

/// Opens the application's on-disk database with the same safety pragmas used
/// by the in-memory connection, plus write-ahead logging for a single desktop
/// process and a bounded busy timeout. Temporary data (statement journals of
/// a large run's inserts) stays in memory: on disk it doubled the time to
/// store a run of 100 000 rows (WF-146).
///
/// # Errors
///
/// Returns an error when SQLite cannot open the file or apply its pragmas.
pub fn open_at(path: &Path) -> rusqlite::Result<Connection> {
    let conn = Connection::open(path)?;
    conn.execute_batch(
        "PRAGMA foreign_keys = ON;
         PRAGMA journal_mode = WAL;
         PRAGMA busy_timeout = 5000;
         PRAGMA temp_store = MEMORY;",
    )?;
    Ok(conn)
}

/// Applies every pending migration. Safe to call more than once.
///
/// `applied_at` is recorded in Vietnam time (`UTC+7`), like every other
/// timestamp in the schema. Rows written by older builds keep their original
/// UTC value; migrations history is never rewritten.
///
/// # Errors
///
/// Returns [`MigrationError`] when the migration bookkeeping table cannot be
/// created, a migration transaction fails, or the applied version cannot be
/// recorded.
pub fn apply_migrations(conn: &mut Connection) -> Result<(), MigrationError> {
    conn.execute_batch(
        "CREATE TABLE IF NOT EXISTS schema_migrations (
             version    INTEGER PRIMARY KEY,
             name       TEXT NOT NULL,
             applied_at TEXT NOT NULL
         ) STRICT;",
    )?;

    for migration in MIGRATIONS {
        let already_applied: i64 = conn.query_row(
            "SELECT COUNT(*) FROM schema_migrations WHERE version = ?1",
            [migration.version],
            |row| row.get(0),
        )?;

        if already_applied > 0 {
            continue;
        }

        // A table rebuild (0010) must not cascade or fail half-way on foreign
        // keys; they are checked as a whole before commit instead (SQLite
        // "making other kinds of table schema changes"). The pragma is a
        // no-op inside a transaction, so it is set around it.
        let enforced: i64 = conn.query_row("PRAGMA foreign_keys", [], |row| row.get(0))?;
        conn.pragma_update(None, "foreign_keys", "OFF")?;
        let applied = apply_one(conn, migration);
        if enforced != 0 {
            conn.pragma_update(None, "foreign_keys", "ON")?;
        }
        applied?;
    }

    Ok(())
}

fn apply_one(conn: &mut Connection, migration: &Migration) -> Result<(), MigrationError> {
    let transaction = conn.transaction()?;
    transaction.execute_batch(migration.sql)?;
    let broken: i64 =
        transaction.query_row("SELECT COUNT(*) FROM pragma_foreign_key_check", [], |row| {
            row.get(0)
        })?;
    if broken > 0 {
        return Err(MigrationError::Sqlite(rusqlite::Error::SqliteFailure(
            rusqlite::ffi::Error::new(rusqlite::ffi::SQLITE_CONSTRAINT_FOREIGNKEY),
            Some(format!(
                "{}: {broken} foreign key violations",
                migration.name
            )),
        )));
    }
    transaction.execute(
        "INSERT INTO schema_migrations (version, name, applied_at)
         VALUES (?1, ?2, strftime('%Y-%m-%dT%H:%M:%f+07:00', 'now', '+7 hours'))",
        params![migration.version, migration.name],
    )?;
    transaction.commit()?;
    Ok(())
}
