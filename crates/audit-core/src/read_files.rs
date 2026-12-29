//! Reading the files of a run through their declaration, and keeping what was
//! read for a short while (CMB-002, CR-046 §3.1): the run dialog reads a folder
//! to show its days, and the run that follows does not parse the files again.

use std::collections::{BTreeSet, HashMap};
use std::path::Path;
use std::sync::{Arc, Mutex, PoisonError};

use import_engine::daily_preset::report_of;
use import_engine::persist::file_sha256;
use import_engine::source_schema::{ColumnSpec, ColumnType, Layout, SALE_DATE, SourceSchema};
use import_engine::source_table::{
    CellValue, NamedTable, TableRecord, read_tables, undeclared_columns,
};
use import_engine::workbook::read_sheet;
use serde::Serialize;

/// Most cells kept: a cell takes about 0.3 KB (measured in `perf_test`), so
/// about 300 MB. Files past it are read again by the run.
pub const MAX_KEPT_CELLS: usize = 1_000_000;

/// One file read through a declaration, with nothing that blocks its use.
#[derive(Debug, Clone)]
pub struct ReadFile {
    pub sha256: String,
    pub sheet: String,
    pub tables: Vec<NamedTable>,
    /// CMB-003: the columns of the file the declaration does not have, read
    /// with [`Columns::All`].
    pub extra: Vec<ColumnSpec>,
    /// CMB-003: the branch and day of an end-of-day report.
    pub report: Option<Vec<String>>,
}

/// Which columns of a file are read.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Columns {
    Declared,
    /// Also those not declared, as text ("Lấy cả thư mục").
    All,
}

#[derive(Debug, Default)]
struct Kept {
    /// Only between [`ReadCache::open`] and [`ReadCache::close`]: a run that
    /// ends after the dialog closed leaves nothing behind.
    open: bool,
    /// By the SHA-256 of the file and that of the declaration.
    files: HashMap<(String, String), Arc<ReadFile>>,
    /// The days of every file read, those not kept too: they are small.
    days: HashMap<(String, String), FoundDays>,
    cells: usize,
}

type FoundDays = Result<Arc<LineDays>, &'static str>;

/// The files read since the run dialog opened.
#[derive(Debug, Default)]
pub struct ReadCache(Mutex<Kept>);

impl ReadCache {
    /// Starts keeping files.
    pub fn open(&self) {
        self.0.lock().unwrap_or_else(PoisonError::into_inner).open = true;
    }

    /// Forgets every file and keeps no more.
    pub fn close(&self) {
        *self.0.lock().unwrap_or_else(PoisonError::into_inner) = Kept::default();
    }

    /// How many files are kept.
    #[must_use]
    pub fn len(&self) -> usize {
        let kept = self.0.lock().unwrap_or_else(PoisonError::into_inner);
        kept.files.len()
    }

    #[must_use]
    pub fn is_empty(&self) -> bool {
        self.len() == 0
    }

    fn get(&self, key: &(String, String)) -> Option<Arc<ReadFile>> {
        let kept = self.0.lock().unwrap_or_else(PoisonError::into_inner);
        kept.files.get(key).cloned()
    }

    fn keep_days(&self, key: (String, String), days: &FoundDays) {
        let mut kept = self.0.lock().unwrap_or_else(PoisonError::into_inner);
        if kept.open {
            kept.days.insert(key, days.clone());
        }
    }

    fn keep(&self, key: (String, String), file: &Arc<ReadFile>) {
        let cells = |record: &TableRecord| record.cells.len();
        let records = file.tables.iter().flat_map(|t| &t.table.records);
        let cells: usize = records.map(cells).sum();
        let mut kept = self.0.lock().unwrap_or_else(PoisonError::into_inner);
        if kept.open && kept.cells + cells <= MAX_KEPT_CELLS {
            kept.cells += cells;
            kept.files.insert(key, Arc::clone(file));
        }
    }
}

/// Reads one file through `schema`, whose content has the SHA-256
/// `schema_sha256`. The file is hashed every time, so a changed file is never
/// taken from `cache`; with `expected` it must have that SHA-256.
///
/// # Errors
///
/// The code of what stops the file from being used.
pub fn read_file(
    path: &Path,
    schema: &SourceSchema,
    schema_sha256: &str,
    columns: Columns,
    expected: Option<&str>,
    cache: Option<&ReadCache>,
) -> Result<Arc<ReadFile>, &'static str> {
    let sha256 = file_sha256(path).map_err(|e| e.code())?;
    if expected.is_some_and(|expected| expected != sha256) {
        return Err("SOURCE_FILE_CHANGED");
    }
    let how = match columns {
        Columns::Declared => "",
        Columns::All => "+",
    };
    let key = (sha256, format!("{schema_sha256}{how}"));
    if let Some(file) = cache.and_then(|cache| cache.get(&key)) {
        return Ok(file);
    }
    let (sheet, range) = read_sheet(path, &schema.sheet).map_err(|e| e.code())?;
    let extra = match columns {
        Columns::Declared => Vec::new(),
        Columns::All => undeclared_columns(&range, schema),
    };
    let mut wide = schema.clone();
    wide.columns.extend(extra.iter().cloned());
    let mut tables = read_tables(&range, &sheet, &wide);
    for table in tables.iter_mut().filter(|_| !extra.is_empty()) {
        // The files differ in them: the step that combines names them.
        table.columns.truncate(table.columns.len() - extra.len());
    }
    let report = matches!(schema.layout, Layout::KiotvietDailyReport)
        .then(|| report_of(&range))
        .flatten();
    let blocking = tables
        .iter()
        .flat_map(|t| &t.table.issues)
        .find(|issue| issue.blocking);
    if let Some(issue) = blocking {
        return Err(issue.code);
    }
    let file = Arc::new(ReadFile {
        sha256: key.0.clone(),
        sheet,
        tables,
        extra,
        report,
    });
    if let Some(cache) = cache {
        cache.keep(key, &file);
    }
    Ok(file)
}

