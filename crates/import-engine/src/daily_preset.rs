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
//!
//! CR-038: the report is recognised among the built-in layouts by its
//! header label (`Mã chứng từ`, `Mã giao dịch`). Section totals and
//! payment rows are returned as total records, each with its kind and
//! section, so the source can build total tables from them.

use std::collections::BTreeMap;

use calamine::{Data, Range};

use crate::cell;
use crate::daily_summary::{RecordType, branch, is_document_detail, parse_range_with, sale_day};
use crate::error::ImportError;
use crate::profile::{DailyField, DailyLayout};
use crate::source_schema::{ColumnType, SALE_DATE, Section, TotalKind};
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

/// A total row: its kind, its section (`None` before any section total) and
/// its cells (keys of [`crate::source_schema::DAILY_TOTAL_COLUMNS`]).
pub struct TotalRecord {
    pub kind: TotalKind,
    pub section: Option<Section>,
    pub record: TableRecord,
}

/// CR-046 §3.2: what tells an end-of-day report from others: its branch (blank
/// when not written) and its "Ngày bán".
#[must_use]
pub fn report_of(range: &Range<Data>) -> Option<Vec<String>> {
    DailyLayout::builtins().iter().find_map(|(_, layout)| {
        let (_, _, day) = sale_day(range, layout.code_column)?;
        let branch = branch(range, layout.code_column).unwrap_or_default();
        Some(vec![branch, day.date().to_string()])
    })
}

/// What the report gives: the layout that read it, header row (1-based),
/// document records and total records in sheet order, and the rows left out
/// (1-based) with the reason.
pub struct DailyRecords {
    pub layout: &'static str,
    pub header_row: Option<u32>,
    pub records: Vec<TableRecord>,
    pub totals: Vec<TotalRecord>,
    pub excluded: Vec<(Excluded, u32)>,
}

/// Reads the report's document records.
///
/// # Errors
///
/// A message without cell values when the sheet is not an end-of-day report.
#[allow(clippy::too_many_lines)]
pub fn read_records(
    range: &Range<Data>,
    sheet: &str,
    methods: &[String],
) -> Result<DailyRecords, String> {
    let mut failure = None;
    for (id, layout) in DailyLayout::builtins() {
        match parse_range_with(range, sheet, &layout) {
            Ok(parsed) => return Ok(read_with(range, &layout, id, parsed, methods)),
            // Not this layout's header row: try the next one.
            Err(ImportError::Missing("Mã chứng từ")) => {}
            Err(ImportError::Missing(what)) => {
                failure = Some(format!(
                    "Tệp không giống “Báo cáo cuối ngày KiotViet”: thiếu “{what}”."
                ));
                break;
            }
            Err(_) => {
                failure = Some("Tệp không giống “Báo cáo cuối ngày KiotViet”.".to_string());
                break;
            }
        }
    }
    Err(failure.unwrap_or_else(|| {
        "Tệp không giống “Báo cáo cuối ngày KiotViet”: không thấy ô tiêu đề “Mã chứng từ” hay “Mã giao dịch”."
            .to_string()
    }))
}

#[allow(clippy::too_many_lines)]
fn read_with(
    range: &Range<Data>,
    layout: &DailyLayout,
    layout_id: &'static str,
    parsed: Vec<crate::daily_summary::DailySummaryRow>,
    methods: &[String],
) -> DailyRecords {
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
    let mut totals = Vec::new();
    let mut excluded = Vec::new();
    // Heading row (0-based) and label of the group the next documents sit under.
    let mut group: Option<(u32, String)> = None;
    // CR-038: the section the rows are in, and the payment method whose rows
    // come before the next document (a row after it is an account under it).
    let mut section: Option<Section> = None;
    let mut method: Option<String> = None;
    let lines_of = |row: u32| -> Vec<u32> {
        std::iter::once(row)
            .chain(((row + 1)..=end_row).take_while(|&r| !has_code(r)))
            .collect()
    };
    for parsed_row in parsed {
        let Ok(row) = u32::try_from(parsed_row.source_row - 1) else {
            continue;
        };
        let code_text = parsed_row.document_code.as_deref().unwrap_or("");
        if !is_document_detail(code_text) {
            let lines = lines_of(row);
            let text = code_text.trim();
            // CR-038: a payment method is a label the user lists (default
            // TM, CK, Ví, Thẻ, Khác), printed in the code column above its documents.
            let is_method = methods.iter().any(|m| m == text);
            // The method the documents above sat under (a bank after them stays under it).
            let inherited = group.as_ref().map(|(_, label)| label.clone());
            let kind = if text.starts_with("Hóa đơn") || text.starts_with("Trả hàng") {
                section = Some(if text.starts_with("Hóa đơn") {
                    Section::Invoice
                } else {
                    Section::Return
                });
                method = None;
                Some(TotalKind::SectionTotal)
            } else if !has_numbers(range, layout, &lines) {
                // A heading: label only (CR-038 Q-38.2); a method heading still
                // gives the documents below their method.
                if is_method {
                    method = Some(text.to_string());
                }
                None
            } else if is_method && method.as_deref() != Some(text) {
                method = Some(text.to_string());
                Some(TotalKind::PaymentMethod)
            } else {
                // Under the method above (a bank, a wallet); no method above: unknown.
                Some(TotalKind::PaymentAccount)
            };
            // The documents below take the method of this row: its own label,
            // or the method it sits under (a bank under CK). A section total
            // or a row under no method ends the group: never guess.
            let under = match kind {
                Some(TotalKind::SectionTotal) => None,
                _ => method.clone().or(inherited),
            };
            group = under.clone().map(|label| (row, label));
            let reason = if is_method || parsed_row.record_type == RecordType::PaymentMethod {
                Excluded::PaymentGroup
            } else if matches!(
                parsed_row.record_type,
                RecordType::Invoice | RecordType::Return
            ) {
                Excluded::SectionTotal
            } else {
                Excluded::Other
            };
            match kind {
                Some(kind) => totals.push(TotalRecord {
                    kind,
                    section,
                    record: total_record(
                        range,
                        layout,
                        row,
                        &lines,
                        kind,
                        section,
                        under.as_deref(),
                        parsed_row.document_count,
                    ),
                }),
                None => excluded.push((reason, row + 1)),
            }
            continue;
        }
        method = None;
        // The record's own row, then the wrapped lines below it.
        let lines = lines_of(row);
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
        insert_amounts(&mut cells, range, layout, row, &lines);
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
        let group_cell = match &group {
            Some((heading, label)) => {
                let heading = *heading;
                let mut cell = read_cell(range, heading, Some(code_col), ColumnType::Text);
                cell.value = CellValue::Text(label.clone());
                cell.row = Some((heading + 1).into());
                cell
            }
            None => missing(Some(code_col)),
        };
        let mut heading_row = group_cell.clone();
        heading_row.value = group.as_ref().map_or(CellValue::Missing, |(heading, _)| {
            CellValue::Text((heading + 1).to_string())
        });
        cells.insert("payment_method".to_string(), group_cell.clone());
        cells.insert("payment_group_row".to_string(), heading_row);
        cells.insert("payment_group".to_string(), group_cell);
        cells.insert("document_code".to_string(), code);
        records.push(TableRecord {
            row: (row + 1).into(),
            group_rows: Vec::new(),
            parts: Vec::new(),
            cells,
        });
    }
    let sale_date = sale_date_cell(range, code_col);
    let all = totals.iter_mut().map(|total| &mut total.record);
    for record in records.iter_mut().chain(all) {
        record
            .cells
            .insert(SALE_DATE.to_string(), sale_date.clone());
    }
    DailyRecords {
        layout: layout_id,
        header_row,
        records,
        totals,
        excluded,
    }
}

