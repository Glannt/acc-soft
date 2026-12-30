//! Results of the user-defined steps (CR-002, ADR-012 §5, WF-078): what a
//! "Tệp Excel" read, the reconciliation table built from two of them, and
//! the findings and per-record outcomes of a "Kiểm tra" step.
//!
//! Pure functions: no database, no files. Each finding and outcome carries
//! the definition version (key, version, SHA-256) and the file, sheet and
//! rows it came from, so a stored result traces back to its source. These
//! are personal settings checked by the user (Q-4), labelled
//! [`USER_DEFINED`], not accountant-approved rules.

use std::cmp::Ordering;
use std::collections::{BTreeMap, BTreeSet, HashSet};

use chrono::{NaiveDate, NaiveTime};
use import_engine::profile::ProfileError;
use import_engine::source_schema::{ColumnSpec, ColumnType, SourceSchema};
use import_engine::source_table::{
    CellValue, SourceRow, SourceTable, TableCell, TableIssue, TableRecord, group_of,
};
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};

use crate::criteria::{self, Classification, CriteriaSet, Outcome, Placed, RecordResult, Truth};
use crate::definition_store::DefinitionKind;
use crate::finding::{Finding, Severity};
use crate::reconcile_tables::{
    Aggregation, BlankAs, Presence, ReconcileSet, ReconcileTable, Term, add_values, order_values,
    side_value,
};

/// `evidence.origin` of a finding made by a user-defined check.
pub const USER_DEFINED: &str = "USER_DEFINED";

/// The exact definition version a step used.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct DefRef {
    pub key: String,
    pub version: i64,
    pub sha256: String,
}

/// A file read through a schema.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct FileRef {
    pub file_name: String,
    pub sha256: String,
    pub sheet: String,
    pub schema: DefRef,
}

/// The names of the files, once each, for display.
#[must_use]
pub fn file_names(files: &[FileRef]) -> String {
    distinct(files.iter().map(|f| f.file_name.as_str()))
}

/// The sheets of the files, once each, for display.
#[must_use]
pub fn sheet_names(files: &[FileRef]) -> String {
    distinct(files.iter().map(|f| f.sheet.as_str()))
}

fn distinct<'a>(names: impl Iterator<Item = &'a str>) -> String {
    let mut seen: Vec<&str> = Vec::new();
    for name in names {
        if !seen.contains(&name) {
            seen.push(name);
        }
    }
    // A month of files would not fit where the names are shown.
    if seen.len() > 3 {
        return format!("{} + {} tệp khác", seen[0], seen.len() - 1);
    }
    seen.join(" + ")
}

/// What a "Tệp Excel", "Lọc bảng" or "Gom nhóm" step gives.
#[derive(Debug, Clone)]
pub struct UserTable {
    /// The files read, at least one; [`SourceRow::file`] is a position here.
    pub files: Vec<FileRef>,
    /// The schema the file was read with (its name names the file in messages).
    pub schema: SourceSchema,
    /// The table's columns: the file's, or what a "Lọc bảng" kept or a
    /// "Gom nhóm" made.
    pub columns: Vec<ColumnSpec>,
    pub table: SourceTable,
    /// The columns a "Gom nhóm" step grouped by (each record is a group);
    /// empty for a table of lines.
    pub group_by: Vec<String>,
    /// CR-044 §4: the name of each table a "Ghép bảng" step joined, one per
    /// [`TableRecord::parts`]; empty for other tables.
    pub parts: Vec<String>,
}

/// CR-023 "Lọc bảng": what to keep of a table.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TableFilter {
    /// Column keys to keep.
    pub columns: Vec<String>,
    /// Keep only lines whose cell in this column, as read (spaces around
    /// and case ignored), is one of these values.
    pub rows: Option<(String, Vec<String>)>,
    /// CR-046 §3.3: keep only lines whose date in this column is in the days.
    pub days: Option<(String, DayRange)>,
}

/// Days a run is asked for, both ends in it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct DayRange {
    pub from: NaiveDate,
    pub to: NaiveDate,
}

/// What a "Lọc dòng" step kept, and what its range of days left out.
#[derive(Debug, Clone)]
pub struct Filtered {
    pub table: UserTable,
    /// Only with [`TableFilter::days`].
    pub by_day: Option<ByDay>,
}

/// The lines a range of days left out, with every column of the input.
#[derive(Debug, Clone)]
pub struct ByDay {
    /// The first `shown` lines before or after the range, and how many there are.
    pub outside: UserTable,
    pub outside_count: usize,
    /// Lines with no date or a wrong one: in no range, so all are kept to be told.
    pub undated: UserTable,
    /// The first and the last day of the input.
    pub first: Option<NaiveDate>,
    pub last: Option<NaiveDate>,
}

fn unknown_column(key: &str) -> ProfileError {
    ProfileError::new(
        "FILTER_COLUMN_UNKNOWN",
        format!("Bảng vào không có cột “{key}” (hoặc một bước trước đã bỏ cột này)."),
    )
}

/// Applies a "Lọc bảng" step: picks columns and lines, never changes a
/// value; every kept line keeps its row (provenance, AGENTS.md §6.2). Lines
/// left out are counted in `filtered_rows`, never hidden.
///
/// # Errors
///
/// `FILTER_COLUMN_UNKNOWN` for a column the table does not have;
/// `FILTER_RANGE_COLUMN_INVALID` for days of a column that holds no dates.
pub fn filter_table(
    input: &UserTable,
    filter: &TableFilter,
    shown: usize,
) -> Result<Filtered, ProfileError> {
    let known = |key: &str| input.columns.iter().any(|c| c.key == key);
    if let Some(key) = filter.columns.iter().find(|key| !known(key)) {
        return Err(unknown_column(key));
    }
    let wanted = match &filter.rows {
        Some((column, _)) if !known(column) => return Err(unknown_column(column)),
        Some((column, values)) => {
            let values: Vec<String> = values.iter().map(|v| v.trim().to_lowercase()).collect();
            Some((column, values))
        }
        None => None,
    };
    let kept = |record: &&TableRecord| {
        wanted.as_ref().is_none_or(|(column, values)| {
            record
                .cells
                .get(*column)
                .and_then(|cell| cell.raw.as_deref())
                .is_some_and(|raw| values.contains(&raw.trim().to_lowercase()))
        })
    };
    if let Some((column, _)) = &filter.days {
        let of = input.columns.iter().find(|c| c.key == *column);
        match of.map(|c| c.data_type) {
            None => return Err(unknown_column(column)),
            Some(ColumnType::DateTime) => {}
            Some(_) => {
                return Err(ProfileError::new(
                    "FILTER_RANGE_COLUMN_INVALID",
                    format!("Cột “{column}” không phải cột ngày."),
                ));
            }
        }
    }
    let mut lines: Vec<&TableRecord> = input.table.records.iter().filter(kept).collect();
    let by_day = filter
        .days
        .as_ref()
        .map(|(column, range)| take_days(input, &mut lines, column, *range, shown));
    // Only what is kept is copied: the input stays in use by other steps.
    let records: Vec<TableRecord> = lines
        .into_iter()
        .map(|record| TableRecord {
            row: record.row,
            cells: record
                .cells
                .iter()
                .filter(|(key, _)| filter.columns.contains(key))
                .map(|(key, cell)| (key.clone(), cell.clone()))
                .collect(),
            group_rows: record.group_rows.clone(),
            parts: record.parts.clone(),
        })
        .collect();
    let table = UserTable {
        files: input.files.clone(),
        schema: input.schema.clone(),
        columns: input
            .columns
            .iter()
            .filter(|c| filter.columns.contains(&c.key))
            .cloned()
            .collect(),
        table: SourceTable {
            filtered_rows: input.table.filtered_rows + input.table.records.len() - records.len(),
            ..input.table.with_records(records)
        },
        group_by: input.group_by.clone(),
        parts: input.parts.clone(),
    };
    Ok(Filtered { table, by_day })
}

/// Leaves in `lines` those of the range, by the calendar day of the date as
/// read (files give Vietnam-local times), and gives the others.
fn take_days(
    input: &UserTable,
    lines: &mut Vec<&TableRecord>,
    column: &str,
    range: DayRange,
    shown: usize,
) -> ByDay {
    let (mut outside, mut outside_count, mut undated) = (Vec::new(), 0, Vec::new());
    let day_of = |record: &TableRecord| match record.cells.get(column).map(|cell| &cell.value) {
        Some(CellValue::DateTime(at)) => Some(at.date()),
        _ => None,
    };
    let days = || input.table.records.iter().filter_map(day_of);
    lines.retain(|record| {
        let Some(day) = day_of(record) else {
            undated.push((*record).clone());
            return false;
        };
        let inside = range.from <= day && day <= range.to;
        if !inside {
            outside_count += 1;
            if outside.len() < shown {
                outside.push((*record).clone());
            }
        }
        inside
    });
    let table = |records| UserTable {
        table: SourceTable {
            issues: Vec::new(),
            filtered_rows: 0,
            ..input.table.with_records(records)
        },
        files: input.files.clone(),
        schema: input.schema.clone(),
        columns: input.columns.clone(),
        group_by: input.group_by.clone(),
        parts: input.parts.clone(),
    };
    ByDay {
        outside: table(outside),
        outside_count,
        undated: table(undated),
        first: days().min(),
        last: days().max(),
    }
}

