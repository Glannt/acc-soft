//! Stores audit runs of the workflow and serves their findings for review.
//!
//! The only place that reads or writes the `audit_*`, `record_outcome`,
//! `criterion_result` and `reconcile_result` tables.

use std::collections::BTreeMap;
use std::fmt;
use std::ops::Deref;

use import_engine::profile_store::ProfileStoreError;
use import_engine::time::now_vietnam_iso;
use rusqlite::{Connection, OptionalExtension, params};
use serde_json::{Value, json};
use uuid::Uuid;

use crate::finding::{Finding, Severity};
use crate::rules::POLICY_VERSION;
use crate::user_steps::{FileRef, RecordOutcome, UserReconciled, file_names, sheet_names};

/// A completed audit of one business day.
#[derive(Debug, Clone)]
pub struct AuditRun {
    pub id: String,
    /// `YYYY-MM-DD`, Vietnam-local.
    pub business_date: String,
    pub started_at: String,
    pub findings: Vec<StoredFinding>,
}

/// Review state of a finding (FR-REVIEW-002). The four values of the
/// `audit_finding.status` column: Mới phát hiện, Đang xác minh, Đã xử lý,
/// Không phải sai lệch.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ReviewStatus {
    Open,
    Reviewed,
    Resolved,
    Ignored,
}

impl ReviewStatus {
    #[must_use]
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Open => "OPEN",
            Self::Reviewed => "REVIEWED",
            Self::Resolved => "RESOLVED",
            Self::Ignored => "IGNORED",
        }
    }

    /// Parses the stored value.
    #[must_use]
    pub fn parse(value: &str) -> Option<Self> {
        match value {
            "OPEN" => Some(Self::Open),
            "REVIEWED" => Some(Self::Reviewed),
            "RESOLVED" => Some(Self::Resolved),
            "IGNORED" => Some(Self::Ignored),
            _ => None,
        }
    }

    /// Closing a finding needs a written reason (FR-REVIEW-003).
    #[must_use]
    pub fn needs_note(self) -> bool {
        matches!(self, Self::Resolved | Self::Ignored)
    }
}

/// A finding as stored: its id and current review status.
#[derive(Debug, Clone, PartialEq)]
pub struct StoredFinding {
    pub id: String,
    pub status: ReviewStatus,
    pub finding: Finding,
}

impl Deref for StoredFinding {
    type Target = Finding;

    fn deref(&self) -> &Finding {
        &self.finding
    }
}

#[derive(Debug)]
pub enum AuditError {
    /// The active comparison pairs cannot be loaded (WF-003).
    Profile(ProfileStoreError),
    /// The audit workflow stored nothing; `code` is the first node error.
    Workflow {
        code: String,
    },
    /// No logged workflow run has this id (WF-021).
    WorkflowRunNotFound,
    Sqlite(rusqlite::Error),
}

impl AuditError {
    /// Stable machine-readable code (UI/support contract).
    #[must_use]
    pub fn code(&self) -> &'static str {
        match self {
            Self::Profile(error) => error.code(),
            Self::Workflow { .. } => "WORKFLOW_FAILED",
            Self::WorkflowRunNotFound => "WORKFLOW_RUN_NOT_FOUND",
            Self::Sqlite(_) => "DATABASE_ERROR",
        }
    }
}

impl fmt::Display for AuditError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Profile(error) => write!(f, "{error}"),
            Self::Workflow { code } => write!(f, "audit workflow stored nothing ({code})"),
            Self::WorkflowRunNotFound => write!(f, "workflow run not found"),
            Self::Sqlite(error) => write!(f, "database error: {error}"),
        }
    }
}

impl std::error::Error for AuditError {}

impl From<ProfileStoreError> for AuditError {
    fn from(error: ProfileStoreError) -> Self {
        Self::Profile(error)
    }
}

impl From<rusqlite::Error> for AuditError {
    fn from(error: rusqlite::Error) -> Self {
        Self::Sqlite(error)
    }
}

