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
        files.push(ScannedFile {
            date: date_in_name(&name).map(|day| day.to_string()),
            name,
            path,
        });
    }
    files.sort_by(|a, b| a.name.cmp(&b.name));
    Ok(files)
}

/// The day in `name`, unless it holds two different ones or a range such
/// as `1-5.12.2026`.
fn date_in_name(name: &str) -> Option<NaiveDate> {
    if has_range(name) {
        return None;
    }
    let mut days = file_name_dates(name);
    days.dedup();
    if days.len() == 1 { days.pop() } else { None }
}

fn has_range(name: &str) -> bool {
    let stem = Path::new(name).file_stem().unwrap_or_default();
    let stem = stem.to_string_lossy().to_lowercase();
    let mut last: Option<String> = None;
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
        let token = rest[..end].trim_end_matches('.').to_string();
        rest = &rest[end..];
        let joined = matches!(
            between.trim(),
            "-" | "–" | "~" | "đến" | "den" | "tới" | "toi"
        );
        if let (true, Some(first)) = (joined, &last) {
            let is_day = |token: &str| !file_name_dates(token).is_empty();
            // A single number after a date may only count copies.
            if (is_day(&token) && first.len() <= 5) || (is_day(first) && token.contains('.')) {
                return true;
            }
        }
        last = Some(token);
        between.clear();
    }
    false
}

#[cfg(test)]
mod tests {
    use super::*;

    fn day(name: &str) -> Option<String> {
        date_in_name(name).map(|d| d.to_string())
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
