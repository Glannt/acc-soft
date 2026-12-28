//! Reading a worksheet through a [`SourceSchema`] into a generic table
//! (CR-002, ADR-012 §1, WF-072). Each cell keeps its raw text, its typed value
//! and its place in the file; rows left out by the filter and blank rows are
//! counted. Nothing here decides accounting meaning.

use std::collections::{BTreeMap, HashSet};
use std::fmt;

use calamine::{Data, Range};
use chrono::NaiveDateTime;
use serde::{Serialize, Serializer};

use crate::cell;
use crate::daily_preset::Excluded;
use crate::source_schema::{
    ColumnSpec, ColumnType, DOCUMENTS_TABLE, HEADER_SEARCH_ROWS, Layout, RowFilter, RowGroup,
    SourceSchema, TableColumns, TotalKind, column_index,
};
use crate::validation::excel_column;

/// Typed value of one cell.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(tag = "kind", content = "value", rename_all = "SCREAMING_SNAKE_CASE")]
pub enum CellValue {
    /// Empty cell.
    Missing,
    Text(String),
    /// Whole VND.
    Money(i64),
    /// Exact decimal as text (`-12.5`).
    Decimal(String),
    DateTime(NaiveDateTime),
    /// The cell has something that does not fit the declared type; the
    /// reason is a stable code.
    Invalid(&'static str),
}

/// A 1-based Excel row and the file it is in (LNK-002): a table may be read
/// from several files.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct SourceRow {
    /// Position of the file in the table's list of files.
    pub file: u16,
    pub row: u32,
}

impl From<u32> for SourceRow {
    /// A row of the first (or only) file.
    fn from(row: u32) -> Self {
        Self { file: 0, row }
    }
}

impl PartialEq<u32> for SourceRow {
    fn eq(&self, row: &u32) -> bool {
        *self == Self::from(*row)
    }
}

impl fmt::Display for SourceRow {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}", self.row)?;
        if self.file > 0 {
            write!(f, " (tệp {})", u32::from(self.file) + 1)?;
        }
        Ok(())
    }
}

/// The plain number for the first file, as stored before LNK-002;
/// `[file, row]` for the others.
impl Serialize for SourceRow {
    fn serialize<S: Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        if self.file == 0 {
            self.row.serialize(serializer)
        } else {
            (self.file, self.row).serialize(serializer)
        }
    }
}

/// One cell: raw text (as read), typed value and column letter.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct TableCell {
    pub raw: Option<String>,
    pub value: CellValue,
    pub column: String,
    /// 1-based row of the cell when it is not the record's row (a value the
    /// end-of-day report wraps onto the next line).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub row: Option<SourceRow>,
}

/// One kept row of the sheet.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct TableRecord {
    pub row: SourceRow,
    pub cells: BTreeMap<String, TableCell>,
    /// WF-089: every source row of a record that stands for a whole group
    /// (order table); empty for a sheet row.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub group_rows: Vec<SourceRow>,
    /// CR-044 §4: how many of `group_rows` come from each table a "Ghép
    /// bảng" step joined, in order (0 = no match); empty for other records.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub parts: Vec<u32>,
}

impl TableRecord {
    /// The source rows the record comes from, each once.
    #[must_use]
    pub fn source_rows(&self) -> Vec<SourceRow> {
        if self.group_rows.is_empty() {
            vec![self.row]
        } else {
            let mut seen = HashSet::new();
            self.group_rows
                .iter()
                .copied()
                .filter(|row| seen.insert(*row))
                .collect()
        }
    }

    /// Whether a cell, as read from the sheet, contains `needle` (already
    /// lower case).
    #[must_use]
    pub fn contains(&self, needle: &str) -> bool {
        self.cells.values().any(|cell| {
            cell.raw
                .as_deref()
                .is_some_and(|raw| raw.to_lowercase().contains(needle))
        })
    }
}

/// A problem found while reading. Its message never carries cell values.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct TableIssue {
    pub code: &'static str,
    /// `true` = the table cannot be used.
    pub blocking: bool,
    pub column: Option<String>,
    pub rows: Vec<SourceRow>,
    pub message: String,
    /// CR-046 §3.5: the values the user has to be told by name, for the screen
    /// only: never logged or stored.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub values: Vec<String>,
}

