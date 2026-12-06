//! Stored workflows, their lifecycle and run logs (WF-013, WF-020, WF-021),
//! and the day audit run through a workflow (WF-014). Tables: migrations
//! 0006–0007, all append-only.

use std::collections::BTreeMap;
use std::fmt;
use std::path::PathBuf;

use rusqlite::{Connection, OptionalExtension, Transaction, params};
use serde_json::{Value, json};
use sha2::{Digest, Sha256};
use uuid::Uuid;
use workflow_engine::execute::{NodeRun, NodeRunStatus, RunStatus};
use workflow_engine::template::BUILTIN;
use workflow_engine::{ValidatedWorkflow, WorkflowError, validate_json};

use crate::definition_store::{self, DefinitionKind, RunMode};
use crate::finding::Finding;
use crate::repository::{
    AuditError, AuditRun, ReviewError, active_keywords, active_reconcile, latest_batch, load_run,
};
use crate::workflow::{
    Data, DayRequest, ExcelInput, FindingSet, Pins, Used, WorkflowRun, run_workflow,
};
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
    RunNotFound,
    /// A new workflow name is empty or longer than [`MAX_WORKFLOW_NAME_CHARS`].
    NameInvalid,
    /// Another workflow already has this name.
    NameTaken,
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

fn definition_json(conn: &Connection, id: &str, version: i64) -> rusqlite::Result<Option<String>> {
    conn.query_row(
        "SELECT definition_json FROM workflow_version WHERE workflow_id = ?1 AND version = ?2",
        params![id, version],
        |row| row.get(0),
    )
    .optional()
}

fn problem(code: &'static str, message: &str, node: Option<&str>) -> WorkflowError {
    WorkflowError {
        code,
        message: message.to_string(),
        node: node.map(str::to_string),
        edge: None,
    }
}

/// What the Đối soát tab needs from its workflow, beyond a valid graph: it
/// is started by the "Chạy đối soát" button for a day already imported, so
/// it reads the ledger (no file sources or import steps) and must read the
/// invoice detail (a run without it can never store anything).
fn ledger_problems(workflow: &workflow_engine::Workflow) -> Vec<WorkflowError> {
    let mut problems = Vec::new();
    for node in &workflow.nodes {
        let kind = node.kind.as_str();
        if kind.starts_with("trigger.") && kind != "trigger.manual" {
            problems.push(problem(
                "WORKFLOW_LEDGER_TRIGGER",
                "Quy trình của tab Đối soát chỉ chạy khi bấm nút: dùng bước “Bấm chạy”.",
                Some(&node.id),
            ));
        }
        if (kind.starts_with("source.") && kind != "source.ledger") || kind.starts_with("import.") {
            problems.push(problem(
                "WORKFLOW_LEDGER_FILES",
                "Quy trình của tab Đối soát đọc dữ liệu đã nhập; nhập tệp làm ở tab 01/02. Dùng bước “Dữ liệu đã nhập”.",
                Some(&node.id),
            ));
        }
    }
    let reads_invoices = workflow.nodes.iter().any(|node| {
        node.kind == "source.ledger"
            && node.params.get("file").and_then(Value::as_str) == Some("invoice_detail")
    });
    if !reads_invoices {
        problems.push(problem(
            "WORKFLOW_LEDGER_NO_INVOICES",
            "Cần một bước “Dữ liệu đã nhập” đọc chi tiết hóa đơn; thiếu nó thì không lưu được lần đối soát nào.",
            None,
        ));
    }
    problems
}

