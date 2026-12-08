//! APP-010 finding detail, APP-011/012 review status and notes, APP-014
//! reopening a stored run — all through the ledger.

mod common;

use audit_core::repository::{
    ReviewError, ReviewStatus, finding_detail, load_run, set_finding_status,
};
use common::database;

const DAY: &str = "2026-12-03";
const TS: &str = "2026-12-03T20:00:00.000+07:00";

/// A stored run with two open findings, as `output.store_run` writes it.
fn seed_run(conn: &rusqlite::Connection, run: &str) -> (String, String) {
    conn.execute(
        "INSERT INTO audit_run (id, status, started_at, completed_at, business_date, rule_policy_version)
         VALUES (?1, 'COMPLETED', ?2, ?2, ?3, 'CR-001')",
        [run, TS, DAY],
    )
    .unwrap();
    let ids = [format!("{run}-f1"), format!("{run}-f2")];
    for (id, severity) in ids.iter().zip(["ERROR", "INFO"]) {
        conn.execute(
            "INSERT INTO audit_finding (id, audit_run_id, rule_code, severity, status, title,
                                        message, evidence_json, created_at)
             VALUES (?1, ?2, 'USER', ?3, 'OPEN', 'Chênh lệch cần kiểm tra', 'm',
                     '{\"invoice_code\":\"HD2\",\"detail_rows\":[3]}', ?4)",
            [id.as_str(), run, severity, TS],
        )
        .unwrap();
    }
    let [first, second] = ids;
    (first, second)
}

#[test]
fn a_stored_run_is_reopened_without_running_again() {
    let conn = database();
    let (first, _) = seed_run(&conn, "r1");

    let run = load_run(&conn, "r1").unwrap();
    assert_eq!(run.business_date, DAY);
    assert_eq!(run.started_at, TS);
    assert_eq!(run.findings.len(), 2);
    assert_eq!(run.findings[0].id, first);
    assert_eq!(run.findings[0].status, ReviewStatus::Open);
    assert_eq!(run.findings[0].invoice_code.as_deref(), Some("HD2"));
    assert_eq!(run.findings[0].detail_rows, [3]);

    assert!(matches!(
        load_run(&conn, "missing").unwrap_err(),
        ReviewError::RunNotFound
    ));
}

#[test]
fn a_finding_moves_through_review_with_notes_and_history() {
    let mut conn = database();
    let (id, _) = seed_run(&conn, "r1");

    let reviewed = set_finding_status(&mut conn, &id, ReviewStatus::Reviewed, None).unwrap();
    assert_eq!(reviewed.status, ReviewStatus::Reviewed);

    let error = set_finding_status(&mut conn, &id, ReviewStatus::Resolved, Some("  ")).unwrap_err();
    assert!(matches!(error, ReviewError::NoteRequired), "{error:?}");
    assert_eq!(error.code(), "REVIEW_NOTE_REQUIRED");

    set_finding_status(
        &mut conn,
        &id,
        ReviewStatus::Resolved,
        Some("Đã bỏ giảm giá trên KiotViet"),
    )
    .unwrap();
    assert_eq!(
        set_finding_status(&mut conn, &id, ReviewStatus::Resolved, Some("lại"))
            .unwrap_err()
            .code(),
        "REVIEW_STATUS_UNCHANGED"
    );
    assert_eq!(
        set_finding_status(&mut conn, "missing", ReviewStatus::Reviewed, None)
            .unwrap_err()
            .code(),
        "FINDING_NOT_FOUND"
    );

    let detail = finding_detail(&conn, &id).unwrap();
    assert_eq!(detail.finding.status, ReviewStatus::Resolved);
    assert_eq!(detail.run.id, "r1");
    assert_eq!(detail.run.error_count, 1);
    assert_eq!(detail.run.info_count, 1);
    assert_eq!(detail.run.open_count, 0, "the only error is resolved");
    let history: Vec<(ReviewStatus, ReviewStatus, Option<String>)> = detail
        .events
        .iter()
        .map(|e| (e.from_status, e.to_status, e.note.clone()))
        .collect();
    assert_eq!(
        history,
        vec![
            (ReviewStatus::Open, ReviewStatus::Reviewed, None),
            (
                ReviewStatus::Reviewed,
                ReviewStatus::Resolved,
                Some("Đã bỏ giảm giá trên KiotViet".to_string())
            ),
        ]
    );

    // Another run starts fresh and leaves the reviewed finding untouched.
    let (other, _) = seed_run(&conn, "r2");
    assert_eq!(
        finding_detail(&conn, &other).unwrap().finding.status,
        ReviewStatus::Open
    );
    assert_eq!(
        finding_detail(&conn, &id).unwrap().finding.status,
        ReviewStatus::Resolved
    );
}

#[test]
fn ignoring_a_finding_also_needs_a_reason() {
    let mut conn = database();
    let (id, _) = seed_run(&conn, "r1");
    assert_eq!(
        set_finding_status(&mut conn, &id, ReviewStatus::Ignored, None)
            .unwrap_err()
            .code(),
        "REVIEW_NOTE_REQUIRED"
    );
    set_finding_status(
        &mut conn,
        &id,
        ReviewStatus::Ignored,
        Some("Khuyến mãi đặc biệt được duyệt"),
    )
    .unwrap();
    set_finding_status(&mut conn, &id, ReviewStatus::Open, None).unwrap();
}