/// A sheet read through a schema.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct SourceTable {
    pub sheet: String,
    /// 1-based header row (`HEADER` layout only).
    pub header_row: Option<u32>,
    pub records: Vec<TableRecord>,
    pub blank_rows: usize,
    /// Rows the row filter left out.
    pub filtered_rows: usize,
    pub issues: Vec<TableIssue>,
}

impl SourceTable {
    #[must_use]
    pub fn is_usable(&self) -> bool {
        !self.issues.iter().any(|issue| issue.blocking)
    }

    /// This table with other records; its own are not copied, they can be
    /// hundreds of thousands.
    #[must_use]
    pub fn with_records(&self, records: Vec<TableRecord>) -> Self {
        Self {
            sheet: self.sheet.clone(),
            header_row: self.header_row,
            records,
            blank_rows: self.blank_rows,
            filtered_rows: self.filtered_rows,
            issues: self.issues.clone(),
        }
    }

    /// Adds the lines of the same table read from another file, which is
    /// number `file` of this table's files (LNK-003). Nothing is merged or
    /// dropped; every row keeps its number in its own file.
    pub fn append(&mut self, mut other: Self, file: u16) {
        for record in &mut other.records {
            record.row.file = file;
            for row in &mut record.group_rows {
                row.file = file;
            }
            for cell in record.cells.values_mut() {
                if let Some(row) = &mut cell.row {
                    row.file = file;
                }
            }
        }
        for row in other.issues.iter_mut().flat_map(|i| &mut i.rows) {
            row.file = file;
        }
        self.records.append(&mut other.records);
        self.issues.append(&mut other.issues);
        self.blank_rows += other.blank_rows;
        self.filtered_rows += other.filtered_rows;
    }
}

/// CR-038: one table read from a file, with its key, name and columns.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct NamedTable {
    pub key: String,
    pub name: String,
    pub columns: Vec<ColumnSpec>,
    pub table: SourceTable,
}

fn empty_table(sheet: &str) -> SourceTable {
    SourceTable {
        sheet: sheet.to_string(),
        header_row: None,
        records: Vec::new(),
        blank_rows: 0,
        filtered_rows: 0,
        issues: Vec::new(),
    }
}

/// CR-038: every table `schema` reads from `range`, enabled ones in order.
/// A schema with declared columns gives one table.
#[must_use]
pub fn read_tables(range: &Range<Data>, sheet: &str, schema: &SourceSchema) -> Vec<NamedTable> {
    let specs = schema.tables();
    if !matches!(schema.layout, Layout::KiotvietDailyReport) {
        let table = read_table(range, sheet, schema);
        return specs
            .into_iter()
            .map(|spec| NamedTable {
                key: spec.key,
                name: spec.name,
                columns: spec.columns,
                table: table.clone(),
            })
            .collect();
    }
    read_daily(range, sheet, schema, specs)
}

