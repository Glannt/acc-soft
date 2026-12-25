//! User-defined criteria checks (CR-002, ADR-012 §3, §4, §6; WF-074).
//!
//! A criteria set is declarative JSON: criteria (column + allowlisted test),
//! and a combination (`EXPRESSION` or `CLASSIFY`), checked on each record of
//! the input table (CR-027: a "Gom nhóm" step makes one record per group). Evaluation is pure and deterministic: no I/O, no scripts, a
//! bounded expression tree.
//!
//! Three-valued logic: every criterion is `TRUE`, `FALSE` or `UNKNOWN`. An
//! invalid cell is always `UNKNOWN`. A blank cell is `UNKNOWN` unless the
//! author chose otherwise for that criterion (`on_missing`), except for the
//! two tests that are about emptiness (`HAS_VALUE`, `IS_EMPTY`). A blank is
//! never silently counted as "not satisfied" (ADR-012 §4).
//!
//! WF-091 (CR-004 §4.5, D-6, P-4): a set may combine its criteria into
//! several **rules** (`combination.kind = RULES`), each with its own
//! expression, message and severity. A record fails when at least one rule
//! is true (Kleene OR of the rules: unknown when none is true and one is
//! unknown); its severity is the most severe of the failing rules. A set
//! saved before (one expression + message + severity) is read and evaluated
//! exactly as before: it is the one-rule case.
//!
//! WF-105 (CR-008 §4.4): a set may be a **prefix table**
//! (`combination.kind = PREFIX_TABLE`): a staff column and rows of
//! (prefix, column that must be ≠ 0, column that must be = 0, severity). It is
//! stored as that table and compiled, when evaluated, into a `RULES` set of
//! existing tests: per row, `PREFIX_IN` on the staff column (a blank staff
//! cell is "no match"), `HAS_VALUE` on the ≠ 0 column (a blank is not ≠ 0)
//! and `BETWEEN 0 0` on the = 0 column (a blank is unknown). Prefixes may not
//! overlap, so at most one row matches a record. An optional rule reports a
//! record whose staff value matches no prefix ("Chưa xác định loại").

use std::borrow::Cow;
use std::cmp::Ordering;
use std::collections::{BTreeMap, HashSet};

use import_engine::profile::ProfileError;
use import_engine::source_schema::{ColumnSpec, ColumnType};
use import_engine::source_table::{CellValue, SourceRow, TableRecord};
use serde::{Deserialize, Serialize};

mod classification;
mod conditional;
mod decision_table;
pub use classification::{Class, Classification, MAX_CLASSES, Placed};
pub use conditional::{
    Action, Condition, ConditionalRule, MAX_CONDITIONAL_CRITERIA, MAX_CONDITIONAL_RULES,
    MAX_CONDITIONS, MAX_STOP_PLACES, MAX_TARGETS, STOP_CODES, Target,
};
pub use decision_table::{MAX_PRIORITY, MAX_TABLE_COLUMNS, MAX_TABLE_ROWS, TableColumn, TableRow};

use crate::compare::{
    MAX_EXPR_DEPTH, MAX_EXPR_LEAVES, NoValue, Operand, check_types, compare as compare_sides,
};
use crate::finding::Severity;
use crate::operators::{
    CompareOp, MAX_MATCH_CHARS, MAX_MATCH_VALUES, TextOp, check_pattern, text_matches,
};
use crate::rules::{SaleKeywords, sale_keyword, validate_keywords};

