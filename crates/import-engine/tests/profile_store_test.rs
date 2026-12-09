//! WF-003: profiles are versioned in the ledger and the newest one is active.

mod common;

use import_engine::profile::{DailyField, DailyProfile, InvoiceProfile};
use import_engine::profile_store::{
    ProfileKind, active_daily, active_invoice, history, save_daily, save_invoice,
};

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
    assert_ne!(error.details(), []);
    assert_eq!(active_invoice(&conn).unwrap().0, 1);
}

#[test]
fn a_stored_profile_that_cannot_be_read_is_reported() {
    let conn = common::database();
    conn.execute(
        "INSERT INTO mapping_profile VALUES ('DAILY_SUMMARY', 3, '{\"x\": 1}', NULL, 'now')",
        [],
    )
    .unwrap();
    assert_eq!(active_daily(&conn).unwrap_err().code(), "PROFILE_CORRUPT");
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
