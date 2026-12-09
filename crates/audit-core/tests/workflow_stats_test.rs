//! WF-160 (CR-015 §5.4) — the usage figures of one workflow: runs by status,
//! average duration and the latest run.

mod common;

use audit_core::workflow_store::{WorkflowStoreError, run_stats};
use common::{database, user_workflow};
use rusqlite::{Connection, params};

/// Logs a run with fixed times (runs are append-only, so the test inserts).
fn log_run(conn: &Connection, key: &str, id: &str, status: &str, started: &str, completed: &str) {
    conn.execute(
        "INSERT INTO workflow_run (id, workflow_id, version, business_date, trigger, status,
                                   started_at, completed_at)
         SELECT ?2, id, 1, '2026-12-03', 'manual', ?3, ?4, ?5 FROM workflow WHERE key = ?1",
        params![key, id, status, started, completed],
    )
    .unwrap();
}

#[test]
fn a_workflow_never_run_has_zero_runs_and_no_average() {
    let mut conn = database();
    let key = user_workflow(&mut conn);
    let stats = run_stats(&conn, &key).unwrap();
    assert_eq!(
        (stats.total, stats.completed, stats.partial, stats.failed),
        (0, 0, 0, 0)
    );
    assert_eq!(stats.average_duration_ms, None);
    assert_eq!(stats.last_run, None);
}

#[test]
fn runs_are_counted_by_status_with_their_average_duration_and_latest_run() {
    let mut conn = database();
    let key = user_workflow(&mut conn);
    log_run(
        &conn,
        &key,
        "r1",
        "COMPLETED",
        "2026-12-09T10:00:00.000+07:00",
        "2026-12-09T10:00:01.000+07:00",
    );
    log_run(
        &conn,
        &key,
        "r2",
        "FAILED",
        "2026-12-09T11:00:00.000+07:00",
        "2026-12-09T11:00:03.000+07:00",
    );
    log_run(
        &conn,
        &key,
        "r3",
        "PARTIAL",
        "2026-12-09T12:00:00.000+07:00",
        "2026-12-09T12:00:00.500+07:00",
    );

    let stats = run_stats(&conn, &key).unwrap();
    assert_eq!(
        (stats.total, stats.completed, stats.partial, stats.failed),
        (3, 1, 1, 1)
    );
    // (1000 + 3000 + 500) / 3 = 1500 ms.
    assert_eq!(stats.average_duration_ms, Some(1500));
    assert_eq!(stats.last_run.map(|run| run.id), Some("r3".to_owned()));
}

#[test]
fn a_time_that_does_not_parse_is_left_out_of_the_average_not_read_as_zero() {
    let mut conn = database();
    let key = user_workflow(&mut conn);
    log_run(
        &conn,
        &key,
        "r1",
        "COMPLETED",
        "2026-12-09T10:00:00.000+07:00",
        "2026-12-09T10:00:02.000+07:00",
    );
    log_run(
        &conn,
        &key,
        "r2",
        "COMPLETED",
        "không rõ",
        "2026-12-09T10:00:02.000+07:00",
    );

    let stats = run_stats(&conn, &key).unwrap();
    assert_eq!(stats.total, 2);
    assert_eq!(stats.average_duration_ms, Some(2000));
}

#[test]
fn an_unknown_workflow_is_refused() {
    let conn = database();
    assert!(matches!(
        run_stats(&conn, "khong-co"),
        Err(WorkflowStoreError::NotFound)
    ));
}
