//! Stored workflows, their lifecycle and run logs (WF-013, WF-020, WF-021),
//! and the day audit run through a workflow (WF-014). Tables: migrations
//! 0006–0007, all append-only.

use std::fmt;

use rusqlite::{Connection, OptionalExtension, Transaction, params};
use serde_json::{Value, json};
use sha2::{Digest, Sha256};
use uuid::Uuid;
use workflow_engine::execute::{NodeRunStatus, RunStatus};
use workflow_engine::template::BUILTIN;
use workflow_engine::{ValidatedWorkflow, WorkflowError, validate_json};

use crate::repository::{
    AuditError, AuditRun, ReviewError, active_keywords, active_reconcile, latest_batch, load_run,
};
use crate::workflow::{DayRequest, Pins, WorkflowRun, run_workflow};
use import_engine::time::now_vietnam_iso;

/// What the Đối soát tab runs.
pub const BUILTIN_LEDGER: &str = "daily-audit-ledger";

fn sha256(text: &str) -> String {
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

fn event(
    tx: &Transaction<'_>,
    id: &str,
    version: i64,
    status: VersionStatus,
    note: Option<&str>,
) -> rusqlite::Result<()> {
    tx.execute(
        "INSERT INTO workflow_version_event (workflow_id, version, status, note, created_at)
         VALUES (?1, ?2, ?3, ?4, ?5)",
        params![id, version, status.as_str(), note, now_vietnam_iso()],
    )?;
    Ok(())
}

/// Makes `version` the only active one; the previously active ones retire.
fn activate_in(
    tx: &Transaction<'_>,
    id: &str,
    version: i64,
    note: Option<&str>,
) -> Result<(), WorkflowStoreError> {
    let all = versions_of(tx, id)?;
    let target = all
        .iter()
        .find(|v| v.version == version)
        .ok_or(WorkflowStoreError::VersionNotFound)?;
    if target.status == VersionStatus::Active {
        return Err(WorkflowStoreError::AlreadyActive);
    }
    for other in all.iter().filter(|v| v.status == VersionStatus::Active) {
        event(tx, id, other.version, VersionStatus::Retired, None)?;
    }
    event(tx, id, version, VersionStatus::Active, note)?;
    log::info!("workflow version activated: version={version}");
    Ok(())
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
    let validated = validate_json(definition).map_err(WorkflowStoreError::Invalid)?;
    let id = workflow_id(conn, key)?.ok_or(WorkflowStoreError::NotFound)?;
    if versions_of(conn, &id)?
        .first()
        .is_some_and(|newest| newest.sha256 == sha256(definition))
    {
        return Err(WorkflowStoreError::Unchanged);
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

/// Activates `version` of `key`; the previously active version retires.
///
/// # Errors
///
/// `WORKFLOW_VERSION_NOT_FOUND`, `WORKFLOW_ALREADY_ACTIVE`,
/// `WORKFLOW_NOT_FOUND`, or a database error.
pub fn activate(
    conn: &Connection,
    key: &str,
    version: i64,
    note: Option<&str>,
) -> Result<(), WorkflowStoreError> {
    let id = workflow_id(conn, key)?.ok_or(WorkflowStoreError::NotFound)?;
    let tx = conn.unchecked_transaction()?;
    activate_in(&tx, &id, version, note)?;
    tx.commit()?;
    Ok(())
}

/// Restores an old version: it is copied as a new version and activated
/// (spec §10.2); history is never rewritten.
///
/// # Errors
///
/// `WORKFLOW_VERSION_NOT_FOUND`, `WORKFLOW_INVALID` (a definition this build
/// cannot run), `WORKFLOW_NOT_FOUND`, or a database error.
pub fn restore(
    conn: &Connection,
    key: &str,
    version: i64,
    note: Option<&str>,
) -> Result<i64, WorkflowStoreError> {
    let id = workflow_id(conn, key)?.ok_or(WorkflowStoreError::NotFound)?;
    let definition: String = conn
        .query_row(
            "SELECT definition_json FROM workflow_version WHERE workflow_id = ?1 AND version = ?2",
            params![id, version],
            |row| row.get(0),
        )
        .optional()?
        .ok_or(WorkflowStoreError::VersionNotFound)?;
    let validated = validate_json(&definition).map_err(WorkflowStoreError::Invalid)?;
    let tx = conn.unchecked_transaction()?;
    let new = insert_version(
        &tx,
        &id,
        &definition,
        validated.workflow.schema_version,
        Origin::User,
        note,
    )?;
    activate_in(&tx, &id, new, note)?;
    tx.commit()?;
    Ok(new)
}

/// Stores this build's built-in workflows (see [`ensure_builtin_with`]).
///
/// # Errors
///
/// A database error.
pub fn ensure_builtin_workflows(conn: &Connection) -> rusqlite::Result<()> {
    ensure_builtin_with(conn, &BUILTIN)
}

/// Stores each built-in definition once. A definition that differs from the
/// newest built-in version becomes a new version: active when no version the
/// user saved is active, otherwise a draft, so it never replaces a version
/// the user activated.
///
/// # Errors
///
/// A database error.
///
/// # Panics
///
/// When a built-in definition is invalid (covered by tests).
pub fn ensure_builtin_with(conn: &Connection, builtin: &[(&str, &str)]) -> rusqlite::Result<()> {
    for &(key, definition) in builtin {
        let validated = validate_json(definition).expect("built-in workflow is valid");
        let hash = sha256(definition);
        let tx = conn.unchecked_transaction()?;
        let id = if let Some(id) = workflow_id(&tx, key)? {
            id
        } else {
            let id = Uuid::new_v4().to_string();
            tx.execute(
                "INSERT INTO workflow (id, key, name, created_at) VALUES (?1, ?2, ?3, ?4)",
                params![id, key, validated.workflow.name, now_vietnam_iso()],
            )?;
            id
        };
        let all = versions_of(&tx, &id)?;
        if all
            .iter()
            .find(|v| v.origin == Origin::Builtin)
            .is_some_and(|newest| newest.sha256 == hash)
        {
            continue;
        }
        let user_active = all
            .iter()
            .any(|v| v.status == VersionStatus::Active && v.origin == Origin::User);
        let note = if all.is_empty() {
            "Mẫu có sẵn"
        } else if user_active {
            "Mẫu mới của ứng dụng; chưa kích hoạt vì đang dùng bản tự chỉnh"
        } else {
            "Mẫu có sẵn, cập nhật theo phiên bản ứng dụng"
        };
        let version = insert_version(
            &tx,
            &id,
            definition,
            validated.workflow.schema_version,
            Origin::Builtin,
            Some(note),
        )?;
        if !user_active {
            activate_in(&tx, &id, version, Some(note)).map_err(|error| match error {
                WorkflowStoreError::Sqlite(inner) => inner,
                other => rusqlite::Error::InvalidParameterName(other.to_string()),
            })?;
        }
        tx.commit()?;
        log::info!("built-in workflow stored: key={key} version={version}");
    }
    Ok(())
}

/// A version of a workflow, validated, ready to run.
#[derive(Debug, Clone)]
pub struct ActiveWorkflow {
    pub workflow_id: String,
    pub key: String,
    pub version: i64,
    pub sha256: String,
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
            code: "WORKFLOW_VERSION_NOT_FOUND".to_string(),
        })?;
    let validated = validate_json(&definition).map_err(|_| AuditError::Workflow {
        code: "WORKFLOW_INVALID".to_string(),
    })?;
    Ok(ActiveWorkflow {
        workflow_id: workflow_id.to_string(),
        key: key.to_string(),
        version,
        sha256,
        validated,
    })
}

/// The ACTIVE version of `key`. A draft never runs here (WF-FR-002).
///
/// # Errors
///
/// `WORKFLOW_NOT_FOUND`, `WORKFLOW_NO_ACTIVE`, `WORKFLOW_INVALID`, or a
/// database error.
pub fn active_workflow(conn: &Connection, key: &str) -> Result<ActiveWorkflow, AuditError> {
    let missing = |code: &str| AuditError::Workflow {
        code: code.to_string(),
    };
    let id = workflow_id(conn, key)?.ok_or_else(|| missing("WORKFLOW_NOT_FOUND"))?;
    let active = versions_of(conn, &id)?
        .into_iter()
        .find(|v| v.status == VersionStatus::Active)
        .ok_or_else(|| missing("WORKFLOW_NO_ACTIVE"))?;
    load_version(conn, &id, key, active.version)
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
    tx.execute(
        "INSERT INTO workflow_run (id, workflow_id, version, business_date, trigger, status,
                                   started_at, completed_at, audit_run_id, inputs_json, rerun_of)
         VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11)",
        params![
            id,
            workflow.workflow_id,
            workflow.version,
            request.date,
            origin.trigger,
            run.report.status.as_str(),
            origin.started_at,
            now_vietnam_iso(),
            run.audit_run_id,
            origin.inputs.map(Value::to_string),
            origin.rerun_of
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

/// Pins for a new run of `date`: the active keywords and comparison pairs,
/// and the latest imported batches.
fn pin_day(conn: &Connection, date: &str) -> Result<Pins, AuditError> {
    Ok(Pins {
        keyword_version: Some(active_keywords(conn)?.version),
        reconcile_profile_version: Some(active_reconcile(conn)?.0),
        batches_pinned: true,
        daily_batch_id: latest_batch(conn, "DAILY_SUMMARY", date)?.map(|b| b.id),
        invoice_batch_id: latest_batch(conn, "INVOICE_DETAIL", date)?.map(|b| b.id),
    })
}

/// Pins plus the source files behind the batches (name, SHA-256, profile).
fn inputs_of(conn: &Connection, pins: &Pins) -> rusqlite::Result<Value> {
    let mut sources = Vec::new();
    for id in [&pins.daily_batch_id, &pins.invoice_batch_id]
        .into_iter()
        .flatten()
    {
        let mut statement = conn.prepare(
            "SELECT file_type, file_name, file_hash, profile_version FROM source_file
             WHERE import_batch_id = ?1",
        )?;
        let rows = statement.query_map([id], |row| {
            Ok(json!({
                "file_type": row.get::<_, String>(0)?,
                "file_name": row.get::<_, String>(1)?,
                "sha256": row.get::<_, String>(2)?,
                "profile_version": row.get::<_, Option<i64>>(3)?,
                "batch_id": id,
            }))
        })?;
        for row in rows {
            sources.push(row?);
        }
    }
    let mut inputs = serde_json::to_value(pins).unwrap_or_else(|_| json!({}));
    inputs["sources"] = Value::Array(sources);
    Ok(inputs)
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
    date: &str,
    workflow: &ActiveWorkflow,
    run: &WorkflowRun,
    workflow_run_id: String,
) -> Result<DayRun, AuditError> {
    let Some(audit_run_id) = run.audit_run_id.clone() else {
        let invoices_missing = run.report.nodes.iter().any(|node| {
            node.node_kind == "source.ledger"
                && node.status == NodeRunStatus::InsufficientData
                && node.node_id == "invoices"
        });
        if invoices_missing {
            return Err(AuditError::MissingInvoiceDetail {
                date: date.to_string(),
            });
        }
        let code = run
            .report
            .nodes
            .iter()
            .find_map(|node| node.error_code.clone())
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

/// The Đối soát tab: runs the active "from the ledger" workflow for `date`
/// with its inputs pinned, and logs it. Same results and error codes as
/// [`crate::repository::run_audit`].
///
/// # Errors
///
/// [`AuditError::MissingInvoiceDetail`] when no invoice detail is imported
/// for the day (the run is still logged as `FAILED`); another
/// [`AuditError`] when the workflow stored nothing or the ledger fails.
pub fn run_day(conn: &mut Connection, date: &str) -> Result<DayRun, AuditError> {
    ensure_builtin_workflows(conn)?;
    let workflow = active_workflow(conn, BUILTIN_LEDGER)?;
    let pins = pin_day(conn, date)?;
    let inputs = inputs_of(conn, &pins)?;
    let request = DayRequest {
        date: date.to_string(),
        daily_file: None,
        invoice_file: None,
        pins,
    };
    let started_at = now_vietnam_iso();
    let run = run_workflow(conn, &workflow.validated, &request);
    let origin = RunOrigin {
        trigger: "manual",
        started_at: &started_at,
        inputs: Some(&inputs),
        rerun_of: None,
    };
    let id = record_run(conn, &workflow, &request, &origin, &run)?;
    finish(conn, date, &workflow, &run, id)
}

/// Runs a logged run again with the same workflow version, keywords,
/// comparison pairs and imported batches (WF-021). The new run is logged
/// with `rerun_of` and stored as a new audit run; the old one is untouched.
///
/// # Errors
///
/// `WORKFLOW_RUN_NOT_FOUND`; `RERUN_NOT_POSSIBLE` for a run logged before
/// inputs were recorded; the errors of [`run_day`].
pub fn rerun(conn: &mut Connection, workflow_run_id: &str) -> Result<DayRun, AuditError> {
    type RunRow = (String, String, i64, String, Option<String>);
    let row: Option<RunRow> = conn
        .query_row(
            "SELECT run.workflow_id, workflow.key, run.version, run.business_date, run.inputs_json
             FROM workflow_run run JOIN workflow ON workflow.id = run.workflow_id
             WHERE run.id = ?1",
            [workflow_run_id],
            |row| {
                Ok((
                    row.get(0)?,
                    row.get(1)?,
                    row.get(2)?,
                    row.get(3)?,
                    row.get(4)?,
                ))
            },
        )
        .optional()?;
    let Some((id, key, version, date, inputs)) = row else {
        return Err(AuditError::WorkflowRunNotFound);
    };
    let not_possible = || AuditError::Workflow {
        code: "RERUN_NOT_POSSIBLE".to_string(),
    };
    let inputs: Value = inputs
        .and_then(|json| serde_json::from_str(&json).ok())
        .ok_or_else(not_possible)?;
    let pins: Pins = serde_json::from_value(inputs.clone()).map_err(|_| not_possible())?;
    let workflow = load_version(conn, &id, &key, version)?;
    let request = DayRequest {
        date: date.clone(),
        daily_file: None,
        invoice_file: None,
        pins,
    };
    let started_at = now_vietnam_iso();
    let run = run_workflow(conn, &workflow.validated, &request);
    let origin = RunOrigin {
        trigger: "rerun",
        started_at: &started_at,
        inputs: Some(&inputs),
        rerun_of: Some(workflow_run_id),
    };
    let new_id = record_run(conn, &workflow, &request, &origin, &run)?;
    finish(conn, &date, &workflow, &run, new_id)
}
