//! The `KiotViet` file names carry the business day as `d.m.yy`
//! (`BAO CAO CUOI NGAY 3.12.26.xls` is 3 December 2026, Vietnam time).

use chrono::NaiveDate;

use import_engine::time::{parse_file_name_date, vietnam_business_date};

fn date(y: i32, m: u32, d: u32) -> NaiveDate {
    NaiveDate::from_ymd_opt(y, m, d).unwrap()
}

#[test]
fn reads_day_month_two_digit_year_from_the_daily_report_name() {
    assert_eq!(
        parse_file_name_date("BAO CAO CUOI NGAY 3.12.26.xls"),
        Some(date(2026, 12, 3))
    );
}

#[test]
fn reads_the_same_date_from_the_invoice_detail_name() {
    assert_eq!(
        parse_file_name_date("HOA DON NGAY 3.12.26.xlsx"),
        Some(date(2026, 12, 3))
    );
}

#[test]
fn day_comes_before_month_never_month_before_day() {
    // 3.12.26 must not become 12 March.
    assert_ne!(
        parse_file_name_date("HOA DON NGAY 3.12.26.xlsx"),
        Some(date(2026, 3, 12))
    );
    assert_eq!(
        parse_file_name_date("HOA DON NGAY 12.3.26.xlsx"),
        Some(date(2026, 3, 12))
    );
}

#[test]
fn accepts_padded_and_four_digit_years_and_full_paths() {
    assert_eq!(
        parse_file_name_date("HOA DON NGAY 03.12.2026.xlsx"),
        Some(date(2026, 12, 3))
    );
    assert_eq!(
        parse_file_name_date(r"C:\KiotViet\BAO CAO CUOI NGAY 4.12.26.xls"),
        Some(date(2026, 12, 4))
    );
    assert_eq!(
        parse_file_name_date("/home/ke-toan/HOA DON NGAY 31.12.26.xlsx"),
        Some(date(2026, 12, 31))
    );
}

#[test]
fn returns_none_when_the_name_has_no_valid_date() {
    assert_eq!(parse_file_name_date("daily-summary.xls"), None);
    assert_eq!(parse_file_name_date("HOA DON NGAY 31.2.26.xlsx"), None);
    assert_eq!(parse_file_name_date("HOA DON NGAY 3.13.26.xlsx"), None);
    // A version-like token must not be mistaken for a date.
    assert_eq!(parse_file_name_date("export v1.2.xlsx"), None);
}

#[test]
fn business_date_of_a_vietnam_timestamp_is_its_local_day() {
    assert_eq!(
        vietnam_business_date("2026-12-03T00:30:00.000+07:00").as_deref(),
        Some("2026-12-03")
    );
    assert_eq!(
        vietnam_business_date("2026-12-03T23:59:59.999+07:00").as_deref(),
        Some("2026-12-03")
    );
}

#[test]
fn business_date_converts_other_offsets_to_vietnam_time_not_utc() {
    // 17:30 UTC on 2 Dec is 00:30 on 3 Dec in Vietnam.
    assert_eq!(
        vietnam_business_date("2026-12-02T17:30:00Z").as_deref(),
        Some("2026-12-03")
    );
}

#[test]
fn business_date_passes_through_date_only_values() {
    assert_eq!(
        vietnam_business_date("2026-12-03").as_deref(),
        Some("2026-12-03")
    );
    assert_eq!(vietnam_business_date("03/12/2026"), None);
}