pub const MAX_CRITERIA: usize = 50;
pub const MAX_DEPTH: usize = 5;
pub const MAX_KEYWORDS: usize = 100;
pub const MAX_LIST_VALUES: usize = 100;
/// WF-091: rules in one set (AGENTS.md §5 limit).
pub const MAX_RULES: usize = 20;
/// WF-105: rows of a prefix table, and characters of one prefix.
pub const MAX_PREFIX_ROWS: usize = 50;
pub const MAX_PREFIX_CHARS: usize = 40;
/// WF-105: id of the compiled rule for a record that matches no prefix.
pub const UNMATCHED_RULE: &str = "chua_xac_dinh";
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
    /// WF-109 (CR-010 §5.1): text tests with one or more values, trimmed and
    /// case-insensitive unless `case_sensitive`.
    TextEq {
        values: Vec<String>,
        #[serde(default, skip_serializing_if = "std::ops::Not::not")]
        case_sensitive: bool,
    },
    TextNe {
        values: Vec<String>,
        #[serde(default, skip_serializing_if = "std::ops::Not::not")]
        case_sensitive: bool,
    },
    StartsWith {
        values: Vec<String>,
        #[serde(default, skip_serializing_if = "std::ops::Not::not")]
        case_sensitive: bool,
    },
    EndsWith {
        values: Vec<String>,
        #[serde(default, skip_serializing_if = "std::ops::Not::not")]
        case_sensitive: bool,
    },
    Contains {
        values: Vec<String>,
        #[serde(default, skip_serializing_if = "std::ops::Not::not")]
        case_sensitive: bool,
    },
    NotContains {
        values: Vec<String>,
        #[serde(default, skip_serializing_if = "std::ops::Not::not")]
        case_sensitive: bool,
    },
    /// WF-114 (CR-010 §6.1): `left` (the criterion's column when absent)
    /// compared with `right` (and `high` for `BETWEEN`); each side a
    /// column, a constant or an arithmetic expression.
    Compare {
        cmp: CompareOp,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        left: Option<Operand>,
        right: Operand,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        high: Option<Operand>,
    },
    /// `*` any run, `?` one character, `\` escapes.
    Matches {
        values: Vec<String>,
        #[serde(default, skip_serializing_if = "std::ops::Not::not")]
        case_sensitive: bool,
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
            Self::Compare { .. } => "COMPARE",
            other => other.text_match().map_or("", |(op, _, _)| op.info().code),
        }
    }

    fn allows(&self, data_type: ColumnType) -> bool {
        match self {
            // Compare: checked side by side in `check_columns`.
            Self::HasValue | Self::IsEmpty | Self::Compare { .. } => true,
            Self::ContainsKeyword { .. } | Self::Equals { .. } | Self::InList { .. } => {
                matches!(data_type, ColumnType::Text | ColumnType::Code)
            }
            Self::Gt { .. } | Self::Lt { .. } | Self::Between { .. } => data_type.is_numeric(),
            Self::PrefixIn { .. } => data_type == ColumnType::Code,
            _ => matches!(data_type, ColumnType::Text | ColumnType::Code),
        }
    }

    /// WF-109: the operator, values and case option of a text-match test.
    fn text_match(&self) -> Option<(TextOp, &[String], bool)> {
        let (op, values, case_sensitive) = match self {
            Self::TextEq {
                values,
                case_sensitive,
            } => (TextOp::TextEq, values, case_sensitive),
            Self::TextNe {
                values,
                case_sensitive,
            } => (TextOp::TextNe, values, case_sensitive),
            Self::StartsWith {
                values,
                case_sensitive,
            } => (TextOp::StartsWith, values, case_sensitive),
            Self::EndsWith {
                values,
                case_sensitive,
            } => (TextOp::EndsWith, values, case_sensitive),
            Self::Contains {
                values,
                case_sensitive,
            } => (TextOp::Contains, values, case_sensitive),
            Self::NotContains {
                values,
                case_sensitive,
            } => (TextOp::NotContains, values, case_sensitive),
            Self::Matches {
                values,
                case_sensitive,
            } => (TextOp::Matches, values, case_sensitive),
            _ => return None,
        };
        Some((op, values.as_slice(), *case_sensitive))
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
    /// Column key in the input table; empty when the comparison has its own left side.
    #[serde(default)]
    pub column: String,
    pub test: Test,
    #[serde(default)]
    pub on_missing: OnMissing,
    /// WF-124 (CR-014): the name shown to the user; required in a
    /// `CONDITIONAL` set.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub label: Option<String>,
    /// WF-124: the heading it is listed under (display only).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub section: Option<String>,
    /// CR-033: key of the library criterion this is a copy of; `None` for a
    /// criterion of the set alone. Display and update only: never evaluated.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub lib: Option<String>,
}