fn read_daily(
    range: &Range<Data>,
    sheet: &str,
    schema: &SourceSchema,
    specs: Vec<TableColumns>,
) -> Vec<NamedTable> {
    let failed = |code: &'static str, message: String| -> Vec<NamedTable> {
        specs
            .iter()
            .map(|spec| {
                let mut table = empty_table(sheet);
                table.issues.push(issue(code, true, None, message.clone()));
                NamedTable {
                    key: spec.key.clone(),
                    name: spec.name.clone(),
                    columns: spec.columns.clone(),
                    table,
                }
            })
            .collect()
    };
    if range.start().is_none() {
        return failed("SHEET_EMPTY", "Trang tính trống.".to_string());
    }
    let read = match crate::daily_preset::read_records(range, sheet, &schema.payment_methods()) {
        Ok(read) => read,
        Err(message) => return failed("PRESET_NOT_RECOGNIZED", message),
    };
    let in_table = |rows: &[RowGroup], total: &crate::daily_preset::TotalRecord| {
        total.section.is_some_and(|section| {
            rows.contains(&RowGroup {
                kind: total.kind,
                section,
            })
        })
    };
    // Rows that go to no enabled table, listed with the first table (Q-38.2).
    let mut left_out = read.excluded.clone();
    let mut section_unknown = Vec::new();
    for total in &read.totals {
        if total.section.is_none() {
            section_unknown.push(total.record.row);
        } else if !specs.iter().any(|spec| in_table(&spec.rows, total)) {
            let reason = if total.kind == TotalKind::SectionTotal {
                Excluded::SectionTotal
            } else {
                Excluded::PaymentGroup
            };
            left_out.push((reason, total.record.row.row));
        }
    }
    left_out.sort_by_key(|(_, row)| *row);
    let mut tables = Vec::with_capacity(specs.len());
    for (index, spec) in specs.into_iter().enumerate() {
        let mut table = empty_table(sheet);
        table.header_row = read.header_row;
        if index == 0 {
            table.issues.push(issue(
                "PRESET_LAYOUT",
                false,
                None,
                format!("Mẫu báo cáo: {}.", layout_name(read.layout)),
            ));
            report_excluded(&mut table, &left_out);
            if !section_unknown.is_empty() {
                let mut found = issue(
                    "SECTION_UNKNOWN",
                    false,
                    None,
                    format!(
                        "{} dòng tổng nằm trước dòng “Hóa đơn: N” / “Trả hàng: N”: không biết thuộc phần nào, không đưa vào bảng.",
                        section_unknown.len()
                    ),
                );
                found.rows.clone_from(&section_unknown);
                table.issues.push(found);
            }
        }
        if spec.key == DOCUMENTS_TABLE {
            let mut filtered = Vec::new();
            for record in &read.records {
                if keep(schema.row_filter.as_ref(), &record.cells) {
                    table.records.push(record.clone());
                } else {
                    filtered.push(record.row);
                }
            }
            report_filtered(&mut table, schema.row_filter.as_ref(), filtered);
            report_cells(&mut table, &spec.columns);
            report_unknown_groups(&mut table);
        } else {
            table.records = read
                .totals
                .iter()
                .filter(|total| in_table(&spec.rows, total))
                .map(|total| total.record.clone())
                .collect();
            report_cells(&mut table, &spec.columns);
        }
        tables.push(NamedTable {
            key: spec.key,
            name: spec.name,
            columns: spec.columns,
            table,
        });
    }
    tables
}

fn layout_name(id: &str) -> &'static str {
    match id {
        "KV_EOD_TRANSACTION_CODE" => "Báo cáo cuối ngày KiotViet — cột “Mã giao dịch”",
        _ => "Báo cáo cuối ngày KiotViet — cột “Mã chứng từ”",
    }
}

