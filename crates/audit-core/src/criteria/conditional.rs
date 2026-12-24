//! WF-124 (CR-014 §3): a criteria set written as "Nếu – thì" rules
//! (`combination.kind = CONDITIONAL`).
//!
//! A rule: **when** its conditions hold (each a criterion that holds or
//! does not; joined by VÀ, or HOẶC since CR-030), **then** each of 1–5 next criteria is required (`REQUIRE`),
//! forbidden (`FORBID`) or left free (`OPTIONAL`). When the conditions do not
//! hold the rule passes, unless `otherwise` is on: then each next criterion
//! gets the opposite action (REQUIRE ↔ FORBID; OPTIONAL stays OPTIONAL).
//! A rule is checked on each record of the input table (CR-027: a "Gom
//! nhóm" step makes one record per group).
//!
//! The set compiles into one ordinary `RULES` set, so the engine, the three-valued logic and the stored results are those of
//! every other set. Per non-optional next criterion `t`:
//! `when AND t` (FORBID) or `when AND NOT t` (REQUIRE), id `{rule}.{t}`;
//! with `otherwise`, also `NOT(when) AND <opposite>`, id `{rule}.{t}.nguoc_lai`.

use std::collections::{HashMap, HashSet};

use import_engine::profile::ProfileError;
use import_engine::source_schema::ColumnSpec;
use import_engine::source_table::{CellValue, SourceRow, TableRecord};
use serde::{Deserialize, Serialize};

use super::{
    Combination, CriteriaSet, Criterion, Expr, MAX_NAME_CHARS, Outcome, RecordResult, Rule, Truth,
    cell_value, check_message, criterion_truth, problem, reads, valid_id,
};
use crate::finding::Severity;

pub const MAX_CONDITIONAL_RULES: usize = 200;
pub const MAX_CONDITIONS: usize = 50;
pub const MAX_TARGETS: usize = 50;
pub const MAX_CONDITIONAL_CRITERIA: usize = 200;
/// Suffix of the rule a rule's "Ngược lại" compiles into.
const OTHERWISE: &str = "nguoc_lai";

const fn yes() -> bool {
    true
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
    /// CR-030: joined to the previous condition by HOẶC instead of VÀ. VÀ binds
    /// first: `A VÀ B HOẶC C` is `(A VÀ B) HOẶC C`. Ignored on the first one.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub or: bool,
}

/// One next criterion of a rule.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Target {
    pub criterion: String,
    pub action: Action,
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
    /// AND, or OR where a condition says so (CR-030); empty = "Luôn luôn".
    #[serde(default)]
    pub when: Vec<Condition>,
    pub then: Vec<Target>,
    /// CR-024: the "Ngược lại thì" branch, checked when "Nếu" does not hold.
    #[serde(default, rename = "else", skip_serializing_if = "Vec::is_empty")]
    pub else_then: Vec<Target>,
    /// CR-014: the old "Ngược lại" (same criteria, opposite action); kept for older sets.
    #[serde(default)]
    pub otherwise: bool,
    pub severity: Severity,
    /// CR-033: rules of the same set checked only when "Nếu" holds.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub then_rules: Vec<String>,
    /// CR-033: rules of the same set checked only when "Nếu" does not hold.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub else_rules: Vec<String>,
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
        check_rule(rule, ids, errors);
    }
    check_nesting(rules, errors);
}

/// CR-033: a nested rule names a rule of the set other than itself, sits in
/// one branch only, and the nesting has no loop. Depth is not capped (owner,
/// Q-33.1); it is bounded by [`MAX_CONDITIONAL_RULES`].
fn check_nesting(rules: &[ConditionalRule], errors: &mut Vec<ProfileError>) {
    let known: HashSet<&str> = rules.iter().map(|r| r.id.as_str()).collect();
    let mut parent: HashMap<&str, &str> = HashMap::new();
    for rule in rules {
        for child in rule.then_rules.iter().chain(&rule.else_rules) {
            if child == &rule.id || !known.contains(child.as_str()) {
                errors.push(problem(
                    "RULE_NESTED_UNKNOWN",
                    format!("Quy tắc “{}”: không lồng được quy tắc “{child}”.", rule.id),
                ));
            } else if parent.insert(child.as_str(), rule.id.as_str()).is_some() {
                errors.push(problem(
                    "RULE_NESTED_TWICE",
                    format!("Quy tắc “{child}” chỉ được lồng ở một nơi."),
                ));
            }
        }
    }
    for rule in rules {
        let mut depth = 0;
        let mut at = rule.id.as_str();
        while let Some(up) = parent.get(at) {
            depth += 1;
            at = up;
            if at == rule.id || depth > rules.len() {
                errors.push(problem(
                    "RULE_NESTED_LOOP",
                    format!("Quy tắc “{}” lồng vòng vào chính nó.", rule.id),
                ));
                break;
            }
        }
    }
}

