//! WF-110 (CR-010 §4.1, §4.5, §5.4, §7): a criteria set written as a
//! decision table: a key column, condition columns (a column or a number
//! expression each), and rows taken by priority. The first row (lowest
//! priority number) whose key cell is true applies; the record passes when
//! every condition cell of that row is true.
//!
//! The table compiles into a `RULES` set of ordinary criteria, so the
//! engine, the three-valued logic and the stored results are those of every
//! other set. Per row (ids `{row}_khoa`, `{row}_{column}`):
//! `key AND NOT(keys of earlier rows) AND NOT(all cells)`. A key cell that
//! is unknown makes the later rows unknown, hence "not enough data". A blank
//! key cell matches nothing (`on_missing = FALSE`), unless its test is about
//! emptiness.

use std::collections::{BTreeMap, HashSet};

use import_engine::profile::ProfileError;
use import_engine::source_schema::ColumnSpec;
use serde::{Deserialize, Serialize};

use super::{
    Combination, CriteriaSet, Criterion, Expr, Grain, MAX_NAME_CHARS, OnMissing, Outcome,
    Quantifier, RecordResult, Rule, Test, Truth, UNMATCHED_RULE, Unmatched, check_message, problem,
    valid_id,
};
use crate::compare::Operand;
use crate::finding::Severity;
use crate::operators::CompareOp;

pub const MAX_TABLE_COLUMNS: usize = 10;
pub const MAX_TABLE_ROWS: usize = 50;
pub const MAX_PRIORITY: u16 = 999;
/// Row and column ids, so that `{row}_{column}` stays a valid criterion id.
const MAX_PART_CHARS: usize = 9;
/// Suffix of a row's key criterion; no column may use it.
const KEY: &str = "khoa";

/// One condition column.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct TableColumn {
    /// `debt`, `c1`… (`a-z`, `0-9`, `_`, up to 9).
    pub id: String,
    /// The column read; empty when `expr` is set.
    #[serde(default)]
    pub column: String,
    /// A number expression instead of a column (its cells compare it).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub expr: Option<Operand>,
    /// What a blank cell means; `None` = the test's default (CR-010 §5.3).
    #[serde(default)]
    pub on_missing: Option<OnMissing>,
    /// `GROUP` grain, line column: any line / every line.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub quantifier: Option<Quantifier>,
}

/// One row.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct TableRow {
    /// `dt`, `r1`… (`a-z`, `0-9`, `_`, up to 9); the rule id.
    pub id: String,
    /// 1–999, unique; the lowest number is looked at first.
    pub priority: u16,
    pub name: String,
    /// Test on the key column choosing the row.
    pub key: Test,
    /// Test per condition column id; a column left out is not checked.
    #[serde(default)]
    pub cells: BTreeMap<String, Test>,
    /// Finding text when the row fails; neutral wording only.
    pub message: String,
    pub severity: Severity,
}

fn key_id(row: &TableRow) -> String {
    format!("{}_{KEY}", row.id)
}

fn sorted(rows: &[TableRow]) -> Vec<&TableRow> {
    let mut rows: Vec<&TableRow> = rows.iter().collect();
    rows.sort_by_key(|r| r.priority);
    rows
}

