//! WF-124 (CR-014 §3): a criteria set written as "Nếu – thì" rules
//! (`combination.kind = CONDITIONAL`).
//!
//! A rule: **when** 0–3 conditions all hold (each a criterion that holds or
//! does not), **then** each of 1–5 next criteria is required (`REQUIRE`),
//! forbidden (`FORBID`) or left free (`OPTIONAL`). When the conditions do not
//! hold the rule passes, unless `otherwise` is on: then each next criterion
//! gets the opposite action (REQUIRE ↔ FORBID; OPTIONAL stays OPTIONAL).
//! A rule is checked on each line (`ROW`) or on each group of the set's key
//! (`GROUP`), where a line criterion says "at least one line" / "every line".
//!
//! The set compiles into at most two ordinary `RULES` sets, one per scope,
//! so the engine, the three-valued logic and the stored results are those of
//! every other set. Per non-optional next criterion `t`:
//! `when AND t` (FORBID) or `when AND NOT t` (REQUIRE), id `{rule}.{t}`;
//! with `otherwise`, also `NOT(when) AND <opposite>`, id `{rule}.{t}.nguoc_lai`.
//! In the `GROUP` part a criterion read "at least one line" is `{id}@any`,
//! "every line" `{id}@all`.

use std::collections::{HashMap, HashSet};

use import_engine::profile::ProfileError;
use import_engine::source_schema::{ColumnGroup, ColumnSpec};
use import_engine::source_table::{CellValue, TableRecord};
use serde::{Deserialize, Serialize};

use super::{
    Combination, CriteriaSet, Criterion, Expr, Grain, MAX_NAME_CHARS, Outcome, Quantifier,
    RecordResult, Rule, Truth, cell_value, check_message, criterion_truth, problem, reads,
    valid_id,
};
use crate::finding::Severity;

pub const MAX_CONDITIONAL_RULES: usize = 20;
pub const MAX_CONDITIONS: usize = 3;
pub const MAX_TARGETS: usize = 5;
pub const MAX_CONDITIONAL_CRITERIA: usize = 30;
/// Suffix of the rule a rule's "Ngược lại" compiles into.
const OTHERWISE: &str = "nguoc_lai";

const fn yes() -> bool {
    true
}

/// Where a rule is checked.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "SCREAMING_SNAKE_CASE")]
pub enum RuleScope {
    Row,
    Group,
}

/// What a rule asks of a next criterion.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "SCREAMING_SNAKE_CASE")]
pub enum Action {
    Require,
    Forbid,
    Optional,
}

impl Action {
    const fn opposite(self) -> Self {
        match self {
            Self::Require => Self::Forbid,
            Self::Forbid => Self::Require,
            Self::Optional => Self::Optional,
        }
    }
}

/// One "Nếu" condition.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Condition {
    pub criterion: String,
    /// `false`: the condition is that the criterion does **not** hold.
    #[serde(default = "yes")]
    pub holds: bool,
    /// `GROUP` scope, line column: at least one line / every line.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub quantifier: Option<Quantifier>,
}

/// One next criterion of a rule.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Target {
    pub criterion: String,
    pub action: Action,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub quantifier: Option<Quantifier>,
    /// Finding text when the action is not met; unused for `OPTIONAL`.
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub message: String,
    /// Finding text of the "Ngược lại" branch.
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub otherwise_message: String,
}

/// One "Nếu – thì" rule.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ConditionalRule {
    /// `r1`, `sale_hd`… (`a-z`, `0-9`, `_`).
    pub id: String,
    pub name: String,
    #[serde(default = "yes")]
    pub enabled: bool,
    pub scope: RuleScope,
    /// All must hold (AND); empty = "Luôn luôn".
    #[serde(default)]
    pub when: Vec<Condition>,
    pub then: Vec<Target>,
    #[serde(default)]
    pub otherwise: bool,
    pub severity: Severity,
}

