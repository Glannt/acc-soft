//! Persistence foundation for the `KiotViet` invoice audit MVP.
//!
//! The crate owns the physical SQLite schema and the versioned migration
//! runner. Business rules must not live here.

use std::error::Error;
use std::fmt;
use std::path::{Path, PathBuf};

use rusqlite::{Connection, OpenFlags, params};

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
    Migration {
        version: 20,
        name: "0020_one_version_per_workflow",
        sql: include_str!("../migrations/0020_one_version_per_workflow.sql"),
    },
    Migration {
        version: 21,
        name: "0021_classification",
        sql: include_str!("../migrations/0021_classification.sql"),
    },
    Migration {
        version: 22,
        name: "0022_workflow_replaced",
        sql: include_str!("../migrations/0022_workflow_replaced.sql"),
    },
];

/// Failure while applying a migration.
#[derive(Debug)]
pub enum MigrationError {
    Sqlite(rusqlite::Error),
    /// The copy taken before an upgrade could not be made or is not sound;
    /// nothing was migrated.
    Backup(String),
}

impl MigrationError {
    /// Stable machine-readable code (part of the UI/support contract).
    #[must_use]
    pub fn code(&self) -> &'static str {
        match self {
            Self::Sqlite(_) => "DATABASE_MIGRATION_FAILED",
            Self::Backup(_) => "DATABASE_BACKUP_FAILED",
        }
    }
}

impl fmt::Display for MigrationError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Sqlite(error) => write!(f, "database migration failed: {error}"),
            Self::Backup(reason) => write!(f, "database backup before upgrade failed: {reason}"),
        }
    }
}

impl Error for MigrationError {
    fn source(&self) -> Option<&(dyn Error + 'static)> {
        match self {
            Self::Sqlite(error) => Some(error),
            Self::Backup(_) => None,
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
    // A run stores with a connection of its own, several seconds for a large
    // one: another write waits for it, as it did behind one connection.
    conn.execute_batch(
        "PRAGMA foreign_keys = ON;
         PRAGMA journal_mode = WAL;
         PRAGMA busy_timeout = 60000;
         PRAGMA temp_store = MEMORY;",
    )?;
    Ok(conn)
}

/// The versions of [`MIGRATIONS`] this database does not have yet.
fn pending(conn: &Connection) -> rusqlite::Result<Vec<&'static Migration>> {
    let mut statement = conn.prepare("SELECT version FROM schema_migrations")?;
    let applied = statement
        .query_map([], |row| row.get::<_, i64>(0))?
        .collect::<rusqlite::Result<Vec<_>>>()?;
    Ok(MIGRATIONS
        .iter()
        .filter(|migration| !applied.contains(&migration.version))
        .collect())
}

/// Applies every pending migration in one transaction: all of them or none,
/// so a failed upgrade leaves the database as it was. Safe to call more than
/// once.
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

    let pending = pending(conn)?;
    if pending.is_empty() {
        return Ok(());
    }

    // A table rebuild (0010) must not cascade or fail half-way on foreign
    // keys; they are checked as a whole after each migration instead (SQLite
    // "making other kinds of table schema changes"). The pragma is a no-op
    // inside a transaction, so it is set around it.
    let enforced: i64 = conn.query_row("PRAGMA foreign_keys", [], |row| row.get(0))?;
    conn.pragma_update(None, "foreign_keys", "OFF")?;
    let applied = apply_all(conn, &pending);
    if enforced != 0 {
        conn.pragma_update(None, "foreign_keys", "ON")?;
    }
    applied
}

fn apply_all(conn: &mut Connection, pending: &[&Migration]) -> Result<(), MigrationError> {
    let transaction = conn.transaction()?;
    for migration in pending {
        apply_one(&transaction, migration)?;
    }
    transaction.commit()?;
    Ok(())
}

fn apply_one(transaction: &Connection, migration: &Migration) -> Result<(), MigrationError> {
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
    Ok(())
}

/// Names of the copies [`upgrade`] makes; only these are ever deleted.
const BACKUP_PREFIX: &str = "audit-truoc-nang-cap-";

