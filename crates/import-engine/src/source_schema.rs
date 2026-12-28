//! User-defined source schemas (CR-002, ADR-012 §1, WF-072): how to read an
//! Excel file the user describes — by header label, by column letter, or with
//! the fixed `KiotViet` end-of-day preset — and the type of each column.
//!
//! Column types are declared by the user, never guessed. A cell that does not
//! fit its type is *invalid*: never turned into zero or blank.

use std::collections::HashSet;

use serde::{Deserialize, Serialize};

use crate::profile::ProfileError;

pub const MAX_COLUMNS: usize = 200;
pub const MAX_PREFIXES: usize = 50;
const MAX_NAME_CHARS: usize = 80;
const MAX_LABEL_CHARS: usize = 120;
const MAX_KEY_CHARS: usize = 40;
const MAX_CODE_CHARS: usize = 10;
/// CR-046 §3.2: the day an end-of-day report is of, the same on every row.
pub const SALE_DATE: &str = "sale_date";
/// Fixed columns of the `KIOTVIET_DAILY_REPORT` preset (ADR-012 Q-2): key,
/// label shown to the user, type. Amount keys follow the end-of-day parser.
pub const DAILY_REPORT_COLUMNS: [(&str, &str, ColumnType); 20] = [
    ("record_type", "Loại dòng", ColumnType::Code),
    ("payment_method", "Phương thức thanh toán", ColumnType::Code),
    ("document_code", "Mã chứng từ", ColumnType::Code),
    ("document_count", "Số chứng từ", ColumnType::Quantity),
    ("quantity", "Số lượng", ColumnType::Quantity),
    ("gross_amount", "Tổng tiền hàng", ColumnType::Money),
    ("discount_amount", "Giảm giá", ColumnType::Money),
    ("net_revenue_amount", "Doanh thu", ColumnType::Money),
    ("other_income_amount", "Thu khác", ColumnType::Money),
    ("vat_amount", "VAT", ColumnType::Money),
    ("rounding_amount", "Làm tròn", ColumnType::Money),
    ("return_fee_amount", "Phí trả hàng", ColumnType::Money),
    ("paid_amount", "Thực thu", ColumnType::Money),
    ("debt_amount", "Ghi nợ", ColumnType::Money),
    ("customer_name", "Khách hàng", ColumnType::Text),
    ("staff_name", "Nhân viên", ColumnType::Text),
    ("document_time", "Thời gian", ColumnType::DateTime),
    // WF-087: the payment group (TM / CK / Ví / Thẻ / Khác) a document sits under.
    ("payment_group", "Nhóm thanh toán", ColumnType::Text),
    // CR-028: the Excel row of that heading, to find it in the report.
    (
        "payment_group_row",
        "Dòng nhóm thanh toán (Excel)",
        ColumnType::Code,
    ),
    (SALE_DATE, "Ngày bán", ColumnType::DateTime),
];
/// CR-038 §3.1: columns of every total table of the preset (section totals,
/// payment methods, payment accounts), so tables can be merged or split.
pub const DAILY_TOTAL_COLUMNS: [(&str, &str, ColumnType); 16] = [
    ("record_type", "Loại dòng", ColumnType::Code),
    ("section", "Phần", ColumnType::Text),
    ("payment_method", "Phương thức thanh toán", ColumnType::Code),
    ("label", "Nhãn", ColumnType::Text),
    ("document_count", "Số chứng từ", ColumnType::Quantity),
    ("quantity", "Số lượng", ColumnType::Quantity),
    ("gross_amount", "Tổng tiền hàng", ColumnType::Money),
    ("discount_amount", "Giảm giá", ColumnType::Money),
    ("net_revenue_amount", "Doanh thu", ColumnType::Money),
    ("other_income_amount", "Thu khác", ColumnType::Money),
    ("vat_amount", "VAT", ColumnType::Money),
    ("rounding_amount", "Làm tròn", ColumnType::Money),
    ("return_fee_amount", "Phí trả hàng", ColumnType::Money),
    ("paid_amount", "Thực thu", ColumnType::Money),
    ("debt_amount", "Ghi nợ", ColumnType::Money),
    (SALE_DATE, "Ngày bán", ColumnType::DateTime),
];
/// Key of the preset's table of documents.
pub const DOCUMENTS_TABLE: &str = "documents";
/// Key of the one table of a schema with declared columns.
pub const MAIN_TABLE: &str = "main";
/// Most tables a preset schema may declare.
pub const MAX_TABLES: usize = 8;

