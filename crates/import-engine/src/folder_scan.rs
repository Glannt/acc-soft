//! CR-042 §4: the workbooks directly in one folder, each with the business
//! day its name gives. A name that is not clear gives no day; nothing is
//! guessed, and no file is opened.

use std::path::{Path, PathBuf};

use chrono::NaiveDate;
use serde::Serialize;

use crate::time::file_name_dates;

/// Most workbooks one folder may hold.
pub const MAX_FILES: usize = 1000;

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct ScannedFile {
    pub path: PathBuf,
    pub name: String,
    /// `YYYY-MM-DD`; `None` when the name gives no day, or more than one.
    pub date: Option<String>,
    /// First and last day the name gives, the same for one day (LNK-003).
    pub days: Option<(String, String)>,
}

/// The workbooks in `folder`, by name; subfolders are not entered.
///
/// # Errors
///
/// The folder cannot be read, or holds more than [`MAX_FILES`] workbooks
/// (`ErrorKind::QuotaExceeded`).
pub fn scan_folder(folder: &Path) -> std::io::Result<Vec<ScannedFile>> {
    let mut files = Vec::new();
    for entry in std::fs::read_dir(folder)? {
        let path = entry?.path();
        let Some(name) = path.file_name().map(|n| n.to_string_lossy().into_owned()) else {
            continue;
        };
        let workbook = path.extension().is_some_and(|ext| {
            ["xls", "xlsx", "xlsm"]
                .iter()
                .any(|known| ext.eq_ignore_ascii_case(known))
        });
        // "~$…" is the lock file Excel keeps beside an open workbook.
        if !workbook || name.starts_with("~$") || !path.is_file() {
            continue;
        }
        if files.len() == MAX_FILES {
            return Err(std::io::ErrorKind::QuotaExceeded.into());
        }
        let days = days_in_name(&name);
        files.push(ScannedFile {
            date: days.and_then(one_day).map(|day| day.to_string()),
            days: days.map(|(from, to)| (from.to_string(), to.to_string())),
            name,
            path,
        });
    }
    files.sort_by(|a, b| a.name.cmp(&b.name));
    Ok(files)
}

/// The one day in `name`; `None` for a range of days.
fn one_day((from, to): (NaiveDate, NaiveDate)) -> Option<NaiveDate> {
    (from == to).then_some(from)
}

/// The first and last day `name` gives (LNK-003): one day (`3.12.26`) or a
/// range (`1-5.12.26`, `1.12-5.12.26`, `1.12.26-5.12.26`), whose first day
/// takes the month and year it leaves out from the last. `None` when the
/// name gives none, more than one, or a range that runs backwards.
#[must_use]
pub fn days_in_name(name: &str) -> Option<(NaiveDate, NaiveDate)> {
    let tokens = number_tokens(name);
    let date = |token: &str| file_name_dates(token).pop();
    let mut range = None;
    for (i, pair) in tokens.windows(2).enumerate() {
        let [(first_joined, first), (true, last)] = pair else {
            continue;
        };
        // A single number after a date may only count copies.
        let Some(to) = date(last) else {
            if date(first).is_some() && last.contains('.') {
                return None;
            }
            continue;
        };
        if first.len() > 5 && date(first).is_none() {
            continue;
        }
        if *first_joined || range.is_some() {
            return None;
        }
        let from = match first.matches('.').count() {
            0 => date(&format!("{first}.{}", to.format("%m.%Y"))),
            1 => date(&format!("{first}.{}", to.format("%Y"))),
            _ => date(first),
        };
        range = Some((i, from.filter(|from| *from <= to)?, to));
    }
    let mut days: Vec<NaiveDate> = tokens
        .iter()
        .enumerate()
        .filter(|(i, _)| range.is_none_or(|(at, ..)| *i != at && *i != at + 1))
        .filter_map(|(_, (_, token))| date(token))
        .collect();
    days.dedup();
    match (range, days.as_slice()) {
        (Some((_, from, to)), []) => Some((from, to)),
        (None, [day]) => Some((*day, *day)),
        _ => None,
    }
}

/// The runs of digits and dots in `name` without its extension, each with
/// whether a range mark alone stands between it and the one before.
fn number_tokens(name: &str) -> Vec<(bool, String)> {
    let stem = Path::new(name).file_stem().unwrap_or_default();
    let stem = stem.to_string_lossy().to_lowercase();
    let mut tokens = Vec::new();
    let mut between = String::new();
    let mut rest = stem.as_str();
    while let Some(c) = rest.chars().next() {
        if !c.is_ascii_digit() {
            between.push(c);
            rest = &rest[c.len_utf8()..];
            continue;
        }
        let end = rest
            .find(|c: char| !(c.is_ascii_digit() || c == '.'))
            .unwrap_or(rest.len());
        let joined = !tokens.is_empty()
            && matches!(
                between.trim(),
                "-" | "–" | "~" | "đến" | "den" | "tới" | "toi"
            );
        tokens.push((joined, rest[..end].trim_end_matches('.').to_string()));
        rest = &rest[end..];
        between.clear();
    }
    tokens
}

