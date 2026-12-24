//! Timestamp handling for `KiotViet` exports.
//!
//! Source workbooks contain naive wall-clock values in Vietnam local time
//! (`UTC+7`). We intentionally store them as ISO-8601 strings with an explicit
//! `+07:00` offset rather than converting to UTC, so the stored value always
//! matches what the operator saw in `KiotViet`.

use chrono::{DateTime, Duration, FixedOffset, NaiveDate, NaiveDateTime, TimeZone, Utc};

/// Vietnam is a fixed `UTC+7` offset and does not observe daylight saving time.
fn vietnam_offset() -> FixedOffset {
    FixedOffset::east_opt(7 * 3600).expect("UTC+7 is a valid fixed offset")
}

/// Formats a naive wall-clock time as an ISO-8601 string in Vietnam time.
#[must_use]
pub fn to_vietnam_iso(dt: NaiveDateTime) -> String {
    let offset = vietnam_offset();
    match offset.from_local_datetime(&dt).single() {
        Some(local) => local.format("%Y-%m-%dT%H:%M:%S%.3f%:z").to_string(),
        // `from_local_datetime` is unambiguous for a fixed offset, so this is
        // only a defensive fallback.
        None => format!("{}+07:00", dt.format("%Y-%m-%dT%H:%M:%S%.3f")),
    }
}

/// Formats a date-only value as `YYYY-MM-DD` (no time zone is implied).
#[must_use]
pub fn date_to_iso(date: NaiveDate) -> String {
    date.format("%Y-%m-%d").to_string()
}

/// Returns the current instant as an ISO-8601 string in Vietnam time.
#[must_use]
pub fn now_vietnam_iso() -> String {
    Utc::now()
        .with_timezone(&vietnam_offset())
        .format("%Y-%m-%dT%H:%M:%S%.3f%:z")
        .to_string()
}

/// Parses a `dd/mm/yyyy` date, tolerating surrounding whitespace.
#[must_use]
pub fn parse_dmy_date(value: &str) -> Option<NaiveDate> {
    NaiveDate::parse_from_str(value.trim(), "%d/%m/%Y").ok()
}

/// Parses a `dd/mm/yyyy[ HH:MM[:SS]]` date-time, tolerating whitespace.
#[must_use]
pub fn parse_dmy_datetime(value: &str) -> Option<NaiveDateTime> {
    let value = value.trim();
    for format in ["%d/%m/%Y %H:%M:%S", "%d/%m/%Y %H:%M", "%d/%m/%Y"] {
        if let Ok(dt) = NaiveDateTime::parse_from_str(value, format) {
            return Some(dt);
        }
        if let Ok(date) = NaiveDate::parse_from_str(value, format) {
            return date.and_hms_opt(0, 0, 0);
        }
    }
    None
}

/// Reads the business day that `KiotViet` puts in an export's file name.
///
/// The exports are named `<KIND> <d>.<m>.<yy>.<ext>`, for example
/// `BAO CAO CUOI NGAY 3.12.26.xls` for 3 December 2026. Day always comes
/// before month. A two-digit year is in the 2000s; a four-digit year is also
/// accepted. Directory components and the extension are ignored. Returns
/// `None` when the name carries no valid `d.m.y` token.
#[must_use]
pub fn parse_file_name_date(file_name: &str) -> Option<NaiveDate> {
    file_name_dates(file_name).pop()
}

/// Every `d.m.y` day in a file name, as [`parse_file_name_date`] reads them.
pub(crate) fn file_name_dates(file_name: &str) -> Vec<NaiveDate> {
    let base = file_name.rsplit(['/', '\\']).next().unwrap_or(file_name);
    let stem = base
        .rsplit_once('.')
        .filter(|(_, ext)| {
            ext.chars().all(char::is_alphanumeric) && ext.chars().any(char::is_alphabetic)
        })
        .map_or(base, |(stem, _)| stem);

    stem.split(|c: char| !(c.is_ascii_digit() || c == '.'))
        .filter_map(parse_dotted_dmy)
        .collect()
}

fn parse_dotted_dmy(token: &str) -> Option<NaiveDate> {
    let mut parts = token.split('.');
    let (day, month, year) = (parts.next()?, parts.next()?, parts.next()?);
    if parts.next().is_some() {
        return None;
    }

    let valid_width = |part: &str, widths: &[usize]| {
        widths.contains(&part.len()) && part.chars().all(|c| c.is_ascii_digit())
    };
    if !valid_width(day, &[1, 2]) || !valid_width(month, &[1, 2]) || !valid_width(year, &[2, 4]) {
        return None;
    }

    let year: i32 = year.parse().ok()?;
    let year = if year < 100 { 2000 + year } else { year };
    NaiveDate::from_ymd_opt(year, month.parse().ok()?, day.parse().ok()?)
}

/// Returns the Vietnam-local business day (`YYYY-MM-DD`) of a stored value.
///
/// Accepts an RFC 3339 timestamp with any offset (converted to `UTC+7`, never
/// to UTC) or an ISO date that is already date-only.
#[must_use]
pub fn vietnam_business_date(value: &str) -> Option<String> {
    let value = value.trim();
    if let Ok(dt) = DateTime::parse_from_rfc3339(value) {
        return Some(date_to_iso(
            dt.with_timezone(&vietnam_offset()).date_naive(),
        ));
    }
    NaiveDate::parse_from_str(value, "%Y-%m-%d")
        .ok()
        .map(date_to_iso)
}

/// Converts an Excel 1900-system serial (including a fractional day) to an
/// ISO-8601 timestamp in Vietnam time.
///
/// The 1900 date system treats 1900 as a leap year, so serial day 1 maps to
/// 1900-01-01 while the epoch itself is 1899-12-30.
#[must_use]
pub fn excel_serial_to_vietnam_iso(serial: f64) -> Option<String> {
    excel_serial_to_naive(serial).map(to_vietnam_iso)
}

/// Converts an Excel 1900-system serial into a naive wall-clock date-time.
#[must_use]
#[allow(clippy::cast_possible_truncation)]
pub fn excel_serial_to_naive(serial: f64) -> Option<NaiveDateTime> {
    if !serial.is_finite() || serial < 0.0 {
        return None;
    }

    let epoch = NaiveDate::from_ymd_opt(1899, 12, 30)?;
    let whole_days = serial.floor();
    // Round to the nearest millisecond: Excel serials carry float noise and the
    // source data only has millisecond precision anyway.
    let millis = ((serial - whole_days) * 86_400_000.0).round() as i64;

    Some(
        epoch.and_hms_opt(0, 0, 0)?
            + Duration::days(whole_days as i64)
            + Duration::milliseconds(millis),
    )
}