/// CR-038: kind of a total row of the end-of-day report.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(rename_all = "SCREAMING_SNAKE_CASE")]
pub enum TotalKind {
    /// `Hóa đơn: N`, `Trả hàng: N`.
    SectionTotal,
    /// A payment method's total (`TM`, `CK`, `Ví`, `Thẻ`, `Khác`).
    PaymentMethod,
    /// A total under a payment method (a bank account, a wallet).
    PaymentAccount,
}

impl TotalKind {
    #[must_use]
    pub fn code(self) -> &'static str {
        match self {
            Self::SectionTotal => "SECTION_TOTAL",
            Self::PaymentMethod => "PAYMENT_METHOD",
            Self::PaymentAccount => "PAYMENT_ACCOUNT",
        }
    }
}

/// CR-038: part of the end-of-day report.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(rename_all = "SCREAMING_SNAKE_CASE")]
pub enum Section {
    Invoice,
    Return,
}

impl Section {
    #[must_use]
    pub fn label(self) -> &'static str {
        match self {
            Self::Invoice => "Hóa đơn",
            Self::Return => "Trả hàng",
        }
    }
}

/// CR-038: rows of one kind in one section.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize, Deserialize)]
pub struct RowGroup {
    pub kind: TotalKind,
    pub section: Section,
}

const fn group(kind: TotalKind, section: Section) -> RowGroup {
    RowGroup { kind, section }
}

fn yes() -> bool {
    true
}

/// CR-038: one table of the preset. `documents` has no row groups; a total
/// table has the row groups it holds.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct TableSpec {
    pub key: String,
    pub name: String,
    #[serde(default = "yes")]
    pub enabled: bool,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub rows: Vec<RowGroup>,
    /// Column keys turned off.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub off: Vec<String>,
}

/// The preset's tables when a schema names none (CR-038 §3.1).
#[must_use]
pub fn default_daily_tables() -> Vec<TableSpec> {
    use Section::{Invoice, Return};
    use TotalKind::{PaymentAccount, PaymentMethod, SectionTotal};
    let table = |key: &str, name: &str, rows: Vec<RowGroup>| TableSpec {
        key: key.to_string(),
        name: name.to_string(),
        enabled: true,
        rows,
        off: Vec::new(),
    };
    vec![
        table(DOCUMENTS_TABLE, "Chứng từ", Vec::new()),
        table(
            "section_totals",
            "Tổng toàn bộ",
            vec![group(SectionTotal, Invoice)],
        ),
        table(
            "payment_totals",
            "Tổng theo phương thức · Hóa đơn",
            vec![
                group(PaymentMethod, Invoice),
                group(PaymentAccount, Invoice),
            ],
        ),
        table(
            "return_payment_totals",
            "Tổng theo phương thức · Trả hàng",
            vec![
                group(SectionTotal, Return),
                group(PaymentMethod, Return),
                group(PaymentAccount, Return),
            ],
        ),
    ]
}

/// The columns and rows of one table a schema reads.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TableColumns {
    pub key: String,
    pub name: String,
    pub columns: Vec<ColumnSpec>,
    /// Row groups of a total table; empty for the others.
    pub rows: Vec<RowGroup>,
}

fn fixed_columns(fixed: &[(&str, &str, ColumnType)], off: &[String]) -> Vec<ColumnSpec> {
    fixed
        .iter()
        .filter(|(key, _, _)| !off.iter().any(|o| o == key))
        .map(|(key, label, data_type)| ColumnSpec {
            key: (*key).to_string(),
            label: Some((*label).to_string()),
            letter: None,
            data_type: *data_type,
            required: false,
        })
        .collect()
}

/// Last row searched for a header row when none is given.
pub const HEADER_SEARCH_ROWS: u32 = 20;

