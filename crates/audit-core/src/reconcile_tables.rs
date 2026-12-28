//! Two-table reconciliation (CR-002, ADR-012 §2, WF-076).
//!
//! A reconcile set matches the records of a left and a right table by key
//! columns and compares sums of ±columns. Pure and deterministic.
//!
//! - Aggregation is chosen per side: `NONE` (a repeated key is reported as a
//!   duplicate, never collapsed) or `SUM_BY_KEY`. Under `SUM_BY_KEY` a column
//!   the schema marks as a group value (an invoice-level amount repeated on
//!   every line) is taken once per key, not summed; lines that disagree make
//!   it unknown.
//! - Equality is exact (whole VND, exact decimals); tolerance is 0.
//! - A blank is unknown unless the comparison says `ZERO`; an invalid cell is
//!   always unknown. A key on one side only is `INSUFFICIENT_DATA`.
//! - `difference = left − right`.
//! - WF-092 (CR-004 §4.4): a key column may have any type. Text / code keys
//!   compare their raw text (trim / case as chosen); money, quantity and
//!   percent keys compare the normalized number (`125000` = `125000.0`);
//!   date-time keys the normalized timestamp. A blank or invalid key cell
//!   leaves the row keyless, listed, never matched.
//! - A text comparison (`text`) asks Left = Right on one text / code column
//!   per side; a blank or invalid cell is unknown, never coerced.

use std::collections::{BTreeMap, HashSet};

use import_engine::profile::ProfileError;
use import_engine::source_schema::{ColumnSpec, ColumnType};
use import_engine::source_table::{CellValue, SourceRow, TableCell, TableRecord};
use serde::{Deserialize, Serialize};

use crate::criteria::{Outcome, Truth};
use crate::finding::Severity;
use crate::user_steps::rows_of;

pub const MAX_KEYS: usize = 5;
pub const MAX_COMPARISONS: usize = 20;
const MAX_TERMS: usize = 10;
const MAX_ID_CHARS: usize = 20;
const MAX_NAME_CHARS: usize = 80;
/// Largest decimal scale kept exactly.
const MAX_SCALE: u32 = 18;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "SCREAMING_SNAKE_CASE")]
pub enum Aggregation {
    None,
    SumByKey,
}

/// One pair of key columns.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct KeyPair {
    pub left: String,
    pub right: String,
    /// Ignore spaces around the value.
    pub trim: bool,
    pub ignore_case: bool,
}

/// `+column` or `−column`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Term {
    pub column: String,
    #[serde(default)]
    pub negate: bool,
}

/// What a blank cell counts as in a comparison. Default: unknown.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "SCREAMING_SNAKE_CASE")]
pub enum BlankAs {
    #[default]
    Unknown,
    Zero,
}

/// Options of a text comparison (WF-092).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct TextMatch {
    /// Ignore spaces around the value.
    pub trim: bool,
    pub ignore_case: bool,
}

/// Left terms vs right terms.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Comparison {
    pub id: String,
    pub left: Vec<Term>,
    pub right: Vec<Term>,
    #[serde(default)]
    pub blank_as: BlankAs,
    /// WF-092: present = a text comparison of one column per side; absent =
    /// the sum comparison, as before (old sets read and hash unchanged).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub text: Option<TextMatch>,
    /// CR-022 §3.4: a key on both sides whose comparison does not hold, or
    /// lacks data, is reported at this severity. Absent = not reported, as
    /// before (old sets read and hash unchanged).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub report: Option<Severity>,
    /// CR-029 AC-8: the name shown in the table's columns; absent = the id.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub label: Option<String>,
}

impl Comparison {
    /// How the comparison is named in column labels: its label, else its id.
    #[must_use]
    pub fn display(&self) -> &str {
        self.label
            .as_deref()
            .map(str::trim)
            .filter(|l| !l.is_empty())
            .unwrap_or(&self.id)
    }
}

/// CR-029: comparisons judged together for one purpose; a comparison may be
/// in several groups. Each group has its own result per key.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ComparisonGroup {
    pub id: String,
    pub name: String,
    /// Comparison ids, at least one.
    pub comparisons: Vec<String>,
    /// A key whose group result is not a full match is reported at this
    /// severity (AC-6). Absent = not reported.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub report: Option<Severity>,
}

/// A user-defined reconcile set.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ReconcileSet {
    pub name: String,
    pub keys: Vec<KeyPair>,
    pub left_aggregation: Aggregation,
    pub right_aggregation: Aggregation,
    #[serde(default)]
    pub comparisons: Vec<Comparison>,
    /// WF-104 (CR-008 §3): report keys found on one side only. Absent = off,
    /// as before (old sets read and hash unchanged).
    #[serde(default, skip_serializing_if = "MissingReport::is_off")]
    pub missing: MissingReport,
    /// CR-029: groups of comparisons. Absent = none (old sets read and hash
    /// unchanged).
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub groups: Vec<ComparisonGroup>,
}