/// [`apply_migrations`] for a database with data: first a checked copy into
/// `backup_dir`, and only once that copy is sound the older copies go. A new
/// database, or one with nothing pending, is not copied.
///
/// # Errors
///
/// Returns [`MigrationError`] when the copy fails, before anything is
/// migrated or deleted, or when a migration fails.
pub fn upgrade(
    conn: &mut Connection,
    backup_dir: &Path,
) -> Result<Option<PathBuf>, MigrationError> {
    let known: bool = conn.query_row(
        "SELECT EXISTS (SELECT 1 FROM sqlite_master WHERE name = 'schema_migrations')",
        [],
        |row| row.get(0),
    )?;
    let backup = if known && !pending(conn)?.is_empty() {
        Some(back_up(conn, backup_dir)?)
    } else {
        None
    };
    apply_migrations(conn)?;
    Ok(backup)
}

fn back_up(conn: &Connection, dir: &Path) -> Result<PathBuf, MigrationError> {
    let failed =
        |what: &str, error: &dyn fmt::Display| MigrationError::Backup(format!("{what}: {error}"));
    std::fs::create_dir_all(dir).map_err(|e| failed("create the directory", &e))?;
    let version: i64 = conn.query_row(
        "SELECT COALESCE(MAX(version), 0) FROM schema_migrations",
        [],
        |row| row.get(0),
    )?;
    let stamp: String = conn.query_row(
        "SELECT strftime('%Y%m%d-%H%M%f', 'now', '+7 hours')",
        [],
        |row| row.get(0),
    )?;
    let backup = dir.join(format!("{BACKUP_PREFIX}v{version}-{stamp}.sqlite"));
    // Written under another name first: a half-made file never counts as a copy.
    let partial = dir.join("audit-dang-sao-luu.tmp");
    if partial.exists() {
        std::fs::remove_file(&partial).map_err(|e| failed("remove an unfinished copy", &e))?;
    }
    conn.execute("VACUUM INTO ?1", [partial.to_string_lossy()])
        .map_err(|e| failed("copy", &e))?;
    let check = || -> rusqlite::Result<String> {
        Connection::open_with_flags(&partial, OpenFlags::SQLITE_OPEN_READ_ONLY)?.query_row(
            "PRAGMA integrity_check",
            [],
            |row| row.get(0),
        )
    };
    let sound = check().map_err(|e| failed("check the copy", &e))?;
    if sound != "ok" {
        return Err(MigrationError::Backup(format!(
            "the copy is not sound: {sound}"
        )));
    }
    std::fs::rename(&partial, &backup).map_err(|e| failed("name the copy", &e))?;

    // An older copy that cannot be deleted now goes with the next upgrade.
    for entry in std::fs::read_dir(dir).into_iter().flatten().flatten() {
        let name = entry.file_name();
        let ours = name
            .to_str()
            .is_some_and(|name| name.starts_with(BACKUP_PREFIX) && name.ends_with(".sqlite"));
        if ours && entry.path() != backup {
            let _ = std::fs::remove_file(entry.path());
        }
    }
    Ok(backup)
}

/// Where this database's structure differs from a new one of this build:
/// every table, index or trigger that is missing, extra or defined otherwise.
/// Empty means the next migration meets the structure it was written for.
///
/// # Errors
///
/// Returns [`MigrationError`] when either structure cannot be read.
pub fn schema_drift(conn: &Connection) -> Result<Vec<String>, MigrationError> {
    let objects = |conn: &Connection| -> rusqlite::Result<Vec<(String, String)>> {
        conn.prepare(
            "SELECT type || ' ' || name, COALESCE(sql, '') FROM sqlite_master
             WHERE name NOT LIKE 'sqlite_%' ORDER BY 1",
        )?
        .query_map([], |row| Ok((row.get(0)?, row.get(1)?)))?
        .collect()
    };
    let mut fresh = open_in_memory()?;
    apply_migrations(&mut fresh)?;
    let (expected, actual) = (objects(&fresh)?, objects(conn)?);
    let mut drift: Vec<String> = expected
        .iter()
        .filter(|object| !actual.contains(object))
        .chain(actual.iter().filter(|object| !expected.contains(object)))
        .map(|(name, _)| name.clone())
        .collect();
    drift.sort();
    drift.dedup();
    Ok(drift)
}
