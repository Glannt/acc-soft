//! User-defined criteria checks (CR-002, ADR-012 §3, §4, §6; WF-074).
//!
//! A criteria set is declarative JSON: criteria (column + allowlisted test),
//! a grain (`ROW` or `GROUP`), and a combination (`EXPRESSION` or
//! `CLASSIFY`). Evaluation is pure and deterministic: no I/O, no scripts, a
//! bounded expression tree.
//!
//! Three-valued logic: every criterion is `TRUE`, `FALSE` or `UNKNOWN`. An
//! invalid cell is always `UNKNOWN`. A blank cell is `UNKNOWN` unless the
//! author chose otherwise for that criterion (`on_missing`), except for the
//! two tests that are about emptiness (`HAS_VALUE`, `IS_EMPTY`). A blank is
//! never silently counted as "not satisfied" (ADR-012 §4).
//!
//! WF-090: a criterion may test a named column group of the file schema
//! instead of one column, with `HAS_VALUE` / `IS_EMPTY` only. The group has a
//! value when at least one of its columns has one (Kleene OR of each
//! column's `HAS_VALUE`), so an invalid column with no other value makes it
//! unknown. `IS_EMPTY` is its negation.
//!
//! WF-091 (CR-004 §4.5, D-6, P-4): a set may combine its criteria into
//! several **rules** (`combination.kind = RULES`), each with its own
//! expression, message and severity. A record fails when at least one rule
//! is true (Kleene OR of the rules: unknown when none is true and one is
//! unknown); its severity is the most severe of the failing rules. A set
//! saved before (one expression + message + severity) is read and evaluated
//! exactly as before: it is the one-rule case.

use std::cmp::Ordering;
use std::collections::{BTreeMap, HashSet};

use import_engine::profile::ProfileError;
use import_engine::source_schema::{
    ColumnGroup, ColumnSpec, ColumnType, TableGrain, group_name_key,
};
use import_engine::source_table::{CellValue, TableRecord, group_of};
use serde::{Deserialize, Serialize};

use crate::finding::Severity;
use crate::rules::{SaleKeywords, sale_keyword, validate_keywords};

pub const MAX_CRITERIA: usize = 50;
pub const MAX_DEPTH: usize = 5;
pub const MAX_KEYWORDS: usize = 100;
pub const MAX_LIST_VALUES: usize = 100;
pub const MAX_GROUP_KEYS: usize = 5;
/// WF-091: rules in one set (AGENTS.md §5 limit).
pub const MAX_RULES: usize = 20;
const MAX_CHILDREN: usize = 50;
const MAX_ID_CHARS: usize = 20;
const MAX_NAME_CHARS: usize = 80;
const MAX_MESSAGE_CHARS: usize = 300;
const MAX_VALUE_CHARS: usize = 120;
/// Wording a finding must not use (AGENTS.md §8).
const FORBIDDEN_WORDS: [&str; 5] = [
    "gian lận",
    "chiếm dụng",
    "khai khống",
    "vi phạm pháp luật",
    "kế toán làm sai",
];

/// Result of one criterion on one record.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "SCREAMING_SNAKE_CASE")]
pub enum Truth {
    True,
    False,
    Unknown,
}

impl Truth {
    pub(crate) fn from_bool(value: bool) -> Self {
        if value { Self::True } else { Self::False }
    }

    /// Kleene AND: `FALSE` wins, then `UNKNOWN`.
    #[must_use]
    pub fn and(self, other: Self) -> Self {
        match (self, other) {
            (Self::False, _) | (_, Self::False) => Self::False,
            (Self::Unknown, _) | (_, Self::Unknown) => Self::Unknown,
            _ => Self::True,
        }
    }

    /// Kleene OR: `TRUE` wins, then `UNKNOWN`.
    #[must_use]
    pub fn or(self, other: Self) -> Self {
        match (self, other) {
            (Self::True, _) | (_, Self::True) => Self::True,
            (Self::Unknown, _) | (_, Self::Unknown) => Self::Unknown,
            _ => Self::False,
        }
    }
}

impl std::ops::Not for Truth {
    type Output = Self;

    fn not(self) -> Self {
        match self {
            Self::True => Self::False,
            Self::False => Self::True,
            Self::Unknown => Self::Unknown,
        }
    }
}

/// Outcome of a record (ADR-012 §4).
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(rename_all = "SCREAMING_SNAKE_CASE")]
pub enum Outcome {
    FullMatch,
    PartialMatch,
    NoMatch,
    InsufficientData,
}

impl Outcome {
    /// `CLASSIFY`: by how many criteria hold.
    #[must_use]
    pub fn classify(truths: &[Truth]) -> Self {
        if truths.contains(&Truth::Unknown) {
            Self::InsufficientData
        } else if truths.iter().all(|t| *t == Truth::True) {
            Self::FullMatch
        } else if truths.iter().all(|t| *t == Truth::False) {
            Self::NoMatch
        } else {
            Self::PartialMatch
        }
    }