/// Codes and counts only: findings can contain product and customer text,
/// which must not reach ordinary logs (AGENTS.md §6.3).
pub(crate) fn log_run(run: &AuditRun, errors: usize) {
    let mut rules: Vec<&str> = run.findings.iter().map(|f| f.rule_code.as_str()).collect();
    rules.sort_unstable();
    rules.dedup();
    log::info!(
        "audit completed: date={} run={} findings={} errors={errors} rules={}",
        run.business_date,
        run.id,
        run.findings.len(),
        rules.join(",")
    );
}

/// Stores a run, its findings, the per-record outcomes of user-defined
/// steps (`record_outcome`, `criterion_result`) and their reconciliation
/// tables (`reconcile_result`, WF-093) in one transaction.
pub(crate) fn store(
    conn: &mut Connection,
    run: &AuditRun,
    outcomes: &[RecordOutcome],
    tables: &[&UserReconciled],
) -> rusqlite::Result<()> {
    let tx = conn.transaction()?;
    tx.execute(
        "INSERT INTO audit_run (
             id, status, started_at, completed_at, business_date, rule_policy_version
         ) VALUES (?1, 'COMPLETED', ?2, ?3, ?4, ?5)",
        params![
            run.id,
            run.started_at,
            now_vietnam_iso(),
            run.business_date,
            POLICY_VERSION,
        ],
    )?;

    let created_at = now_vietnam_iso();
    for finding in &run.findings {
        let currency = |amount: Option<i64>| amount.map(|_| "VND");
        // WF-146: prepared once per transaction; parsing per row was most of a large run.
        tx.prepare_cached(
            "INSERT INTO audit_finding (
                 id, audit_run_id, rule_code, severity, status, title, message,
                 expected_amount, expected_amount_currency,
                 actual_amount, actual_amount_currency,
                 difference, difference_currency,
                 evidence_json, created_at
             ) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11, ?12, ?13, ?14, ?15)",
        )?
        .execute(params![
            finding.id,
            run.id,
            finding.rule_code,
            finding.severity.as_str(),
            finding.status.as_str(),
            finding.title,
            finding.message,
            finding.expected,
            currency(finding.expected),
            finding.actual,
            currency(finding.actual),
            finding.difference,
            currency(finding.difference),
            evidence(finding).to_string(),
            created_at,
        ])?;
    }
    store_outcomes(&tx, run, outcomes)?;
    for table in tables {
        tx.execute(
            "INSERT INTO reconcile_result (audit_run_id, node_id, def_key, def_version, def_sha256,
                                           left_file, right_file, table_json)
             VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8)",
            params![
                run.id,
                table.node,
                table.set.key,
                table.set.version,
                table.set.sha256,
                side_files(&table.left, &table.left_name).to_string(),
                side_files(&table.right, &table.right_name).to_string(),
                json!(table.table).to_string(),
            ],
        )?;
    }
    tx.commit()
}

/// The files of one side of a stored table: the file, or with several their
/// names joined and each of them under `files`, where a row `[file, row]` of
/// the table is in `files[file]` (LNK-002).
fn side_files(files: &[FileRef], name: &str) -> Value {
    let one = |file: &FileRef| {
        json!({
            "file_name": file.file_name,
            "sha256": file.sha256,
            "sheet": file.sheet,
            "schema": file.schema,
        })
    };
    let mut stored = match files {
        [file] => one(file),
        _ => json!({
            "file_name": file_names(files),
            "sheet": sheet_names(files),
            "files": files.iter().map(one).collect::<Vec<_>>(),
        }),
    };
    stored["name"] = json!(name);
    stored
}

/// A reconciliation table stored with a run (WF-093), as JSON: the same shape
/// a preview returns, so a stored run is shown without reading the files.
#[derive(Debug, Clone, PartialEq)]
pub struct StoredReconcile {
    pub node_id: String,
    pub def_key: String,
    pub def_version: i64,
    /// File name, SHA-256, sheet, schema and schema name of each side.
    pub left: Value,
    pub right: Value,
    pub table: Value,
}

