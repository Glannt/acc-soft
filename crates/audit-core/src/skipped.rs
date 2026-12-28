//! The files of a folder a run did not read (CR-046 §3.1, Q-47.4): each is
//! named with the reason and the days it holds, so a day it touches is never
//! shown as complete.

use std::collections::BTreeSet;
use std::path::PathBuf;

use import_engine::folder_scan::days_in_name;
use import_engine::persist::{file_name_of, file_sha256};
use import_engine::source_schema::SourceSchema;
use serde::{Deserialize, Serialize};

use crate::read_files::{ReadCache, read_days};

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
    /// Its name gives a day the run is not of. Kept only when its lines, or
    /// not being able to open it, say otherwise.
    OtherDay,
    /// The same content as a file that is read.
    Identical,
    /// It cannot be opened: which days it holds is not known.
    Broken,
}

impl SkipReason {
    /// Left out because of its name, not by the user's hand: one that does
    /// not fit the file declaration is a file of another kind.
    fn by_name(self) -> bool {
        matches!(
            self,
            Self::OtherPicked | Self::NameFilter | Self::NoDayInName | Self::OtherDay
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

/// The files `rest` leaves out, with their days read through the declaration
/// `schema`: its content and SHA-256.
#[must_use]
pub fn resolve(
    rest: &FolderRest,
    schema: (&SourceSchema, &str),
    cache: Option<&ReadCache>,
) -> Vec<Skipped> {
    match rest {
        FolderRest::Known(files) => files.clone(),
        FolderRest::Look { from, to, files } => files
            .iter()
            .map(|file| look(file, days_in(file, schema, cache), from, to))
            .filter(|file| file.affects || file.reason != SkipReason::OtherDay)
            .collect(),
    }
}

fn look(
    file: &LeftOut,
    days: Result<Option<Vec<String>>, Unusable>,
    from: &str,
    to: &str,
) -> Skipped {
    let sha256 = file_sha256(&file.path).ok();
    let (reason, days, other_kind) = match days {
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

/// The days the file has lines of; `None` when some line does not say. For a
/// file named for another day, only the lines that are not of that day: a line
/// may carry an earlier date as well (ordered one day, sold the next).
fn days_in(
    file: &LeftOut,
    (schema, sha256): (&SourceSchema, &str),
    cache: Option<&ReadCache>,
) -> Result<Option<Vec<String>>, Unusable> {
    match read_days(&file.path, schema, sha256, cache) {
        Ok(found) if file.reason == SkipReason::OtherDay => {
            let named = days_in_name(&file_name_of(&file.path));
            let named = named.map(|(from, to)| (from.to_string(), to.to_string()));
            let of_name = |days: &Vec<String>| {
                let inside =
                    |(from, to): &(String, String)| days.iter().any(|day| from <= day && day <= to);
                named.as_ref().is_some_and(inside)
            };
            let others = found.sets.iter().filter(|days| !of_name(days));
            let days: BTreeSet<String> = others.flatten().cloned().collect();
            Ok(Some(days.into_iter().collect()))
        }
        Ok(found) => {
            let days = found.all().into_iter().cloned().collect();
            Ok((found.undated == 0).then_some(days))
        }
        Err("SHEET_EMPTY") => Ok(Some(Vec::new())),
        // It opens, but has no such sheet, header row or column.
        Err(
            "IMPORT_REQUIRED_FIELD_MISSING"
            | "HEADER_NOT_FOUND"
            | "COLUMN_MISSING"
            | "PRESET_NOT_RECOGNIZED",
        ) => Err(Unusable::NotThisKind),
        Err(_) => Err(Unusable::Broken),
    }
}