    /// `EXPRESSION`: true → `FULL_MATCH` (flagged), false → `NO_MATCH`,
    /// unknown → `INSUFFICIENT_DATA`.
    #[must_use]
    pub fn of_expression(truth: Truth) -> Self {
        match truth {
            Truth::True => Self::FullMatch,
            Truth::False => Self::NoMatch,
            Truth::Unknown => Self::InsufficientData,
        }
    }
}

/// What a blank cell means for a criterion. Default: unknown.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "SCREAMING_SNAKE_CASE")]
pub enum OnMissing {
    #[default]
    Unknown,
    False,
    True,
}

/// How a line criterion is read for a group.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "SCREAMING_SNAKE_CASE")]
pub enum Quantifier {
    AnyLine,
    AllLines,
}

/// Allowlisted tests (ADR-012 §3). Numeric operands are text: whole VND for
/// `MONEY`, an exact decimal (`12.5`) for `QUANTITY` / `PERCENT`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "op", rename_all = "SCREAMING_SNAKE_CASE")]
pub enum Test {
    /// One of the keywords as a whole word, ignoring case (DG04 policy).
    ContainsKeyword {
        keywords: Vec<String>,
    },
    Equals {
        value: String,
    },
    InList {
        values: Vec<String>,
    },
    /// Present and, for numbers, not zero.
    HasValue,
    IsEmpty,
    Gt {
        value: String,
    },
    Lt {
        value: String,
    },
    /// Inclusive at both ends.
    Between {
        min: String,
        max: String,
    },
    PrefixIn {
        prefixes: Vec<String>,
    },
}

impl Test {
    fn name(&self) -> &'static str {
        match self {
            Self::ContainsKeyword { .. } => "CONTAINS_KEYWORD",
            Self::Equals { .. } => "EQUALS",
            Self::InList { .. } => "IN_LIST",
            Self::HasValue => "HAS_VALUE",
            Self::IsEmpty => "IS_EMPTY",
            Self::Gt { .. } => "GT",
            Self::Lt { .. } => "LT",
            Self::Between { .. } => "BETWEEN",
            Self::PrefixIn { .. } => "PREFIX_IN",
        }
    }

    fn allows(&self, data_type: ColumnType) -> bool {
        match self {
            Self::HasValue | Self::IsEmpty => true,
            Self::ContainsKeyword { .. } | Self::Equals { .. } | Self::InList { .. } => {
                matches!(data_type, ColumnType::Text | ColumnType::Code)
            }
            Self::Gt { .. } | Self::Lt { .. } | Self::Between { .. } => data_type.is_numeric(),
            Self::PrefixIn { .. } => data_type == ColumnType::Code,
        }
    }

    fn operands(&self) -> Vec<&str> {
        match self {
            Self::Gt { value } | Self::Lt { value } => vec![value.as_str()],
            Self::Between { min, max } => vec![min.as_str(), max.as_str()],
            _ => Vec::new(),
        }
    }
}

/// One criterion.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Criterion {
    /// `c1`, `sale_name`… (`a-z`, `0-9`, `_`).
    pub id: String,
    /// Column key in the input table; empty when `group` is set.
    #[serde(default)]
    pub column: String,
    /// WF-090: name of a column group of the file schema, instead of a column.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub group: Option<String>,
    pub test: Test,
    /// Required in `GROUP` grain for a line column; absent otherwise.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub quantifier: Option<Quantifier>,
    #[serde(default)]
    pub on_missing: OnMissing,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "SCREAMING_SNAKE_CASE")]
pub enum Grain {
    Row,
    /// Records sharing the values of `key` columns form one group.
    Group {
        key: Vec<String>,
    },
}

/// AND / OR / NOT tree over criterion ids.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "op", rename_all = "SCREAMING_SNAKE_CASE")]
pub enum Expr {
    Criterion { id: String },
    And { items: Vec<Expr> },
    Or { items: Vec<Expr> },
    Not { item: Box<Expr> },
}

impl Expr {
    fn depth(&self) -> usize {
        match self {
            Self::Criterion { .. } => 1,
            Self::And { items } | Self::Or { items } => {
                1 + items.iter().map(Self::depth).max().unwrap_or(0)
            }
            Self::Not { item } => 1 + item.depth(),
        }
    }

    fn eval(&self, truths: &BTreeMap<&str, Truth>) -> Truth {
        match self {
            Self::Criterion { id } => truths.get(id.as_str()).copied().unwrap_or(Truth::Unknown),
            Self::And { items } => items
                .iter()
                .fold(Truth::True, |acc, item| acc.and(item.eval(truths))),
            Self::Or { items } => items
                .iter()
                .fold(Truth::False, |acc, item| acc.or(item.eval(truths))),
            Self::Not { item } => !item.eval(truths),
        }
    }
}

/// WF-091: one rule of a multi-rule set. The record fails the rule when its
/// expression is true.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Rule {
    /// `r1`, `sale_discount`… (`a-z`, `0-9`, `_`).
    pub id: String,
    pub name: String,
    pub expr: Expr,
    /// Finding text when the rule fails; neutral wording only.
    pub message: String,
    pub severity: Severity,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "SCREAMING_SNAKE_CASE")]
