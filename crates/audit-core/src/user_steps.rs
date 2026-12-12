//! Results of the user-defined steps (CR-002, ADR-012 §5, WF-078): what a
//! "Tệp Excel" read, the reconciliation table built from two of them, and
//! the findings and per-record outcomes of a "Kiểm tra" step.
//!
//! Pure functions: no database, no files. Each finding and outcome carries
//! the definition version (key, version, SHA-256) and the file, sheet and
//! rows it came from, so a stored result traces back to its source. These
//! are personal settings checked by the user (Q-4), labelled
//! [`USER_DEFINED`], not accountant-approved rules.

use std::collections::{BTreeMap, BTreeSet};

use import_engine::profile::ProfileError;
use import_engine::source_schema::{ColumnSpec, ColumnType, SourceSchema};
use import_engine::source_table::{
    CellValue, SourceTable, TableCell, TableIssue, TableRecord, group_of,
};
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};

use crate::criteria::{self, CriteriaSet, Outcome, RecordResult, Truth};
use crate::definition_store::DefinitionKind;
use crate::finding::{Finding, Severity};
use crate::reconcile_tables::{
    Aggregation, BlankAs, Presence, ReconcileSet, ReconcileTable, Term, side_value,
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

/// What a "Tệp Excel", "Lọc bảng" or "Gom nhóm" step gives.
#[derive(Debug, Clone)]
pub struct UserTable {
    pub file: FileRef,
    /// The schema the file was read with (its name names the file in messages).
    pub schema: SourceSchema,
    /// The table's columns: the file's, or what a "Lọc bảng" kept or a
    /// "Gom nhóm" made.
    pub columns: Vec<ColumnSpec>,
    pub table: SourceTable,
    /// The columns a "Gom nhóm" step grouped by (each record is a group);
    /// empty for a table of lines.
    pub group_by: Vec<String>,
}

/// CR-023 "Lọc bảng": what to keep of a table.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TableFilter {
    /// Column keys to keep.
    pub columns: Vec<String>,
    /// Keep only lines whose cell in this column, as read (spaces around
    /// and case ignored), is one of these values.
    pub rows: Option<(String, Vec<String>)>,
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
/// `FILTER_COLUMN_UNKNOWN` for a column the table does not have.
pub fn filter_table(input: &UserTable, filter: &TableFilter) -> Result<UserTable, ProfileError> {
    let known = |key: &str| input.columns.iter().any(|c| c.key == key);
    if let Some(key) = filter.columns.iter().find(|key| !known(key)) {
        return Err(unknown_column(key));
    }
    let mut output = input.clone();
    if let Some((column, values)) = &filter.rows {
        if !known(column) {
            return Err(unknown_column(column));
        }
        let wanted: Vec<String> = values.iter().map(|v| v.trim().to_lowercase()).collect();
        let before = output.table.records.len();
        output.table.records.retain(|record| {
            record
                .cells
                .get(column)
                .and_then(|cell| cell.raw.as_deref())
                .is_some_and(|raw| wanted.contains(&raw.trim().to_lowercase()))
        });
        output.table.filtered_rows += before - output.table.records.len();
    }
    output.columns.retain(|c| filter.columns.contains(&c.key));
    for record in &mut output.table.records {
        record.cells.retain(|key, _| filter.columns.contains(key));
    }
    Ok(output)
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
}

pub const MAX_GROUP_BY: usize = 3;
/// What joined values are separated by.
pub const JOIN_SEPARATOR: &str = ", ";

/// A value made from several lines: no column letter of its own; its source
/// is the group's rows.
fn made(value: CellValue) -> TableCell {
    let raw = match &value {
        CellValue::Money(amount) => Some(amount.to_string()),
        CellValue::Decimal(text) | CellValue::Text(text) => Some(text.clone()),
        _ => None,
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
    let cells: Vec<(&TableCell, u32)> = lines
        .iter()
        .filter_map(|r| r.cells.get(key).map(|c| (c, r.row)))
        .collect();
    let present: Vec<&(&TableCell, u32)> = cells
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
        if errors.is_empty() {
            Ok(())
        } else {
            Err(errors)
        }
    }

    fn chosen(&self, key: &str) -> bool {
        [&self.by, &self.once, &self.sum, &self.join]
            .iter()
            .any(|list| list.iter().any(|k| k == key))
    }

    /// The columns of the grouped table, in the order of the input: the
    /// chosen ones; a joined column is text.
    #[must_use]
    pub fn columns(&self, input: &[ColumnSpec]) -> Vec<ColumnSpec> {
        input
            .iter()
            .filter(|c| self.chosen(&c.key))
            .map(|c| {
                let mut c = c.clone();
                if self.join.contains(&c.key) {
                    c.data_type = ColumnType::Text;
                }
                c
            })
            .collect()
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
        match group_of(record, &group.by) {
            Some(key) => {
                if !members.contains_key(&key) {
                    order.push(key.clone());
                }
                members.entry(key).or_default().push(record);
            }
            None => keyless.extend(record.source_rows()),
        }
    }
    let mut unknown: BTreeMap<&str, Vec<u32>> = BTreeMap::new();
    let records = order
        .iter()
        .map(|key| {
            let lines = &members[key];
            let first = lines[0];
            let mut cells = BTreeMap::new();
            for column in &columns {
                let key = column.key.as_str();
                let cell = if group.by.iter().any(|k| k == key) {
                    first
                        .cells
                        .get(key)
                        .cloned()
                        .unwrap_or_else(|| made(CellValue::Missing))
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
                } else {
                    made(joined(lines, key))
                };
                if matches!(cell.value, CellValue::Invalid(_)) {
                    unknown.entry(key).or_default().push(first.row);
                }
                cells.insert(column.key.clone(), cell);
            }
            TableRecord {
                row: first.row,
                cells,
                group_rows: lines.iter().flat_map(|r| r.source_rows()).collect(),
            }
        })
        .collect();
    let mut table = input.clone();
    table.records = records;
    if !keyless.is_empty() {
        table.issues.push(TableIssue {
            code: "GROUP_KEY_MISSING",
            blocking: false,
            column: None,
            rows: keyless,
            message: "Dòng để trống ở cột nhóm theo: không xếp được vào nhóm nào.".to_string(),
        });
    }
    for (key, rows) in unknown {
        table.issues.push(TableIssue {
            code: "GROUP_VALUE_UNKNOWN",
            blocking: false,
            column: Some(key.to_string()),
            message: format!(
                "Cột “{key}”: {} nhóm chưa đủ dữ liệu (các dòng ghi khác nhau hoặc ô không hợp lệ).",
                rows.len()
            ),
            rows,
        });
    }
    Ok((columns, table))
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
    pub left: FileRef,
    pub right: FileRef,
    /// Schema names of the two files, as messages name them (WF-104).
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
}

/// How a record of a file is shown: its group (values of the "Gom nhóm"
/// columns) or its row.
#[must_use]
pub fn record_label(result: &RecordResult, group: Option<&[String]>) -> String {
    group.map_or_else(
        || format!("Dòng {}", result.rows.first().copied().unwrap_or(0)),
        |group| group.join(" · "),
    )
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
            criteria: Vec::new(),
            has_finding: false,
        })
        .collect()
}

