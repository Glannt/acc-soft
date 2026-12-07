//! User-defined source schemas (CR-002, ADR-012 §1, WF-072): how to read an
//! Excel file the user describes — by header label, by column letter, or with
//! the fixed `KiotViet` end-of-day preset — and the type of each column.
//!
//! Column types are declared by the user, never guessed. A cell that does not
//! fit its type is *invalid*: never turned into zero or blank.

use std::collections::{BTreeMap, HashSet};

use serde::{Deserialize, Serialize};

use crate::profile::ProfileError;

pub const MAX_COLUMNS: usize = 200;
pub const MAX_PREFIXES: usize = 50;
const MAX_NAME_CHARS: usize = 80;
const MAX_LABEL_CHARS: usize = 120;
const MAX_KEY_CHARS: usize = 40;
const MAX_CODE_CHARS: usize = 10;
/// Fixed columns of the `KIOTVIET_DAILY_REPORT` preset (ADR-012 Q-2): key,
/// label shown to the user, type. Amount keys follow the end-of-day parser.
pub const DAILY_REPORT_COLUMNS: [(&str, &str, ColumnType); 18] = [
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
];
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
    /// Describes the whole group (e.g. invoice discount): must be identical
    /// on every row of a group.
    #[serde(default)]
    pub group_value: bool,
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

/// Which table of a file with a group column a step reads (CR-004 §4.3).
/// Absent in a definition = `LINE`, as before WF-089.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "SCREAMING_SNAKE_CASE")]
pub enum TableGrain {
    /// One record per kept row of the sheet.
    #[default]
    Line,
    /// One record per group (e.g. invoice code); see [`SourceSchema::order_columns`].
    Order,
}

/// `+column` or `−column` added to a group sum.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct GroupTerm {
    pub column: String,
    #[serde(default)]
    pub negate: bool,
}

/// Allowlisted formulas of a computed column (CR-004 §4.3, P-3). No
/// free-text expression exists.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "SCREAMING_SNAKE_CASE")]
pub enum Formula {
    /// Σ `column` (a line column, Tiền / Số lượng) over the group's rows,
    /// ± group-value columns of the same type, each taken once per group.
    GroupSum {
        column: String,
        #[serde(default)]
        terms: Vec<GroupTerm>,
        /// A blank counts as 0 instead of making the value unknown.
        #[serde(default)]
        blank_as_zero: bool,
    },
    /// The payment method from group-value money columns: exactly one
    /// non-zero → that column's label in `labels`, else its name; several →
    /// [`LABEL_MANY`]; none → [`LABEL_NONE`]; an invalid cell → unknown.
    PaymentLabel {
        columns: Vec<String>,
        /// Output label per chosen column key, typed by the user (owner
        /// decision 07/12/2026). Absent in definitions saved before it.
        #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
        labels: BTreeMap<String, String>,
    },
}

/// Label of a group paid through several of the chosen columns.
pub const LABEL_MANY: &str = "Nhiều phương thức";
/// Label of a group none of the chosen columns paid.
pub const LABEL_NONE: &str = "Không có thanh toán";
pub const MAX_COMPUTED: usize = 20;
/// Longest output label of a payment column.
pub const MAX_PAYMENT_LABEL_CHARS: usize = 40;
pub const MAX_FORMULA_COLUMNS: usize = 10;

/// A column computed once per group, shown in the order table (WF-089).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ComputedColumn {
    /// Identifier, same rules as a declared column key.
    pub key: String,
    /// Name shown to the user.
    pub name: String,
    pub formula: Formula,
}

pub const MAX_COLUMN_GROUPS: usize = 20;
pub const MAX_GROUP_COLUMNS: usize = 20;

/// A named set of the schema's columns (WF-090, CR-004 §4.5, D-5), e.g.
/// "Giảm giá sản phẩm" = Giảm giá % + Giảm giá. A criterion can test it
/// with "có giá trị" / "trống" only.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ColumnGroup {
    /// Name shown to the user; also how a criterion refers to the group.
    pub name: String,
    pub columns: Vec<String>,
}