/// WF-104: which one-sided keys a reconcile step reports, each side with the
/// severity the user chose; `None` = that side is not reported.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct MissingReport {
    /// Keys on the left only (`LEFT_ONLY`).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub left_only: Option<Severity>,
    /// Keys on the right only (`RIGHT_ONLY`).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub right_only: Option<Severity>,
}

impl ReconcileSet {
    /// The step's findings port carries something (WF-104, CR-022 §3.4).
    #[must_use]
    pub fn reports(&self) -> bool {
        !self.missing.is_off()
            || self.comparisons.iter().any(|c| c.report.is_some())
            || self.groups.iter().any(|g| g.report.is_some())
    }

    /// How a comparison reads: its column labels, `a + b = c` (CR-022).
    #[must_use]
    pub fn comparison_name(
        comparison: &Comparison,
        left: &[ColumnSpec],
        right: &[ColumnSpec],
    ) -> String {
        // CR-029 AC-8: a name the user gave wins.
        if let Some(label) = comparison
            .label
            .as_deref()
            .map(str::trim)
            .filter(|l| !l.is_empty())
        {
            return label.to_string();
        }
        let side = |terms: &[Term], columns: &[ColumnSpec]| {
            terms
                .iter()
                .enumerate()
                .map(|(index, term)| {
                    let label = columns
                        .iter()
                        .find(|c| c.key == term.column)
                        .and_then(|c| c.label.clone())
                        .unwrap_or_else(|| term.column.clone());
                    match (index, term.negate) {
                        (0, false) => label,
                        (0, true) => format!("− {label}"),
                        (_, false) => format!(" + {label}"),
                        (_, true) => format!(" − {label}"),
                    }
                })
                .collect::<String>()
        };
        format!(
            "{} = {}",
            side(&comparison.left, left),
            side(&comparison.right, right)
        )
    }
}

impl MissingReport {
    /// Nothing is reported.
    #[must_use]
    pub const fn is_off(&self) -> bool {
        self.left_only.is_none() && self.right_only.is_none()
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "SCREAMING_SNAKE_CASE")]
pub enum Presence {
    Both,
    LeftOnly,
    RightOnly,
}

/// One comparison on one key. `left` / `right` are `Money`, `Decimal`
/// (`Text` for a text comparison), `Missing` (no record on that side, or a
/// blank) or `Invalid`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct ComparisonResult {
    pub id: String,
    pub left: CellValue,
    pub right: CellValue,
    /// `left − right` when both are numbers.
    pub difference: Option<CellValue>,
    pub truth: Truth,
}

/// One row of the reconciliation table: one key.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct ReconcileRow {
    /// Normalised key values.
    pub key: Vec<String>,
    pub presence: Presence,
    /// Source rows on each side.
    pub left_rows: Vec<SourceRow>,
    pub right_rows: Vec<SourceRow>,
    /// The key repeats on a side whose aggregation is `NONE`.
    pub left_duplicate: bool,
    pub right_duplicate: bool,
    pub comparisons: Vec<ComparisonResult>,
    pub outcome: Outcome,
    /// CR-046 §3.1: the key is on one side only, and files of the other side
    /// were not read: it may be in them. Never "only on one side" then.
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub other_side_unread: bool,
    /// CR-029: each group's result, in the set's group order.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub groups: Vec<GroupResult>,
}

/// CR-029: a group's result on one key.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct GroupResult {
    pub id: String,
    pub outcome: Outcome,
}

/// The reconciliation table. Rows follow the left table, then right-only
/// keys in right-table order.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct ReconcileTable {
    pub rows: Vec<ReconcileRow>,
    /// Rows with an empty key column: not matched, listed so none is lost.
    pub keyless_left: Vec<SourceRow>,
    pub keyless_right: Vec<SourceRow>,
    /// CR-029: the set's groups in order, so a stored table names its
    /// group columns and their comparisons. Empty for a set without groups.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub groups: Vec<ComparisonGroup>,
    /// CR-029 AC-8: comparison id → name the user gave; empty when none.
    #[serde(skip_serializing_if = "BTreeMap::is_empty")]
    pub labels: BTreeMap<String, String>,
}

/// The columns of one input table.
#[derive(Debug, Clone, Copy)]
pub struct Side<'a> {
    pub columns: &'a [ColumnSpec],
    pub records: &'a [TableRecord],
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

