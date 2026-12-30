//! CR-042 §5: writes the workbooks a run read again, with the rows that have
//! a result filled. The source is only read; every file written is new.
//! Values only: no old format, formula, picture or macro is carried over.

use std::collections::{BTreeMap, HashMap};
use std::io::Write;
use std::path::{Path, PathBuf};

use calamine::{Data, Range, Reader, open_workbook_auto};
use rust_xlsxwriter::{ExcelDateTime, Format, Workbook, Worksheet, XlsxError};

/// Longest note written in one cell (Excel's own limit is 32,767).
const MAX_NOTE: usize = 8000;
/// Longest base name of a file written, in characters.
const MAX_NAME: usize = 120;
/// Tries at a free name before giving up.
const MAX_TRIES: usize = 1000;

/// What a source row gets: its fill (`0xRRGGBB`), severity name and note.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RowMark {
    pub fill: u32,
    pub level: String,
    pub note: String,
}

/// One workbook a run read: per sheet it used, the marked 1-based rows.
#[derive(Debug, Clone)]
pub struct MarkedSource {
    pub path: PathBuf,
    pub file_name: String,
    pub sheets: BTreeMap<String, BTreeMap<u32, RowMark>>,
}

/// One line of the result list.
#[derive(Debug, Clone)]
pub struct ListRow {
    pub mark: RowMark,
    /// Mã hóa đơn, mã trả hàng…; empty when the table has no code column.
    pub code: String,
    /// The row numbers in the source.
    pub rows: String,
    pub source: String,
}

/// The result list written as the workbook's own sheet.
#[derive(Debug, Clone, Default)]
pub struct ResultList {
    /// Said above the list, e.g. that a step gave nothing.
    pub notice: Option<String>,
    pub rows: Vec<ListRow>,
}

#[derive(Debug)]
pub enum ExportError {
    /// A source could not be read again.
    Read,
    /// The new workbook could not be made or saved.
    Write,
}

impl From<XlsxError> for ExportError {
    fn from(_: XlsxError) -> Self {
        Self::Write
    }
}

/// One new workbook: the result list, then every sheet the run used with
/// "Mức độ" and "Ghi chú" columns in front. Returns the path written.
///
/// # Errors
///
/// [`ExportError`]; nothing is left behind.
pub fn write_report(
    folder: &Path,
    name: &str,
    list: &ResultList,
    sources: &[MarkedSource],
) -> Result<PathBuf, ExportError> {
    let mut out = Out::new();
    out.list(list)?;
    for source in sources {
        let mut workbook = open_workbook_auto(&source.path).map_err(|_| ExportError::Read)?;
        for (sheet, marks) in &source.sheets {
            let range = workbook
                .worksheet_range(sheet)
                .map_err(|_| ExportError::Read)?;
            let stem = Path::new(&source.file_name)
                .file_stem()
                .map_or_else(|| sheet.clone(), |s| s.to_string_lossy().into_owned());
            out.sheet(&stem, &range, marks, true)?;
        }
    }
    save_new(folder, name, &out.finish()?)
}