/// Structural checks of a `CONDITIONAL` set (`ids`: its criterion ids).
pub(super) fn validate(
    set: &CriteriaSet,
    rules: &[ConditionalRule],
    ids: &HashSet<&str>,
    errors: &mut Vec<ProfileError>,
) {
    if set.criteria.len() > MAX_CONDITIONAL_CRITERIA {
        errors.push(problem(
            "CONDITIONAL_CRITERIA_TOO_MANY",
            format!("Tối đa {MAX_CONDITIONAL_CRITERIA} tiêu chí."),
        ));
    }
    for criterion in &set.criteria {
        check_criterion(criterion, errors);
    }
    if rules.is_empty() || rules.len() > MAX_CONDITIONAL_RULES {
        errors.push(problem(
            "CONDITIONAL_RULES_COUNT_INVALID",
            format!("Cần 1–{MAX_CONDITIONAL_RULES} quy tắc."),
        ));
    }
    if set.severity.contains_key(&Outcome::FullMatch) {
        errors.push(problem(
            "RULES_FULL_MATCH_SEVERITY_UNEXPECTED",
            "Mức độ khi không đạt đặt ở từng quy tắc.".to_string(),
        ));
    }
    let mut rule_ids = HashSet::new();
    for rule in rules {
        if !valid_id(&rule.id) {
            errors.push(problem(
                "RULE_ID_INVALID",
                format!(
                    "Mã quy tắc “{}” chỉ gồm a–z, 0–9 và _, bắt đầu bằng chữ.",
                    rule.id
                ),
            ));
        } else if !rule_ids.insert(rule.id.as_str()) {
            errors.push(problem(
                "RULE_ID_DUPLICATE",
                format!("Mã quy tắc “{}” bị trùng.", rule.id),
            ));
        }
        check_rule(set, rule, ids, errors);
    }
}

fn check_criterion(criterion: &Criterion, errors: &mut Vec<ProfileError>) {
    let label = criterion.label.as_deref().unwrap_or("").trim();
    let section = criterion.section.as_deref().unwrap_or("").trim();
    if label.is_empty()
        || label.chars().count() > MAX_NAME_CHARS
        || section.chars().count() > MAX_NAME_CHARS
    {
        errors.push(problem(
            "CRITERION_LABEL_INVALID",
            format!(
                "Tiêu chí “{}”: tên cần 1–{MAX_NAME_CHARS} ký tự, nhóm tối đa {MAX_NAME_CHARS}.",
                criterion.id
            ),
        ));
    }
    if criterion.quantifier.is_some() {
        errors.push(problem(
            "CRITERION_QUANTIFIER_UNEXPECTED",
            format!(
                "Tiêu chí “{}”: “ít nhất 1 dòng / mọi dòng” chọn trong quy tắc, không ở tiêu chí.",
                criterion.id
            ),
        ));
    }
}

fn check_rule(
    set: &CriteriaSet,
    rule: &ConditionalRule,
    ids: &HashSet<&str>,
    errors: &mut Vec<ProfileError>,
) {
    let name = rule.name.trim();
    if name.is_empty() || name.chars().count() > MAX_NAME_CHARS {
        errors.push(problem(
            "RULE_NAME_INVALID",
            format!("Quy tắc “{}”: tên cần 1–{MAX_NAME_CHARS} ký tự.", rule.id),
        ));
    }
    if rule.when.len() > MAX_CONDITIONS {
        errors.push(problem(
            "RULE_CONDITIONS_TOO_MANY",
            format!("Quy tắc “{}”: tối đa {MAX_CONDITIONS} điều kiện.", rule.id),
        ));
    }
    if rule.then.is_empty() || rule.then.len() > MAX_TARGETS {
        errors.push(problem(
            "RULE_TARGETS_COUNT_INVALID",
            format!(
                "Quy tắc “{}”: cần 1–{MAX_TARGETS} tiêu chí tiếp theo.",
                rule.id
            ),
        ));
    }
    if rule.otherwise && rule.when.is_empty() {
        errors.push(problem(
            "RULE_OTHERWISE_NEEDS_CONDITION",
            format!(
                "Quy tắc “{}”: “Ngược lại” cần ít nhất một điều kiện “Nếu”.",
                rule.id
            ),
        ));
    }
    if rule.scope == RuleScope::Group && matches!(set.grain, Grain::Row) {
        errors.push(problem(
            "RULE_SCOPE_NEEDS_GROUP",
            format!(
                "Quy tắc “{}”: xét theo nhóm cần chọn cột nhóm cho bộ tiêu chí.",
                rule.id
            ),
        ));
    }
    let refs = rule
        .when
        .iter()
        .map(|c| (c.criterion.as_str(), c.quantifier))
        .chain(
            rule.then
                .iter()
                .map(|t| (t.criterion.as_str(), t.quantifier)),
        );
    for (criterion, quantifier) in refs {
        if !ids.contains(criterion) {
            errors.push(problem(
                "RULE_CRITERION_UNKNOWN",
                format!("Quy tắc “{}”: không có tiêu chí “{criterion}”.", rule.id),
            ));
        }
        if rule.scope == RuleScope::Row && quantifier.is_some() {
            errors.push(problem(
                "RULE_QUANTIFIER_UNEXPECTED",
                format!(
                    "Quy tắc “{}”: “ít nhất 1 dòng / mọi dòng” chỉ dùng khi xét theo nhóm.",
                    rule.id
                ),
            ));
        }
    }
    let mut targets = HashSet::new();
    for target in &rule.then {
        if !targets.insert(target.criterion.as_str()) {
            errors.push(problem(
                "RULE_TARGET_DUPLICATE",
                format!(
                    "Quy tắc “{}”: tiêu chí “{}” có hai lần ở phần “thì”.",
                    rule.id, target.criterion
                ),
            ));
        }
        if target.action == Action::Optional {
            continue;
        }
        let codes = ["RULE_MESSAGE_INVALID", "RULE_MESSAGE_NOT_NEUTRAL"];
        check_message(
            &target.message,
            &format!("Quy tắc “{}”: câu báo", rule.id),
            codes,
            errors,
        );
        if rule.otherwise {
            check_message(
                &target.otherwise_message,
                &format!("Quy tắc “{}”: câu báo khi ngược lại", rule.id),
                codes,
                errors,
            );
        }
    }
}