pub enum Combination {
    /// The record is flagged when the expression is true.
    Expression { expr: Expr },
    /// The record is classified by how many criteria hold.
    Classify,
    /// WF-091: the record fails when at least one rule is true. The set's
    /// `severity` covers the other outcomes only (`NO_MATCH`,
    /// `INSUFFICIENT_DATA`); its `message` is their finding text.
    Rules { rules: Vec<Rule> },
}

/// A user-defined criteria set.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct CriteriaSet {
    pub name: String,
    pub grain: Grain,
    pub criteria: Vec<Criterion>,
    pub combination: Combination,
    /// Severity chosen by the author per outcome; an outcome left out makes
    /// no finding. There is no default (ADR-012 §3).
    #[serde(default)]
    pub severity: BTreeMap<Outcome, Severity>,
    /// Finding text; neutral wording only.
    pub message: String,
    /// WF-089: on a file, which of its tables is checked; absent = the line
    /// table, as before.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub table: Option<TableGrain>,
}

/// One evaluated record (a row, or a group of rows).
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct RecordResult {
    /// 1-based rows of the source table.
    pub rows: Vec<u32>,
    /// Group identity (`GROUP` grain); `None` for a row or a keyless row.
    pub group: Option<Vec<String>>,
    /// Result of each criterion, in definition order.
    pub criteria: Vec<(String, Truth)>,
    /// WF-091: result of each rule, in definition order; empty for a set
    /// without rules.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub rules: Vec<(String, Truth)>,
    pub outcome: Outcome,
    pub severity: Option<Severity>,
}

fn problem(code: &'static str, message: String) -> ProfileError {
    ProfileError::new(code, message)
}

fn valid_id(id: &str) -> bool {
    !id.is_empty()
        && id.len() <= MAX_ID_CHARS
        && id.starts_with(|c: char| c.is_ascii_lowercase())
        && id
            .chars()
            .all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == '_')
}

fn is_plain_decimal(text: &str) -> bool {
    let digits = text.strip_prefix('-').unwrap_or(text);
    let mut parts = digits.splitn(2, '.');
    let whole = parts.next().unwrap_or("");
    let fraction = parts.next();
    !whole.is_empty()
        && whole.chars().all(|c| c.is_ascii_digit())
        && fraction.is_none_or(|f| !f.is_empty() && f.chars().all(|c| c.is_ascii_digit()))
}

/// Exact comparison of two plain decimals (`-12.50` = `-12.5`).
fn compare_decimal(a: &str, b: &str) -> Ordering {
    fn parts(text: &str) -> (bool, String, String) {
        let (negative, digits) = text
            .strip_prefix('-')
            .map_or((false, text), |rest| (true, rest));
        let (whole, fraction) = digits.split_once('.').unwrap_or((digits, ""));
        let whole = whole.trim_start_matches('0').to_string();
        let fraction = fraction.trim_end_matches('0').to_string();
        let zero = whole.is_empty() && fraction.is_empty();
        (negative && !zero, whole, fraction)
    }
    let (a_neg, a_whole, a_frac) = parts(a);
    let (b_neg, b_whole, b_frac) = parts(b);
    let magnitude = a_whole
        .len()
        .cmp(&b_whole.len())
        .then_with(|| a_whole.cmp(&b_whole))
        .then_with(|| a_frac.cmp(&b_frac));
    match (a_neg, b_neg) {
        (false, true) => Ordering::Greater,
        (true, false) => Ordering::Less,
        (false, false) => magnitude,
        (true, true) => magnitude.reverse(),
    }
}

fn normalize(text: &str) -> String {
    text.split_whitespace()
        .collect::<Vec<_>>()
        .join(" ")
        .to_lowercase()
}

fn check_text_list(
    criterion: &Criterion,
    values: &[String],
    max: usize,
    errors: &mut Vec<ProfileError>,
) {
    let mut seen = HashSet::new();
    let bad = values.is_empty()
        || values.len() > max
        || values.iter().any(|v| {
            let v = normalize(v);
            v.is_empty() || v.chars().count() > MAX_VALUE_CHARS || !seen.insert(v)
        });
    if bad {
        errors.push(problem(
            "CRITERION_VALUES_INVALID",
            format!(
                "Tiêu chí “{}”: cần 1–{max} giá trị, không trống, không trùng, mỗi giá trị tối đa {MAX_VALUE_CHARS} ký tự.",
                criterion.id
            ),
        ));
    }
}