impl ReconcileSet {
    /// Structural checks and ADR-012 §6 limits.
    ///
    /// # Errors
    ///
    /// Every problem found, each with a stable code.
    pub fn validate(&self) -> Result<(), Vec<ProfileError>> {
        let mut errors = Vec::new();
        let name = self.name.trim();
        if name.is_empty() || name.chars().count() > MAX_NAME_CHARS {
            errors.push(problem(
                "RECONCILE_NAME_INVALID",
                format!("Tên cấu hình đối soát cần 1–{MAX_NAME_CHARS} ký tự."),
            ));
        }
        if self.keys.is_empty() || self.keys.len() > MAX_KEYS {
            errors.push(problem(
                "RECONCILE_KEYS_INVALID",
                format!("Cần 1–{MAX_KEYS} cặp cột khóa."),
            ));
        }
        if self
            .keys
            .iter()
            .any(|k| k.left.trim().is_empty() || k.right.trim().is_empty())
        {
            errors.push(problem(
                "RECONCILE_KEY_COLUMN_MISSING",
                "Cặp cột khóa chưa chọn đủ cột hai bên.".to_string(),
            ));
        }
        if self.comparisons.len() > MAX_COMPARISONS {
            errors.push(problem(
                "RECONCILE_COMPARISONS_TOO_MANY",
                format!("Tối đa {MAX_COMPARISONS} phép so."),
            ));
        }
        let mut ids = HashSet::new();
        for comparison in &self.comparisons {
            if !valid_id(&comparison.id) {
                errors.push(problem(
                    "COMPARISON_ID_INVALID",
                    format!(
                        "Mã phép so “{}” chỉ gồm a–z, 0–9 và _, bắt đầu bằng chữ, tối đa {MAX_ID_CHARS} ký tự.",
                        comparison.id
                    ),
                ));
            } else if !ids.insert(comparison.id.as_str()) {
                errors.push(problem(
                    "COMPARISON_ID_DUPLICATE",
                    format!("Mã phép so “{}” bị trùng.", comparison.id),
                ));
            }
            let bad_side = |terms: &[Term]| {
                terms.is_empty()
                    || terms.len() > MAX_TERMS
                    || terms.iter().any(|t| t.column.trim().is_empty())
            };
            let bad_text = comparison.text.is_some()
                && (comparison.left.len() != 1
                    || comparison.right.len() != 1
                    || comparison
                        .left
                        .iter()
                        .chain(&comparison.right)
                        .any(|t| t.negate)
                    || comparison.blank_as != BlankAs::Unknown);
            if bad_text {
                errors.push(problem(
                    "COMPARISON_TEXT_INVALID",
                    format!(
                        "Phép so chữ “{}”: mỗi bên đúng một cột, không đổi dấu, ô trống không tính là 0.",
                        comparison.id
                    ),
                ));
            }
            if bad_side(&comparison.left) || bad_side(&comparison.right) {
                errors.push(problem(
                    "COMPARISON_TERMS_INVALID",
                    format!(
                        "Phép so “{}”: mỗi bên cần 1–{MAX_TERMS} cột.",
                        comparison.id
                    ),
                ));
            }
        }
        self.validate_groups(&ids, &mut errors);
        if errors.is_empty() {
            Ok(())
        } else {
            Err(errors)
        }
    }

    /// CR-029 AC-7: each group is named, has a unique id, and lists at least
    /// one comparison of the set, each once.
    fn validate_groups(&self, comparisons: &HashSet<&str>, errors: &mut Vec<ProfileError>) {
        if self.groups.len() > MAX_COMPARISONS {
            errors.push(problem(
                "GROUPS_TOO_MANY",
                format!("Tối đa {MAX_COMPARISONS} nhóm phép so."),
            ));
        }
        let mut ids = HashSet::new();
        for group in &self.groups {
            let name = group.name.trim();
            if name.is_empty() || name.chars().count() > MAX_NAME_CHARS {
                errors.push(problem(
                    "GROUP_NAME_EMPTY",
                    format!("Tên nhóm phép so cần 1–{MAX_NAME_CHARS} ký tự."),
                ));
            }
            if !valid_id(&group.id) {
                errors.push(problem(
                    "GROUP_ID_INVALID",
                    format!(
                        "Mã nhóm “{}” chỉ gồm a–z, 0–9 và _, bắt đầu bằng chữ.",
                        group.id
                    ),
                ));
            } else if !ids.insert(group.id.as_str()) {
                errors.push(problem(
                    "GROUP_ID_DUPLICATE",
                    format!("Mã nhóm “{}” bị trùng.", group.id),
                ));
            }
            if group.comparisons.is_empty() {
                errors.push(problem(
                    "GROUP_EMPTY",
                    format!("Nhóm “{name}” chưa có phép so nào."),
                ));
            }
            let mut seen = HashSet::new();
            for id in &group.comparisons {
                if !comparisons.contains(id.as_str()) || !seen.insert(id.as_str()) {
                    errors.push(problem(
                        "GROUP_UNKNOWN_COMPARISON",
                        format!(
                            "Nhóm “{name}”: phép so “{id}” không có trong cấu hình hoặc bị lặp."
                        ),
                    ));
                }
            }
        }
    }