/// Column checks: every declared criterion as on a line; the `GROUP` rules
/// for the group key and "at least one line / every line" only, so a wrong
/// column is not reported twice.
pub(super) fn check_columns(
    set: &CriteriaSet,
    rules: &[ConditionalRule],
    columns: &[ColumnSpec],
    groups: &[ColumnGroup],
) -> Result<(), Vec<ProfileError>> {
    let lines = CriteriaSet {
        grain: Grain::Row,
        combination: Combination::Rules { rules: Vec::new() },
        ..set.clone()
    };
    let mut errors = lines
        .check_columns(columns, groups)
        .err()
        .unwrap_or_default();
    if matches!(set.grain, Grain::Group { .. }) {
        let group = compile(set, rules, RuleScope::Group);
        errors.extend(
            group
                .check_columns(columns, groups)
                .err()
                .unwrap_or_default()
                .into_iter()
                .filter(|e| {
                    e.code.starts_with("CRITERION_QUANTIFIER")
                        || e.code.starts_with("CRITERIA_GROUP")
                }),
        );
    }
    if errors.is_empty() {
        Ok(())
    } else {
        Err(errors)
    }
}

/// CR-014 §3.7: places listed when a run stops, then one line with the rest.
pub const MAX_STOP_PLACES: usize = 100;
/// CR-014 §3.7: the codes of a stopped run (data, not the set, is the cause).
pub const STOP_CODES: [&str; 5] = [
    "CONDITIONAL_CELL_INVALID",
    "CONDITIONAL_CELL_BLANK",
    "CONDITIONAL_CELL_NOT_FOR_TEST",
    "CONDITIONAL_GROUP_KEY_BLANK",
    "CONDITIONAL_UNDETERMINED_MORE",
];