impl CriteriaSet {
    /// Structural checks and ADR-012 §6 limits (no column types needed).
    ///
    /// # Errors
    ///
    /// Every problem found, each with a stable code.
    pub fn validate(&self) -> Result<(), Vec<ProfileError>> {
        let mut errors = Vec::new();
        let name = self.name.trim();
        if name.is_empty() || name.chars().count() > MAX_NAME_CHARS {
            errors.push(problem(
                "CRITERIA_NAME_INVALID",
                format!("Tên bộ tiêu chí cần 1–{MAX_NAME_CHARS} ký tự."),
            ));
        }
        if self.criteria.is_empty() || self.criteria.len() > MAX_CRITERIA {
            errors.push(problem(
                "CRITERIA_COUNT_INVALID",
                format!("Cần 1–{MAX_CRITERIA} tiêu chí."),
            ));
        }
        if let Grain::Group { key } = &self.grain {
            if key.is_empty() || key.len() > MAX_GROUP_KEYS {
                errors.push(problem(
                    "CRITERIA_GROUP_KEY_INVALID",
                    format!("Nhóm theo 1–{MAX_GROUP_KEYS} cột."),
                ));
            }
        }
        let mut ids = HashSet::new();
        for criterion in &self.criteria {
            self.validate_criterion(criterion, &mut ids, &mut errors);
        }
        match &self.combination {
            Combination::Expression { expr } => check_bounded_expr(expr, &ids, &mut errors),
            Combination::Rules { rules } => self.validate_rules(rules, &ids, &mut errors),
            Combination::Classify => {}
        }
        check_message(
            &self.message,
            "Câu thông báo",
            ["CRITERIA_MESSAGE_INVALID", "CRITERIA_MESSAGE_NOT_NEUTRAL"],
            &mut errors,
        );
        if errors.is_empty() {
            Ok(())
        } else {
            Err(errors)
        }
    }

    fn validate_rules(&self, rules: &[Rule], ids: &HashSet<&str>, errors: &mut Vec<ProfileError>) {
        if rules.is_empty() || rules.len() > MAX_RULES {
            errors.push(problem(
                "RULES_COUNT_INVALID",
                format!("Cần 1–{MAX_RULES} luật."),
            ));
        }
        if self.severity.contains_key(&Outcome::FullMatch) {
            errors.push(problem(
                "RULES_FULL_MATCH_SEVERITY_UNEXPECTED",
                "Bộ nhiều luật: mức độ khi không đạt đặt ở từng luật.".to_string(),
            ));
        }
        let mut rule_ids = HashSet::new();
        for rule in rules {
            if !valid_id(&rule.id) {
                errors.push(problem(
                    "RULE_ID_INVALID",
                    format!(
                        "Mã luật “{}” chỉ gồm a–z, 0–9 và _, bắt đầu bằng chữ, tối đa {MAX_ID_CHARS} ký tự.",
                        rule.id
                    ),
                ));
            } else if !rule_ids.insert(rule.id.as_str()) {
                errors.push(problem(
                    "RULE_ID_DUPLICATE",
                    format!("Mã luật “{}” bị trùng.", rule.id),
                ));
            }
            let name = rule.name.trim();
            if name.is_empty() || name.chars().count() > MAX_NAME_CHARS {
                errors.push(problem(
                    "RULE_NAME_INVALID",
                    format!("Luật “{}”: tên cần 1–{MAX_NAME_CHARS} ký tự.", rule.id),
                ));
            }
            check_bounded_expr(&rule.expr, ids, errors);
            check_message(
                &rule.message,
                &format!("Luật “{}”: câu thông báo", rule.id),
                ["RULE_MESSAGE_INVALID", "RULE_MESSAGE_NOT_NEUTRAL"],
                errors,
            );
        }
    }

    /// WF-091: the rules of a multi-rule set; empty otherwise.
    #[must_use]
    pub fn rules(&self) -> &[Rule] {
        match &self.combination {
            Combination::Rules { rules } => rules,
            _ => &[],
        }
    }