/// The days the lines of a file are of.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct LineDays {
    /// The days (`YYYY-MM-DD`) one line is of, each different set once.
    pub sets: BTreeSet<Vec<String>>,
    /// Lines that do not say their day.
    pub undated: usize,
}

impl LineDays {
    /// Every day some line is of, in order.
    #[must_use]
    pub fn all(&self) -> BTreeSet<&String> {
        self.sets.iter().flatten().collect()
    }
}

/// The days of `tables`, read from the data, never from a file name. An
/// end-of-day report is of its "Ngày bán". For other files the declaration
/// does not say which date is the transaction's, so a line counts for the day
/// in each of its date columns.
#[must_use]
pub fn days_of(tables: &[NamedTable], schema: &SourceSchema) -> LineDays {
    days_by(tables, schema, None)
}

/// [`days_of`], by the one column that is known to be the transaction's date.
fn days_by(tables: &[NamedTable], schema: &SourceSchema, date_column: Option<&str>) -> LineDays {
    let mut found = LineDays::default();
    let mut sets = BTreeSet::new();
    for table in tables {
        let columns: Vec<&str> = if matches!(schema.layout, Layout::KiotvietDailyReport) {
            vec![SALE_DATE]
        } else if let Some(column) = date_column {
            vec![column]
        } else {
            let dates = table.columns.iter();
            dates
                .filter(|c| c.data_type == ColumnType::DateTime)
                .map(|c| c.key.as_str())
                .collect()
        };
        for record in &table.table.records {
            let of_line =
                columns
                    .iter()
                    .filter_map(|key| match record.cells.get(*key).map(|c| &c.value) {
                        Some(CellValue::DateTime(at)) => Some(at.date()),
                        _ => None,
                    });
            let mut days: Vec<_> = of_line.collect();
            days.sort_unstable();
            days.dedup();
            if days.is_empty() {
                found.undated += 1;
            } else {
                sets.insert(days);
            }
        }
    }
    let text = |days: Vec<chrono::NaiveDate>| days.iter().map(ToString::to_string).collect();
    found.sets = sets.into_iter().map(text).collect();
    found
}

/// The days of every line of a file; a file read before is not opened again,
/// even when its lines were too many to keep.
///
/// # Errors
///
/// As [`read_file`].
pub fn read_days(
    path: &Path,
    schema: &SourceSchema,
    schema_sha256: &str,
    cache: Option<&ReadCache>,
) -> Result<Arc<LineDays>, &'static str> {
    let sha256 = file_sha256(path).map_err(|e| e.code())?;
    let key = (sha256, schema_sha256.to_string());
    let known = cache.and_then(|cache| {
        let kept = cache.0.lock().unwrap_or_else(PoisonError::into_inner);
        kept.days.get(&key).cloned()
    });
    if let Some(days) = known {
        return days;
    }
    let days = read_file(path, schema, schema_sha256, Columns::Declared, None, cache)
        .map(|file| Arc::new(days_of(&file.tables, schema)));
    if let Some(cache) = cache {
        cache.keep_days(key, &days);
    }
    days
}

/// What the run dialog shows of a file before the run. No cell value.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct FileSummary {
    pub file_name: String,
    pub first_day: Option<String>,
    pub last_day: Option<String>,
    pub rows: usize,
    /// Lines that do not say their day.
    pub undated: usize,
    /// Why the file cannot be used; the other fields say nothing then.
    pub error_code: Option<&'static str>,
}

/// Reads a file for the run dialog. `date_column`: the column "Gộp các tệp"
/// takes the day from, when one is chosen.
#[must_use]
pub fn summarize(
    path: &Path,
    schema: &SourceSchema,
    schema_sha256: &str,
    columns: Columns,
    date_column: Option<&str>,
    cache: &ReadCache,
) -> FileSummary {
    let mut summary = FileSummary {
        file_name: import_engine::persist::file_name_of(path),
        first_day: None,
        last_day: None,
        rows: 0,
        undated: 0,
        error_code: None,
    };
    let read = read_file(path, schema, schema_sha256, columns, None, Some(cache));
    // For the runs that leave the file out: they need its days only.
    if let Ok(file) = &read {
        let key = (file.sha256.clone(), schema_sha256.to_string());
        cache.keep_days(key, &Ok(Arc::new(days_of(&file.tables, schema))));
    }
    match read {
        Err(code) => summary.error_code = Some(code),
        Ok(file) => {
            // The first table is the file's own lines; the totals of a report
            // are not lines more.
            let lines = &file.tables[..file.tables.len().min(1)];
            let found = days_by(lines, schema, date_column);
            let days = found.all();
            summary.rows = lines.iter().map(|t| t.table.records.len()).sum();
            summary.undated = found.undated;
            summary.first_day = days.first().map(ToString::to_string);
            summary.last_day = days.last().map(ToString::to_string);
        }
    }
    summary
}
