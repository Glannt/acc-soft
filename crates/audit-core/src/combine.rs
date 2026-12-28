//! "Gộp các tệp" (`table.combine`, CR-046 §3.2, §4): the files of a folder as
//! one table. An order found in several files is taken whole from one of them.
//! The same content everywhere: one copy is kept, the others go to "Đơn
//! trùng". Different content: nothing is decided here, the user picks the file.
//! No row is ever lost: the rows read are the rows kept and the duplicates.

use std::collections::{BTreeMap, BTreeSet, HashMap, HashSet};
use std::sync::Arc;

use import_engine::source_schema::{
    ColumnSpec, ColumnType, DOCUMENTS_TABLE, Layout, SALE_DATE, SourceSchema,
};
use import_engine::source_table::{
    CellValue, NamedTable, SourceRow, SourceTable, TableCell, TableIssue, TableRecord, group_of,
};
use serde::{Deserialize, Serialize};

use crate::read_files::ReadFile;
use crate::user_steps::{FileRef, UserTable};
use crate::workflow::NamedUserTable;

/// Columns the step adds. The end-of-day report and the declared columns
/// cannot be told from them otherwise, so a declaration with one is refused.
pub const FILE_NAME: &str = "ten_tep";
pub const TRANSACTION_DATE: &str = "ngay_giao_dich";
pub const REASON: &str = "ly_do";
pub const KEPT_IN: &str = "giu_o_tep";
pub const DIFFERS_IN: &str = "cot_khac";

/// A cell of a file that does not have the column: not blank, not zero.
pub const COLUMN_ABSENT: &str = "COLUMN_ABSENT";
/// Lines without an order code: not checked for duplicates.
pub const KEY_MISSING: &str = "COMBINE_KEY_MISSING";
/// Lines whose transaction date is blank or not a date.
pub const DAY_MISSING: &str = "COMBINE_DAY_MISSING";

/// Where a payment heading is in the sheet: two exports of one order differ
/// in it without the order being different.
const PLACE_IN_SHEET: &str = "payment_group_row";

/// Conflicts told with their lines; the others with their code only.
pub const MAX_DETAILED: usize = 50;
/// Lines of one order told for one file.
const MAX_DETAIL_ROWS: usize = 100;

/// What "Lấy cả thư mục" gives: the files read, in name order.
#[derive(Debug, Clone)]
pub struct FileSet {
    pub schema: SourceSchema,
    pub files: Vec<FileRef>,
    pub read: Vec<Arc<ReadFile>>,
}

/// What a duplicate is of.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(rename_all = "SCREAMING_SNAKE_CASE")]
pub enum Subject {
    /// The lines with one code.
    Order,
    /// The totals of an end-of-day report: they have no code.
    Report,
}

/// The file the user picked for one order or report, kept with the run.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Choice {
    pub subject: Subject,
    pub key: Vec<String>,
    /// SHA-256 of the file: a file changed meanwhile is another file.
    pub sha256: String,
}

/// The parameters of the step and the user's choices for this run.
#[derive(Debug, Clone, Copy)]
pub struct Spec<'a> {
    pub date_column: &'a str,
    pub keys: &'a [String],
    pub choices: &'a [Choice],
}

