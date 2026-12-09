//! The order table of a file with a group column (CR-004 §4.3, D-2, P-3,
//! WF-089): one record per group (e.g. invoice code) with the group
//! columns, the group-value columns taken once, and the computed columns.
//! Each record keeps every source row of its group (`group_rows`). The line
//! table is not changed.
//!
//! Pure and deterministic. Money stays whole VND, quantities exact decimals.
//! A value that cannot be computed is `INVALID` with a stable code (unknown,
//! never guessed); a reconcile or check reading it gets "insufficient data".

use std::collections::BTreeMap;

use import_engine::profile::ProfileError;
use import_engine::source_schema::{
    ColumnSpec, Formula, LABEL_MANY, LABEL_NONE, SourceSchema, TableGrain,
};
use import_engine::source_table::{
    CellValue, SourceTable, TableCell, TableIssue, TableRecord, group_of,
};

use crate::reconcile_tables::{Aggregation, BlankAs, Term, side_value};

/// The value of a group-value column for a group: the first non-blank cell,
/// or `GROUP_VALUE_MISMATCH` when the lines disagree.
fn group_cell(lines: &[&TableRecord], key: &str, first_row: u32) -> TableCell {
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
            .map_or_else(|| computed(CellValue::Missing), |(c, _)| (*c).clone()),
        Some((first, _)) if present.iter().any(|(c, _)| c.value != first.value) => TableCell {
            raw: None,
            value: CellValue::Invalid("GROUP_VALUE_MISMATCH"),
            column: first.column.clone(),
            row: None,
        },
        Some((first, row)) => {
            let mut cell = (*first).clone();
            if cell.row.is_none() && *row != first_row {
                cell.row = Some(*row);
            }
            cell
        }
    }
}

/// A computed cell: no column of its own; its source is the group's rows.
fn computed(value: CellValue) -> TableCell {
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

/// The payment-method label (P-3) from group-value money cells.
fn payment_label(cells: &[(String, TableCell)]) -> CellValue {
    let mut paid = Vec::new();
    for (name, cell) in cells {
        match &cell.value {
            CellValue::Invalid(code) => return CellValue::Invalid(code),
            CellValue::Money(0) | CellValue::Missing => {}
            CellValue::Money(_) => paid.push(name),
            _ => return CellValue::Invalid("NOT_A_NUMBER"),
        }
    }
    match paid.as_slice() {
        [] => CellValue::Text(LABEL_NONE.to_string()),
        [one] => CellValue::Text((*one).clone()),
        _ => CellValue::Text(LABEL_MANY.to_string()),
    }
}

fn shown_name(column: &ColumnSpec) -> String {
    column
        .label
        .clone()
        .filter(|label| !label.trim().is_empty())
        .unwrap_or_else(|| column.key.clone())
}

/// The value of one computed column for one group.
fn formula_value(
    formula: &Formula,
    group_lines: &[&TableRecord],
    columns: &[ColumnSpec],
    first_row: u32,
) -> CellValue {
    match formula {
        Formula::GroupSum {
            column,
            terms,
            blank_as_zero,
        } => {
            let all: Vec<Term> = std::iter::once(Term {
                column: column.clone(),
                negate: false,
            })
            .chain(terms.iter().map(|t| Term {
                column: t.column.clone(),
                negate: t.negate,
            }))
            .collect();
            let blank_as = if *blank_as_zero {
                BlankAs::Zero
            } else {
                BlankAs::Unknown
            };
            side_value(group_lines, &all, columns, Aggregation::SumByKey, blank_as)
        }
        Formula::PaymentLabel {
            columns: chosen,
            labels,
        } => {
            let named: Vec<(String, TableCell)> = chosen
                .iter()
                .filter_map(|key| columns.iter().find(|s| &s.key == key))
                .map(|spec| {
                    (
                        labels
                            .get(&spec.key)
                            .map_or_else(|| shown_name(spec), |l| l.trim().to_string()),
                        group_cell(group_lines, &spec.key, first_row),
                    )
                })
                .collect();
            payment_label(&named)
        }
    }
}

/// Builds the order table from the line table `lines` read through `schema`
/// (assumed valid). `None` when the schema has no group column. Lines with an
/// empty group column are left out (already reported as `GROUP_KEY_MISSING`
/// in the line table's issues, which the order table carries too).
#[must_use]
pub fn order_table(schema: &SourceSchema, lines: &SourceTable) -> Option<SourceTable> {
    if schema.group_key.is_empty() {
        return None;
    }
    let columns = schema.effective_columns();
    let mut order: Vec<Vec<String>> = Vec::new();
    let mut members: BTreeMap<Vec<String>, Vec<&TableRecord>> = BTreeMap::new();
    for record in &lines.records {
        if let Some(group) = group_of(record, &schema.group_key) {
            if !members.contains_key(&group) {
                order.push(group.clone());
            }
            members.entry(group).or_default().push(record);
        }
    }
    let mut unknown: BTreeMap<&str, Vec<u32>> = BTreeMap::new();
    let records = order
        .iter()
        .map(|group| {
            let group_lines = &members[group];
            let first = group_lines[0];
            let mut cells = BTreeMap::new();
            for column in columns.iter().filter(|c| schema.group_key.contains(&c.key)) {
                if let Some(cell) = first.cells.get(&column.key) {
                    cells.insert(column.key.clone(), cell.clone());
                }
            }
            for column in columns.iter().filter(|c| c.group_value) {
                cells.insert(
                    column.key.clone(),
                    group_cell(group_lines, &column.key, first.row),
                );
            }
            for c in &schema.computed_columns {
                let value = formula_value(&c.formula, group_lines, &columns, first.row);
                if matches!(value, CellValue::Invalid(_) | CellValue::Missing) {
                    unknown.entry(c.key.as_str()).or_default().push(first.row);
                }
                cells.insert(c.key.clone(), computed(value));
            }
            TableRecord {
                row: first.row,
                cells,
                group_rows: group_lines.iter().map(|r| r.row).collect(),
            }
        })
        .collect();
    let mut issues = lines.issues.clone();
    for (key, rows) in unknown {
        issues.push(TableIssue {
            code: "COMPUTED_VALUE_UNKNOWN",
            blocking: false,
            column: Some(key.to_string()),
            message: format!(
                "Cột tính “{key}”: {} đơn chưa đủ dữ liệu để tính (ô trống, không hợp lệ hoặc giá trị của nhóm khác nhau).",
                rows.len()
            ),
            rows,
        });
    }
    Some(SourceTable {
        sheet: lines.sheet.clone(),
        header_row: lines.header_row,
        records,
        blank_rows: lines.blank_rows,
        filtered_rows: lines.filtered_rows,
        issues,
    })
}

/// The columns and records a step reads for `grain`.
///
/// # Errors
///
/// `TABLE_ORDER_UNAVAILABLE` when the order table is asked of a file
/// without a group column.
pub fn select(
    schema: &SourceSchema,
    lines: &SourceTable,
    grain: Option<TableGrain>,
) -> Result<(Vec<ColumnSpec>, SourceTable), ProfileError> {
    match grain.unwrap_or_default() {
        TableGrain::Line => Ok((schema.effective_columns(), lines.clone())),
        TableGrain::Order => order_table(schema, lines)
            .map(|table| (schema.order_columns(), table))
            .ok_or_else(|| {
                ProfileError::new(
                    "TABLE_ORDER_UNAVAILABLE",
                    format!(
                        "Tệp “{}” chưa có cột nhóm nên không có bảng theo đơn.",
                        schema.code
                    ),
                )
            }),
    }
}
