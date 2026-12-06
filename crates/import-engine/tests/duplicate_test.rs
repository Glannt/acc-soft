//! DATA-011 — repeated imports are detected by content hash and business key
//! (AGENTS.md §6) and duplicate-looking data is never dropped silently (§3).

mod common;

use std::path::Path;

use common::{Line, count, daily_workbook, database, invoice_workbook};
use import_engine::persist::{
    PersistError, import_daily_summary, import_invoice_detail, preflight_daily_summary,
    preflight_invoice_detail,
};
use import_engine::validation::{IssueCode, Severity, ValidationReport};

const DAY_3: &str = "HOA DON NGAY 3.12.26.xlsx";

fn lines<'a>(codes: &[&'a str]) -> Vec<Line<'a>> {
    codes
        .iter()
        .map(|code| Line {
            code,
            time: "2026-12-03 09:15:00",
            amount: 228_000.0,
        })
        .collect()
}

fn issues(
    report: &ValidationReport,
    code: IssueCode,
) -> Vec<&import_engine::validation::ValidationIssue> {
    report
        .issues
        .iter()
        .filter(|issue| issue.code == code)
        .collect()
}

fn refusal(error: PersistError) -> ValidationReport {
    match error {
        PersistError::Validation(report) => report,
        other => panic!("expected a validation refusal, got {other:?}"),
    }
}

#[test]
fn importing_the_same_invoice_file_twice_is_refused() {
    let dir = tempfile::tempdir().unwrap();
    let path = invoice_workbook(dir.path(), DAY_3, &lines(&["HD1", "HD2"]));
    let mut conn = database();
    import_invoice_detail(&mut conn, &path).unwrap();

    let report = refusal(import_invoice_detail(&mut conn, &path).unwrap_err());

    let duplicate = issues(&report, IssueCode::DuplicateFile);
    assert_eq!(duplicate.len(), 1, "{:#?}", report.issues);
    assert_eq!(duplicate[0].severity, Severity::Error);
    assert!(
        duplicate[0].message.contains(DAY_3),
        "{}",
        duplicate[0].message
    );
    // A refused duplicate is reported alone, without follow-on noise.
    assert_eq!(report.issues.len(), 1, "{:#?}", report.issues);

    assert_eq!(count(&conn, "import_batch"), 1);
    assert_eq!(count(&conn, "invoice"), 2);
}

#[test]
fn the_same_content_under_another_name_is_still_a_duplicate() {
    let dir = tempfile::tempdir().unwrap();
    let path = invoice_workbook(dir.path(), DAY_3, &lines(&["HD1"]));
    let copy = dir.path().join("HOA DON NGAY 3.12.26 (1).xlsx");
    std::fs::copy(&path, &copy).unwrap();

    let mut conn = database();
    import_invoice_detail(&mut conn, &path).unwrap();
    let report = preflight_invoice_detail(&conn, &copy).unwrap();

    assert_eq!(issues(&report, IssueCode::DuplicateFile).len(), 1);
    assert!(!report.is_importable());
}

#[test]
fn a_reused_name_with_new_content_is_a_warning_not_a_duplicate() {
    let first_dir = tempfile::tempdir().unwrap();
    let second_dir = tempfile::tempdir().unwrap();
    let first = invoice_workbook(first_dir.path(), DAY_3, &lines(&["HD1"]));
    let second = invoice_workbook(second_dir.path(), DAY_3, &lines(&["HD7"]));

    let mut conn = database();
    import_invoice_detail(&mut conn, &first).unwrap();
    let report = preflight_invoice_detail(&conn, &second).unwrap();

    assert_eq!(
        issues(&report, IssueCode::DuplicateFile),
        [] as [&import_engine::validation::ValidationIssue; 0]
    );
    let reused = issues(&report, IssueCode::FileNameReused);
    assert_eq!(reused.len(), 1, "{:#?}", report.issues);
    assert_eq!(reused[0].severity, Severity::Warning);
    assert!(report.is_importable(), "warnings must not block the import");
}

#[test]
fn a_second_file_for_an_already_imported_day_is_flagged() {
    let dir = tempfile::tempdir().unwrap();
    let morning = invoice_workbook(dir.path(), DAY_3, &lines(&["HD1"]));
    let evening = invoice_workbook(
        dir.path(),
        "HOA DON NGAY 3.12.26 chieu.xlsx",
        &lines(&["HD2"]),
    );

    let mut conn = database();
    import_invoice_detail(&mut conn, &morning).unwrap();
    let report = preflight_invoice_detail(&conn, &evening).unwrap();

    let period = issues(&report, IssueCode::PeriodAlreadyImported);
    assert_eq!(period.len(), 1, "{:#?}", report.issues);
    assert_eq!(period[0].severity, Severity::Warning);
    assert!(
        period[0].message.contains("03/12/2026"),
        "{}",
        period[0].message
    );
    assert!(period[0].message.contains(DAY_3), "{}", period[0].message);
    assert!(report.is_importable());
}

#[test]
fn another_day_or_the_other_file_type_is_not_a_period_overlap() {
    let dir = tempfile::tempdir().unwrap();
    let day_3 = invoice_workbook(dir.path(), DAY_3, &lines(&["HD1"]));
    let day_4 = invoice_workbook(
        dir.path(),
        "HOA DON NGAY 4.12.26.xlsx",
        &[Line {
            code: "HD9",
            time: "2026-12-04 08:00:00",
            amount: 100_000.0,
        }],
    );
    let daily = daily_workbook(
        dir.path(),
        "BAO CAO CUOI NGAY 3.12.26.xlsx",
        "03/12/2026",
        &["HD1"],
    );

    let mut conn = database();
    import_invoice_detail(&mut conn, &day_3).unwrap();

    let next_day = preflight_invoice_detail(&conn, &day_4).unwrap();
    assert!(next_day.issues.is_empty(), "{:#?}", next_day.issues);

    // The end-of-day report for the same day is the companion source, not a repeat.
    let companion = preflight_daily_summary(&conn, &daily).unwrap();
    assert!(companion.issues.is_empty(), "{:#?}", companion.issues);
}