/// Every problem that keeps `definition` from being saved as a version of
/// `key`: the validator's (WF-010) plus what the workflow's place in the app
/// requires. Empty when it can be saved and activated.
#[must_use]
pub fn check(key: &str, definition: &str) -> Vec<WorkflowError> {
    let parsed: Result<workflow_engine::Workflow, _> = serde_json::from_str(definition);
    let mut problems = match validate_json(definition) {
        Ok(_) => Vec::new(),
        Err(errors) => errors,
    };
    if key == BUILTIN_LEDGER {
        if let Ok(workflow) = parsed {
            problems.extend(ledger_problems(&workflow));
        }
    }
    problems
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
    let problems = check(key, definition);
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
    name: &str,
    definition: &str,
) -> Result<String, WorkflowStoreError> {
    let name = name.trim();
    if name.is_empty() || name.chars().count() > MAX_WORKFLOW_NAME_CHARS {
        return Err(WorkflowStoreError::NameInvalid);
    }
    let taken = list_workflows(conn)?
        .iter()
        .any(|w| w.name.trim().to_lowercase() == name.to_lowercase());
    if taken {
        return Err(WorkflowStoreError::NameTaken);
    }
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
    let problems = check(&key, &definition);
    if !problems.is_empty() {
        return Err(WorkflowStoreError::Invalid(problems));
    }
    let validated = validate_json(&definition).map_err(WorkflowStoreError::Invalid)?;
    let tx = conn.unchecked_transaction()?;
    let id = Uuid::new_v4().to_string();
    tx.execute(
        "INSERT INTO workflow (id, key, name, created_at) VALUES (?1, ?2, ?3, ?4)",
        params![id, key, name, now_vietnam_iso()],
    )?;
    insert_version(
        &tx,
        &id,
        &definition,
        validated.workflow.schema_version,
        Origin::User,
        None,
    )?;
    tx.commit()?;
    log::info!("workflow created: key={key}");
    Ok(key)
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
    if let Some(definition) = definition_json(conn, &id, version)? {
        let problems = check(key, &definition);
        if !problems.is_empty() {
            return Err(WorkflowStoreError::Invalid(problems));
        }
    }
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
    let problems = check(key, &definition);
    if !problems.is_empty() {
        return Err(WorkflowStoreError::Invalid(problems));
    }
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
        // By the step's `file` parameter, not its id: users may rename steps.
        let reads_invoices = |id: &str| {
            workflow.validated.workflow.nodes.iter().any(|node| {
                node.id == id
                    && node.params.get("file").and_then(Value::as_str) == Some("invoice_detail")
            })
        };
        let invoices_missing = run.report.nodes.iter().any(|node| {
            node.node_kind == "source.ledger"
                && node.status == NodeRunStatus::InsufficientData
                && reads_invoices(&node.node_id)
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
        pins,
        ..DayRequest::default()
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
        pins,
        // The same files, refused if their SHA-256 changed (WF-078).
        excel: excel_inputs(&inputs),
        // The same definition versions, even if another one is active now.
        replay: replayed_definitions(&inputs),
        ..DayRequest::default()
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

// ---------------------------------------------------------------------------
// Runs started from the editor (WF-078): one file per "Tệp Excel" step.
// ---------------------------------------------------------------------------

/// User-defined step kinds and the parameters naming their definition.
const USER_STEPS: [(&str, DefinitionKind, &str); 3] = [
    ("source.excel", DefinitionKind::SourceSchema, "schema"),
    ("reconcile.tables", DefinitionKind::ReconcileSet, "set"),
    ("check.criteria", DefinitionKind::CriteriaSet, "criteria"),
];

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
}

/// Why `workflow` can only run as a trial: the version is not the active
/// one, or a user definition it uses is not `ACTIVE` (ADR-012 §5).
fn trial_reasons(
    conn: &Connection,
    workflow: &ActiveWorkflow,
    status: VersionStatus,
) -> Vec<String> {
    let mut reasons = Vec::new();
    if status != VersionStatus::Active {
        reasons.push(format!(
            "Quy trình bản {} chưa được đưa vào dùng.",
            workflow.version
        ));
    }
    for node in &workflow.validated.workflow.nodes {
        for (kind_name, kind, key_param) in USER_STEPS {
            if node.kind != kind_name {
                continue;
            }
            let Some(key) = node.params.get(key_param).and_then(Value::as_str) else {
                continue; // The step fails with NODE_PARAM_MISSING.
            };
            // A real run uses the active version, whatever the step pinned.
            if definition_store::resolve_for_run(conn, kind, key, None, RunMode::Production)
                .is_err()
            {
                let what = match kind {
                    DefinitionKind::SourceSchema => "Khai báo cột",
                    DefinitionKind::ReconcileSet => "Cấu hình đối soát",
                    DefinitionKind::CriteriaSet => "Bộ tiêu chí",
                };
                reasons.push(format!(
                    "{what} “{key}” của bước “{}” chưa có phiên bản Đang dùng.",
                    node.id
                ));
            }
        }
    }
    reasons
}

/// Findings the run produced: what reached a "Lưu kết quả" step, else what
/// the checks found.
fn findings_of(run: &WorkflowRun) -> Vec<Finding> {
    let from = |kind: &str| -> Option<Vec<Finding>> {
        let sets: Vec<&FindingSet> = run
            .report
            .nodes
            .iter()
            .filter(|node| node.node_kind == kind)
            .filter_map(|node| match run.report.output(&node.node_id, "findings") {
                Some(Data::Findings(set)) => Some(set),
                _ => None,
            })
            .collect();
        (!sets.is_empty()).then(|| sets.iter().flat_map(|s| s.findings.clone()).collect())
    };
    from("output.store_run")
        .or_else(|| from("check.criteria"))
        .unwrap_or_default()
}

/// Adds what the user-defined steps used to a run's inputs: the files (to
/// run again, with their SHA-256) and every definition version.
fn add_used(inputs: &mut Value, used: &Used) {
    let mut excel = serde_json::Map::new();
    for (node, (path, file)) in &used.files {
        excel.insert(
            node.clone(),
            json!({
                "path": path.to_string_lossy(),
                "file_name": file.file_name,
                "sha256": file.sha256,
            }),
        );
        if let Some(sources) = inputs["sources"].as_array_mut() {
            sources.push(json!({
                "file_type": "EXCEL",
                "file_name": file.file_name,
                "sha256": file.sha256,
                "profile_version": file.schema.version,
                "node": node,
            }));
        }
    }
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

/// The "Tệp Excel" files a logged run read, to read them again.
fn excel_inputs(inputs: &Value) -> BTreeMap<String, ExcelInput> {
    inputs["excel_files"]
        .as_object()
        .map(|files| {
            files
                .iter()
                .filter_map(|(node, file)| {
                    Some((
                        node.clone(),
                        ExcelInput {
                            path: PathBuf::from(file["path"].as_str()?),
                            sha256: file["sha256"].as_str().map(str::to_string),
                        },
                    ))
                })
                .collect()
        })
        .unwrap_or_default()
}

/// Runs one saved version of a workflow for `date` with the files given
/// per step (`source.excel`, `source.daily_report`, `source.invoice_detail`).
/// It is a real run, logged and stored, only when the version is active and
/// every user definition it uses is `ACTIVE`; otherwise it is a trial run:
/// the findings are returned and nothing is written (ADR-012 §5).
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
    files: &BTreeMap<String, PathBuf>,
) -> Result<EditorRun, AuditError> {
    let missing = |code: &str| AuditError::Workflow {
        code: code.to_string(),
    };
    let id = workflow_id(conn, key)?.ok_or_else(|| missing("WORKFLOW_NOT_FOUND"))?;
    let status = versions_of(conn, &id)?
        .into_iter()
        .find(|v| v.version == version)
        .ok_or_else(|| missing("WORKFLOW_VERSION_NOT_FOUND"))?
        .status;
    let workflow = load_version(conn, &id, key, version)?;
    let trial_reasons = trial_reasons(conn, &workflow, status);
    let mode = if trial_reasons.is_empty() {
        RunMode::Production
    } else {
        RunMode::Trial
    };
    let nodes = &workflow.validated.workflow.nodes;
    let pins = if nodes.iter().any(|node| node.kind == "source.ledger") {
        pin_day(conn, date)?
    } else {
        Pins {
            batches_pinned: true,
            ..Pins::default()
        }
    };
    let mut request = DayRequest {
        date: date.to_string(),
        pins,
        mode,
        ..DayRequest::default()
    };
    for node in nodes {
        let Some(path) = files.get(&node.id) else {
            continue;
        };
        match node.kind.as_str() {
            "source.excel" => {
                request.excel.insert(
                    node.id.clone(),
                    ExcelInput {
                        path: path.clone(),
                        sha256: None,
                    },
                );
            }
            "source.daily_report" => request.daily_file = Some(path.clone()),
            "source.invoice_detail" => request.invoice_file = Some(path.clone()),
            _ => {}
        }
    }
    let started_at = now_vietnam_iso();
    let run = run_workflow(conn, &workflow.validated, &request);
    let workflow_run_id = if mode == RunMode::Production {
        let mut inputs = inputs_of(conn, &request.pins)?;
        add_used(&mut inputs, &run.used);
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
    Ok(EditorRun {
        mode,
        trial_reasons,
        status: run.report.status,
        findings: findings_of(&run),
        nodes: run.report.nodes,
        workflow_run_id,
        audit_run_id: run.audit_run_id,
    })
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
            // A rename is a new version: show the name of the version that runs.
            let name = match active_version {
                Some(version) => definition_json(conn, &id, version)?
                    .and_then(|json| parse_definition(&json).ok())
                    .map_or(name, |workflow| workflow.name),
                None => name,
            };
            Ok(WorkflowInfo {
                key,
                name,
                active_version,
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
    use workflow_engine::catalog::{resolve, spec};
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
            let data_label = workflow
                .nodes
                .iter()
                .find(|node| node.id == edge.from.node)
                .and_then(|node| {
                    let port = spec(&node.kind)?.output(&edge.from.port)?;
                    resolve(&port.data, &node.params)
                })
                .map(|data| data.label().to_string())
                .unwrap_or_default();
            GraphEdge {
                from_node: edge.from.node.clone(),
                from_port: edge.from.port.clone(),
                to_node: edge.to.node.clone(),
                to_port: edge.to.port.clone(),
                data_label,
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

const RUN_COLUMNS: &str = "run.id, workflow.key, run.version, run.business_date, run.trigger,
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
    let id = workflow_id(conn, key)?.ok_or(WorkflowStoreError::NotFound)?;
    let mut statement = conn.prepare(&format!(
        "SELECT {RUN_COLUMNS}
         FROM workflow_run run JOIN workflow ON workflow.id = run.workflow_id
         WHERE run.workflow_id = ?1
         ORDER BY run.started_at DESC, run.rowid DESC
         LIMIT ?2"
    ))?;
    let limit = i64::try_from(limit).unwrap_or(i64::MAX);
    let runs = statement
        .query_map(params![id, limit], run_log)?
        .collect::<rusqlite::Result<_>>()?;
    Ok(runs)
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
    pub records_in: i64,
    pub records_out: i64,
    pub duration_ms: i64,
    pub missing_inputs: Vec<String>,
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
}

/// A logged run with its steps and the version it ran.
#[derive(Debug, Clone, PartialEq)]
pub struct RunDetail {
    pub run: RunLog,
    /// `None` for runs logged before inputs were recorded.
    pub inputs: Option<RunInputs>,
    pub nodes: Vec<NodeLog>,
    pub graph: WorkflowGraph,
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
    let row: Option<(RunLog, String, Option<String>)> = conn
        .query_row(
            &format!(
                "SELECT {RUN_COLUMNS}, run.workflow_id, run.inputs_json
                 FROM workflow_run run JOIN workflow ON workflow.id = run.workflow_id
                 WHERE run.id = ?1"
            ),
            [run_id],
            |row| Ok((run_log(row)?, row.get(11)?, row.get(12)?)),
        )
        .optional()?;
    let Some((run, workflow_id, inputs_json)) = row else {
        return Err(WorkflowStoreError::RunNotFound);
    };
    let inputs = inputs_json
        .and_then(|json| serde_json::from_str::<Value>(&json).ok())
        .map(|json| inputs_from(&json));
    let (info, definition) = definition_at(conn, &workflow_id, run.version)?;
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
        run,
        inputs,
        nodes,
        graph,
    })
}