impl Criterion {
    /// CR-033: checks of one library criterion (as a criterion of a
    /// `CONDITIONAL` set: a valid id and a name).
    ///
    /// # Errors
    ///
    /// Every problem found, each with a stable code.
    pub fn validate_library(&self) -> Result<(), Vec<ProfileError>> {
        let mut errors = Vec::new();
        CriteriaSet::validate_criterion(self, &mut HashSet::new(), &mut errors);
        conditional::check_criterion(self, &mut errors);
        if self.lib.is_some() {
            errors.push(problem(
                "CRITERION_LIB_UNEXPECTED",
                "Tiêu chí thư viện không trỏ tới tiêu chí khác.".to_string(),
            ));
        }
        if errors.is_empty() {
            Ok(())
        } else {
            Err(errors)
        }
    }

    /// WF-114: the sides of a comparison, its column standing in for an
    /// absent `left`.
    fn compare_sides(&self) -> Option<(CompareOp, Cow<'_, Operand>, &Operand, Option<&Operand>)> {
        let Test::Compare {
            cmp,
            left,
            right,
            high,
        } = &self.test
        else {
            return None;
        };
        let left = left.as_ref().map_or_else(
            || {
                Cow::Owned(Operand::Column {
                    column: self.column.clone(),
                })
            },
            Cow::Borrowed,
        );
        Some((*cmp, left, right, high.as_ref()))
    }

    /// The columns of a comparison, in order, each once.
    fn reads(&self) -> Vec<&str> {
        let mut out = Vec::new();
        if let Test::Compare {
            left, right, high, ..
        } = &self.test
        {
            match left {
                Some(left) => left.columns(&mut out),
                None => out.push(self.column.as_str()),
            }
            right.columns(&mut out);
            if let Some(high) = high {
                high.columns(&mut out);
            }
        }
        out
    }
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
    /// WF-105: a table of staff-code prefixes; see the module docs.
    PrefixTable {
        staff_column: String,
        rows: Vec<PrefixRow>,
        unmatched: Unmatched,
    },
    /// WF-110 (CR-010 §4.1): key column, condition columns, rows by
    /// priority; see `criteria/decision_table.rs`.
    DecisionTable {
        key_column: String,
        columns: Vec<TableColumn>,
        rows: Vec<TableRow>,
        unmatched: Unmatched,
    },
    /// WF-124 (CR-014 §3): "Nếu – thì" rules; see `criteria/conditional.rs`.
    Conditional { rules: Vec<ConditionalRule> },
}

/// WF-105: one row of a prefix table. A record whose staff value starts with
/// `prefix` (trimmed, ignoring case) passes when `non_zero` ≠ 0 and `zero` = 0.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct PrefixRow {
    pub prefix: String,
    pub non_zero: String,
    pub zero: String,
    pub severity: Severity,
}

/// WF-105: whether a record matching no prefix gives a finding.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct Unmatched {
    pub report: bool,
    pub severity: Severity,
}

/// A user-defined criteria set.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct CriteriaSet {
    pub name: String,
    pub criteria: Vec<Criterion>,
    pub combination: Combination,
    /// Severity chosen by the author per outcome; an outcome left out makes
    /// no finding. There is no default (ADR-012 §3).
    #[serde(default)]
    pub severity: BTreeMap<Outcome, Severity>,
    /// Finding text; neutral wording only.
    pub message: String,
}