#[test]
fn invoice_codes_already_in_the_ledger_are_listed_and_kept() {
    let dir = tempfile::tempdir().unwrap();
    let first = invoice_workbook(dir.path(), DAY_3, &lines(&["HD1", "HD2"]));
    let overlap = invoice_workbook(
        dir.path(),
        "HOA DON NGAY 3.12.26 bo sung.xlsx",
        &lines(&["HD3", "HD2", "HD1"]),
    );

    let mut conn = database();
    import_invoice_detail(&mut conn, &first).unwrap();
    let report = preflight_invoice_detail(&conn, &overlap).unwrap();

    let known = issues(&report, IssueCode::InvoiceCodeAlreadyImported);
    assert_eq!(known.len(), 1, "{:#?}", report.issues);
    let issue = known[0];
    assert_eq!(issue.severity, Severity::Warning);
    assert_eq!(
        issue.row,
        Some(3),
        "first repeated code is HD2 on Excel row 3"
    );
    assert_eq!(issue.column.as_deref(), Some("Mã hóa đơn"));
    assert!(issue.message.contains("2 mã hóa đơn"), "{}", issue.message);
    assert!(
        issue.message.contains("HD2") && issue.message.contains("HD1"),
        "{}",
        issue.message
    );
    assert!(!issue.message.contains("HD3"), "{}", issue.message);

    // Nothing is merged or dropped: both copies stay as evidence.
    import_invoice_detail(&mut conn, &overlap).unwrap();
    assert_eq!(count(&conn, "invoice"), 5);
}

#[test]
fn a_failed_batch_does_not_count_as_an_import() {
    let dir = tempfile::tempdir().unwrap();
    let path = invoice_workbook(dir.path(), DAY_3, &lines(&["HD1"]));
    let mut conn = database();
    import_invoice_detail(&mut conn, &path).unwrap();
    conn.execute("UPDATE import_batch SET status = 'FAILED'", [])
        .unwrap();

    let report = preflight_invoice_detail(&conn, &path).unwrap();
    assert!(report.issues.is_empty(), "{:#?}", report.issues);
}

#[test]
fn preflight_writes_nothing() {
    let dir = tempfile::tempdir().unwrap();
    let path = invoice_workbook(dir.path(), DAY_3, &lines(&["HD1"]));
    let conn = database();

    let report = preflight_invoice_detail(&conn, &path).unwrap();
    assert!(report.is_importable());
    assert_eq!(report.data_rows, 1);
    assert_eq!(count(&conn, "import_batch"), 0);
}

#[test]
fn importing_the_same_daily_report_twice_is_refused() {
    let dir = tempfile::tempdir().unwrap();
    let path = daily_workbook(
        dir.path(),
        "BAO CAO CUOI NGAY 3.12.26.xlsx",
        "03/12/2026",
        &["HD1"],
    );
    let mut conn = database();
    import_daily_summary(&mut conn, &path).unwrap();

    let report = refusal(import_daily_summary(&mut conn, &path).unwrap_err());
    assert_eq!(issues(&report, IssueCode::DuplicateFile).len(), 1);
    assert_eq!(count(&conn, "import_batch"), 1);
}

#[test]
fn a_second_daily_report_for_the_same_day_is_flagged() {
    let dir = tempfile::tempdir().unwrap();
    let first = daily_workbook(
        dir.path(),
        "BAO CAO CUOI NGAY 3.12.26.xlsx",
        "03/12/2026",
        &["HD1"],
    );
    let second = daily_workbook(
        dir.path(),
        "BAO CAO CUOI NGAY 3.12.26 lan 2.xlsx",
        "03/12/2026",
        &["HD1", "HD2"],
    );
    let mut conn = database();
    import_daily_summary(&mut conn, &first).unwrap();

    let report = preflight_daily_summary(&conn, &second).unwrap();
    assert_eq!(
        issues(&report, IssueCode::PeriodAlreadyImported).len(),
        1,
        "{:#?}",
        report.issues
    );
    assert!(report.is_importable());
}

#[test]
fn an_unreadable_file_gets_a_report_not_an_error() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join(DAY_3);
    std::fs::write(&path, "không phải Excel").unwrap();
    let conn = database();

    let report = preflight_invoice_detail(&conn, &path).unwrap();
    assert_eq!(report.issues[0].code, IssueCode::FileUnreadable);
}

// Real exports (gitignored, skipped in CI).
#[test]
fn the_real_3_12_26_files_cannot_be_imported_twice() {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../samples/local");
    let daily = root.join("BAO CAO CUOI NGAY 3.12.26.xls");
    let invoices = root.join("HOA DON NGAY 3.12.26.xlsx");
    if !daily.exists() || !invoices.exists() {
        eprintln!("skipping: real samples not present");
        return;
    }

    let mut conn = database();
    import_daily_summary(&mut conn, &daily).unwrap();
    import_invoice_detail(&mut conn, &invoices).unwrap();

    let again = refusal(import_invoice_detail(&mut conn, &invoices).unwrap_err());
    assert_eq!(issues(&again, IssueCode::DuplicateFile).len(), 1);
    let again = refusal(import_daily_summary(&mut conn, &daily).unwrap_err());
    assert_eq!(issues(&again, IssueCode::DuplicateFile).len(), 1);
    assert_eq!(count(&conn, "import_batch"), 2);
}