/// WF-104 (CR-008 §3): one finding per key found on one side only, for each
/// side the set reports, with the outcomes of every row (those reported carry
/// the severity and their finding). Keyless rows are not keys and are never
/// reported; a duplicate key on both sides is `BOTH`, not reported here.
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
        let (severity, reason, found, absent, file, rows) = match row.presence {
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
                "sources": [source(file, rows)],
            }),
        });
        outcome.severity = Some(severity);
        outcome.has_finding = true;
    }
    (findings, outcomes)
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
                "sources": [source(&input.left, &row.left_rows), source(&input.right, &row.right_rows)],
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
                "sources": [source(&input.left, &row.left_rows), source(&input.right, &row.right_rows)],
            }),
        });
        outcome.severity = Some(outcome.severity.map_or(severity, |s| s.min(severity)));
        outcome.has_finding = true;
    }
}

fn source(file: &FileRef, rows: &[u32]) -> Value {
    json!({
        "file_name": file.file_name,
        "sha256": file.sha256,
        "sheet": file.sheet,
        "schema": file.schema,
        "rows": rows,
    })
}

/// One evaluated record before it becomes a finding and an outcome.
struct Checked {
    result: RecordResult,
    label: String,
    record_ref: Value,
    sources: Vec<Value>,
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
            let message = if failed.is_empty() {
                set.message.clone()
            } else {
                failed
                    .iter()
                    .map(|r| r.message.as_str())
                    .collect::<Vec<_>>()
                    .join("; ")
            };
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
        });
    }
    (findings, outcomes)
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
            Checked {
                label: record_label(&result, group.as_deref()),
                record_ref: json!({
                    "file": input.file.sha256,
                    "sheet": input.file.sheet,
                    "rows": result.rows,
                    "group": group,
                }),
                sources: vec![source(&input.file, &result.rows)],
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
                .filter_map(|row| input.table.rows.get((*row as usize).saturating_sub(1)))
                .collect();
            let keys: Vec<&Vec<String>> = rows.iter().map(|row| &row.key).collect();
            let left: Vec<u32> = rows.iter().flat_map(|row| row.left_rows.clone()).collect();
            let right: Vec<u32> = rows.iter().flat_map(|row| row.right_rows.clone()).collect();
            Checked {
                label: keys.first().map(|key| key.join(" · ")).unwrap_or_default(),
                record_ref: json!({ "keys": keys }),
                sources: vec![source(&input.left, &left), source(&input.right, &right)],
                result,
            }
        })
        .collect();
    let set = set.compiled(&input.columns);
    Ok(finish(node, criteria, &set, Some(&input.set), checked))
}
