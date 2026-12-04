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