/// One evaluated record (a row, or a group of rows).
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct RecordResult {
    /// Source rows of the record (every row of a grouped record).
    pub rows: Vec<SourceRow>,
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

/// WF-109 (CR-010 §5.1): 1–20 values, each 1–40 characters, no repeats,
/// and `MATCHES` patterns that read.
fn check_text_match(
    criterion: &Criterion,
    op: TextOp,
    values: &[String],
    case_sensitive: bool,
    errors: &mut Vec<ProfileError>,
) {
    let mut seen = HashSet::new();
    let bad = values.is_empty()
        || values.len() > MAX_MATCH_VALUES
        || values.iter().any(|v| {
            let key = if case_sensitive {
                v.split_whitespace().collect::<Vec<_>>().join(" ")
            } else {
                normalize(v)
            };
            key.is_empty() || key.chars().count() > MAX_MATCH_CHARS || !seen.insert(key)
        });
    if bad {
        errors.push(problem(
            "CRITERION_VALUES_INVALID",
            format!(
                "Tiêu chí “{}”: cần 1–{MAX_MATCH_VALUES} giá trị, không trống, không trùng, mỗi giá trị tối đa {MAX_MATCH_CHARS} ký tự.",
                criterion.id
            ),
        ));
    }
    if op == TextOp::Matches && values.iter().any(|v| check_pattern(v).is_err()) {
        errors.push(problem(
            "CRITERION_PATTERN_INVALID",
            format!(
                "Tiêu chí “{}”: mẫu dùng * (chuỗi bất kỳ) và ? (một ký tự); gõ \\* hoặc \\? hoặc \\\\ để được chính ký tự đó.",
                criterion.id
            ),
        ));
    }
}

/// WF-114: operand count, nesting, constants, rounding, `high` only for
/// `BETWEEN`.
fn check_compare_structure(
    criterion: &Criterion,
    cmp: CompareOp,
    left: Option<&Operand>,
    right: &Operand,
    high: Option<&Operand>,
    errors: &mut Vec<ProfileError>,
) {
    let invalid = |reason: String| {
        problem(
            "CRITERION_EXPR_INVALID",
            format!("Tiêu chí “{}”: {reason}.", criterion.id),
        )
    };
    if (cmp == CompareOp::Between) != high.is_some() {
        errors.push(invalid(
            "“trong khoảng” cần hai số; các phép khác cần một".into(),
        ));
    }
    let sides: Vec<&Operand> = left.into_iter().chain([right]).chain(high).collect();
    let leaves = usize::from(left.is_none()) + sides.iter().map(|o| o.leaves()).sum::<usize>();
    if leaves > MAX_EXPR_LEAVES || sides.iter().any(|o| o.depth() > MAX_EXPR_DEPTH) {
        errors.push(invalid(format!(
            "biểu thức tối đa {MAX_EXPR_LEAVES} cột / số và {MAX_EXPR_DEPTH} tầng phép tính"
        )));
    }
    for side in sides {
        if let Err(reason) = side.check_structure() {
            errors.push(invalid(reason));
        }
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
        if matches!(
            self.combination,
            Combination::PrefixTable { .. } | Combination::DecisionTable { .. }
        ) {
            // The table compiles into its own criteria; none are declared.
            if !self.criteria.is_empty() {
                errors.push(problem(
                    "PREFIX_TABLE_CRITERIA_UNEXPECTED",
                    "Bảng không khai báo tiêu chí riêng.".to_string(),
                ));
            }
        } else if matches!(self.combination, Combination::Conditional { .. }) {
            // CR-023 §3.4: a "Nếu – thì" set has its own, higher cap.
            if self.criteria.is_empty() {
                errors.push(problem(
                    "CRITERIA_COUNT_INVALID",
                    format!("Cần 1–{MAX_CONDITIONAL_CRITERIA} tiêu chí."),
                ));
            }
        } else if self.criteria.is_empty() || self.criteria.len() > MAX_CRITERIA {
            errors.push(problem(
                "CRITERIA_COUNT_INVALID",
                format!("Cần 1–{MAX_CRITERIA} tiêu chí."),
            ));
        }
        let mut ids = HashSet::new();
        for criterion in &self.criteria {
            Self::validate_criterion(criterion, &mut ids, &mut errors);
        }
        match &self.combination {
            Combination::Expression { expr } => check_bounded_expr(expr, &ids, &mut errors),
            Combination::Rules { rules } => self.validate_rules(rules, &ids, &mut errors),
            Combination::Classify => {}
            Combination::Conditional { rules } => {
                conditional::validate(self, rules, &ids, &mut errors);
            }
            Combination::PrefixTable {
                staff_column, rows, ..
            } => self.validate_prefix_table(staff_column, rows, &mut errors),
            Combination::DecisionTable {
                key_column,
                columns,
                rows,
                ..
            } => {
                let before = errors.len();
                self.validate_table(key_column, columns, rows, &mut errors);
                // Each cell is an ordinary criterion: check it as one, once
                // the table's shape is right (no echo of the same mistake).
                if errors.len() == before {
                    let compiled = self.compiled(&[]);
                    let mut cell_ids = HashSet::new();
                    for criterion in &compiled.criteria {
                        Self::validate_criterion(criterion, &mut cell_ids, &mut errors);
                    }
                }
            }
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

    fn validate_prefix_table(
        &self,
        staff_column: &str,
        rows: &[PrefixRow],
        errors: &mut Vec<ProfileError>,
    ) {
        if self.severity.contains_key(&Outcome::FullMatch)
            || self.severity.contains_key(&Outcome::NoMatch)
        {
            errors.push(problem(
                "PREFIX_TABLE_SEVERITY_UNEXPECTED",
                "Bảng mẫu mã: mức độ khi không đạt đặt ở từng dòng; chỉ chọn thêm mức độ khi không đủ dữ liệu.".to_string(),
            ));
        }
        if rows.is_empty() || rows.len() > MAX_PREFIX_ROWS {
            errors.push(problem(
                "PREFIX_TABLE_ROWS_INVALID",
                format!("Cần 1–{MAX_PREFIX_ROWS} dòng mẫu."),
            ));
        }
        if staff_column.trim().is_empty()
            || rows
                .iter()
                .any(|r| r.non_zero.trim().is_empty() || r.zero.trim().is_empty())
        {
            errors.push(problem(
                "PREFIX_TABLE_COLUMN_MISSING",
                "Bảng mẫu mã: chọn cột nhân viên và hai cột của mỗi dòng.".to_string(),
            ));
        }
        let mut seen: Vec<String> = Vec::new();
        for row in rows {
            let prefix = row.prefix.trim();
            if prefix.is_empty() || prefix.chars().count() > MAX_PREFIX_CHARS {
                errors.push(problem(
                    "PREFIX_TABLE_PREFIX_INVALID",
                    format!("Mẫu mã cần 1–{MAX_PREFIX_CHARS} ký tự."),
                ));
                continue;
            }
            // Same comparison as PREFIX_IN: trimmed, upper case.
            let upper = prefix.to_uppercase();
            if seen.contains(&upper) {
                errors.push(problem(
                    "PREFIX_TABLE_PREFIX_DUPLICATE",
                    format!("Mẫu “{prefix}” bị trùng."),
                ));
            } else if let Some(other) = seen
                .iter()
                .find(|s| s.starts_with(&upper) || upper.starts_with(s.as_str()))
            {
                errors.push(problem(
                    "PREFIX_TABLE_PREFIX_OVERLAP",
                    format!("Mẫu “{prefix}” và “{other}” chồng nhau: một mã khớp cả hai."),
                ));
            }
            seen.push(upper);
            if !row.non_zero.trim().is_empty() && row.non_zero == row.zero {
                errors.push(problem(
                    "PREFIX_TABLE_SAME_COLUMN",
                    format!(
                        "Mẫu “{prefix}”: cột phải khác 0 và cột phải bằng 0 cần là hai cột khác nhau."
                    ),
                ));
            }
        }
    }

    /// WF-105: a prefix table as the `RULES` set it evaluates as; any other
    /// set as it is. `columns` name the columns in the finding text.
    #[must_use]
    #[allow(clippy::too_many_lines)] // the WF-105 compile, kept as it was
    pub fn compiled(&self, columns: &[ColumnSpec]) -> Cow<'_, Self> {
        if let Combination::DecisionTable {
            key_column,
            columns: table_columns,
            rows,
            unmatched,
        } = &self.combination
        {
            return Cow::Owned(self.compile_table(key_column, table_columns, rows, *unmatched));
        }
        if let Combination::Conditional { rules } = &self.combination {
            return Cow::Owned(conditional::compile(self, rules));
        }
        let Combination::PrefixTable {
            staff_column,
            rows,
            unmatched,
        } = &self.combination
        else {
            return Cow::Borrowed(self);
        };
        let label = |key: &str| {
            columns
                .iter()
                .find(|c| c.key == key)
                .and_then(|c| c.label.clone().or_else(|| c.letter.clone()))
                .unwrap_or_else(|| key.to_string())
        };
        let criterion = |id: &str, column: &str, test: Test, on_missing: OnMissing| Criterion {
            id: id.to_string(),
            column: column.to_string(),
            test,
            on_missing,
            label: None,
            section: None,
            lib: None,
        };
        let leaf = |id: &str| Expr::Criterion { id: id.to_string() };
        let staff = label(staff_column);
        let mut criteria = Vec::new();
        let mut rules = Vec::new();
        let mut matched = Vec::new();
        for (index, row) in rows.iter().enumerate() {
            let id = format!("m{}", index + 1);
            let prefix = row.prefix.trim();
            let (non_zero, zero) = (format!("{id}_khac_0"), format!("{id}_bang_0"));
            let prefixes = vec![prefix.to_string()];
            // A blank staff cell matches no prefix.
            criteria.push(criterion(
                &id,
                staff_column,
                Test::PrefixIn { prefixes },
                OnMissing::False,
            ));
            criteria.push(criterion(
                &non_zero,
                &row.non_zero,
                Test::HasValue,
                OnMissing::Unknown,
            ));
            let zero_test = Test::Between {
                min: "0".into(),
                max: "0".into(),
            };
            criteria.push(criterion(&zero, &row.zero, zero_test, OnMissing::Unknown));
            let pass = Expr::And {
                items: vec![leaf(&non_zero), leaf(&zero)],
            };
            rules.push(Rule {
                id: id.clone(),
                name: format!("Mẫu {prefix}"),
                expr: Expr::And {
                    items: vec![
                        leaf(&id),
                        Expr::Not {
                            item: Box::new(pass),
                        },
                    ],
                },
                message: format!(
                    "{staff} mã {prefix}: {} cần khác 0 và {} cần bằng 0 — cần kiểm tra",
                    label(&row.non_zero),
                    label(&row.zero)
                ),
                severity: row.severity,
            });
            matched.push(leaf(&id));
        }
        if unmatched.report {
            rules.push(Rule {
                id: UNMATCHED_RULE.to_string(),
                name: "Chưa xác định loại".to_string(),
                expr: Expr::Not {
                    item: Box::new(Expr::Or { items: matched }),
                },
                message: format!(
                    "Chưa xác định loại: {staff} không khớp mẫu mã nào — cần kiểm tra"
                ),
                severity: unmatched.severity,
            });
        }
        Cow::Owned(Self {
            criteria,
            combination: Combination::Rules { rules },
            ..self.clone()
        })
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
            Test::Compare {
                cmp,
                left,
                right,
                high,
            } => {
                check_compare_structure(
                    criterion,
                    *cmp,
                    left.as_ref(),
                    right,
                    high.as_ref(),
                    errors,
                );
            }
            text => {
                // WF-109: only the text-match tests are left.
                if let Some((op, values, case_sensitive)) = text.text_match() {
                    check_text_match(criterion, op, values, case_sensitive, errors);
                }
            }
        }
    }

    /// Checks the set against the columns of its input table: every column
    /// exists and each test fits its column type.
    ///
    /// # Errors
    ///
    /// Every problem found, each with a stable code.
    pub fn check_columns(&self, columns: &[ColumnSpec]) -> Result<(), Vec<ProfileError>> {
        if matches!(self.combination, Combination::Conditional { .. }) {
            return conditional::check_columns(self, columns);
        }
        let mut errors = Vec::new();
        let find = |key: &str| columns.iter().find(|c| c.key == key);
        if let Combination::PrefixTable {
            staff_column, rows, ..
        } = &self.combination
        {
            check_prefix_columns(staff_column, rows, columns, &mut errors);
        }
        if matches!(self.combination, Combination::DecisionTable { .. }) {
            if let Err(cells) = self.compiled(columns).check_columns(columns) {
                errors.extend(cells);
            }
        }
        for criterion in &self.criteria {
            if let Some((op, left, right, high)) = criterion.compare_sides() {
                check_compare_columns(criterion, op, &left, right, high, columns, &mut errors);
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
        }
        if errors.is_empty() {
            Ok(())
        } else {
            Err(errors)
        }
    }
}

/// WF-114: every column exists and the sides are of one kind.
fn check_compare_columns(
    criterion: &Criterion,
    op: CompareOp,
    left: &Operand,
    right: &Operand,
    high: Option<&Operand>,
    columns: &[ColumnSpec],
    errors: &mut Vec<ProfileError>,
) {
    let find = |key: &str| columns.iter().find(|c| c.key == key).map(|c| c.data_type);
    if let Err(reason) = check_types(op, left, right, high, &find) {
        errors.push(problem(
            "CRITERION_EXPR_TYPE",
            format!("Tiêu chí “{}”: {reason}.", criterion.id),
        ));
    }
}

/// WF-105: the staff column is text / code, the others money / number.
fn check_prefix_columns(
    staff_column: &str,
    rows: &[PrefixRow],
    columns: &[ColumnSpec],
    errors: &mut Vec<ProfileError>,
) {
    let find = |key: &str| columns.iter().find(|c| c.key == key);
    let wanted = std::iter::once((staff_column, false)).chain(
        rows.iter()
            .flat_map(|r| [(r.non_zero.as_str(), true), (r.zero.as_str(), true)]),
    );
    for (key, numeric) in wanted {
        let Some(column) = find(key) else {
            errors.push(problem(
                "PREFIX_TABLE_COLUMN_UNKNOWN",
                format!("Bảng mẫu mã: cột “{key}” không có trong bảng."),
            ));
            continue;
        };
        let fits = if numeric {
            column.data_type.is_numeric()
        } else {
            matches!(column.data_type, ColumnType::Text | ColumnType::Code)
        };
        if !fits {
            errors.push(problem(
                "PREFIX_TABLE_COLUMN_TYPE",
                format!(
                    "Bảng mẫu mã: cột “{key}” cần là {}.",
                    if numeric {
                        "cột tiền / số"
                    } else {
                        "cột chữ / mã"
                    }
                ),
            ));
        }
    }
}

/// A criterion reads one column, or a comparison with its own left side.
fn check_target(criterion: &Criterion, errors: &mut Vec<ProfileError>) {
    if let Test::Compare { left: Some(_), .. } = criterion.test {
        if !criterion.column.is_empty() {
            errors.push(problem(
                "CRITERION_TARGET_INVALID",
                format!(
                    "Tiêu chí “{}”: vế trái là biểu thức thì không chọn thêm cột.",
                    criterion.id
                ),
            ));
        }
    } else if criterion.column.trim().is_empty() {
        errors.push(problem(
            "CRITERION_COLUMN_MISSING",
            format!("Tiêu chí “{}” chưa chọn cột.", criterion.id),
        ));
    }
}

/// Result of a criterion on the values of the columns it reads.
fn criterion_truth(criterion: &Criterion, keys: &[&str], values: &[&CellValue]) -> Truth {
    if let Some((cmp, left, right, high)) = criterion.compare_sides() {
        let side = |o: &Operand| o.value(keys, values);
        let sides = (side(&left), side(right), high.map(side).transpose());
        return match sides {
            (Ok(l), Ok(r), Ok(h)) => {
                compare_sides(cmp, l, r, h).map_or(Truth::Unknown, Truth::from_bool)
            }
            (Err(NoValue::Blank), ..) | (_, Err(NoValue::Blank), _) | (.., Err(NoValue::Blank)) => {
                match criterion.on_missing {
                    OnMissing::Unknown => Truth::Unknown,
                    OnMissing::False => Truth::False,
                    OnMissing::True => Truth::True,
                }
            }
            _ => Truth::Unknown,
        };
    }
    values.first().map_or(Truth::Unknown, |value| {
        test_value(&criterion.test, value, criterion.on_missing)
    })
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
        other => match (other.text_match(), cell_text) {
            // A pattern that does not read was refused on save: unknown, never a guess.
            (Some((op, values, case_sensitive)), Some(t)) => {
                text_matches(op, values, case_sensitive, t).map_or(Truth::Unknown, Truth::from_bool)
            }
            _ => Truth::Unknown,
        },
    }
}

fn cell_value<'a>(record: &'a TableRecord, column: &str) -> &'a CellValue {
    record
        .cells
        .get(column)
        .map_or(&CellValue::Missing, |cell| &cell.value)
}