    fn validate_criterion<'a>(
        &self,
        criterion: &'a Criterion,
        ids: &mut HashSet<&'a str>,
        errors: &mut Vec<ProfileError>,
    ) {
        if !valid_id(&criterion.id) {
            errors.push(problem(
                "CRITERION_ID_INVALID",
                format!(
                    "Mã tiêu chí “{}” chỉ gồm a–z, 0–9 và _, bắt đầu bằng chữ, tối đa {MAX_ID_CHARS} ký tự.",
                    criterion.id
                ),
            ));
        } else if !ids.insert(criterion.id.as_str()) {
            errors.push(problem(
                "CRITERION_ID_DUPLICATE",
                format!("Mã tiêu chí “{}” bị trùng.", criterion.id),
            ));
        }
        check_target(criterion, errors);
        if matches!(self.grain, Grain::Row) && criterion.quantifier.is_some() {
            errors.push(problem(
                "CRITERION_QUANTIFIER_UNEXPECTED",
                format!(
                    "Tiêu chí “{}”: “có dòng nào / mọi dòng” chỉ dùng khi xét theo nhóm.",
                    criterion.id
                ),
            ));
        }
        match &criterion.test {
            Test::ContainsKeyword { keywords } => {
                if keywords.is_empty() || keywords.len() > MAX_KEYWORDS {
                    errors.push(problem(
                        "CRITERION_KEYWORDS_INVALID",
                        format!("Tiêu chí “{}”: cần 1–{MAX_KEYWORDS} từ khóa.", criterion.id),
                    ));
                }
                let mut seen = HashSet::new();
                for keyword in keywords {
                    match validate_keywords(std::slice::from_ref(keyword)) {
                        Ok(clean) if seen.insert(clean[0].clone()) => {}
                        Ok(_) => errors.push(problem(
                            "CRITERION_KEYWORDS_INVALID",
                            format!("Tiêu chí “{}”: từ khóa bị trùng.", criterion.id),
                        )),
                        Err(error) => errors.push(problem(
                            "CRITERION_KEYWORDS_INVALID",
                            format!("Tiêu chí “{}”: {}", criterion.id, error.message()),
                        )),
                    }
                }
            }
            Test::Equals { value } => {
                check_text_list(criterion, std::slice::from_ref(value), 1, errors);
            }
            Test::InList { values } => {
                check_text_list(criterion, values, MAX_LIST_VALUES, errors);
            }
            Test::PrefixIn { prefixes } => {
                check_text_list(criterion, prefixes, MAX_LIST_VALUES, errors);
            }
            Test::Gt { .. } | Test::Lt { .. } | Test::Between { .. } => {
                let operands = criterion.test.operands();
                if !operands.iter().all(|v| is_plain_decimal(v.trim())) {
                    errors.push(problem(
                        "CRITERION_NUMBER_INVALID",
                        format!(
                            "Tiêu chí “{}”: số so sánh viết dạng 125000 hoặc 12.5 (dấu chấm thập phân).",
                            criterion.id
                        ),
                    ));
                } else if let Test::Between { min, max } = &criterion.test {
                    if compare_decimal(min.trim(), max.trim()) == Ordering::Greater {
                        errors.push(problem(
                            "CRITERION_RANGE_INVALID",
                            format!(
                                "Tiêu chí “{}”: số nhỏ nhất lớn hơn số lớn nhất.",
                                criterion.id
                            ),
                        ));
                    }
                }
            }
            Test::HasValue | Test::IsEmpty => {}
        }
    }

    /// Checks the set against the columns of its input table: every column
    /// exists, each test fits its column type, quantifiers match the grain.
    /// `groups` are the file schema's column groups (none for a
    /// reconciliation table): a group criterion needs its group there and
    /// every column of the group in `columns`.
    ///
    /// # Errors
    ///
    /// Every problem found, each with a stable code.
    pub fn check_columns(
        &self,
        columns: &[ColumnSpec],
        groups: &[ColumnGroup],
    ) -> Result<(), Vec<ProfileError>> {
        let mut errors = Vec::new();
        let find = |key: &str| columns.iter().find(|c| c.key == key);
        if let Grain::Group { key } = &self.grain {
            for column in key {
                if find(column).is_none() {
                    errors.push(problem(
                        "CRITERIA_GROUP_KEY_UNKNOWN",
                        format!("Cột nhóm “{column}” không có trong bảng."),
                    ));
                }
            }
        }
        for criterion in &self.criteria {
            if let Some(name) = &criterion.group {
                self.check_group(criterion, name, columns, groups, &mut errors);
                continue;
            }
            let Some(column) = find(&criterion.column) else {
                errors.push(problem(
                    "CRITERION_COLUMN_UNKNOWN",
                    format!(
                        "Tiêu chí “{}”: cột “{}” không có trong bảng.",
                        criterion.id, criterion.column
                    ),
                ));
                continue;
            };
            if !criterion.test.allows(column.data_type) {
                errors.push(problem(
                    "CRITERION_TEST_NOT_FOR_TYPE",
                    format!(
                        "Tiêu chí “{}”: phép thử {} không dùng cho kiểu cột của “{}”.",
                        criterion.id,
                        criterion.test.name(),
                        criterion.column
                    ),
                ));
            }
            if column.data_type == ColumnType::Money
                && criterion
                    .test
                    .operands()
                    .iter()
                    .any(|v| v.trim().parse::<i64>().is_err())
            {
                errors.push(problem(
                    "CRITERION_MONEY_NOT_WHOLE",
                    format!(
                        "Tiêu chí “{}”: số tiền so sánh là số nguyên VND.",
                        criterion.id
                    ),
                ));
            }
            if matches!(self.grain, Grain::Group { .. }) {
                match (column.group_value, criterion.quantifier) {
                    (false, None) => errors.push(problem(
                        "CRITERION_QUANTIFIER_MISSING",
                        format!(
                            "Tiêu chí “{}”: chọn “có dòng nào” hoặc “mọi dòng” cho cột theo dòng.",
                            criterion.id
                        ),
                    )),
                    (true, Some(_)) => errors.push(problem(
                        "CRITERION_QUANTIFIER_UNEXPECTED",
                        format!(
                            "Tiêu chí “{}”: cột “{}” là giá trị của cả nhóm; không chọn “có dòng nào / mọi dòng”.",
                            criterion.id, criterion.column
                        ),
                    )),
                    _ => {}
                }
            }
        }
        if errors.is_empty() {
            Ok(())
        } else {
            Err(errors)
        }
    }

    fn check_group(
        &self,
        criterion: &Criterion,
        name: &str,
        columns: &[ColumnSpec],
        groups: &[ColumnGroup],
        errors: &mut Vec<ProfileError>,
    ) {
        let Some(group) = find_group(groups, name) else {
            errors.push(problem(
                "CRITERION_GROUP_UNKNOWN",
                format!(
                    "Tiêu chí “{}”: nhóm cột “{name}” không có trong lược đồ tệp.",
                    criterion.id
                ),
            ));
            return;
        };
        let members: Vec<&ColumnSpec> = group
            .columns
            .iter()
            .filter_map(|key| columns.iter().find(|c| &c.key == key))
            .collect();
        if members.len() != group.columns.len() {
            errors.push(problem(
                "CRITERION_GROUP_NOT_IN_TABLE",
                format!(
                    "Tiêu chí “{}”: bảng đang đọc không có đủ các cột của nhóm “{name}” (bảng theo đơn chỉ có cột mã, cột giá trị của nhóm và cột tính).",
                    criterion.id
                ),
            ));
            return;
        }
        if !matches!(self.grain, Grain::Group { .. }) {
            return;
        }
        let whole = members.iter().filter(|c| c.group_value).count();
        if whole > 0 && whole < members.len() {
            errors.push(problem(
                "CRITERION_GROUP_MIXED_GRAIN",
                format!(
                    "Tiêu chí “{}”: nhóm “{name}” trộn cột theo dòng và cột giá trị của nhóm; khi xét theo nhóm, chọn nhóm chỉ gồm một loại.",
                    criterion.id
                ),
            ));
        } else if whole > 0 && criterion.quantifier.is_some() {
            errors.push(problem(
                "CRITERION_QUANTIFIER_UNEXPECTED",
                format!(
                    "Tiêu chí “{}”: nhóm “{name}” là giá trị của cả nhóm; không chọn “có dòng nào / mọi dòng”.",
                    criterion.id
                ),
            ));
        } else if whole == 0 && criterion.quantifier.is_none() {
            errors.push(problem(
                "CRITERION_QUANTIFIER_MISSING",
                format!(
                    "Tiêu chí “{}”: chọn “có dòng nào” hoặc “mọi dòng” cho nhóm cột theo dòng.",
                    criterion.id
                ),
            ));
        }
    }
}

