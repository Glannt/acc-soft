//! Permission gate for every Tauri command (CR-020 §3.4, LIC-005).
//!
//! The session lives in [`AppState`]; each command calls [`require`] before it
//! does any work. The UI may hide buttons, but this is the deciding layer.

use audit_infrastructure::license_store;
use chrono::{DateTime, Utc};
use licensing::{LicensingError, Perm, ReadOnlyReason, Session};
use rusqlite::Connection;

use crate::AppState;
use crate::commands::CommandError;

use Perm::{
    ConfigCriteriaEdit, ConfigReconcileEdit, RunView, WorkflowEdit, WorkflowRun, WorkflowView,
};

/// One row per registered command: the permission it needs, or `None` when it
/// must run without a session (sign-in itself). A test keeps this table in step
/// with `generate_handler!` in `lib.rs`.
///
/// `set_finding_status` -> `WorkflowRun` is pending owner confirmation.
/// `RunExport` and `SettingsEdit` have no Rust command yet.
#[cfg_attr(not(test), allow(dead_code))] // read by the table-coverage test; Task 4 may use it
pub const COMMAND_PERMS: &[(&str, Option<Perm>)] = &[
    ("app_status", None),
    ("load_audit_run", Some(RunView)),
    ("get_finding_detail", Some(RunView)),
    ("list_workflow_runs", Some(RunView)),
    ("get_workflow_run", Some(RunView)),
    ("get_workflow_stats", Some(RunView)),
    ("load_run_results", Some(RunView)),
    ("rerun_workflow_run", Some(WorkflowRun)),
    ("run_workflow_from_editor", Some(WorkflowRun)),
    ("run_workflow_draft", Some(WorkflowRun)),
    ("save_workflow_run", Some(WorkflowRun)),
    ("set_finding_status", Some(WorkflowRun)),
    ("list_workflows", Some(WorkflowView)),
    ("get_workflow_graph", Some(WorkflowView)),
    ("list_workflow_versions", Some(WorkflowView)),
    ("get_workflow_catalog", Some(WorkflowView)),
    ("check_workflow", Some(WorkflowView)),
    ("get_version_draft", Some(WorkflowView)),
    ("list_source_schemas", Some(WorkflowView)),
    ("list_reconcile_sets", Some(WorkflowView)),
    ("list_criteria_sets", Some(WorkflowView)),
    ("list_operators", Some(WorkflowView)),
    ("inspect_workbook_columns", Some(WorkflowView)),
    ("read_source_rows", Some(WorkflowView)),
    ("preview_source_table", Some(WorkflowView)),
    ("preview_reconcile", Some(WorkflowView)),
    ("preview_criteria", Some(WorkflowView)),
    ("reconcile_table_columns", Some(WorkflowView)),
    ("save_workflow_draft", Some(WorkflowEdit)),
    ("overwrite_workflow_version", Some(WorkflowEdit)),
    ("create_workflow_version", Some(WorkflowEdit)),
    ("save_version_draft", Some(WorkflowEdit)),
    ("discard_version_draft", Some(WorkflowEdit)),
    ("create_workflow", Some(WorkflowEdit)),
    ("rename_workflow", Some(WorkflowEdit)),
    ("archive_workflow", Some(WorkflowEdit)),
    ("restore_workflow", Some(WorkflowEdit)),
    ("save_source_schema", Some(WorkflowEdit)),
    ("save_reconcile_set", Some(ConfigReconcileEdit)),
    ("save_criteria_set", Some(ConfigCriteriaEdit)),
];

impl From<LicensingError> for CommandError {
    fn from(error: LicensingError) -> Self {
        let message = match &error {
            LicensingError::LicenseRequired => {
                "Cần đăng nhập để sử dụng chức năng này.".to_string()
            }
            LicensingError::PermissionDenied(_) => {
                "Tài khoản hiện tại không có quyền thực hiện thao tác này.".to_string()
            }
            other => other.to_string(),
        };
        Self {
            code: error.code(),
            message,
        }
    }
}

/// Checks the signed-in session holds `perm`.
///
/// # Errors
///
/// `LICENSE_REQUIRED` without a session, `PERMISSION_DENIED` without the permission.
pub fn require(state: &AppState, perm: Perm) -> Result<(), CommandError> {
    let session = state.session.lock().map_err(|_| CommandError::busy())?;
    licensing::require(session.as_ref(), perm).map_err(CommandError::from)
}

