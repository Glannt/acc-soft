//! Stored workflows and run logs (WF-013), and the day audit run through a
//! workflow (WF-014). Tables: migration 0006, all append-only.

use rusqlite::{Connection, OptionalExtension, params};
use sha2::{Digest, Sha256};
use uuid::Uuid;
use workflow_engine::execute::{NodeRunStatus, RunStatus};
use workflow_engine::template::BUILTIN;
use workflow_engine::{ValidatedWorkflow, validate_json};

use crate::repository::{AuditError, AuditRun, ReviewError, load_run};
use crate::workflow::{DayRequest, WorkflowRun, run_workflow};
use import_engine::time::now_vietnam_iso;

/// What the Đối soát tab runs.
pub const BUILTIN_LEDGER: &str = "daily-audit-ledger";

/// The version of a workflow that runs, validated.
#[derive(Debug, Clone)]
pub struct ActiveWorkflow {
    pub workflow_id: String,
    pub key: String,
    pub version: i64,
    pub sha256: String,
    pub validated: ValidatedWorkflow,
}

fn sha256(text: &str) -> String {
    use std::fmt::Write;
    Sha256::digest(text.as_bytes())
        .iter()
        .fold(String::with_capacity(64), |mut hex, byte| {
            let _ = write!(hex, "{byte:02x}");
            hex
        })
}

/// Stores each built-in workflow of this build: once, and again as a new
/// version when this build's definition differs from the newest one.
///
/// # Errors
///
/// A database error.
///
/// # Panics
///
/// Never in practice: built-in definitions are validated by tests.
pub fn ensure_builtin_workflows(conn: &Connection) -> rusqlite::Result<()> {
    for (key, definition) in BUILTIN {
        let validated = validate_json(definition).expect("built-in workflow is valid");
        let hash = sha256(definition);
        let existing: Option<String> = conn
            .query_row("SELECT id FROM workflow WHERE key = ?1", [key], |row| {
                row.get(0)
            })
            .optional()?;
        let now = now_vietnam_iso();
        let id = if let Some(id) = existing {
            id
        } else {
            let id = Uuid::new_v4().to_string();
            conn.execute(
                "INSERT INTO workflow (id, key, name, created_at) VALUES (?1, ?2, ?3, ?4)",
                params![id, key, validated.workflow.name, now],
            )?;
            id
        };
        let newest: Option<(i64, String)> = conn
            .query_row(
                "SELECT version, sha256 FROM workflow_version WHERE workflow_id = ?1
                 ORDER BY version DESC LIMIT 1",
                [&id],
                |row| Ok((row.get(0)?, row.get(1)?)),
            )
            .optional()?;
        let next = match newest {
            Some((_, stored)) if stored == hash => continue,
            Some((version, _)) => version + 1,
            None => 1,
        };
        conn.execute(
            "INSERT INTO workflow_version
                 (workflow_id, version, status, schema_version, definition_json, sha256, note,
                  created_at)
             VALUES (?1, ?2, 'ACTIVE', ?3, ?4, ?5, ?6, ?7)",
            params![
                id,
                next,
                validated.workflow.schema_version,
                definition,
                hash,
                if next == 1 {
                    "Mẫu có sẵn"
                } else {
                    "Mẫu có sẵn, cập nhật theo phiên bản ứng dụng"
                },
                now
            ],
        )?;
        log::info!("workflow stored: key={key} version={next}");
    }
    Ok(())
}

/// The newest version of `key`, validated.
///
/// # Errors
///
/// `WORKFLOW_NOT_FOUND`, `WORKFLOW_INVALID` (a stored definition this build
/// cannot run) or a database error.
pub fn active_workflow(conn: &Connection, key: &str) -> Result<ActiveWorkflow, AuditError> {
    let row: Option<(String, i64, String, String)> = conn
        .query_row(
            "SELECT version.workflow_id, version.version, version.sha256, version.definition_json
             FROM workflow_version version
             JOIN workflow ON workflow.id = version.workflow_id
             WHERE workflow.key = ?1
             ORDER BY version.version DESC LIMIT 1",
            [key],
            |row| Ok((row.get(0)?, row.get(1)?, row.get(2)?, row.get(3)?)),
        )
        .optional()?;
    let Some((workflow_id, version, sha256, definition)) = row else {
        return Err(AuditError::Workflow {
            code: "WORKFLOW_NOT_FOUND".to_string(),
        });
    };
    let validated = validate_json(&definition).map_err(|_| AuditError::Workflow {
        code: "WORKFLOW_INVALID".to_string(),
    })?;
    Ok(ActiveWorkflow {
        workflow_id,
        key: key.to_string(),
        version,
        sha256,
        validated,
    })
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
    trigger: &str,
    started_at: &str,
    run: &WorkflowRun,
) -> rusqlite::Result<String> {
    let id = Uuid::new_v4().to_string();
    let tx = conn.transaction()?;
    tx.execute(
        "INSERT INTO workflow_run (id, workflow_id, version, business_date, trigger, status,
                                   started_at, completed_at, audit_run_id)
         VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9)",
        params![
            id,
            workflow.workflow_id,
            workflow.version,
            request.date,
            trigger,
            run.report.status.as_str(),
            started_at,
            now_vietnam_iso(),
            run.audit_run_id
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

/// A day audited through the ledger workflow.
#[derive(Debug, Clone)]
pub struct DayRun {
    pub run: AuditRun,
    pub workflow_run_id: String,
    pub status: RunStatus,
    pub workflow_version: i64,
}

/// The Đối soát tab: runs the "from the ledger" workflow for `date` and
/// logs it. Same results and error codes as [`crate::repository::run_audit`].
///
/// # Errors
///
/// [`AuditError::MissingInvoiceDetail`] when no invoice detail is imported
/// for the day (the run is still logged as `FAILED`); another
/// [`AuditError`] when the workflow stored nothing or the ledger fails.
pub fn run_day(conn: &mut Connection, date: &str) -> Result<DayRun, AuditError> {
    ensure_builtin_workflows(conn)?;
    let workflow = active_workflow(conn, BUILTIN_LEDGER)?;
    let request = DayRequest {
        date: date.to_string(),
        daily_file: None,
        invoice_file: None,
    };
    let started_at = now_vietnam_iso();
    let run = run_workflow(conn, &workflow.validated, &request);
    let workflow_run_id = record_run(conn, &workflow, &request, "manual", &started_at, &run)?;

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
