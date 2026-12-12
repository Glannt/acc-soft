//! Lists the columns of a chosen workbook for the Excel-file modal (WF-082,
//! CR-003): the header labels when the sheet has a header row, otherwise the
//! column letters with a few example values, and a suggested type per column.
//!
//! Example values are for display only: callers must not store or log them.
//! A suggestion is never a silent default; the user confirms every type.

use calamine::{Data, Range};

use crate::cell;
use crate::source_schema::{ColumnType, MAX_COLUMNS};
use crate::workbook::{column_letter, header_labels};

/// Data rows read to suggest a type (CR-003 Q-2).
pub const TYPE_SAMPLE_ROWS: u32 = 200;
/// Example values shown per column when there is no header row (CR-003 Q-1).
pub const EXAMPLES_PER_COLUMN: usize = 3;
const EXAMPLE_CHARS: usize = 40;

/// One column found in the sheet.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct InspectedColumn {
    pub letter: String,
    /// Header label, when the sheet has a header row.
    pub label: Option<String>,
    /// Up to [`EXAMPLES_PER_COLUMN`] values, only when there is no header row.
    pub examples: Vec<String>,
    /// `None` when name and data disagree or say too little.
    pub suggested_type: Option<ColumnType>,
}

/// The columns of a sheet.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct InspectedColumns {
    /// 1-based header row, `None` when the sheet has no usable header row.
    pub header_row: Option<u32>,
    /// 1-based first data row.
    pub first_data_row: u32,
    pub columns: Vec<InspectedColumn>,
    /// More than [`MAX_COLUMNS`] columns had data; the rest were left out.
    pub truncated: bool,
}

fn has_value(data: Option<&Data>) -> bool {
    match data {
        None | Some(Data::Empty) => false,
        Some(Data::String(text)) => !text.trim().is_empty(),
        Some(_) => true,
    }
}

fn is_number(data: &Data) -> bool {
    matches!(data, Data::Int(_) | Data::Float(_))
}

/// Columns (0-based) holding a value in rows `from..=to`.
fn used_columns(range: &Range<Data>, from: u32, to: u32) -> Vec<u32> {
    let (Some((_, start_col)), Some((_, end_col))) = (range.start(), range.end()) else {
        return Vec::new();
    };
    (start_col..=end_col)
        .filter(|&col| (from..=to).any(|row| has_value(range.get_value((row, col)))))
        .collect()
}

/// The first row with a number and at least two values: title lines and a
/// label row hold text only.
fn first_numeric_row(range: &Range<Data>) -> Option<u32> {
    let (start_row, start_col) = range.start()?;
    let (end_row, end_col) = range.end()?;
    (start_row..=end_row).find(|&row| {
        let values: Vec<&Data> = (start_col..=end_col)
            .filter_map(|col| range.get_value((row, col)))
            .filter(|data| has_value(Some(data)))
            .collect();
        values.len() >= 2 && values.iter().any(|data| is_number(data))
    })
}

/// Lists the columns of `range`.
///
/// The sheet has a header row when the row [`header_labels`] picks labels at
/// least four in five of the columns that hold data below it, so a report
/// whose labels sit in other columns than their numbers (the `KiotViet`
/// end-of-day report) is read by column letter instead.
#[must_use]
pub fn inspect_columns(range: &Range<Data>) -> Option<InspectedColumns> {
    let (end_row, _) = range.end()?;

    if let Some((header_row, labels)) = header_labels(range) {
        let first = header_row; // 0-based index of the row after the header
        let last = end_row.min(first + TYPE_SAMPLE_ROWS - 1);
        let data_columns = if first <= end_row {
            used_columns(range, first, last)
        } else {
            Vec::new()
        };
        let labelled = data_columns
            .iter()
            .filter(|&&col| labels.iter().any(|l| l.column == column_letter(col)))
            .count();
        if labels.len() >= 2 && labelled * 5 >= data_columns.len() * 4 {
            let truncated = labels.len() > MAX_COLUMNS;
            let columns = labels
                .into_iter()
                .take(MAX_COLUMNS)
                .map(|label| {
                    let col = crate::source_schema::column_index(&label.column).unwrap_or(0);
                    let values = column_values(range, col, first, last);
                    InspectedColumn {
                        suggested_type: suggest_type(Some(&label.label), &values),
                        letter: label.column,
                        label: Some(label.label),
                        examples: Vec::new(),
                    }
                })
                .collect();
            return Some(InspectedColumns {
                header_row: Some(header_row),
                first_data_row: header_row + 1,
                columns,
                truncated,
            });
        }
    }

    let first = first_numeric_row(range)?;
    let last = end_row.min(first + TYPE_SAMPLE_ROWS - 1);
    let used = used_columns(range, first, last);
    let truncated = used.len() > MAX_COLUMNS;
    let columns = used
        .into_iter()
        .take(MAX_COLUMNS)
        .map(|col| {
            let values = column_values(range, col, first, last);
            InspectedColumn {
                letter: column_letter(col),
                label: None,
                examples: examples(&values),
                suggested_type: suggest_type(None, &values),
            }
        })
        .collect();
    Some(InspectedColumns {
        header_row: None,
        first_data_row: first + 1,
        columns,
        truncated,
    })
}

