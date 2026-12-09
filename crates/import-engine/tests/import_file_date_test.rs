//! The `d.m.yy` date in a file name maps to the Vietnam-local business day,
//! and content from another day is refused.

use import_engine::ImportError;
use import_engine::persist::check_file_date;

#[test]
fn file_date_matches_the_daily_report_date() {
    let date = check_file_date("BAO CAO CUOI NGAY 3.12.26.xls", ["2026-12-03"]).unwrap();
    assert_eq!(date.as_deref(), Some("2026-12-03"));
}

#[test]
fn early_morning_invoices_belong_to_the_vietnam_day_not_the_utc_day() {
    // 00:30 in Vietnam is still 2 December in UTC; it must count as 3 December.
    let date = check_file_date(
        "HOA DON NGAY 3.12.26.xlsx",
        [
            "2026-12-03T00:30:00.000+07:00",
            "2026-12-03T23:59:59.999+07:00",
        ],
    )
    .unwrap();
    assert_eq!(date.as_deref(), Some("2026-12-03"));
}

#[test]
fn content_from_another_day_is_rejected() {
    let error = check_file_date("BAO CAO CUOI NGAY 4.12.26.xls", ["2026-12-03"]).unwrap_err();
    match error {
        ImportError::FileDateMismatch {
            file_date,
            content_date,
        } => {
            assert_eq!(file_date, "2026-12-04");
            assert_eq!(content_date, "2026-12-03");
        }
        other => panic!("unexpected error: {other:?}"),
    }
}

#[test]
fn a_name_without_a_date_is_not_checked() {
    assert_eq!(
        check_file_date("daily-summary.xls", ["2026-12-03"]).unwrap(),
        None
    );
}
