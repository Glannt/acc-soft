//! Opening workbooks and selecting the first worksheet.

use std::path::Path;

use calamine::{Data, Range, Reader, open_workbook_auto};

use crate::error::ImportError;

/// Opens `path` and returns the first worksheet's name and cell range.
///
/// # Errors
///
/// Returns [`ImportError`] when the workbook cannot be opened, has no
/// worksheets, or the first worksheet cannot be read.
pub fn read_first_sheet(path: &Path) -> Result<(String, Range<Data>), ImportError> {
    let mut workbook = open_workbook_auto(path)?;
    let name = workbook
        .sheet_names()
        .first()
        .cloned()
        .ok_or(ImportError::Missing("worksheet"))?;
    let range = workbook.worksheet_range(&name)?;
    Ok((name, range))
}

/// Opens `path` and returns the worksheet chosen by a source schema (WF-072).
///
/// # Errors
///
/// Returns [`ImportError`] when the workbook cannot be opened or has no such
/// worksheet.
pub fn read_sheet(
    path: &Path,
    selector: &crate::source_schema::SheetSelector,
) -> Result<(String, Range<Data>), ImportError> {
    use crate::source_schema::SheetSelector;
    let mut workbook = open_workbook_auto(path)?;
    let names = workbook.sheet_names();
    let name = match selector {
        SheetSelector::First => names.first().cloned(),
        SheetSelector::Named { name } => names.iter().find(|n| n.trim() == name.trim()).cloned(),
    }
    .ok_or(ImportError::Missing("worksheet"))?;
    let range = workbook.worksheet_range(&name)?;
    Ok((name, range))
}

/// Rows searched for the header row.
pub const HEADER_SCAN_ROWS: u32 = 20;

/// One header cell: its column letter and label.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct HeaderCell {
    pub column: String,
    pub label: String,
}

/// The header row of a worksheet: among the first [`HEADER_SCAN_ROWS`] rows,
/// the one with the most text cells (the first such row on a tie). Returns
/// its 1-based row number and its labels, trimmed; never any data value.
#[must_use]
pub fn header_labels(range: &Range<Data>) -> Option<(u32, Vec<HeaderCell>)> {
    let (start_row, start_col) = range.start()?;
    let (end_row, end_col) = range.end()?;
    let last = end_row.min(start_row.saturating_add(HEADER_SCAN_ROWS - 1));
    let mut best: Option<(u32, Vec<HeaderCell>)> = None;
    for row in start_row..=last {
        let cells: Vec<HeaderCell> = (start_col..=end_col)
            .filter_map(|col| match range.get_value((row, col)) {
                Some(Data::String(text)) if !text.trim().is_empty() => Some(HeaderCell {
                    column: column_letter(col),
                    label: text.trim().to_string(),
                }),
                _ => None,
            })
            .collect();
        if cells.len() > best.as_ref().map_or(0, |(_, found)| found.len()) {
            best = Some((row + 1, cells));
        }
    }
    best
}

/// Spreadsheet column letter of a 0-based column index (0 → A, 26 → AA).
#[must_use]
pub fn column_letter(index: u32) -> String {
    let mut n = index + 1;
    let mut letters = Vec::new();
    while n > 0 {
        let rem = (n - 1) % 26;
        letters.push(char::from(b'A' + u8::try_from(rem).unwrap_or(0)));
        n = (n - 1) / 26;
    }
    letters.iter().rev().collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn column_letters() {
        assert_eq!(column_letter(0), "A");
        assert_eq!(column_letter(25), "Z");
        assert_eq!(column_letter(26), "AA");
        assert_eq!(column_letter(39), "AN");
    }

    #[test]
    fn the_header_row_is_the_row_with_most_text() {
        let mut range = Range::new((0, 0), (3, 2));
        range.set_value((0, 0), Data::String("Báo cáo".into()));
        range.set_value((1, 0), Data::String(" Mã trả hàng ".into()));
        range.set_value((1, 2), Data::String("Tiền mặt".into()));
        range.set_value((2, 0), Data::String("TH1".into()));
        range.set_value((2, 2), Data::Float(10.0));
        let (row, cells) = header_labels(&range).unwrap();
        assert_eq!(row, 2);
        assert_eq!(
            cells,
            [
                HeaderCell {
                    column: "A".into(),
                    label: "Mã trả hàng".into()
                },
                HeaderCell {
                    column: "C".into(),
                    label: "Tiền mặt".into()
                },
            ]
        );
        assert!(header_labels(&Range::<Data>::empty()).is_none());
    }
}
