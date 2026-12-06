//! APP-010 finding detail, APP-011/012 review status and notes, APP-014 run
//! history, AC-DG-001 SALE keywords — all through the ledger.

mod common;

use std::path::Path;

use audit_core::repository::{
    KeywordSaveError, ReviewError, ReviewStatus, active_keywords, finding_detail, keyword_history,
    list_runs, load_run, run_audit, save_keywords, set_finding_status,
};
use common::{DetailLine, ReportRow, database, detail_workbook, report_workbook};
use import_engine::persist::{import_daily_summary, import_invoice_detail};

const DAY: &str = "2026-12-03";

fn line<'a>(
    code: &'a str,
    product: &'a str,
    unit_discount: f64,
    invoice_discount: f64,
) -> DetailLine<'a> {
    DetailLine {
        code,
        product,
        unit_price: 100_000.0,
        unit_discount,
        discount_percent: if unit_discount == 0.0 { 0.0 } else { 5.0 },
        quantity: 1.0,
        invoice_discount,
    }
}

/// HD2 has a SALE line with a discount (DG06, detail row 3); HD3 also has
/// a "XẢ KHO" line with a discount (only found once that keyword is added);
/// HD6 is paid 90 000 in the report and 100 000 in the detail (BC05).
fn import_day(dir: &Path, conn: &mut rusqlite::Connection) -> Vec<i64> {
    let detail = detail_workbook(
        dir,
        "HOA DON NGAY 3.12.26.xlsx",
        &[
            line("HD2", "Kem dưỡng SALE", 5_000.0, 0.0),
            line("HD2", "Sữa rửa mặt", 0.0, 0.0),
            line("HD3", "Áo thun xả kho", 5_000.0, 0.0),
            line("HD6", "Kẹo", 0.0, 0.0),
        ],
    );
    let (report, rows) = report_workbook(
        dir,
        "BAO CAO CUOI NGAY 3.12.26.xlsx",
        &[
            ReportRow {
                code: "HD2",
                gross: 195_000.0,
                discount: 0.0,
                paid: 195_000.0,
            },
            ReportRow {
                code: "HD3",
                gross: 95_000.0,
                discount: 0.0,
                paid: 95_000.0,
            },
            ReportRow {
                code: "HD6",
                gross: 100_000.0,
                discount: 0.0,
                paid: 90_000.0,
            },
        ],
    );
    import_invoice_detail(conn, &detail).unwrap();
    import_daily_summary(conn, &report).unwrap();
    rows
}

// ---------------------------------------------------------------------------
// SALE keywords
// ---------------------------------------------------------------------------

#[test]
fn a_new_keyword_version_is_used_by_later_runs_only() {
    let dir = tempfile::tempdir().unwrap();
    let mut conn = database();
    import_day(dir.path(), &mut conn);

    let first = run_audit(&mut conn, DAY).unwrap();
    assert_eq!(first.keyword_set_version, Some(1));
    let dg06 = |run: &audit_core::repository::AuditRun| {
        run.findings
            .iter()
            .filter(|f| f.rule_code == "DG06")
            .map(|f| f.invoice_code.clone().unwrap())
            .collect::<Vec<_>>()
    };
    assert_eq!(dg06(&first), vec!["HD2"]);

    let saved = save_keywords(
        &conn,
        &["SALE".to_string(), "xả kho".to_string()],
        Some("Thêm hàng xả kho"),
    )
    .unwrap();
    assert_eq!(
        (saved.version, saved.keywords.clone()),
        (2, vec!["SALE".to_string(), "XẢ KHO".to_string()])
    );
    assert_eq!(active_keywords(&conn).unwrap().version, 2);

    let second = run_audit(&mut conn, DAY).unwrap();
    assert_eq!(second.keyword_set_version, Some(2));
    assert_eq!(dg06(&second), vec!["HD2", "HD3"]);

    // The earlier run keeps its own version and findings.
    let reloaded = load_run(&conn, &first.id).unwrap();
    assert_eq!(reloaded.keyword_set_version, Some(1));
    assert_eq!(dg06(&reloaded), vec!["HD2"]);
}

#[test]
fn keyword_history_keeps_every_version_and_rejects_bad_or_unchanged_lists() {
    let conn = database();
    assert!(matches!(
        save_keywords(&conn, &["SALE".to_string()], None).unwrap_err(),
        KeywordSaveError::Unchanged
    ));
    assert_eq!(
        save_keywords(&conn, &["SALE*".to_string()], None)
            .unwrap_err()
            .code(),
        "KEYWORD_INVALID_CHARACTER"
    );

    save_keywords(&conn, &["SALE".to_string(), "KM".to_string()], None).unwrap();
    // Restoring an older list is saving it again as a new version.
    save_keywords(&conn, &["SALE".to_string()], Some("Quay về bản 1")).unwrap();

    let history = keyword_history(&conn).unwrap();
    let versions: Vec<(i64, Vec<String>)> = history
        .iter()
        .map(|v| (v.version, v.keywords.clone()))
        .collect();
    assert_eq!(
        versions,
        vec![
            (3, vec!["SALE".to_string()]),
            (2, vec!["SALE".to_string(), "KM".to_string()]),
            (1, vec!["SALE".to_string()]),
        ]
    );
    assert_eq!(history[0].note.as_deref(), Some("Quay về bản 1"));
}