/// A criterion reads one column, or one group with "có giá trị" / "trống".
fn check_target(criterion: &Criterion, errors: &mut Vec<ProfileError>) {
    let Some(group) = &criterion.group else {
        if criterion.column.trim().is_empty() {
            errors.push(problem(
                "CRITERION_COLUMN_MISSING",
                format!("Tiêu chí “{}” chưa chọn cột.", criterion.id),
            ));
        }
        return;
    };
    if group.trim().is_empty() || !criterion.column.is_empty() {
        errors.push(problem(
            "CRITERION_TARGET_INVALID",
            format!(
                "Tiêu chí “{}”: chọn một cột hoặc một nhóm cột.",
                criterion.id
            ),
        ));
    }
    if !matches!(criterion.test, Test::HasValue | Test::IsEmpty) {
        errors.push(problem(
            "CRITERION_TEST_NOT_FOR_GROUP",
            format!(
                "Tiêu chí “{}”: nhóm cột chỉ dùng phép thử “có giá trị” hoặc “trống”, không dùng {}.",
                criterion.id,
                criterion.test.name()
            ),
        ));
    }
}

fn find_group<'a>(groups: &'a [ColumnGroup], name: &str) -> Option<&'a ColumnGroup> {
    let wanted = group_name_key(name);
    groups.iter().find(|g| group_name_key(&g.name) == wanted)
}

/// Result of a criterion on the values of the columns it reads: one value
/// for a column, one per column of the group for a group criterion.
fn criterion_truth(criterion: &Criterion, values: &[&CellValue]) -> Truth {
    if criterion.group.is_none() {
        return values.first().map_or(Truth::Unknown, |value| {
            test_value(&criterion.test, value, criterion.on_missing)
        });
    }
    let has_value = values.iter().fold(Truth::False, |acc, value| {
        acc.or(test_value(&Test::HasValue, value, OnMissing::Unknown))
    });
    if criterion.test == Test::IsEmpty {
        !has_value
    } else {
        has_value
    }
}

/// An expression within the depth limit whose criteria all exist.
fn check_bounded_expr(expr: &Expr, ids: &HashSet<&str>, errors: &mut Vec<ProfileError>) {
    if expr.depth() > MAX_DEPTH {
        errors.push(problem(
            "EXPRESSION_TOO_DEEP",
            format!("Biểu thức lồng tối đa {MAX_DEPTH} tầng."),
        ));
    } else {
        check_expr(expr, ids, errors);
    }
}

