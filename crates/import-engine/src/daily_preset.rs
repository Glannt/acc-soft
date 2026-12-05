//! The `KIOTVIET_DAILY_REPORT` preset (CR-002 Q-2, ADR-012 §1, WF-072): the
//! `KiotViet` end-of-day report read into the generic table.
//!
//! The proven end-of-day parser decides which rows are records: one per
//! code in `Mã chứng từ`, wrapped lines merged into the row above. Every cell
//! is then read again from the sheet with the strict typing of the generic
//! table, so it keeps its raw text, its column and — for a wrapped value —
//! its own row. A cell that does not fit its type is invalid, never empty.

use std::collections::BTreeMap;

use calamine::{Data, Range};

use crate::cell;
use crate::daily_summary::{is_document_detail, parse_range_with};
use crate::error::ImportError;
use crate::profile::{DailyField, DailyLayout};
use crate::source_schema::ColumnType;
use crate::source_table::{CellValue, TableCell, TableRecord, typed_value};
use crate::validation::excel_column;

const AMOUNTS: [(&str, DailyField); 9] = [
    ("gross_amount", DailyField::Gross),
    ("discount_amount", DailyField::Discount),
    ("net_revenue_amount", DailyField::NetRevenue),
    ("other_income_amount", DailyField::OtherIncome),
    ("vat_amount", DailyField::Vat),
    ("rounding_amount", DailyField::Rounding),
    ("return_fee_amount", DailyField::ReturnFee),
    ("paid_amount", DailyField::Paid),
    ("debt_amount", DailyField::Debt),
];

fn present(data: Option<&Data>) -> Option<&Data> {
    data.filter(|data| match data {
        Data::Empty => false,
        Data::String(text) => !text.trim().is_empty(),
        _ => true,
    })
}

fn read_cell(range: &Range<Data>, row: u32, col: Option<u32>, data_type: ColumnType) -> TableCell {
    let data = col
        .and_then(|c| range.get_value((row, c)))
        .unwrap_or(&Data::Empty);
    TableCell {
        raw: cell::string(data),
        value: typed_value(data, data_type),
        column: col.map(excel_column).unwrap_or_default(),
        row: None,
    }
}

fn missing(col: Option<u32>) -> TableCell {
    TableCell {
        raw: None,
        value: CellValue::Missing,
        column: col.map(excel_column).unwrap_or_default(),
        row: None,
    }
}

fn derived(text: String, code: &TableCell) -> TableCell {
    TableCell {
        raw: code.raw.clone(),
        value: CellValue::Text(text),
        column: code.column.clone(),
        row: None,
    }
}

/// Header row (1-based) and records, in sheet order.
///
/// # Errors
///
/// A message without cell values when the sheet is not an end-of-day report.
pub fn read_records(
    range: &Range<Data>,
    sheet: &str,
) -> Result<(Option<u32>, Vec<TableRecord>), String> {
    let layout = DailyLayout::builtin();
    let parsed = parse_range_with(range, sheet, &layout).map_err(|error| match error {
        ImportError::Missing(what) => {
            format!("Tệp không giống “Báo cáo cuối ngày KiotViet”: thiếu “{what}”.")
        }
        _ => "Tệp không giống “Báo cáo cuối ngày KiotViet”.".to_string(),
    })?;
    let code_col = layout.code_column;
    let end_row = range.end().map_or(0, |(row, _)| row);
    let header_row = range.start().and_then(|(start, _)| {
        (start..=end_row)
            .find(|&row| {
                range
                    .get_value((row, code_col))
                    .and_then(cell::string)
                    .as_deref()
                    == Some(layout.header_label.as_str())
            })
            .map(|row| row + 1)
    });
    let has_code = |row: u32| present(range.get_value((row, code_col))).is_some();

    let mut records = Vec::with_capacity(parsed.len());
    for parsed_row in parsed {
        let Ok(row) = u32::try_from(parsed_row.source_row - 1) else {
            continue;
        };
        // The record's own row, then the wrapped lines below it.
        let lines: Vec<u32> = std::iter::once(row)
            .chain(((row + 1)..=end_row).take_while(|&r| !has_code(r)))
            .collect();
        let code = read_cell(range, row, Some(code_col), ColumnType::Code);
        let detail = code.raw.as_deref().is_some_and(is_document_detail);
        let mut cells = BTreeMap::new();

        cells.insert(
            "record_type".to_string(),
            derived(parsed_row.record_type.as_str().to_string(), &code),
        );
        cells.insert(
            "payment_method".to_string(),
            derived(parsed_row.payment_method.as_str().to_string(), &code),
        );
        let mut count = derived(String::new(), &code);
        count.value = parsed_row
            .document_count
            .map_or(CellValue::Missing, |n| CellValue::Decimal(n.to_string()));
        cells.insert("document_count".to_string(), count);

        let quantity_col = if detail {
            layout.column(DailyField::QuantityDetail)
        } else {
            layout
                .columns(DailyField::QuantityAggregate)
                .iter()
                .copied()
                .find(|&col| present(range.get_value((row, col))).is_some())
        };
        cells.insert(
            "quantity".to_string(),
            read_cell(range, row, quantity_col, ColumnType::Quantity),
        );
        for (key, field) in AMOUNTS {
            let col = layout.column(field);
            let line = col
                .and_then(|c| {
                    lines
                        .iter()
                        .copied()
                        .find(|&r| present(range.get_value((r, c))).is_some())
                })
                .unwrap_or(row);
            let mut cell = read_cell(range, line, col, ColumnType::Money);
            cell.row = (line != row).then_some(line + 1);
            cells.insert(key.to_string(), cell);
        }
        for (key, field, data_type) in [
            ("customer_name", DailyField::Customer, ColumnType::Text),
            ("staff_name", DailyField::Staff, ColumnType::Text),
            (
                "document_time",
                DailyField::DocumentTime,
                ColumnType::DateTime,
            ),
        ] {
            let col = layout.column(field);
            // Only document rows carry these; subtotal rows reuse the columns.
            let cell = if detail {
                read_cell(range, row, col, data_type)
            } else {
                missing(col)
            };
            cells.insert(key.to_string(), cell);
        }
        cells.insert("document_code".to_string(), code);
        records.push(TableRecord {
            row: row + 1,
            cells,
        });
    }
    Ok((header_row, records))
}