impl CriteriaSet {
    /// Checks the table's own shape; the compiled criteria are checked by
    /// the caller like any declared criterion.
    #[allow(clippy::too_many_lines)] // one flat list of shape checks
    pub(super) fn validate_table(
        &self,
        key_column: &str,
        columns: &[TableColumn],
        rows: &[TableRow],
        errors: &mut Vec<ProfileError>,
    ) {
        let err = |code: &'static str, message: String| problem(code, message);
        if self.severity.contains_key(&Outcome::FullMatch)
            || self.severity.contains_key(&Outcome::NoMatch)
        {
            errors.push(err(
                "DECISION_TABLE_SEVERITY_UNEXPECTED",
                "Bảng: mức độ khi không đạt đặt ở từng dòng; chỉ chọn thêm mức độ khi không đủ dữ liệu.".into(),
            ));
        }
        if key_column.trim().is_empty() {
            errors.push(err(
                "DECISION_TABLE_KEY_MISSING",
                "Bảng: chọn cột chính.".into(),
            ));
        }
        if columns.is_empty() || columns.len() > MAX_TABLE_COLUMNS {
            errors.push(err(
                "DECISION_TABLE_COLUMNS_INVALID",
                format!("Bảng: cần 1–{MAX_TABLE_COLUMNS} cột điều kiện."),
            ));
        }
        let part = |id: &str| valid_id(id) && id.len() <= MAX_PART_CHARS;
        let mut column_ids = HashSet::new();
        for column in columns {
            if !part(&column.id) || column.id == KEY {
                errors.push(err(
                    "DECISION_TABLE_COLUMN_ID_INVALID",
                    format!(
                        "Bảng: mã cột “{}” chỉ gồm a–z, 0–9 và _, bắt đầu bằng chữ, tối đa {MAX_PART_CHARS} ký tự, khác “{KEY}”.",
                        column.id
                    ),
                ));
            } else if !column_ids.insert(column.id.as_str()) {
                errors.push(err(
                    "DECISION_TABLE_COLUMN_ID_DUPLICATE",
                    format!("Bảng: mã cột “{}” bị trùng.", column.id),
                ));
            }
            if column.column.trim().is_empty() == column.expr.is_none() {
                errors.push(err(
                    "DECISION_TABLE_COLUMN_TARGET_INVALID",
                    format!(
                        "Bảng: cột điều kiện “{}” là một cột hoặc một biểu thức.",
                        column.id
                    ),
                ));
            }
            if matches!(self.grain, Grain::Row) && column.quantifier.is_some() {
                errors.push(err(
                    "CRITERION_QUANTIFIER_UNEXPECTED",
                    format!(
                        "Bảng: cột “{}”: “có dòng nào / mọi dòng” chỉ dùng khi xét theo nhóm.",
                        column.id
                    ),
                ));
            }
        }
        if rows.is_empty() || rows.len() > MAX_TABLE_ROWS {
            errors.push(err(
                "DECISION_TABLE_ROWS_INVALID",
                format!("Bảng: cần 1–{MAX_TABLE_ROWS} dòng."),
            ));
        }
        let mut row_ids = HashSet::new();
        let mut priorities = HashSet::new();
        for row in rows {
            if !part(&row.id) {
                errors.push(err(
                    "DECISION_TABLE_ROW_ID_INVALID",
                    format!(
                        "Bảng: mã dòng “{}” chỉ gồm a–z, 0–9 và _, bắt đầu bằng chữ, tối đa {MAX_PART_CHARS} ký tự.",
                        row.id
                    ),
                ));
            } else if !row_ids.insert(row.id.as_str()) || row.id == UNMATCHED_RULE {
                errors.push(err(
                    "DECISION_TABLE_ROW_ID_DUPLICATE",
                    format!("Bảng: mã dòng “{}” bị trùng.", row.id),
                ));
            }
            if row.priority == 0 || row.priority > MAX_PRIORITY {
                errors.push(err(
                    "DECISION_TABLE_PRIORITY_INVALID",
                    format!("Bảng: dòng “{}”: ưu tiên là số 1–{MAX_PRIORITY}.", row.name),
                ));
            } else if !priorities.insert(row.priority) {
                errors.push(err(
                    "DECISION_TABLE_PRIORITY_DUPLICATE",
                    format!(
                        "Bảng: ưu tiên {} bị trùng; mỗi dòng một số khác nhau.",
                        row.priority
                    ),
                ));
            }
            let name = row.name.trim();
            if name.is_empty() || name.chars().count() > MAX_NAME_CHARS {
                errors.push(err(
                    "DECISION_TABLE_ROW_NAME_INVALID",
                    format!("Bảng: dòng “{}”: tên cần 1–{MAX_NAME_CHARS} ký tự.", row.id),
                ));
            }
            check_message(
                &row.message,
                &format!("Bảng: dòng “{name}”: câu kết quả"),
                [
                    "DECISION_TABLE_MESSAGE_INVALID",
                    "DECISION_TABLE_MESSAGE_NOT_NEUTRAL",
                ],
                errors,
            );
            for (id, test) in &row.cells {
                match columns.iter().find(|c| &c.id == id) {
                    None => errors.push(err(
                        "DECISION_TABLE_CELL_UNKNOWN",
                        format!("Bảng: dòng “{name}”: cột “{id}” không có trong bảng."),
                    )),
                    // An expression column is compared, so its cells are comparisons.
                    Some(c)
                        if c.expr.is_some()
                            && !matches!(test, Test::Compare { left: None, .. }) =>
                    {
                        errors.push(err(
                            "DECISION_TABLE_CELL_INVALID",
                            format!(
                                "Bảng: dòng “{name}”: cột biểu thức “{id}” chỉ dùng phép so sánh."
                            ),
                        ));
                    }
                    Some(_) => {}
                }
            }
        }
    }

