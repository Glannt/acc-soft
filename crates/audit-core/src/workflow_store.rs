//! Stored workflows, their lifecycle and run logs (WF-013, WF-020, WF-021),
//! and the day audit run through a workflow (WF-014). Tables: migrations
//! 0006–0007, all append-only.

use std::collections::{BTreeMap, BTreeSet, HashSet};
use std::fmt;
use std::path::PathBuf;
use std::sync::Arc;

use rusqlite::{Connection, OptionalExtension, Transaction, params};
use serde::Serialize;
use serde_json::{Value, json};
use sha2::{Digest, Sha256};
use uuid::Uuid;
use workflow_engine::catalog::reads_workbook;
use workflow_engine::execute::{NodeRun, RunStatus};
use workflow_engine::model::PortRef;
use workflow_engine::{Node, ValidatedWorkflow, WorkflowError, validate_json, validate_partial};

use crate::combine::{Choice, Conflict, DAY_MISSING, KEY_MISSING, Summary};
use crate::definition_store::{self, DefinitionKind, DefinitionStatus, RunMode, StoredDefinition};
use crate::finding::Finding;
use crate::link::LinkPreview;
use crate::passed::{RunRecords, records_of};
use crate::read_files::ReadCache;
use crate::repository::{AuditError, AuditRun, ReviewError, load_run};
use crate::skipped::{FolderRest, Skipped};
use crate::workflow::{
    Branch, Data, DayRequest, Days, ExcelInput, Ranged, Used, WorkflowRun, run_workflow,
};
use import_engine::source_schema::DOCUMENTS_TABLE;
use import_engine::time::now_vietnam_iso;

pub(crate) fn sha256(text: &str) -> String {
    use std::fmt::Write;
    Sha256::digest(text.as_bytes())
        .iter()
        .fold(String::with_capacity(64), |mut hex, byte| {
            let _ = write!(hex, "{byte:02x}");
            hex
        })
}

// ---------------------------------------------------------------------------
// Versions and lifecycle (WF-020)
// ---------------------------------------------------------------------------

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum VersionStatus {
    Draft,
    Active,
    Retired,
}

impl VersionStatus {
    #[must_use]
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Draft => "DRAFT",
            Self::Active => "ACTIVE",
            Self::Retired => "RETIRED",
        }
    }

    fn parse(value: &str) -> Self {
        match value {
            "ACTIVE" => Self::Active,
            "RETIRED" => Self::Retired,
            _ => Self::Draft,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Origin {
    /// Shipped with the app.
    Builtin,
    /// Saved by the user.
    User,
}

impl Origin {
    #[must_use]
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Builtin => "BUILTIN",
            Self::User => "USER",
        }
    }
}

/// One version with its current status.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct VersionInfo {
    pub version: i64,
    pub status: VersionStatus,
    pub origin: Origin,
    pub sha256: String,
    pub note: Option<String>,
    pub created_at: String,
}

/// Why a version could not be saved or activated.
#[derive(Debug)]
pub enum WorkflowStoreError {
    Invalid(Vec<WorkflowError>),
    Unchanged,
    NotFound,
    VersionNotFound,
    AlreadyActive,
    RunNotFound,
    /// A new workflow name is empty or longer than [`MAX_WORKFLOW_NAME_CHARS`].
    NameInvalid,
    /// Another workflow already has this name.
    NameTaken,
    /// "Lưu trữ" on a workflow that is already archived.
    AlreadyArchived,
    /// "Hiện lại" on a workflow that is not archived.
    NotArchived,
    /// CR-023 §3.5: a configuration could not be read or copied (its code).
    Definition(&'static str),
    Sqlite(rusqlite::Error),
}

impl WorkflowStoreError {
    #[must_use]
    pub fn code(&self) -> &'static str {
        match self {
            Self::Invalid(_) => "WORKFLOW_INVALID",
            Self::Unchanged => "WORKFLOW_UNCHANGED",
            Self::NotFound => "WORKFLOW_NOT_FOUND",
            Self::VersionNotFound => "WORKFLOW_VERSION_NOT_FOUND",
            Self::AlreadyActive => "WORKFLOW_ALREADY_ACTIVE",
            Self::RunNotFound => "WORKFLOW_RUN_NOT_FOUND",
            Self::NameInvalid => "WORKFLOW_NAME_INVALID",
            Self::NameTaken => "WORKFLOW_NAME_TAKEN",
            Self::AlreadyArchived => "WORKFLOW_ALREADY_ARCHIVED",
            Self::NotArchived => "WORKFLOW_NOT_ARCHIVED",
            Self::Definition(code) => code,
            Self::Sqlite(_) => "DATABASE_ERROR",
        }
    }

    /// Each problem of an invalid definition.
    #[must_use]
    pub fn details(&self) -> &[WorkflowError] {
        match self {
            Self::Invalid(details) => details,
            _ => &[],
        }
    }
}

impl fmt::Display for WorkflowStoreError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Invalid(details) => {
                let messages: Vec<&str> = details.iter().map(|d| d.message.as_str()).collect();
                write!(f, "Workflow chưa hợp lệ: {}", messages.join(" "))
            }
            Self::Unchanged => write!(f, "Workflow không đổi so với phiên bản mới nhất."),
            Self::NotFound => write!(f, "Không tìm thấy workflow."),
            Self::VersionNotFound => write!(f, "Không tìm thấy phiên bản workflow này."),
            Self::AlreadyActive => write!(f, "Phiên bản này đang được dùng."),
            Self::RunNotFound => write!(f, "Không tìm thấy lần chạy này."),
            Self::NameInvalid => write!(f, "Tên quy trình cần 1–{MAX_WORKFLOW_NAME_CHARS} ký tự."),
            Self::NameTaken => write!(f, "Đã có quy trình mang tên này; chọn tên khác."),
            Self::AlreadyArchived => write!(f, "Quy trình này đã được lưu trữ."),
            Self::NotArchived => write!(f, "Quy trình này đang hiện, không cần hiện lại."),
            Self::Definition(code) => {
                write!(f, "Không đọc hay chép được một cấu hình (mã {code}).")
            }
            Self::Sqlite(error) => write!(f, "database error: {error}"),
        }
    }
}

impl std::error::Error for WorkflowStoreError {}

impl From<rusqlite::Error> for WorkflowStoreError {
    fn from(error: rusqlite::Error) -> Self {
        Self::Sqlite(error)
    }
}

fn workflow_id(conn: &Connection, key: &str) -> rusqlite::Result<Option<String>> {
    conn.query_row("SELECT id FROM workflow WHERE key = ?1", [key], |row| {
        row.get(0)
    })
    .optional()
}

/// Every version of a workflow with its current status, newest first.
fn versions_of(conn: &Connection, id: &str) -> rusqlite::Result<Vec<VersionInfo>> {
    let mut statement = conn.prepare(
        "SELECT v.version,
                COALESCE((SELECT e.status FROM workflow_version_event e
                          WHERE e.workflow_id = v.workflow_id AND e.version = v.version
                          ORDER BY e.id DESC LIMIT 1), v.status),
                v.origin, v.sha256, v.note, v.created_at
         FROM workflow_version v
         WHERE v.workflow_id = ?1
         ORDER BY v.version DESC",
    )?;
    statement
        .query_map([id], |row| {
            Ok(VersionInfo {
                version: row.get(0)?,
                status: VersionStatus::parse(&row.get::<_, String>(1)?),
                origin: if row.get::<_, String>(2)? == "USER" {
                    Origin::User
                } else {
                    Origin::Builtin
                },
                sha256: row.get(3)?,
                note: row.get(4)?,
                created_at: row.get(5)?,
            })
        })?
        .collect()
}

/// Every version of `key`, newest first.
///
/// # Errors
///
/// [`WorkflowStoreError::NotFound`] or a database error.
pub fn versions(conn: &Connection, key: &str) -> Result<Vec<VersionInfo>, WorkflowStoreError> {
    let id = workflow_id(conn, key)?.ok_or(WorkflowStoreError::NotFound)?;
    Ok(versions_of(conn, &id)?)
}

fn insert_version(
    tx: &Transaction<'_>,
    id: &str,
    definition: &str,
    schema_version: u32,
    origin: Origin,
    note: Option<&str>,
) -> rusqlite::Result<i64> {
    let version: i64 = tx.query_row(
        "SELECT COALESCE(MAX(version), 0) + 1 FROM workflow_version WHERE workflow_id = ?1",
        [id],
        |row| row.get(0),
    )?;
    tx.execute(
        "INSERT INTO workflow_version
             (workflow_id, version, status, schema_version, definition_json, sha256, note,
              created_at, origin)
         VALUES (?1, ?2, 'DRAFT', ?3, ?4, ?5, ?6, ?7, ?8)",
        params![
            id,
            version,
            schema_version,
            definition,
            sha256(definition),
            note,
            now_vietnam_iso(),
            origin.as_str()
        ],
    )?;
    Ok(version)
}

fn definition_json(conn: &Connection, id: &str, version: i64) -> rusqlite::Result<Option<String>> {
    conn.query_row(
        "SELECT definition_json FROM workflow_version WHERE workflow_id = ?1 AND version = ?2",
        params![id, version],
        |row| row.get(0),
    )
    .optional()
}

/// Every problem that keeps `definition` from being saved (WF-010): a step
/// outside the catalog, such as one CR-005 removed, is one of them. Empty
/// when it can be saved.
#[must_use]
pub fn check(definition: &str) -> Vec<WorkflowError> {
    validate_json(definition).err().unwrap_or_default()
}

/// Saves `definition` as a new DRAFT version of `key`; it does not run until
/// activated.
///
/// # Errors
///
/// `WORKFLOW_INVALID` with every problem, `WORKFLOW_UNCHANGED` when equal to
/// the newest version, `WORKFLOW_NOT_FOUND`, or a database error.
pub fn save_draft(
    conn: &Connection,
    key: &str,
    definition: &str,
    note: Option<&str>,
) -> Result<i64, WorkflowStoreError> {
    let problems = check(definition);
    if !problems.is_empty() {
        return Err(WorkflowStoreError::Invalid(problems));
    }
    let validated = validate_json(definition).map_err(WorkflowStoreError::Invalid)?;
    let id = workflow_id(conn, key)?.ok_or(WorkflowStoreError::NotFound)?;
    // Same content, whatever the formatting or key order: not a new version.
    if let Some(newest) = versions_of(conn, &id)?.first() {
        let stored = definition_json(conn, &id, newest.version)?;
        let same = newest.sha256 == sha256(definition)
            || stored.is_some_and(|text| {
                serde_json::from_str::<workflow_engine::model::Workflow>(&text)
                    .is_ok_and(|old| old == validated.workflow)
            });
        if same {
            return Err(WorkflowStoreError::Unchanged);
        }
    }
    let tx = conn.unchecked_transaction()?;
    let version = insert_version(
        &tx,
        &id,
        definition,
        validated.workflow.schema_version,
        Origin::User,
        note,
    )?;
    tx.commit()?;
    log::info!("workflow draft saved: key={key} version={version}");
    Ok(version)
}

/// The working draft of one version (CR-007, WF-101). Never run.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct VersionDraft {
    pub base_version: i64,
    pub definition: String,
    pub updated_at: String,
}

fn existing_version(
    conn: &Connection,
    key: &str,
    version: i64,
) -> Result<String, WorkflowStoreError> {
    let id = workflow_id(conn, key)?.ok_or(WorkflowStoreError::NotFound)?;
    definition_json(conn, &id, version)?.ok_or(WorkflowStoreError::VersionNotFound)?;
    Ok(id)
}

/// The draft kept for `version` of `key`, if any.
///
/// # Errors
///
/// `WORKFLOW_NOT_FOUND`, `WORKFLOW_VERSION_NOT_FOUND`, or a database error.
pub fn version_draft(
    conn: &Connection,
    key: &str,
    version: i64,
) -> Result<Option<VersionDraft>, WorkflowStoreError> {
    let id = existing_version(conn, key, version)?;
    Ok(conn
        .query_row(
            "SELECT definition_json, updated_at FROM workflow_draft
             WHERE workflow_id = ?1 AND base_version = ?2",
            params![id, version],
            |row| {
                Ok(VersionDraft {
                    base_version: version,
                    definition: row.get(0)?,
                    updated_at: row.get(1)?,
                })
            },
        )
        .optional()?)
}