fn finish(set: &CriteriaSet, rows: Vec<SourceRow>, truths: Vec<Truth>) -> RecordResult {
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
        Combination::PrefixTable { .. }
        | Combination::DecisionTable { .. }
        | Combination::Conditional { .. } => {
            unreachable!("evaluate compiles a table first")
        }
    };
    let severity = failing.or_else(|| set.severity.get(&outcome).copied());
    RecordResult {
        rows,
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

/// Evaluates `set` on the records of a table whose columns are `columns`,
/// one result per record, in the order of the table.
///
/// # Errors
///
/// The set is invalid or does not fit the columns.
pub fn evaluate(
    set: &CriteriaSet,
    columns: &[ColumnSpec],
    records: &[TableRecord],
) -> Result<Vec<RecordResult>, Vec<ProfileError>> {
    set.validate()?;
    set.check_columns(columns)?;
    if let Combination::Conditional { rules } = &set.combination {
        let compiled = conditional::compile(set, rules);
        let results = run(&compiled, records);
        let stops = conditional::undetermined(&compiled, columns, records, &results);
        // CR-014 §3.7: a record the rules cannot conclude stops the run.
        if !stops.is_empty() {
            return Err(conditional::stop_list(stops));
        }
        return Ok(results);
    }
    Ok(run(&set.compiled(columns), records))
}

/// Like [`evaluate`], for lines judged in groups (CR-044 §5.2): a line the
/// rules cannot conclude is a result, it does not stop the run. A line passes
/// (`NO_MATCH`) when no rule fails, so also when no rule applies to it.
///
/// # Errors
///
/// As [`evaluate`]; `CHECK_GROUP_SET_UNSUPPORTED` for a set that is not made
/// of rules, whose lines do not pass or fail.
pub fn evaluate_lines(
    set: &CriteriaSet,
    columns: &[ColumnSpec],
    records: &[TableRecord],
) -> Result<Vec<RecordResult>, Vec<ProfileError>> {
    if !matches!(
        set.combination,
        Combination::Conditional { .. } | Combination::Rules { .. }
    ) {
        return Err(vec![problem(
            "CHECK_GROUP_SET_UNSUPPORTED",
            "Bộ tiêu chí dạng cũ không xét theo nhóm dòng được.".to_string(),
        )]);
    }
    set.validate()?;
    set.check_columns(columns)?;
    Ok(run(&set.compiled(columns), records))
}

/// The columns a criterion reads (checked to exist).
fn reads(c: &Criterion) -> Vec<&str> {
    if matches!(c.test, Test::Compare { .. }) {
        c.reads()
    } else {
        vec![c.column.as_str()]
    }
}

/// Evaluates a valid, compiled set that fits the columns.
fn run(set: &CriteriaSet, records: &[TableRecord]) -> Vec<RecordResult> {
    let reads: Vec<Vec<&str>> = set.criteria.iter().map(reads).collect();
    records
        .iter()
        .map(|record| {
            let truths = set
                .criteria
                .iter()
                .zip(&reads)
                .map(|(c, keys)| {
                    let values: Vec<&CellValue> =
                        keys.iter().map(|k| cell_value(record, k)).collect();
                    criterion_truth(c, keys, &values)
                })
                .collect();
            finish(set, record.source_rows(), truths)
        })
        .collect()
}