/// How group names are compared: spaces collapsed, case ignored.
#[must_use]
pub fn group_name_key(name: &str) -> String {
    name.split_whitespace()
        .collect::<Vec<_>>()
        .join(" ")
        .to_lowercase()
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
    /// Columns whose values identify a group (e.g. invoice code).
    #[serde(default)]
    pub group_key: Vec<String>,
    /// WF-089: columns computed per group (only with a group column).
    /// Absent in definitions saved before WF-089.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub computed_columns: Vec<ComputedColumn>,
    /// WF-090: named column groups. Absent in definitions saved before WF-090.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub column_groups: Vec<ColumnGroup>,
}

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

/// Labels of a `PAYMENT_LABEL`: each for a chosen column, 1–40 characters,
/// never one of the fixed outputs, and no two outputs alike (case ignored),
/// counting the column name of a column without a label.
fn validate_payment_labels(
    name: &str,
    chosen: &[String],
    labels: &BTreeMap<String, String>,
    columns: &[ColumnSpec],
    errors: &mut Vec<ProfileError>,
) {
    for key in labels.keys().filter(|k| !chosen.contains(k)) {
        errors.push(problem(
            "SCHEMA_COMPUTED_LABEL_COLUMN_UNKNOWN",
            format!("Cột tính “{name}”: nhãn cho cột “{key}” không nằm trong các cột đã chọn."),
        ));
    }
    let fixed = [LABEL_MANY.to_lowercase(), LABEL_NONE.to_lowercase()];
    let mut seen = HashSet::new();
    for key in chosen {
        let output = match labels.get(key).map(|l| l.trim()) {
            None => columns
                .iter()
                .find(|c| &c.key == key)
                .and_then(|c| c.label.as_deref())
                .map(str::trim)
                .filter(|l| !l.is_empty())
                .unwrap_or(key)
                .to_string(),
            Some(label) if label.is_empty() || label.chars().count() > MAX_PAYMENT_LABEL_CHARS => {
                errors.push(problem(
                    "SCHEMA_COMPUTED_LABEL_INVALID",
                    format!("Cột tính “{name}”: nhãn của cột “{key}” cần 1–{MAX_PAYMENT_LABEL_CHARS} ký tự."),
                ));
                continue;
            }
            Some(label) if fixed.contains(&label.to_lowercase()) => {
                errors.push(problem(
                    "SCHEMA_COMPUTED_LABEL_RESERVED",
                    format!("Cột tính “{name}”: nhãn “{label}” trùng kết quả cố định “{LABEL_MANY}” / “{LABEL_NONE}”."),
                ));
                continue;
            }
            Some(label) => label.to_string(),
        };
        if !seen.insert(output.to_lowercase()) && !labels.is_empty() {
            errors.push(problem(
                "SCHEMA_COMPUTED_LABEL_DUPLICATE",
                format!("Cột tính “{name}”: hai cột cùng ra nhãn “{output}”."),
            ));
        }
    }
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
        for key in &self.group_key {
            if !keys.contains(key.as_str()) {
                errors.push(problem(
                    "SCHEMA_GROUP_KEY_UNKNOWN",
                    format!("Cột nhóm “{key}” không có trong danh sách cột."),
                ));
            }
        }
        if self.group_key.is_empty() && self.columns.iter().any(|c| c.group_value) {
            errors.push(problem(
                "SCHEMA_GROUP_VALUE_WITHOUT_GROUP",
                "Có cột “giá trị của nhóm” nhưng chưa chọn cột nhóm.".to_string(),
            ));
        }
        self.validate_computed(&mut keys, errors);
        self.validate_groups(&keys, errors);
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

    fn validate_computed<'a>(
        &'a self,
        keys: &mut HashSet<&'a str>,
        errors: &mut Vec<ProfileError>,
    ) {
        if self.computed_columns.is_empty() {
            return;
        }
        if self.group_key.is_empty() {
            errors.push(problem(
                "SCHEMA_COMPUTED_WITHOUT_GROUP",
                "Cột tính theo đơn cần chọn cột nhóm (ví dụ mã hóa đơn).".to_string(),
            ));
        }
        if self.computed_columns.len() > MAX_COMPUTED {
            errors.push(problem(
                "SCHEMA_COMPUTED_TOO_MANY",
                format!("Tối đa {MAX_COMPUTED} cột tính."),
            ));
        }
        let columns = self.effective_columns();
        let find = |key: &str| columns.iter().find(|c| c.key == key);
        for computed in &self.computed_columns {
            let name = computed.name.trim();
            if name.is_empty() || name.chars().count() > MAX_LABEL_CHARS {
                errors.push(problem(
                    "SCHEMA_COMPUTED_NAME_INVALID",
                    format!(
                        "Cột tính “{}” cần tên 1–{MAX_LABEL_CHARS} ký tự.",
                        computed.key
                    ),
                ));
            }
            if !valid_key(&computed.key) {
                errors.push(problem(
                    "SCHEMA_COLUMN_KEY_INVALID",
                    format!(
                        "Khóa cột “{}” chỉ gồm a–z, 0–9 và _, bắt đầu bằng chữ, tối đa {MAX_KEY_CHARS} ký tự.",
                        computed.key
                    ),
                ));
            } else if !keys.insert(computed.key.as_str()) {
                errors.push(problem(
                    "SCHEMA_COLUMN_KEY_DUPLICATE",
                    format!("Khóa cột “{}” bị trùng.", computed.key),
                ));
            }
            match &computed.formula {
                Formula::GroupSum { column, terms, .. } => {
                    let line = find(column).filter(|c| {
                        !c.group_value
                            && matches!(c.data_type, ColumnType::Money | ColumnType::Quantity)
                    });
                    let Some(line) = line else {
                        errors.push(problem(
                            "SCHEMA_COMPUTED_SUM_COLUMN_INVALID",
                            format!(
                                "Cột tính “{name}”: cột cộng “{column}” cần là cột dòng hàng kiểu Tiền hoặc Số lượng."
                            ),
                        ));
                        continue;
                    };
                    let bad_term = terms.len() > MAX_FORMULA_COLUMNS
                        || terms.iter().any(|t| {
                            find(&t.column)
                                .is_none_or(|c| !c.group_value || c.data_type != line.data_type)
                        });
                    if bad_term {
                        errors.push(problem(
                            "SCHEMA_COMPUTED_TERM_INVALID",
                            format!(
                                "Cột tính “{name}”: cột cộng / trừ thêm cần là cột “giá trị của nhóm” cùng kiểu với cột “{column}”, tối đa {MAX_FORMULA_COLUMNS} cột."
                            ),
                        ));
                    }
                }
                Formula::PaymentLabel {
                    columns: chosen,
                    labels,
                } => {
                    let distinct: HashSet<&String> = chosen.iter().collect();
                    let bad = chosen.is_empty()
                        || chosen.len() > MAX_FORMULA_COLUMNS
                        || distinct.len() != chosen.len()
                        || chosen.iter().any(|key| {
                            find(key)
                                .is_none_or(|c| !c.group_value || c.data_type != ColumnType::Money)
                        });
                    if bad {
                        errors.push(problem(
                            "SCHEMA_COMPUTED_LABEL_COLUMNS_INVALID",
                            format!(
                                "Cột tính “{name}”: chọn 1–{MAX_FORMULA_COLUMNS} cột tiền khác nhau, mỗi cột là “giá trị của nhóm”."
                            ),
                        ));
                    }
                    validate_payment_labels(name, chosen, labels, &columns, errors);
                }
            }
        }
    }

    fn validate_groups(&self, keys: &HashSet<&str>, errors: &mut Vec<ProfileError>) {
        if self.column_groups.len() > MAX_COLUMN_GROUPS {
            errors.push(problem(
                "SCHEMA_COLUMN_GROUPS_TOO_MANY",
                format!("Tối đa {MAX_COLUMN_GROUPS} nhóm cột."),
            ));
        }
        let columns: HashSet<String> = self
            .effective_columns()
            .into_iter()
            .map(|c| c.key)
            .collect();
        let mut names = HashSet::new();
        for group in &self.column_groups {
            let name = group.name.trim();
            let normalized = group_name_key(name);
            if name.is_empty() || name.chars().count() > MAX_LABEL_CHARS {
                errors.push(problem(
                    "SCHEMA_COLUMN_GROUP_NAME_INVALID",
                    format!("Tên nhóm cột cần 1–{MAX_LABEL_CHARS} ký tự."),
                ));
            } else if !names.insert(normalized.clone()) {
                errors.push(problem(
                    "SCHEMA_COLUMN_GROUP_NAME_DUPLICATE",
                    format!("Tên nhóm cột “{name}” bị trùng."),
                ));
            } else if keys.contains(normalized.as_str()) {
                errors.push(problem(
                    "SCHEMA_COLUMN_GROUP_NAME_CLASHES_KEY",
                    format!("Tên nhóm cột “{name}” trùng khóa của một cột."),
                ));
            }
            if group.columns.is_empty() {
                errors.push(problem(
                    "SCHEMA_COLUMN_GROUP_EMPTY",
                    format!("Nhóm cột “{name}” chưa có cột nào."),
                ));
            } else if group.columns.len() > MAX_GROUP_COLUMNS {
                errors.push(problem(
                    "SCHEMA_COLUMN_GROUP_TOO_LARGE",
                    format!("Nhóm cột “{name}” có tối đa {MAX_GROUP_COLUMNS} cột."),
                ));
            }
            let distinct: HashSet<&String> = group.columns.iter().collect();
            if distinct.len() != group.columns.len() {
                errors.push(problem(
                    "SCHEMA_COLUMN_GROUP_COLUMN_DUPLICATE",
                    format!("Nhóm cột “{name}” có một cột chọn hai lần."),
                ));
            }
            for key in group.columns.iter().filter(|k| !columns.contains(*k)) {
                errors.push(problem(
                    "SCHEMA_COLUMN_GROUP_COLUMN_UNKNOWN",
                    format!("Nhóm cột “{name}”: cột “{key}” không có trong danh sách cột."),
                ));
            }
        }
    }

    /// WF-089: the columns of the order table — group columns and
    /// group-value columns (once per group), then the computed columns.
    /// Empty when the schema has no group column.
    #[must_use]
    pub fn order_columns(&self) -> Vec<ColumnSpec> {
        if self.group_key.is_empty() {
            return Vec::new();
        }
        let columns = self.effective_columns();
        let mut order: Vec<ColumnSpec> = columns
            .iter()
            .filter(|c| c.group_value || self.group_key.contains(&c.key))
            .map(|c| ColumnSpec {
                group_value: false,
                ..c.clone()
            })
            .collect();
        for computed in &self.computed_columns {
            let data_type = match &computed.formula {
                Formula::GroupSum { column, .. } => columns
                    .iter()
                    .find(|c| &c.key == column)
                    .map_or(ColumnType::Money, |c| c.data_type),
                Formula::PaymentLabel { .. } => ColumnType::Text,
            };
            order.push(ColumnSpec {
                key: computed.key.clone(),
                label: Some(computed.name.trim().to_string()),
                letter: None,
                data_type,
                required: false,
                group_value: false,
            });
        }
        order
    }

    /// The columns of the table a step reads.
    #[must_use]
    pub fn columns_for(&self, grain: TableGrain) -> Vec<ColumnSpec> {
        match grain {
            TableGrain::Line => self.effective_columns(),
            TableGrain::Order => self.order_columns(),
        }
    }

    /// The columns a table read through this schema has: the declared ones,
    /// or the fixed ones of the preset.
    #[must_use]
    pub fn effective_columns(&self) -> Vec<ColumnSpec> {
        if !matches!(self.layout, Layout::KiotvietDailyReport) {
            return self.columns.clone();
        }
        DAILY_REPORT_COLUMNS
            .iter()
            .map(|(key, label, data_type)| ColumnSpec {
                key: (*key).to_string(),
                label: Some((*label).to_string()),
                letter: None,
                data_type: *data_type,
                required: false,
                group_value: false,
            })
            .collect()
    }

    /// The declared column with `key`.
    #[must_use]
    pub fn column(&self, key: &str) -> Option<&ColumnSpec> {
        self.columns.iter().find(|column| column.key == key)
    }
}