/// "Lưu nháp": overwrites the draft of `version`. A draft may still have
/// problems (it is work in progress); it only has to be a JSON object.
/// The version itself and every run stay as they are.
///
/// # Errors
///
/// `WORKFLOW_INVALID` when not a JSON object, `WORKFLOW_NOT_FOUND`,
/// `WORKFLOW_VERSION_NOT_FOUND`, or a database error.
pub fn save_version_draft(
    conn: &Connection,
    key: &str,
    version: i64,
    definition: &str,
) -> Result<(), WorkflowStoreError> {
    if !matches!(
        serde_json::from_str::<Value>(definition),
        Ok(Value::Object(_))
    ) {
        return Err(WorkflowStoreError::Invalid(check(definition)));
    }
    let id = existing_version(conn, key, version)?;
    conn.execute(
        "INSERT INTO workflow_draft (workflow_id, base_version, definition_json, updated_at)
         VALUES (?1, ?2, ?3, ?4)
         ON CONFLICT (workflow_id, base_version)
         DO UPDATE SET definition_json = excluded.definition_json, updated_at = excluded.updated_at",
        params![id, version, definition, now_vietnam_iso()],
    )?;
    log::info!("workflow version draft saved: key={key} version={version}");
    Ok(())
}

/// Removes the draft of `version` (after "Lưu thành phiên bản", or "Bỏ bản
/// nháp"). No draft is not an error.
///
/// # Errors
///
/// `WORKFLOW_NOT_FOUND`, `WORKFLOW_VERSION_NOT_FOUND`, or a database error.
pub fn discard_version_draft(
    conn: &Connection,
    key: &str,
    version: i64,
) -> Result<(), WorkflowStoreError> {
    let id = existing_version(conn, key, version)?;
    conn.execute(
        "DELETE FROM workflow_draft WHERE workflow_id = ?1 AND base_version = ?2",
        params![id, version],
    )?;
    Ok(())
}

/// CR-023 §3.5 "Lưu" (owner decision, 10/12/2026): rewrites `version` of
/// `key` with `definition` in place and removes its draft. Runs already
/// logged keep their record, but "Chạy lại" then reads the new content (the
/// owner accepted this). The rewrite is recorded as a version event.
///
/// # Errors
///
/// `WORKFLOW_INVALID` with every problem, `WORKFLOW_NOT_FOUND`,
/// `WORKFLOW_VERSION_NOT_FOUND`, or a database error.
pub fn overwrite_version(
    conn: &Connection,
    key: &str,
    version: i64,
    definition: &str,
) -> Result<(), WorkflowStoreError> {
    let tx = conn.unchecked_transaction()?;
    let changed = write_over(&tx, key, version, definition, "Ghi đè khi Lưu")?;
    tx.commit()?;
    log::info!("workflow version overwritten: key={key} version={version} changed={changed}");
    Ok(())
}

/// [`overwrite_version`] inside the caller's transaction; `note` says why.
/// Returns how many versions changed (0 = same content).
fn write_over(
    tx: &Transaction<'_>,
    key: &str,
    version: i64,
    definition: &str,
    note: &str,
) -> Result<usize, WorkflowStoreError> {
    let validated = validate_json(definition).map_err(WorkflowStoreError::Invalid)?;
    let id = existing_version(tx, key, version)?;
    let status = versions_of(tx, &id)?
        .into_iter()
        .find(|v| v.version == version)
        .map_or(VersionStatus::Draft, |v| v.status);
    let changed = tx.execute(
        "UPDATE workflow_version SET definition_json = ?3, sha256 = ?4, schema_version = ?5
         WHERE workflow_id = ?1 AND version = ?2 AND sha256 <> ?4",
        params![
            id,
            version,
            definition,
            sha256(definition),
            validated.workflow.schema_version
        ],
    )?;
    if changed > 0 {
        tx.execute(
            "INSERT INTO workflow_version_event (workflow_id, version, status, note, created_at)
             VALUES (?1, ?2, ?3, ?4, ?5)",
            params![id, version, status.as_str(), note, now_vietnam_iso()],
        )?;
    }
    tx.execute(
        "DELETE FROM workflow_draft WHERE workflow_id = ?1 AND base_version = ?2",
        params![id, version],
    )?;
    Ok(changed)
}

/// CR-045 "Ghi đè" of a received workflow: `key` keeps its name and its runs,
/// and its newest version becomes `definition`. Recorded as a REPLACED event
/// of `actor` naming the transfer.
pub(crate) fn replace_workflow(
    tx: &Transaction<'_>,
    actor: &str,
    key: &str,
    mut definition: Value,
    transfer_id: &str,
) -> Result<(), WorkflowStoreError> {
    let id = workflow_id(tx, key)?.ok_or(WorkflowStoreError::NotFound)?;
    let newest = versions_of(tx, &id)?
        .first()
        .map(|v| v.version)
        .ok_or(WorkflowStoreError::VersionNotFound)?;
    let (name, _) = shown_version(tx, key, newest)?;
    definition["name"] = Value::String(name);
    let note = "Ghi đè bằng quy trình được gửi";
    write_over(tx, key, newest, &definition.to_string(), note)?;
    let event = WorkflowEventKind::Replaced.with_source(actor, (transfer_id, 1));
    record_event(tx, &id, &event)?;
    Ok(())
}

/// The (kind, key param, version param) of each configuration a step reads.
pub(crate) const DEFINITION_PARAMS: [(DefinitionKind, &str, &str); 4] = [
    (DefinitionKind::SourceSchema, "schema", "schema_version"),
    (DefinitionKind::ReconcileSet, "set", "set_version"),
    (DefinitionKind::CriteriaSet, "criteria", "criteria_version"),
    (
        DefinitionKind::Classification,
        "classification",
        "classification_version",
    ),
];

/// Longest name of a workflow the user creates (WF-FR-015).
pub const MAX_WORKFLOW_NAME_CHARS: usize = 80;

/// Creates a workflow named `name` whose first version, a DRAFT, is
/// `definition` (empty for "Tạo quy trình mới", a copy of another version for
/// "Nhân bản thành quy trình mới"). Returns the new workflow's key.
///
/// # Errors
///
/// `WORKFLOW_NAME_INVALID`, `WORKFLOW_NAME_TAKEN`, `WORKFLOW_INVALID`, or a
/// database error.
pub fn create_workflow(
    conn: &Connection,
    actor: &str,
    name: &str,
    definition: &str,
) -> Result<String, WorkflowStoreError> {
    create_workflow_from(conn, actor, name, definition, None)
}

/// [`create_workflow`], recording a clone of version `source.1` of the
/// workflow keyed `source.0` as a `CLONED_FROM` event instead of `CREATED`.
///
/// # Errors
///
/// As [`create_workflow`]; `WORKFLOW_NOT_FOUND` when the source is unknown.
pub fn create_workflow_from(
    conn: &Connection,
    actor: &str,
    name: &str,
    definition: &str,
    source: Option<(&str, i64)>,
) -> Result<String, WorkflowStoreError> {
    let name = checked_name(conn, name, None)?;
    if let Some((source_key, _)) = source {
        workflow_id(conn, source_key)?.ok_or(WorkflowStoreError::NotFound)?;
    }
    let event = match source {
        Some(source) => WorkflowEventKind::ClonedFrom.with_source(actor, source),
        None => WorkflowEventKind::Created.event(actor),
    };
    let tx = conn.unchecked_transaction()?;
    let key = insert_workflow(&tx, &name, definition, event)?;
    tx.commit()?;
    log::info!("workflow created: key={key}");
    Ok(key)
}

/// Writes a new workflow (`name` already checked) and its version 1 inside
/// the caller's transaction; returns its key.
pub(crate) fn insert_workflow(
    tx: &Transaction<'_>,
    name: &str,
    definition: &str,
    event: WorkflowEvent,
) -> Result<String, WorkflowStoreError> {
    // The definition carries the workflow's name too; keep the two equal.
    // Unreadable JSON is left as it is for the validator to report.
    let definition = match serde_json::from_str::<Value>(definition) {
        Ok(Value::Object(mut object)) => {
            object.insert("name".to_string(), Value::String(name.to_string()));
            Value::Object(object).to_string()
        }
        _ => definition.to_string(),
    };
    let key = format!("user-{}", Uuid::new_v4().simple());
    let problems = check(&definition);
    if !problems.is_empty() {
        return Err(WorkflowStoreError::Invalid(problems));
    }
    let validated = validate_json(&definition).map_err(WorkflowStoreError::Invalid)?;
    let id = Uuid::new_v4().to_string();
    tx.execute(
        "INSERT INTO workflow (id, key, name, created_at) VALUES (?1, ?2, ?3, ?4)",
        params![id, key, name, now_vietnam_iso()],
    )?;
    insert_version(
        tx,
        &id,
        &definition,
        validated.workflow.schema_version,
        Origin::User,
        None,
    )?;
    record_event(
        tx,
        &id,
        &WorkflowEvent {
            new_name: Some(name.to_string()),
            ..event
        },
    )?;
    Ok(key)
}

/// CR-042 §2: `true` when `actor` made workflow `key` (new, copied or
/// received). Workflows from before the event log have no maker.
///
/// # Errors
///
/// A database error.
pub fn is_owner(conn: &Connection, key: &str, actor: &str) -> rusqlite::Result<bool> {
    conn.query_row(
        "SELECT EXISTS (SELECT 1 FROM workflow_event e JOIN workflow w ON w.id = e.workflow_id
                        WHERE w.key = ?1 AND e.kind IN ('CREATED', 'CLONED_FROM') AND e.actor = ?2)",
        [key, actor],
        |row| row.get(0),
    )
}

/// What happened to a workflow (WF-086). Append-only, migration 0014.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum WorkflowEventKind {
    Created,
    ClonedFrom,
    Renamed,
    Archived,
    Restored,
    /// Overwritten by a received workflow (CR-045).
    Replaced,
}

impl WorkflowEventKind {
    const ALL: [Self; 6] = [
        Self::Created,
        Self::ClonedFrom,
        Self::Renamed,
        Self::Archived,
        Self::Restored,
        Self::Replaced,
    ];

    #[must_use]
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Created => "CREATED",
            Self::ClonedFrom => "CLONED_FROM",
            Self::Renamed => "RENAMED",
            Self::Archived => "ARCHIVED",
            Self::Restored => "RESTORED",
            Self::Replaced => "REPLACED",
        }
    }

    fn event(self, actor: &str) -> WorkflowEvent {
        WorkflowEvent {
            kind: self,
            old_name: None,
            new_name: None,
            source_key: None,
            source_version: None,
            actor: actor.to_string(),
            at: String::new(),
        }
    }

    pub(crate) fn with_source(self, actor: &str, (key, version): (&str, i64)) -> WorkflowEvent {
        WorkflowEvent {
            source_key: Some(key.to_string()),
            source_version: Some(version),
            ..self.event(actor)
        }
    }
}

/// One stored [`WorkflowEventKind`], oldest first in [`workflow_events`].
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct WorkflowEvent {
    pub kind: WorkflowEventKind,
    pub old_name: Option<String>,
    pub new_name: Option<String>,
    pub source_key: Option<String>,
    pub source_version: Option<i64>,
    pub actor: String,
    pub at: String,
}

fn record_event(tx: &Connection, workflow_id: &str, event: &WorkflowEvent) -> rusqlite::Result<()> {
    tx.execute(
        "INSERT INTO workflow_event
             (workflow_id, kind, old_name, new_name, source_key, source_version, actor, at)
         VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8)",
        params![
            workflow_id,
            event.kind.as_str(),
            event.old_name,
            event.new_name,
            event.source_key,
            event.source_version,
            event.actor,
            now_vietnam_iso(),
        ],
    )?;
    Ok(())
}