/// CR-027 "Gom nhóm": like SQL `GROUP BY`. Lines with the same values in
/// `by` become one record; each other column kept is taken once, summed or
/// joined, as the user chose. Columns in none of the lists are left out.
/// Its fields are named as the step parameters.
#[derive(Debug, Clone, PartialEq, Eq, Default, Deserialize)]
#[serde(default)]
pub struct TableGroup {
    #[serde(rename = "group_by")]
    pub by: Vec<String>,
    /// Taken once: the value of the whole group (e.g. Tổng tiền hàng).
    pub once: Vec<String>,
    /// Summed over the group's lines (Tiền / Số lượng only).
    pub sum: Vec<String>,
    /// Text of the lines, distinct values joined with ", " (Chữ / Mã only).
    pub join: Vec<String>,
    /// CR-046 §3.5: smallest and largest value of the lines (Tiền, Số lượng,
    /// Ngày giờ), each a column of its own beside what the lists above take.
    pub min: Vec<String>,
    pub max: Vec<String>,
    /// Adds the number of lines of the group as [`COUNT_KEY`].
    pub count: Option<CountOf>,
    /// Columns of `by` grouped by calendar day or month, not by the exact time.
    pub by_day: Vec<String>,
    pub by_month: Vec<String>,
    /// CR-046 §3.5 "Tách thành cột".
    pub split: Option<Split>,
}

/// One column per listed value of `column` (TM, CK…), like the columns of a
/// `PivotTable`, and one for every other value. The values are the user's, so
/// the next steps know the columns before a run.
#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
pub struct Split {
    pub column: String,
    pub values: Vec<SplitValue>,
    pub how: SplitHow,
    /// The column summed; set for a sum.
    #[serde(default)]
    pub measure: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
pub struct SplitValue {
    pub id: String,
    pub value: String,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum SplitHow {
    Sum,
    Count,
}

/// Name of the column for values the user did not list (Q-47.3).
pub const SPLIT_OTHER: &str = "Ngoài danh sách";
/// Most unlisted values named to the user.
const MAX_OTHER_VALUES: usize = 50;

impl Split {
    /// Keys and names of the columns made: the listed values, then the rest.
    fn made(&self) -> impl Iterator<Item = (String, &str)> {
        self.values
            .iter()
            .map(|v| (format!("split_{}", v.id), v.value.trim()))
            .chain([("split_other".to_string(), SPLIT_OTHER)])
    }

    /// Which made column a line belongs to; `None` when its value is blank or
    /// unreadable.
    fn place(&self, record: &TableRecord) -> Option<usize> {
        let cell = record.cells.get(&self.column)?;
        let CellValue::Text(text) = &cell.value else {
            return None;
        };
        let text = text.trim().to_lowercase();
        let at = self
            .values
            .iter()
            .position(|v| v.value.trim().to_lowercase() == text);
        Some(at.unwrap_or(self.values.len()))
    }

    /// The made cells of one group. No line for a value: blank, not 0. A line
    /// that cannot be placed could belong to any of them, so none is known. A
    /// line without its amount makes its column invalid, never blank: a blank
    /// may be counted as 0 by a later step.
    fn cells(&self, lines: &[&TableRecord], columns: &[ColumnSpec]) -> Vec<TableCell> {
        let mut placed: Vec<Vec<&TableRecord>> = vec![Vec::new(); self.values.len() + 1];
        for line in lines {
            let Some(at) = self.place(line) else {
                return vec![made(CellValue::Invalid("SPLIT_VALUE_MISSING")); placed.len()];
            };
            placed[at].push(line);
        }
        placed
            .iter()
            .map(|lines| {
                made(match (&self.measure, self.how) {
                    _ if lines.is_empty() => CellValue::Missing,
                    (Some(measure), SplitHow::Sum) => {
                        let term = Term {
                            column: measure.clone(),
                            negate: false,
                        };
                        match side_value(
                            lines,
                            &[term],
                            columns,
                            Aggregation::SumByKey,
                            BlankAs::Unknown,
                        ) {
                            CellValue::Missing => CellValue::Invalid("SPLIT_AMOUNT_MISSING"),
                            value => value,
                        }
                    }
                    _ => CellValue::Decimal(lines.len().to_string()),
                })
            })
            .collect()
    }

    fn validate(&self, columns: &[ColumnSpec], errors: &mut Vec<ProfileError>) {
        let mut check = |key: &str, allowed: &[ColumnType], what: &str| match columns
            .iter()
            .find(|c| c.key == key)
        {
            None => errors.push(unknown_column(key)),
            Some(c) if !allowed.contains(&c.data_type) => errors.push(ProfileError::new(
                "GROUP_SPLIT_TYPE",
                format!("Tách thành cột: cột “{key}” phải là {what}."),
            )),
            Some(_) => {}
        };
        check(
            &self.column,
            &[ColumnType::Text, ColumnType::Code],
            "Chữ hoặc Mã",
        );
        match (&self.measure, self.how) {
            (Some(measure), SplitHow::Sum) => check(
                measure,
                &[ColumnType::Money, ColumnType::Quantity],
                "Tiền hoặc Số lượng",
            ),
            (None, SplitHow::Count) => {}
            _ => errors.push(ProfileError::new(
                "GROUP_SPLIT_INVALID",
                "Tách thành cột: cộng dồn cần một cột số, đếm thì không.".to_string(),
            )),
        }
    }