/// CR-014 §3.7: where each undetermined record of `part` comes from, with
/// its first source row. Names rows, columns, criteria and reason codes;
/// never a cell value.
pub(super) fn undetermined(
    part: &CriteriaSet,
    columns: &[ColumnSpec],
    groups: &[ColumnGroup],
    records: &[TableRecord],
    results: &[RecordResult],
) -> Vec<(u32, ProfileError)> {
    let label = |key: &str| {
        columns
            .iter()
            .find(|c| c.key == key)
            .and_then(|c| c.label.clone())
            .unwrap_or_else(|| key.to_string())
    };
    let by_row: HashMap<u32, &TableRecord> = records
        .iter()
        .filter_map(|r| r.source_rows().first().map(|row| (*row, r)))
        .collect();
    let mut out = Vec::new();
    for result in results
        .iter()
        .filter(|r| r.outcome == Outcome::InsufficientData)
    {
        let first = result.rows.first().copied().unwrap_or(0);
        let truth_of = |id: &str| {
            result
                .criteria
                .iter()
                .find(|(c, _)| c == id)
                .map(|(_, t)| *t)
        };
        let mut seen = HashSet::new();
        for (id, _) in result.rules.iter().filter(|(_, t)| *t == Truth::Unknown) {
            let Some(rule) = part.rules().iter().find(|r| r.id == *id) else {
                continue;
            };
            let name = &rule.name;
            if let (Grain::Group { key }, None) = (&part.grain, &result.group) {
                if seen.insert((first, String::new())) {
                    let keys: Vec<String> = key.iter().map(|k| format!("“{}”", label(k))).collect();
                    out.push((
                        first,
                        problem(
                            "CONDITIONAL_GROUP_KEY_BLANK",
                            format!(
                                "Dòng {first}: cột nhóm {} trống, không xét được quy tắc theo nhóm (quy tắc {name}).",
                                keys.join(", ")
                            ),
                        ),
                    ));
                }
                continue;
            }
            let group = result
                .group
                .as_ref()
                .map(|g| format!(", nhóm {}", g.join(" · ")))
                .unwrap_or_default();
            let mut ids = Vec::new();
            criterion_ids(&rule.expr, &mut ids);
            for criterion in ids
                .iter()
                .filter(|id| truth_of(id) == Some(Truth::Unknown))
                .filter_map(|id| part.criteria.iter().find(|c| c.id == *id))
            {
                let keys = reads(criterion, groups);
                let shown = criterion.label.as_deref().unwrap_or(&criterion.id);
                for record in result.rows.iter().filter_map(|row| by_row.get(row)) {
                    let values: Vec<&CellValue> =
                        keys.iter().map(|k| cell_value(record, k)).collect();
                    if criterion_truth(criterion, &keys, &values) != Truth::Unknown {
                        continue;
                    }
                    let cell = |k: &str| record.cells.get(k);
                    let (code, reason, key) = cause(record, &keys, &criterion.column);
                    let row = cell(key).and_then(|c| c.row).unwrap_or(record.row);
                    if !seen.insert((row, key.to_string())) {
                        continue;
                    }
                    let letter = cell(key)
                        .map(|c| c.column.clone())
                        .or_else(|| {
                            columns
                                .iter()
                                .find(|c| c.key == key)
                                .and_then(|c| c.letter.clone())
                        })
                        .filter(|l| !l.is_empty())
                        .map(|l| format!("{l} "))
                        .unwrap_or_default();
                    out.push((
                        first,
                        problem(
                            code,
                            format!(
                                "Dòng {row}, cột {letter}“{}” — tiêu chí “{shown}” (quy tắc {name}{group}): {reason}.",
                                label(key)
                            ),
                        ),
                    ));
                }
            }
        }
    }
    out
}

/// Why a criterion is unknown on a line, and the column to show: an invalid
/// cell first, then a blank one, else a value the test cannot use.
fn cause<'a>(
    record: &TableRecord,
    keys: &[&'a str],
    column: &'a str,
) -> (&'static str, String, &'a str) {
    let value = |k: &str| record.cells.get(k).map(|c| &c.value);
    let invalid = keys.iter().find_map(|k| match value(k) {
        Some(CellValue::Invalid(code)) => Some((
            "CONDITIONAL_CELL_INVALID",
            format!("ô sai định dạng ({code})"),
            *k,
        )),
        _ => None,
    });
    let blank = || {
        keys.iter()
            .find(|k| matches!(value(k), None | Some(CellValue::Missing)))
            .map(|k| {
                (
                    "CONDITIONAL_CELL_BLANK",
                    "ô trống, tiêu chí đặt ô trống là không xác định".to_string(),
                    *k,
                )
            })
    };
    invalid.or_else(blank).unwrap_or((
        "CONDITIONAL_CELL_NOT_FOR_TEST",
        "giá trị ô không dùng được cho phép thử của tiêu chí".to_string(),
        keys.first().copied().unwrap_or(column),
    ))
}