/// Which worksheet to read.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "SCREAMING_SNAKE_CASE")]
pub enum SheetSelector {
    First,
    Named { name: String },
}

/// How columns are found.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "SCREAMING_SNAKE_CASE")]
pub enum Layout {
    /// One header row; each column is matched by its label. `header_row` is
    /// 1-based; `None` = the first row (of the first 20) holding every
    /// required label.
    Header { header_row: Option<u32> },
    /// Each column is a letter; data starts at `first_data_row` (1-based).
    Position { first_data_row: u32 },
    /// The `KiotViet` end-of-day report, read by the proven built-in parser
    /// (Q-2). Its columns are fixed by the preset.
    KiotvietDailyReport,
}

/// Declared type of a column.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "SCREAMING_SNAKE_CASE")]
pub enum ColumnType {
    Text,
    /// An identifier such as an invoice code (compared as text).
    Code,
    /// Whole VND (ADR-005, scale 0).
    Money,
    /// Exact decimal kept as text.
    Quantity,
    /// Exact decimal kept as text.
    Percent,
    DateTime,
}

impl ColumnType {
    #[must_use]
    pub fn is_numeric(self) -> bool {
        matches!(self, Self::Money | Self::Quantity | Self::Percent)
    }
}

/// One declared column.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ColumnSpec {
    /// Identifier used by reconcile/check definitions (`a-z`, `0-9`, `_`).
    pub key: String,
    /// Header label (`HEADER` layout).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub label: Option<String>,
    /// Column letter (`POSITION` layout).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub letter: Option<String>,
    #[serde(rename = "type")]
    pub data_type: ColumnType,
    #[serde(default)]
    pub required: bool,
}

/// Rows to keep (allowlisted). Rows left out are counted, never hidden.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "SCREAMING_SNAKE_CASE")]
pub enum RowFilter {
    /// Keep rows whose `column` starts with one of `prefixes` (case-insensitive).
    PrefixIn {
        column: String,
        prefixes: Vec<String>,
    },
    /// Keep rows where `column` has a value.
    HasValue { column: String },
}

/// A user-defined Excel source.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct SourceSchema {
    pub name: String,
    /// User-typed short code, e.g. `HDCT`.
    pub code: String,
    pub sheet: SheetSelector,
    pub layout: Layout,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub row_filter: Option<RowFilter>,
    #[serde(default)]
    pub columns: Vec<ColumnSpec>,
    /// CR-038: the preset's tables; `None` = [`default_daily_tables`].
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub tables: Option<Vec<TableSpec>>,
    /// CR-038 (owner, 15/12/2026): the payment-method labels the report
    /// prints in its code column; `None` = [`DEFAULT_PAYMENT_METHODS`].
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub payment_methods: Option<Vec<String>>,
}

/// Payment-method labels `KiotViet` prints by default.
pub const DEFAULT_PAYMENT_METHODS: [&str; 5] = ["TM", "CK", "Ví", "Thẻ", "Khác"];
/// Most payment-method labels one schema lists, and their length.
pub const MAX_PAYMENT_METHODS: usize = 20;
pub const MAX_PAYMENT_METHOD_CHARS: usize = 40;

fn problem(code: &'static str, message: String) -> ProfileError {
    ProfileError::new(code, message)
}

fn valid_key(key: &str) -> bool {
    !key.is_empty()
        && key.len() <= MAX_KEY_CHARS
        && key.starts_with(|c: char| c.is_ascii_lowercase())
        && key
            .chars()
            .all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == '_')
}

/// `A`..`XFD` → 0-based index.
#[must_use]
pub fn column_index(letter: &str) -> Option<u32> {
    if letter.is_empty() || letter.len() > 3 || !letter.chars().all(|c| c.is_ascii_uppercase()) {
        return None;
    }
    let mut index: u32 = 0;
    for c in letter.chars() {
        index = index * 26 + (u32::from(c) - u32::from('A') + 1);
    }
    (index <= 16_384).then(|| index - 1)
}

