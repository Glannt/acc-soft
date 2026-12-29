//! Permission gate for every Tauri command (CR-020 §3.4, LIC-005).
//!
//! The session lives in [`AppState`]; each command calls [`require`] before it
//! does any work. The UI may hide buttons, but this is the deciding layer.

use audit_infrastructure::license_store;
use chrono::{DateTime, Duration, Utc};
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
#[cfg_attr(not(test), allow(dead_code))] // read by the table-coverage test
pub const COMMAND_PERMS: &[(&str, Option<Perm>)] = &[
    ("app_status", None),
    ("license_status", None),
    ("license_refresh", None),
    ("load_audit_run", Some(RunView)),
    ("get_finding_detail", Some(RunView)),
    ("list_workflow_runs", Some(RunView)),
    ("get_workflow_run", Some(RunView)),
    ("get_workflow_stats", Some(RunView)),
    ("load_run_results", Some(RunView)),
    ("load_run_records", Some(RunView)),
    ("rerun_workflow_run", Some(WorkflowRun)),
    ("scan_run_folder", Some(WorkflowRun)),
    ("read_run_files", Some(WorkflowRun)),
    ("close_run_files", Some(WorkflowRun)),
    ("run_workflow_from_editor", Some(WorkflowRun)),
    ("run_workflow_draft", Some(WorkflowRun)),
    ("save_workflow_run", Some(WorkflowRun)),
    ("set_finding_status", Some(WorkflowRun)),
    ("list_workflows", Some(WorkflowView)),
    ("get_workflow_graph", Some(WorkflowView)),
    ("list_workflow_versions", Some(WorkflowView)),
    ("get_workflow_catalog", Some(WorkflowView)),
    ("open_step_guide", Some(WorkflowView)),
    ("check_workflow", Some(WorkflowView)),
    ("get_version_draft", Some(WorkflowView)),
    ("list_source_schemas", Some(WorkflowView)),
    ("list_reconcile_sets", Some(WorkflowView)),
    ("list_criteria_sets", Some(WorkflowView)),
    ("list_criteria_library", Some(WorkflowView)),
    ("criterion_usage", Some(WorkflowView)),
    ("list_classifications", Some(WorkflowView)),
    ("save_classification", Some(ConfigCriteriaEdit)),
    ("preview_classification", Some(WorkflowView)),
    ("list_operators", Some(WorkflowView)),
    ("report_table_catalog", Some(WorkflowView)),
    ("inspect_workbook_columns", Some(WorkflowView)),
    ("read_source_rows", Some(WorkflowView)),
    ("read_card_lines", Some(WorkflowView)),
    ("preview_link", Some(WorkflowView)),
    ("preview_source_table", Some(WorkflowView)),
    ("preview_reconcile", Some(WorkflowView)),
    ("preview_criteria", Some(WorkflowView)),
    ("reconcile_table_columns", Some(WorkflowView)),
    ("overwrite_workflow_version", Some(WorkflowEdit)),
    ("save_version_draft", Some(WorkflowEdit)),
    ("discard_version_draft", Some(WorkflowEdit)),
    ("create_workflow", Some(WorkflowEdit)),
    ("rename_workflow", Some(WorkflowEdit)),
    ("archive_workflow", Some(WorkflowEdit)),
    ("restore_workflow", Some(WorkflowEdit)),
    ("save_source_schema", Some(WorkflowEdit)),
    // CR-040: the server also asks for `workflow.run` or `workflow.edit`.
    ("sharing_settings", Some(WorkflowView)),
    ("prepare_workflow_copy", Some(WorkflowEdit)),
    ("find_recipient", Some(WorkflowEdit)),
    ("send_workflow_copy", Some(WorkflowEdit)),
    // CR-040 §4.2: receiving only adds a workflow, so running is enough. CR-045:
    // writing over one also needs `workflow.edit`, or to have made it.
    ("list_received_workflows", Some(WorkflowRun)),
    ("receive_workflow", Some(WorkflowRun)),
    ("dismiss_received_workflow", Some(WorkflowRun)),
    ("save_reconcile_set", Some(ConfigReconcileEdit)),
    ("save_criteria_set", Some(ConfigCriteriaEdit)),
    ("save_library_criterion", Some(ConfigCriteriaEdit)),
    ("archive_library_criterion", Some(ConfigCriteriaEdit)),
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

/// How far the machine clock may sit behind the largest time seen before the
/// session is treated as a clock rollback (same tolerance as the stored watermark).
const ROLLBACK_TOLERANCE: Duration = Duration::minutes(5);

fn unavailable() -> CommandError {
    CommandError {
        code: "LICENSE_STATE_UNAVAILABLE",
        message: "Không đọc được trạng thái giấy phép. Vui lòng khởi động lại ứng dụng."
            .to_string(),
    }
}

/// Checks the signed-in session holds `perm` and returns its account id (the
/// actor of any write the command makes).
///
/// Time used is `max(machine clock, in-memory watermark)`. A session past its
/// expiry is downgraded to read-only before the check, and a machine clock more
/// than 5 minutes behind the watermark downgrades it for a rollback; both are
/// sticky until the next sign-in replaces the session. The watermark is kept in
/// memory only; it is persisted by `observe_clock` at startup (and by sign-in
/// in Task 4), not on every command.
///
/// # Errors
///
/// `LICENSE_REQUIRED` without a session, `PERMISSION_DENIED` without the
/// permission, `LICENSE_STATE_UNAVAILABLE` if the session state is poisoned.
pub fn require(state: &AppState, perm: Perm) -> Result<String, CommandError> {
    require_at(state, perm, Utc::now())
}

/// CR-042 §2: as [`require`], but `workflow.run` is enough for what the
/// account made itself, as `owns` answers. Read-only sessions stay refused.
///
/// # Errors
///
/// As [`require`].
pub fn require_or_owner(
    state: &AppState,
    perm: Perm,
    owns: impl FnOnce(&Connection, &str) -> rusqlite::Result<bool>,
) -> Result<String, CommandError> {
    let denied = match require(state, perm) {
        Err(error) if error.code == "PERMISSION_DENIED" => error,
        other => return other,
    };
    let Ok(actor) = require(state, WorkflowRun) else {
        return Err(denied);
    };
    let database = state.database.lock().map_err(|_| unavailable())?;
    let owned = owns(&database.conn, &actor)
        .map_err(|error| CommandError::database("Không đọc được người tạo", &error))?;
    if owned { Ok(actor) } else { Err(denied) }
}

fn require_at(
    state: &AppState,
    perm: Perm,
    machine_now: DateTime<Utc>,
) -> Result<String, CommandError> {
    let (session, watermark) = settled_session(state, machine_now)?;
    persist_if_stale(state, watermark);
    licensing::require(session.as_ref(), perm)?;
    session
        .map(|s| s.account_id)
        .ok_or_else(|| CommandError::from(LicensingError::LicenseRequired))
}

/// The session after the clock checks of [`require`] (expiry, rollback),
/// without checking any permission. Used to report status to the UI.
pub fn current_session(state: &AppState) -> Result<Option<Session>, CommandError> {
    settled_session(state, Utc::now()).map(|(session, _)| session)
}

fn settled_session(
    state: &AppState,
    machine_now: DateTime<Utc>,
) -> Result<(Option<Session>, DateTime<Utc>), CommandError> {
    let mut session = state.session.lock().map_err(|_| unavailable())?;
    let mut watermark = state.watermark.lock().map_err(|_| unavailable())?;
    let rolled_back = machine_now < *watermark - ROLLBACK_TOLERANCE;
    *watermark = (*watermark).max(machine_now);
    if let Some(current) = session.as_mut() {
        if rolled_back {
            *current = licensing::force_read_only(current.clone(), ReadOnlyReason::ClockRollback);
        }
        if *watermark >= current.expires_at {
            *current = licensing::force_read_only(current.clone(), ReadOnlyReason::Expired);
        }
    }
    Ok((session.clone(), *watermark))
}

/// The in-memory watermark may run ahead of `license_clock` while the app is
/// open; without this a clock wound back between launches would go unseen.
const PERSIST_EVERY: Duration = Duration::seconds(60);

/// Writes the in-memory watermark to `license_clock` (the store never lowers
/// it on this path) and remembers what was written.
pub fn persist_now(state: &AppState) {
    let Ok(wm) = state.watermark.lock().map(|w| *w) else {
        return;
    };
    let Ok(db) = state.database.lock() else {
        return;
    };
    mark_persisted(state, &db.conn, wm);
}

fn mark_persisted(state: &AppState, conn: &Connection, wm: DateTime<Utc>) {
    match license_store::observe_clock(conn, wm) {
        Ok(_) => {
            if let Ok(mut persisted) = state.persisted.lock() {
                *persisted = wm;
            }
        }
        Err(error) => log::error!("license clock not saved: {error}"),
    }
}

/// Called by `require` with no lock held. `try_lock` on the database: a busy
/// connection just defers the write to the next command.
fn persist_if_stale(state: &AppState, wm: DateTime<Utc>) {
    let stale = state
        .persisted
        .lock()
        .is_ok_and(|p| wm - *p > PERSIST_EVERY);
    if stale && let Ok(db) = state.database.try_lock() {
        mark_persisted(state, &db.conn, wm);
    }
}

/// Session at app start from the stored ticket. The clock watermark is
/// observed first; a rolled-back clock forces read-only. No ticket, or a
/// ticket that fails verification, gives `None` (sign-in screen).
#[must_use]
pub fn startup_session(
    conn: &Connection,
    machine_now: DateTime<Utc>,
) -> (Option<Session>, DateTime<Utc>) {
    let reading = match license_store::observe_clock(conn, machine_now) {
        Ok(reading) => reading,
        Err(error) => {
            log::error!("license clock unreadable: {error}");
            return (None, machine_now);
        }
    };
    let session = match license_store::load_ticket(conn) {
        Ok(Some(stored)) => {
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
        Ok(None) => None,
        Err(error) => {
            log::error!("stored ticket unreadable: {error}");
            None
        }
    };
    (session, reading.now)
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
            expires_at: Utc::now() + Duration::days(7),
            mode: Mode::Full,
        }
    }

    const HANDLER_MACRO: &str = concat!("generate_handler", "![");

    fn state(session: Option<Session>) -> (tempfile::TempDir, AppState) {
        let dir = tempfile::tempdir().unwrap();
        let db = Database::open(dir.path().join("a.sqlite")).unwrap();
        (dir, AppState::new(db, session))
    }

    #[test]
    fn every_registered_command_has_exactly_one_permission_row() {
        let source = include_str!("lib.rs");
        let start = source.find(HANDLER_MACRO).expect("handler list") + HANDLER_MACRO.len();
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
    fn the_handler_list_exists_once_in_the_sources() {
        let dir = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("src");
        let total: usize = std::fs::read_dir(dir)
            .unwrap()
            .map(|e| e.unwrap().path())
            .filter(|p| p.extension().is_some_and(|x| x == "rs"))
            .map(|p| {
                std::fs::read_to_string(p)
                    .unwrap()
                    .matches(HANDLER_MACRO)
                    .count()
            })
            .sum();
        assert_eq!(total, 1, "commands must be registered in one list only");
    }

    /// The table is only trustworthy if each command body really calls the gate
    /// for the permission in its row (and `None` rows never call it).
    #[test]
    fn every_command_body_calls_the_gate_for_its_row_permission() {
        let sources = [
            include_str!("license_client.rs"),
            include_str!("commands.rs"),
            include_str!("workflows.rs"),
            include_str!("definitions.rs"),
            include_str!("transfers.rs"),
            include_str!("run_files.rs"),
        ];
        let marker = concat!("#[tauri::", "command]");
        let mut seen = BTreeSet::new();
        for source in sources {
            for chunk in source.split(marker).skip(1) {
                let chunk = chunk.replace("pub async fn ", "pub fn ");
                let after = chunk.split("pub fn ").nth(1).expect("command fn");
                let name = after.split(['(', '<']).next().unwrap().trim();
                let (_, expected) = COMMAND_PERMS
                    .iter()
                    .find(|(n, _)| *n == name)
                    .unwrap_or_else(|| panic!("command {name} has no COMMAND_PERMS row"));
                // The chunk may run on into plain helper fns, which hold no gate calls.
                let owner = chunk.contains("license_gate::require_or_owner(");
                let calls = chunk.matches("license_gate::require(").count()
                    + chunk.matches("license_gate::require_or_owner(").count();
                // CR-042 §5: writing workbooks needs the export permission as well.
                let export = usize::from(name == "run_workflow_from_editor");
                assert_eq!(
                    chunk.matches("licensing::Perm::RunExport)").count(),
                    export + usize::from(*expected == Some(Perm::RunExport)),
                    "{name}: export permission"
                );
                // CR-045: writing over another's workflow needs the edit permission as well.
                let replace = usize::from(name == "receive_workflow");
                assert_eq!(
                    chunk.matches("licensing::Perm::WorkflowEdit)").count(),
                    replace + usize::from(*expected == Some(Perm::WorkflowEdit) && !owner),
                    "{name}: edit permission"
                );
                let calls = calls - export - replace;
                match expected {
                    Some(perm) => {
                        assert_eq!(calls, 1, "{name} must call the gate exactly once");
                        let wanted = format!("licensing::Perm::{perm:?}");
                        assert!(
                            chunk.contains(&format!("{wanted})"))
                                || chunk.contains(&format!("{wanted},")),
                            "{name} must require {perm:?}"
                        );
                    }
                    None => assert_eq!(calls, 0, "{name} must not call the gate"),
                }
                seen.insert(name.to_string());
            }
        }
        let table: BTreeSet<&str> = COMMAND_PERMS.iter().map(|(n, _)| *n).collect();
        let seen: BTreeSet<&str> = seen.iter().map(String::as_str).collect();
        assert_eq!(seen, table, "scanned commands differ from the table");
    }

    #[test]
    fn no_session_is_license_required() {
        let (_d, s) = state(None);
        assert_eq!(require(&s, RunView).unwrap_err().code, "LICENSE_REQUIRED");
    }

    #[test]
    fn missing_permission_is_denied_and_present_one_passes() {
        let (_d, s) = state(Some(session(&[RunView])));
        assert_eq!(require(&s, RunView).unwrap(), "acc-1");
        assert_eq!(
            require(&s, WorkflowRun).unwrap_err().code,
            "PERMISSION_DENIED"
        );
    }

    #[test]
    fn workflow_run_is_enough_only_for_what_the_account_made() {
        let (_d, s) = state(Some(session(&[WorkflowRun])));
        let gate = |owned: bool| require_or_owner(&s, WorkflowEdit, move |_, _| Ok(owned));
        assert_eq!(gate(true).unwrap(), "acc-1");
        assert_eq!(gate(false).unwrap_err().code, "PERMISSION_DENIED");
        // Without workflow.run, and once read-only, making it is not enough.
        let (_d, viewer) = state(Some(session(&[RunView])));
        assert!(require_or_owner(&viewer, WorkflowEdit, |_, _| Ok(true)).is_err());
        let blocked = licensing::force_read_only(session(&[WorkflowRun]), ReadOnlyReason::Blocked);
        let (_d, blocked) = state(Some(blocked));
        assert!(require_or_owner(&blocked, WorkflowEdit, |_, _| Ok(true)).is_err());
    }

    #[test]
    fn a_session_past_its_expiry_is_downgraded_to_read_only() {
        let mut full = session(&[RunView, WorkflowRun, Perm::LicenseView]);
        let now = Utc::now();
        full.expires_at = now + Duration::hours(1);
        let (_d, s) = state(Some(full));
        assert!(require_at(&s, WorkflowRun, now).is_ok());
        // Exactly at expiry is already expired; run.view survives, the rest goes.
        let at_expiry = now + Duration::hours(1);
        assert_eq!(
            require_at(&s, WorkflowRun, at_expiry).unwrap_err().code,
            "PERMISSION_DENIED"
        );
        assert!(require_at(&s, RunView, at_expiry).is_ok());
        let kept = s.session.lock().unwrap();
        assert_eq!(
            kept.as_ref().unwrap().mode,
            Mode::ReadOnly(ReadOnlyReason::Expired)
        );
    }

    #[test]
    fn winding_the_clock_back_downgrades_the_session() {
        let (_d, s) = state(Some(session(&[RunView, WorkflowRun])));
        let now = Utc::now();
        assert!(require_at(&s, WorkflowRun, now).is_ok());
        // Within tolerance: still full.
        assert!(require_at(&s, WorkflowRun, now - Duration::minutes(4)).is_ok());
        // Beyond tolerance: read-only, and it stays so when the clock recovers.
        assert_eq!(
            require_at(&s, WorkflowRun, now - Duration::minutes(6))
                .unwrap_err()
                .code,
            "PERMISSION_DENIED"
        );
        assert!(require_at(&s, WorkflowRun, now + Duration::minutes(1)).is_err());
        let kept = s.session.lock().unwrap();
        assert_eq!(
            kept.as_ref().unwrap().mode,
            Mode::ReadOnly(ReadOnlyReason::ClockRollback)
        );
    }

    #[test]
    fn a_rolled_back_clock_cannot_revive_an_expired_session() {
        let mut full = session(&[RunView, WorkflowRun]);
        let now = Utc::now();
        full.expires_at = now + Duration::hours(1);
        let (_d, s) = state(Some(full));
        s.seed_watermark(now + Duration::hours(2));
        // Machine clock says "before expiry", the watermark says "after".
        assert!(require_at(&s, WorkflowRun, now).is_err());
    }

    #[test]
    fn a_poisoned_session_lock_denies_with_its_own_code() {
        let (_d, s) = state(Some(session(&[RunView])));
        let _ = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
            let _guard = s.session.lock().unwrap();
            panic!("poison");
        }));
        assert_eq!(
            require(&s, RunView).unwrap_err().code,
            "LICENSE_STATE_UNAVAILABLE"
        );
    }

    #[test]
    fn no_stored_ticket_means_no_session() {
        let dir = tempfile::tempdir().unwrap();
        let db = Database::open(dir.path().join("a.sqlite")).unwrap();
        let (session, watermark) = startup_session(&db.conn, Utc::now());
        assert!(session.is_none());
        assert!(watermark <= Utc::now());
    }

    #[test]
    fn the_watermark_is_saved_while_running_so_a_restart_sees_a_rollback() {
        let (_d, s) = state(None);
        let start = Utc::now();
        let mut last = start;
        for step in 0..9 {
            last = start + Duration::seconds(90 * step);
            let _ = require_at(&s, RunView, last);
        }
        // "Restart" with the machine clock wound back to the launch time.
        let db = s.database.lock().unwrap();
        let reading = license_store::observe_clock(&db.conn, start).unwrap();
        assert!(reading.rolled_back);
        assert!(
            reading.now >= last - Duration::milliseconds(1),
            "persisted {:?} < last command {last:?}",
            reading.now
        );
        let (_, effective) = startup_session(&db.conn, start);
        assert!(effective >= last - Duration::milliseconds(1));
    }

    #[test]
    fn persisting_never_lowers_the_stored_clock() {
        let (_d, s) = state(None);
        let now = Utc::now();
        let _ = require_at(&s, RunView, now + Duration::hours(1));
        s.watermark.lock().map(|mut w| *w = now).unwrap();
        persist_now(&s);
        let db = s.database.lock().unwrap();
        let stored = license_store::observe_clock(&db.conn, now).unwrap().now;
        assert!(stored >= now + Duration::hours(1) - Duration::milliseconds(1));
    }
}
