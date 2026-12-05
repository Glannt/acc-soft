//! WF-003: profiles are versioned in the ledger, the newest one reads every
//! new import, and each source file records which version read it.

mod common;

use std::path::{Path, PathBuf};

use import_engine::persist::{import_daily_summary, preflight_daily_summary};
use import_engine::profile::{DailyField, DailyProfile, InvoiceProfile};
use import_engine::profile_store::{
    ProfileKind, active_daily, active_invoice, history, save_daily, save_invoice,
};
use import_engine::validation::{IssueCode, excel_column};
use rust_xlsxwriter::Workbook;

/// End-of-day report whose columns after B are moved right by `shift`, as if
/// `KiotViet` had inserted a column.
fn shifted_report(dir: &Path, shift: u16) -> PathBuf {
    let mut workbook = Workbook::new();
    let sheet = workbook.add_worksheet();
    sheet.write_string(4, 1, "Ngày bán:  03/12/2026").unwrap();
    sheet.write_string(9, 1, "Mã chứng từ").unwrap();
    for anchor in &import_engine::profile::DailyLayout::builtin().anchors {
        let col = u16::try_from(anchor.header_column).unwrap() + shift;
        sheet.write_string(9, col, &anchor.label).unwrap();
    }
    sheet.write_string(11, 1, "HD300227").unwrap();
    sheet.write_number(11, 10 + shift, 3.0).unwrap();
    for (col, amount) in [(12, 367_000.0), (13, 0.0), (15, 367_000.0), (16, 25_000.0)] {
        sheet.write_number(11, col + shift, amount).unwrap();
    }
    sheet.write_number(11, 20 + shift, 0.0).unwrap();
    sheet.write_number(11, 21 + shift, 392_000.0).unwrap();
    let path = dir.join("BAO CAO CUOI NGAY 3.12.26.xlsx");
    workbook.save(&path).unwrap();
    path
}

fn moved_right(shift: u32) -> DailyProfile {
    let mut profile = DailyProfile::default();
    let shift_letter = |letter: &mut String| {
        let col = import_engine::profile::column_index(letter).unwrap();
        *letter = excel_column(col + shift);
    };
    for column in &mut profile.columns {
        shift_letter(&mut column.column);
        if let Some(header) = &mut column.header {
            shift_letter(&mut header.column);
        }
    }
    profile
}

#[test]
fn a_fresh_ledger_uses_the_builtin_source_profiles() {
    let conn = common::database();
    let (version, daily) = active_daily(&conn).unwrap();
    // v1 seeded by 0004, v2 = v1 + customer/staff/time columns (0005).
    assert_eq!((version, daily), (2, DailyProfile::default()));
    let (version, invoice) = active_invoice(&conn).unwrap();
    assert_eq!((version, invoice), (1, InvoiceProfile::default()));
    // v1 seeded by 0005 (column list of 04/12/2026), v2 = the standard export (0008).
    let (version, returns) = import_engine::profile_store::active_return(&conn).unwrap();
    assert_eq!(
        (version, returns),
        (2, import_engine::profile::ReturnProfile::default())
    );
    let (version, codes) = import_engine::profile_store::active_source_codes(&conn).unwrap();
    assert_eq!(
        (version, codes),
        (1, import_engine::profile::SourceCodes::default())
    );
}

#[test]
fn saving_creates_a_new_version_and_keeps_the_old_one() {
    let conn = common::database();
    let mut profile = DailyProfile::default();
    profile
        .columns
        .retain(|column| column.field != DailyField::Rounding);

    let saved = save_daily(&conn, &profile, Some("Bỏ cột làm tròn")).unwrap();
    assert_eq!(saved.version, 3);
    assert_eq!(active_daily(&conn).unwrap(), (3, profile.clone()));

    let versions: Vec<i64> = history(&conn, ProfileKind::DailySummary)
        .unwrap()
        .iter()
        .map(|stored| stored.version)
        .collect();
    assert_eq!(versions, [3, 2, 1]);

    let again = save_daily(&conn, &profile, None).unwrap_err();
    assert_eq!(again.code(), "PROFILE_UNCHANGED");

    // Restoring = saving an old definition again.
    let restored = save_daily(&conn, &DailyProfile::default(), Some("Khôi phục v1")).unwrap();
    assert_eq!(restored.version, 4);
    assert_eq!(active_daily(&conn).unwrap().1, DailyProfile::default());
}