/// The signed-in account id, recorded as the actor of writes.
///
/// # Errors
///
/// `LICENSE_REQUIRED` without a session.
pub fn actor(state: &AppState) -> Result<String, CommandError> {
    let session = state.session.lock().map_err(|_| CommandError::busy())?;
    session
        .as_ref()
        .map(|s| s.account_id.clone())
        .ok_or_else(|| CommandError::from(LicensingError::LicenseRequired))
}

/// Session at app start from the stored ticket. The clock watermark is
/// observed first; a rolled-back clock forces read-only. No ticket, or a
/// ticket that fails verification, gives `None` (sign-in screen).
#[must_use]
pub fn startup_session(conn: &Connection, machine_now: DateTime<Utc>) -> Option<Session> {
    let reading = match license_store::observe_clock(conn, machine_now) {
        Ok(reading) => reading,
        Err(error) => {
            log::error!("license clock unreadable: {error}");
            return None;
        }
    };
    let stored = match license_store::load_ticket(conn) {
        Ok(Some(stored)) => stored,
        Ok(None) => return None,
        Err(error) => {
            log::error!("stored ticket unreadable: {error}");
            return None;
        }
    };
    match licensing::session_from_ticket(&stored.ticket, reading.now, stored.blocked) {
        Ok(session) if reading.rolled_back => Some(licensing::force_read_only(
            session,
            ReadOnlyReason::ClockRollback,
        )),
        Ok(session) => Some(session),
        Err(error) => {
            log::warn!("stored ticket rejected: code={}", error.code());
            None
        }
    }
}

#[cfg(test)]
mod tests {
    use std::collections::BTreeSet;

    use licensing::Mode;

    use super::*;
    use crate::db::Database;

    fn session(perms: &[Perm]) -> Session {
        Session {
            account_id: "acc-1".into(),
            display_name: "An".into(),
            perms: perms.iter().copied().collect(),
            expires_at: Utc::now(),
            mode: Mode::Full,
        }
    }

    fn state(session: Option<Session>) -> (tempfile::TempDir, AppState) {
        let dir = tempfile::tempdir().unwrap();
        let db = Database::open(dir.path().join("a.sqlite")).unwrap();
        (dir, AppState::new(db, session))
    }

    #[test]
    fn every_registered_command_has_exactly_one_permission_row() {
        let source = include_str!("lib.rs");
        let start = source.find("generate_handler![").expect("handler list") + 18;
        let end = start + source[start..].find(']').expect("list end");
        let registered: Vec<&str> = source[start..end]
            .lines()
            .map(|l| l.split("//").next().unwrap_or(""))
            .flat_map(|l| l.split(','))
            .map(str::trim)
            .filter(|s| !s.is_empty())
            .map(|s| s.rsplit("::").next().unwrap())
            .collect();
        assert!(registered.len() > 30, "parsed {registered:?}");
        for name in &registered {
            let rows = COMMAND_PERMS.iter().filter(|(n, _)| n == name).count();
            assert_eq!(
                rows, 1,
                "command {name} needs exactly one COMMAND_PERMS row"
            );
        }
        let table: BTreeSet<&str> = COMMAND_PERMS.iter().map(|(n, _)| *n).collect();
        assert_eq!(table.len(), COMMAND_PERMS.len(), "duplicate rows");
        assert_eq!(table.len(), registered.len(), "table has unregistered rows");
    }

    #[test]
    fn no_session_is_license_required() {
        let (_d, s) = state(None);
        assert_eq!(require(&s, RunView).unwrap_err().code, "LICENSE_REQUIRED");
        assert_eq!(actor(&s).unwrap_err().code, "LICENSE_REQUIRED");
    }

    #[test]
    fn missing_permission_is_denied_and_present_one_passes() {
        let (_d, s) = state(Some(session(&[RunView])));
        assert!(require(&s, RunView).is_ok());
        assert_eq!(
            require(&s, WorkflowRun).unwrap_err().code,
            "PERMISSION_DENIED"
        );
        assert_eq!(actor(&s).unwrap(), "acc-1");
    }

    #[test]
    fn no_stored_ticket_means_no_session() {
        let dir = tempfile::tempdir().unwrap();
        let db = Database::open(dir.path().join("a.sqlite")).unwrap();
        assert!(startup_session(&db.conn, Utc::now()).is_none());
    }
}