/// One order (or report) the user has to pick a file for. For the screen only:
/// it holds cell values and is never stored or logged.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Conflict {
    pub subject: Subject,
    pub key: Vec<String>,
    /// The day of its first line, `YYYY-MM-DD`.
    pub day: Option<String>,
    /// Labels of the columns, and whether the files differ in each; empty when
    /// only the code is told.
    pub columns: Vec<ConflictColumn>,
    pub files: Vec<ConflictFile>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct ConflictColumn {
    pub label: String,
    pub differs: bool,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ConflictFile {
    pub file_name: String,
    pub sha256: String,
    pub total: usize,
    pub rows: Vec<ConflictRow>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct ConflictRow {
    pub row: u32,
    /// Every other file has the same line, as many times.
    pub same: bool,
    /// By column; `null` = blank.
    pub cells: Vec<Option<String>>,
}

/// What the step did, kept with the run: codes, file names and counts.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Summary {
    pub files: usize,
    /// Files of the folder not read, but for those the same as one read.
    #[serde(default)]
    pub left_out: usize,
    /// Orders with a copy left out because it was the same.
    pub identical: usize,
    /// Orders and reports the user picked a file for.
    pub chosen: Vec<Chosen>,
    /// Lines without an order code.
    pub keyless: usize,
    /// Lines without a transaction date.
    pub undated: usize,
    /// Columns not declared, and the files that have them.
    pub extra: Vec<ExtraColumn>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Chosen {
    pub subject: Subject,
    pub key: Vec<String>,
    pub file_name: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ExtraColumn {
    pub label: String,
    pub files: Vec<String>,
}

#[derive(Debug, Clone)]
pub struct Combined {
    /// The combined tables, as the files give them; one for declared columns.
    pub tables: Vec<NamedUserTable>,
    pub duplicates: UserTable,
    pub summary: Summary,
}

/// Why there is no table.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Stop {
    /// The user has to pick a file for each.
    Conflicts(Vec<Conflict>),
    Code(&'static str),
}

/// Combines the files.
///
/// # Errors
///
/// [`Stop::Conflicts`] while an order differs between files and no file is
/// picked; a code when the step does not fit the declaration, or a choice does
/// not fit the files.
pub fn combine(set: &FileSet, spec: Spec<'_>) -> Result<Combined, Stop> {
    let report = matches!(set.schema.layout, Layout::KiotvietDailyReport);
    let fixed = ["document_code".to_string(), SALE_DATE.to_string()];
    let (date_column, keys) = if report {
        (SALE_DATE, fixed.as_slice())
    } else {
        (spec.date_column, spec.keys)
    };
    let mut work = Work::new(set, spec.choices);
    let mut summary = Summary {
        files: set.files.len(),
        ..Summary::default()
    };
    let mut tables = Vec::new();
    let mut duplicates = None;
    let shapes = set.read.first().map_or(&[][..], |file| &file.tables);
    for (index, shape) in shapes.iter().enumerate() {
        let mut table = work.joined(index, date_column)?;
        if !report || shape.key == DOCUMENTS_TABLE {
            summary.extra.clone_from(&table.extra);
            duplicates = Some(work.orders(&mut table, keys, &mut summary)?);
        }
        tables.push((shape, table));
    }
    if report {
        work.reports(&mut tables, &mut summary);
    }
    work.finish()?;
    let user_table = |columns: Vec<ColumnSpec>, table: SourceTable| UserTable {
        files: set.files.clone(),
        schema: set.schema.clone(),
        columns,
        table,
        group_by: Vec::new(),
        parts: Vec::new(),
    };
    // A report without its "Chứng từ" table has no orders.
    let duplicates = duplicates.unwrap_or_else(|| {
        let empty = tables
            .first()
            .map(|(_, t)| t.table.with_records(Vec::new()));
        empty.unwrap_or_else(|| unreachable!("a declaration has a table"))
    });
    let columns = tables
        .iter()
        .find(|(shape, _)| !report || shape.key == DOCUMENTS_TABLE)
        .or(tables.first())
        .map(|(_, table)| table.columns.clone())
        .unwrap_or_default();
    let told = [
        (REASON, "Lý do"),
        (KEPT_IN, "Đã giữ ở tệp"),
        (DIFFERS_IN, "Cột khác nhau"),
    ];
    let told = told.map(|(key, label)| column(key, label, ColumnType::Text));
    Ok(Combined {
        duplicates: user_table(columns.into_iter().chain(told).collect(), duplicates),
        tables: tables
            .into_iter()
            .map(|(shape, joined)| NamedUserTable {
                key: shape.key.clone(),
                name: shape.name.clone(),
                table: user_table(joined.columns, joined.table),
            })
            .collect(),
        summary,
    })
}

fn column(key: &str, label: &str, data_type: ColumnType) -> ColumnSpec {
    ColumnSpec {
        key: key.to_string(),
        label: Some(label.to_string()),
        letter: None,
        data_type,
        required: false,
    }
}

fn made(raw: Option<String>, value: CellValue) -> TableCell {
    TableCell {
        raw,
        value,
        column: String::new(),
        row: None,
    }
}

fn text_cell(text: String) -> TableCell {
    made(Some(text.clone()), CellValue::Text(text))
}

/// The lines of every file as one table, nothing left out yet.
struct Joined {
    columns: Vec<ColumnSpec>,
    table: SourceTable,
    /// By file: the columns it does not have.
    absent: Vec<HashSet<String>>,
    extra: Vec<ExtraColumn>,
}

struct Work<'a> {
    set: &'a FileSet,
    choices: BTreeMap<(Subject, &'a [String]), &'a str>,
    used: usize,
    conflicts: Vec<Conflict>,
    invalid: bool,
}

impl<'a> Work<'a> {
    fn new(set: &'a FileSet, choices: &'a [Choice]) -> Self {
        Self {
            set,
            choices: choices
                .iter()
                .map(|c| ((c.subject, c.key.as_slice()), c.sha256.as_str()))
                .collect(),
            used: 0,
            conflicts: Vec::new(),
            invalid: false,
        }
    }

    /// No open conflict, and no choice about something else.
    fn finish(self) -> Result<(), Stop> {
        if self.invalid {
            return Err(Stop::Code("COMBINE_CHOICE_INVALID"));
        }
        if !self.conflicts.is_empty() {
            return Err(Stop::Conflicts(self.conflicts));
        }
        if self.used < self.choices.len() {
            return Err(Stop::Code("COMBINE_CHOICE_INVALID"));
        }
        Ok(())
    }

    /// The file picked among `among`, if one was.
    fn chosen(&mut self, subject: Subject, key: &[String], among: &[usize]) -> Option<usize> {
        let sha256 = *self.choices.get(&(subject, key))?;
        self.used += 1;
        let file = among
            .iter()
            .copied()
            .find(|&f| self.set.files[f].sha256 == sha256);
        self.invalid |= file.is_none();
        file
    }

    fn joined(&self, index: usize, date_column: &str) -> Result<Joined, Stop> {
        let of = |file: &'a ReadFile| -> &'a NamedTable { &file.tables[index] };
        let first = of(&self.set.read[0]);
        let mut columns = first.columns.clone();
        let added = [FILE_NAME, TRANSACTION_DATE, REASON, KEPT_IN, DIFFERS_IN];
        if columns.iter().any(|c| added.contains(&c.key.as_str())) {
            return Err(Stop::Code("COMBINE_COLUMN_EXISTS"));
        }
        let mut extra: BTreeMap<String, ExtraColumn> = BTreeMap::new();
        for (file, name) in self.set.read.iter().zip(&self.set.files) {
            for spec in &file.extra {
                let found = extra.entry(spec.key.clone()).or_insert_with(|| {
                    // Its letter is of one file only.
                    columns.push(ColumnSpec {
                        letter: None,
                        ..spec.clone()
                    });
                    ExtraColumn {
                        label: spec.label.clone().unwrap_or_default(),
                        files: Vec::new(),
                    }
                });
                found.files.push(name.file_name.clone());
            }
        }
        let mut table = first.table.with_records(Vec::new());
        table.issues.clear();
        table.blank_rows = 0;
        table.filtered_rows = 0;
        let mut absent = Vec::new();
        for (number, file) in self.set.read.iter().enumerate() {
            let read = of(file);
            let mut missing: HashSet<String> = read
                .table
                .issues
                .iter()
                .filter(|issue| issue.code == "COLUMN_MISSING")
                .filter_map(|issue| issue.column.clone())
                .collect();
            let has = |key: &String| file.extra.iter().any(|c| c.key == *key);
            missing.extend(extra.keys().filter(|key| !has(key)).cloned());
            let number = u16::try_from(number).map_err(|_| Stop::Code("SOURCE_TOO_MANY_FILES"))?;
            table.append(read.table.clone(), number);
            absent.push(missing);
        }
        let mut undated = Vec::new();
        for record in &mut table.records {
            let file = usize::from(record.row.file);
            for key in &absent[file] {
                let cell = made(None, CellValue::Invalid(COLUMN_ABSENT));
                record.cells.insert(key.clone(), cell);
            }
            let name = self.set.files[file].file_name.clone();
            record.cells.insert(FILE_NAME.into(), text_cell(name));
            let day = match record.cells.get(date_column).map(|c| &c.value) {
                Some(CellValue::DateTime(at)) => {
                    let day = at.date();
                    let midnight = day.and_time(chrono::NaiveTime::MIN);
                    made(Some(day.to_string()), CellValue::DateTime(midnight))
                }
                Some(value) => made(None, value.clone()),
                None => return Err(Stop::Code("COMBINE_DATE_COLUMN_UNKNOWN")),
            };
            if !matches!(day.value, CellValue::DateTime(_)) {
                undated.push(record.row);
            }
            record.cells.insert(TRANSACTION_DATE.into(), day);
        }
        if !undated.is_empty() {
            table.issues.push(rows_issue(
                DAY_MISSING,
                undated,
                "Dòng trống hoặc sai ngày giao dịch: vẫn ở trong bảng, chưa biết thuộc ngày nào.",
            ));
        }
        columns.push(column(FILE_NAME, "Tên tệp", ColumnType::Text));
        columns.push(column(
            TRANSACTION_DATE,
            "Ngày giao dịch",
            ColumnType::DateTime,
        ));
        Ok(Joined {
            columns,
            table,
            absent,
            extra: extra.into_values().collect(),
        })
    }

    /// Takes each order from one file; gives the lines left out.
    fn orders(
        &mut self,
        joined: &mut Joined,
        keys: &[String],
        summary: &mut Summary,
    ) -> Result<SourceTable, Stop> {
        let known = |key: &String| joined.columns.iter().any(|c| c.key == *key);
        if keys.is_empty() || !keys.iter().all(known) {
            return Err(Stop::Code("COMBINE_KEY_COLUMN_UNKNOWN"));
        }
        let mut orders: HashMap<Vec<String>, BTreeMap<usize, Vec<usize>>> = HashMap::new();
        let mut keyless = Vec::new();
        for (at, record) in joined.table.records.iter().enumerate() {
            match code_of(record, keys) {
                Some(code) => orders
                    .entry(code)
                    .or_default()
                    .entry(usize::from(record.row.file))
                    .or_default()
                    .push(at),
                None => keyless.push(record.row),
            }
        }
        let mut several: Vec<_> = orders.into_iter().filter(|(_, f)| f.len() > 1).collect();
        several.sort_unstable();
        // Line → why it is left out, where the order is kept, what differs.
        let mut out: HashMap<usize, (String, usize, String)> = HashMap::new();
        for (code, by_file) in several {
            let files: Vec<usize> = by_file.keys().copied().collect();
            let differing = differing_in(joined, &by_file);
            let picked = self.chosen(Subject::Order, &code, &files);
            let (kept, reason) = if differing.is_empty() {
                // More columns first, then the file first by name.
                let fewest = files
                    .iter()
                    .copied()
                    .min_by_key(|&file| (joined.absent[file].len(), file));
                summary.identical += 1;
                (fewest, "Giống hệt, đã bỏ".to_string())
            } else if let Some(file) = picked {
                let name = &self.set.files[file].file_name;
                summary.chosen.push(Chosen {
                    subject: Subject::Order,
                    key: code,
                    file_name: name.clone(),
                });
                (Some(file), format!("Khác nội dung, bạn chọn {name}"))
            } else {
                let conflict = self.conflict(Subject::Order, code, joined, &by_file, &differing);
                self.conflicts.push(conflict);
                continue;
            };
            let kept = kept.unwrap_or(files[0]);
            let labels = labels_of(&joined.columns, &differing);
            for at in by_file
                .iter()
                .filter(|(file, _)| **file != kept)
                .flat_map(|(_, rows)| rows)
            {
                out.insert(*at, (reason.clone(), kept, labels.clone()));
            }
        }
        let mut left_out = Vec::new();
        let mut stay = Vec::with_capacity(joined.table.records.len() - out.len());
        for (at, mut record) in std::mem::take(&mut joined.table.records)
            .into_iter()
            .enumerate()
        {
            let Some((reason, kept, labels)) = out.remove(&at) else {
                stay.push(record);
                continue;
            };
            let kept = self.set.files[kept].file_name.clone();
            let differs = if labels.is_empty() {
                made(None, CellValue::Missing)
            } else {
                text_cell(labels)
            };
            record.cells.insert(REASON.into(), text_cell(reason));
            record.cells.insert(KEPT_IN.into(), text_cell(kept));
            record.cells.insert(DIFFERS_IN.into(), differs);
            left_out.push(record);
        }
        joined.table.records = stay;
        summary.keyless = keyless.len();
        let undated =
            |r: &&TableRecord| !matches!(r.cells[TRANSACTION_DATE].value, CellValue::DateTime(_));
        summary.undated = joined.table.records.iter().filter(undated).count();
        if !keyless.is_empty() {
            joined.table.issues.push(rows_issue(
                KEY_MISSING,
                keyless,
                "Dòng trống mã đơn: vẫn ở trong bảng, chưa xét trùng được.",
            ));
        }
        let mut duplicates = joined.table.with_records(left_out);
        duplicates.issues.clear();
        Ok(duplicates)
    }

    /// The totals of a report have no code: two reports of one branch and day
    /// are compared whole, and one gives every total.
    fn reports(&mut self, tables: &mut [(&NamedTable, Joined)], summary: &mut Summary) {
        let mut same: BTreeMap<Vec<String>, Vec<usize>> = BTreeMap::new();
        for (file, read) in self.set.read.iter().enumerate() {
            if let Some(report) = &read.report {
                same.entry(report.clone()).or_default().push(file);
            }
        }
        let is_total = |shape: &NamedTable| shape.key != DOCUMENTS_TABLE;
        let mut dropped = HashSet::new();
        for (key, files) in same.into_iter().filter(|(_, files)| files.len() > 1) {
            let mut conflict = None;
            for (_, joined) in tables.iter().filter(|(shape, _)| is_total(shape)) {
                let mut by_file: BTreeMap<usize, Vec<usize>> =
                    files.iter().map(|&file| (file, Vec::new())).collect();
                for (at, record) in joined.table.records.iter().enumerate() {
                    if let Some(rows) = by_file.get_mut(&usize::from(record.row.file)) {
                        rows.push(at);
                    }
                }
                let differing = differing_in(joined, &by_file);
                if !differing.is_empty() {
                    let report = Subject::Report;
                    conflict =
                        Some(self.conflict(report, key.clone(), joined, &by_file, &differing));
                    break;
                }
            }
            let kept = match (conflict, self.chosen(Subject::Report, &key, &files)) {
                (None, _) => files[0],
                (Some(_), Some(file)) => {
                    summary.chosen.push(Chosen {
                        subject: Subject::Report,
                        key,
                        file_name: self.set.files[file].file_name.clone(),
                    });
                    file
                }
                (Some(conflict), None) => {
                    self.conflicts.push(conflict);
                    continue;
                }
            };
            dropped.extend(files.into_iter().filter(|&file| file != kept));
        }
        for (_, joined) in tables.iter_mut().filter(|(shape, _)| is_total(shape)) {
            let records = &mut joined.table.records;
            records.retain(|r| !dropped.contains(&usize::from(r.row.file)));
        }
    }

    fn conflict(
        &self,
        subject: Subject,
        key: Vec<String>,
        joined: &Joined,
        by_file: &BTreeMap<usize, Vec<usize>>,
        differing: &BTreeSet<usize>,
    ) -> Conflict {
        let detailed = self.conflicts.len() < MAX_DETAILED;
        let shown: Vec<usize> = (0..joined.columns.len())
            .filter(|&c| joined.columns[c].key != FILE_NAME)
            .filter(|_| detailed)
            .collect();
        let differs: Vec<usize> = differing.iter().copied().collect();
        let line = |at: usize| content(&joined.table.records[at], &joined.columns, &differs);
        let mut repeats: BTreeMap<usize, HashMap<Vec<String>, usize>> = BTreeMap::new();
        for (&file, rows) in by_file {
            let lines = repeats.entry(file).or_default();
            for &at in rows {
                *lines.entry(line(at)).or_default() += 1;
            }
        }
        // The lines that differ first, so a long order shows them too.
        let ordered = |rows: &[usize]| {
            let mut seen: HashMap<Vec<String>, usize> = HashMap::new();
            let mut lines: Vec<(bool, usize)> = rows
                .iter()
                .map(|&at| {
                    let content = line(at);
                    let nth = seen.entry(content.clone()).or_default();
                    *nth += 1;
                    let has = |lines: &HashMap<_, usize>| lines.get(&content) >= Some(&*nth);
                    (repeats.values().all(has), at)
                })
                .collect();
            lines.sort_by_key(|(same, _)| *same);
            lines
        };
        let first = by_file.values().flatten().min();
        let day = first.and_then(|&at| {
            let cell = joined.table.records[at].cells.get(TRANSACTION_DATE)?;
            matches!(cell.value, CellValue::DateTime(_)).then(|| cell.raw.clone())?
        });
        Conflict {
            subject,
            key,
            day,
            columns: shown
                .iter()
                .map(|&c| ConflictColumn {
                    label: label_of(&joined.columns[c]),
                    differs: differing.contains(&c),
                })
                .collect(),
            files: by_file
                .iter()
                .map(|(&file, rows)| ConflictFile {
                    file_name: self.set.files[file].file_name.clone(),
                    sha256: self.set.files[file].sha256.clone(),
                    total: rows.len(),
                    rows: ordered(rows)
                        .into_iter()
                        .take(if detailed { MAX_DETAIL_ROWS } else { 0 })
                        .map(|(same, at)| {
                            let record = &joined.table.records[at];
                            let cell = |c: &usize| shown_text(record, &joined.columns[*c].key);
                            ConflictRow {
                                row: record.row.row,
                                same,
                                cells: shown.iter().map(cell).collect(),
                            }
                        })
                        .collect(),
                })
                .collect(),
        }
    }
}

/// The columns in which some two files of `by_file` differ, compared only
/// where both have the column. Lines are compared as a set with repeats:
/// their order says nothing, how often a line repeats does.
fn differing_in(joined: &Joined, by_file: &BTreeMap<usize, Vec<usize>>) -> BTreeSet<usize> {
    let compared: Vec<usize> = (0..joined.columns.len())
        .filter(|&c| {
            let key = joined.columns[c].key.as_str();
            ![FILE_NAME, TRANSACTION_DATE, PLACE_IN_SHEET].contains(&key)
        })
        .collect();
    let files: Vec<usize> = by_file.keys().copied().collect();
    let mut differing = BTreeSet::new();
    for (i, &a) in files.iter().enumerate() {
        for &b in &files[i + 1..] {
            let has = |file: usize, c: usize| !joined.absent[file].contains(&joined.columns[c].key);
            let both: Vec<usize> = compared
                .iter()
                .copied()
                .filter(|&c| has(a, c) && has(b, c))
                .collect();
            let lines = |file: usize, columns: &[usize]| {
                let rows = by_file[&file].iter();
                let mut lines: Vec<_> = rows
                    .map(|&at| content(&joined.table.records[at], &joined.columns, columns))
                    .collect();
                lines.sort_unstable();
                lines
            };
            if lines(a, &both) == lines(b, &both) {
                continue;
            }
            let before = differing.len();
            differing.extend(both.iter().filter(|&&c| lines(a, &[c]) != lines(b, &[c])));
            if differing.len() == before {
                // The same values, paired differently on the lines.
                differing.extend(both);
            }
        }
    }
    differing
}

/// What tells the line's order: as read, but a date by its value, which one
/// file may hold as text and another as a date. `None` when a part is blank.
fn code_of(record: &TableRecord, keys: &[String]) -> Option<Vec<String>> {
    let of = |key: &String| match &record.cells.get(key)?.value {
        CellValue::DateTime(at) if at.time() == chrono::NaiveTime::MIN => {
            Some(at.date().to_string())
        }
        CellValue::DateTime(at) => Some(at.to_string()),
        _ => group_of(record, std::slice::from_ref(key))?
            .pop()
            .filter(|code| !code.is_empty()),
    };
    keys.iter().map(of).collect()
}

fn label_of(column: &ColumnSpec) -> String {
    column.label.clone().unwrap_or_else(|| column.key.clone())
}

fn labels_of(columns: &[ColumnSpec], at: &BTreeSet<usize>) -> String {
    let labels: Vec<String> = at.iter().map(|&c| label_of(&columns[c])).collect();
    labels.join(", ")
}

/// A line's values in `at`, to compare: typed, and as read where the value
/// does not fit its type.
fn content(record: &TableRecord, columns: &[ColumnSpec], at: &[usize]) -> Vec<String> {
    at.iter()
        .map(|&c| match record.cells.get(&columns[c].key) {
            Some(cell) if matches!(cell.value, CellValue::Invalid(_)) => format!("!{:?}", cell.raw),
            Some(cell) => format!("{:?}", cell.value),
            None => String::new(),
        })
        .collect()
}

fn shown_text(record: &TableRecord, key: &str) -> Option<String> {
    let cell = record.cells.get(key)?;
    match &cell.value {
        CellValue::DateTime(at) => Some(at.format("%d/%m/%Y %H:%M:%S").to_string()),
        CellValue::Invalid(COLUMN_ABSENT) => Some("tệp không có cột này".to_string()),
        _ => cell.raw.clone(),
    }
}

fn rows_issue(code: &'static str, rows: Vec<SourceRow>, message: &str) -> TableIssue {
    TableIssue {
        code,
        blocking: false,
        column: None,
        rows,
        message: message.to_string(),
        values: Vec::new(),
    }
}