#[test]
fn an_invalid_profile_is_not_saved() {
    let conn = common::database();
    let mut invoice = InvoiceProfile::default();
    invoice.set("invoice_code", "");
    let error = save_invoice(&conn, &invoice, None).unwrap_err();
    assert_eq!(error.code(), "PROFILE_INVALID");
    assert!(!error.details().is_empty());
    assert_eq!(active_invoice(&conn).unwrap().0, 1);
}

#[test]
fn a_stored_profile_that_cannot_be_read_blocks_imports() {
    let conn = common::database();
    conn.execute(
        "INSERT INTO mapping_profile VALUES ('DAILY_SUMMARY', 3, '{\"x\": 1}', NULL, 'now')",
        [],
    )
    .unwrap();
    assert_eq!(active_daily(&conn).unwrap_err().code(), "PROFILE_CORRUPT");

    let dir = tempfile::tempdir().unwrap();
    let path = shifted_report(dir.path(), 0);
    let error = preflight_daily_summary(&conn, &path).unwrap_err();
    assert_eq!(error.code(), "PROFILE_CORRUPT");
}

#[test]
fn imports_use_the_active_profile_and_record_its_version() {
    let mut conn = common::database();
    let dir = tempfile::tempdir().unwrap();
    let path = shifted_report(dir.path(), 1);

    // With the built-in mapping the moved columns are caught, not misread.
    let report = preflight_daily_summary(&conn, &path).unwrap();
    assert!(!report.is_importable());
    assert!(
        report
            .issues
            .iter()
            .any(|issue| issue.code == IssueCode::ProfileHeaderMismatch)
    );

    save_daily(&conn, &moved_right(1), Some("KiotViet thêm 1 cột")).unwrap();
    let report = preflight_daily_summary(&conn, &path).unwrap();
    assert!(report.issues.is_empty(), "{:?}", report.issues);

    let result = import_daily_summary(&mut conn, &path).unwrap();
    let saved_version = active_daily(&conn).unwrap().0;
    let (version, gross, debt): (Option<i64>, i64, i64) = conn
        .query_row(
            "SELECT source_file.profile_version, daily_summary.gross_amount,
                    daily_summary.debt_amount
             FROM source_file JOIN daily_summary ON daily_summary.source_file_id = source_file.id
             WHERE source_file.id = ?1",
            [&result.source_file_id],
            |row| Ok((row.get(0)?, row.get(1)?, row.get(2)?)),
        )
        .unwrap();
    assert_eq!(version, Some(saved_version));
    assert_eq!(gross, 367_000);
    assert_eq!(debt, 392_000);
}

#[test]
fn migration_0005_adds_the_new_columns_to_the_active_daily_profile() {
    let conn = common::database();
    let versions: Vec<i64> = history(&conn, ProfileKind::DailySummary)
        .unwrap()
        .iter()
        .map(|stored| stored.version)
        .collect();
    assert_eq!(versions, [2, 1], "0005 appends a version, v1 is kept");
    assert_eq!(active_daily(&conn).unwrap(), (2, DailyProfile::default()));

    let v1: DailyProfile = serde_json::from_value(
        history(&conn, ProfileKind::DailySummary).unwrap()[1]
            .definition
            .clone(),
    )
    .unwrap();
    assert!(
        !v1.columns
            .iter()
            .any(|column| column.field == DailyField::Customer)
    );
}
