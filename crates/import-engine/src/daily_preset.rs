//! The `KIOTVIET_DAILY_REPORT` preset (CR-002 Q-2, ADR-012 §1, WF-072): the
//! `KiotViet` end-of-day report read into the generic table.
//!
//! The proven end-of-day parser decides which rows are records: one per
//! code in `Mã chứng từ`, wrapped lines merged into the row above. Every cell
//! is then read again from the sheet with the strict typing of the generic
//! table, so it keeps its raw text, its column and — for a wrapped value —
//! its own row. A cell that does not fit its type is invalid, never empty.
//!
//! WF-087 (CR-004, WF-FR-016): only document rows (`HD…`, `TH…`, `CHHD…`)
//! become records. Section totals and payment-group rows are returned apart
//! with their rows, and each document gets the payment group it sits under.

use std::collections::BTreeMap;

use calamine::{Data, Range};

use crate::cell;
use crate::daily_summary::{PaymentMethod, RecordType, is_document_detail, parse_range_with};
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

/// Why a report row is not a record.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Excluded {
    /// `Hóa đơn: N`, `Trả hàng: N`.
    SectionTotal,
    /// A payment-group total or heading (`TM`, `CK`, `Ví`, `Thẻ`, `Khác`, a bank).
    PaymentGroup,
    /// Any other non-document row.
    Other,
}

/// What the report gives: header row (1-based), document records in sheet
/// order, and the rows left out (1-based) with the reason.
pub struct DailyRecords {
    pub header_row: Option<u32>,
    pub records: Vec<TableRecord>,
    pub excluded: Vec<(Excluded, u32)>,
}

/// The label of a payment-group row, `None` when the row is not one.
fn group_label(record_type: RecordType, method: PaymentMethod, code: &str) -> Option<&'static str> {
    match (record_type, method) {
        (RecordType::PaymentMethod, PaymentMethod::Cash) => Some("TM"),
        (RecordType::PaymentMethod, PaymentMethod::Transfer) => Some("CK"),
        (RecordType::PaymentMethod, PaymentMethod::Wallet) => Some("Ví"),
        (RecordType::PaymentMethod, PaymentMethod::Card) => Some("Thẻ"),
        (RecordType::Other, _) if code.trim() == "Khác" => Some("Khác"),
        _ => None,
    }
}

/// Reads the report's document records.
///
/// # Errors
///
/// A message without cell values when the sheet is not an end-of-day report.
#[allow(clippy::too_many_lines)]
pub fn read_records(range: &Range<Data>, sheet: &str) -> Result<DailyRecords, String> {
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
    let mut excluded = Vec::new();
    // Heading row (0-based) and label of the group the next documents sit under.
    let mut group: Option<(u32, &'static str)> = None;
    for parsed_row in parsed {
        let Ok(row) = u32::try_from(parsed_row.source_row - 1) else {
            continue;
        };
        let code_text = parsed_row.document_code.as_deref().unwrap_or("");
        if !is_document_detail(code_text) {
            let label = group_label(parsed_row.record_type, parsed_row.payment_method, code_text);
            let reason = match (label, parsed_row.record_type) {
                (Some(_), _) | (None, RecordType::PaymentMethod) => Excluded::PaymentGroup,
                (None, RecordType::Invoice | RecordType::Return) => Excluded::SectionTotal,
                (None, _) => Excluded::Other,
            };
            // A section total or an unknown row ends the current group: never guess.
            group = label.map(|label| (row, label));
            excluded.push((reason, row + 1));
            continue;
        }
        // The record's own row, then the wrapped lines below it.
        let lines: Vec<u32> = std::iter::once(row)
            .chain(((row + 1)..=end_row).take_while(|&r| !has_code(r)))
            .collect();
        let code = read_cell(range, row, Some(code_col), ColumnType::Code);
        let mut cells = BTreeMap::new();

        cells.insert(
            "record_type".to_string(),
            derived(parsed_row.record_type.as_str().to_string(), &code),
        );
        let mut count = derived(String::new(), &code);
        count.value = parsed_row
            .document_count
            .map_or(CellValue::Missing, |n| CellValue::Decimal(n.to_string()));
        cells.insert("document_count".to_string(), count);

        cells.insert(
            "quantity".to_string(),
            read_cell(
                range,
                row,
                layout.column(DailyField::QuantityDetail),
                ColumnType::Quantity,
            ),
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
            cells.insert(
                key.to_string(),
                read_cell(range, row, layout.column(field), data_type),
            );
        }
        // The white heading row above the document (TM, CK or one of its banks,
        // Ví, Thẻ, Khác) gives its payment method; no heading: missing, never "ALL".
        let group_cell = match group {
            Some((heading, label)) => {
                let mut cell = read_cell(range, heading, Some(code_col), ColumnType::Text);
                cell.value = CellValue::Text(label.to_string());
                cell.row = Some(heading + 1);
                cell
            }
            None => missing(Some(code_col)),
        };
        let mut heading_row = group_cell.clone();
        heading_row.value = group.map_or(CellValue::Missing, |(heading, _)| {
            CellValue::Text((heading + 1).to_string())
        });
        cells.insert("payment_method".to_string(), group_cell.clone());
        cells.insert("payment_group_row".to_string(), heading_row);
        cells.insert("payment_group".to_string(), group_cell);
        cells.insert("document_code".to_string(), code);
        records.push(TableRecord {
            row: row + 1,
            group_rows: Vec::new(),
            cells,
        });
    }
    Ok(DailyRecords {
        header_row,
        records,
        excluded,
    })
}
