//! Short codes of the source files (owner, 05/12/2026): BC, HDCT, HDTH by
//! default; the user may change them, each save is a new version.

mod common;

use import_engine::profile::SourceCodes;
use import_engine::profile_store::{ProfileStoreError, active_source_codes, save_source_codes};

fn codes(problems: &ProfileStoreError) -> Vec<&'static str> {
    problems.details().iter().map(|p| p.code).collect()
}

#[test]
fn the_defaults_are_bc_hdct_hdth() {
    let defaults = SourceCodes::default();
    assert_eq!(defaults.codes["DAILY_SUMMARY"], "BC");
    assert_eq!(defaults.codes["INVOICE_DETAIL"], "HDCT");
    assert_eq!(defaults.codes["RETURN_DETAIL"], "HDTH");
    assert!(defaults.validate().is_ok());
}

#[test]
fn a_custom_code_is_saved_as_a_new_version() {
    let conn = common::database();
    let mut custom = SourceCodes::default();
    custom.codes.insert("INVOICE_DETAIL".into(), "HD".into());
    let saved = save_source_codes(&conn, &custom, Some("Viết gọn")).unwrap();
    assert_eq!(saved.version, 2);
    assert_eq!(active_source_codes(&conn).unwrap(), (2, custom.clone()));
    let again = save_source_codes(&conn, &custom, None).unwrap_err();
    assert_eq!(again.code(), "PROFILE_UNCHANGED");
}

#[test]
fn codes_must_be_short_capitals_one_per_file_and_distinct() {
    let conn = common::database();
    let mut bad = SourceCodes::default();
    bad.codes.insert("INVOICE_DETAIL".into(), "hd ct".into());
    bad.codes.insert("RETURN_DETAIL".into(), "BC".into());
    bad.codes.insert("PAYMENTS".into(), "TT".into());
    let error = save_source_codes(&conn, &bad, None).unwrap_err();
    let found = codes(&error);
    assert!(found.contains(&"SOURCE_CODE_INVALID"), "{found:?}");
    assert!(found.contains(&"SOURCE_CODE_DUPLICATE"), "{found:?}");
    assert!(found.contains(&"SOURCE_CODE_KIND_UNKNOWN"), "{found:?}");

    let mut missing = SourceCodes::default();
    missing.codes.remove("DAILY_SUMMARY");
    missing
        .codes
        .insert("INVOICE_DETAIL".into(), "ABCDEFGHIJK".into());
    let found = codes(&save_source_codes(&conn, &missing, None).unwrap_err()).clone();
    assert_eq!(found, ["SOURCE_CODE_MISSING", "SOURCE_CODE_INVALID"]);
    assert_eq!(active_source_codes(&conn).unwrap().0, 1, "nothing saved");
}