fn column_values(range: &Range<Data>, col: u32, from: u32, to: u32) -> Vec<Data> {
    (from..=to)
        .filter_map(|row| range.get_value((row, col)))
        .filter(|data| has_value(Some(data)))
        .cloned()
        .collect()
}

fn examples(values: &[Data]) -> Vec<String> {
    let mut shown: Vec<String> = Vec::new();
    for value in values {
        let text = match value {
            Data::DateTime(_) | Data::DateTimeIso(_) => {
                cell::datetime(value).map(|dt| dt.format("%d/%m/%Y %H:%M:%S").to_string())
            }
            _ => cell::string(value),
        };
        let Some(text) = text else { continue };
        let text: String = text.chars().take(EXAMPLE_CHARS).collect();
        if !shown.contains(&text) {
            shown.push(text);
        }
        if shown.len() == EXAMPLES_PER_COLUMN {
            break;
        }
    }
    shown
}

/// What a column's name points to.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum NameHint {
    Percent,
    DateTime,
    Code,
    Quantity,
    Money,
    Text,
}

fn name_hint(label: &str) -> Option<NameHint> {
    let name = label
        .split_whitespace()
        .collect::<Vec<_>>()
        .join(" ")
        .to_lowercase();
    let has = |words: &[&str]| words.iter().any(|w| name.contains(w));
    let word = |w: &str| {
        name.split(|c: char| !c.is_alphanumeric())
            .any(|part| part == w)
    };
    if name.contains('%') || has(&["phần trăm"]) {
        Some(NameHint::Percent)
    } else if has(&["ngày", "thời gian", "giờ"]) {
        Some(NameHint::DateTime)
    } else if name.starts_with("mã") || has(&["số hóa đơn"]) || word("code") {
        Some(NameHint::Code)
    } else if has(&["số lượng"]) || word("sl") {
        Some(NameHint::Quantity)
    } else if has(&[
        "tiền",
        "giá",
        "giảm",
        "tổng",
        "thu",
        "nợ",
        "trả",
        "phí",
        "thuế",
        "chiết khấu",
        "chuyển khoản",
    ]) || word("vat")
        || word("thẻ")
        || word("ví")
    {
        Some(NameHint::Money)
    } else if has(&[
        "tên",
        "ghi chú",
        "nhân viên",
        "khách hàng",
        "địa chỉ",
        "trạng thái",
    ]) {
        Some(NameHint::Text)
    } else {
        None
    }
}

/// What a column's values look like.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum DataShape {
    Empty,
    /// Every value is a whole number.
    Whole,
    /// Every value is a number, some not whole.
    Decimal,
    DateTime,
    /// Every value is text that is not a number or a date.
    Text,
    Mixed,
}

fn whole(data: &Data) -> Option<bool> {
    match data {
        Data::Int(_) => Some(true),
        Data::Float(value) if value.is_finite() => Some(value.fract() == 0.0),
        Data::String(text) => {
            let text = text.trim();
            if text.parse::<i64>().is_ok() {
                Some(true)
            } else if text.parse::<f64>().is_ok_and(f64::is_finite) {
                Some(false)
            } else {
                None
            }
        }
        _ => None,
    }
}