/// The reconciliation tables of a run, in step order of storing; empty for a
/// run stored before WF-093 or without a "Đối soát" step.
///
/// # Errors
///
/// A database error, or stored JSON that no longer parses.
pub fn load_reconcile_results(
    conn: &Connection,
    run_id: &str,
) -> rusqlite::Result<Vec<StoredReconcile>> {
    let mut statement = conn.prepare(
        "SELECT node_id, def_key, def_version, left_file, right_file, table_json
         FROM reconcile_result WHERE audit_run_id = ?1 ORDER BY rowid",
    )?;
    let parse = |index: usize, text: String| {
        serde_json::from_str::<Value>(&text).map_err(|error| {
            rusqlite::Error::FromSqlConversionFailure(
                index,
                rusqlite::types::Type::Text,
                error.into(),
            )
        })
    };
    statement
        .query_map([run_id], |row| {
            Ok(StoredReconcile {
                node_id: row.get(0)?,
                def_key: row.get(1)?,
                def_version: row.get(2)?,
                left: parse(3, row.get(3)?)?,
                right: parse(4, row.get(4)?)?,
                table: parse(5, row.get(5)?)?,
            })
        })?
        .collect()
}

/// `record_outcome` and `criterion_result` rows of a run (WF-078). A user
/// check's finding has the same node and record as its outcome.
fn store_outcomes(
    tx: &rusqlite::Transaction<'_>,
    run: &AuditRun,
    outcomes: &[RecordOutcome],
) -> rusqlite::Result<()> {
    let finding_ids: BTreeMap<(String, String), &str> = run
        .findings
        .iter()
        .filter_map(|finding| {
            let node = finding.evidence.get("node")?.as_str()?;
            let record = finding.evidence.get("record_ref")?;
            Some(((node.to_string(), record.to_string()), finding.id.as_str()))
        })
        .collect();
    for outcome in outcomes {
        let record = outcome.record_ref.to_string();
        let finding_id = outcome
            .has_finding
            .then(|| finding_ids.get(&(outcome.node.clone(), record.clone())))
            .flatten();
        let outcome_text = serde_json::to_value(outcome.outcome)
            .ok()
            .and_then(|value| value.as_str().map(str::to_string))
            .unwrap_or_default();
        tx.prepare_cached(
            "INSERT INTO record_outcome (audit_run_id, node_id, def_kind, def_key, def_version,
                                         record_ref, outcome, severity, finding_id)
             VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9)",
        )?
        .execute(params![
            run.id,
            outcome.node,
            outcome.kind.as_str(),
            outcome.definition.key,
            outcome.definition.version,
            record,
            outcome_text,
            outcome.severity.map(Severity::as_str),
            finding_id,
        ])?;
        for (criterion, truth) in &outcome.criteria {
            tx.prepare_cached(
                "INSERT INTO criterion_result (audit_run_id, node_id, def_key, def_version,
                                               record_ref, criterion_id, outcome)
                 VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7)",
            )?
            .execute(params![
                run.id,
                outcome.node,
                outcome.definition.key,
                outcome.definition.version,
                record,
                criterion,
                json!(truth).as_str(),
            ])?;
        }
    }
    Ok(())
}

/// The finding's own evidence plus its location, so a stored finding can be
/// traced back to its rows without the in-memory struct.
fn evidence(finding: &Finding) -> Value {
    let mut value = finding.evidence.clone();
    if let Value::Object(map) = &mut value {
        map.insert("invoice_code".into(), json!(finding.invoice_code));
        map.insert("daily_rows".into(), json!(finding.daily_rows));
        map.insert("detail_rows".into(), json!(finding.detail_rows));
        map.insert("product_name".into(), json!(finding.product_name));
    }
    value
}

// ---------------------------------------------------------------------------
// Run history (APP-014)
// ---------------------------------------------------------------------------