/// A copy of one source workbook: every sheet, each value in its own cell,
/// marked rows filled; the result list is the last sheet.
///
/// # Errors
///
/// [`ExportError`]; nothing is left behind.
pub fn write_copy(
    folder: &Path,
    name: &str,
    list: &ResultList,
    source: &MarkedSource,
) -> Result<PathBuf, ExportError> {
    let mut out = Out::new();
    let mut workbook = open_workbook_auto(&source.path).map_err(|_| ExportError::Read)?;
    let none = BTreeMap::new();
    for sheet in workbook.sheet_names() {
        let marks = source.sheets.get(&sheet);
        match workbook.worksheet_range(&sheet) {
            Ok(range) => out.sheet(&sheet, &range, marks.unwrap_or(&none), false)?,
            // A chart sheet has no cells; a sheet the run used must be there.
            Err(_) if marks.is_none() => {}
            Err(_) => return Err(ExportError::Read),
        }
    }
    out.list(list)?;
    save_new(folder, name, &out.finish()?)
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
enum Kind {
    Plain,
    /// Text Excel would take for a formula once edited (AGENTS.md §6.3).
    Quoted,
    Date,
    DateTime,
    Duration,
    Wrapped,
    Head,
}

struct Out {
    workbook: Workbook,
    names: Vec<String>,
    formats: HashMap<(Option<u32>, Kind), Format>,
}

impl Out {
    fn new() -> Self {
        Self {
            workbook: Workbook::new(),
            names: Vec::new(),
            formats: HashMap::new(),
        }
    }

    fn finish(mut self) -> Result<Vec<u8>, ExportError> {
        Ok(self.workbook.save_to_buffer()?)
    }

    /// A sheet name Excel takes, not used yet in this workbook.
    fn sheet_name(&mut self, wanted: &str) -> String {
        let clean: String = wanted
            .chars()
            .map(|c| {
                if "[]:*?/\\".contains(c) || c.is_control() {
                    '_'
                } else {
                    c
                }
            })
            .collect();
        let clean = clean.trim_matches(|c: char| c == '\'' || c.is_whitespace());
        let base = if clean.is_empty() { "Sheet" } else { clean };
        let mut n = 1;
        loop {
            let suffix = if n == 1 {
                String::new()
            } else {
                format!(" ({n})")
            };
            let name = format!("{}{suffix}", utf16_prefix(base, 31 - suffix.len()));
            if !self
                .names
                .iter()
                .any(|used| used.to_lowercase() == name.to_lowercase())
            {
                self.names.push(name.clone());
                return name;
            }
            n += 1;
        }
    }

    fn list(&mut self, list: &ResultList) -> Result<(), ExportError> {
        let name = self.sheet_name("Kết quả đối soát");
        let mut sheet = Worksheet::new();
        sheet.set_name(name)?;
        let formats = &mut self.formats;
        let mut at = 0;
        if let Some(notice) = &list.notice {
            text(&mut sheet, formats, (at, 0), notice, None, false)?;
            at += 1;
        }
        if list.rows.is_empty() {
            let none = "Không có kết quả nào theo quy tắc đã cấu hình.";
            text(&mut sheet, formats, (at, 0), none, None, false)?;
        } else {
            let head = format_of(formats, None, Kind::Head);
            for (col, label) in (0..).zip(["Mức độ", "Mã chứng từ", "Dòng", "Nội dung", "Nguồn"])
            {
                sheet.write_string_with_format(at, col, label, &head)?;
            }
            sheet.set_freeze_panes(at + 1, 0)?;
        }
        for (col, width) in (0..).zip([12, 24, 14, 80, 50]) {
            sheet.set_column_width(col, width)?;
        }
        for row in &list.rows {
            at += 1;
            let fill = Some(row.mark.fill);
            text(&mut sheet, formats, (at, 0), &row.mark.level, fill, false)?;
            text(&mut sheet, formats, (at, 1), &row.code, None, false)?;
            text(&mut sheet, formats, (at, 2), &row.rows, None, true)?;
            text(&mut sheet, formats, (at, 3), &row.mark.note, None, true)?;
            text(&mut sheet, formats, (at, 4), &row.source, None, true)?;
        }
        self.workbook.push_worksheet(sheet);
        Ok(())
    }

    fn sheet(
        &mut self,
        wanted: &str,
        range: &Range<Data>,
        marks: &BTreeMap<u32, RowMark>,
        notes: bool,
    ) -> Result<(), ExportError> {
        let name = self.sheet_name(wanted);
        let mut sheet = Worksheet::new();
        sheet.set_name(name)?;
        let formats = &mut self.formats;
        let shift: u32 = if notes { 2 } else { 0 };
        if notes {
            sheet.set_column_width(0, 12)?;
            sheet.set_column_width(1, 60)?;
            sheet.set_freeze_panes(0, 2)?;
        }
        if let (Some((top, left)), Some((bottom, right))) = (range.start(), range.end()) {
            if notes && !marks.contains_key(&(top + 1)) {
                let head = format_of(formats, None, Kind::Head);
                sheet.write_string_with_format(top, 0, "Mức độ", &head)?;
                sheet.write_string_with_format(top, 1, "Ghi chú", &head)?;
            }
            for row in top..=bottom {
                let mark = marks.get(&(row + 1));
                let fill = mark.map(|m| m.fill);
                if let (true, Some(mark)) = (notes, mark) {
                    text(&mut sheet, formats, (row, 0), &mark.level, fill, false)?;
                    text(&mut sheet, formats, (row, 1), &mark.note, fill, true)?;
                }
                for col in left..=right {
                    let at = u16::try_from(col + shift).map_err(|_| ExportError::Write)?;
                    let value = range.get_value((row, col)).unwrap_or(&Data::Empty);
                    cell(&mut sheet, formats, (row, at), value, fill)?;
                }
            }
        }
        self.workbook.push_worksheet(sheet);
        Ok(())
    }
}

type Formats = HashMap<(Option<u32>, Kind), Format>;

fn format_of(formats: &mut Formats, fill: Option<u32>, kind: Kind) -> Format {
    formats
        .entry((fill, kind))
        .or_insert_with(|| {
            let format = match kind {
                Kind::Plain => Format::new(),
                Kind::Quoted => Format::new().set_quote_prefix(),
                Kind::Date => Format::new().set_num_format("dd/mm/yyyy"),
                Kind::DateTime => Format::new().set_num_format("dd/mm/yyyy hh:mm:ss"),
                Kind::Duration => Format::new().set_num_format("[h]:mm:ss"),
                Kind::Wrapped => Format::new().set_text_wrap(),
                Kind::Head => Format::new().set_bold(),
            };
            match fill {
                Some(rgb) => format.set_background_color(rgb),
                None => format,
            }
        })
        .clone()
}

/// Text stays text: `write_string` never makes a formula or a link.
fn text(
    sheet: &mut Worksheet,
    formats: &mut Formats,
    (row, col): (u32, u16),
    value: &str,
    fill: Option<u32>,
    wrap: bool,
) -> Result<(), ExportError> {
    let kind = if value.starts_with(['=', '+', '-', '@', '\t', '\r']) {
        Kind::Quoted
    } else if wrap {
        Kind::Wrapped
    } else {
        Kind::Plain
    };
    let format = format_of(formats, fill, kind);
    sheet.write_string_with_format(row, col, value, &format)?;
    Ok(())
}

fn cell(
    sheet: &mut Worksheet,
    formats: &mut Formats,
    at: (u32, u16),
    value: &Data,
    fill: Option<u32>,
) -> Result<(), ExportError> {
    let (row, col) = at;
    let (number, kind) = match value {
        Data::Empty => {
            if fill.is_some() {
                sheet.write_blank(row, col, &format_of(formats, fill, Kind::Plain))?;
            }
            return Ok(());
        }
        Data::String(v) | Data::DateTimeIso(v) | Data::DurationIso(v) => {
            return text(sheet, formats, at, v, fill, false);
        }
        Data::Error(error) => return text(sheet, formats, at, &error.to_string(), fill, false),
        Data::Bool(v) => {
            let format = format_of(formats, fill, Kind::Plain);
            sheet.write_boolean_with_format(row, col, *v, &format)?;
            return Ok(());
        }
        // A cell of a workbook is a double, so this gives back what was read.
        #[allow(clippy::cast_precision_loss)]
        Data::Int(v) => (*v as f64, Kind::Plain),
        Data::Float(v) => (*v, Kind::Plain),
        Data::DateTime(v) if v.is_duration() => (v.as_f64(), Kind::Duration),
        Data::DateTime(v) => {
            // By its parts: a workbook may count days from 1904.
            let (year, month, day, hour, min, sec, milli) = v.to_ymd_hms_milli();
            let kind = if (hour, min, sec, milli) == (0, 0, 0, 0) {
                Kind::Date
            } else {
                Kind::DateTime
            };
            let made = ExcelDateTime::from_ymd(year, month, day)
                .and_then(|day| day.and_hms_milli(u16::from(hour), min, sec, milli));
            if let Ok(when) = made {
                let format = format_of(formats, fill, kind);
                sheet.write_datetime_with_format(row, col, &when, &format)?;
                return Ok(());
            }
            (v.as_f64(), kind)
        }
    };
    let format = format_of(formats, fill, kind);
    sheet.write_number_with_format(row, col, number, &format)?;
    Ok(())
}

/// The start of `text` that fits in `max` UTF-16 units, as Excel counts.
fn utf16_prefix(text: &str, max: usize) -> String {
    let mut used = 0;
    text.chars()
        .take_while(|c| {
            used += c.len_utf16();
            used <= max
        })
        .collect()
}

/// Joins the notes of one row, cut at [`MAX_NOTE`].
#[must_use]
pub fn join_notes(notes: &[&str]) -> String {
    let all = notes.join("\n");
    if all.encode_utf16().count() <= MAX_NOTE {
        return all;
    }
    format!("{}…", utf16_prefix(&all, MAX_NOTE))
}

/// `name` as a Windows file name: no separator, reserved character or
/// device name, so it stays in the folder the user picked.
#[must_use]
pub fn safe_file_name(name: &str) -> String {
    let clean: String = name
        .chars()
        .map(|c| {
            if "<>:\"/\\|?*".contains(c) || c.is_control() {
                '_'
            } else {
                c
            }
        })
        .take(MAX_NAME)
        .collect();
    let clean = clean.trim().trim_end_matches(['.', ' ']);
    let device = clean.split('.').next().unwrap_or("").trim().to_uppercase();
    let reserved = matches!(device.as_str(), "CON" | "PRN" | "AUX" | "NUL")
        || (device.len() == 4
            && (device.starts_with("COM") || device.starts_with("LPT"))
            && device.ends_with(|c: char| c.is_ascii_digit()));
    if clean.is_empty() || reserved {
        format!("_{clean}")
    } else {
        clean.to_string()
    }
}

/// Saves under `name.xlsx`, or `name (2).xlsx` … when taken: a file that is
/// there is never replaced.
fn save_new(folder: &Path, name: &str, bytes: &[u8]) -> Result<PathBuf, ExportError> {
    let base = safe_file_name(name);
    for n in 1..=MAX_TRIES {
        let suffix = if n == 1 {
            String::new()
        } else {
            format!(" ({n})")
        };
        let path = folder.join(format!("{base}{suffix}.xlsx"));
        let opened = std::fs::OpenOptions::new()
            .write(true)
            .create_new(true)
            .open(&path);
        let mut file = match opened {
            Ok(file) => file,
            Err(error) if error.kind() == std::io::ErrorKind::AlreadyExists => continue,
            Err(_) => return Err(ExportError::Write),
        };
        if file
            .write_all(bytes)
            .and_then(|()| file.sync_all())
            .is_err()
        {
            drop(file);
            // Only the half file made here is removed.
            let _ = std::fs::remove_file(&path);
            return Err(ExportError::Write);
        }
        return Ok(path);
    }
    Err(ExportError::Write)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_name_cannot_leave_the_folder() {
        assert_eq!(safe_file_name("..\\..\\a/b:c"), ".._.._a_b_c");
        assert_eq!(safe_file_name("Kết quả. "), "Kết quả");
        assert_eq!(safe_file_name("con"), "_con");
        assert_eq!(safe_file_name("COM1.x"), "_COM1.x");
        assert_eq!(safe_file_name(" .. "), "_");
    }

    #[test]
    fn sheet_names_are_short_and_unique() {
        let mut out = Out::new();
        let long = "Báo cáo cuối ngày 1.12.2026 bản đầy đủ";
        let first = out.sheet_name(long);
        let second = out.sheet_name(long);
        assert!(first.encode_utf16().count() <= 31 && second.encode_utf16().count() <= 31);
        assert_ne!(first, second);
        assert_eq!(out.sheet_name("a/b"), "a_b");
    }

    #[test]
    fn a_taken_name_gets_a_number() {
        let dir = tempfile::tempdir().unwrap();
        std::fs::write(dir.path().join("a.xlsx"), b"mine").unwrap();
        let path = save_new(dir.path(), "a", b"new").unwrap();
        assert_eq!(path, dir.path().join("a (2).xlsx"));
        assert_eq!(std::fs::read(dir.path().join("a.xlsx")).unwrap(), b"mine");
    }
}