/// The trimmed `name` when it is 1–80 characters and no other live
/// (not archived) workflow has it, case ignored.
fn checked_name(
    conn: &Connection,
    name: &str,
    except_key: Option<&str>,
) -> Result<String, WorkflowStoreError> {
    let name = name.trim();
    if name.is_empty() || name.chars().count() > MAX_WORKFLOW_NAME_CHARS {
        return Err(WorkflowStoreError::NameInvalid);
    }
    if live_named(conn, name, except_key)?.is_some() {
        return Err(WorkflowStoreError::NameTaken);
    }
    Ok(name.to_string())
}

/// The key of the live (not archived) workflow named `name`, case ignored.
fn live_named(
    conn: &Connection,
    name: &str,
    except_key: Option<&str>,
) -> rusqlite::Result<Option<String>> {
    Ok(list_workflows(conn)?
        .into_iter()
        .find(|w| {
            !w.archived
                && Some(w.key.as_str()) != except_key
                && w.name.trim().to_lowercase() == name.to_lowercase()
        })
        .map(|w| w.key))
}

/// The live workflow a received one named `name` clashes with, if any.
pub(crate) fn same_name(conn: &Connection, name: &str) -> rusqlite::Result<Option<String>> {
    let name: String = name.trim().chars().take(MAX_WORKFLOW_NAME_CHARS).collect();
    live_named(conn, name.trim_end(), None)
}

/// `name`, or `name (2)`, `name (3)`… when a live workflow has it; cut to
/// fit [`MAX_WORKFLOW_NAME_CHARS`].
pub(crate) fn free_name(conn: &Connection, name: &str) -> Result<String, WorkflowStoreError> {
    let mut number = 1;
    loop {
        let suffix = match number {
            1 => String::new(),
            _ => format!(" ({number})"),
        };
        let room = MAX_WORKFLOW_NAME_CHARS - suffix.chars().count();
        let base: String = name.trim().chars().take(room).collect();
        match checked_name(conn, &format!("{}{suffix}", base.trim_end()), None) {
            Err(WorkflowStoreError::NameTaken) => number += 1,
            done => return done,
        }
    }
}

/// The name `key` is shown by and the definition of its saved `version`.
pub(crate) fn shown_version(
    conn: &Connection,
    key: &str,
    version: i64,
) -> Result<(String, String), WorkflowStoreError> {
    let id = existing_version(conn, key, version)?;
    let text = definition_json(conn, &id, version)?.ok_or(WorkflowStoreError::VersionNotFound)?;
    let name = list_workflows(conn)?
        .into_iter()
        .find(|w| w.key == key)
        .map(|w| w.name)
        .ok_or(WorkflowStoreError::NotFound)?;
    Ok((name, text))
}

fn is_archived(conn: &Connection, workflow_id: &str) -> rusqlite::Result<bool> {
    let newest: Option<String> = conn
        .query_row(
            "SELECT kind FROM workflow_event
             WHERE workflow_id = ?1 AND kind IN ('ARCHIVED', 'RESTORED')
             ORDER BY id DESC LIMIT 1",
            [workflow_id],
            |row| row.get(0),
        )
        .optional()?;
    Ok(newest.as_deref() == Some("ARCHIVED"))
}

/// The name given by the newest "Đổi tên", if any.
fn renamed_to(conn: &Connection, workflow_id: &str) -> rusqlite::Result<Option<String>> {
    conn.query_row(
        "SELECT new_name FROM workflow_event
         WHERE workflow_id = ?1 AND kind = 'RENAMED' ORDER BY id DESC LIMIT 1",
        [workflow_id],
        |row| row.get(0),
    )
    .optional()
}

/// "Đổi tên": only the display name changes; versions, their SHA-256 and
/// past runs stay as they are (WF-FR-015).
///
/// # Errors
///
/// `WORKFLOW_NOT_FOUND`, `WORKFLOW_NAME_INVALID`, `WORKFLOW_NAME_TAKEN`, or a
/// database error.
pub fn rename_workflow(
    conn: &Connection,
    actor: &str,
    key: &str,
    name: &str,
) -> Result<(), WorkflowStoreError> {
    let id = workflow_id(conn, key)?.ok_or(WorkflowStoreError::NotFound)?;
    let name = checked_name(conn, name, Some(key))?;
    let old = list_workflows(conn)?
        .into_iter()
        .find(|w| w.key == key)
        .map(|w| w.name);
    let tx = conn.unchecked_transaction()?;
    record_event(
        &tx,
        &id,
        &WorkflowEvent {
            old_name: old,
            new_name: Some(name),
            ..WorkflowEventKind::Renamed.event(actor)
        },
    )?;
    tx.commit()?;
    log::info!("workflow renamed: key={key}");
    Ok(())
}

/// "Lưu trữ": hidden from the default list, never deleted; its runs still open.
///
/// # Errors
///
/// `WORKFLOW_NOT_FOUND`, `WORKFLOW_ALREADY_ARCHIVED`, or a database error.
pub fn archive_workflow(
    conn: &Connection,
    actor: &str,
    key: &str,
) -> Result<(), WorkflowStoreError> {
    let id = workflow_id(conn, key)?.ok_or(WorkflowStoreError::NotFound)?;
    if is_archived(conn, &id)? {
        return Err(WorkflowStoreError::AlreadyArchived);
    }
    record_event(conn, &id, &WorkflowEventKind::Archived.event(actor))?;
    log::info!("workflow archived: key={key}");
    Ok(())
}

/// "Hiện lại" an archived workflow. Refused while another live workflow has
/// its name, so names stay unique among live workflows.
///
/// # Errors
///
/// `WORKFLOW_NOT_FOUND`, `WORKFLOW_NOT_ARCHIVED`, `WORKFLOW_NAME_TAKEN`, or a
/// database error.
pub fn restore_workflow(
    conn: &Connection,
    actor: &str,
    key: &str,
) -> Result<(), WorkflowStoreError> {
    let id = workflow_id(conn, key)?.ok_or(WorkflowStoreError::NotFound)?;
    if !is_archived(conn, &id)? {
        return Err(WorkflowStoreError::NotArchived);
    }
    let name = list_workflows(conn)?
        .into_iter()
        .find(|w| w.key == key)
        .map_or_else(String::new, |w| w.name);
    checked_name(conn, &name, Some(key))?;
    record_event(conn, &id, &WorkflowEventKind::Restored.event(actor))?;
    log::info!("workflow restored: key={key}");
    Ok(())
}

/// Every event of a workflow, oldest first.
///
/// # Errors
///
/// `WORKFLOW_NOT_FOUND`, or a database error.
pub fn workflow_events(
    conn: &Connection,
    key: &str,
) -> Result<Vec<WorkflowEvent>, WorkflowStoreError> {
    let id = workflow_id(conn, key)?.ok_or(WorkflowStoreError::NotFound)?;
    let mut statement = conn.prepare(
        "SELECT kind, old_name, new_name, source_key, source_version, actor, at
         FROM workflow_event WHERE workflow_id = ?1 ORDER BY id",
    )?;
    let events = statement
        .query_map([&id], |row| {
            let kind: String = row.get(0)?;
            Ok(WorkflowEvent {
                // The CHECK constraint keeps `kind` to these six.
                kind: WorkflowEventKind::ALL
                    .into_iter()
                    .find(|k| k.as_str() == kind)
                    .unwrap_or(WorkflowEventKind::Created),
                old_name: row.get(1)?,
                new_name: row.get(2)?,
                source_key: row.get(3)?,
                source_version: row.get(4)?,
                actor: row.get(5)?,
                at: row.get(6)?,
            })
        })?
        .collect::<rusqlite::Result<_>>()?;
    Ok(events)
}

/// A version of a workflow, validated, ready to run.
#[derive(Debug, Clone)]
pub struct ActiveWorkflow {
    pub workflow_id: String,
    pub key: String,
    pub version: i64,
    pub sha256: String,
    /// The definition as stored, copied into the history of each run (CR-041).
    pub definition: String,
    pub validated: ValidatedWorkflow,
}

fn load_version(
    conn: &Connection,
    workflow_id: &str,
    key: &str,
    version: i64,
) -> Result<ActiveWorkflow, AuditError> {
    let (sha256, definition): (String, String) = conn
        .query_row(
            "SELECT sha256, definition_json FROM workflow_version
             WHERE workflow_id = ?1 AND version = ?2",
            params![workflow_id, version],
            |row| Ok((row.get(0)?, row.get(1)?)),
        )
        .optional()?
        .ok_or_else(|| AuditError::Workflow {
            code: VERSION_NOT_FOUND.to_string(),
        })?;
    ready_to_run(workflow_id, key, version, sha256, definition)
}

const VERSION_NOT_FOUND: &str = "WORKFLOW_VERSION_NOT_FOUND";

/// The workflow a logged run kept a copy of, for a version that is gone:
/// the upgrade to one version per workflow (CR-043 §4) removed the older ones.
fn load_from_run(
    conn: &Connection,
    run_id: &str,
    workflow_id: &str,
    key: &str,
    version: i64,
) -> Result<ActiveWorkflow, AuditError> {
    let (sha256, definition): (String, String) = conn.query_row(
        "SELECT json_extract(snapshot_json, '$.sha256'),
                json_extract(snapshot_json, '$.definition')
         FROM workflow_run WHERE id = ?1",
        [run_id],
        |row| Ok((row.get(0)?, row.get(1)?)),
    )?;
    ready_to_run(workflow_id, key, version, sha256, definition)
}

fn ready_to_run(
    workflow_id: &str,
    key: &str,
    version: i64,
    sha256: String,
    definition: String,
) -> Result<ActiveWorkflow, AuditError> {
    // CR-005: a version with a removed step stays viewable but never runs again.
    let removed = parse_definition(&definition).is_ok_and(|workflow| {
        workflow
            .nodes
            .iter()
            .any(|node| workflow_engine::catalog::spec(&node.kind).is_none())
    });
    let code = if removed {
        "WORKFLOW_STEP_REMOVED"
    } else {
        "WORKFLOW_INVALID"
    };
    let validated = validate_json(&definition).map_err(|_| AuditError::Workflow {
        code: code.to_string(),
    })?;
    Ok(ActiveWorkflow {
        workflow_id: workflow_id.to_string(),
        key: key.to_string(),
        version,
        sha256,
        definition,
        validated,
    })
}

// ---------------------------------------------------------------------------
// Run logs (WF-013) and inputs (WF-021)
// ---------------------------------------------------------------------------

/// How a run started and what it repeats.
pub struct RunOrigin<'a> {
    pub trigger: &'a str,
    pub started_at: &'a str,
    pub inputs: Option<&'a Value>,
    pub rerun_of: Option<&'a str>,
}

/// CR-041: what a run ran, kept with the run: the workflow and the content of
/// every configuration it read. "Lưu" rewrites those in place, so the history
/// never reads them again.
fn snapshot(workflow: &ActiveWorkflow, used: &Used) -> rusqlite::Result<Value> {
    let definition: Value = serde_json::from_str(&workflow.definition)
        .map_err(|error| rusqlite::Error::ToSqlConversionFailure(Box::new(error)))?;
    let definitions: Vec<Value> = used
        .definitions
        .iter()
        .zip(&used.contents)
        .map(|((kind, def), content)| {
            json!({
                "kind": kind.as_str(), "key": def.key, "version": def.version,
                "sha256": def.sha256, "definition": content,
            })
        })
        .collect();
    Ok(json!({ "definition": definition, "sha256": workflow.sha256, "definitions": definitions }))
}