fn shape(values: &[Data]) -> DataShape {
    let mut kinds = values.iter().map(|data| match data {
        Data::DateTime(_) | Data::DateTimeIso(_) => DataShape::DateTime,
        Data::String(text) if whole(data).is_none() => {
            if cell::datetime(data).is_some() && !text.trim().is_empty() {
                DataShape::DateTime
            } else {
                DataShape::Text
            }
        }
        _ => match whole(data) {
            Some(true) => DataShape::Whole,
            Some(false) => DataShape::Decimal,
            None => DataShape::Mixed,
        },
    });
    let Some(first) = kinds.next() else {
        return DataShape::Empty;
    };
    kinds.fold(first, |acc, kind| match (acc, kind) {
        (a, b) if a == b => a,
        (DataShape::Whole | DataShape::Decimal, DataShape::Whole | DataShape::Decimal) => {
            DataShape::Decimal
        }
        _ => DataShape::Mixed,
    })
}

/// Suggests a type from a column's name and values (CR-003 Q-2): only when
/// the two agree, or when one says nothing and the other is unambiguous.
#[must_use]
pub fn suggest_type(label: Option<&str>, values: &[Data]) -> Option<ColumnType> {
    let hint = label.and_then(name_hint);
    let shape = shape(values);
    let numeric = matches!(shape, DataShape::Whole | DataShape::Decimal);
    match (hint, shape) {
        (Some(NameHint::Percent), s) if numeric || s == DataShape::Empty => {
            Some(ColumnType::Percent)
        }
        (Some(NameHint::DateTime), DataShape::DateTime | DataShape::Empty) => {
            Some(ColumnType::DateTime)
        }
        // A code is compared as text, whether it looks like a number or not.
        (Some(NameHint::Code), s) if s != DataShape::DateTime && s != DataShape::Decimal => {
            Some(ColumnType::Code)
        }
        (Some(NameHint::Quantity), s) if numeric || s == DataShape::Empty => {
            Some(ColumnType::Quantity)
        }
        (Some(NameHint::Money), DataShape::Whole | DataShape::Empty) => Some(ColumnType::Money),
        (Some(NameHint::Text), DataShape::Text | DataShape::Empty) | (None, DataShape::Text) => {
            Some(ColumnType::Text)
        }
        (None, DataShape::DateTime) => Some(ColumnType::DateTime),
        _ => None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn s(text: &str) -> Data {
        Data::String(text.into())
    }

    #[test]
    fn name_and_data_must_agree() {
        let money = [Data::Float(125_000.0), Data::Int(0), s("50000")];
        assert_eq!(
            suggest_type(Some("Thành tiền"), &money),
            Some(ColumnType::Money)
        );
        assert_eq!(
            suggest_type(Some("Khách cần trả"), &money),
            Some(ColumnType::Money)
        );
        // Money name over a non-whole number or text: no suggestion.
        assert_eq!(suggest_type(Some("Giảm giá"), &[Data::Float(1.5)]), None);
        assert_eq!(
            suggest_type(Some("Tổng tiền"), &[s("abc"), Data::Int(1)]),
            None
        );
        // "Mã ..." wins over money words; text codes stay codes.
        assert_eq!(
            suggest_type(Some("Mã giảm giá"), &[s("KM01")]),
            Some(ColumnType::Code)
        );
        assert_eq!(
            suggest_type(Some("Mã hóa đơn"), &[s("HD300293")]),
            Some(ColumnType::Code)
        );
        assert_eq!(
            suggest_type(Some("Mã hàng"), &[s("SP01"), Data::Int(8_934)]),
            Some(ColumnType::Code)
        );
        assert_eq!(
            suggest_type(Some("Chuyển khoản"), &[Data::Int(0)]),
            Some(ColumnType::Money)
        );
        assert_eq!(
            suggest_type(Some("Giảm giá %"), &[Data::Float(10.5)]),
            Some(ColumnType::Percent)
        );
        assert_eq!(
            suggest_type(Some("Số lượng"), &[Data::Float(1.25)]),
            Some(ColumnType::Quantity)
        );
        assert_eq!(
            suggest_type(Some("Tên hàng"), &[s("Áo SALE")]),
            Some(ColumnType::Text)
        );
        assert_eq!(
            suggest_type(Some("Thời gian"), &[s("03/12/2026 10:13:00")]),
            Some(ColumnType::DateTime)
        );
        assert_eq!(suggest_type(Some("Thời gian"), &[Data::Int(5)]), None);
    }

    #[test]
    fn numbers_without_a_name_are_not_guessed() {
        assert_eq!(suggest_type(None, &[Data::Int(1), Data::Int(2)]), None);
        assert_eq!(suggest_type(Some("Cột lạ"), &[Data::Int(1)]), None);
        assert_eq!(
            suggest_type(None, &[s("HD1"), s("HD2")]),
            Some(ColumnType::Text)
        );
        assert_eq!(suggest_type(None, &[]), None);
        assert_eq!(suggest_type(None, &[s("x"), Data::Int(1)]), None);
    }

    fn header_sheet() -> Range<Data> {
        let mut range = Range::new((0, 0), (3, 2));
        for (col, label) in ["Mã hóa đơn", "Thành tiền", "Ghi chú"].iter().enumerate() {
            range.set_value((0, u32::try_from(col).unwrap()), s(label));
        }
        range.set_value((1, 0), s("HD1"));
        range.set_value((1, 1), Data::Int(100));
        range.set_value((2, 0), s("HD2"));
        range.set_value((2, 1), Data::Float(250.0));
        range
    }

    #[test]
    fn a_header_sheet_lists_labels_without_examples() {
        let found = inspect_columns(&header_sheet()).unwrap();
        assert_eq!(found.header_row, Some(1));
        assert_eq!(found.first_data_row, 2);
        let summary: Vec<_> = found
            .columns
            .iter()
            .map(|c| (c.letter.as_str(), c.label.as_deref(), c.suggested_type))
            .collect();
        assert_eq!(
            summary,
            [
                ("A", Some("Mã hóa đơn"), Some(ColumnType::Code)),
                ("B", Some("Thành tiền"), Some(ColumnType::Money)),
                ("C", Some("Ghi chú"), Some(ColumnType::Text)),
            ]
        );
        assert!(found.columns.iter().all(|c| c.examples.is_empty()));
    }

    /// Labels in other columns than their numbers, like the end-of-day report.
    #[test]
    fn misaligned_labels_are_read_by_letter_with_examples() {
        let mut range = Range::new((0, 0), (6, 5));
        range.set_value((0, 1), s("Ngày lập: 04/12/2026"));
        range.set_value((2, 1), s("Mã chứng từ"));
        range.set_value((2, 2), s("Tổng tiền hàng"));
        range.set_value((2, 4), s("Thực thu"));
        for (row, code) in [(4, "HD1"), (5, "HD2"), (6, "HD1")] {
            range.set_value((row, 1), s(code));
            range.set_value((row, 3), Data::Float(125_000.0));
            range.set_value((row, 5), Data::Int(125_000));
        }
        let found = inspect_columns(&range).unwrap();
        assert_eq!(found.header_row, None);
        assert_eq!(found.first_data_row, 5);
        let letters: Vec<_> = found.columns.iter().map(|c| c.letter.as_str()).collect();
        assert_eq!(letters, ["B", "D", "F"]);
        assert_eq!(found.columns[0].examples, ["HD1", "HD2"]);
        assert_eq!(found.columns[1].examples, ["125000"]);
        // No name: numbers are not guessed, text is.
        assert_eq!(found.columns[0].suggested_type, Some(ColumnType::Text));
        assert_eq!(found.columns[1].suggested_type, None);
    }

    #[test]
    fn examples_are_short_and_formulas_stay_text() {
        let long = "x".repeat(100);
        let shown = examples(&[s(&long), s("=HYPERLINK(\"http://x\")"), s(&long)]);
        assert_eq!(shown.len(), 2);
        assert_eq!(shown[0].chars().count(), EXAMPLE_CHARS);
        assert_eq!(shown[1], "=HYPERLINK(\"http://x\")");
    }

    #[test]
    fn an_empty_sheet_has_no_columns() {
        assert!(inspect_columns(&Range::<Data>::empty()).is_none());
    }

    /// Run with `--ignored` on a machine holding the real exports.
    #[test]
    #[ignore = "needs samples/local"]
    fn real_exports() {
        for file in [
            "HOA DON NGAY 3.12.26.xlsx",
            "BAO CAO CUOI NGAY 3.12.26.xls",
            "DanhSachChiTietTraHang_KV05122026-103832-145.xlsx",
        ] {
            let path = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
                .join("../../samples/local")
                .join(file);
            let (_, range) = crate::workbook::read_first_sheet(&path).unwrap();
            let found = inspect_columns(&range).unwrap();
            println!(
                "{file}: header {:?}, data from {}",
                found.header_row, found.first_data_row
            );
            for c in &found.columns {
                println!("  {} {:?} {:?}", c.letter, c.label, c.suggested_type);
            }
        }
    }
}