pub(super) fn check_criterion(criterion: &Criterion, errors: &mut Vec<ProfileError>) {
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
}

fn check_rule(rule: &ConditionalRule, ids: &HashSet<&str>, errors: &mut Vec<ProfileError>) {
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
    // CR-033: a rule may hold only nested rules.
    let nests = !rule.then_rules.is_empty() || !rule.else_rules.is_empty();
    if (rule.then.is_empty() && !nests) || rule.then.len() > MAX_TARGETS {
        errors.push(problem(
            "RULE_TARGETS_COUNT_INVALID",
            format!(
                "Quy tắc “{}”: cần 1–{MAX_TARGETS} tiêu chí tiếp theo, hoặc một quy tắc lồng.",
                rule.id
            ),
        ));
    }
    if !rule.else_rules.is_empty() && rule.when.is_empty() {
        errors.push(problem(
            "RULE_ELSE_NEEDS_CONDITION",
            format!(
                "Quy tắc “{}”: “Ngược lại thì” cần ít nhất một điều kiện “Nếu”.",
                rule.id
            ),
        ));
    }
    if nests && rule.otherwise {
        errors.push(problem(
            "RULE_ELSE_AND_OTHERWISE",
            format!(
                "Quy tắc “{}”: dùng “Ngược lại thì”, bỏ ô “Ngược lại” kiểu cũ.",
                rule.id
            ),
        ));
    }
    check_else(rule, errors);
    if rule.otherwise && rule.when.is_empty() {
        errors.push(problem(
            "RULE_OTHERWISE_NEEDS_CONDITION",
            format!(
                "Quy tắc “{}”: “Ngược lại” cần ít nhất một điều kiện “Nếu”.",
                rule.id
            ),
        ));
    }
    let refs = rule.when.iter().map(|c| c.criterion.as_str()).chain(
        rule.then
            .iter()
            .chain(&rule.else_then)
            .map(|t| t.criterion.as_str()),
    );
    for criterion in refs {
        if !ids.contains(criterion) {
            errors.push(problem(
                "RULE_CRITERION_UNKNOWN",
                format!("Quy tắc “{}”: không có tiêu chí “{criterion}”.", rule.id),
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
        // CR-033: an empty text is written by compile (auto_message).
        if !target.message.is_empty() {
            check_message(
                &target.message,
                &format!("Quy tắc “{}”: câu báo", rule.id),
                codes,
                errors,
            );
        }
        if rule.otherwise && !target.otherwise_message.is_empty() {
            check_message(
                &target.otherwise_message,
                &format!("Quy tắc “{}”: câu báo khi ngược lại", rule.id),
                codes,
                errors,
            );
        }
    }
}

/// CR-024: checks of the "Ngược lại thì" branch.
fn check_else(rule: &ConditionalRule, errors: &mut Vec<ProfileError>) {
    if rule.else_then.len() > MAX_TARGETS {
        errors.push(problem(
            "RULE_ELSE_COUNT_INVALID",
            format!(
                "Quy tắc “{}”: tối đa {MAX_TARGETS} tiêu chí ở “Ngược lại thì”.",
                rule.id
            ),
        ));
    }
    if !rule.else_then.is_empty() && rule.when.is_empty() {
        errors.push(problem(
            "RULE_ELSE_NEEDS_CONDITION",
            format!(
                "Quy tắc “{}”: “Ngược lại thì” cần ít nhất một điều kiện “Nếu”.",
                rule.id
            ),
        ));
    }
    if !rule.else_then.is_empty() && rule.otherwise {
        errors.push(problem(
            "RULE_ELSE_AND_OTHERWISE",
            format!(
                "Quy tắc “{}”: dùng “Ngược lại thì”, bỏ ô “Ngược lại” kiểu cũ.",
                rule.id
            ),
        ));
    }
    let mut targets = HashSet::new();
    for target in &rule.else_then {
        if !targets.insert(target.criterion.as_str()) {
            errors.push(problem(
                "RULE_TARGET_DUPLICATE",
                format!(
                    "Quy tắc “{}”: tiêu chí “{}” có hai lần ở phần “Ngược lại thì”.",
                    rule.id, target.criterion
                ),
            ));
        }
        if target.action != Action::Optional && !target.message.is_empty() {
            check_message(
                &target.message,
                &format!("Quy tắc “{}”: câu báo ở “Ngược lại thì”", rule.id),
                ["RULE_MESSAGE_INVALID", "RULE_MESSAGE_NOT_NEUTRAL"],
                errors,
            );
        }
    }
}

/// Column checks: every declared criterion.
pub(super) fn check_columns(
    set: &CriteriaSet,
    columns: &[ColumnSpec],
) -> Result<(), Vec<ProfileError>> {
    CriteriaSet {
        combination: Combination::Rules { rules: Vec::new() },
        ..set.clone()
    }
    .check_columns(columns)
}

/// CR-014 §3.7: places listed when a run stops, then one line with the rest.
pub const MAX_STOP_PLACES: usize = 100;
/// CR-014 §3.7: the codes of a stopped run (data, not the set, is the cause).
pub const STOP_CODES: [&str; 4] = [
    "CONDITIONAL_CELL_INVALID",
    "CONDITIONAL_CELL_BLANK",
    "CONDITIONAL_CELL_NOT_FOR_TEST",
    "CONDITIONAL_UNDETERMINED_MORE",
];

/// CR-014 §3.7: where each undetermined record of `part` comes from, with
/// its first source row. Names rows, columns, criteria and reason codes;
/// never a cell value.
pub(super) fn undetermined(
    part: &CriteriaSet,
    columns: &[ColumnSpec],
    records: &[TableRecord],
    results: &[RecordResult],
) -> Vec<(SourceRow, ProfileError)> {
    let label = |key: &str| {
        columns
            .iter()
            .find(|c| c.key == key)
            .and_then(|c| c.label.clone())
            .unwrap_or_else(|| key.to_string())
    };
    let by_row: HashMap<SourceRow, &TableRecord> = records
        .iter()
        .filter_map(|r| r.source_rows().first().map(|row| (*row, r)))
        .collect();
    let mut out = Vec::new();
    for result in results
        .iter()
        .filter(|r| r.outcome == Outcome::InsufficientData)
    {
        let first = result.rows.first().copied().unwrap_or(SourceRow::from(0));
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
            let mut ids = Vec::new();
            criterion_ids(&rule.expr, &mut ids);
            for criterion in ids
                .iter()
                .filter(|id| truth_of(id) == Some(Truth::Unknown))
                .filter_map(|id| part.criteria.iter().find(|c| c.id == *id))
            {
                let keys = reads(criterion);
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
                                "Dòng {row}, cột {letter}“{}” — tiêu chí “{shown}” (quy tắc {name}): {reason}.",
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
pub(super) fn stop_list(mut stops: Vec<(SourceRow, ProfileError)>) -> Vec<ProfileError> {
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

/// The `RULES` set a `CONDITIONAL` set evaluates as.
/// CR-030: runs of VÀ conditions, the runs joined by HOẶC (VÀ binds first).
/// One item per VÀ condition when there is no HOẶC, as before CR-030.
pub(super) fn when_items(when: &[Condition], leaf: &mut impl FnMut(&str) -> Expr) -> Vec<Expr> {
    let mut runs: Vec<Vec<Expr>> = Vec::new();
    for (i, c) in when.iter().enumerate() {
        let item = leaf(&c.criterion);
        let item = if c.holds {
            item
        } else {
            Expr::Not {
                item: Box::new(item),
            }
        };
        match runs.last_mut() {
            Some(run) if !(c.or && i > 0) => run.push(item),
            _ => runs.push(vec![item]),
        }
    }
    if runs.len() < 2 {
        return runs.pop().unwrap_or_default();
    }
    let items = runs
        .into_iter()
        .map(|mut run| {
            if run.len() == 1 {
                run.remove(0)
            } else {
                Expr::And { items: run }
            }
        })
        .collect();
    vec![Expr::Or { items }]
}

pub(super) fn compile(set: &CriteriaSet, rules: &[ConditionalRule]) -> CriteriaSet {
    let mut criteria: Vec<Criterion> = Vec::new();
    let mut leaf = |id: &str| -> Expr {
        if !criteria.iter().any(|c| c.id == id) {
            // Validated: every referenced id exists.
            if let Some(found) = set.criteria.iter().find(|c| c.id == id) {
                criteria.push(found.clone());
            }
        }
        Expr::Criterion { id: id.to_string() }
    };
    // CR-033: a nested rule is checked only through its parent's branch.
    let nested: HashSet<&str> = rules
        .iter()
        .flat_map(|r| r.then_rules.iter().chain(&r.else_rules))
        .map(String::as_str)
        .collect();
    let mut compiled = Vec::new();
    for rule in rules.iter().filter(|r| !nested.contains(r.id.as_str())) {
        emit(rule, &[], rules, set, &mut leaf, &mut compiled, 0);
    }
    CriteriaSet {
        criteria,
        combination: Combination::Rules { rules: compiled },
        ..set.clone()
    }
}

/// The compiled rules of `rule` and, depth first, of the rules nested in
/// it; `guard`: the conditions of its branch in the enclosing rules.
fn emit(
    rule: &ConditionalRule,
    guard: &[Expr],
    rules: &[ConditionalRule],
    set: &CriteriaSet,
    leaf: &mut impl FnMut(&str) -> Expr,
    compiled: &mut Vec<Rule>,
    depth: usize,
) {
    // Validated: no loop; a set has at most MAX_CONDITIONAL_RULES rules, so
    // a deeper call can only come from a loop, and stops it anyway.
    if !rule.enabled || depth > rules.len() {
        return;
    }
    let when = when_items(&rule.when, leaf);
    let not_when = Expr::Not {
        item: Box::new(Expr::And {
            items: when.clone(),
        }),
    };
    let guarded = |items: Vec<Expr>| Expr::And {
        items: guard.iter().cloned().chain(items).collect(),
    };
    for target in rule
        .else_then
        .iter()
        .filter(|t| t.action != Action::Optional)
    {
        let item = leaf(&target.criterion);
        let hit = match target.action {
            Action::Forbid => item,
            _ => Expr::Not {
                item: Box::new(item),
            },
        };
        compiled.push(Rule {
            id: format!("{}.{OTHERWISE}.{}", rule.id, target.criterion),
            name: rule.name.clone(),
            expr: guarded(vec![not_when.clone(), hit]),
            message: text(
                set,
                rule,
                &target.message,
                &target.criterion,
                target.action,
                true,
            ),
            severity: rule.severity,
        });
    }
    for target in rule.then.iter().filter(|t| t.action != Action::Optional) {
        let item = leaf(&target.criterion);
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
            expr: guarded(items),
            message: text(
                set,
                rule,
                &target.message,
                &target.criterion,
                target.action,
                false,
            ),
            severity: rule.severity,
        });
        if rule.otherwise {
            compiled.push(Rule {
                id: format!("{}.{}.{OTHERWISE}", rule.id, target.criterion),
                name: rule.name.clone(),
                expr: guarded(vec![not_when.clone(), hit(target.action.opposite())]),
                message: text(
                    set,
                    rule,
                    &target.otherwise_message,
                    &target.criterion,
                    target.action.opposite(),
                    true,
                ),
                severity: rule.severity,
            });
        }
    }
    let branches = [
        (&rule.then_rules, when.clone()),
        (&rule.else_rules, vec![not_when]),
    ];
    for (children, extra) in branches {
        let inner: Vec<Expr> = guard.iter().cloned().chain(extra).collect();
        for child in children {
            if let Some(found) = rules.iter().find(|r| &r.id == child) {
                emit(found, &inner, rules, set, leaf, compiled, depth + 1);
            }
        }
    }
}

/// CR-033: the finding text of a target: the one written, or, when empty, one
/// made from the rule (neutral wording, AGENTS.md §8; no cell values).
fn text(
    set: &CriteriaSet,
    rule: &ConditionalRule,
    given: &str,
    target: &str,
    action: Action,
    otherwise: bool,
) -> String {
    if !given.trim().is_empty() {
        return given.to_string();
    }
    auto_message(set, rule, target, action, otherwise)
}

/// "Không khớp theo quy tắc đã cấu hình: Nếu A VÀ B sai thì C phải sai, nhưng
/// đang đúng." At most 300 characters, like a written text.
pub(crate) fn auto_message(
    set: &CriteriaSet,
    rule: &ConditionalRule,
    target: &str,
    action: Action,
    otherwise: bool,
) -> String {
    let label = |id: &str| {
        set.criteria
            .iter()
            .find(|c| c.id == id)
            .and_then(|c| c.label.as_deref())
            .filter(|l| !l.trim().is_empty())
            .unwrap_or(id)
            .trim()
            .to_string()
    };
    let mut when = String::new();
    for (i, c) in rule.when.iter().enumerate() {
        when.push_str(match (i, c.or) {
            (0, _) => "",
            (_, true) => " HOẶC ",
            (_, false) => " VÀ ",
        });
        when.push_str(&label(&c.criterion));
        if !c.holds {
            when.push_str(" sai");
        }
    }
    let head = match (when.is_empty(), otherwise) {
        (true, _) => String::new(),
        (false, false) => format!("Nếu {when} thì "),
        (false, true) => format!("Khi không thỏa “{when}” thì "),
    };
    let (must, is) = match action {
        Action::Forbid => ("phải sai", "đúng"),
        _ => ("phải đúng", "sai"),
    };
    let full = format!(
        "Không khớp theo quy tắc đã cấu hình: {head}{} {must}, nhưng đang {is}.",
        label(target)
    );
    if full.chars().count() <= 300 {
        full
    } else {
        format!("{}…", full.chars().take(299).collect::<String>())
    }
}