/// Writes the run log once, after the run.
///
/// # Errors
///
/// A database error.
pub fn record_run(
    conn: &mut Connection,
    workflow: &ActiveWorkflow,
    request: &DayRequest,
    origin: &RunOrigin<'_>,
    run: &WorkflowRun,
) -> rusqlite::Result<String> {
    let id = Uuid::new_v4().to_string();
    let tx = conn.transaction()?;
    let snapshot = snapshot(workflow, &run.used)?;
    tx.execute(
        "INSERT INTO workflow_run (id, workflow_key, version, business_date, trigger, status,
                                   started_at, completed_at, audit_run_id, inputs_json, rerun_of,
                                   snapshot_json)
         VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11, ?12)",
        params![
            id,
            workflow.key,
            workflow.version,
            request.date,
            origin.trigger,
            run.report.status.as_str(),
            origin.started_at,
            now_vietnam_iso(),
            run.audit_run_id,
            origin.inputs.map(Value::to_string),
            origin.rerun_of,
            snapshot.to_string()
        ],
    )?;
    for (seq, node) in run.report.nodes.iter().enumerate() {
        let skip = node
            .skip
            .as_ref()
            .map(|skip| serde_json::to_string(skip).unwrap_or_default());
        let missing = serde_json::to_string(&node.missing_inputs).unwrap_or_else(|_| "[]".into());
        let count = |value: usize| i64::try_from(value).unwrap_or(i64::MAX);
        tx.execute(
            "INSERT INTO workflow_node_run (run_id, seq, node_id, node_kind, status, skip_json,
                                            error_code, records_in, records_out, duration_ms,
                                            missing_inputs_json)
             VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11)",
            params![
                id,
                count(seq),
                node.node_id,
                node.node_kind,
                node.status.as_str(),
                skip,
                node.error_code,
                count(node.records_in),
                count(node.records_out),
                i64::try_from(node.duration_ms).unwrap_or(i64::MAX),
                missing
            ],
        )?;
    }
    tx.commit()?;
    Ok(id)
}

/// A day audited through a workflow.
#[derive(Debug, Clone)]
pub struct DayRun {
    pub run: AuditRun,
    pub workflow_run_id: String,
    pub status: RunStatus,
    pub workflow_version: i64,
}

fn finish(
    conn: &Connection,
    workflow: &ActiveWorkflow,
    run: &WorkflowRun,
    workflow_run_id: String,
) -> Result<DayRun, AuditError> {
    let Some(audit_run_id) = run.audit_run_id.clone() else {
        let code = run
            .store_error
            .clone()
            .or_else(|| {
                run.report
                    .nodes
                    .iter()
                    .find_map(|node| node.error_code.clone())
            })
            .unwrap_or_else(|| "WORKFLOW_FAILED".to_string());
        return Err(AuditError::Workflow { code });
    };
    let stored = load_run(conn, &audit_run_id).map_err(|error| match error {
        ReviewError::Sqlite(inner) => AuditError::Sqlite(inner),
        other => AuditError::Workflow {
            code: other.code().to_string(),
        },
    })?;
    Ok(DayRun {
        run: stored,
        workflow_run_id,
        status: run.report.status,
        workflow_version: workflow.version,
    })
}

/// Runs a logged run again with the same workflow version, files and
/// definition versions (WF-021, WF-078). The new run is logged with
/// `rerun_of` and stored as a new audit run; the old one is untouched.
///
/// # Errors
///
/// `WORKFLOW_RUN_NOT_FOUND`; `RERUN_NOT_POSSIBLE` for a run logged before
/// inputs were recorded; `WORKFLOW_STEP_REMOVED` for a version with a step
/// CR-005 removed; `WORKFLOW_FAILED` or a step's code when nothing was stored.
pub fn rerun(conn: &mut Connection, workflow_run_id: &str) -> Result<DayRun, AuditError> {
    type RunRow = (String, i64, String, Option<String>);
    let row: Option<RunRow> = conn
        .query_row(
            "SELECT workflow_key, version, business_date, inputs_json
             FROM workflow_run WHERE id = ?1",
            [workflow_run_id],
            |row| Ok((row.get(0)?, row.get(1)?, row.get(2)?, row.get(3)?)),
        )
        .optional()?;
    let Some((key, version, date, inputs)) = row else {
        return Err(AuditError::WorkflowRunNotFound);
    };
    let id = workflow_id(conn, &key)?.ok_or_else(|| AuditError::Workflow {
        code: "WORKFLOW_NOT_FOUND".to_string(),
    })?;
    let not_possible = || AuditError::Workflow {
        code: "RERUN_NOT_POSSIBLE".to_string(),
    };
    let mut inputs: Value = inputs
        .and_then(|json| serde_json::from_str(&json).ok())
        .ok_or_else(not_possible)?;
    let workflow = match load_version(conn, &id, &key, version) {
        Err(AuditError::Workflow { code }) if code == VERSION_NOT_FOUND => {
            load_from_run(conn, workflow_run_id, &id, &key, version)?
        }
        found => found?,
    };
    let request = DayRequest {
        date: date.clone(),
        // The same files, refused if their SHA-256 changed (WF-078).
        excel: excel_inputs(&inputs),
        // The same definition versions, even if another one is active now.
        replay: replayed_definitions(&inputs),
        rest: known_rest(&inputs).ok_or_else(not_possible)?,
        choices: choices_in(&inputs).ok_or_else(not_possible)?,
        ranges: ranges_in(&inputs).ok_or_else(not_possible)?,
        ..DayRequest::default()
    };
    let started_at = now_vietnam_iso();
    let run = run_workflow(conn, &workflow.validated, &request);
    // What happened in the steps belongs to this run, not to the old one.
    if let Some(inputs) = inputs.as_object_mut() {
        inputs.remove("problem_files");
        inputs.remove("branches");
        inputs.remove("skipped");
        inputs.remove("combined");
        inputs.remove("ranged");
    }
    add_happened(&mut inputs, &run.used);
    let origin = RunOrigin {
        trigger: "rerun",
        started_at: &started_at,
        inputs: Some(&inputs),
        rerun_of: Some(workflow_run_id),
    };
    let new_id = record_run(conn, &workflow, &request, &origin, &run)?;
    finish(conn, &workflow, &run, new_id)
}

// ---------------------------------------------------------------------------
// Runs started from the editor (WF-078): one file per "Tệp Excel" step.
// ---------------------------------------------------------------------------

/// A run started from the editor.
#[derive(Debug, Clone)]
pub struct EditorRun {
    pub mode: RunMode,
    /// Why the run is a trial (nothing stored); empty for a real run.
    pub trial_reasons: Vec<String>,
    pub status: RunStatus,
    pub nodes: Vec<NodeRun>,
    /// Real runs only.
    pub workflow_run_id: Option<String>,
    pub audit_run_id: Option<String>,
    /// What the run found, stored or not.
    pub findings: Vec<Finding>,
    /// The records that passed every step, and those not decided.
    pub records: RunRecords,
    /// CR-019: the finding codes each step produces, by step id, so the
    /// canvas can show a step's own findings.
    pub rule_codes: BTreeMap<String, Vec<String>>,
    /// CR-022: each "Đối soát" step's table, so the editor shows it after a
    /// run as a stored run does (nothing is stored for a trial).
    pub reconciles: Vec<Arc<crate::user_steps::UserReconciled>>,
    /// CR-023: each "Lọc bảng" step's table (first rows only), so a run
    /// shows what the step kept.
    pub filters: Vec<FilterTable>,
    /// Each "Kiểm tra" step's input and the result of every record.
    pub check_tables: Vec<CheckTable>,
    /// CR-023: the files (with SHA-256) and definition versions a run of a
    /// saved version used, to store it later; `None` for a draft.
    pub inputs: Option<Value>,
    /// CR-042 §5: the workbooks "Xuất Excel" steps wrote.
    pub exported: Vec<PathBuf>,
    /// LNK-003: step id → the name of the file that stopped it.
    pub problem_files: BTreeMap<String, String>,
    /// CR-044 §5: "Phân loại" step → how many records each output got.
    pub branches: BTreeMap<String, Vec<Branch>>,
    /// CR-046 §3.1: folder step → the files of its folder it did not read.
    pub skipped: BTreeMap<String, Vec<Skipped>>,
    /// CMB-003: "Gộp các tệp" step → what it did.
    pub combined: BTreeMap<String, Summary>,
    /// CR-046 §3.3: "Lọc dòng" step → what its range of days left out.
    pub ranged: BTreeMap<String, Ranged>,
    /// CMB-003: what the user has to pick a file for before anything runs.
    pub conflicts: BTreeMap<String, Vec<Conflict>>,
}

fn reconciles_of(run: &WorkflowRun) -> Vec<Arc<crate::user_steps::UserReconciled>> {
    run.report
        .nodes
        .iter()
        .filter_map(|node| match run.report.output(&node.node_id, "table") {
            Some(Data::Reconciled(table)) => Some(Arc::clone(table)),
            _ => None,
        })
        .collect()
}

/// Most rows of a "Lọc bảng" step a run returns for display.
pub const FILTER_ROWS_SHOWN: usize = 500;

/// CR-023: what a "Lọc bảng" step kept, or (CR-027) the table a "Gom nhóm"
/// step made, for display after a run.
#[derive(Debug, Clone)]
pub struct FilterTable {
    pub node_id: String,
    /// The output shown: "table", or another of "Gộp các tệp".
    pub port: &'static str,
    pub file_name: String,
    /// Every file by its number in the rows (LNK-003); empty for totals.
    pub files: Vec<String>,
    /// CR-044 §4: the tables joined into each row, by the row's `parts`.
    pub parts: Vec<String>,
    /// Where to read the source lines of a joined table, by file number.
    pub sources: Vec<TableFile>,
    pub sheet: String,
    /// The kept columns of the line table.
    pub columns: Vec<import_engine::source_schema::ColumnSpec>,
    /// Lines kept.
    pub total: usize,
    /// Lines left out by the file's row filter and by "Lọc bảng" steps.
    pub filtered_rows: usize,
    /// The first [`FILTER_ROWS_SHOWN`] kept lines, with their Excel rows.
    pub rows: Vec<import_engine::source_table::TableRecord>,
    /// CR-027: what the step could not place (lines without a group key,
    /// group values that disagree); never cell values.
    pub issues: Vec<import_engine::source_table::TableIssue>,
}

/// A file a joined table's rows come from, to read its lines again
/// ("Thẻ đơn", CR-044 §6).
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct TableFile {
    pub path: String,
    pub sha256: String,
    pub schema: String,
    pub schema_version: i64,
}

/// The files of a joined table, in their order; empty for other tables.
fn joined_files(table: &crate::user_steps::UserTable, used: &Used) -> Vec<TableFile> {
    if table.parts.is_empty() {
        return Vec::new();
    }
    let path = |file: &crate::user_steps::FileRef| {
        let mut read = used.files.values().flatten();
        read.find(|(_, f)| f == file)
            .map(|(path, _)| path.to_string_lossy().into_owned())
    };
    table
        .files
        .iter()
        .map(|file| TableFile {
            path: path(file).unwrap_or_default(),
            sha256: file.sha256.clone(),
            schema: file.schema.key.clone(),
            schema_version: file.schema.version,
        })
        .collect()
}

fn filter_table(node_id: &str, table: &crate::user_steps::UserTable, used: &Used) -> FilterTable {
    let lines = &table.table;
    FilterTable {
        node_id: node_id.to_string(),
        port: "table",
        file_name: crate::user_steps::file_names(&table.files),
        files: table.files.iter().map(|f| f.file_name.clone()).collect(),
        parts: table.parts.clone(),
        sources: joined_files(table, used),
        sheet: crate::user_steps::sheet_names(&table.files),
        columns: table.columns.clone(),
        total: lines.records.len(),
        filtered_rows: lines.filtered_rows,
        issues: lines.issues.clone(),
        rows: lines
            .records
            .iter()
            .take(FILTER_ROWS_SHOWN)
            .cloned()
            .collect(),
    }
}

/// CR-034: the one record of a "Tính tổng" step, shown like a step's table.
/// Its row is not an Excel row; each issue names its table in its message.
fn totals_filter(node_id: &str, totals: &crate::user_steps::UserTotals) -> FilterTable {
    let file_name = match &totals.right {
        Some(right) => format!(
            "{} + {}",
            crate::user_steps::file_names(&totals.left),
            crate::user_steps::file_names(right)
        ),
        None => crate::user_steps::file_names(&totals.left),
    };
    FilterTable {
        node_id: node_id.to_string(),
        port: "table",
        file_name,
        files: Vec::new(),
        parts: Vec::new(),
        sources: Vec::new(),
        sheet: String::new(),
        columns: totals.columns.clone(),
        total: totals.table.records.len(),
        filtered_rows: 0,
        issues: totals.table.issues.clone(),
        rows: totals.table.records.clone(),
    }
}