    /// The lines whose value is not listed, and those values once each.
    fn others(&self, records: &[TableRecord]) -> Option<TableIssue> {
        let mut rows = Vec::new();
        let mut values: Vec<String> = Vec::new();
        for record in records {
            if self.place(record) != Some(self.values.len()) {
                continue;
            }
            rows.extend(record.source_rows());
            if let Some(CellValue::Text(text)) = record.cells.get(&self.column).map(|c| &c.value) {
                let text = text.trim();
                if values.len() < MAX_OTHER_VALUES
                    && !values
                        .iter()
                        .any(|v| v.to_lowercase() == text.to_lowercase())
                {
                    values.push(text.to_string());
                }
            }
        }
        (!rows.is_empty()).then(|| TableIssue {
            code: "GROUP_SPLIT_OTHER",
            blocking: false,
            column: Some(self.column.clone()),
            rows,
            message: format!("Giá trị ngoài danh sách, đã vào cột “{SPLIT_OTHER}”"),
            values,
        })
    }
}

/// What a "Gom dòng" step counts.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum CountOf {
    Lines,
}

pub const MAX_GROUP_BY: usize = 5;
/// Key of the counted lines.
pub const COUNT_KEY: &str = "row_count";
/// What joined values are separated by.
pub const JOIN_SEPARATOR: &str = ", ";

/// A value made from several lines: no column letter of its own; its source
/// is the group's rows.
pub(crate) fn made(value: CellValue) -> TableCell {
    let raw = match &value {
        CellValue::Money(amount) => Some(amount.to_string()),
        CellValue::Decimal(text) | CellValue::Text(text) => Some(text.clone()),
        CellValue::DateTime(at) => Some(at.format("%d/%m/%Y %H:%M:%S").to_string()),
        CellValue::Missing | CellValue::Invalid(_) => None,
    };
    TableCell {
        raw,
        value,
        column: String::new(),
        row: None,
    }
}

/// The value taken once for a group: the first non-blank cell, or
/// `GROUP_VALUE_MISMATCH` when the lines disagree (not enough data).
fn once_cell(lines: &[&TableRecord], key: &str) -> TableCell {
    let cells: Vec<(&TableCell, SourceRow)> = lines
        .iter()
        .filter_map(|r| r.cells.get(key).map(|c| (c, r.row)))
        .collect();
    let present: Vec<&(&TableCell, SourceRow)> = cells
        .iter()
        .filter(|(c, _)| !matches!(c.value, CellValue::Missing))
        .collect();
    match present.first() {
        None => cells
            .first()
            .map_or_else(|| made(CellValue::Missing), |(c, _)| (*c).clone()),
        Some((first, _)) if present.iter().any(|(c, _)| c.value != first.value) => {
            made(CellValue::Invalid("GROUP_VALUE_MISMATCH"))
        }
        Some((first, row)) => {
            let mut cell = (*first).clone();
            if cell.row.is_none() && *row != lines[0].row {
                cell.row = Some(*row);
            }
            cell
        }
    }
}

/// The cell with the smallest (`Less`) or largest (`Greater`) value, with its
/// own source row. One blank or invalid line makes it unknown, as for a sum.
fn extreme_cell(lines: &[&TableRecord], key: &str, wanted: Ordering) -> TableCell {
    let mut best: Option<(&TableCell, SourceRow)> = None;
    for line in lines {
        let Some(cell) = line.cells.get(key) else {
            return made(CellValue::Missing);
        };
        match (&cell.value, best) {
            (CellValue::Missing, _) => return made(CellValue::Missing),
            (CellValue::Invalid(code), _) => return made(CellValue::Invalid(code)),
            (_, None) => best = Some((cell, line.row)),
            (value, Some((so_far, _))) => match order_values(value, &so_far.value) {
                Some(order) if order == wanted => best = Some((cell, line.row)),
                Some(_) => {}
                None => return made(CellValue::Invalid("NOT_COMPARABLE")),
            },
        }
    }
    best.map_or_else(
        || made(CellValue::Missing),
        |(cell, row)| {
            let mut cell = cell.clone();
            if cell.row.is_none() && row != lines[0].row {
                cell.row = Some(row);
            }
            cell
        },
    )
}

/// Distinct texts of the lines, in order, joined; blank lines are skipped,
/// all blank = blank; an invalid cell makes the value invalid.
fn joined(lines: &[&TableRecord], key: &str) -> CellValue {
    let mut texts: Vec<&str> = Vec::new();
    for line in lines {
        match line.cells.get(key).map(|c| &c.value) {
            None | Some(CellValue::Missing) => {}
            Some(CellValue::Text(text)) => {
                if !texts.contains(&text.as_str()) {
                    texts.push(text);
                }
            }
            Some(CellValue::Invalid(code)) => return CellValue::Invalid(code),
            Some(_) => return CellValue::Invalid("NOT_TEXT"),
        }
    }
    if texts.is_empty() {
        CellValue::Missing
    } else {
        CellValue::Text(texts.join(JOIN_SEPARATOR))
    }
}

fn made_column(key: String, label: String, data_type: ColumnType) -> ColumnSpec {
    ColumnSpec {
        key,
        label: Some(label),
        letter: None,
        data_type,
        required: false,
    }
}

impl TableGroup {
    /// Checks the step against the input columns.
    ///
    /// # Errors
    ///
    /// Every problem found, each with a stable code.
    pub fn validate(&self, columns: &[ColumnSpec]) -> Result<(), Vec<ProfileError>> {
        let mut errors = Vec::new();
        if self.by.is_empty() || self.by.len() > MAX_GROUP_BY {
            errors.push(ProfileError::new(
                "GROUP_BY_INVALID",
                format!("Chọn 1–{MAX_GROUP_BY} cột để nhóm theo."),
            ));
        }
        for key in self.by_day.iter().chain(&self.by_month) {
            let date = columns
                .iter()
                .any(|c| &c.key == key && c.data_type == ColumnType::DateTime);
            if !date
                || !self.by.contains(key)
                || (self.by_day.contains(key) && self.by_month.contains(key))
            {
                errors.push(ProfileError::new(
                    "GROUP_DATE_UNIT",
                    format!(
                        "Cột “{key}”: chỉ gom theo ngày hoặc theo tháng cho cột Ngày giờ đang “Nhóm theo”."
                    ),
                ));
            }
        }
        for key in self.min.iter().chain(&self.max) {
            match columns.iter().find(|c| &c.key == key) {
                None => errors.push(unknown_column(key)),
                Some(c)
                    if !matches!(
                        c.data_type,
                        ColumnType::Money | ColumnType::Quantity | ColumnType::DateTime
                    ) || self.by.contains(key) =>
                {
                    errors.push(ProfileError::new(
                        "GROUP_EXTREME_TYPE",
                        format!(
                            "Cột “{key}”: chỉ lấy nhỏ nhất, lớn nhất được cột Tiền, Số lượng hoặc Ngày giờ không dùng để nhóm."
                        ),
                    ));
                }
                Some(_) => {}
            }
        }
        let mut seen = BTreeSet::new();
        // `Some(true)`: summed, `Some(false)`: joined.
        let lists = [
            (&self.by, None),
            (&self.once, None),
            (&self.sum, Some(true)),
            (&self.join, Some(false)),
        ];
        for (list, how) in lists {
            for key in list {
                let Some(column) = columns.iter().find(|c| &c.key == key) else {
                    errors.push(unknown_column(key));
                    continue;
                };
                if !seen.insert(key.as_str()) {
                    errors.push(ProfileError::new(
                        "GROUP_COLUMN_TWICE",
                        format!("Cột “{key}” được chọn hai lần."),
                    ));
                }
                let fits = match how {
                    Some(true) => {
                        matches!(column.data_type, ColumnType::Money | ColumnType::Quantity)
                    }
                    Some(false) => matches!(column.data_type, ColumnType::Text | ColumnType::Code),
                    None => true,
                };
                if !fits {
                    let (code, what) = if how == Some(true) {
                        ("GROUP_SUM_TYPE", "cộng dồn được cột Tiền hoặc Số lượng")
                    } else {
                        ("GROUP_JOIN_TYPE", "gộp chữ được cột Chữ hoặc Mã")
                    };
                    errors.push(ProfileError::new(code, format!("Cột “{key}”: chỉ {what}.")));
                }
            }
        }
        if let Some(split) = &self.split {
            split.validate(columns, &mut errors);
        }
        let mut keys = BTreeSet::new();
        for column in self.columns(columns) {
            if !keys.insert(column.key.clone()) {
                errors.push(ProfileError::new(
                    "GROUP_COLUMN_EXISTS",
                    format!("Hai cột ra cùng mã “{}”.", column.key),
                ));
            }
        }
        if errors.is_empty() {
            Ok(())
        } else {
            Err(errors)
        }
    }

    /// Identity of a line's group: as `group_of`, but the calendar day or
    /// month for the columns grouped so. `None`: a blank or unreadable key.
    fn group_of(&self, record: &TableRecord) -> Option<Vec<String>> {
        self.by
            .iter()
            .map(|key| match self.date_cell(record, key) {
                Some(cell) => cell.raw,
                None => group_of(record, std::slice::from_ref(key))?.pop(),
            })
            .collect()
    }

    /// The day or month a line's cell falls in; `None` for a column that is
    /// grouped by its value.
    fn date_cell(&self, record: &TableRecord, key: &str) -> Option<TableCell> {
        let day = self.by_day.iter().any(|k| k == key);
        if !day && !self.by_month.iter().any(|k| k == key) {
            return None;
        }
        let Some(CellValue::DateTime(at)) = record.cells.get(key).map(|c| &c.value) else {
            return Some(made(CellValue::Missing));
        };
        Some(if day {
            TableCell {
                raw: Some(at.format("%d/%m/%Y").to_string()),
                ..made(CellValue::DateTime(at.date().and_time(NaiveTime::MIN)))
            }
        } else {
            made(CellValue::Text(at.format("%m/%Y").to_string()))
        })
    }

    /// The cell of a column the step adds: a smallest, a largest or the count.
    fn extra_cell(&self, lines: &[&TableRecord], key: &str) -> TableCell {
        for (list, end, wanted) in [
            (&self.min, "_min", Ordering::Less),
            (&self.max, "_max", Ordering::Greater),
        ] {
            if let Some(source) = list
                .iter()
                .find(|k| key.strip_prefix(k.as_str()) == Some(end))
            {
                return extreme_cell(lines, source, wanted);
            }
        }
        made(CellValue::Decimal(lines.len().to_string()))
    }

    /// What the grouping has to tell: unlisted split values, lines in no group
    /// (`keyless`), and by column the groups without a value (`unknown`).
    fn issues(
        &self,
        lines: &[TableRecord],
        keyless: Vec<SourceRow>,
        unknown: BTreeMap<&str, Vec<SourceRow>>,
    ) -> Vec<TableIssue> {
        let mut issues: Vec<TableIssue> = self
            .split
            .iter()
            .filter_map(|split| split.others(lines))
            .collect();
        if !keyless.is_empty() {
            issues.push(TableIssue {
                code: "GROUP_KEY_MISSING",
                blocking: false,
                column: None,
                rows: keyless,
                message: if self.by_day.is_empty() && self.by_month.is_empty() {
                    "Dòng để trống ở cột nhóm theo: không xếp được vào nhóm nào."
                } else {
                    "Dòng để trống hoặc sai ngày ở cột nhóm theo: không xếp được vào nhóm nào."
                }
                .to_string(),
                values: Vec::new(),
            });
        }
        for (key, rows) in unknown {
            issues.push(TableIssue {
                code: "GROUP_VALUE_UNKNOWN",
                blocking: false,
                column: Some(key.to_string()),
                message: format!(
                    "Cột “{key}”: {} nhóm chưa đủ dữ liệu (các dòng ghi khác nhau hoặc ô không hợp lệ).",
                    rows.len()
                ),
                rows,
                values: Vec::new(),
            });
        }
        issues
    }

    fn chosen(&self, key: &str) -> bool {
        [&self.by, &self.once, &self.sum, &self.join]
            .iter()
            .any(|list| list.iter().any(|k| k == key))
    }