// ---------------------------------------------------------------------------
// Run history (APP-014)
// ---------------------------------------------------------------------------

#[test]
fn past_runs_are_listed_and_reopened_without_running_again() {
    let dir = tempfile::tempdir().unwrap();
    let mut conn = database();
    import_day(dir.path(), &mut conn);

    let first = run_audit(&mut conn, DAY).unwrap();
    let second = run_audit(&mut conn, DAY).unwrap();

    let runs = list_runs(&conn, DAY).unwrap();
    let ids: Vec<&str> = runs.iter().map(|r| r.id.as_str()).collect();
    assert_eq!(
        ids,
        vec![second.id.as_str(), first.id.as_str()],
        "newest first"
    );
    assert_eq!(runs[0].error_count, 2, "DG06 + BC05");
    assert_eq!(runs[0].open_count, 2);
    assert_eq!(
        runs[0].invoice_file.as_deref(),
        Some("HOA DON NGAY 3.12.26.xlsx")
    );
    assert_eq!(
        runs[0].daily_file.as_deref(),
        Some("BAO CAO CUOI NGAY 3.12.26.xlsx")
    );

    let reopened = load_run(&conn, &first.id).unwrap();
    assert_eq!(reopened.findings.len(), first.findings.len());
    for (stored, original) in reopened.findings.iter().zip(&first.findings) {
        assert_eq!(stored.id, original.id);
        assert_eq!(stored.status, ReviewStatus::Open);
        assert_eq!(
            stored.finding, original.finding,
            "a stored finding reads back unchanged"
        );
    }
    assert_eq!(
        list_runs(&conn, "2026-12-04").unwrap(),
        [] as [audit_core::repository::RunSummary; 0]
    );
}

// ---------------------------------------------------------------------------
// Review status and notes (APP-011, APP-012)
// ---------------------------------------------------------------------------

#[test]
fn a_finding_moves_through_review_with_notes_and_history() {
    let dir = tempfile::tempdir().unwrap();
    let mut conn = database();
    import_day(dir.path(), &mut conn);
    let run = run_audit(&mut conn, DAY).unwrap();
    let id = run
        .findings
        .iter()
        .find(|f| f.rule_code == "DG06")
        .unwrap()
        .id
        .clone();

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

    // A new run starts fresh and leaves the reviewed finding untouched.
    let rerun = run_audit(&mut conn, DAY).unwrap();
    assert!(
        rerun
            .findings
            .iter()
            .all(|f| f.status == ReviewStatus::Open)
    );
    assert_eq!(
        finding_detail(&conn, &id).unwrap().finding.status,
        ReviewStatus::Resolved
    );
}

#[test]
fn ignoring_a_finding_also_needs_a_reason() {
    let dir = tempfile::tempdir().unwrap();
    let mut conn = database();
    import_day(dir.path(), &mut conn);
    let run = run_audit(&mut conn, DAY).unwrap();
    let id = run.findings[0].id.clone();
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

// ---------------------------------------------------------------------------
// Finding detail (APP-010)
// ---------------------------------------------------------------------------

#[test]
fn the_detail_shows_the_whole_bill_and_the_report_rows() {
    let dir = tempfile::tempdir().unwrap();
    let mut conn = database();
    let report_rows = import_day(dir.path(), &mut conn);
    let run = run_audit(&mut conn, DAY).unwrap();

    let sale = run.findings.iter().find(|f| f.rule_code == "DG06").unwrap();
    let detail = finding_detail(&conn, &sale.id).unwrap();
    assert_eq!(detail.run.id, run.id);
    assert_eq!(detail.run.policy_version.as_deref(), Some("CR-001/1"));
    let bill = detail.bill.expect("the bill of HD2");
    assert_eq!(bill.code, "HD2");
    let lines: Vec<(i64, &str, Option<i64>)> = bill
        .lines
        .iter()
        .map(|l| (l.source_row, l.product_name.as_str(), l.unit_discount))
        .collect();
    assert_eq!(
        lines,
        vec![
            (2, "Kem dưỡng SALE", Some(5_000)),
            (3, "Sữa rửa mặt", Some(0))
        ]
    );
    assert_eq!(
        detail.finding.detail_rows,
        vec![2],
        "the flagged line among the bill's lines"
    );

    let paid = run.findings.iter().find(|f| f.rule_code == "BC05").unwrap();
    let detail = finding_detail(&conn, &paid.id).unwrap();
    assert_eq!(detail.bill.unwrap().paid, Some(100_000));
    let report: Vec<(i64, Option<i64>)> = detail
        .daily_rows
        .iter()
        .map(|r| (r.source_row, r.paid))
        .collect();
    assert_eq!(report, vec![(report_rows[2], Some(90_000))]);
}