#[cfg(test)]
mod tests {
    use super::*;

    fn day(name: &str) -> Option<String> {
        days_in_name(name).and_then(one_day).map(|d| d.to_string())
    }

    #[test]
    fn a_clear_date_is_read_day_first() {
        for name in [
            "hóa đơn 1.12.2026.xlsx",
            "BAO CAO CUOI NGAY 1.12.26.xls",
            "bc 01.12.2026 (1).xls",
            "bc 01.12.2026 - 2.xls",
            "bao cao - 1.12.2026.xls",
            "HD 5 ngày 1.12.2026.xlsx",
            "1.12.2026 ban in 1.12.26.xlsx",
        ] {
            assert_eq!(day(name).as_deref(), Some("2026-12-01"), "{name}");
        }
        assert_eq!(day("hd 3.12.26.xlsx").as_deref(), Some("2026-12-03"));
    }

    #[test]
    fn an_unclear_name_is_never_guessed() {
        for name in [
            "EndOfDayDocument(1).xls",
            "DanhSachChiTietTraHang_KV06122026-111510-620.xlsx",
            "hd 1.12.2026 - 2.12.2026.xlsx",
            "hd 31.11.2026.xlsx",
            "hd 1.13.2026.xlsx",
            "hd 1.12-2026.xlsx",
            "v1.2.3.26.xlsx",
            "hd 1-5.12.2026.xlsx",
            "hd 1.12 đến 5.12.2026.xlsx",
            "hd 1.12.2026 - 5.12.xlsx",
            "hd 01-12-2026.xlsx",
            "hd 1.12.xlsx",
        ] {
            assert_eq!(day(name), None, "{name}");
        }
    }

    /// LNK-003: `YYYY-MM-DD..YYYY-MM-DD` of a name.
    fn days(name: &str) -> Option<String> {
        days_in_name(name).map(|(from, to)| format!("{from}..{to}"))
    }

    #[test]
    fn a_range_is_read_with_the_parts_its_first_day_leaves_out() {
        for name in [
            "hd 1-5.12.26.xlsx",
            "hd 1.12-5.12.26.xlsx",
            "hd 1.12.26-5.12.26.xlsx",
            "hd 01.12.2026 – 05.12.2026.xlsx",
            "hd 1.12 đến 5.12.2026.xlsx",
            "hd 1 tới 5.12.2026 (1).xlsx",
            "hd 1~5.12.26.xls",
        ] {
            assert_eq!(
                days(name).as_deref(),
                Some("2026-12-01..2026-12-05"),
                "{name}"
            );
            // The mode of one run per day still takes no range.
            assert_eq!(day(name), None, "{name}");
        }
        assert_eq!(
            days("hd 28.11-3.12.26.xlsx").as_deref(),
            Some("2026-11-28..2026-12-03")
        );
        assert_eq!(
            days("hd 3.12.26.xlsx").as_deref(),
            Some("2026-12-03..2026-12-03")
        );
    }

    #[test]
    fn an_unclear_range_is_never_guessed() {
        for name in [
            "hd 5-1.12.26.xlsx",
            "hd 31.12-5.12.26.xlsx",
            "hd 0-5.12.26.xlsx",
            "hd 31.11-5.12.26.xlsx",
            "hd 1-3-5.12.26.xlsx",
            "hd 1-5.12.26 va 7.12.26.xlsx",
            "hd 1-5.12.26 va 7-9.12.26.xlsx",
            "hd 1.12.26 - 5.12.xlsx",
            "hd 1-5.12.xlsx",
            "hd 100-5.12.26.xlsx",
            "tra hang KV06122026-111510-620.xlsx",
        ] {
            assert_eq!(days(name), None, "{name}");
        }
    }

    #[test]
    fn only_workbooks_directly_in_the_folder_are_listed() {
        let dir = tempfile::tempdir().unwrap();
        for name in [
            "b 2.12.2026.XLSX",
            "a 1.12.2026.xls",
            "~$a.xlsx",
            "note.txt",
        ] {
            std::fs::write(dir.path().join(name), b"").unwrap();
        }
        std::fs::create_dir(dir.path().join("thang 11.xlsx")).unwrap();
        let names: Vec<_> = scan_folder(dir.path())
            .unwrap()
            .into_iter()
            .map(|f| f.name)
            .collect();
        assert_eq!(names, ["a 1.12.2026.xls", "b 2.12.2026.XLSX"]);
        assert!(scan_folder(&dir.path().join("none")).is_err());
    }
}