/// CMB-003: the combined table, the duplicates, and the lines without a code or
/// a day on their own, however far down the table they are.
fn combined_tables(run: &WorkflowRun, node: &str) -> Vec<FilterTable> {
    let combined = match run.report.output(node, "table") {
        Some(Data::Table(table)) => table.as_ref(),
        Some(Data::Tables(tables)) => match tables.iter().find(|t| t.key == DOCUMENTS_TABLE) {
            Some(documents) => &documents.table,
            None => return Vec::new(),
        },
        _ => return Vec::new(),
    };
    let mut shown = vec![filter_table(node, combined, &run.used)];
    if let Some(Data::Table(duplicates)) = run.report.output(node, "duplicates") {
        shown.push(FilterTable {
            port: "duplicates",
            ..filter_table(node, duplicates, &run.used)
        });
    }
    for (port, code) in [("keyless", KEY_MISSING), ("undated", DAY_MISSING)] {
        let issue = combined.table.issues.iter().find(|i| i.code == code);
        let rows: HashSet<_> = issue.into_iter().flat_map(|i| &i.rows).collect();
        let found = combined
            .table
            .records
            .iter()
            .filter(|r| rows.contains(&r.row));
        let total = found.clone().count();
        if total > 0 {
            shown.push(FilterTable {
                port,
                total,
                rows: found.take(FILTER_ROWS_SHOWN).cloned().collect(),
                issues: Vec::new(),
                ..filter_table(node, combined, &run.used)
            });
        }
    }
    shown
}

/// CR-046 §3.3: the lines a range of days left out, when there are any.
fn left_out_tables(run: &WorkflowRun) -> impl Iterator<Item = FilterTable> {
    run.used.left_out.iter().flat_map(move |(node, lists)| {
        let shown = lists.iter().map(move |(port, table)| {
            let kept = filter_table(node, table, &run.used);
            let total = match (*port, run.used.ranged.get(node)) {
                // Only the first of these lines are kept.
                ("outside", Some(ranged)) => ranged.outside,
                _ => kept.total,
            };
            FilterTable {
                port,
                total,
                ..kept
            }
        });
        shown.filter(|table| table.total > 0)
    })
}

fn filters_of(run: &WorkflowRun) -> Vec<FilterTable> {
    let combined = run
        .report
        .nodes
        .iter()
        .filter(|node| node.node_kind == "table.combine")
        .flat_map(|node| combined_tables(run, &node.node_id));
    run.report
        .nodes
        .iter()
        .filter(|node| {
            matches!(
                node.node_kind.as_str(),
                "table.filter" | "table.group" | "table.link" | "table.totals" | "table.classify"
            )
        })
        .map(|node| {
            let port = if node.node_kind == "table.classify" {
                "all"
            } else {
                "table"
            };
            (node, run.report.output(&node.node_id, port))
        })
        .filter_map(|(node, output)| match output {
            Some(Data::Table(table)) => Some(filter_table(&node.node_id, table, &run.used)),
            Some(Data::Totals(totals)) => Some(totals_filter(&node.node_id, totals)),
            _ => None,
        })
        .chain(combined)
        .chain(left_out_tables(run))
        .collect()
}

/// What a "Kiểm tra" step read and the result of each record, passed ones
/// too, for display after a run (owner, 11/12/2026). First rows only.
#[derive(Debug, Clone)]
pub struct CheckTable {
    pub node_id: String,
    /// The file lines the step checked; `None` when it read a
    /// reconciliation table (shown with its "Đối soát" step).
    pub input: Option<FilterTable>,
    /// How many records the step checked.
    pub total: usize,
    /// One per record, in the order of the input lines.
    pub results: Vec<crate::user_steps::RecordOutcome>,
}

fn checks_of(run: &WorkflowRun, workflow: &workflow_engine::model::Workflow) -> Vec<CheckTable> {
    workflow
        .nodes
        .iter()
        .filter(|node| node.kind == "check.criteria")
        .filter_map(|node| {
            let Some(Data::Findings(set)) = run.report.output(&node.id, "findings") else {
                return None;
            };
            let mut results: Vec<_> = set
                .outcomes
                .iter()
                .filter(|outcome| outcome.node == node.id)
                .cloned()
                .collect();
            // Of too many groups to show, the ones to look at come first.
            // Lines keep their place: they are matched with the input rows.
            if results.len() > FILTER_ROWS_SHOWN && results.iter().any(|r| !r.lines.is_empty()) {
                results.sort_by_key(|r| r.outcome == crate::criteria::Outcome::NoMatch);
            }
            let input = workflow
                .edges
                .iter()
                .find(|edge| edge.to.node == node.id && edge.to.port == "table")
                .and_then(
                    |edge| match run.report.output(&edge.from.node, &edge.from.port) {
                        Some(Data::Totals(totals)) => Some(totals_filter(&node.id, totals)),
                        // CR-038: the table the step picked of a file with several.
                        data => crate::workflow::table_input(data, node, "table")
                            .ok()
                            .flatten()
                            .map(|table| filter_table(&node.id, table, &run.used)),
                    },
                );
            Some(CheckTable {
                node_id: node.id.clone(),
                input,
                total: results.len(),
                results: results.into_iter().take(FILTER_ROWS_SHOWN).collect(),
            })
        })
        .collect()
}
fn rule_codes_by_node(conn: &Connection, nodes: &[Node]) -> BTreeMap<String, Vec<String>> {
    nodes
        .iter()
        .map(|node| {
            (
                node.id.clone(),
                crate::workflow::rule_codes(conn, node, None),
            )
        })
        .filter(|(_, codes)| !codes.is_empty())
        .collect()
}

/// CR-023: what every check and reconcile step found, stored or not, even
/// when another step failed.
/// The findings of a run, and the records that passed or were not decided.
fn judged_by(run: &WorkflowRun) -> (Vec<Finding>, RunRecords) {
    let set = crate::workflow::gather(&run.report, false).unwrap_or_default();
    let read = run.used.files.values().flatten();
    let files = read
        .map(|(_, file)| (file.sha256.clone(), file.file_name.clone()))
        .collect();
    let records = records_of(&set, files);
    (set.findings, records)
}

/// Adds what the user-defined steps used to a run's inputs: the files (to
/// run again, with their SHA-256) and every definition version.
fn add_used(inputs: &mut Value, used: &Used) {
    let mut excel = serde_json::Map::new();
    for (node, files) in &used.files {
        let mut read: Vec<Value> = files
            .iter()
            .map(|(path, file)| {
                json!({
                    "path": path.to_string_lossy(),
                    "file_name": file.file_name,
                    "sha256": file.sha256,
                })
            })
            .collect();
        // One file is stored as before LNK-003, several as a list.
        let read = if read.len() == 1 {
            read.remove(0)
        } else {
            Value::Array(read)
        };
        excel.insert(node.clone(), read);
        if let Some(sources) = inputs["sources"].as_array_mut() {
            sources.extend(files.iter().map(|(_, file)| {
                json!({
                    "file_type": "EXCEL",
                    "file_name": file.file_name,
                    "sha256": file.sha256,
                    "profile_version": file.schema.version,
                    "node": node,
                })
            }));
        }
    }
    add_happened(inputs, used);
    inputs["excel_files"] = Value::Object(excel);
    inputs["definitions"] = used
        .definitions
        .iter()
        .map(|(kind, def)| {
            json!({ "kind": kind.as_str(), "key": def.key, "version": def.version,
                    "sha256": def.sha256 })
        })
        .collect();
}

/// Logs what happened in the steps of a run: file names and counts only.
fn add_happened(inputs: &mut Value, used: &Used) {
    if !used.problem_files.is_empty() {
        inputs["problem_files"] = json!(used.problem_files);
    }
    if !used.branches.is_empty() {
        inputs["branches"] = json!(used.branches);
    }
    if !used.skipped.is_empty() {
        inputs["skipped"] = json!(used.skipped);
    }
    if !used.combined.is_empty() {
        inputs["combined"] = json!(used.combined);
    }
    if !used.ranged.is_empty() {
        inputs["ranged"] = json!(used.ranged);
    }
}

/// The files the user picked in a logged run. `None` when they cannot be read:
/// the run must not be repeated without them.
fn choices_in(inputs: &Value) -> Option<BTreeMap<String, Vec<Choice>>> {
    match inputs.get("choices") {
        None => Some(BTreeMap::new()),
        Some(choices) => serde_json::from_value(choices.clone()).ok(),
    }
}

/// The days picked in a logged run, likewise.
fn ranges_in(inputs: &Value) -> Option<BTreeMap<String, Days>> {
    match inputs.get("ranges") {
        None => Some(BTreeMap::new()),
        Some(ranges) => serde_json::from_value(ranges.clone()).ok(),
    }
}

/// The files a logged run left out, by step. `None` when they cannot be read:
/// the run must not be repeated as if it had them all.
fn skipped_files(inputs: &Value) -> Option<BTreeMap<String, Vec<Skipped>>> {
    match inputs.get("skipped") {
        None => Some(BTreeMap::new()),
        Some(files) => serde_json::from_value(files.clone()).ok(),
    }
}

fn known_rest(inputs: &Value) -> Option<BTreeMap<String, FolderRest>> {
    let steps = skipped_files(inputs)?.into_iter();
    Some(
        steps
            .map(|(step, files)| (step, FolderRest::Known(files)))
            .collect(),
    )
}

/// The definition versions a logged run used, by (kind, key).
fn replayed_definitions(inputs: &Value) -> BTreeMap<(String, String), i64> {
    inputs["definitions"]
        .as_array()
        .map(|items| {
            items
                .iter()
                .filter_map(|item| {
                    Some((
                        (
                            item["kind"].as_str()?.to_string(),
                            item["key"].as_str()?.to_string(),
                        ),
                        item["version"].as_i64()?,
                    ))
                })
                .collect()
        })
        .unwrap_or_default()
}

/// The files a logged run read, by step, to read them again. A step with an
/// entry that cannot be read is left out whole, never run with fewer files.
fn excel_inputs(inputs: &Value) -> BTreeMap<String, Vec<ExcelInput>> {
    let one = |file: &Value| {
        Some(ExcelInput {
            path: PathBuf::from(file["path"].as_str()?),
            sha256: file["sha256"].as_str().map(str::to_string),
        })
    };
    inputs["excel_files"]
        .as_object()
        .into_iter()
        .flatten()
        .filter_map(|(node, files)| {
            let files = match files {
                Value::Array(files) => files.iter().map(one).collect::<Option<Vec<_>>>()?,
                file => vec![one(file)?],
            };
            Some((node.clone(), files))
        })
        .collect()
}

/// Files picked for a new run: whatever they hold now.
fn new_inputs(paths: &[PathBuf]) -> Vec<ExcelInput> {
    paths
        .iter()
        .map(|path| ExcelInput {
            path: path.clone(),
            sha256: None,
        })
        .collect()
}

/// Runs one saved version of a workflow for `date` with the files given
/// per "Tệp Excel" step (`source.excel`); each user step uses its pinned
/// definition version, else the newest.
///
/// CR-023: the run is kept in memory only, unless `store` ("Luôn lưu khi
/// chạy"): then it is logged and stored. The result carries `inputs` (files
/// with their SHA-256, definition versions) for [`save_editor_run`].
///
/// # Errors
///
/// `WORKFLOW_NOT_FOUND`, `WORKFLOW_VERSION_NOT_FOUND`, `WORKFLOW_INVALID`,
/// or a database error. A step that fails is not an error: it is in `nodes`.
pub fn run_from_editor(
    conn: &mut Connection,
    key: &str,
    version: i64,
    date: &str,
    files: &BTreeMap<String, Vec<PathBuf>>,
    store: bool,
) -> Result<EditorRun, AuditError> {
    let options = RunOptions {
        store,
        ..RunOptions::default()
    };
    run_with(conn, key, version, date, files, options)
}

