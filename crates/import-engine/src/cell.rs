//! Small helpers for turning spreadsheet cells into domain values.
//!
//! Every helper maps "no usable value" to `None`, so callers can keep missing
//! data as `NULL` instead of silently turning it into an empty string or zero.

use calamine::Data;
use chrono::NaiveDateTime;

use crate::time::{excel_serial_to_naive, parse_dmy_datetime};

/// Returns a trimmed, non-empty string.
#[must_use]
pub fn string(data: &Data) -> Option<String> {
    let raw = match data {
        Data::String(value) | Data::DateTimeIso(value) | Data::DurationIso(value) => value.clone(),
        Data::Int(value) => value.to_string(),
        Data::Float(value) => format!("{value}"),
        Data::Bool(value) => value.to_string(),
        Data::DateTime(value) => value.as_f64().to_string(),
        Data::Error(_) | Data::Empty => return None,
    };

    let trimmed = raw.trim();
    if trimmed.is_empty() {
        None
    } else {
        Some(trimmed.to_string())
    }
}

/// Reads a whole-number amount. Float cells are rounded because `KiotViet`
/// money amounts are whole minor units.
#[must_use]
#[allow(clippy::cast_possible_truncation)]
pub fn integer(data: &Data) -> Option<i64> {
    match data {
        Data::Int(value) => Some(*value),
        Data::Float(value) => value.is_finite().then(|| value.round() as i64),
        Data::String(value) => value.trim().parse::<i64>().ok(),
        _ => None,
    }
}

/// Reads a decimal quantity or percentage as the source string, preserving
/// values such as `1.25` rather than converting through a binary float.
#[must_use]
pub fn decimal_text(data: &Data) -> Option<String> {
    match data {
        Data::Int(value) => Some(value.to_string()),
        Data::Float(value) => value.is_finite().then(|| format!("{value}")),
        Data::String(value) => {
            let trimmed = value.trim();
            (!trimmed.is_empty()).then(|| trimmed.to_string())
        }
        _ => None,
    }
}

/// Reads a date/time cell into a naive wall-clock value.
#[must_use]
#[allow(clippy::cast_precision_loss)]
pub fn datetime(data: &Data) -> Option<NaiveDateTime> {
    match data {
        Data::DateTime(value) => value.as_datetime(),
        Data::DateTimeIso(value) => parse_iso_datetime(value),
        Data::Int(value) => excel_serial_to_naive(*value as f64),
        Data::Float(value) => excel_serial_to_naive(*value),
        Data::String(value) => parse_iso_datetime(value).or_else(|| parse_dmy_datetime(value)),
        _ => None,
    }
}

fn parse_iso_datetime(value: &str) -> Option<NaiveDateTime> {
    let value = value.trim();
    for format in [
        "%Y-%m-%dT%H:%M:%S%.f",
        "%Y-%m-%d %H:%M:%S%.f",
        "%Y-%m-%dT%H:%M:%S",
        "%Y-%m-%d %H:%M:%S",
    ] {
        if let Ok(dt) = NaiveDateTime::parse_from_str(value, format) {
            return Some(dt);
        }
    }
    chrono::NaiveDate::parse_from_str(value, "%Y-%m-%d")
        .ok()
        .and_then(|date| date.and_hms_opt(0, 0, 0))
}