    /// The columns of the grouped table, in the order of the input: the
    /// chosen ones, a joined column or a month as text, each followed by its
    /// smallest and largest; then the number of lines.
    #[must_use]
    pub fn columns(&self, input: &[ColumnSpec]) -> Vec<ColumnSpec> {
        let mut out = Vec::new();
        for c in input {
            if self.chosen(&c.key) {
                let mut c = c.clone();
                if self.join.contains(&c.key) || self.by_month.contains(&c.key) {
                    c.data_type = ColumnType::Text;
                }
                out.push(c);
            }
            for (list, end, words) in [
                (&self.min, "min", "nhỏ nhất"),
                (&self.max, "max", "lớn nhất"),
            ] {
                if list.contains(&c.key) {
                    let name = c.label.as_ref().or(c.letter.as_ref()).unwrap_or(&c.key);
                    out.push(made_column(
                        format!("{}_{end}", c.key),
                        format!("{name} ({words})"),
                        c.data_type,
                    ));
                }
            }
        }
        if let Some(split) = &self.split {
            let data_type = split
                .measure
                .as_ref()
                .and_then(|key| input.iter().find(|c| &c.key == key))
                .map_or(ColumnType::Quantity, |c| c.data_type);
            out.extend(
                split
                    .made()
                    .map(|(key, name)| made_column(key, name.to_string(), data_type)),
            );
        }
        if self.count.is_some() {
            out.push(made_column(
                COUNT_KEY.to_string(),
                "Số dòng".to_string(),
                ColumnType::Quantity,
            ));
        }
        out
    }
}

/// Applies a "Gom nhóm" step (CR-027). One record per group, in order of
/// first line; each keeps every source row of its group (`group_rows`).
/// Lines with a blank in a `by` column join no group and are listed
/// (`GROUP_KEY_MISSING`), never dropped silently. Money stays whole VND,
/// quantities exact decimals; a value that cannot be made is unknown, never 0.
///
/// # Errors
///
/// The step does not fit the input columns.
pub fn group_table(
    input_columns: &[ColumnSpec],
    input: &SourceTable,
    group: &TableGroup,
) -> Result<(Vec<ColumnSpec>, SourceTable), Vec<ProfileError>> {
    group.validate(input_columns)?;
    let columns = group.columns(input_columns);
    let mut order: Vec<Vec<String>> = Vec::new();
    let mut members: BTreeMap<Vec<String>, Vec<&TableRecord>> = BTreeMap::new();
    let mut keyless = Vec::new();
    for record in &input.records {
        match group.group_of(record) {
            Some(key) => {
                if !members.contains_key(&key) {
                    order.push(key.clone());
                }
                members.entry(key).or_default().push(record);
            }
            None => keyless.extend(record.source_rows()),
        }
    }
    let mut unknown: BTreeMap<&str, Vec<SourceRow>> = BTreeMap::new();
    let records = order
        .iter()
        .map(|key| {
            let lines = &members[key];
            let first = lines[0];
            let mut cells = BTreeMap::new();
            let mut split: BTreeMap<String, TableCell> = group
                .split
                .iter()
                .flat_map(|s| {
                    s.made()
                        .map(|(key, _)| key)
                        .zip(s.cells(lines, input_columns))
                })
                .collect();
            for column in &columns {
                let key = column.key.as_str();
                let cell = if group.by.contains(&column.key) {
                    group.date_cell(first, &column.key).unwrap_or_else(|| {
                        first
                            .cells
                            .get(key)
                            .cloned()
                            .unwrap_or_else(|| made(CellValue::Missing))
                    })
                } else if group.once.iter().any(|k| k == key) {
                    once_cell(lines, key)
                } else if group.sum.iter().any(|k| k == key) {
                    let term = Term {
                        column: key.to_string(),
                        negate: false,
                    };
                    made(side_value(
                        lines,
                        &[term],
                        input_columns,
                        Aggregation::SumByKey,
                        BlankAs::Unknown,
                    ))
                } else if group.join.iter().any(|k| k == key) {
                    made(joined(lines, key))
                } else if let Some(cell) = split.remove(key) {
                    cell
                } else {
                    group.extra_cell(lines, key)
                };
                if matches!(cell.value, CellValue::Invalid(_)) {
                    unknown.entry(key).or_default().push(first.row);
                }
                cells.insert(column.key.clone(), cell);
            }
            TableRecord {
                row: first.row,
                cells,
                group_rows: rows_of(lines.iter().copied()),
                parts: Vec::new(),
            }
        })
        .collect();
    let mut table = input.with_records(records);
    table
        .issues
        .extend(group.issues(&input.records, keyless, unknown));
    Ok((columns, table))
}

/// The source rows of the records, each once: records of a "Ghép bảng" step
/// share rows.
pub(crate) fn rows_of<'a>(records: impl Iterator<Item = &'a TableRecord>) -> Vec<SourceRow> {
    let mut seen = HashSet::new();
    records
        .flat_map(TableRecord::source_rows)
        .filter(|row| seen.insert(*row))
        .collect()
}

/// CR-034: which input table a column of a total comes from.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum TotalSide {
    Left,
    Right,
}

/// CR-034 "Tính tổng": one total, the sum of its columns over every line.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct TotalSpec {
    /// Stable key of the output column.
    pub id: String,
    pub name: String,
    pub columns: Vec<TotalColumn>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct TotalColumn {
    pub side: TotalSide,
    pub column: String,
}

/// What a "Tính tổng" step gives: one record, one column per total, and the
/// lines of each table that were summed (CR-034).
#[derive(Debug, Clone)]
pub struct UserTotals {
    pub left: Vec<FileRef>,
    pub right: Option<Vec<FileRef>>,
    pub left_name: String,
    pub right_name: Option<String>,
    pub totals: Vec<TotalSpec>,
    /// One column per total: key = id, label = name, Tiền or Số lượng.
    pub columns: Vec<ColumnSpec>,
    /// Exactly one record (row 1).
    pub table: SourceTable,
    /// Every source row summed on each side.
    pub left_rows: Vec<SourceRow>,
    pub right_rows: Vec<SourceRow>,
}

impl UserTotals {
    /// The sides a total reads.
    #[must_use]
    pub fn sides_of(&self, id: &str) -> (bool, bool) {
        let columns = self
            .totals
            .iter()
            .filter(|t| t.id == id)
            .flat_map(|t| &t.columns);
        let (mut left, mut right) = (false, false);
        for c in columns {
            match c.side {
                TotalSide::Left => left = true,
                TotalSide::Right => right = true,
            }
        }
        (left, right)
    }
}

fn totals_error(code: &'static str, message: String) -> ProfileError {
    ProfileError::new(code, message)
}

/// Checks a "Tính tổng" step against its input columns; returns each total's
/// column type (Tiền or Số lượng).
fn totals_types(
    left: &UserTable,
    right: Option<&UserTable>,
    totals: &[TotalSpec],
) -> Result<Vec<ColumnType>, Vec<ProfileError>> {
    let mut errors = Vec::new();
    let mut types = Vec::new();
    for total in totals {
        let mut kind: Option<ColumnType> = None;
        for c in &total.columns {
            let table = match c.side {
                TotalSide::Left => Some(left),
                TotalSide::Right => right,
            };
            let Some(table) = table else {
                errors.push(totals_error(
                    "TOTALS_SIDE_NOT_CONNECTED",
                    format!(
                        "Tổng “{}”: lấy cột ở bảng phải nhưng chưa nối bảng phải.",
                        total.name
                    ),
                ));
                continue;
            };
            let Some(spec) = table.columns.iter().find(|s| s.key == c.column) else {
                errors.push(totals_error(
                    "TOTALS_COLUMN_UNKNOWN",
                    format!(
                        "Tổng “{}”: bảng {} không có cột “{}”.",
                        total.name, table.schema.name, c.column
                    ),
                ));
                continue;
            };
            if !matches!(spec.data_type, ColumnType::Money | ColumnType::Quantity) {
                errors.push(totals_error(
                    "TOTALS_COLUMN_TYPE",
                    format!(
                        "Tổng “{}”: cột “{}” không phải Tiền hay Số lượng.",
                        total.name, c.column
                    ),
                ));
                continue;
            }
            if kind.is_some_and(|k| k != spec.data_type) {
                errors.push(totals_error(
                    "TOTALS_MIXED_TYPE",
                    format!(
                        "Tổng “{}”: không cộng cột Tiền với cột Số lượng.",
                        total.name
                    ),
                ));
            }
            kind.get_or_insert(spec.data_type);
        }
        types.push(kind.unwrap_or(ColumnType::Money));
    }
    if errors.is_empty() {
        Ok(types)
    } else {
        Err(errors)
    }
}

/// One total of a "Tính tổng" step; an unknown total lists its rows per table.
fn total_value<'t>(
    total: &TotalSpec,
    side: &impl Fn(TotalSide) -> &'t UserTable,
    issues: &mut Vec<TableIssue>,
) -> CellValue {
    let mut value: Option<CellValue> = None;
    // Rows of the two tables never share one list.
    let mut unknown: Vec<(&UserTable, BTreeSet<SourceRow>)> = Vec::new();
    for s in [TotalSide::Left, TotalSide::Right] {
        let terms: Vec<Term> = total
            .columns
            .iter()
            .filter(|c| c.side == s)
            .map(|c| Term {
                column: c.column.clone(),
                negate: false,
            })
            .collect();
        if terms.is_empty() {
            continue;
        }
        let table = side(s);
        let records: Vec<&TableRecord> = table.table.records.iter().collect();
        let mut unknown_rows = BTreeSet::new();
        for record in &records {
            let bad = terms.iter().any(|t| {
                matches!(
                    record
                        .cells
                        .get(&t.column)
                        .map_or(&CellValue::Missing, |c| &c.value),
                    CellValue::Missing | CellValue::Invalid(_)
                )
            });
            if bad {
                unknown_rows.extend(record.source_rows());
            }
        }
        if !unknown_rows.is_empty() {
            unknown.push((table, unknown_rows));
        }
        let part = side_value(
            &records,
            &terms,
            &table.columns,
            Aggregation::SumByKey,
            BlankAs::Unknown,
        );
        value = Some(value.map_or_else(|| part.clone(), |v| add_values(&v, &part)));
    }
    let value = value.unwrap_or(CellValue::Missing);
    if matches!(value, CellValue::Missing | CellValue::Invalid(_)) {
        for (table, rows) in unknown {
            issues.push(TableIssue {
                code: "TOTALS_VALUE_UNKNOWN",
                blocking: false,
                column: Some(total.id.clone()),
                message: format!(
                    "Tổng “{}”: chưa có giá trị, bảng {} có {} dòng để trống hoặc không hợp lệ.",
                    total.name,
                    table.schema.name,
                    rows.len()
                ),
                rows: rows.into_iter().collect(),
                values: Vec::new(),
            });
        }
    }
    value
}

