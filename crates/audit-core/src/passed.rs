//! The end of a run: the records every step that judged them passed ("Đạt"),
//! and those nothing was decided for. Counted here from every outcome, never
//! on a screen that holds the first rows only.
//!
//! Steps judge different things of one order: its lines, its group, its key in
//! a reconciliation. They are tied by the source rows: a finding on one line
//! keeps the whole order out of "Đạt", and the other way round.

use std::collections::{BTreeMap, BTreeSet, HashMap};

use import_engine::source_table::SourceRow;
use rusqlite::{Connection, OptionalExtension};
use serde::Serialize;
use serde_json::{Value, json};

use crate::criteria::Outcome;
use crate::definition_store::DefinitionKind;
use crate::repository::load_reconcile_results;
use crate::user_steps::{ALL_ROWS, FileRef, RecordOutcome, UserReconciled, with_code};
use crate::workflow::FindingSet;

/// Records given with their rows; the totals count them all.
pub const RECORDS_SHOWN: usize = 5000;

#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize)]
pub struct RunRecords {
    pub passed: Listed,
    /// Not enough data, or a difference the set does not ask to report.
    pub undecided: Listed,
}

#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize)]
pub struct Listed {
    pub total: usize,
    /// The first [`RECORDS_SHOWN`], in the order the steps judged them.
    pub records: Vec<RunRecord>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct RunRecord {
    /// The code, the group, or the row.
    pub label: String,
    /// The row of a line, or "Tất cả" for an order; empty for a total.
    pub rows: String,
    /// The steps that passed it, or that could not decide it.
    pub steps: Vec<String>,
    pub sources: Vec<RecordSource>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct RecordSource {
    pub file_name: String,
    pub rows: Vec<u32>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
enum State {
    Passed,
    Undecided,
    Failed,
}

/// A row of a source file: SHA-256 and sheet, by their number in [`Files`].
type Place = (usize, u32);

#[derive(Default)]
struct Files {
    known: HashMap<(String, String), usize>,
    /// SHA-256 of each number.
    order: Vec<String>,
    /// SHA-256 → name.
    names: BTreeMap<String, String>,
}

impl Files {
    fn number(&mut self, sha256: &str, sheet: &str) -> usize {
        let next = self.order.len();
        let key = (sha256.to_string(), sheet.to_string());
        let number = *self.known.entry(key).or_insert(next);
        if number == next {
            self.order.push(sha256.to_string());
        }
        number
    }

    fn name(&mut self, sha256: &str, name: &str) {
        if !name.is_empty() {
            self.names
                .entry(sha256.to_string())
                .or_insert_with(|| name.to_string());
        }
    }

    /// The rows a record or a finding lists: `file` or `sha256`, `sheet`, `rows`.
    fn places(&mut self, parts: &[Value], sha256: &str) -> Vec<Place> {
        let mut places = Vec::new();
        for part in parts {
            let Some(file) = part[sha256].as_str() else {
                continue;
            };
            let number = self.number(file, part["sheet"].as_str().unwrap_or_default());
            let rows = part["rows"].as_array().into_iter().flatten();
            let rows = rows.filter_map(|row| u32::try_from(row.as_u64()?).ok());
            places.extend(rows.map(|row| (number, row)));
        }
        places
    }
}

/// What a run judged, however it was read.
#[derive(Default)]
struct Judged {
    files: Files,
    outcomes: Vec<(String, Value, State)>,
    /// The rows of every reconciliation key, by the key.
    keys: HashMap<String, Vec<Place>>,
    /// The rows a finding is about, and the step that made it.
    found: Vec<(String, Vec<Place>)>,
}

/// A comparison passes when all of it matches; a check when no rule flags the record.
fn state(kind: DefinitionKind, outcome: Outcome, flagged: bool) -> State {
    match (flagged, kind, outcome) {
        (true, _, _) => State::Failed,
        (false, DefinitionKind::ReconcileSet, Outcome::FullMatch) => State::Passed,
        (false, _, Outcome::InsufficientData) | (false, DefinitionKind::ReconcileSet, _) => {
            State::Undecided
        }
        (false, ..) => State::Passed,
    }
}

fn code(parts: &Value) -> Option<String> {
    let parts = parts.as_array()?.iter().map(Value::as_str);
    Some(parts.collect::<Option<Vec<_>>>()?.join(" · "))
}

/// The reconciliation key a record is.
fn key_of(record: &Value) -> Option<&Value> {
    [&record["key"], &record["keys"][0]]
        .into_iter()
        .find(|key| key.is_array())
}

fn is_totals(record: &Value) -> bool {
    record["totals"] == Value::Bool(true)
}

struct One {
    label: Option<String>,
    /// Of a line: the code shown with its row.
    code: Option<String>,
    places: BTreeSet<Place>,
    state: State,
    steps: Vec<(String, State)>,
}

impl Judged {
    fn finding(&mut self, evidence: &Value) {
        let empty = Vec::new();
        let sources = evidence["sources"].as_array().unwrap_or(&empty);
        for source in sources {
            if let (Some(sha256), Some(name)) =
                (source["sha256"].as_str(), source["file_name"].as_str())
            {
                self.files.name(sha256, name);
            }
        }
        // A wrong total is about whole columns, not about each of their rows.
        if !is_totals(&evidence["record_ref"]) {
            let places = self.files.places(sources, "sha256");
            let node = evidence["node"].as_str().unwrap_or_default().to_string();
            self.found.push((node, places));
        }
    }

    fn key_rows(&mut self, key: &Value, files: &[(String, String)], rows: &[(usize, u32)]) {
        let places = rows
            .iter()
            .filter_map(|(file, row)| files.get(*file).map(|f| (f, *row)))
            .map(|((sha256, sheet), row)| (self.files.number(sha256, sheet), row))
            .collect::<Vec<_>>();
        self.keys.entry(key.to_string()).or_default().extend(places);
    }

    /// One entry per order or line, however many steps judged it.
    fn entries(&mut self) -> Vec<One> {
        let mut entries: Vec<One> = Vec::new();
        let mut by_id: HashMap<String, Vec<usize>> = HashMap::new();
        for (node, mut record, state) in std::mem::take(&mut self.outcomes) {
            // Shown only: a step that did not keep the column judges the same line.
            let line_code = record
                .as_object_mut()
                .and_then(|record| record.remove("code"))
                .and_then(|code| code.as_str().map(str::to_string));
            let key = key_of(&record);
            let label = key.and_then(code).or_else(|| code(&record["group"]));
            let places = if let Some(key) = key {
                self.keys.get(&key.to_string()).cloned().unwrap_or_default()
            } else {
                let several = record["files"].as_array();
                let parts = several.map_or_else(|| std::slice::from_ref(&record), Vec::as_slice);
                self.files.places(parts, "file")
            };
            let places: BTreeSet<Place> = places.into_iter().collect();
            let id = match &label {
                _ if is_totals(&record) => format!("totals {node}"),
                Some(label) => format!("code {}", label.to_uppercase()),
                None => record.to_string(),
            };
            let same = by_id.entry(id).or_default();
            // The same text in two unrelated tables is two records.
            let known = same.iter().copied().find(|&at| {
                let of = &entries[at].places;
                (of.is_empty() && places.is_empty()) || !of.is_disjoint(&places)
            });
            let at = known.unwrap_or_else(|| {
                entries.push(One {
                    label,
                    code: None,
                    places: BTreeSet::new(),
                    state: State::Passed,
                    steps: Vec::new(),
                });
                same.push(entries.len() - 1);
                entries.len() - 1
            });
            let one = &mut entries[at];
            one.places.extend(places);
            one.code = one.code.take().or(line_code);
            one.note(&node, state);
        }
        entries
    }

    fn records(mut self) -> RunRecords {
        let mut entries = self.entries();
        // What the worst step says of each row holds for every record on it.
        let mut rows: HashMap<Place, (State, String)> = HashMap::new();
        let mut mark = |place: Place, state: State, node: &str| {
            let known = rows.entry(place).or_insert((State::Passed, String::new()));
            if state > known.0 {
                *known = (state, node.to_string());
            }
        };
        for (node, places) in &self.found {
            for place in places {
                mark(*place, State::Failed, node);
            }
        }
        for one in entries.iter().filter(|one| one.state > State::Passed) {
            let Some((node, state)) = one.steps.iter().max_by_key(|(_, state)| *state) else {
                continue;
            };
            for place in &one.places {
                mark(*place, *state, node);
            }
        }
        for one in &mut entries {
            let worst = one.places.iter().filter_map(|p| rows.get(p));
            if let Some((state, node)) = worst.max_by_key(|(state, _)| *state) {
                one.note(node, *state);
            }
        }
        let listed = |wanted: State| {
            let found = || entries.iter().filter(|one| one.state == wanted);
            Listed {
                total: found().count(),
                records: found()
                    .take(RECORDS_SHOWN)
                    .map(|one| one.shown(&self.files))
                    .collect(),
            }
        };
        RunRecords {
            passed: listed(State::Passed),
            undecided: listed(State::Undecided),
        }
    }
}

impl One {
    fn note(&mut self, node: &str, state: State) {
        self.state = self.state.max(state);
        match self.steps.iter_mut().find(|(step, _)| step == node) {
            Some(step) => step.1 = step.1.max(state),
            None => self.steps.push((node.to_string(), state)),
        }
    }

    fn shown(&self, files: &Files) -> RunRecord {
        let mut sources: Vec<RecordSource> = Vec::new();
        let mut last = None;
        for &(file, row) in &self.places {
            if last != Some(file) {
                last = Some(file);
                let name = files.names.get(&files.order[file]);
                sources.push(RecordSource {
                    file_name: name.cloned().unwrap_or_default(),
                    rows: Vec::new(),
                });
            }
            if let Some(source) = sources.last_mut() {
                source.rows.push(row);
            }
        }
        let line = || {
            let row = self.places.first().map(|(_, row)| format!("Dòng {row}"))?;
            Some(with_code(self.code.as_deref(), &row))
        };
        RunRecord {
            label: self
                .label
                .clone()
                .or_else(line)
                .unwrap_or_else(|| "Tổng".to_string()),
            rows: match (&self.label, self.places.first()) {
                (_, None) => String::new(),
                (Some(_), _) => ALL_ROWS.to_string(),
                (None, Some((_, row))) => row.to_string(),
            },
            steps: self
                .steps
                .iter()
                .filter(|(_, state)| *state == self.state)
                .map(|(node, _)| node.clone())
                .collect(),
            sources,
        }
    }
}

/// Of a run just made; `names`: SHA-256 → name.
#[must_use]
pub(crate) fn records_of(set: &FindingSet, names: BTreeMap<String, String>) -> RunRecords {
    let mut judged = Judged::default();
    judged.files.names = names;
    for o in &set.outcomes {
        judged.outcomes.push(of_outcome(o));
    }
    for finding in &set.findings {
        judged.finding(&finding.evidence);
    }
    let mut read = BTreeSet::new();
    for table in set.tables.iter().filter(|t| read.insert(t.node.clone())) {
        of_table(&mut judged, table);
    }
    judged.records()
}

fn of_outcome(o: &RecordOutcome) -> (String, Value, State) {
    let flagged = o.has_finding || o.severity.is_some();
    let state = state(o.kind, o.outcome, flagged);
    (o.node.clone(), o.record_ref.clone(), state)
}

fn of_table(judged: &mut Judged, table: &UserReconciled) {
    let files = |side: &[FileRef]| -> Vec<(String, String)> {
        side.iter()
            .map(|f| (f.sha256.clone(), f.sheet.clone()))
            .collect()
    };
    let (left, right) = (files(&table.left), files(&table.right));
    let rows = |rows: &[SourceRow]| -> Vec<(usize, u32)> {
        rows.iter().map(|r| (usize::from(r.file), r.row)).collect()
    };
    for row in &table.table.rows {
        let key = json!(row.key);
        judged.key_rows(&key, &left, &rows(&row.left_rows));
        judged.key_rows(&key, &right, &rows(&row.right_rows));
    }
}

/// Of a stored run, or of its step `node` alone.
///
/// # Errors
///
/// A database error, or an outcome that cannot be read.
pub fn load_records(
    conn: &Connection,
    audit_run_id: &str,
    node: Option<&str>,
) -> rusqlite::Result<RunRecords> {
    let mut judged = Judged::default();
    load_names(conn, audit_run_id, &mut judged)?;
    let mut statement = conn.prepare(
        "SELECT evidence_json FROM audit_finding WHERE audit_run_id = ?1 ORDER BY rowid",
    )?;
    for evidence in statement.query_map([audit_run_id], |row| row.get::<_, String>(0))? {
        let evidence: Value = serde_json::from_str(&evidence?).unwrap_or_default();
        if node.is_none_or(|node| evidence["node"] == node) {
            judged.finding(&evidence);
        }
    }
    for stored in load_reconcile_results(conn, audit_run_id)? {
        let (left, right) = (stored_files(&stored.left), stored_files(&stored.right));
        for (side, file) in [(&stored.left, &left), (&stored.right, &right)] {
            name_files(&mut judged.files, side, file);
        }
        for row in stored.table["rows"].as_array().into_iter().flatten() {
            judged.key_rows(&row["key"], &left, &stored_rows(&row["left_rows"]));
            judged.key_rows(&row["key"], &right, &stored_rows(&row["right_rows"]));
        }
    }
    let mut statement = conn.prepare(
        "SELECT node_id, def_kind, record_ref, outcome, severity IS NOT NULL OR finding_id IS NOT NULL
         FROM record_outcome
         WHERE audit_run_id = ?1 AND (?2 IS NULL OR node_id = ?2) ORDER BY rowid",
    )?;
    let unreadable = |index: usize| {
        rusqlite::Error::InvalidColumnType(index, "outcome".into(), rusqlite::types::Type::Text)
    };
    judged.outcomes = statement
        .query_map(rusqlite::params![audit_run_id, node], |row| {
            let kind = DefinitionKind::parse(&row.get::<_, String>(1)?);
            let outcome = serde_json::from_value(Value::String(row.get(3)?));
            let record =
                serde_json::from_str(&row.get::<_, String>(2)?).map_err(|_| unreadable(2))?;
            let state = state(
                kind.ok_or_else(|| unreadable(1))?,
                outcome.map_err(|_| unreadable(3))?,
                row.get(4)?,
            );
            Ok((row.get(0)?, record, state))
        })?
        .collect::<rusqlite::Result<Vec<_>>>()?;
    Ok(judged.records())
}

fn load_names(conn: &Connection, audit_run_id: &str, judged: &mut Judged) -> rusqlite::Result<()> {
    let inputs: Option<String> = conn
        .query_row(
            "SELECT inputs_json FROM workflow_run WHERE audit_run_id = ?1",
            [audit_run_id],
            |row| row.get(0),
        )
        .optional()?
        .flatten();
    let inputs: Value = inputs
        .and_then(|text| serde_json::from_str(&text).ok())
        .unwrap_or_default();
    for file in inputs["sources"].as_array().into_iter().flatten() {
        if let (Some(sha256), Some(name)) = (file["sha256"].as_str(), file["file_name"].as_str()) {
            judged.files.name(sha256, name);
        }
    }
    Ok(())
}

/// The files of a stored side: listed under `files` when there are several.
fn parts_of(side: &Value) -> &[Value] {
    let several = side["files"].as_array();
    several.map_or_else(|| std::slice::from_ref(side), Vec::as_slice)
}

fn stored_files(side: &Value) -> Vec<(String, String)> {
    let text = |value: &Value| value.as_str().unwrap_or_default().to_string();
    let parts = parts_of(side).iter();
    parts
        .map(|f| (text(&f["sha256"]), text(&f["sheet"])))
        .collect()
}

fn name_files(files: &mut Files, side: &Value, of: &[(String, String)]) {
    for (part, (sha256, _)) in parts_of(side).iter().zip(of) {
        files.name(sha256, part["file_name"].as_str().unwrap_or_default());
    }
}

/// A stored row is its number, or `[file, number]` when a side has several files.
fn stored_rows(rows: &Value) -> Vec<(usize, u32)> {
    let rows = rows.as_array().into_iter().flatten();
    let number = |value: &Value| u32::try_from(value.as_u64()?).ok();
    rows.filter_map(|row| match row.as_array() {
        Some(pair) => Some((
            usize::try_from(pair.first()?.as_u64()?).ok()?,
            number(pair.get(1)?)?,
        )),
        None => Some((0, number(row)?)),
    })
    .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn judged(outcomes: Vec<(&str, Value, State)>) -> Judged {
        let mut judged = Judged::default();
        judged.files.names = [("a".into(), "a.xlsx".into()), ("b".into(), "b.xlsx".into())].into();
        let files = [("a".to_string(), "S".to_string())];
        for (key, rows) in [("HD1", [2, 3]), ("HD2", [4, 5]), ("HD3", [6, 7])] {
            let rows = rows.map(|row| (0, row));
            judged.key_rows(&json!([key]), &files, &rows);
        }
        judged.outcomes = outcomes
            .into_iter()
            .map(|(node, record, state)| (node.to_string(), record, state))
            .collect();
        judged
    }

    fn key(code: &str) -> Value {
        json!({ "key": [code] })
    }

    fn line(file: &str, row: u32) -> Value {
        json!({ "file": file, "sheet": "S", "rows": [row], "group": null })
    }

    fn labels(listed: &Listed) -> Vec<&str> {
        assert_eq!(listed.total, listed.records.len());
        listed.records.iter().map(|r| r.label.as_str()).collect()
    }

    /// A line check that flags row 5 keeps its order HD2 out of "Đạt", though
    /// the reconciliation passes the order; row 4 of that order goes with it.
    #[test]
    fn one_bad_line_keeps_its_order_out() {
        let got = judged(vec![
            ("so", key("HD1"), State::Passed),
            ("so", key("HD2"), State::Passed),
            ("so", key("HD3"), State::Passed),
            ("dong", line("a", 2), State::Passed),
            ("dong", line("a", 5), State::Failed),
            ("dong", line("a", 7), State::Undecided),
            ("dong", line("b", 5), State::Passed),
        ])
        .records();
        assert_eq!(labels(&got.passed), ["HD1", "Dòng 2", "Dòng 5"]);
        assert_eq!(got.passed.records[2].sources[0].file_name, "b.xlsx");
        assert_eq!(labels(&got.undecided), ["HD3", "Dòng 7"]);
        assert_eq!(got.undecided.records[0].steps, ["dong"]);
    }

    /// A line carries its code; a step that did not keep the column still judges the same line.
    #[test]
    fn a_line_is_shown_with_its_code() {
        let mut coded = line("a", 2);
        coded["code"] = json!("HD1");
        let got = judged(vec![
            ("loc", line("a", 2), State::Passed),
            ("dong", coded, State::Passed),
            ("dong", line("a", 5), State::Passed),
        ])
        .records();
        assert_eq!(labels(&got.passed), ["HD1 · Dòng 2", "Dòng 5"]);
        assert_eq!(got.passed.records[0].steps, ["loc", "dong"]);
        assert_eq!(got.passed.records[0].rows, "2");
    }

    /// A finding without an outcome (a code in several files) counts too.
    #[test]
    fn a_finding_is_enough_to_keep_a_record_out() {
        let mut run = judged(vec![
            ("so", key("HD1"), State::Passed),
            ("so", key("HD2"), State::Passed),
        ]);
        run.finding(&json!({
            "node": "tep",
            "sources": [{ "sha256": "a", "sheet": "S", "file_name": "a.xlsx", "rows": [3] }]
        }));
        // A wrong total says nothing of a single row.
        run.finding(&json!({
            "node": "tong", "record_ref": { "totals": true },
            "sources": [{ "sha256": "a", "sheet": "S", "file_name": "a.xlsx", "rows": [4, 5] }]
        }));
        assert_eq!(labels(&run.records().passed), ["HD2"]);
    }

    /// One order in several steps is one record; one text in unrelated tables is two.
    #[test]
    fn records_are_told_apart_by_their_rows() {
        let group = |file: &str, code: &str, rows: [u32; 2]| json!({ "file": file, "sheet": "S", "rows": rows, "group": [code] });
        let got = judged(vec![
            ("so", key("HD1"), State::Passed),
            ("kt", json!({ "keys": [["HD1"]] }), State::Passed),
            ("nhom", group("a", "hd1", [2, 3]), State::Passed),
            ("khac", group("b", "HD1", [2, 3]), State::Failed),
            ("tong1", json!({ "totals": true }), State::Passed),
            ("tong2", json!({ "totals": true }), State::Failed),
        ])
        .records();
        assert_eq!(labels(&got.passed), ["HD1", "Tổng"]);
        let rows: Vec<&str> = got.passed.records.iter().map(|r| r.rows.as_str()).collect();
        assert_eq!(rows, ["Tất cả", ""]);
        assert_eq!(got.passed.records[0].steps, ["so", "kt", "nhom"]);
        assert_eq!(got.passed.records[0].sources[0].rows, [2, 3]);
    }

    #[test]
    fn a_difference_nobody_reports_is_not_a_pass() {
        let of = |outcome| state(DefinitionKind::ReconcileSet, outcome, false);
        assert_eq!(of(Outcome::FullMatch), State::Passed);
        for outcome in [
            Outcome::NoMatch,
            Outcome::PartialMatch,
            Outcome::InsufficientData,
        ] {
            assert_eq!(of(outcome), State::Undecided);
        }
        let check = |outcome, flagged| state(DefinitionKind::CriteriaSet, outcome, flagged);
        assert_eq!(check(Outcome::NoMatch, false), State::Passed);
        assert_eq!(check(Outcome::NoMatch, true), State::Failed);
    }
}