impl SourceSchema {
    /// Checks the schema.
    ///
    /// # Errors
    ///
    /// Every problem found, each with a stable code.
    pub fn validate(&self) -> Result<(), Vec<ProfileError>> {
        let mut errors = Vec::new();
        let name = self.name.trim();
        if name.is_empty() || name.chars().count() > MAX_NAME_CHARS {
            errors.push(problem(
                "SCHEMA_NAME_INVALID",
                format!("Tên tệp cần 1–{MAX_NAME_CHARS} ký tự."),
            ));
        }
        let code_ok = !self.code.is_empty()
            && self.code.chars().count() <= MAX_CODE_CHARS
            && self
                .code
                .chars()
                .all(|c| c.is_ascii_uppercase() || c.is_ascii_digit());
        if !code_ok {
            errors.push(problem(
                "SCHEMA_CODE_INVALID",
                format!(
                    "Mã “{}” chỉ gồm chữ in hoa A–Z và số, tối đa {MAX_CODE_CHARS} ký tự.",
                    self.code
                ),
            ));
        }
        if let SheetSelector::Named { name } = &self.sheet {
            if name.trim().is_empty() {
                errors.push(problem(
                    "SCHEMA_SHEET_INVALID",
                    "Chưa ghi tên trang tính.".to_string(),
                ));
            }
        }
        match &self.layout {
            Layout::Header {
                header_row: Some(0),
            }
            | Layout::Position { first_data_row: 0 } => {
                errors.push(problem(
                    "SCHEMA_ROW_INVALID",
                    "Số dòng bắt đầu từ 1.".to_string(),
                ));
            }
            _ => {}
        }
        let preset = matches!(self.layout, Layout::KiotvietDailyReport);
        if preset {
            if !self.columns.is_empty() {
                errors.push(problem(
                    "SCHEMA_PRESET_COLUMNS",
                    "Cách đọc sẵn “Báo cáo cuối ngày KiotViet” đã có cột cố định; không khai báo thêm cột."
                        .to_string(),
                ));
            }
        } else if self.columns.is_empty() {
            errors.push(problem(
                "SCHEMA_NO_COLUMNS",
                "Chưa khai báo cột nào.".to_string(),
            ));
        }
        if self.columns.len() > MAX_COLUMNS {
            errors.push(problem(
                "SCHEMA_TOO_MANY_COLUMNS",
                format!("Tối đa {MAX_COLUMNS} cột."),
            ));
        }
        self.validate_columns(&mut errors);
        self.validate_tables(&mut errors);
        self.validate_payment_methods(&mut errors);
        if errors.is_empty() {
            Ok(())
        } else {
            Err(errors)
        }
    }