/// Places in source order, at most [`MAX_STOP_PLACES`], then how many more.
pub(super) fn stop_list(mut stops: Vec<(u32, ProfileError)>) -> Vec<ProfileError> {
    stops.sort_by_key(|(row, _)| *row);
    let more = stops.len().saturating_sub(MAX_STOP_PLACES);
    let mut errors: Vec<ProfileError> = stops
        .into_iter()
        .take(MAX_STOP_PLACES)
        .map(|(_, e)| e)
        .collect();
    if more > 0 {
        errors.push(problem(
            "CONDITIONAL_UNDETERMINED_MORE",
            format!("Còn {more} chỗ không xác định khác."),
        ));
    }
    errors
}

fn criterion_ids(expr: &Expr, out: &mut Vec<String>) {
    match expr {
        Expr::Criterion { id } => {
            if !out.contains(id) {
                out.push(id.clone());
            }
        }
        Expr::And { items } | Expr::Or { items } => {
            for item in items {
                criterion_ids(item, out);
            }
        }
        Expr::Not { item } => criterion_ids(item, out),
    }
}

/// The `RULES` sets a `CONDITIONAL` set evaluates as: the `ROW` rules, then
/// the `GROUP` rules; a scope without a rule to check is left out (both left
/// out: one `ROW` set without rules, so every line passes).
pub(super) fn parts(set: &CriteriaSet, rules: &[ConditionalRule]) -> Vec<CriteriaSet> {
    let mut out: Vec<CriteriaSet> = [RuleScope::Row, RuleScope::Group]
        .into_iter()
        .map(|scope| compile(set, rules, scope))
        .filter(|part| !part.rules().is_empty())
        .collect();
    if out.is_empty() {
        out.push(CriteriaSet {
            grain: Grain::Row,
            criteria: Vec::new(),
            combination: Combination::Rules { rules: Vec::new() },
            ..set.clone()
        });
    }
    out
}

fn compile(set: &CriteriaSet, rules: &[ConditionalRule], scope: RuleScope) -> CriteriaSet {
    let mut criteria: Vec<Criterion> = Vec::new();
    let mut leaf = |id: &str, quantifier: Option<Quantifier>| -> Expr {
        let key = match quantifier {
            None => id.to_string(),
            Some(Quantifier::AnyLine) => format!("{id}@any"),
            Some(Quantifier::AllLines) => format!("{id}@all"),
        };
        if !criteria.iter().any(|c| c.id == key) {
            // Validated: every referenced id exists.
            if let Some(found) = set.criteria.iter().find(|c| c.id == id) {
                criteria.push(Criterion {
                    id: key.clone(),
                    quantifier,
                    ..found.clone()
                });
            }
        }
        Expr::Criterion { id: key }
    };
    let mut compiled = Vec::new();
    for rule in rules.iter().filter(|r| r.enabled && r.scope == scope) {
        let when: Vec<Expr> = rule
            .when
            .iter()
            .map(|c| {
                let item = leaf(&c.criterion, c.quantifier);
                if c.holds {
                    item
                } else {
                    Expr::Not {
                        item: Box::new(item),
                    }
                }
            })
            .collect();
        for target in rule.then.iter().filter(|t| t.action != Action::Optional) {
            let item = leaf(&target.criterion, target.quantifier);
            let hit = |action: Action| match action {
                Action::Forbid => item.clone(),
                _ => Expr::Not {
                    item: Box::new(item.clone()),
                },
            };
            let mut items = when.clone();
            items.push(hit(target.action));
            compiled.push(Rule {
                id: format!("{}.{}", rule.id, target.criterion),
                name: rule.name.clone(),
                expr: Expr::And { items },
                message: target.message.clone(),
                severity: rule.severity,
            });
            if rule.otherwise {
                let not_when = Expr::Not {
                    item: Box::new(Expr::And {
                        items: when.clone(),
                    }),
                };
                compiled.push(Rule {
                    id: format!("{}.{}.{OTHERWISE}", rule.id, target.criterion),
                    name: rule.name.clone(),
                    expr: Expr::And {
                        items: vec![not_when, hit(target.action.opposite())],
                    },
                    message: target.otherwise_message.clone(),
                    severity: rule.severity,
                });
            }
        }
    }
    CriteriaSet {
        grain: match scope {
            RuleScope::Row => Grain::Row,
            RuleScope::Group => set.grain.clone(),
        },
        criteria,
        combination: Combination::Rules { rules: compiled },
        ..set.clone()
    }
}