/// One stored audit run, without its findings.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RunSummary {
    pub id: String,
    pub business_date: Option<String>,
    pub started_at: String,
    pub policy_version: Option<String>,
    pub error_count: i64,
    pub info_count: i64,
    /// Errors and warnings still `OPEN`; information findings need no action.
    pub open_count: i64,
}

const RUN_SUMMARY_SQL: &str = "
    SELECT run.id, run.business_date, run.started_at, run.rule_policy_version,
           (SELECT COUNT(*) FROM audit_finding f WHERE f.audit_run_id = run.id AND f.severity = 'ERROR'),
           (SELECT COUNT(*) FROM audit_finding f WHERE f.audit_run_id = run.id AND f.severity = 'INFO'),
           (SELECT COUNT(*) FROM audit_finding f WHERE f.audit_run_id = run.id AND f.status = 'OPEN' AND f.severity <> 'INFO')
    FROM audit_run run";

fn run_summary(row: &rusqlite::Row<'_>) -> rusqlite::Result<RunSummary> {
    Ok(RunSummary {
        id: row.get(0)?,
        business_date: row.get(1)?,
        started_at: row.get(2)?,
        policy_version: row.get(3)?,
        error_count: row.get(4)?,
        info_count: row.get(5)?,
        open_count: row.get(6)?,
    })
}

fn summary_by_id(conn: &Connection, run_id: &str) -> rusqlite::Result<Option<RunSummary>> {
    conn.query_row(
        &format!("{RUN_SUMMARY_SQL} WHERE run.id = ?1"),
        [run_id],
        run_summary,
    )
    .optional()
}

/// Why a stored run, finding or review action is not available.
#[derive(Debug)]
pub enum ReviewError {
    RunNotFound,
    FindingNotFound,
    NoteRequired,
    StatusUnchanged,
    Sqlite(rusqlite::Error),
}

impl ReviewError {
    /// Stable machine-readable code.
    #[must_use]
    pub fn code(&self) -> &'static str {
        match self {
            Self::RunNotFound => "AUDIT_RUN_NOT_FOUND",
            Self::FindingNotFound => "FINDING_NOT_FOUND",
            Self::NoteRequired => "REVIEW_NOTE_REQUIRED",
            Self::StatusUnchanged => "REVIEW_STATUS_UNCHANGED",
            Self::Sqlite(_) => "DATABASE_ERROR",
        }
    }
}

impl fmt::Display for ReviewError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::RunNotFound => write!(f, "audit run not found"),
            Self::FindingNotFound => write!(f, "finding not found"),
            Self::NoteRequired => write!(f, "a note is required to close a finding"),
            Self::StatusUnchanged => write!(f, "the finding already has this status"),
            Self::Sqlite(error) => write!(f, "database error: {error}"),
        }
    }
}

impl std::error::Error for ReviewError {}

impl From<rusqlite::Error> for ReviewError {
    fn from(error: rusqlite::Error) -> Self {
        Self::Sqlite(error)
    }
}

const FINDING_SQL: &str = "
    SELECT id, audit_run_id, rule_code, severity, status, title, message,
           expected_amount, actual_amount, difference, evidence_json
    FROM audit_finding";

fn rows_of(value: &Value) -> Vec<i64> {
    value
        .as_array()
        .map(|rows| rows.iter().filter_map(Value::as_i64).collect())
        .unwrap_or_default()
}

