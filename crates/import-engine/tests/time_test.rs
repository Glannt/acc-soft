use chrono::{Datelike, NaiveDate, NaiveDateTime};

use import_engine::time::{
    date_to_iso, now_vietnam_iso, parse_dmy_date, parse_dmy_datetime, to_vietnam_iso,
};

#[test]
fn formats_a_naive_time_with_vietnam_offset_not_utc() {
    let dt = NaiveDate::from_ymd_opt(2026, 12, 3)
        .unwrap()
        .and_hms_milli_opt(19, 46, 28, 797)
        .unwrap();

    assert_eq!(to_vietnam_iso(dt), "2026-12-03T19:46:28.797+07:00");
    assert!(!to_vietnam_iso(dt).ends_with('Z'));
}

#[test]
#[allow(clippy::unreadable_literal)]
fn converts_an_excel_serial_time_to_vietnam_iso() {
    // Excel serial for 2026-12-03 19:46:28.797 in the 1900 date system.
    let serial = 46359.82394440972_f64;
    let iso = import_engine::time::excel_serial_to_vietnam_iso(serial).expect("valid serial");

    assert_eq!(iso, "2026-12-03T19:46:28.797+07:00");
}

#[test]
fn parses_day_month_year_dates_from_the_report() {
    assert_eq!(
        parse_dmy_date("03/12/2026"),
        Some(NaiveDate::from_ymd_opt(2026, 12, 3).unwrap())
    );
    assert_eq!(parse_dmy_date("  03/12/2026 ").unwrap().day(), 3);
    assert_eq!(parse_dmy_date("2026-12-03"), None);
}

#[test]
fn parses_day_month_year_datetimes_from_the_report_header() {
    let dt = parse_dmy_datetime("04/12/2026 10:13").expect("valid datetime");

    assert_eq!(dt.year(), 2026);
    assert_eq!(dt.month(), 12);
    assert_eq!(dt.day(), 4);
    assert_eq!(dt.format("%H:%M").to_string(), "10:13");
}

#[test]
fn formats_date_only_values_without_a_time() {
    let date = NaiveDate::from_ymd_opt(2026, 12, 3).unwrap();
    assert_eq!(date_to_iso(date), "2026-12-03");
}

#[test]
fn current_timestamp_is_vietnam_time() {
    let now = now_vietnam_iso();
    assert!(now.ends_with("+07:00"), "unexpected timestamp: {now}");
    assert!(!now.ends_with('Z'), "must not store UTC Z: {now}");
}

#[test]
fn naive_parse_rejects_impossible_dates() {
    assert_eq!(parse_dmy_date("31/02/2026"), None);
    let md: Option<NaiveDateTime> = parse_dmy_datetime("not a date");
    assert!(md.is_none());
}