    /// Checks the set against the columns of both tables.
    ///
    /// # Errors
    ///
    /// Unknown columns, sum comparisons mixing money and quantity or using
    /// other types, text comparisons on columns that are not text / code.
    /// A key column may have any type (WF-092).
    pub fn check_columns(
        &self,
        left: &[ColumnSpec],
        right: &[ColumnSpec],
    ) -> Result<(), Vec<ProfileError>> {
        let mut errors = Vec::new();
        let find = |columns: &'_ [ColumnSpec], key: &str| -> Option<ColumnType> {
            columns.iter().find(|c| c.key == key).map(|c| c.data_type)
        };
        let unknown = |side: &str, key: &str, errors: &mut Vec<ProfileError>| {
            errors.push(problem(
                "RECONCILE_COLUMN_UNKNOWN",
                format!("Cột “{key}” không có trong bảng {side}."),
            ));
        };
        for pair in &self.keys {
            for (side, columns, key) in [("trái", left, &pair.left), ("phải", right, &pair.right)]
            {
                if find(columns, key).is_none() {
                    unknown(side, key, &mut errors);
                }
            }
        }
        for comparison in &self.comparisons {
            let mut types: Vec<ColumnType> = Vec::new();
            for (side, columns, terms) in [
                ("trái", left, &comparison.left),
                ("phải", right, &comparison.right),
            ] {
                for term in terms {
                    match find(columns, &term.column) {
                        None => unknown(side, &term.column, &mut errors),
                        Some(ColumnType::Text | ColumnType::Code) if comparison.text.is_some() => {}
                        Some(_) if comparison.text.is_some() => errors.push(problem(
                            "COMPARISON_TYPE_INVALID",
                            format!(
                                "Phép so chữ “{}”: cột “{}” cần kiểu chữ hoặc mã.",
                                comparison.id, term.column
                            ),
                        )),
                        Some(t @ (ColumnType::Money | ColumnType::Quantity)) => {
                            if !types.contains(&t) {
                                types.push(t);
                            }
                        }
                        Some(_) => errors.push(problem(
                            "COMPARISON_TYPE_INVALID",
                            format!(
                                "Phép so “{}”: cột “{}” cần kiểu tiền hoặc số lượng.",
                                comparison.id, term.column
                            ),
                        )),
                    }
                }
            }
            if types.len() > 1 {
                errors.push(problem(
                    "COMPARISON_TYPES_MIXED",
                    format!(
                        "Phép so “{}”: không trộn cột tiền với cột số lượng.",
                        comparison.id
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

/// An exact number: whole VND, or a decimal as mantissa × 10^−scale.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Num {
    Money(i64),
    Dec(i128, u32),
}

fn parse_decimal(text: &str) -> Option<Num> {
    let (negative, digits) = text
        .strip_prefix('-')
        .map_or((false, text), |rest| (true, rest));
    let (whole, fraction) = digits.split_once('.').unwrap_or((digits, ""));
    let fraction = fraction.trim_end_matches('0');
    let scale = u32::try_from(fraction.len())
        .ok()
        .filter(|s| *s <= MAX_SCALE)?;
    let mantissa: i128 = format!("{whole}{fraction}").parse().ok()?;
    Some(Num::Dec(if negative { -mantissa } else { mantissa }, scale))
}

fn rescale(mantissa: i128, from: u32, to: u32) -> Option<i128> {
    mantissa.checked_mul(10_i128.checked_pow(to - from)?)
}

impl Num {
    fn of(value: &CellValue) -> Option<Self> {
        match value {
            CellValue::Money(amount) => Some(Self::Money(*amount)),
            CellValue::Decimal(text) => parse_decimal(text),
            _ => None,
        }
    }

    fn neg(self) -> Option<Self> {
        match self {
            Self::Money(a) => a.checked_neg().map(Self::Money),
            Self::Dec(m, s) => m.checked_neg().map(|m| Self::Dec(m, s)),
        }
    }

    fn add(self, other: Self) -> Option<Self> {
        match (self, other) {
            (Self::Money(a), Self::Money(b)) => a.checked_add(b).map(Self::Money),
            (Self::Dec(a, sa), Self::Dec(b, sb)) => {
                let scale = sa.max(sb);
                let sum = rescale(a, sa, scale)?.checked_add(rescale(b, sb, scale)?)?;
                Some(Self::Dec(sum, scale))
            }
            _ => None,
        }
    }

    fn value(self) -> CellValue {
        match self {
            Self::Money(amount) => CellValue::Money(amount),
            Self::Dec(mantissa, scale) => {
                let digits = mantissa.unsigned_abs().to_string();
                let scale = scale as usize;
                let padded = format!("{digits:0>width$}", width = scale + 1);
                let (whole, fraction) = padded.split_at(padded.len() - scale);
                let fraction = fraction.trim_end_matches('0');
                let sign = if mantissa < 0 { "-" } else { "" };
                if fraction.is_empty() {
                    CellValue::Decimal(format!("{sign}{whole}"))
                } else {
                    CellValue::Decimal(format!("{sign}{whole}.{fraction}"))
                }
            }
        }
    }
}

/// Which of two values of one column is larger; `None` when they are not two
/// amounts, two quantities or two dates, or cannot be compared exactly.
pub(crate) fn order_values(a: &CellValue, b: &CellValue) -> Option<std::cmp::Ordering> {
    if let (CellValue::DateTime(a), CellValue::DateTime(b)) = (a, b) {
        return Some(a.cmp(b));
    }
    match (Num::of(a)?, Num::of(b)?) {
        (Num::Money(a), Num::Money(b)) => Some(a.cmp(&b)),
        (Num::Dec(a, sa), Num::Dec(b, sb)) => {
            let scale = sa.max(sb);
            Some(rescale(a, sa, scale)?.cmp(&rescale(b, sb, scale)?))
        }
        _ => None,
    }
}

/// Sum of ±terms over the records of one key on one side (also a summed
/// column of a "Gom nhóm" step, CR-027).
pub(crate) fn side_value(
    records: &[&TableRecord],
    terms: &[Term],
    columns: &[ColumnSpec],
    aggregation: Aggregation,
    blank_as: BlankAs,
) -> CellValue {
    if aggregation == Aggregation::None && records.len() > 1 {
        return CellValue::Invalid("KEY_DUPLICATE");
    }
    let mut total: Option<Num> = None;
    for term in terms {
        let cells: Vec<&CellValue> = records
            .iter()
            .map(|r| {
                r.cells
                    .get(&term.column)
                    .map_or(&CellValue::Missing, |c| &c.value)
            })
            .collect();
        for cell in cells {
            let num = match (cell, blank_as) {
                (CellValue::Invalid(code), _) => return CellValue::Invalid(code),
                (CellValue::Missing, BlankAs::Unknown) => return CellValue::Missing,
                (CellValue::Missing, BlankAs::Zero) => continue,
                (value, _) => match Num::of(value) {
                    Some(num) => num,
                    None => return CellValue::Invalid("NOT_A_NUMBER"),
                },
            };
            let signed = if term.negate { num.neg() } else { Some(num) };
            let Some(next) = signed.and_then(|n| total.map_or(Some(n), |t| t.add(n))) else {
                return CellValue::Invalid("SUM_OVERFLOW");
            };
            total = Some(next);
        }
    }
    // All terms blank and counted as zero: the type follows the column.
    total.map_or_else(
        || {
            let money = terms.iter().any(|t| {
                columns
                    .iter()
                    .any(|c| c.key == t.column && c.data_type == ColumnType::Money)
            });
            if money {
                CellValue::Money(0)
            } else {
                CellValue::Decimal("0".to_string())
            }
        },
        Num::value,
    )
}

/// CR-034: the sum of two totals of the same kind. A blank stays unknown and
/// an invalid value stays invalid; never counted as 0.
pub(crate) fn add_values(a: &CellValue, b: &CellValue) -> CellValue {
    match (a, b) {
        (CellValue::Invalid(code), _) | (_, CellValue::Invalid(code)) => CellValue::Invalid(code),
        (CellValue::Missing, _) | (_, CellValue::Missing) => CellValue::Missing,
        _ => match (Num::of(a), Num::of(b)) {
            (Some(x), Some(y)) => x
                .add(y)
                .map_or(CellValue::Invalid("SUM_OVERFLOW"), Num::value),
            _ => CellValue::Invalid("NOT_A_NUMBER"),
        },
    }
}

fn compare(id: &str, left: CellValue, right: CellValue) -> ComparisonResult {
    let difference = match (Num::of(&left), Num::of(&right)) {
        (Some(l), Some(r)) => r.neg().and_then(|r| l.add(r)).map(Num::value),
        _ => None,
    };
    let truth = match &difference {
        Some(diff) => Truth::from_bool(Num::of(diff).is_some_and(is_zero)),
        None => Truth::Unknown,
    };
    ComparisonResult {
        id: id.to_string(),
        left,
        right,
        difference,
        truth,
    }
}

fn is_zero(num: Num) -> bool {
    matches!(num, Num::Money(0) | Num::Dec(0, _))
}

/// The one value of a text column over the records of one key: lines that
/// disagree are invalid, a blank on any line is unknown.
fn text_side_value(records: &[&TableRecord], column: &str, aggregation: Aggregation) -> CellValue {
    if aggregation == Aggregation::None && records.len() > 1 {
        return CellValue::Invalid("KEY_DUPLICATE");
    }
    let mut found: Option<&CellValue> = None;
    for record in records {
        let value = record
            .cells
            .get(column)
            .map_or(&CellValue::Missing, |c| &c.value);
        match value {
            CellValue::Text(_) => {
                if found.is_some_and(|f| f != value) {
                    return CellValue::Invalid("TEXT_VALUES_DIFFER");
                }
                found = Some(value);
            }
            CellValue::Missing => return CellValue::Missing,
            CellValue::Invalid(code) => return CellValue::Invalid(code),
            _ => return CellValue::Invalid("NOT_TEXT"),
        }
    }
    found.cloned().unwrap_or(CellValue::Missing)
}

fn normalized_text(text: &str, options: TextMatch) -> String {
    let text = if options.trim { text.trim() } else { text };
    if options.ignore_case {
        text.to_uppercase()
    } else {
        text.to_string()
    }
}

fn compare_text(
    id: &str,
    left: CellValue,
    right: CellValue,
    options: TextMatch,
) -> ComparisonResult {
    let truth = match (&left, &right) {
        (CellValue::Text(l), CellValue::Text(r)) => {
            Truth::from_bool(normalized_text(l, options) == normalized_text(r, options))
        }
        _ => Truth::Unknown,
    };
    ComparisonResult {
        id: id.to_string(),
        left,
        right,
        difference: None,
        truth,
    }
}

/// A numeric or date-time key cell as normalized text; `None` when blank
/// or invalid.
fn typed_key(value: &CellValue) -> Option<String> {
    match value {
        CellValue::DateTime(at) => Some(at.format("%Y-%m-%d %H:%M:%S").to_string()),
        value => match Num::of(value)?.value() {
            CellValue::Money(amount) => Some(amount.to_string()),
            CellValue::Decimal(text) => Some(text),
            _ => None,
        },
    }
}

fn key_of(
    record: &TableRecord,
    pairs: &[KeyPair],
    left: bool,
    columns: &[ColumnSpec],
) -> Option<Vec<String>> {
    pairs
        .iter()
        .map(|pair| {
            let column = if left { &pair.left } else { &pair.right };
            let cell = record.cells.get(column)?;
            let text_key = columns
                .iter()
                .find(|c| &c.key == column)
                .is_none_or(|c| matches!(c.data_type, ColumnType::Text | ColumnType::Code));
            if !text_key {
                return typed_key(&cell.value);
            }
            let raw = cell.raw.as_deref()?;
            let mut value = if pair.trim {
                raw.trim().to_string()
            } else {
                raw.to_string()
            };
            if pair.ignore_case {
                value = value.to_uppercase();
            }
            (!value.trim().is_empty()).then_some(value)
        })
        .collect()
}

type Grouped<'a> = (
    Vec<Vec<String>>,
    BTreeMap<Vec<String>, Vec<&'a TableRecord>>,
    Vec<SourceRow>,
);

fn group<'a>(side: Side<'a>, pairs: &[KeyPair], left: bool) -> Grouped<'a> {
    let mut order = Vec::new();
    let mut members: BTreeMap<Vec<String>, Vec<&TableRecord>> = BTreeMap::new();
    let mut keyless = Vec::new();
    for record in side.records {
        match key_of(record, pairs, left, side.columns) {
            Some(key) => {
                if !members.contains_key(&key) {
                    order.push(key.clone());
                }
                members.entry(key).or_default().push(record);
            }
            None => keyless.extend(record.source_rows()),
        }
    }
    (order, members, keyless)
}

/// Builds the reconciliation table.
///
/// # Errors
///
/// The set is invalid or does not fit the columns of either table.
pub fn reconcile(
    set: &ReconcileSet,
    left: Side<'_>,
    right: Side<'_>,
) -> Result<ReconcileTable, Vec<ProfileError>> {
    set.validate()?;
    set.check_columns(left.columns, right.columns)?;
    let (left_order, left_groups, keyless_left) = group(left, &set.keys, true);
    let (right_order, right_groups, keyless_right) = group(right, &set.keys, false);
    let keys = left_order.into_iter().chain(
        right_order
            .into_iter()
            .filter(|key| !left_groups.contains_key(key)),
    );
    let empty: Vec<&TableRecord> = Vec::new();
    let rows = keys
        .map(|key| {
            let lefts = left_groups.get(&key).unwrap_or(&empty);
            let rights = right_groups.get(&key).unwrap_or(&empty);
            let presence = match (lefts.is_empty(), rights.is_empty()) {
                (false, false) => Presence::Both,
                (false, true) => Presence::LeftOnly,
                _ => Presence::RightOnly,
            };
            let value =
                |records: &[&TableRecord], terms: &[Term], side: Side<'_>, agg, blank_as| {
                    if records.is_empty() {
                        CellValue::Missing
                    } else {
                        side_value(records, terms, side.columns, agg, blank_as)
                    }
                };
            let comparisons: Vec<ComparisonResult> = set
                .comparisons
                .iter()
                .map(|c| {
                    if let Some(options) = c.text {
                        let text = |records: &[&TableRecord], terms: &[Term], agg| {
                            if records.is_empty() {
                                CellValue::Missing
                            } else {
                                text_side_value(records, &terms[0].column, agg)
                            }
                        };
                        return compare_text(
                            &c.id,
                            text(lefts, &c.left, set.left_aggregation),
                            text(rights, &c.right, set.right_aggregation),
                            options,
                        );
                    }
                    compare(
                        &c.id,
                        value(lefts, &c.left, left, set.left_aggregation, c.blank_as),
                        value(rights, &c.right, right, set.right_aggregation, c.blank_as),
                    )
                })
                .collect();
            let truths: Vec<Truth> = comparisons.iter().map(|c| c.truth).collect();
            let left_duplicate = set.left_aggregation == Aggregation::None && lefts.len() > 1;
            let right_duplicate = set.right_aggregation == Aggregation::None && rights.len() > 1;
            // A duplicate key is never collapsed into a match.
            let complete = presence == Presence::Both && !left_duplicate && !right_duplicate;
            let outcome = if complete {
                Outcome::classify(&truths)
            } else {
                Outcome::InsufficientData
            };
            ReconcileRow {
                groups: group_results(set, &comparisons, complete),
                key,
                presence,
                left_rows: rows_of(lefts.iter().copied()),
                right_rows: rows_of(rights.iter().copied()),
                left_duplicate,
                right_duplicate,
                comparisons,
                outcome,
                other_side_unread: false,
            }
        })
        .collect();
    Ok(ReconcileTable {
        groups: set.groups.clone(),
        labels: set
            .comparisons
            .iter()
            .filter(|c| c.display() != c.id)
            .map(|c| (c.id.clone(), c.display().to_string()))
            .collect(),
        rows,
        keyless_left,
        keyless_right,
    })
}

// --- The reconciliation table as a check input (Q-3, WF-075) ---------------

fn spec(key: String, label: String, data_type: ColumnType) -> ColumnSpec {
    ColumnSpec {
        key,
        label: Some(label),
        letter: None,
        data_type,
        required: false,
    }
}

fn key_column(set: &ReconcileSet, index: usize) -> String {
    if set.keys.len() == 1 {
        "key".to_string()
    } else {
        format!("key_{}", index + 1)
    }
}

impl ReconcileSet {
    /// The columns a check reads on this set's reconciliation table: the key
    /// columns, `presence`, `outcome`, and per comparison `{id}_left`,
    /// `{id}_right`, `{id}_diff` (money or quantity, as the left columns;
    /// a text comparison has text sides and no `{id}_diff`)
    /// and `{id}_result` (`TRUE` / `FALSE` / `UNKNOWN`). Read-only (Q-3).
    #[must_use]
    pub fn table_columns(&self, left: &[ColumnSpec]) -> Vec<ColumnSpec> {
        let mut columns: Vec<ColumnSpec> = self
            .keys
            .iter()
            .enumerate()
            .map(|(index, pair)| {
                let label = if self.keys.len() == 1 {
                    "Mã".to_string()
                } else {
                    format!("Mã ({})", pair.left)
                };
                spec(key_column(self, index), label, ColumnType::Code)
            })
            .collect();
        columns.push(spec("presence".into(), "Có ở".into(), ColumnType::Code));
        columns.push(spec("outcome".into(), "Kết quả".into(), ColumnType::Code));
        for group in &self.groups {
            columns.push(spec(
                group_column(group),
                format!("Kết quả · {}", group.name.trim()),
                ColumnType::Code,
            ));
        }
        for comparison in &self.comparisons {
            let quantity = comparison.left.iter().any(|term| {
                left.iter()
                    .any(|c| c.key == term.column && c.data_type == ColumnType::Quantity)
            });
            let amount = if comparison.text.is_some() {
                ColumnType::Text
            } else if quantity {
                ColumnType::Quantity
            } else {
                ColumnType::Money
            };
            let id = &comparison.id;
            let name = comparison.display();
            columns.push(spec(format!("{id}_left"), format!("{name} · trái"), amount));
            columns.push(spec(
                format!("{id}_right"),
                format!("{name} · phải"),
                amount,
            ));
            // A text comparison has no difference column.
            if comparison.text.is_none() {
                columns.push(spec(
                    format!("{id}_diff"),
                    format!("{name} · chênh lệch"),
                    amount,
                ));
            }
            columns.push(spec(
                format!("{id}_result"),
                format!("{name} · kết quả"),
                ColumnType::Code,
            ));
        }
        columns
    }
}

/// CR-029: each group judged on its own comparisons; a key that is not on
/// both sides once has no group result either.
fn group_results(
    set: &ReconcileSet,
    comparisons: &[ComparisonResult],
    complete: bool,
) -> Vec<GroupResult> {
    set.groups
        .iter()
        .map(|g| GroupResult {
            id: g.id.clone(),
            outcome: if complete {
                let truths: Vec<Truth> = g
                    .comparisons
                    .iter()
                    .filter_map(|id| comparisons.iter().find(|c| &c.id == id))
                    .map(|c| c.truth)
                    .collect();
                Outcome::classify(&truths)
            } else {
                Outcome::InsufficientData
            },
        })
        .collect()
}

/// CR-029: the table column of a group's result.
#[must_use]
pub fn group_column(group: &ComparisonGroup) -> String {
    format!("{}_outcome", group.id)
}

const fn outcome_code(outcome: Outcome) -> &'static str {
    match outcome {
        Outcome::FullMatch => "FULL_MATCH",
        Outcome::PartialMatch => "PARTIAL_MATCH",
        Outcome::NoMatch => "NO_MATCH",
        Outcome::InsufficientData => "INSUFFICIENT_DATA",
    }
}