/// What a run of a saved version may do besides reading its files.
#[derive(Debug, Clone, Default)]
pub struct RunOptions {
    /// Log and store the run ("Luôn lưu khi chạy").
    pub store: bool,
    /// CR-042 §5: where "Xuất Excel" steps write; `None` writes nothing.
    pub output_dir: Option<PathBuf>,
    /// CR-046 §3.1: the files each folder step leaves out.
    pub rest: BTreeMap<String, FolderRest>,
    /// CMB-002: the files the run dialog has read.
    pub cache: Option<Arc<ReadCache>>,
    /// CMB-003: "Gộp các tệp" step → the files the user picked.
    pub choices: BTreeMap<String, Vec<Choice>>,
    /// CR-046 §3.3: "Lọc dòng" step → the days picked for this run.
    pub ranges: BTreeMap<String, Days>,
}

/// [`run_from_editor`] with every option. While an order differs between
/// files and no file is picked, nothing runs or is stored: the result only
/// names the `conflicts`.
///
/// # Errors
///
/// As [`run_from_editor`].
pub fn run_with(
    conn: &mut Connection,
    key: &str,
    version: i64,
    date: &str,
    files: &BTreeMap<String, Vec<PathBuf>>,
    options: RunOptions,
) -> Result<EditorRun, AuditError> {
    let excel = files
        .iter()
        .map(|(node, paths)| (node.clone(), new_inputs(paths)))
        .collect();
    let request = DayRequest {
        date: date.to_string(),
        excel,
        output_dir: options.output_dir,
        rest: options.rest,
        cache: options.cache,
        choices: options.choices,
        ranges: options.ranges,
        ..DayRequest::default()
    };
    if let Some(waiting) = waiting_run(conn, key, version, &request)? {
        return Ok(waiting);
    }
    run_version(conn, key, version, request, options.store)
}

/// CR-023 "Lưu lần đối soát": runs again what [`run_from_editor`] showed,
/// with the same files (refused if their SHA-256 changed) and the same
/// definition versions, as "Chạy lại" does (WF-089), and stores it. The
/// core is deterministic, so what is stored is what was shown.
///
/// # Errors
///
/// As [`run_from_editor`]; `RERUN_NOT_POSSIBLE` when `inputs` names no file
/// or a file without its SHA-256; `DEFINITION_CHANGED` when a definition
/// version named in `inputs` no longer has the SHA-256 the run used.
pub fn save_editor_run(
    conn: &mut Connection,
    key: &str,
    version: i64,
    date: &str,
    inputs: &Value,
) -> Result<EditorRun, AuditError> {
    let refuse = |code: &str| AuditError::Workflow {
        code: code.to_string(),
    };
    // `inputs` comes back from the UI: every file must be pinned by its hash,
    // so the files stored are the files shown (AGENTS.md §6.1).
    let excel = excel_inputs(inputs);
    if excel.is_empty() || excel.values().flatten().any(|file| file.sha256.is_none()) {
        return Err(refuse("RERUN_NOT_POSSIBLE"));
    }
    // And every definition must still be the exact content the run used.
    for item in inputs["definitions"].as_array().into_iter().flatten() {
        let (Some(kind), Some(def_key), Some(def_version), Some(sha)) = (
            item["kind"].as_str().and_then(DefinitionKind::parse),
            item["key"].as_str(),
            item["version"].as_i64(),
            item["sha256"].as_str(),
        ) else {
            return Err(refuse("RERUN_NOT_POSSIBLE"));
        };
        let stored = definition_store::load(conn, kind, def_key, def_version)
            .map_err(|_| refuse("DEFINITION_CHANGED"))?;
        if stored.sha256 != sha {
            return Err(refuse("DEFINITION_CHANGED"));
        }
    }
    // The files were written when the run was shown; not again here.
    let request = DayRequest {
        date: date.to_string(),
        excel,
        replay: replayed_definitions(inputs),
        rest: known_rest(inputs).ok_or_else(|| refuse("RERUN_NOT_POSSIBLE"))?,
        choices: choices_in(inputs).ok_or_else(|| refuse("RERUN_NOT_POSSIBLE"))?,
        ranges: ranges_in(inputs).ok_or_else(|| refuse("RERUN_NOT_POSSIBLE"))?,
        ..DayRequest::default()
    };
    run_version(conn, key, version, request, true)
}

/// The conflicts of a run about to start, as its result; `None` when it can go
/// on. Steps beside "Gộp các tệp" must not have written a workbook by then, so
/// only the steps up to those run, and store nothing.
fn waiting_run(
    conn: &mut Connection,
    key: &str,
    version: i64,
    request: &DayRequest,
) -> Result<Option<EditorRun>, AuditError> {
    let Some(id) = workflow_id(conn, key)? else {
        return Ok(None);
    };
    // A version that is not there is told by the run itself.
    match load_version(conn, &id, key, version) {
        Ok(workflow) => conflicts_of(conn, &workflow.validated, request),
        Err(_) => Ok(None),
    }
}

fn conflicts_of(
    conn: &mut Connection,
    workflow: &ValidatedWorkflow,
    request: &DayRequest,
) -> Result<Option<EditorRun>, AuditError> {
    let nodes = &workflow.workflow.nodes;
    let combines: Vec<&str> = nodes
        .iter()
        .filter(|n| n.kind == "table.combine")
        .map(|n| n.id.as_str())
        .collect();
    if combines.is_empty() {
        return Ok(None);
    }
    let edges = &workflow.workflow.edges;
    let mut kept: BTreeSet<&str> = combines.iter().copied().collect();
    for step in combines {
        kept.extend(crate::excel_export::steps_before(edges, step));
    }
    let part = only_steps(&workflow.workflow, &kept)?;
    let request = DayRequest {
        mode: RunMode::Trial,
        output_dir: None,
        ..request.clone()
    };
    let run = run_workflow(conn, &part, &request);
    // Files changed since the choices were made: chosen again, before anything
    // is stored or written.
    let stale = run
        .report
        .nodes
        .iter()
        .any(|n| n.error_code.as_deref() == Some("COMBINE_CHOICE_INVALID"));
    if run.used.conflicts.is_empty() && !stale {
        return Ok(None);
    }
    Ok(Some(EditorRun {
        mode: RunMode::Trial,
        trial_reasons: Vec::new(),
        status: RunStatus::Failed,
        nodes: run.report.nodes,
        workflow_run_id: None,
        audit_run_id: None,
        findings: Vec::new(),
        records: RunRecords::default(),
        rule_codes: BTreeMap::new(),
        reconciles: Vec::new(),
        filters: Vec::new(),
        check_tables: Vec::new(),
        inputs: None,
        exported: Vec::new(),
        problem_files: run.used.problem_files,
        branches: BTreeMap::new(),
        skipped: run.used.skipped,
        combined: BTreeMap::new(),
        ranged: BTreeMap::new(),
        conflicts: run.used.conflicts,
    }))
}

/// The workflow with only the steps `kept` and the edges between them.
fn only_steps(
    workflow: &workflow_engine::Workflow,
    kept: &BTreeSet<&str>,
) -> Result<ValidatedWorkflow, AuditError> {
    let invalid = || AuditError::Workflow {
        code: "WORKFLOW_INVALID".to_string(),
    };
    let mut part = workflow.clone();
    part.edges
        .retain(|e| kept.contains(e.from.node.as_str()) && kept.contains(e.to.node.as_str()));
    part.nodes.retain(|n| kept.contains(n.id.as_str()));
    let json = serde_json::to_string(&part).map_err(|_| invalid())?;
    validate_partial(&json).map_err(|_| invalid())
}

fn run_version(
    conn: &mut Connection,
    key: &str,
    version: i64,
    mut request: DayRequest,
    store: bool,
) -> Result<EditorRun, AuditError> {
    let missing = |code: &str| AuditError::Workflow {
        code: code.to_string(),
    };
    let id = workflow_id(conn, key)?.ok_or_else(|| missing("WORKFLOW_NOT_FOUND"))?;
    if !versions_of(conn, &id)?.iter().any(|v| v.version == version) {
        return Err(missing("WORKFLOW_VERSION_NOT_FOUND"));
    }
    let workflow = load_version(conn, &id, key, version)?;
    let mode = if store {
        RunMode::Production
    } else {
        RunMode::Trial
    };
    request.mode = mode;
    // Only files for this version's "Tệp Excel" steps are read.
    let steps = &workflow.validated.workflow.nodes;
    request.excel.retain(|id, _| {
        steps
            .iter()
            .any(|node| node.id == *id && reads_workbook(&node.kind))
    });
    let started_at = now_vietnam_iso();
    let rule_codes = rule_codes_by_node(conn, &workflow.validated.workflow.nodes);
    let run = run_workflow(conn, &workflow.validated, &request);
    let mut inputs = json!({ "sources": [] });
    add_used(&mut inputs, &run.used);
    if !request.choices.is_empty() {
        inputs["choices"] = json!(request.choices);
    }
    if !request.ranges.is_empty() {
        inputs["ranges"] = json!(request.ranges);
    }
    let workflow_run_id = if store {
        let origin = RunOrigin {
            trigger: "manual",
            started_at: &started_at,
            inputs: Some(&inputs),
            rerun_of: None,
        };
        Some(record_run(conn, &workflow, &request, &origin, &run)?)
    } else {
        None
    };
    if let Some(code) = &run.store_error {
        return Err(missing(code));
    }
    let (findings, records) = judged_by(&run);
    Ok(EditorRun {
        mode,
        trial_reasons: Vec::new(),
        status: run.report.status,
        findings,
        records,
        reconciles: reconciles_of(&run),
        filters: filters_of(&run),
        check_tables: checks_of(&run, &workflow.validated.workflow),
        nodes: run.report.nodes,
        workflow_run_id,
        audit_run_id: run.audit_run_id,
        rule_codes,
        inputs: Some(inputs),
        exported: run.used.exported,
        problem_files: run.used.problem_files,
        branches: run.used.branches,
        skipped: run.used.skipped,
        combined: run.used.combined,
        ranged: run.used.ranged,
        conflicts: BTreeMap::new(),
    })
}

/// A run of the editor's unsaved definition that stores nothing.
fn trial_request(
    workflow: &ValidatedWorkflow,
    date: &str,
    files: &BTreeMap<String, Vec<PathBuf>>,
) -> DayRequest {
    let mut request = DayRequest {
        date: date.to_string(),
        mode: RunMode::Trial,
        ..DayRequest::default()
    };
    for node in &workflow.workflow.nodes {
        if let (Some(paths), true) = (files.get(&node.id), reads_workbook(&node.kind)) {
            request.excel.insert(node.id.clone(), new_inputs(paths));
        }
    }
    request
}

/// CR-019: runs the editor's unsaved definition once to show what it finds.
/// A trial: nothing is stored, not even the run log (`output.store_run`
/// keeps its findings in memory in trial mode, ADR-012 §5).
///
/// # Errors
///
/// `WORKFLOW_INVALID` while the checker still reports a problem: such a
/// graph cannot be executed. A step that fails is not an error: it is in `nodes`.
pub fn run_draft(
    conn: &mut Connection,
    definition: &str,
    date: &str,
    files: &BTreeMap<String, Vec<PathBuf>>,
) -> Result<EditorRun, AuditError> {
    run_draft_with(conn, definition, date, files, RunOptions::default())
}

/// [`run_draft`], with the files left out and those already read. A trial
/// never stores or exports, whatever `options` says.
///
/// # Errors
///
/// As [`run_draft`].
pub fn run_draft_with(
    conn: &mut Connection,
    definition: &str,
    date: &str,
    files: &BTreeMap<String, Vec<PathBuf>>,
    options: RunOptions,
) -> Result<EditorRun, AuditError> {
    // CR-042 §3: a draft runs as far as it goes; its wrong steps fail.
    let validated = validate_partial(definition).map_err(|_| AuditError::Workflow {
        code: "WORKFLOW_INVALID".to_string(),
    })?;
    let mut request = trial_request(&validated, date, files);
    request.rest = options.rest;
    request.cache = options.cache;
    request.choices = options.choices;
    request.ranges = options.ranges;
    if let Some(waiting) = conflicts_of(conn, &validated, &request)? {
        return Ok(waiting);
    }
    let rule_codes = rule_codes_by_node(conn, &validated.workflow.nodes);
    let run = run_workflow(conn, &validated, &request);
    let (findings, records) = judged_by(&run);
    Ok(EditorRun {
        mode: RunMode::Trial,
        trial_reasons: vec![
            "Chạy thử bản đang sửa: không lưu kết quả, không ghi lần chạy.".to_string(),
        ],
        status: run.report.status,
        findings,
        records,
        reconciles: reconciles_of(&run),
        filters: filters_of(&run),
        check_tables: checks_of(&run, &validated.workflow),
        nodes: run.report.nodes,
        workflow_run_id: None,
        audit_run_id: None,
        rule_codes,
        inputs: None,
        exported: Vec::new(),
        problem_files: run.used.problem_files,
        branches: run.used.branches,
        skipped: run.used.skipped,
        combined: run.used.combined,
        ranged: run.used.ranged,
        conflicts: BTreeMap::new(),
    })
}