/// Applies a "Tính tổng" step (CR-034). Each total sums its columns over every
/// line of its tables; money stays whole VND, quantities exact decimals. A
/// blank or invalid cell leaves the total unknown and lists its rows
/// (`TOTALS_VALUE_UNKNOWN`), never 0. A table without lines sums to 0
/// (as an empty "Gom nhóm" sum) and is listed (`TOTALS_NO_ROWS`, Q-34.2).
///
/// # Errors
///
/// A column is missing, not Tiền / Số lượng, mixed, or on an unconnected side.
pub fn totals_table(
    left: &UserTable,
    right: Option<&UserTable>,
    totals: &[TotalSpec],
) -> Result<UserTotals, Vec<ProfileError>> {
    let types = totals_types(left, right, totals)?;
    let side = |s: TotalSide| match s {
        TotalSide::Left => left,
        // Checked above: a right column has a right table.
        TotalSide::Right => right.unwrap_or(left),
    };
    let mut cells = BTreeMap::new();
    let mut issues = Vec::new();
    for total in totals {
        let value = total_value(total, &side, &mut issues);
        cells.insert(total.id.clone(), made(value));
    }
    let used = |s: TotalSide| totals.iter().flat_map(|t| &t.columns).any(|c| c.side == s);
    for (s, table) in [(TotalSide::Left, Some(left)), (TotalSide::Right, right)] {
        if let Some(table) = table.filter(|t| used(s) && t.table.records.is_empty()) {
            issues.push(TableIssue {
                code: "TOTALS_NO_ROWS",
                blocking: false,
                column: None,
                rows: Vec::new(),
                message: format!(
                    "Bảng {} không có dòng nào: các tổng lấy từ bảng này bằng 0.",
                    table.schema.name
                ),
                values: Vec::new(),
            });
        }
    }
    let columns = totals
        .iter()
        .zip(types)
        .map(|(t, data_type)| ColumnSpec {
            key: t.id.clone(),
            label: Some(t.name.clone()),
            letter: None,
            data_type,
            required: false,
        })
        .collect();
    Ok(UserTotals {
        left: left.files.clone(),
        right: right.map(|r| r.files.clone()),
        left_name: left.schema.name.clone(),
        right_name: right.map(|r| r.schema.name.clone()),
        totals: totals.to_vec(),
        columns,
        table: SourceTable {
            sheet: String::new(),
            header_row: None,
            records: vec![TableRecord {
                row: 1.into(),
                cells,
                group_rows: Vec::new(),
                parts: Vec::new(),
            }],
            blank_rows: 0,
            filtered_rows: 0,
            issues,
        },
        left_rows: if used(TotalSide::Left) {
            rows_of(left.table.records.iter())
        } else {
            Vec::new()
        },
        right_rows: match right {
            Some(r) if used(TotalSide::Right) => rows_of(r.table.records.iter()),
            _ => Vec::new(),
        },
    })
}

/// CR-044 §5: the column a "Phân loại" step adds, and the class names of the
/// step, in the order of its classification.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ClassColumn {
    pub key: String,
    pub name: String,
    pub classes: Vec<String>,
}

/// The value of the added column, and the label of the branch, for a record
/// of no class.
pub const UNCLASSIFIED: &str = "Chưa phân loại";
/// The same for a record whose class cannot be decided.
pub const INSUFFICIENT: &str = "Chưa đủ dữ liệu";

/// What a "Phân loại" step makes: every record of the input is in exactly one
/// of `classes`, `unclassified` and `insufficient`, and in `all`.
#[derive(Debug, Clone)]
pub struct Classified {
    pub classes: Vec<UserTable>,
    pub unclassified: UserTable,
    pub insufficient: UserTable,
    pub all: UserTable,
}

/// Puts each record in a class and adds the class name as a Chữ column; a
/// record keeps its rows and values (AGENTS.md §6.2).
///
/// # Errors
///
/// `CLASS_COLUMN_EXISTS` when the table has a column of that key or name; the
/// classification is invalid or does not fit the columns.
pub fn classify_table(
    input: &UserTable,
    classification: &Classification,
    column: &ClassColumn,
) -> Result<Classified, Vec<ProfileError>> {
    let name = column.name.trim();
    let taken = |c: &ColumnSpec| {
        c.key == column.key
            || c.label
                .as_deref()
                .is_some_and(|label| label.trim().to_lowercase() == name.to_lowercase())
    };
    if input.columns.iter().any(taken) {
        return Err(vec![ProfileError::new(
            "CLASS_COLUMN_EXISTS",
            format!("Bảng vào đã có cột “{name}”: đặt tên khác cho cột kết quả."),
        )]);
    }
    let placed = classification.place(&input.columns, &input.table.records)?;
    let mut all = input.clone();
    all.columns.push(ColumnSpec {
        key: column.key.clone(),
        label: Some(name.to_string()),
        letter: None,
        data_type: ColumnType::Text,
        required: false,
    });
    for (record, place) in all.table.records.iter_mut().zip(&placed) {
        let class = match place {
            Placed::Class(index) => &column.classes[*index],
            Placed::Unclassified => UNCLASSIFIED,
            Placed::Insufficient => INSUFFICIENT,
        };
        let cell = made(CellValue::Text(class.to_string()));
        record.cells.insert(column.key.clone(), cell);
    }
    let branch = |wanted: Placed| {
        let records: Vec<TableRecord> = all
            .table
            .records
            .iter()
            .zip(&placed)
            .filter(|(_, place)| **place == wanted)
            .map(|(record, _)| record.clone())
            .collect();
        UserTable {
            files: all.files.clone(),
            schema: all.schema.clone(),
            columns: all.columns.clone(),
            table: SourceTable {
                sheet: all.table.sheet.clone(),
                header_row: all.table.header_row,
                blank_rows: all.table.blank_rows,
                filtered_rows: all.table.filtered_rows,
                issues: all.table.issues.clone(),
                records,
            },
            group_by: all.group_by.clone(),
            parts: all.parts.clone(),
        }
    };
    Ok(Classified {
        classes: (0..column.classes.len())
            .map(|index| branch(Placed::Class(index)))
            .collect(),
        unclassified: branch(Placed::Unclassified),
        insufficient: branch(Placed::Insufficient),
        all,
    })
}

/// Runs a criteria set on the one record of a "Tính tổng" step; a result
/// points back to every summed line of both tables.
///
/// # Errors
///
/// The set does not fit the totals' columns.
pub fn check_totals(
    node: &str,
    criteria: &DefRef,
    set: &CriteriaSet,
    input: &UserTotals,
) -> Result<(Vec<Finding>, Vec<RecordOutcome>), Vec<ProfileError>> {
    let results = criteria::evaluate(set, &input.columns, &input.table.records)?;
    let checked = results
        .into_iter()
        .map(|result| {
            let mut found = sources(&input.left, &input.left_rows);
            if let Some(right) = &input.right {
                found.extend(sources(right, &input.right_rows));
            }
            Checked {
                label: "Tổng".to_string(),
                record_ref: json!({ "totals": true }),
                sources: found,
                group: None,
                result,
            }
        })
        .collect();
    Ok(finish(
        node,
        criteria,
        &set.compiled(&input.columns),
        None,
        checked,
    ))
}

/// What a "Đối soát" step gives: the table and how it was built.
#[derive(Debug, Clone)]
pub struct UserReconciled {
    pub node: String,
    pub set: DefRef,
    pub definition: ReconcileSet,
    /// Columns a check can read on the table (Q-3).
    pub columns: Vec<ColumnSpec>,
    pub table: ReconcileTable,
    pub left: Vec<FileRef>,
    pub right: Vec<FileRef>,
    /// Schema names of the two tables, as messages name them (WF-104).
    pub left_name: String,
    pub right_name: String,
    /// CR-022: each comparison as messages name it, by comparison id.
    pub comparison_names: BTreeMap<String, String>,
}