    fn validate_columns(&self, errors: &mut Vec<ProfileError>) {
        let mut keys: HashSet<&str> = HashSet::new();
        if matches!(self.layout, Layout::KiotvietDailyReport) {
            keys.extend(DAILY_REPORT_COLUMNS.iter().map(|(key, _, _)| *key));
        }
        let mut places: HashSet<String> = HashSet::new();
        for column in &self.columns {
            if !valid_key(&column.key) {
                errors.push(problem(
                    "SCHEMA_COLUMN_KEY_INVALID",
                    format!(
                        "Khóa cột “{}” chỉ gồm a–z, 0–9 và _, bắt đầu bằng chữ, tối đa {MAX_KEY_CHARS} ký tự.",
                        column.key
                    ),
                ));
            } else if !keys.insert(column.key.as_str()) {
                errors.push(problem(
                    "SCHEMA_COLUMN_KEY_DUPLICATE",
                    format!("Khóa cột “{}” bị trùng.", column.key),
                ));
            }
            let place = match &self.layout {
                Layout::Header { .. } => match column.label.as_deref().map(str::trim) {
                    Some(label)
                        if !label.is_empty() && label.chars().count() <= MAX_LABEL_CHARS =>
                    {
                        Some(format!("label:{}", label.to_lowercase()))
                    }
                    _ => {
                        errors.push(problem(
                            "SCHEMA_COLUMN_LABEL_MISSING",
                            format!("Cột “{}” chưa có tên cột trong tệp.", column.key),
                        ));
                        None
                    }
                },
                Layout::Position { .. } => match column.letter.as_deref() {
                    Some(letter) if column_index(letter).is_some() => {
                        Some(format!("letter:{letter}"))
                    }
                    _ => {
                        errors.push(problem(
                            "SCHEMA_COLUMN_LETTER_INVALID",
                            format!("Cột “{}” cần chữ cột từ A tới XFD.", column.key),
                        ));
                        None
                    }
                },
                Layout::KiotvietDailyReport => None,
            };
            if let Some(place) = place {
                if !places.insert(place) {
                    errors.push(problem(
                        "SCHEMA_COLUMN_PLACE_DUPLICATE",
                        format!("Cột “{}” đọc trùng chỗ với một cột khác.", column.key),
                    ));
                }
            }
        }
        if let Some(filter) = &self.row_filter {
            let (column, prefixes) = match filter {
                RowFilter::PrefixIn { column, prefixes } => (column, Some(prefixes)),
                RowFilter::HasValue { column } => (column, None),
            };
            if !keys.contains(column.as_str()) {
                errors.push(problem(
                    "SCHEMA_FILTER_COLUMN_UNKNOWN",
                    format!("Cột lọc dòng “{column}” không có trong danh sách cột."),
                ));
            }
            if let Some(prefixes) = prefixes {
                if prefixes.is_empty()
                    || prefixes.len() > MAX_PREFIXES
                    || prefixes.iter().any(|p| p.trim().is_empty())
                {
                    errors.push(problem(
                        "SCHEMA_FILTER_PREFIXES_INVALID",
                        format!("Lọc dòng cần 1–{MAX_PREFIXES} tiền tố, không để trống."),
                    ));
                }
            }
        }
    }

    /// The payment-method labels the preset reads (CR-038).
    #[must_use]
    pub fn payment_methods(&self) -> Vec<String> {
        self.payment_methods.clone().unwrap_or_else(|| {
            DEFAULT_PAYMENT_METHODS
                .iter()
                .map(|m| (*m).to_string())
                .collect()
        })
    }

    fn validate_payment_methods(&self, errors: &mut Vec<ProfileError>) {
        let Some(methods) = &self.payment_methods else {
            return;
        };
        if !matches!(self.layout, Layout::KiotvietDailyReport) {
            errors.push(problem(
                "SCHEMA_PAYMENT_METHODS_NOT_PRESET",
                "Chỉ “Báo cáo cuối ngày KiotViet” mới có danh sách phương thức thanh toán."
                    .to_string(),
            ));
            return;
        }
        if methods.is_empty() || methods.len() > MAX_PAYMENT_METHODS {
            errors.push(problem(
                "SCHEMA_PAYMENT_METHODS_COUNT",
                format!("Khai từ 1 tới {MAX_PAYMENT_METHODS} phương thức thanh toán."),
            ));
        }
        let mut seen = std::collections::BTreeSet::new();
        for method in methods {
            let ok = !method.is_empty()
                && method.trim() == method
                && method.chars().count() <= MAX_PAYMENT_METHOD_CHARS
                // A section total row, never a method.
                && !method.starts_with("Hóa đơn")
                && !method.starts_with("Trả hàng");
            if !ok || !seen.insert(method.as_str()) {
                errors.push(problem(
                    "SCHEMA_PAYMENT_METHOD_INVALID",
                    format!(
                        "Phương thức “{method}”: 1–{MAX_PAYMENT_METHOD_CHARS} ký tự, không trùng, không bắt đầu bằng “Hóa đơn” / “Trả hàng”."
                    ),
                ));
            }
        }
    }