    /// The `RULES` set a decision table evaluates as. `columns` say which
    /// columns are whole-group values (`GROUP` grain).
    pub(super) fn compile_table(
        &self,
        key_column: &str,
        table_columns: &[TableColumn],
        rows: &[TableRow],
        unmatched: Unmatched,
        columns: &[ColumnSpec],
    ) -> Self {
        // In GROUP grain the key is read once per group: a whole-group column
        // as it is, a group-key column through any of its (equal) lines.
        let key_quantifier = match &self.grain {
            Grain::Group { .. }
                if !columns.iter().any(|c| c.key == key_column && c.group_value) =>
            {
                Some(Quantifier::AnyLine)
            }
            _ => None,
        };
        let leaf = |id: String| Expr::Criterion { id };
        let mut criteria = Vec::new();
        let mut rules = Vec::new();
        let mut earlier = Vec::new();
        for row in sorted(rows) {
            criteria.push(Criterion {
                id: key_id(row),
                column: key_column.to_string(),
                group: None,
                test: row.key.clone(),
                quantifier: key_quantifier,
                on_missing: OnMissing::False,
                label: None,
                section: None,
            });
            let mut cells = Vec::new();
            for column in table_columns {
                let Some(test) = row.cells.get(&column.id) else {
                    continue;
                };
                let mut test = test.clone();
                if let (Some(expr), Test::Compare { left, .. }) = (&column.expr, &mut test) {
                    *left = Some(expr.clone());
                }
                let id = format!("{}_{}", row.id, column.id);
                let on_missing = column.on_missing.unwrap_or_else(|| blank_default(&test));
                criteria.push(Criterion {
                    id: id.clone(),
                    column: column.column.clone(),
                    group: None,
                    test,
                    quantifier: column.quantifier,
                    on_missing,
                    label: None,
                    section: None,
                });
                cells.push(leaf(id));
            }
            // A row without conditions only classifies: it never fails, so no rule.
            if cells.is_empty() {
                earlier.push(key_id(row));
                continue;
            }
            let mut items = vec![leaf(key_id(row))];
            items.extend(earlier.iter().map(|id: &String| Expr::Not {
                item: Box::new(leaf(id.clone())),
            }));
            items.push(Expr::Not {
                item: Box::new(Expr::And { items: cells }),
            });
            rules.push(Rule {
                id: row.id.clone(),
                name: row.name.trim().to_string(),
                expr: Expr::And { items },
                message: row.message.trim().to_string(),
                severity: row.severity,
            });
            earlier.push(key_id(row));
        }
        if unmatched.report {
            rules.push(Rule {
                id: UNMATCHED_RULE.to_string(),
                name: "Chưa xác định loại".to_string(),
                expr: Expr::Not {
                    item: Box::new(Expr::Or {
                        items: earlier.into_iter().map(leaf).collect(),
                    }),
                },
                message: "Chưa xác định loại: không khớp dòng nào của bảng — cần kiểm tra"
                    .to_string(),
                severity: unmatched.severity,
            });
        }
        Self {
            criteria,
            combination: Combination::Rules { rules },
            ..self.clone()
        }
    }

    /// WF-110: the row a record was taken by (its key true, earlier keys
    /// false); `None` for a set that is not a table, or no row.
    #[must_use]
    pub fn applied_row(&self, result: &RecordResult) -> Option<&TableRow> {
        let Combination::DecisionTable { rows, .. } = &self.combination else {
            return None;
        };
        let truth = |id: &str| {
            result
                .criteria
                .iter()
                .find(|(c, _)| c == id)
                .map(|(_, t)| *t)
        };
        for row in sorted(rows) {
            match truth(&key_id(row)) {
                Some(Truth::True) => return Some(row),
                Some(Truth::False) => {}
                _ => return None,
            }
        }
        None
    }

    /// CR-010 §5.4: rows a higher-priority row surely covers (never used).
    /// Only sure cases are reported; saving is still allowed.
    #[must_use]
    pub fn warnings(&self) -> Vec<ProfileError> {
        let Combination::DecisionTable { rows, .. } = &self.combination else {
            return Vec::new();
        };
        let rows = sorted(rows);
        let mut out = Vec::new();
        for (i, row) in rows.iter().enumerate() {
            if let Some(cover) = rows[..i].iter().find(|r| covers(&r.key, &row.key)) {
                out.push(problem(
                    "DECISION_TABLE_ROW_SHADOWED",
                    format!(
                        "Dòng “{}” không bao giờ được dùng: dòng “{}” (ưu tiên {}) luôn khớp trước.",
                        row.name, cover.name, cover.priority
                    ),
                ));
            }
        }
        out
    }