/// CR-044 §6: what the "Ghép bảng" step `step` of the editor's unsaved
/// definition does with the given files, and why. Runs only the steps before
/// it, stores nothing.
///
/// # Errors
///
/// `WORKFLOW_INVALID`, the code of the step that failed, or the code of what
/// does not fit in the link.
pub fn preview_link(
    conn: &mut Connection,
    definition: &str,
    step: &str,
    files: &BTreeMap<String, Vec<PathBuf>>,
    query: &str,
) -> Result<LinkPreview, AuditError> {
    let refuse = |code: &str| AuditError::Workflow {
        code: code.to_string(),
    };
    let invalid = |_| refuse("WORKFLOW_INVALID");
    let mut workflow = validate_partial(definition).map_err(invalid)?.workflow;
    // The days are picked when it runs: the preview looks at all of them.
    for filter in workflow
        .nodes
        .iter_mut()
        .filter(|n| n.kind == "table.filter")
    {
        filter.params.remove("range_column");
    }
    let node = workflow
        .nodes
        .iter()
        .find(|n| n.id == step && n.kind == "table.link")
        .cloned()
        .ok_or_else(|| refuse("WORKFLOW_INVALID"))?;
    let port = |name: &str| {
        workflow
            .edges
            .iter()
            .find(|e| e.to.node == step && e.to.port == name)
            .map(|e| e.from.clone())
            .ok_or_else(|| refuse("NODE_INPUT_INVALID"))
    };
    let (left, right) = (port("left")?, port("right")?);
    let before = crate::excel_export::steps_before(&workflow.edges, step);
    let validated = only_steps(&workflow, &before)?;
    let request = trial_request(&validated, "", files);
    let run = run_workflow(conn, &validated, &request);
    if let Some(code) = run
        .report
        .nodes
        .iter()
        .find_map(|n| n.error_code.as_deref())
    {
        return Err(refuse(code));
    }
    let output = |from: &PortRef| run.report.output(&from.node, &from.port);
    let (left, right, link) =
        crate::workflow::link_inputs(&node, output(&left), output(&right)).map_err(refuse)?;
    crate::link::explain(left, right, &link, query)
        .map_err(|errors| refuse(errors.first().map_or("NODE_PARAM_INVALID", |e| e.code)))
}

// ---------------------------------------------------------------------------
// Viewing: the diagram (WF-030) and the run inspector (WF-031). Read only.
// ---------------------------------------------------------------------------

/// A stored workflow.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct WorkflowInfo {
    pub key: String,
    pub name: String,
    /// The version that runs, if any.
    pub active_version: Option<i64>,
    /// "Lưu trữ" (WF-086): hidden from the default list.
    pub archived: bool,
}

/// Every stored workflow, in the order they were first stored.
///
/// # Errors
///
/// A database error.
pub fn list_workflows(conn: &Connection) -> rusqlite::Result<Vec<WorkflowInfo>> {
    let mut statement =
        conn.prepare("SELECT id, key, name FROM workflow ORDER BY created_at, key")?;
    let rows: Vec<(String, String, String)> = statement
        .query_map([], |row| Ok((row.get(0)?, row.get(1)?, row.get(2)?)))?
        .collect::<rusqlite::Result<_>>()?;
    rows.into_iter()
        .map(|(id, key, name)| {
            let active_version = versions_of(conn, &id)?
                .into_iter()
                .find(|v| v.status == VersionStatus::Active)
                .map(|v| v.version);
            // "Đổi tên" (WF-086) wins. Before it, a rename was a new version:
            // show the name of the version that runs.
            let name = match (renamed_to(conn, &id)?, active_version) {
                (Some(renamed), _) => renamed,
                (None, Some(version)) => definition_json(conn, &id, version)?
                    .and_then(|json| parse_definition(&json).ok())
                    .map_or(name, |workflow| workflow.name),
                (None, None) => name,
            };
            Ok(WorkflowInfo {
                key,
                name,
                active_version,
                archived: is_archived(conn, &id)?,
            })
        })
        .collect()
}

/// One step of the diagram, with its catalog name.
#[derive(Debug, Clone, PartialEq)]
pub struct GraphNode {
    pub id: String,
    pub kind: String,
    /// Catalog label; the type code when the catalog no longer lists it.
    pub label: String,
    pub description: String,
    pub is_rule: bool,
    pub params: serde_json::Map<String, Value>,
    pub position: Option<(f64, f64)>,
}

/// One connection of the diagram.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct GraphEdge {
    pub from_node: String,
    pub from_port: String,
    pub to_node: String,
    pub to_port: String,
    /// What travels on it, in Vietnamese ("Chi tiết hóa đơn").
    pub data_label: String,
    /// CR-044: the name of the output when the step has several of one type
    /// ("Tất cả", or a class of the user).
    pub branch: Option<String>,
}

/// A stored version drawn as a diagram.
#[derive(Debug, Clone, PartialEq)]
pub struct WorkflowGraph {
    pub key: String,
    pub name: String,
    pub description: Option<String>,
    pub info: VersionInfo,
    pub nodes: Vec<GraphNode>,
    pub edges: Vec<GraphEdge>,
}

fn parse_definition(definition: &str) -> Result<workflow_engine::Workflow, WorkflowStoreError> {
    serde_json::from_str(definition).map_err(|_| WorkflowStoreError::Invalid(Vec::new()))
}

fn graph_of(key: &str, info: VersionInfo, workflow: workflow_engine::Workflow) -> WorkflowGraph {
    use workflow_engine::catalog::{outputs_of, spec};
    let nodes = workflow
        .nodes
        .iter()
        .map(|node| {
            let found = spec(&node.kind);
            GraphNode {
                id: node.id.clone(),
                kind: node.kind.clone(),
                label: found.map_or_else(|| node.kind.clone(), |s| s.label.to_string()),
                description: found.map(|s| s.description.to_string()).unwrap_or_default(),
                is_rule: found.is_some_and(workflow_engine::catalog::NodeSpec::is_rule),
                params: node.params.clone(),
                position: node.position.map(|p| (p.x, p.y)),
            }
        })
        .collect();
    let edges = workflow
        .edges
        .iter()
        .map(|edge| {
            let output = workflow
                .nodes
                .iter()
                .find(|node| node.id == edge.from.node)
                .and_then(|node| {
                    outputs_of(spec(&node.kind)?, &node.params)
                        .into_iter()
                        .find(|output| output.name == edge.from.port)
                });
            GraphEdge {
                from_node: edge.from.node.clone(),
                from_port: edge.from.port.clone(),
                to_node: edge.to.node.clone(),
                to_port: edge.to.port.clone(),
                data_label: output
                    .as_ref()
                    .and_then(|o| o.data)
                    .map(|data| data.label().to_string())
                    .unwrap_or_default(),
                branch: output.and_then(|o| o.label),
            }
        })
        .collect();
    WorkflowGraph {
        key: key.to_string(),
        name: workflow.name,
        description: workflow.description,
        info,
        nodes,
        edges,
    }
}

/// The stored definition of one version and its status.
fn definition_at(
    conn: &Connection,
    id: &str,
    version: i64,
) -> Result<(VersionInfo, workflow_engine::Workflow), WorkflowStoreError> {
    let info = versions_of(conn, id)?
        .into_iter()
        .find(|v| v.version == version)
        .ok_or(WorkflowStoreError::VersionNotFound)?;
    let definition: String = conn.query_row(
        "SELECT definition_json FROM workflow_version WHERE workflow_id = ?1 AND version = ?2",
        params![id, version],
        |row| row.get(0),
    )?;
    Ok((info, parse_definition(&definition)?))
}

/// A version of `key` as a diagram: `version`, or the active one (the
/// newest when none is active).
///
/// # Errors
///
/// `WORKFLOW_NOT_FOUND`, `WORKFLOW_VERSION_NOT_FOUND`, or a database error.
pub fn graph(
    conn: &Connection,
    key: &str,
    version: Option<i64>,
) -> Result<WorkflowGraph, WorkflowStoreError> {
    let id = workflow_id(conn, key)?.ok_or(WorkflowStoreError::NotFound)?;
    let version = if let Some(version) = version {
        version
    } else {
        let all = versions_of(conn, &id)?;
        all.iter()
            .find(|v| v.status == VersionStatus::Active)
            .or_else(|| all.first())
            .map(|v| v.version)
            .ok_or(WorkflowStoreError::VersionNotFound)?
    };
    let (info, workflow) = definition_at(conn, &id, version)?;
    Ok(graph_of(key, info, workflow))
}

/// One logged run, without its steps.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RunLog {
    pub id: String,
    pub key: String,
    pub version: i64,
    pub business_date: String,
    /// `manual` or `rerun`.
    pub trigger: String,
    /// `COMPLETED`, `PARTIAL` or `FAILED`.
    pub status: String,
    pub started_at: String,
    pub completed_at: String,
    pub audit_run_id: Option<String>,
    pub rerun_of: Option<String>,
    /// Inputs were recorded, so the run can be run again (WF-021).
    pub rerunnable: bool,
}

const RUN_COLUMNS: &str = "run.id, run.workflow_key, run.version, run.business_date, run.trigger,
     run.status, run.started_at, run.completed_at, run.audit_run_id, run.rerun_of,
     run.inputs_json IS NOT NULL";

fn run_log(row: &rusqlite::Row<'_>) -> rusqlite::Result<RunLog> {
    Ok(RunLog {
        id: row.get(0)?,
        key: row.get(1)?,
        version: row.get(2)?,
        business_date: row.get(3)?,
        trigger: row.get(4)?,
        status: row.get(5)?,
        started_at: row.get(6)?,
        completed_at: row.get(7)?,
        audit_run_id: row.get(8)?,
        rerun_of: row.get(9)?,
        rerunnable: row.get(10)?,
    })
}

/// The latest `limit` runs of `key`, newest first.
///
/// # Errors
///
/// `WORKFLOW_NOT_FOUND` or a database error.
pub fn list_runs(
    conn: &Connection,
    key: &str,
    limit: usize,
) -> Result<Vec<RunLog>, WorkflowStoreError> {
    workflow_id(conn, key)?.ok_or(WorkflowStoreError::NotFound)?;
    let mut statement = conn.prepare(&format!(
        "SELECT {RUN_COLUMNS}
         FROM workflow_run run
         WHERE run.workflow_key = ?1
         ORDER BY run.started_at DESC, run.rowid DESC
         LIMIT ?2"
    ))?;
    let limit = i64::try_from(limit).unwrap_or(i64::MAX);
    let runs = statement
        .query_map(params![key, limit], run_log)?
        .collect::<rusqlite::Result<_>>()?;
    Ok(runs)
}

/// How a workflow has been used (WF-160, CR-015 §5.4): counts by status,
/// average duration and the latest run. Counts only; the screen shows them.
#[derive(Debug, Clone, PartialEq)]
pub struct RunStats {
    pub total: i64,
    pub completed: i64,
    pub partial: i64,
    pub failed: i64,
    /// Average of `completed_at - started_at` in milliseconds; `None` with no
    /// run whose two times parse (never 0 for "unknown").
    pub average_duration_ms: Option<i64>,
    pub last_run: Option<RunLog>,
}