fn code_cell(text: &str) -> TableCell {
    TableCell {
        raw: None,
        value: CellValue::Text(text.to_string()),
        column: String::new(),
        row: None,
    }
}

fn value_cell(value: CellValue) -> TableCell {
    TableCell {
        raw: None,
        value,
        column: String::new(),
        row: None,
    }
}

const fn truth_code(truth: Truth) -> &'static str {
    match truth {
        Truth::True => "TRUE",
        Truth::False => "FALSE",
        Truth::Unknown => "UNKNOWN",
    }
}

impl ReconcileTable {
    /// How many keys could not be compared: on both sides without the values
    /// it takes, or on one side while files of the other were not read. A key
    /// known to be on one side only is not in doubt: what to say of it is up
    /// to the set and the checks.
    #[must_use]
    pub fn undecided_keys(&self) -> usize {
        let in_doubt = |row: &&ReconcileRow| {
            row.outcome == Outcome::InsufficientData
                && (row.presence == Presence::Both || row.other_side_unread)
        };
        self.rows.iter().filter(in_doubt).count()
    }

    /// Marks the keys that may be in files of the other side not read.
    pub fn mark_unread(&mut self, left: bool, right: bool) {
        for row in &mut self.rows {
            row.other_side_unread = match row.presence {
                Presence::Both => false,
                Presence::LeftOnly => right,
                Presence::RightOnly => left,
            };
        }
    }