/// One record's outcome in a check or reconcile step (`record_outcome`), with
/// its criteria for a check (`criterion_result`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RecordOutcome {
    pub node: String,
    pub kind: DefinitionKind,
    pub definition: DefRef,
    /// Where the record is: file SHA-256, sheet and rows, or the key.
    pub record_ref: Value,
    pub outcome: Outcome,
    pub severity: Option<Severity>,
    pub criteria: Vec<(String, Truth)>,
    /// A finding was made for it (its evidence has the same `node` and
    /// `record_ref`).
    pub has_finding: bool,
    /// CR-044 §5.2: the lines of a group; empty for any other record.
    pub lines: Vec<LineOutcome>,
}

/// CR-044 §5.2: one line of a group a check step judged.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LineOutcome {
    /// Its place in the table the step read.
    pub index: usize,
    pub outcome: Outcome,
    pub severity: Option<Severity>,
}

/// CR-044 §5.2: when a group of lines passes.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum GroupPass {
    /// Every line passes.
    All,
    /// At least one line passes.
    Any,
}

impl GroupPass {
    /// `NO_MATCH` = the group passes, `FULL_MATCH` = it does not (as for a
    /// line judged by rules). A line not known never decides the group alone.
    fn of(self, lines: &[RecordResult]) -> Outcome {
        let has = |outcome: Outcome| lines.iter().any(|line| line.outcome == outcome);
        let (decides, rest) = match self {
            Self::All => (Outcome::FullMatch, Outcome::NoMatch),
            Self::Any => (Outcome::NoMatch, Outcome::FullMatch),
        };
        if has(decides) {
            decides
        } else if has(Outcome::InsufficientData) {
            Outcome::InsufficientData
        } else {
            rest
        }
    }
}

/// CR-044 §5.2: a check step judges the lines with one value of `column`
/// together.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RowGroups {
    pub column: String,
    pub pass: GroupPass,
}

/// What a check step gives: its findings and the outcome of each record.
pub type Checks = (Vec<Finding>, Vec<RecordOutcome>);

/// The code a line is looked up by (e.g. Mã hóa đơn): its cell in the first
/// `CODE` column of the table; `None` when the table has none or it is blank.
#[must_use]
pub fn line_code<'a>(columns: &[ColumnSpec], record: &'a TableRecord) -> Option<&'a str> {
    let column = columns.iter().find(|c| c.data_type == ColumnType::Code)?;
    let code = record.cells.get(&column.key)?.raw.as_deref()?.trim();
    (!code.is_empty()).then_some(code)
}

/// The "Dòng" column when a result is about every line of its order.
pub(crate) const ALL_ROWS: &str = "Tất cả";

/// The rows a finding blames, for the "Dòng" column beside its code: the row
/// of a line, the failing rows of an order, or [`ALL_ROWS`] when all of them
/// fail or the finding is about the order itself. Empty for a wrong total.
#[must_use]
pub fn rows_text(evidence: &Value) -> String {
    let rows = |sources: &Value| -> Vec<u64> {
        let sources = sources.as_array().into_iter().flatten();
        sources
            .flat_map(|source| source["rows"].as_array().into_iter().flatten())
            .filter_map(Value::as_u64)
            .collect()
    };
    let listed = |rows: &[u64]| {
        let rows: Vec<String> = rows.iter().map(ToString::to_string).collect();
        rows.join(", ")
    };
    let of = &evidence["record_ref"];
    let all = rows(&evidence["sources"]);
    if all.is_empty() || of["totals"] == Value::Bool(true) {
        return String::new();
    }
    let line = evidence["criteria_set"].is_object()
        && ["group", "key", "keys"]
            .iter()
            .all(|name| of[*name].is_null());
    if line {
        return listed(&all);
    }
    let failing = rows(&evidence["row_group"]["failing_sources"]);
    if failing.is_empty() || failing.len() == all.len() {
        return ALL_ROWS.to_string();
    }
    listed(&failing)
}

/// How a record of a file is shown: its group (values of the "Gom nhóm"
/// columns), or its code and its row.
#[must_use]
pub fn record_label(result: &RecordResult, group: Option<&[String]>, code: Option<&str>) -> String {
    group.map_or_else(
        || {
            let row = result.rows.first().copied().unwrap_or(SourceRow::from(0));
            with_code(code, &format!("Dòng {row}"))
        },
        |group| group.join(" · "),
    )
}

/// `HD001 · Dòng 12`, or the row alone.
pub(crate) fn with_code(code: Option<&str>, row: &str) -> String {
    code.map_or_else(|| row.to_string(), |code| format!("{code} · {row}"))
}

/// The outcome of each row of a reconciliation table. No severity: only a
/// check step makes findings.
#[must_use]
pub fn reconcile_outcomes(input: &UserReconciled) -> Vec<RecordOutcome> {
    input
        .table
        .rows
        .iter()
        .map(|row| RecordOutcome {
            node: input.node.clone(),
            kind: DefinitionKind::ReconcileSet,
            definition: input.set.clone(),
            record_ref: json!({ "key": row.key }),
            outcome: row.outcome,
            severity: None,
            lines: Vec::new(),
            criteria: Vec::new(),
            has_finding: false,
        })
        .collect()
}

/// WF-104 (CR-008 §3): one finding per key found on one side only, for each
/// side the set reports, with the outcomes of every row (those reported carry
/// the severity and their finding). Keyless rows are not keys and are never
/// reported; a duplicate key on both sides is `BOTH`, not reported here. A key
/// that may be in files not read stays "chưa đủ dữ liệu" without a finding.
/// Neutral wording (AGENTS.md §7–8): a missing row is not proof of a missing
/// document.
#[must_use]
pub fn missing_findings(input: &UserReconciled) -> (Vec<Finding>, Vec<RecordOutcome>) {
    let report = &input.definition.missing;
    let mut findings = Vec::new();
    let mut outcomes = reconcile_outcomes(input);
    for (row, outcome) in input.table.rows.iter().zip(&mut outcomes) {
        if row.presence == Presence::Both {
            compared_findings(input, row, outcome, &mut findings);
            group_findings(input, row, outcome, &mut findings);
            continue;
        }
        if row.other_side_unread {
            continue;
        }
        let (severity, reason, found, absent, files, rows) = match row.presence {
            Presence::LeftOnly => (
                report.left_only,
                "LEFT_ONLY",
                &input.left_name,
                &input.right_name,
                &input.left,
                &row.left_rows,
            ),
            Presence::RightOnly => (
                report.right_only,
                "RIGHT_ONLY",
                &input.right_name,
                &input.left_name,
                &input.right,
                &row.right_rows,
            ),
            Presence::Both => continue,
        };
        let Some(severity) = severity else { continue };
        let label = row.key.join(" · ");
        findings.push(Finding {
            rule_code: input.set.key.clone(),
            severity,
            title: format!("{} · Chỉ có ở {found}", input.definition.name),
            message: format!(
                "Đơn {label} có ở {found} nhưng không thấy ở {absent} — cần xác minh với chứng từ nguồn"
            ),
            invoice_code: None,
            daily_rows: Vec::new(),
            detail_rows: Vec::new(),
            product_name: None,
            expected: None,
            actual: None,
            difference: None,
            evidence: json!({
                "origin": USER_DEFINED,
                "node": input.node,
                "reconcile_set": input.set,
                "reason_code": reason,
                "presence": reason,
                "found_in": found,
                "missing_in": absent,
                "key": row.key,
                "outcome": row.outcome,
                "record": label,
                "record_ref": outcome.record_ref,
                "sources": sources(files, rows),
            }),
        });
        outcome.severity = Some(severity);
        outcome.has_finding = true;
    }
    (findings, outcomes)
}

/// LNK-003: one finding per code of `column` found in more than one file of
/// a merged table. The lines stay as they are; within one file a repeated
/// code is an ordinary detail file and is not reported.
#[must_use]
pub fn codes_in_several_files(node: &str, input: &UserTable, column: &str) -> Vec<Finding> {
    let key = [column.to_string()];
    let mut rows: BTreeMap<String, Vec<SourceRow>> = BTreeMap::new();
    for record in &input.table.records {
        if let Some(code) = group_of(record, &key).and_then(|mut code| code.pop())
            && !code.is_empty()
        {
            rows.entry(code).or_default().push(record.row);
        }
    }
    let schema = &input.files[0].schema;
    rows.into_iter()
        .filter(|(_, rows)| rows.iter().any(|row| row.file != rows[0].file))
        .map(|(code, rows)| {
            let sources = sources(&input.files, &rows);
            Finding {
                rule_code: schema.key.clone(),
                severity: Severity::Warning,
                title: format!("{} · Mã có ở nhiều tệp", input.schema.name),
                message: format!(
                    "Mã {code} có ở {} tệp đã gộp — cần xác minh với chứng từ nguồn",
                    sources.len()
                ),
                invoice_code: None,
                daily_rows: Vec::new(),
                detail_rows: Vec::new(),
                product_name: None,
                expected: None,
                actual: None,
                difference: None,
                evidence: json!({
                    "origin": USER_DEFINED,
                    "node": node,
                    "schema": schema,
                    "column": column,
                    "reason_code": "CODE_IN_SEVERAL_FILES",
                    "record": code,
                    "record_ref": file_record_ref(&input.files, &rows, None),
                    "sources": sources,
                }),
            }
        })
        .collect()
}