fn issue(
    code: &'static str,
    blocking: bool,
    column: Option<String>,
    message: String,
) -> TableIssue {
    TableIssue {
        code,
        blocking,
        column,
        rows: Vec::new(),
        message,
        values: Vec::new(),
    }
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

/// The typed value of `data` for a column of type `data_type`.
#[must_use]
#[allow(clippy::cast_possible_truncation)]
pub fn typed_value(data: &Data, data_type: ColumnType) -> CellValue {
    if matches!(data, Data::Empty) {
        return CellValue::Missing;
    }
    if let Data::String(text) = data {
        if text.trim().is_empty() {
            return CellValue::Missing;
        }
    }
    if matches!(data, Data::Error(_)) {
        return CellValue::Invalid("CELL_ERROR");
    }
    match data_type {
        ColumnType::Text | ColumnType::Code => {
            cell::string(data).map_or(CellValue::Missing, CellValue::Text)
        }
        ColumnType::Money => match data {
            Data::Int(value) => CellValue::Money(*value),
            Data::Float(value)
                if value.is_finite() && value.fract() == 0.0 && value.abs() < 9.0e15 =>
            {
                CellValue::Money(*value as i64)
            }
            Data::Float(_) => CellValue::Invalid("MONEY_NOT_WHOLE"),
            Data::String(text) => text
                .trim()
                .parse::<i64>()
                .map_or(CellValue::Invalid("MONEY_NOT_A_NUMBER"), CellValue::Money),
            _ => CellValue::Invalid("MONEY_NOT_A_NUMBER"),
        },
        ColumnType::Quantity | ColumnType::Percent => match cell::decimal_text(data) {
            Some(text) if is_plain_decimal(&text) => CellValue::Decimal(text),
            _ => CellValue::Invalid("NOT_A_DECIMAL"),
        },
        ColumnType::DateTime => {
            cell::datetime(data).map_or(CellValue::Invalid("NOT_A_DATE_TIME"), CellValue::DateTime)
        }
    }
}

fn normalized(label: &str) -> String {
    label
        .split_whitespace()
        .collect::<Vec<_>>()
        .join(" ")
        .to_lowercase()
}

fn label_at(range: &Range<Data>, row: u32, col: u32) -> Option<String> {
    match range.get_value((row, col)) {
        Some(Data::String(text)) if !text.trim().is_empty() => Some(normalized(text)),
        _ => None,
    }
}

/// Absolute 0-based column of each declared column; `None` = not in the file.
type Places = Vec<(usize, Option<u32>)>;

fn header_places(
    range: &Range<Data>,
    schema: &SourceSchema,
    header_row: Option<u32>,
) -> Result<(u32, Places), String> {
    let (start_row, start_col) = range.start().ok_or("Trang tính trống.")?;
    let (end_row, end_col) = range.end().ok_or("Trang tính trống.")?;
    let wanted = |column: &ColumnSpec| column.label.as_deref().map(normalized);
    let place_in = |row: u32| -> Places {
        schema
            .columns
            .iter()
            .enumerate()
            .map(|(index, column)| {
                let label = wanted(column);
                let col = if undeclared(&column.key) {
                    // Found by its place: two headers may read the same.
                    column.letter.as_deref().and_then(column_index)
                } else {
                    (start_col..=end_col)
                        .find(|&col| label.is_some() && label_at(range, row, col) == label)
                };
                (index, col)
            })
            .collect()
    };
    let required_found = |places: &Places| {
        places
            .iter()
            .all(|(index, col)| col.is_some() || !schema.columns[*index].required)
    };
    if let Some(row) = header_row {
        let row0 = row - 1;
        if row0 < start_row || row0 > end_row {
            return Err(format!("Trang tính không có dòng {row}."));
        }
        return Ok((row0, place_in(row0)));
    }
    let last = end_row.min(start_row.saturating_add(HEADER_SEARCH_ROWS - 1));
    for row in start_row..=last {
        let places = place_in(row);
        if places.iter().any(|(_, col)| col.is_some()) && required_found(&places) {
            return Ok((row, places));
        }
    }
    Err(format!(
        "Không thấy dòng tiêu đề có đủ các cột bắt buộc trong {HEADER_SEARCH_ROWS} dòng đầu."
    ))
}

fn keep(filter: Option<&RowFilter>, cells: &BTreeMap<String, TableCell>) -> bool {
    match filter {
        None => true,
        Some(RowFilter::HasValue { column }) => cells
            .get(column)
            .is_some_and(|cell| !matches!(cell.value, CellValue::Missing)),
        Some(RowFilter::PrefixIn { column, prefixes }) => cells.get(column).is_some_and(|cell| {
            cell.raw.as_deref().is_some_and(|raw| {
                let raw = raw.to_uppercase();
                prefixes
                    .iter()
                    .any(|prefix| raw.starts_with(&prefix.trim().to_uppercase()))
            })
        }),
    }
}

/// Reads `range` (sheet `sheet`) through `schema`. The schema is assumed to
/// be valid ([`SourceSchema::validate`]).
#[must_use]
#[allow(clippy::too_many_lines)]
pub fn read_table(range: &Range<Data>, sheet: &str, schema: &SourceSchema) -> SourceTable {
    let mut table = SourceTable {
        sheet: sheet.to_string(),
        header_row: None,
        records: Vec::new(),
        blank_rows: 0,
        filtered_rows: 0,
        issues: Vec::new(),
    };
    let (Some((_, start_col)), Some((end_row, end_col))) = (range.start(), range.end()) else {
        table.issues.push(issue(
            "SHEET_EMPTY",
            true,
            None,
            "Trang tính trống.".to_string(),
        ));
        return table;
    };
    let (first_data_row, places): (u32, Places) = match &schema.layout {
        Layout::KiotvietDailyReport => {
            // CR-038: the first enabled table of the report.
            return read_daily(range, sheet, schema, schema.tables())
                .into_iter()
                .next()
                .map_or(table, |named| named.table);
        }
        Layout::Position { first_data_row } => (
            first_data_row - 1,
            schema
                .columns
                .iter()
                .enumerate()
                .map(|(index, column)| (index, column.letter.as_deref().and_then(column_index)))
                .collect(),
        ),
        Layout::Header { header_row } => match header_places(range, schema, *header_row) {
            Ok((row, places)) => {
                table.header_row = Some(row + 1);
                (row + 1, places)
            }
            Err(message) => {
                table
                    .issues
                    .push(issue("HEADER_NOT_FOUND", true, None, message));
                return table;
            }
        },
    };
    for (index, col) in &places {
        let column = &schema.columns[*index];
        let outside = col.is_some_and(|c| c < start_col || c > end_col);
        if col.is_none() || outside {
            let name = column
                .label
                .clone()
                .or_else(|| column.letter.clone())
                .unwrap_or_else(|| column.key.clone());
            table.issues.push(issue(
                "COLUMN_MISSING",
                column.required,
                Some(column.key.clone()),
                format!("Tệp không có cột “{name}”."),
            ));
        }
    }
    if !table.is_usable() {
        return table;
    }
    let mut filtered = Vec::new();
    for row in first_data_row..=end_row {
        let mut cells = BTreeMap::new();
        let mut blank = true;
        for (index, col) in &places {
            let column = &schema.columns[*index];
            let data = col
                .and_then(|c| range.get_value((row, c)))
                .unwrap_or(&Data::Empty);
            let value = typed_value(data, column.data_type);
            // A line number or a note alone does not make a line.
            if !matches!(value, CellValue::Missing) && !undeclared(&column.key) {
                blank = false;
            }
            cells.insert(
                column.key.clone(),
                TableCell {
                    raw: cell::string(data),
                    value,
                    column: col.map(excel_column).unwrap_or_default(),
                    row: None,
                },
            );
        }
        if blank {
            table.blank_rows += 1;
        } else if keep(schema.row_filter.as_ref(), &cells) {
            table.records.push(TableRecord {
                row: (row + 1).into(),
                cells,
                group_rows: Vec::new(),
                parts: Vec::new(),
            });
        } else {
            filtered.push((row + 1).into());
        }
    }
    report_filtered(&mut table, schema.row_filter.as_ref(), filtered);
    report_cells(&mut table, &schema.columns);
    table
}

/// Invalid cells and missing required values, one issue per column and code.
/// WF-087: rows left out of the end-of-day table, by reason. Not blocking.
fn report_excluded(table: &mut SourceTable, excluded: &[(Excluded, u32)]) {
    for (reason, code, message) in [
        (
            Excluded::SectionTotal,
            "ROW_EXCLUDED_SECTION_TOTAL",
            "dòng tổng của phần hóa đơn / trả hàng không thuộc bảng nào đang dùng.",
        ),
        (
            Excluded::PaymentGroup,
            "ROW_EXCLUDED_PAYMENT_GROUP",
            "dòng tiêu đề / tổng nhóm thanh toán không thuộc bảng nào đang dùng; chứng từ bên dưới nhận cột “Nhóm thanh toán”.",
        ),
        (
            Excluded::Other,
            "ROW_EXCLUDED_NOT_DOCUMENT",
            "dòng không phải chứng từ không đưa vào đối soát.",
        ),
    ] {
        let rows: Vec<SourceRow> = excluded
            .iter()
            .filter(|(r, _)| *r == reason)
            .map(|(_, row)| (*row).into())
            .collect();
        if !rows.is_empty() {
            let mut found = issue(code, false, None, format!("{} {message}", rows.len()));
            found.rows = rows;
            table.issues.push(found);
        }
    }
}

/// WF-088: rows the row filter left out — count and positions, never values. Not blocking.
fn report_filtered(table: &mut SourceTable, filter: Option<&RowFilter>, rows: Vec<SourceRow>) {
    table.filtered_rows = rows.len();
    let Some(filter) = filter.filter(|_| !rows.is_empty()) else {
        return;
    };
    let column = match filter {
        RowFilter::PrefixIn { column, .. } | RowFilter::HasValue { column } => column.clone(),
    };
    let mut found = issue(
        "ROW_FILTERED",
        false,
        Some(column),
        format!(
            "{} dòng không thỏa điều kiện “Chỉ giữ dòng” nên không đưa vào đối soát.",
            rows.len()
        ),
    );
    found.rows = rows;
    table.issues.push(found);
}

/// WF-087: documents under no payment group are kept with the group unknown.
fn report_unknown_groups(table: &mut SourceTable) {
    let rows: Vec<SourceRow> = table
        .records
        .iter()
        .filter(|r| {
            matches!(
                r.cells.get("payment_group").map(|c| &c.value),
                Some(CellValue::Missing)
            )
        })
        .map(|r| r.row)
        .collect();
    if !rows.is_empty() {
        let mut found = issue(
            "PAYMENT_GROUP_UNKNOWN",
            false,
            Some("payment_group".to_string()),
            format!(
                "{} chứng từ không nằm dưới nhóm thanh toán nào: “Nhóm thanh toán” để trống.",
                rows.len()
            ),
        );
        found.rows = rows;
        table.issues.push(found);
    }
}

fn report_cells(table: &mut SourceTable, columns: &[ColumnSpec]) {
    for column in columns {
        let mut invalid: BTreeMap<&'static str, Vec<SourceRow>> = BTreeMap::new();
        let mut missing = Vec::new();
        for record in &table.records {
            match record.cells.get(&column.key).map(|cell| &cell.value) {
                Some(CellValue::Invalid(code)) => invalid.entry(code).or_default().push(record.row),
                Some(CellValue::Missing) if column.required => missing.push(record.row),
                _ => {}
            }
        }
        for (code, rows) in invalid {
            let mut found = issue(
                code,
                false,
                Some(column.key.clone()),
                format!("Cột “{}”: giá trị không đúng kiểu đã khai báo.", column.key),
            );
            found.rows = rows;
            table.issues.push(found);
        }
        if !missing.is_empty() {
            let mut found = issue(
                "REQUIRED_VALUE_MISSING",
                false,
                Some(column.key.clone()),
                format!("Cột bắt buộc “{}” để trống.", column.key),
            );
            found.rows = missing;
            table.issues.push(found);
        }
    }
}

/// Identity of a record's group; `None` when a key column is empty.
#[must_use]
pub fn group_of(record: &TableRecord, group_key: &[String]) -> Option<Vec<String>> {
    group_key
        .iter()
        .map(|key| {
            record
                .cells
                .get(key)
                .and_then(|cell| cell.raw.as_ref())
                .map(|raw| raw.trim().to_uppercase())
        })
        .collect()
}

/// Whether a key is one of [`undeclared_columns`].
fn undeclared(key: &str) -> bool {
    key.starts_with('+')
}

/// CR-046 §3.2: the labelled columns of the sheet that `schema` does not
/// declare, as text columns. Only a layout with a header row can name them.
/// Their keys start with "+", which no declared key can. A second column of
/// the same header is "… (2)", so no column of the file goes unseen.
#[must_use]
pub fn undeclared_columns(range: &Range<Data>, schema: &SourceSchema) -> Vec<ColumnSpec> {
    let Layout::Header { header_row } = &schema.layout else {
        return Vec::new();
    };
    let Ok((row, places)) = header_places(range, schema, *header_row) else {
        return Vec::new();
    };
    let (Some((_, start)), Some((_, end))) = (range.start(), range.end()) else {
        return Vec::new();
    };
    let declared: HashSet<u32> = places.iter().filter_map(|(_, col)| *col).collect();
    let mut seen: BTreeMap<String, u32> = BTreeMap::new();
    let mut found = Vec::new();
    for col in start..=end {
        let Some(label) = label_at(range, row, col) else {
            continue;
        };
        let times = seen.entry(label.clone()).or_default();
        *times += 1;
        let shown = range.get_value((row, col)).and_then(cell::string);
        if declared.contains(&col) {
            continue;
        }
        let number = if *times > 1 {
            format!(" ({times})")
        } else {
            String::new()
        };
        found.push(ColumnSpec {
            key: format!("+{label}{number}"),
            label: shown.map(|shown| format!("{shown}{number}")),
            letter: Some(excel_column(col)),
            data_type: ColumnType::Text,
            required: false,
        });
    }
    found
}