/// Rebuilds a stored finding; the location kept in `evidence_json` goes
/// back to its own fields.
fn stored_finding(row: &rusqlite::Row<'_>) -> rusqlite::Result<(String, StoredFinding)> {
    let text = |index: usize, value: &str| {
        rusqlite::Error::FromSqlConversionFailure(
            index,
            rusqlite::types::Type::Text,
            format!("unexpected value {value:?}").into(),
        )
    };
    let severity: String = row.get(3)?;
    let severity = match severity.as_str() {
        "ERROR" => Severity::Error,
        "WARNING" => Severity::Warning,
        "INFO" => Severity::Info,
        other => return Err(text(3, other)),
    };
    let status: String = row.get(4)?;
    let status = ReviewStatus::parse(&status).ok_or_else(|| text(4, &status))?;
    let evidence: Option<String> = row.get(10)?;
    let mut evidence: Value = evidence
        .as_deref()
        .map(serde_json::from_str)
        .transpose()
        .map_err(|error| {
            rusqlite::Error::FromSqlConversionFailure(
                10,
                rusqlite::types::Type::Text,
                Box::new(error),
            )
        })?
        .unwrap_or_else(|| json!({}));

    let mut take = |key: &str| {
        evidence
            .as_object_mut()
            .and_then(|map| map.remove(key))
            .unwrap_or(Value::Null)
    };
    let invoice_code = take("invoice_code").as_str().map(str::to_string);
    let daily_rows = rows_of(&take("daily_rows"));
    let detail_rows = rows_of(&take("detail_rows"));
    let product_name = take("product_name").as_str().map(str::to_string);

    Ok((
        row.get(1)?,
        StoredFinding {
            id: row.get(0)?,
            status,
            finding: Finding {
                rule_code: row.get(2)?,
                severity,
                title: row.get(5)?,
                message: row.get(6)?,
                invoice_code,
                daily_rows,
                detail_rows,
                product_name,
                expected: row.get(7)?,
                actual: row.get(8)?,
                difference: row.get(9)?,
                evidence,
            },
        },
    ))
}

/// Re-opens a stored run with its findings and their current review status,
/// without running the rules again.
///
/// # Errors
///
/// [`ReviewError::RunNotFound`] for an unknown id; a database error when the
/// ledger cannot be read.
pub fn load_run(conn: &Connection, run_id: &str) -> Result<AuditRun, ReviewError> {
    let row: Option<(Option<String>, String)> = conn
        .query_row(
            "SELECT business_date, started_at FROM audit_run WHERE id = ?1",
            [run_id],
            |row| Ok((row.get(0)?, row.get(1)?)),
        )
        .optional()?;
    let Some((business_date, started_at)) = row else {
        return Err(ReviewError::RunNotFound);
    };

    let mut statement = conn.prepare(&format!(
        "{FINDING_SQL} WHERE audit_run_id = ?1 ORDER BY rowid"
    ))?;
    let findings = statement
        .query_map([run_id], stored_finding)?
        .map(|row| row.map(|(_, finding)| finding))
        .collect::<rusqlite::Result<Vec<_>>>()?;

    Ok(AuditRun {
        id: run_id.to_string(),
        business_date: business_date.unwrap_or_default(),
        started_at,
        findings,
    })
}

// ---------------------------------------------------------------------------
// Review (APP-011, APP-012)
// ---------------------------------------------------------------------------

/// One recorded status change.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ReviewEvent {
    pub from_status: ReviewStatus,
    pub to_status: ReviewStatus,
    pub note: Option<String>,
    pub created_at: String,
}

fn find(conn: &Connection, finding_id: &str) -> Result<(String, StoredFinding), ReviewError> {
    conn.query_row(
        &format!("{FINDING_SQL} WHERE id = ?1"),
        [finding_id],
        stored_finding,
    )
    .optional()?
    .ok_or(ReviewError::FindingNotFound)
}