    fn validate_tables(&self, errors: &mut Vec<ProfileError>) {
        let Some(tables) = &self.tables else {
            return;
        };
        if !matches!(self.layout, Layout::KiotvietDailyReport) {
            errors.push(problem(
                "SCHEMA_TABLES_NOT_PRESET",
                "Chỉ cách đọc sẵn “Báo cáo cuối ngày KiotViet” mới có nhiều bảng.".to_string(),
            ));
            return;
        }
        if tables.is_empty() || tables.len() > MAX_TABLES {
            errors.push(problem(
                "SCHEMA_TABLES_COUNT",
                format!("Báo cáo có từ 1 tới {MAX_TABLES} bảng."),
            ));
        }
        if !tables.iter().any(|t| t.enabled) {
            errors.push(problem(
                "SCHEMA_TABLES_ALL_OFF",
                "Phải dùng ít nhất một bảng.".to_string(),
            ));
        }
        if tables.iter().filter(|t| t.key == DOCUMENTS_TABLE).count() != 1 {
            errors.push(problem(
                "SCHEMA_TABLE_DOCUMENTS",
                "Báo cáo có đúng một bảng Chứng từ.".to_string(),
            ));
        }
        let mut keys = HashSet::new();
        for table in tables {
            let name = table.name.trim();
            if !valid_key(&table.key) || !keys.insert(table.key.as_str()) {
                errors.push(problem(
                    "SCHEMA_TABLE_KEY_INVALID",
                    format!("Khóa bảng “{}” không hợp lệ hoặc bị trùng.", table.key),
                ));
            }
            if name.is_empty() || name.chars().count() > MAX_NAME_CHARS {
                errors.push(problem(
                    "SCHEMA_TABLE_NAME_INVALID",
                    format!("Tên bảng có 1–{MAX_NAME_CHARS} ký tự."),
                ));
            }
            let documents = table.key == DOCUMENTS_TABLE;
            let fixed: &[(&str, &str, ColumnType)] = if documents {
                &DAILY_REPORT_COLUMNS
            } else {
                &DAILY_TOTAL_COLUMNS
            };
            if documents != table.rows.is_empty() {
                errors.push(problem(
                    "SCHEMA_TABLE_ROWS_INVALID",
                    format!(
                        "Bảng “{name}”: {}",
                        if documents {
                            "bảng Chứng từ không chọn nhóm dòng."
                        } else {
                            "chọn ít nhất một nhóm dòng."
                        }
                    ),
                ));
            }
            if let Some(key) = table
                .off
                .iter()
                .find(|key| !fixed.iter().any(|(k, _, _)| k == key))
            {
                errors.push(problem(
                    "SCHEMA_TABLE_COLUMN_UNKNOWN",
                    format!("Bảng “{name}” không có cột “{key}”."),
                ));
            } else if fixed_columns(fixed, &table.off).is_empty() {
                errors.push(problem(
                    "SCHEMA_TABLE_NO_COLUMNS",
                    format!("Bảng “{name}” phải còn ít nhất một cột."),
                ));
            }
        }
    }

    /// CR-038: the tables read through this schema, enabled ones in order.
    /// A schema with declared columns has one, [`MAIN_TABLE`].
    #[must_use]
    pub fn tables(&self) -> Vec<TableColumns> {
        if !matches!(self.layout, Layout::KiotvietDailyReport) {
            return vec![TableColumns {
                key: MAIN_TABLE.to_string(),
                name: "Bảng chính".to_string(),
                columns: self.columns.clone(),
                rows: Vec::new(),
            }];
        }
        self.tables
            .clone()
            .unwrap_or_else(default_daily_tables)
            .into_iter()
            .filter(|t| t.enabled)
            .map(|t| {
                let fixed: &[(&str, &str, ColumnType)] = if t.key == DOCUMENTS_TABLE {
                    &DAILY_REPORT_COLUMNS
                } else {
                    &DAILY_TOTAL_COLUMNS
                };
                TableColumns {
                    columns: fixed_columns(fixed, &t.off),
                    key: t.key,
                    name: t.name,
                    rows: t.rows,
                }
            })
            .collect()
    }

    /// The columns of the first table read through this schema: the
    /// declared ones, or those of the preset's first enabled table.
    #[must_use]
    pub fn effective_columns(&self) -> Vec<ColumnSpec> {
        self.tables()
            .into_iter()
            .next()
            .map(|t| t.columns)
            .unwrap_or_default()
    }

    /// The declared column with `key`.
    #[must_use]
    pub fn column(&self, key: &str) -> Option<&ColumnSpec> {
        self.columns.iter().find(|column| column.key == key)
    }
}