    /// CR-010 §7: a WF-105 prefix table as the decision table it means, with
    /// the same results. `None` for any other set.
    #[must_use]
    pub fn prefix_as_table(&self, columns: &[ColumnSpec]) -> Option<Self> {
        let Combination::PrefixTable {
            staff_column,
            rows,
            unmatched,
        } = &self.combination
        else {
            return None;
        };
        let compiled = self.compiled(columns);
        let messages = compiled.rules();
        let mut keys: Vec<&str> = Vec::new();
        for row in rows {
            for key in [row.non_zero.as_str(), row.zero.as_str()] {
                if !keys.contains(&key) {
                    keys.push(key);
                }
            }
        }
        let id_of =
            |key: &str| format!("c{}", keys.iter().position(|k| *k == key).unwrap_or(0) + 1);
        let table_columns = keys
            .iter()
            .map(|key| TableColumn {
                id: id_of(key),
                column: (*key).to_string(),
                expr: None,
                on_missing: None,
                quantifier: None,
            })
            .collect();
        let table_rows = rows
            .iter()
            .enumerate()
            .map(|(i, row)| {
                let prefix = row.prefix.trim().to_string();
                let zero = Test::Compare {
                    cmp: CompareOp::Eq,
                    left: None,
                    right: Operand::Const { value: "0".into() },
                    high: None,
                };
                TableRow {
                    id: format!("m{}", i + 1),
                    priority: u16::try_from((i + 1) * 10).unwrap_or(MAX_PRIORITY),
                    name: format!("Mẫu {prefix}"),
                    key: Test::StartsWith {
                        values: vec![prefix],
                        case_sensitive: false,
                    },
                    // HAS_VALUE: a blank "≠ 0" cell fails (WF-105 #2).
                    cells: BTreeMap::from([
                        (id_of(&row.non_zero), Test::HasValue),
                        (id_of(&row.zero), zero),
                    ]),
                    message: messages
                        .get(i)
                        .map(|r| r.message.clone())
                        .unwrap_or_default(),
                    severity: row.severity,
                }
            })
            .collect();
        Some(Self {
            criteria: Vec::new(),
            combination: Combination::DecisionTable {
                key_column: staff_column.clone(),
                columns: table_columns,
                rows: table_rows,
                unmatched: *unmatched,
            },
            ..self.clone()
        })
    }
}

/// CR-010 §5.3 (WF-105 #2): a blank "≠ 0" cell fails; any other blank is
/// unknown (emptiness tests decide blanks themselves).
fn blank_default(test: &Test) -> OnMissing {
    let zero = crate::compare::Exact::parse("0");
    match test {
        Test::Compare {
            cmp: CompareOp::Ne,
            left: None,
            right: Operand::Const { value },
            high: None,
        } if crate::compare::Exact::parse(value) == zero => OnMissing::False,
        _ => OnMissing::Unknown,
    }
}

/// Whether every value `b` takes also makes `a` true (text tests, sure cases).
fn covers(a: &Test, b: &Test) -> bool {
    use crate::operators::TextOp::{Contains, EndsWith, StartsWith, TextEq};
    if matches!(a, Test::Matches { values, .. } if values.iter().any(|v| v.chars().all(|c| c == '*')))
    {
        return !matches!(b, Test::IsEmpty);
    }
    let (Some((a_op, a_values, a_case)), Some((b_op, b_values, b_case))) =
        (a.text_match(), b.text_match())
    else {
        return false;
    };
    // A case-sensitive `a` is not sure to cover a case-insensitive `b`.
    if a_case && !b_case {
        return false;
    }
    let fold = |v: &str| {
        let v = v.split_whitespace().collect::<Vec<_>>().join(" ");
        if a_case { v } else { v.to_lowercase() }
    };
    b_values.iter().all(|b| {
        let b = fold(b);
        a_values.iter().any(|a| {
            let a = fold(a);
            match (a_op, b_op) {
                (StartsWith, StartsWith | TextEq) => b.starts_with(&a),
                (EndsWith, EndsWith | TextEq) => b.ends_with(&a),
                (Contains, StartsWith | EndsWith | Contains | TextEq) => b.contains(&a),
                (TextEq, TextEq) => a == b,
                _ => false,
            }
        })
    })
}