/// Changes the review status of a finding and records the change.
///
/// The finding's rule result is never changed; only `status` moves, and the
/// append-only `audit_finding_event` keeps who-did-what history
/// (AGENTS.md §3). `RESOLVED` and `IGNORED` need a note.
///
/// # Errors
///
/// [`ReviewError::FindingNotFound`], [`ReviewError::NoteRequired`],
/// [`ReviewError::StatusUnchanged`], or a database error.
pub fn set_finding_status(
    conn: &mut Connection,
    finding_id: &str,
    to: ReviewStatus,
    note: Option<&str>,
) -> Result<StoredFinding, ReviewError> {
    let (_, mut stored) = find(conn, finding_id)?;
    let note = note.map(str::trim).filter(|note| !note.is_empty());
    if stored.status == to {
        return Err(ReviewError::StatusUnchanged);
    }
    if to.needs_note() && note.is_none() {
        return Err(ReviewError::NoteRequired);
    }

    let tx = conn.transaction()?;
    tx.execute(
        "INSERT INTO audit_finding_event (id, audit_finding_id, from_status, to_status, note, created_at)
         VALUES (?1, ?2, ?3, ?4, ?5, ?6)",
        params![
            Uuid::new_v4().to_string(),
            finding_id,
            stored.status.as_str(),
            to.as_str(),
            note,
            now_vietnam_iso()
        ],
    )?;
    tx.execute(
        "UPDATE audit_finding SET status = ?1 WHERE id = ?2",
        params![to.as_str(), finding_id],
    )?;
    tx.commit()?;

    log::info!(
        "finding reviewed: finding={finding_id} from={} to={}",
        stored.status.as_str(),
        to.as_str()
    );
    stored.status = to;
    Ok(stored)
}

// ---------------------------------------------------------------------------
// Finding detail (APP-010)
// ---------------------------------------------------------------------------

/// Everything shown when a finding is opened.
#[derive(Debug, Clone, PartialEq)]
pub struct FindingDetail {
    pub finding: StoredFinding,
    pub run: RunSummary,
    pub events: Vec<ReviewEvent>,
}

/// Loads a finding with its run and review history.
///
/// # Errors
///
/// [`ReviewError::FindingNotFound`] for an unknown id; a database error when
/// the ledger cannot be read.
pub fn finding_detail(conn: &Connection, finding_id: &str) -> Result<FindingDetail, ReviewError> {
    let (run_id, finding) = find(conn, finding_id)?;
    let run = summary_by_id(conn, &run_id)?.ok_or(ReviewError::RunNotFound)?;

    let mut statement = conn.prepare(
        "SELECT from_status, to_status, note, created_at FROM audit_finding_event
         WHERE audit_finding_id = ?1 ORDER BY created_at, rowid",
    )?;
    let events = statement
        .query_map([finding_id], |row| {
            let parse = |index: usize| -> rusqlite::Result<ReviewStatus> {
                let value: String = row.get(index)?;
                ReviewStatus::parse(&value).ok_or_else(|| {
                    rusqlite::Error::FromSqlConversionFailure(
                        index,
                        rusqlite::types::Type::Text,
                        format!("unexpected status {value:?}").into(),
                    )
                })
            };
            Ok(ReviewEvent {
                from_status: parse(0)?,
                to_status: parse(1)?,
                note: row.get(2)?,
                created_at: row.get(3)?,
            })
        })?
        .collect::<rusqlite::Result<Vec<_>>>()?;

    Ok(FindingDetail {
        finding,
        run,
        events,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::user_steps::DefRef;

    fn file(name: &str, sha: &str) -> FileRef {
        FileRef {
            file_name: name.into(),
            sha256: sha.into(),
            sheet: "Sheet1".into(),
            schema: DefRef {
                key: "hdct".into(),
                version: 1,
                sha256: "s".into(),
            },
        }
    }

    #[test]
    fn a_side_read_from_one_file_is_stored_as_before() {
        assert_eq!(
            side_files(&[file("HD.xlsx", "a")], "Hóa đơn"),
            json!({
                "file_name": "HD.xlsx", "sha256": "a", "sheet": "Sheet1", "name": "Hóa đơn",
                "schema": { "key": "hdct", "version": 1, "sha256": "s" }
            })
        );
    }

    #[test]
    fn a_side_read_from_two_files_keeps_each_file_and_its_hash() {
        let stored = side_files(
            &[file("HD 1.12.xlsx", "a"), file("HD 2.12.xlsx", "b")],
            "HĐ",
        );
        assert_eq!(stored["file_name"], "HD 1.12.xlsx + HD 2.12.xlsx");
        assert_eq!(stored["sheet"], "Sheet1");
        assert_eq!(stored["files"][1]["sha256"], "b");
    }
}
