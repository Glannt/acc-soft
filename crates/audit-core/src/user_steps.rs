//! Results of the user-defined steps (CR-002, ADR-012 §5, WF-078): what a
//! "Tệp Excel" read, the reconciliation table built from two of them, and
//! the findings and per-record outcomes of a "Kiểm tra" step.
//!
//! Pure functions: no database, no files. Each finding and outcome carries
//! the definition version (key, version, SHA-256) and the file, sheet and
//! rows it came from, so a stored result traces back to its source. These
//! are personal settings checked by the user (Q-4), labelled
//! [`USER_DEFINED`], not accountant-approved rules.

use std::collections::BTreeMap;

use import_engine::profile::ProfileError;
use import_engine::source_schema::{ColumnSpec, SourceSchema, TableGrain};
use import_engine::source_table::{CellValue, SourceTable};
use serde::Serialize;
use serde_json::{Value, json};

use crate::criteria::{self, CriteriaSet, Outcome, RecordResult, Truth};
use crate::definition_store::DefinitionKind;
use crate::finding::{Finding, Severity};
use crate::reconcile_tables::{Presence, ReconcileSet, ReconcileTable};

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

/// What a "Tệp Excel" step gives.
#[derive(Debug, Clone)]
pub struct UserTable {
    pub file: FileRef,
    /// The schema the file was read with (WF-089: builds the order table).
    pub schema: SourceSchema,
    /// The line table's columns.
    pub columns: Vec<ColumnSpec>,
    /// The line table.
    pub table: SourceTable,
}

impl UserTable {
    /// The columns and records of the table a step reads (WF-089).
    ///
    /// # Errors
    ///
    /// `TABLE_ORDER_UNAVAILABLE`: the order table of a file without a group column.
    pub fn pick(
        &self,
        grain: Option<TableGrain>,
    ) -> Result<(Vec<ColumnSpec>, SourceTable), ProfileError> {
        crate::order_table::select(&self.schema, &self.table, grain)
    }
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

/// How a record is shown: its group, its row, or its reconciliation key.
#[must_use]
pub fn record_label(result: &RecordResult) -> String {
    result.group.as_ref().map_or_else(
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
    let (columns, table) = input.pick(set.table).map_err(|e| vec![e])?;
    let results = criteria::evaluate(set, &columns, &input.schema.column_groups, &table.records)?;
    let checked = results
        .into_iter()
        .map(|result| Checked {
            label: record_label(&result),
            record_ref: json!({
                "file": input.file.sha256,
                "sheet": input.file.sheet,
                "rows": result.rows,
                "group": result.group,
            }),
            sources: vec![source(&input.file, &result.rows)],
            result,
        })
        .collect();
    // WF-105: a prefix table reports its compiled rules.
    Ok(finish(
        node,
        criteria,
        &set.compiled(&columns),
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
    let results = criteria::evaluate(set, &input.columns, &[], &records)?;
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
                label: result.group.as_ref().map_or_else(
                    || keys.first().map(|key| key.join(" · ")).unwrap_or_default(),
                    |group| group.join(" · "),
                ),
                record_ref: json!({ "keys": keys, "group": result.group }),
                sources: vec![source(&input.left, &left), source(&input.right, &right)],
                result,
            }
        })
        .collect();
    let set = set.compiled(&input.columns);
    Ok(finish(node, criteria, &set, Some(&input.set), checked))
}