/// CR-022 §3.4: one finding per comparison the set reports that does not
/// hold (`FALSE`) or cannot be decided (`UNKNOWN`) on a key found on both
/// sides. One-sided keys stay with `missing` (Q-22.1). The values come from
/// the table; nothing is recomputed. Neutral wording (AGENTS.md §8).
fn compared_findings(
    input: &UserReconciled,
    row: &crate::reconcile_tables::ReconcileRow,
    outcome: &mut RecordOutcome,
    findings: &mut Vec<Finding>,
) {
    let label = row.key.join(" · ");
    for result in &row.comparisons {
        let Some(severity) = input
            .definition
            .comparisons
            .iter()
            .find(|c| c.id == result.id)
            .and_then(|c| c.report)
        else {
            continue;
        };
        let name = input.comparison_names.get(&result.id).unwrap_or(&result.id);
        let (reason, message) = match result.truth {
            Truth::True => continue,
            Truth::False => (
                "COMPARISON_MISMATCH",
                format!("Đơn {label}: {name} không khớp — chênh lệch cần kiểm tra"),
            ),
            Truth::Unknown => (
                "INSUFFICIENT_DATA",
                format!(
                    "Đơn {label}: {name} — dữ liệu chưa đủ để kết luận, cần xác minh với chứng từ nguồn"
                ),
            ),
        };
        let money = |value: &CellValue| match value {
            CellValue::Money(amount) => Some(*amount),
            _ => None,
        };
        findings.push(Finding {
            rule_code: input.set.key.clone(),
            severity,
            title: format!("{} · {name}", input.definition.name),
            message,
            invoice_code: None,
            daily_rows: Vec::new(),
            detail_rows: Vec::new(),
            product_name: None,
            // Left is the side read as recomputed, right as reported.
            expected: money(&result.right),
            actual: money(&result.left),
            difference: result.difference.as_ref().and_then(money),
            evidence: json!({
                "origin": USER_DEFINED,
                "node": input.node,
                "reconcile_set": input.set,
                "reason_code": reason,
                "presence": "BOTH",
                "comparison": result.id,
                "comparison_name": name,
                "left": result.left,
                "right": result.right,
                "difference": result.difference,
                "truth": result.truth,
                "key": row.key,
                "outcome": row.outcome,
                "record": label,
                "record_ref": outcome.record_ref,
                "sources": both_sources(input, &row.left_rows, &row.right_rows),
            }),
        });
        outcome.severity = Some(outcome.severity.map_or(severity, |s| s.min(severity)));
        outcome.has_finding = true;
    }
}

/// CR-029 AC-6: one finding per reported group whose result on a key found
/// on both sides is not a full match. The group result and each of its
/// comparisons come from the table; nothing is recomputed.
fn group_findings(
    input: &UserReconciled,
    row: &crate::reconcile_tables::ReconcileRow,
    outcome: &mut RecordOutcome,
    findings: &mut Vec<Finding>,
) {
    let label = row.key.join(" · ");
    for (result, group) in row.groups.iter().zip(&input.definition.groups) {
        let Some(severity) = group.report else {
            continue;
        };
        let (reason, message) = match result.outcome {
            Outcome::FullMatch => continue,
            Outcome::InsufficientData => (
                "INSUFFICIENT_DATA",
                format!(
                    "Đơn {label}: nhóm {} — dữ liệu chưa đủ để kết luận, cần xác minh với chứng từ nguồn",
                    group.name
                ),
            ),
            Outcome::PartialMatch | Outcome::NoMatch => (
                "GROUP_MISMATCH",
                format!(
                    "Đơn {label}: nhóm {} không khớp theo quy tắc đã cấu hình — chênh lệch cần kiểm tra",
                    group.name
                ),
            ),
        };
        let comparisons: Vec<Value> = row
            .comparisons
            .iter()
            .filter(|c| group.comparisons.contains(&c.id))
            .map(|c| {
                json!({
                    "id": c.id,
                    "name": input.comparison_names.get(&c.id).unwrap_or(&c.id),
                    "left": c.left,
                    "right": c.right,
                    "difference": c.difference,
                    "truth": c.truth,
                })
            })
            .collect();
        findings.push(Finding {
            rule_code: input.set.key.clone(),
            severity,
            title: format!("{} · {}", input.definition.name, group.name),
            message,
            invoice_code: None,
            daily_rows: Vec::new(),
            detail_rows: Vec::new(),
            product_name: None,
            expected: None,
            actual: None,
            difference: None,
            evidence: json!({
                "origin": USER_DEFINED,
                "node": input.node,
                "reconcile_set": input.set,
                "reason_code": reason,
                "presence": "BOTH",
                "group": group.id,
                "group_name": group.name,
                "group_outcome": result.outcome,
                "comparisons": comparisons,
                "key": row.key,
                "outcome": row.outcome,
                "record": label,
                "record_ref": outcome.record_ref,
                "sources": both_sources(input, &row.left_rows, &row.right_rows),
            }),
        });
        outcome.severity = Some(outcome.severity.map_or(severity, |s| s.min(severity)));
        outcome.has_finding = true;
    }
}

/// The rows of each file; a file without any is left out, unless no file has.
fn rows_by_file<'a>(
    files: &'a [FileRef],
    rows: &[SourceRow],
) -> impl Iterator<Item = (&'a FileRef, Vec<u32>)> {
    files.iter().enumerate().filter_map(move |(index, file)| {
        let own: Vec<u32> = rows
            .iter()
            .filter(|r| usize::from(r.file) == index)
            .map(|r| r.row)
            .collect();
        (rows.is_empty() || !own.is_empty()).then_some((file, own))
    })
}

/// Where a finding comes from, one entry per file with its plain row numbers.
fn sources(files: &[FileRef], rows: &[SourceRow]) -> Vec<Value> {
    rows_by_file(files, rows)
        .map(|(file, rows)| {
            json!({
                "file_name": file.file_name,
                "sha256": file.sha256,
                "sheet": file.sheet,
                "schema": file.schema,
                "rows": rows,
            })
        })
        .collect()
}

fn both_sources(input: &UserReconciled, left: &[SourceRow], right: &[SourceRow]) -> Vec<Value> {
    let mut found = sources(&input.left, left);
    found.extend(sources(&input.right, right));
    found
}

/// Names a record of a table by its file, sheet and rows. A group over
/// several files lists each of them.
fn file_record_ref(files: &[FileRef], rows: &[SourceRow], group: Option<&[String]>) -> Value {
    let mut parts: Vec<Value> = rows_by_file(files, rows)
        .map(|(file, rows)| json!({ "file": file.sha256, "sheet": file.sheet, "rows": rows }))
        .collect();
    let mut named = if parts.len() == 1 {
        parts.remove(0)
    } else {
        json!({ "files": parts })
    };
    named["group"] = json!(group);
    named
}

/// One evaluated record before it becomes a finding and an outcome.
struct Checked {
    result: RecordResult,
    label: String,
    record_ref: Value,
    sources: Vec<Value>,
    /// Of a group of lines only.
    group: Option<Group>,
}

/// CR-044 §5.2: how the lines of a group went.
struct Group {
    /// For the evidence of its finding.
    evidence: Value,
    /// Ends the finding text: how many lines passed.
    note: String,
    lines: Vec<LineOutcome>,
}

fn finish(
    node: &str,
    criteria: &DefRef,
    set: &CriteriaSet,
    reconcile: Option<&DefRef>,
    checked: Vec<Checked>,
) -> (Vec<Finding>, Vec<RecordOutcome>) {
    let mut findings = Vec::new();
    let mut outcomes = Vec::new();
    for item in checked {
        let truths: serde_json::Map<String, Value> = item
            .result
            .criteria
            .iter()
            .map(|(id, truth)| (id.clone(), json!(truth)))
            .collect();
        if let Some(severity) = item.result.severity {
            // WF-091: one finding per record; it lists each failing rule with
            // its own message and severity (record severity = the most severe).
            // By id: a WF-124 record carries the rules of its own part only.
            let failed: Vec<&criteria::Rule> = item
                .result
                .rules
                .iter()
                .filter(|(_, truth)| *truth == Truth::True)
                .filter_map(|(id, _)| set.rules().iter().find(|rule| rule.id == *id))
                .collect();
            let mut evidence = json!({
                "origin": USER_DEFINED,
                "node": node,
                "criteria_set": criteria,
                "reconcile_set": reconcile,
                "outcome": item.result.outcome,
                "record": item.label,
                "record_ref": item.record_ref,
                "criteria": truths,
                "sources": item.sources,
            });
            if !item.result.rules.is_empty() {
                let rules: serde_json::Map<String, Value> = item
                    .result
                    .rules
                    .iter()
                    .map(|(id, truth)| (id.clone(), json!(truth)))
                    .collect();
                evidence["rules"] = Value::Object(rules);
                evidence["failed_rules"] = json!(
                    failed
                        .iter()
                        .map(|r| json!({
                            "id": r.id,
                            "name": r.name,
                            "message": r.message,
                            "severity": r.severity,
                        }))
                        .collect::<Vec<_>>()
                );
            }
            let mut message = if failed.is_empty() {
                set.message.clone()
            } else {
                failed
                    .iter()
                    .map(|r| r.message.as_str())
                    .collect::<Vec<_>>()
                    .join("; ")
            };
            if let Some(group) = &item.group {
                evidence["row_group"] = group.evidence.clone();
                message.push_str(&group.note);
            }
            findings.push(Finding {
                rule_code: criteria.key.clone(),
                severity,
                title: set.name.clone(),
                message,
                invoice_code: None,
                daily_rows: Vec::new(),
                detail_rows: Vec::new(),
                product_name: None,
                expected: None,
                actual: None,
                difference: None,
                evidence,
            });
        }
        outcomes.push(RecordOutcome {
            node: node.to_string(),
            kind: DefinitionKind::CriteriaSet,
            definition: criteria.clone(),
            record_ref: item.record_ref,
            outcome: item.result.outcome,
            severity: item.result.severity,
            criteria: item.result.criteria,
            has_finding: item.result.severity.is_some(),
            lines: item.group.map(|group| group.lines).unwrap_or_default(),
        });
    }
    (findings, outcomes)
}