/// A finding text: 1–300 characters, neutral wording (AGENTS.md §8).
fn check_message(
    text: &str,
    label: &str,
    [invalid, not_neutral]: [&'static str; 2],
    errors: &mut Vec<ProfileError>,
) {
    let message = text.trim();
    if message.is_empty() || message.chars().count() > MAX_MESSAGE_CHARS {
        errors.push(problem(
            invalid,
            format!("{label} cần 1–{MAX_MESSAGE_CHARS} ký tự."),
        ));
    }
    let lower = message.to_lowercase();
    if let Some(word) = FORBIDDEN_WORDS.iter().find(|w| lower.contains(*w)) {
        errors.push(problem(
            not_neutral,
            format!(
                "{label} cần trung tính; không dùng “{word}”. Ví dụ: “Chênh lệch cần kiểm tra”."
            ),
        ));
    }
}

fn check_expr(expr: &Expr, ids: &HashSet<&str>, errors: &mut Vec<ProfileError>) {
    match expr {
        Expr::Criterion { id } => {
            if !ids.contains(id.as_str()) {
                errors.push(problem(
                    "EXPRESSION_CRITERION_UNKNOWN",
                    format!("Biểu thức dùng tiêu chí “{id}” chưa khai báo."),
                ));
            }
        }
        Expr::And { items } | Expr::Or { items } => {
            if items.is_empty() || items.len() > MAX_CHILDREN {
                errors.push(problem(
                    "EXPRESSION_ITEMS_INVALID",
                    format!("Mỗi nhóm VÀ / HOẶC cần 1–{MAX_CHILDREN} vế."),
                ));
            }
            for item in items {
                check_expr(item, ids, errors);
            }
        }
        Expr::Not { item } => check_expr(item, ids, errors),
    }
}

fn is_zero(value: &CellValue) -> bool {
    match value {
        CellValue::Money(amount) => *amount == 0,
        CellValue::Decimal(text) => compare_decimal(text, "0") == Ordering::Equal,
        _ => false,
    }
}

fn compare(value: &CellValue, operand: &str) -> Option<Ordering> {
    match value {
        CellValue::Money(amount) => operand.trim().parse::<i64>().ok().map(|o| amount.cmp(&o)),
        CellValue::Decimal(text) => Some(compare_decimal(text, operand.trim())),
        _ => None,
    }
}

/// Result of `test` on one cell value.
#[must_use]
pub fn test_value(test: &Test, value: &CellValue, on_missing: OnMissing) -> Truth {
    match value {
        CellValue::Invalid(_) => return Truth::Unknown,
        CellValue::Missing => {
            return match test {
                Test::HasValue => Truth::False,
                Test::IsEmpty => Truth::True,
                _ => match on_missing {
                    OnMissing::Unknown => Truth::Unknown,
                    OnMissing::False => Truth::False,
                    OnMissing::True => Truth::True,
                },
            };
        }
        _ => {}
    }
    let cell_text = match value {
        CellValue::Text(content) => Some(content.as_str()),
        _ => None,
    };
    let numeric = |wanted: &dyn Fn(Ordering) -> bool, operand: &str| {
        compare(value, operand).map_or(Truth::Unknown, |o| Truth::from_bool(wanted(o)))
    };
    match test {
        Test::HasValue => Truth::from_bool(!is_zero(value)),
        Test::IsEmpty => Truth::False,
        Test::ContainsKeyword { keywords } => cell_text.map_or(Truth::Unknown, |text| {
            let keywords = SaleKeywords {
                version: 0,
                keywords: keywords
                    .iter()
                    .map(|k| {
                        k.split_whitespace()
                            .collect::<Vec<_>>()
                            .join(" ")
                            .to_uppercase()
                    })
                    .collect(),
            };
            Truth::from_bool(sale_keyword(text, &keywords).is_some())
        }),
        Test::Equals { value: wanted } => cell_text.map_or(Truth::Unknown, |t| {
            Truth::from_bool(normalize(t) == normalize(wanted))
        }),
        Test::InList { values } => cell_text.map_or(Truth::Unknown, |t| {
            let t = normalize(t);
            Truth::from_bool(values.iter().any(|v| normalize(v) == t))
        }),
        Test::PrefixIn { prefixes } => cell_text.map_or(Truth::Unknown, |t| {
            let t = t.trim().to_uppercase();
            Truth::from_bool(
                prefixes
                    .iter()
                    .any(|p| t.starts_with(&p.trim().to_uppercase())),
            )
        }),
        Test::Gt { value: operand } => numeric(&|o| o == Ordering::Greater, operand),
        Test::Lt { value: operand } => numeric(&|o| o == Ordering::Less, operand),
        Test::Between { min, max } => {
            numeric(&|o| o != Ordering::Less, min).and(numeric(&|o| o != Ordering::Greater, max))
        }
    }
}

/// The value of a `GROUP_VALUE` column for a group: `Invalid` if any line
/// is invalid or the lines disagree (not enough data), `Missing` if all are
/// blank.
fn group_value<'a>(records: &[&'a TableRecord], column: &str) -> CellValue {
    let mut found: Option<&'a CellValue> = None;
    for record in records {
        match record.cells.get(column).map(|cell| &cell.value) {
            None | Some(CellValue::Missing) => {}
            Some(CellValue::Invalid(code)) => return CellValue::Invalid(code),
            Some(value) => match found {
                Some(first) if first != value => return CellValue::Invalid("GROUP_VALUE_MISMATCH"),
                _ => found = Some(value),
            },
        }
    }
    found.cloned().unwrap_or(CellValue::Missing)
}