/// The [`RunStats`] of `key`.
///
/// # Errors
///
/// `WORKFLOW_NOT_FOUND` or a database error.
pub fn run_stats(conn: &Connection, key: &str) -> Result<RunStats, WorkflowStoreError> {
    workflow_id(conn, key)?.ok_or(WorkflowStoreError::NotFound)?;
    // julianday reads the stored `+07:00` offset; a time it cannot read is left out of the average.
    let (total, completed, partial, failed, average_duration_ms) = conn.query_row(
        "SELECT COUNT(*),
                COUNT(*) FILTER (WHERE status = 'COMPLETED'),
                COUNT(*) FILTER (WHERE status = 'PARTIAL'),
                COUNT(*) FILTER (WHERE status = 'FAILED'),
                CAST(ROUND(AVG((julianday(completed_at) - julianday(started_at)) * 86400000.0)) AS INTEGER)
         FROM workflow_run WHERE workflow_key = ?1",
        params![key],
        |row| Ok((row.get(0)?, row.get(1)?, row.get(2)?, row.get(3)?, row.get(4)?)),
    )?;
    let last_run = list_runs(conn, key, 1)?.into_iter().next();
    Ok(RunStats {
        total,
        completed,
        partial,
        failed,
        average_duration_ms,
        last_run,
    })
}

/// One step of a logged run: codes and counts only, never cell values.
#[derive(Debug, Clone, PartialEq)]
pub struct NodeLog {
    pub seq: i64,
    pub node_id: String,
    pub node_kind: String,
    /// `SUCCEEDED`, `FAILED`, `SKIPPED` or `INSUFFICIENT_DATA`.
    pub status: String,
    /// `{"kind": "UPSTREAM_FAILED" | "BLOCKED" | "BRANCH_NOT_TAKEN", "node", "port"?}`.
    pub skip: Option<Value>,
    pub error_code: Option<String>,
    /// LNK-003: the file that stopped the step.
    pub error_file: Option<String>,
    pub records_in: i64,
    pub records_out: i64,
    pub duration_ms: i64,
    pub missing_inputs: Vec<String>,
    /// CR-044 §5: how many records each output of a "Phân loại" step got.
    pub branches: Vec<Branch>,
    /// Finding codes this step produces (rule steps only).
    pub rule_codes: Vec<String>,
}

/// A source file a run used.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SourceUsed {
    pub file_type: String,
    pub file_name: String,
    pub sha256: String,
    pub profile_version: Option<i64>,
}

/// What a run was pinned to (WF-021).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RunInputs {
    pub keyword_version: Option<i64>,
    pub reconcile_profile_version: Option<i64>,
    pub sources: Vec<SourceUsed>,
    /// CR-046 §3.1: the files left out, of every folder step.
    pub skipped: Vec<Skipped>,
    /// CMB-003: "Gộp các tệp" step → what it did.
    pub combined: BTreeMap<String, Summary>,
    /// CR-046 §3.3: "Lọc dòng" step → what its range of days left out.
    pub ranged: BTreeMap<String, Ranged>,
}

/// A logged run with its steps and its own copy of what it ran (CR-041).
#[derive(Debug, Clone, PartialEq)]
pub struct RunDetail {
    pub run: RunLog,
    /// `None` for runs logged before inputs were recorded.
    pub inputs: Option<RunInputs>,
    pub nodes: Vec<NodeLog>,
    pub graph: WorkflowGraph,
    /// The configurations it read, as they were.
    pub definitions: Vec<StoredDefinition>,
    /// The copy was made when the run was; false for a run older than CR-041,
    /// copied at the upgrade: its diagram may differ from what it ran.
    pub snapshot_exact: bool,
}

/// The configurations kept in a run's snapshot.
fn snapshot_definitions(snapshot: &Value, run: &RunLog) -> Vec<StoredDefinition> {
    snapshot["definitions"]
        .as_array()
        .into_iter()
        .flatten()
        .filter_map(|item| {
            Some(StoredDefinition {
                kind: DefinitionKind::parse(item["kind"].as_str()?)?,
                key: item["key"].as_str()?.to_string(),
                version: item["version"].as_i64()?,
                definition: item["definition"].clone(),
                sha256: item["sha256"].as_str()?.to_string(),
                status: DefinitionStatus::Draft,
                author: String::new(),
                change_reason: None,
                created_at: run.started_at.clone(),
            })
        })
        .collect()
}

fn inputs_from(json: &Value) -> RunInputs {
    let text = |value: &Value| value.as_str().unwrap_or_default().to_string();
    let sources = json["sources"]
        .as_array()
        .map(|sources| {
            sources
                .iter()
                .map(|source| SourceUsed {
                    file_type: text(&source["file_type"]),
                    file_name: text(&source["file_name"]),
                    sha256: text(&source["sha256"]),
                    profile_version: source["profile_version"].as_i64(),
                })
                .collect()
        })
        .unwrap_or_default();
    RunInputs {
        keyword_version: json["keyword_version"].as_i64(),
        reconcile_profile_version: json["reconcile_profile_version"].as_i64(),
        sources,
        skipped: skipped_files(json)
            .unwrap_or_default()
            .into_values()
            .flatten()
            .collect(),
        combined: serde_json::from_value(json["combined"].clone()).unwrap_or_default(),
        ranged: serde_json::from_value(json["ranged"].clone()).unwrap_or_default(),
    }
}

type NodeRow = (
    i64,
    String,
    String,
    String,
    Option<String>,
    Option<String>,
    i64,
    i64,
    i64,
    String,
);

/// A logged run with each step's status, counts and duration (WF-031).
///
/// # Errors
///
/// `WORKFLOW_RUN_NOT_FOUND` or a database error.
pub fn run_detail(conn: &Connection, run_id: &str) -> Result<RunDetail, WorkflowStoreError> {
    let row: Option<(RunLog, Option<String>, String)> = conn
        .query_row(
            &format!(
                "SELECT {RUN_COLUMNS}, run.inputs_json, run.snapshot_json
                 FROM workflow_run run WHERE run.id = ?1"
            ),
            [run_id],
            |row| Ok((run_log(row)?, row.get(11)?, row.get(12)?)),
        )
        .optional()?;
    let Some((run, inputs_json, snapshot_json)) = row else {
        return Err(WorkflowStoreError::RunNotFound);
    };
    let inputs: Option<Value> = inputs_json.and_then(|json| serde_json::from_str(&json).ok());
    let problem_files = inputs
        .as_ref()
        .map_or(Value::Null, |json| json["problem_files"].clone());
    let mut branches: BTreeMap<String, Vec<Branch>> = inputs
        .as_ref()
        .and_then(|json| serde_json::from_value(json["branches"].clone()).ok())
        .unwrap_or_default();
    let inputs = inputs.as_ref().map(inputs_from);
    let snapshot: Value = serde_json::from_str(&snapshot_json)
        .map_err(|_| WorkflowStoreError::Invalid(Vec::new()))?;
    let definition = parse_definition(&snapshot["definition"].to_string())?;
    let info = VersionInfo {
        version: run.version,
        status: VersionStatus::Draft,
        origin: Origin::User,
        sha256: snapshot["sha256"].as_str().unwrap_or_default().to_string(),
        note: None,
        created_at: run.started_at.clone(),
    };
    let pinned = inputs.as_ref().and_then(|i| i.reconcile_profile_version);
    let mut statement = conn.prepare(
        "SELECT seq, node_id, node_kind, status, skip_json, error_code, records_in, records_out,
                duration_ms, missing_inputs_json
         FROM workflow_node_run WHERE run_id = ?1 ORDER BY seq",
    )?;
    let rows: Vec<NodeRow> = statement
        .query_map([run_id], |row| {
            Ok((
                row.get(0)?,
                row.get(1)?,
                row.get(2)?,
                row.get(3)?,
                row.get(4)?,
                row.get(5)?,
                row.get(6)?,
                row.get(7)?,
                row.get(8)?,
                row.get(9)?,
            ))
        })?
        .collect::<rusqlite::Result<_>>()?;
    let nodes = rows
        .into_iter()
        .map(|row| {
            let (seq, node_id, node_kind, status, skip, error_code, records_in, records_out) =
                (row.0, row.1, row.2, row.3, row.4, row.5, row.6, row.7);
            let rule_codes = definition
                .nodes
                .iter()
                .find(|node| node.id == node_id)
                .map(|node| crate::workflow::rule_codes(conn, node, pinned))
                .unwrap_or_default();
            NodeLog {
                seq,
                error_file: problem_files[&node_id].as_str().map(str::to_string),
                branches: branches.remove(&node_id).unwrap_or_default(),
                node_id,
                node_kind,
                status,
                skip: skip.and_then(|json| serde_json::from_str(&json).ok()),
                error_code,
                records_in,
                records_out,
                duration_ms: row.8,
                missing_inputs: serde_json::from_str(&row.9).unwrap_or_default(),
                rule_codes,
            }
        })
        .collect();
    let graph = graph_of(&run.key, info, definition);
    Ok(RunDetail {
        definitions: snapshot_definitions(&snapshot, &run),
        snapshot_exact: snapshot["copied_at_upgrade"] != json!(true),
        run,
        inputs,
        nodes,
        graph,
    })
}

/// CR-033 (Q-33.2): a workflow that reads a criteria set, and the versions
/// of it that do.
#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize)]
pub struct WorkflowUse {
    pub key: String,
    pub name: String,
    pub versions: Vec<i64>,
}

/// CR-033 (Q-33.2): a criteria set, or the conditions of a "Phân loại" step,
/// holding a copy of a library criterion, and the workflows that read it.
#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize)]
pub struct CriterionUse {
    pub kind: DefinitionKind,
    pub set_key: String,
    pub set_name: String,
    pub workflows: Vec<WorkflowUse>,
}

/// CR-033 (Q-33.2): where library criterion `lib_key` is used: the newest
/// version of each criteria set that copies it, and every workflow version
/// with a step reading one of those sets. A classification no workflow reads
/// is left out: every change of a step makes a new one.
///
/// # Errors
///
/// Corrupt definitions, database errors.
pub fn criterion_usage(
    conn: &Connection,
    lib_key: &str,
) -> Result<Vec<CriterionUse>, WorkflowStoreError> {
    let mut sets = Vec::new();
    for kind in [DefinitionKind::CriteriaSet, DefinitionKind::Classification] {
        sets.extend(
            definition_store::latest(conn, kind)
                .map_err(|error| WorkflowStoreError::Definition(error.code()))?,
        );
    }
    let names: BTreeMap<String, String> = list_workflows(conn)?
        .into_iter()
        .map(|w| (w.key, w.name))
        .collect();
    let mut statement = conn.prepare(
        "SELECT DISTINCT w.key, v.version
         FROM workflow_version v
         JOIN workflow w ON w.id = v.workflow_id,
              json_each(v.definition_json, '$.nodes') n
         WHERE json_extract(n.value, '$.params.' || ?2) = ?1
         ORDER BY w.key, v.version",
    )?;
    let mut out = Vec::new();
    for set in sets {
        let copies = set.definition["criteria"]
            .as_array()
            .into_iter()
            .flatten()
            .any(|c| c["lib"].as_str() == Some(lib_key));
        if !copies {
            continue;
        }
        let param = if set.kind == DefinitionKind::Classification {
            "classification"
        } else {
            "criteria"
        };
        let rows: Vec<(String, i64)> = statement
            .query_map(params![set.key, param], |row| {
                Ok((row.get(0)?, row.get(1)?))
            })?
            .collect::<rusqlite::Result<_>>()?;
        let mut workflows: Vec<WorkflowUse> = Vec::new();
        for (key, version) in rows {
            match workflows.last_mut() {
                Some(last) if last.key == key => last.versions.push(version),
                _ => workflows.push(WorkflowUse {
                    name: names.get(&key).cloned().unwrap_or_else(|| key.clone()),
                    key,
                    versions: vec![version],
                }),
            }
        }
        if workflows.is_empty() && set.kind == DefinitionKind::Classification {
            continue;
        }
        out.push(CriterionUse {
            kind: set.kind,
            set_name: set.definition["name"]
                .as_str()
                .unwrap_or(&set.key)
                .to_string(),
            set_key: set.key,
            workflows,
        });
    }
    Ok(out)
}