/// CR-046 §3.2: "Ngày bán" from the lines above the table, given to every row.
fn sale_date_cell(range: &Range<Data>, code_col: u32) -> TableCell {
    let mut cell = missing(Some(code_col));
    if let Some((row, text, day)) = sale_day(range, code_col) {
        cell.raw = Some(text);
        cell.value = CellValue::DateTime(day);
        cell.row = Some((row + 1).into());
    }
    cell
}

/// The money cells of a record, each from the first of its lines that has one.
fn insert_amounts(
    cells: &mut BTreeMap<String, TableCell>,
    range: &Range<Data>,
    layout: &DailyLayout,
    row: u32,
    lines: &[u32],
) {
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
        cell.row = (line != row).then_some((line + 1).into());
        cells.insert(key.to_string(), cell);
    }
}

/// Whether a row (with its wrapped lines) has a money or quantity cell.
fn has_numbers(range: &Range<Data>, layout: &DailyLayout, lines: &[u32]) -> bool {
    let cols = AMOUNTS
        .iter()
        .filter_map(|(_, field)| layout.column(*field))
        .chain(
            layout
                .columns(DailyField::QuantityAggregate)
                .iter()
                .copied(),
        );
    cols.flat_map(|col| lines.iter().map(move |&row| (row, col)))
        .any(|place| present(range.get_value(place)).is_some())
}

/// A total row's cells (CR-038 §3.1).
#[allow(clippy::too_many_arguments)]
fn total_record(
    range: &Range<Data>,
    layout: &DailyLayout,
    row: u32,
    lines: &[u32],
    kind: TotalKind,
    section: Option<Section>,
    method: Option<&str>,
    document_count: Option<i64>,
) -> TableRecord {
    let code = read_cell(range, row, Some(layout.code_column), ColumnType::Text);
    let mut cells = BTreeMap::new();
    let text = |value: Option<&str>| {
        let mut cell = derived(String::new(), &code);
        cell.value = value.map_or(CellValue::Missing, |v| CellValue::Text(v.to_string()));
        cell
    };
    cells.insert("record_type".to_string(), text(Some(kind.code())));
    cells.insert("section".to_string(), text(section.map(Section::label)));
    cells.insert("payment_method".to_string(), text(method));
    let mut count = derived(String::new(), &code);
    count.value = document_count.map_or(CellValue::Missing, |n| CellValue::Decimal(n.to_string()));
    cells.insert("document_count".to_string(), count);
    let quantity_col = layout
        .columns(DailyField::QuantityAggregate)
        .iter()
        .copied()
        .find(|&col| present(range.get_value((row, col))).is_some());
    let quantity = match quantity_col {
        Some(col) => read_cell(range, row, Some(col), ColumnType::Quantity),
        None => missing(
            layout
                .columns(DailyField::QuantityAggregate)
                .first()
                .copied(),
        ),
    };
    cells.insert("quantity".to_string(), quantity);
    insert_amounts(&mut cells, range, layout, row, lines);
    cells.insert("label".to_string(), code);
    TableRecord {
        row: (row + 1).into(),
        group_rows: Vec::new(),
        parts: Vec::new(),
        cells,
    }
}