    /// The table's rows as records of [`ReconcileSet::table_columns`]. A
    /// record's `row` is its 1-based position in the reconciliation table;
    /// the source rows stay in [`ReconcileRow::left_rows`] / `right_rows`.
    #[must_use]
    pub fn as_records(&self, set: &ReconcileSet) -> Vec<TableRecord> {
        self.rows
            .iter()
            .zip(1u32..)
            .map(|(row, position)| {
                let mut cells = BTreeMap::new();
                for (index, value) in row.key.iter().enumerate() {
                    cells.insert(key_column(set, index), code_cell(value));
                }
                let presence = match row.presence {
                    Presence::Both => "BOTH",
                    Presence::LeftOnly => "LEFT_ONLY",
                    Presence::RightOnly => "RIGHT_ONLY",
                };
                cells.insert("presence".into(), code_cell(presence));
                // What the files not read hold is unknown, not blank.
                let unread = |value: &CellValue, side: Presence| {
                    if row.other_side_unread && row.presence != side {
                        CellValue::Invalid("SOURCE_NOT_READ")
                    } else {
                        value.clone()
                    }
                };
                if row.other_side_unread {
                    let unknown = CellValue::Invalid("SOURCE_NOT_READ");
                    cells.insert("presence".into(), value_cell(unknown));
                }
                cells.insert("outcome".into(), code_cell(outcome_code(row.outcome)));
                for (result, group) in row.groups.iter().zip(&set.groups) {
                    cells.insert(group_column(group), code_cell(outcome_code(result.outcome)));
                }
                for (c, definition) in row.comparisons.iter().zip(&set.comparisons) {
                    let id = &c.id;
                    cells.insert(
                        format!("{id}_left"),
                        value_cell(unread(&c.left, Presence::LeftOnly)),
                    );
                    cells.insert(
                        format!("{id}_right"),
                        value_cell(unread(&c.right, Presence::RightOnly)),
                    );
                    if definition.text.is_none() {
                        let difference = match &c.difference {
                            Some(value) => value.clone(),
                            None => unread(&CellValue::Missing, Presence::Both),
                        };
                        cells.insert(format!("{id}_diff"), value_cell(difference));
                    }
                    cells.insert(format!("{id}_result"), code_cell(truth_code(c.truth)));
                }
                TableRecord {
                    row: position.into(),
                    cells,
                    group_rows: Vec::new(),
                    parts: Vec::new(),
                }
            })
            .collect()
    }
}
