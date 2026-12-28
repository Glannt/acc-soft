//! The files of a folder a run did not read (CR-046 §3.1, Q-47.4): each is
//! named with the reason and the days it holds, so a day it touches is never
//! shown as complete.

use std::collections::BTreeSet;
use std::path::PathBuf;

use import_engine::persist::{file_name_of, file_sha256};
use import_engine::source_schema::{ColumnType, Layout, SALE_DATE, SourceSchema};
use import_engine::source_table::{CellValue, NamedTable, TableRecord, read_tables};
use import_engine::workbook::read_sheet;
use serde::{Deserialize, Serialize};

/// Why a file was not read.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "SCREAMING_SNAKE_CASE")]
pub enum SkipReason {
    /// The user unticked it.
    Unticked,
    /// The user picked another file for the day.
    OtherPicked,
    /// Its name lacks the text asked for.
    NameFilter,
    /// Its name gives no clear day ("Thư mục Excel" reads days from names).
    NoDayInName,
    /// It cannot be opened: which days it holds is not known.
    Broken,
}

impl SkipReason {
    /// Left out because of its name, not by the user's hand: one that does
    /// not fit the file declaration is a file of another kind.
    fn by_name(self) -> bool {
        matches!(
            self,
            Self::OtherPicked | Self::NameFilter | Self::NoDayInName
        )
    }
}

/// A file left out, as the run dialog tells it.
#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
pub struct LeftOut {
    pub path: PathBuf,
    pub reason: SkipReason,
}

/// What a step's folder has besides the files read.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum FolderRest {
    /// A new run over the days `from`..=`to` (`YYYY-MM-DD`): the files are
    /// opened to learn their days.
    Look {
        from: String,
        to: String,
        files: Vec<LeftOut>,
    },
    /// A run stored or repeated: as recorded, no file is opened.
    Known(Vec<Skipped>),
}

/// One file not read, as kept with the run. No path and no cell value.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Skipped {
    pub file_name: String,
    /// `None` when the file cannot be opened.
    pub sha256: Option<String>,
    pub reason: SkipReason,
    /// Every day (`YYYY-MM-DD`) the file has a line of; `None` = not known.
    pub days: Option<Vec<String>>,
    /// A file of another kind kept in the same folder: only named.
    pub other_kind: bool,
    /// The run lacks data because of it: it holds a day of the run, or its
    /// days are not known.
    pub affects: bool,
}

/// The files `rest` leaves out, with their days read through `schema`.
#[must_use]
pub fn resolve(rest: &FolderRest, schema: &SourceSchema) -> Vec<Skipped> {
    match rest {
        FolderRest::Known(files) => files.clone(),
        FolderRest::Look { from, to, files } => {
            files.iter().map(|f| look(f, schema, from, to)).collect()
        }
    }
}

fn look(file: &LeftOut, schema: &SourceSchema, from: &str, to: &str) -> Skipped {
    let sha256 = file_sha256(&file.path).ok();
    let (reason, days, other_kind) = match days_in(file, schema) {
        Ok(days) => (file.reason, days, false),
        Err(Unusable::Broken) => (SkipReason::Broken, None, false),
        Err(Unusable::NotThisKind) => (file.reason, None, file.reason.by_name()),
    };
    let touches = |days: &Vec<String>| {
        days.iter()
            .any(|day| from <= day.as_str() && day.as_str() <= to)
    };
    Skipped {
        file_name: file_name_of(&file.path),
        sha256,
        reason,
        affects: !other_kind && days.as_ref().is_none_or(touches),
        days,
        other_kind,
    }
}

enum Unusable {
    Broken,
    NotThisKind,
}

fn days_in(file: &LeftOut, schema: &SourceSchema) -> Result<Option<Vec<String>>, Unusable> {
    let (sheet, range) =
        read_sheet(&file.path, &schema.sheet).map_err(|error| match error.code() {
            // The workbook opens but has no such sheet.
            "IMPORT_REQUIRED_FIELD_MISSING" => Unusable::NotThisKind,
            _ => Unusable::Broken,
        })?;
    let tables = read_tables(&range, &sheet, schema);
    let blocking = tables
        .iter()
        .flat_map(|t| &t.table.issues)
        .find(|issue| issue.blocking);
    match blocking.map(|issue| issue.code) {
        Some("SHEET_EMPTY") => Ok(Some(Vec::new())),
        Some(_) => Err(Unusable::NotThisKind),
        None => Ok(days_of(&tables, schema)),
    }
}

/// The days the lines of `tables` are of; `None` when some line does not say.
/// An end-of-day report is of its "Ngày bán". For other files the declaration
/// does not say which date is the transaction's, so a line counts for the day
/// in each of its date columns: a day may be flagged for nothing, never missed.
#[must_use]
pub fn days_of(tables: &[NamedTable], schema: &SourceSchema) -> Option<Vec<String>> {
    let mut days = BTreeSet::new();
    for table in tables {
        let columns: Vec<&str> = if matches!(schema.layout, Layout::KiotvietDailyReport) {
            vec![SALE_DATE]
        } else {
            table
                .columns
                .iter()
                .filter(|c| c.data_type == ColumnType::DateTime)
                .map(|c| c.key.as_str())
                .collect()
        };
        for record in &table.table.records {
            let found = days_on(record, &columns);
            if found.is_empty() {
                return None;
            }
            days.extend(found);
        }
    }
    Some(days.into_iter().map(|day| day.to_string()).collect())
}

fn days_on(record: &TableRecord, columns: &[&str]) -> Vec<chrono::NaiveDate> {
    columns
        .iter()
        .filter_map(|key| match record.cells.get(*key)?.value {
            CellValue::DateTime(at) => Some(at.date()),
            _ => None,
        })
        .collect()
}