/// Runs a criteria set on the lines of a table and judges them in groups
/// (CR-044 §5.2): one outcome per group, in the order the groups appear, and
/// one finding per group that does not pass. Lines with a blank group column
/// come last as one record without a group, never judged.
///
/// # Errors
///
/// The set does not fit the columns, or is not made of rules;
/// `CHECK_GROUP_COLUMN_UNKNOWN` when the table has no such column.
pub fn check_groups(
    node: &str,
    criteria: &DefRef,
    set: &CriteriaSet,
    input: &UserTable,
    by: &RowGroups,
) -> Result<Checks, Vec<ProfileError>> {
    let Some(column) = input.columns.iter().find(|c| c.key == by.column) else {
        return Err(vec![ProfileError::new(
            "CHECK_GROUP_COLUMN_UNKNOWN",
            format!("Bảng vào không có cột nhóm “{}”.", by.column),
        )]);
    };
    let records = &input.table.records;
    let results = criteria::evaluate_lines(set, &input.columns, records)?;
    let key = std::slice::from_ref(&by.column);
    let mut order: Vec<Option<Vec<String>>> = Vec::new();
    let mut members: BTreeMap<Option<Vec<String>>, Vec<usize>> = BTreeMap::new();
    for (index, record) in records.iter().enumerate() {
        let lines = members.entry(group_of(record, key)).or_default();
        if lines.is_empty() {
            order.push(group_of(record, key));
        }
        lines.push(index);
    }
    order.sort_by_key(Option::is_none);
    let compiled = set.compiled(&input.columns);
    let name = column.label.as_deref().unwrap_or(&column.key);
    let checked = order
        .into_iter()
        .map(|group| {
            let lines = &members[&group];
            let own: Vec<RecordResult> = lines.iter().map(|i| results[*i].clone()).collect();
            let rows = rows_of(lines.iter().map(|i| &records[*i]));
            let outcome = if group.is_some() {
                by.pass.of(&own)
            } else {
                Outcome::InsufficientData
            };
            let failing = rows_of(
                lines
                    .iter()
                    .filter(|i| results[**i].outcome == Outcome::FullMatch)
                    .map(|i| &records[*i]),
            );
            let failing = if failing.is_empty() {
                Vec::new()
            } else {
                sources(&input.files, &failing)
            };
            let label = group.as_ref().map_or_else(
                || format!("Để trống cột “{name}”"),
                |_| {
                    let cell = records[lines[0]].cells.get(&by.column);
                    cell.and_then(|c| c.raw.as_deref())
                        .unwrap_or_default()
                        .trim()
                        .to_string()
                },
            );
            Checked {
                label,
                record_ref: file_record_ref(&input.files, &rows, group.as_deref()),
                sources: sources(&input.files, &rows),
                group: Some(group_lines(by, name, lines, &own, &failing)),
                result: group_result(&compiled, rows, outcome, &own),
            }
        })
        .collect();
    Ok(finish(node, criteria, &compiled, None, checked))
}

/// The result of a group as one record: a rule fails when it fails for a
/// line, and the severity is that of the most severe one.
fn group_result(
    set: &CriteriaSet,
    rows: Vec<SourceRow>,
    outcome: Outcome,
    lines: &[RecordResult],
) -> RecordResult {
    let severity = if outcome == Outcome::FullMatch {
        lines
            .iter()
            .filter(|line| line.outcome == Outcome::FullMatch)
            .filter_map(|line| line.severity)
            .min()
    } else {
        set.severity.get(&outcome).copied()
    };
    let rules = if outcome == Outcome::FullMatch {
        set.rules()
            .iter()
            .enumerate()
            .map(|(i, rule)| {
                let truth = lines
                    .iter()
                    .fold(Truth::False, |any, line| any.or(line.rules[i].1));
                (rule.id.clone(), truth)
            })
            .collect()
    } else {
        Vec::new()
    };
    RecordResult {
        rows,
        criteria: Vec::new(),
        rules,
        outcome,
        severity,
    }
}

fn group_lines(
    by: &RowGroups,
    name: &str,
    lines: &[usize],
    results: &[RecordResult],
    failing: &[Value],
) -> Group {
    let count = |outcome: Outcome| results.iter().filter(|r| r.outcome == outcome).count();
    let open = match count(Outcome::InsufficientData) {
        0 => String::new(),
        unknown => format!(", {unknown} dòng chưa đủ dữ liệu"),
    };
    let note = format!(
        " · nhóm theo “{name}”: {}/{} dòng đạt{open}",
        count(Outcome::NoMatch),
        results.len()
    );
    let evidence: Vec<Value> = results
        .iter()
        .map(|r| {
            let failed: Vec<&str> = r
                .rules
                .iter()
                .filter(|(_, truth)| *truth == Truth::True)
                .map(|(id, _)| id.as_str())
                .collect();
            json!({ "rows": r.rows, "outcome": r.outcome, "rules": failed })
        })
        .collect();
    Group {
        evidence: json!({
            "column": by.column,
            "pass": by.pass,
            "lines": evidence,
            "failing_sources": failing,
        }),
        note,
        lines: lines
            .iter()
            .zip(results)
            .map(|(index, r)| LineOutcome {
                index: *index,
                outcome: r.outcome,
                severity: r.severity,
            })
            .collect(),
    }
}

/// Runs a criteria set on a file's table.
///
/// # Errors
///
/// The set does not fit the file's columns.
pub fn check_file(
    node: &str,
    criteria: &DefRef,
    set: &CriteriaSet,
    input: &UserTable,
) -> Result<(Vec<Finding>, Vec<RecordOutcome>), Vec<ProfileError>> {
    let results = criteria::evaluate(set, &input.columns, &input.table.records)?;
    // One result per record, in order.
    let checked = results
        .into_iter()
        .zip(&input.table.records)
        .map(|(result, record)| {
            let group = (!input.group_by.is_empty())
                .then(|| group_of(record, &input.group_by))
                .flatten();
            let mut record_ref = file_record_ref(&input.files, &result.rows, group.as_deref());
            let code = line_code(&input.columns, record).filter(|_| group.is_none());
            if let Some(code) = code {
                record_ref["code"] = json!(code);
            }
            if !record.parts.is_empty() {
                // Two pairs may have the same rows, the other way round.
                record_ref["link"] = json!([record.group_rows, record.parts]);
            }
            Checked {
                label: record_label(&result, group.as_deref(), code),
                record_ref,
                sources: sources(&input.files, &result.rows),
                group: None,
                result,
            }
        })
        .collect();
    // WF-105: a prefix table reports its compiled rules.
    Ok(finish(
        node,
        criteria,
        &set.compiled(&input.columns),
        None,
        checked,
    ))
}

/// Runs a criteria set on a reconciliation table (read-only, Q-3). Each
/// result points back to the source rows of its key on both sides.
///
/// # Errors
///
/// The set does not fit the table's columns.
pub fn check_reconciled(
    node: &str,
    criteria: &DefRef,
    set: &CriteriaSet,
    input: &UserReconciled,
) -> Result<(Vec<Finding>, Vec<RecordOutcome>), Vec<ProfileError>> {
    let records = input.table.as_records(&input.definition);
    let results = criteria::evaluate(set, &input.columns, &records)?;
    let checked = results
        .into_iter()
        .map(|result| {
            // A record's rows are positions in the reconciliation table.
            let rows: Vec<_> = result
                .rows
                .iter()
                .filter_map(|row| input.table.rows.get((row.row as usize).saturating_sub(1)))
                .collect();
            let keys: Vec<&Vec<String>> = rows.iter().map(|row| &row.key).collect();
            let left: Vec<SourceRow> = rows.iter().flat_map(|row| row.left_rows.clone()).collect();
            let right: Vec<SourceRow> =
                rows.iter().flat_map(|row| row.right_rows.clone()).collect();
            Checked {
                label: keys.first().map(|key| key.join(" · ")).unwrap_or_default(),
                record_ref: json!({ "keys": keys }),
                sources: both_sources(input, &left, &right),
                group: None,
                result,
            }
        })
        .collect();
    let set = set.compiled(&input.columns);
    Ok(finish(node, criteria, &set, Some(&input.set), checked))
}