fn cell_value<'a>(record: &'a TableRecord, column: &str) -> &'a CellValue {
    record
        .cells
        .get(column)
        .map_or(&CellValue::Missing, |cell| &cell.value)
}

fn finish(
    set: &CriteriaSet,
    rows: Vec<u32>,
    group: Option<Vec<String>>,
    truths: Vec<Truth>,
) -> RecordResult {
    let by_id = || -> BTreeMap<&str, Truth> {
        set.criteria
            .iter()
            .map(|c| c.id.as_str())
            .zip(truths.iter().copied())
            .collect()
    };
    let mut rules = Vec::new();
    let mut failing: Option<Severity> = None;
    let outcome = match &set.combination {
        Combination::Classify => Outcome::classify(&truths),
        Combination::Expression { expr } => Outcome::of_expression(expr.eval(&by_id())),
        Combination::Rules { rules: defined } => {
            let by_id = by_id();
            let mut any = Truth::False;
            for rule in defined {
                let truth = rule.expr.eval(&by_id);
                any = any.or(truth);
                if truth == Truth::True {
                    // Error < Warning < Info: the most severe is the least.
                    failing = Some(failing.map_or(rule.severity, |s| s.min(rule.severity)));
                }
                rules.push((rule.id.clone(), truth));
            }
            Outcome::of_expression(any)
        }
    };
    let severity = failing.or_else(|| set.severity.get(&outcome).copied());
    RecordResult {
        rows,
        group,
        criteria: set
            .criteria
            .iter()
            .map(|c| c.id.clone())
            .zip(truths)
            .collect(),
        rules,
        outcome,
        severity,
    }
}

/// Evaluates `set` on the records of a table whose columns are `columns`.
/// Results follow the order of the table (a group at its first row).
///
/// # Errors
///
/// The set is invalid or does not fit the columns.
pub fn evaluate(
    set: &CriteriaSet,
    columns: &[ColumnSpec],
    groups: &[ColumnGroup],
    records: &[TableRecord],
) -> Result<Vec<RecordResult>, Vec<ProfileError>> {
    set.validate()?;
    set.check_columns(columns, groups)?;
    // The columns each criterion reads (checked above to exist).
    let reads: Vec<Vec<&str>> = set
        .criteria
        .iter()
        .map(|c| match &c.group {
            Some(name) => find_group(groups, name)
                .map(|g| g.columns.iter().map(String::as_str).collect())
                .unwrap_or_default(),
            None => vec![c.column.as_str()],
        })
        .collect();
    let on_record = |c: &Criterion, keys: &[&str], record: &TableRecord| {
        let values: Vec<&CellValue> = keys.iter().map(|k| cell_value(record, k)).collect();
        criterion_truth(c, &values)
    };
    let Grain::Group { key } = &set.grain else {
        return Ok(records
            .iter()
            .map(|record| {
                let truths = set
                    .criteria
                    .iter()
                    .zip(&reads)
                    .map(|(c, keys)| on_record(c, keys, record))
                    .collect();
                finish(set, record.source_rows(), None, truths)
            })
            .collect());
    };
    let group_values: HashSet<&str> = columns
        .iter()
        .filter(|c| c.group_value)
        .map(|c| c.key.as_str())
        .collect();
    // Groups in order of first appearance; keyless rows stand alone.
    let mut members: BTreeMap<Vec<String>, Vec<&TableRecord>> = BTreeMap::new();
    let mut results = Vec::new();
    let mut slots: Vec<Result<Vec<String>, &TableRecord>> = Vec::new();
    for record in records {
        match group_of(record, key) {
            Some(group) => {
                if !members.contains_key(&group) {
                    slots.push(Ok(group.clone()));
                }
                members.entry(group).or_default().push(record);
            }
            None => {
                slots.push(Err(record));
            }
        }
    }
    for slot in slots {
        match slot {
            Err(record) => {
                let truths = vec![Truth::Unknown; set.criteria.len()];
                results.push(finish(set, record.source_rows(), None, truths));
            }
            Ok(group) => {
                let lines = &members[&group];
                let truths = set
                    .criteria
                    .iter()
                    .zip(&reads)
                    .map(|(c, keys)| {
                        // Whole-group columns are read once (a group is never mixed: checked).
                        if keys.iter().all(|k| group_values.contains(k)) {
                            let values: Vec<CellValue> =
                                keys.iter().map(|k| group_value(lines, k)).collect();
                            criterion_truth(c, &values.iter().collect::<Vec<_>>())
                        } else {
                            let each = lines.iter().map(|r| on_record(c, keys, r));
                            match c.quantifier {
                                Some(Quantifier::AllLines) => each.fold(Truth::True, Truth::and),
                                _ => each.fold(Truth::False, Truth::or),
                            }
                        }
                    })
                    .collect();
                let rows = lines.iter().flat_map(|r| r.source_rows()).collect();
                results.push(finish(set, rows, Some(group), truths));
            }
        }
    }
    Ok(results)
}
