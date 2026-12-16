//! Source profiles: where each field of a `KiotViet` export is read from
//! (WF-003, DATA-001/006).
//!
//! A profile is data, not code. The built-in profiles reproduce the mapping
//! verified against the real exports; the user can save new versions when
//! `KiotViet` changes its layout (see [`crate::profile_store`]).
//!
//! - The end-of-day report has no usable header for its amount columns, so
//!   its profile names **column letters** and, for each, a header label that
//!   must sit at a given cell. The label check turns a silently shifted
//!   column into a validation error.
//! - The invoice-detail export has one header row, so its profile maps each
//!   field to a **header label**.

use std::collections::{BTreeMap, HashMap, HashSet};

use serde::{Deserialize, Serialize};

use crate::validation::excel_column;

/// Last Excel column (`XFD`), zero-based.
const MAX_COLUMN: u32 = 16_383;
const MAX_LABEL_CHARS: usize = 80;

/// Why a profile cannot be used. `code` is stable; `message` is Vietnamese.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct ProfileError {
    pub code: &'static str,
    pub message: String,
}

impl ProfileError {
    #[must_use]
    pub fn new(code: &'static str, message: String) -> Self {
        Self { code, message }
    }
}

/// Zero-based index of an Excel column letter (`"A"` → 0). Case-insensitive.
#[must_use]
pub fn column_index(letters: &str) -> Option<u32> {
    let letters = letters.trim();
    if letters.is_empty() || letters.len() > 3 {
        return None;
    }
    let mut value: u32 = 0;
    for ch in letters.chars() {
        if !ch.is_ascii_alphabetic() {
            return None;
        }
        let digit = u32::from(ch.to_ascii_uppercase()) - u32::from('A') + 1;
        value = value * 26 + digit;
    }
    let index = value - 1;
    (index <= MAX_COLUMN).then_some(index)
}

fn check_label(label: &str, what: &str, errors: &mut Vec<ProfileError>) {
    let trimmed = label.trim();
    if trimmed.is_empty() {
        errors.push(ProfileError::new(
            "PROFILE_LABEL_BLANK",
            format!("Tiêu đề của {what} đang để trống."),
        ));
    } else if trimmed.chars().count() > MAX_LABEL_CHARS {
        errors.push(ProfileError::new(
            "PROFILE_LABEL_TOO_LONG",
            format!("Tiêu đề của {what} dài quá {MAX_LABEL_CHARS} ký tự."),
        ));
    }
}

fn check_column(letters: &str, what: &str, errors: &mut Vec<ProfileError>) -> Option<u32> {
    let index = column_index(letters);
    if index.is_none() {
        errors.push(ProfileError::new(
            "PROFILE_COLUMN_INVALID",
            format!("Cột “{letters}” của {what} không phải ký hiệu cột Excel (A, B, …, XFD)."),
        ));
    }
    index
}

// ---------------------------------------------------------------------------
// End-of-day report
// ---------------------------------------------------------------------------

/// A value read from the end-of-day report.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum DailyField {
    Gross,
    Discount,
    NetRevenue,
    OtherIncome,
    Vat,
    Rounding,
    ReturnFee,
    Paid,
    Debt,
    /// Quantity on a per-document row (`HD…`, `CHHD…`, `TH…`).
    QuantityDetail,
    /// Quantity on a subtotal row; may list several columns, first non-empty wins.
    QuantityAggregate,
    /// Customer name on a document row (`Khách hàng`).
    Customer,
    /// Staff who made the document (`Nhân viên`).
    Staff,
    /// Date and time of a document row. Shares its column with the subtotal
    /// quantity: document rows keep the time there, subtotal rows the quantity.
    DocumentTime,
}

impl DailyField {
    pub const ALL: [Self; 14] = [
        Self::Gross,
        Self::Discount,
        Self::NetRevenue,
        Self::OtherIncome,
        Self::Vat,
        Self::Rounding,
        Self::ReturnFee,
        Self::Paid,
        Self::Debt,
        Self::QuantityDetail,
        Self::QuantityAggregate,
        Self::Customer,
        Self::Staff,
        Self::DocumentTime,
    ];

    /// Fields the audit rules read; a profile without them is refused.
    pub const REQUIRED: [Self; 5] = [
        Self::Gross,
        Self::Discount,
        Self::NetRevenue,
        Self::OtherIncome,
        Self::Paid,
    ];

    /// Money columns, in report order.
    pub const AMOUNTS: [Self; 9] = [
        Self::Gross,
        Self::Discount,
        Self::NetRevenue,
        Self::OtherIncome,
        Self::Vat,
        Self::Rounding,
        Self::ReturnFee,
        Self::Paid,
        Self::Debt,
    ];

    #[must_use]
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Gross => "gross",
            Self::Discount => "discount",
            Self::NetRevenue => "net_revenue",
            Self::OtherIncome => "other_income",
            Self::Vat => "vat",
            Self::Rounding => "rounding",
            Self::ReturnFee => "return_fee",
            Self::Paid => "paid",
            Self::Debt => "debt",
            Self::QuantityDetail => "quantity_detail",
            Self::QuantityAggregate => "quantity_aggregate",
            Self::Customer => "customer",
            Self::Staff => "staff",
            Self::DocumentTime => "document_time",
        }
    }

    /// Vietnamese name shown to the accountant.
    #[must_use]
    pub fn label(self) -> &'static str {
        match self {
            Self::Gross => "Tổng tiền hàng",
            Self::Discount => "Giảm giá",
            Self::NetRevenue => "Doanh thu",
            Self::OtherIncome => "Thu khác",
            Self::Vat => "VAT",
            Self::Rounding => "Làm tròn",
            Self::ReturnFee => "Phí trả hàng",
            Self::Paid => "Thực thu",
            Self::Debt => "Ghi nợ",
            Self::QuantityDetail => "SL (dòng chứng từ)",
            Self::QuantityAggregate => "SL (dòng tổng)",
            Self::Customer => "Khách hàng",
            Self::Staff => "Nhân viên",
            Self::DocumentTime => "Thời gian chứng từ",
        }
    }

    /// Plain-language meaning for the settings screen.
    #[must_use]
    pub fn description(self) -> &'static str {
        match self {
            Self::Gross => "Tiền hàng trước giảm giá.",
            Self::Discount => "Giảm giá trên tổng hóa đơn (số âm).",
            Self::NetRevenue => "Tiền hàng sau giảm giá.",
            Self::OtherIncome => "Phụ thu, thường là phí ship.",
            Self::Vat => "Thuế VAT.",
            Self::Rounding => "Số tiền làm tròn.",
            Self::ReturnFee => "Phí trả hàng.",
            Self::Paid => "Tiền khách đã thực trả.",
            Self::Debt => "Tiền còn nợ.",
            Self::QuantityDetail => "Số lượng trên dòng của từng hóa đơn / đơn trả.",
            Self::QuantityAggregate => {
                "Số lượng trên dòng tổng (vd. “Hóa đơn: 301”). Có thể khai nhiều cột, ô có số đầu tiên được dùng."
            }
            Self::Customer => "Tên khách hàng của hóa đơn / đơn trả (để ghép đơn bán với đơn trả).",
            Self::Staff => "Nhân viên ra đơn (để ghép đơn bán với đơn trả).",
            Self::DocumentTime => {
                "Giờ của hóa đơn / đơn trả. Cùng cột với số lượng dòng tổng: dòng hóa đơn chứa giờ, dòng tổng chứa số lượng."
            }
        }
    }

    #[must_use]
    pub fn is_required(self) -> bool {
        Self::REQUIRED.contains(&self)
    }
}

/// A header label expected at a given column of the header rows.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct HeaderAnchor {
    pub label: String,
    /// Excel letter of the header cell; may differ from the data column
    /// because the export merges header cells.
    pub column: String,
}

/// Where one field is read.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct DailyColumn {
    pub field: DailyField,
    /// Excel letter of the data column.
    pub column: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub header: Option<HeaderAnchor>,
}

/// Mapping of the end-of-day report, as stored (`mapping_profile.definition_json`).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct DailyProfile {
    /// Label that marks the header row (`Mã chứng từ`), read in `code_column`.
    pub header_label: String,
    /// Excel letter of the document-code column; also holds the metadata labels.
    pub code_column: String,
    pub columns: Vec<DailyColumn>,
}

fn anchored(field: DailyField, column: &str, label: &str, header_column: &str) -> DailyColumn {
    DailyColumn {
        field,
        column: column.to_string(),
        header: Some(HeaderAnchor {
            label: label.to_string(),
            column: header_column.to_string(),
        }),
    }
}

impl Default for DailyProfile {
    /// The layout verified on `BAO CAO CUOI NGAY 3.12.26.xls`. Header labels
    /// sit one column left of their data for `SL` and `Tổng tiền hàng`, and
    /// one column right for `Ghi nợ` (merged header cells).
    fn default() -> Self {
        let plain = |field, column: &str| DailyColumn {
            field,
            column: column.to_string(),
            header: None,
        };
        Self {
            header_label: "Mã chứng từ".to_string(),
            code_column: "B".to_string(),
            columns: vec![
                anchored(DailyField::Gross, "M", "Tổng tiền hàng", "L"),
                anchored(DailyField::Discount, "N", "Giảm giá", "N"),
                anchored(DailyField::NetRevenue, "P", "Doanh thu", "P"),
                anchored(DailyField::OtherIncome, "Q", "Thu khác", "Q"),
                anchored(DailyField::Vat, "R", "VAT", "R"),
                anchored(DailyField::Rounding, "S", "Làm tròn", "S"),
                anchored(DailyField::ReturnFee, "T", "Phí trả hàng", "T"),
                anchored(DailyField::Paid, "U", "Thực thu", "U"),
                anchored(DailyField::Debt, "V", "Ghi nợ", "W"),
                anchored(DailyField::QuantityDetail, "K", "SL", "J"),
                plain(DailyField::QuantityAggregate, "H"),
                plain(DailyField::QuantityAggregate, "I"),
                // Added by migration 0005 (RT01 pairs sales and returns).
                anchored(DailyField::Customer, "C", "Khách hàng", "C"),
                anchored(DailyField::Staff, "D", "Nhân viên", "D"),
                anchored(DailyField::DocumentTime, "H", "Thời gian", "G"),
            ],
        }
    }
}

impl DailyProfile {
    /// The `KiotViet` end-of-day layout headed "Mã giao dịch" (CR-038,
    /// `EndOfDayDocument(1).xls`): one header row, data under its label, no
    /// customer, staff, gross, discount, paid or debt column.
    #[must_use]
    pub fn transaction_code() -> Self {
        let same = |field, column: &str, label: &str| anchored(field, column, label, column);
        Self {
            header_label: "Mã giao dịch".to_string(),
            code_column: "B".to_string(),
            columns: vec![
                same(DailyField::DocumentTime, "C", "Thời gian"),
                same(DailyField::QuantityDetail, "E", "SL"),
                DailyColumn {
                    field: DailyField::QuantityAggregate,
                    column: "E".to_string(),
                    header: None,
                },
                same(DailyField::NetRevenue, "G", "Doanh thu"),
                same(DailyField::OtherIncome, "H", "Thu khác"),
                same(DailyField::Vat, "I", "VAT"),
                same(DailyField::Rounding, "J", "Làm tròn"),
                same(DailyField::ReturnFee, "K", "Phí trả hàng"),
            ],
        }
    }
}

/// A header label check resolved to indexes.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Anchor {
    pub field: DailyField,
    pub data_column: u32,
    pub header_column: u32,
    pub label: String,
}

/// A validated [`DailyProfile`] with zero-based column indexes.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DailyLayout {
    pub header_label: String,
    pub code_column: u32,
    columns: BTreeMap<DailyField, Vec<u32>>,
    pub anchors: Vec<Anchor>,
}

impl DailyLayout {
    /// The built-in layout (version 1).
    ///
    /// # Panics
    ///
    /// Never in practice: the default profile is covered by tests.
    #[must_use]
    pub fn builtin() -> Self {
        DailyProfile::default()
            .validate()
            .expect("the built-in daily profile is valid")
    }

    /// The built-in end-of-day layouts (CR-038 §3.0), tried in order: stable
    /// id and layout. The first whose header row and header labels match a
    /// sheet reads it.
    ///
    /// # Panics
    ///
    /// Never in practice: both profiles are covered by tests.
    #[must_use]
    pub fn builtins() -> Vec<(&'static str, Self)> {
        vec![
            ("KV_EOD_DOCUMENT_CODE", Self::builtin()),
            (
                "KV_EOD_TRANSACTION_CODE",
                DailyProfile::transaction_code()
                    .validate_requiring(&[DailyField::NetRevenue])
                    .expect("the transaction-code daily profile is valid"),
            ),
        ]
    }

    /// First column of `field`, if mapped.
    #[must_use]
    pub fn column(&self, field: DailyField) -> Option<u32> {
        self.columns
            .get(&field)
            .and_then(|cols| cols.first().copied())
    }

    /// Every column of `field` (quantity on subtotal rows may have several).
    #[must_use]
    pub fn columns(&self, field: DailyField) -> &[u32] {
        self.columns.get(&field).map_or(&[], Vec::as_slice)
    }
}

/// Document rows keep their time where subtotal rows keep their quantity.
fn shares_column(a: DailyField, b: DailyField) -> bool {
    matches!(
        (a, b),
        // CR-038: the "Mã giao dịch" layout prints both quantities in one column.
        (
            DailyField::DocumentTime | DailyField::QuantityDetail,
            DailyField::QuantityAggregate
        ) | (
            DailyField::QuantityAggregate,
            DailyField::DocumentTime | DailyField::QuantityDetail
        )
    )
}

impl DailyProfile {
    /// Checks the profile and resolves its column letters.
    ///
    /// # Errors
    ///
    /// Every problem found, each with a stable code.
    pub fn validate(&self) -> Result<DailyLayout, Vec<ProfileError>> {
        self.validate_requiring(&DailyField::REQUIRED)
    }

    /// As [`Self::validate`], with `required` as the fields that must be mapped.
    ///
    /// # Errors
    ///
    /// Every problem found, each with a stable code.
    pub fn validate_requiring(
        &self,
        required: &[DailyField],
    ) -> Result<DailyLayout, Vec<ProfileError>> {
        let mut errors = Vec::new();
        check_label(&self.header_label, "dòng tiêu đề", &mut errors);
        let code_column = check_column(&self.code_column, "cột mã chứng từ", &mut errors);

        let mut columns: BTreeMap<DailyField, Vec<u32>> = BTreeMap::new();
        let mut used: HashMap<u32, DailyField> = HashMap::new();
        let mut anchors = Vec::new();

        for entry in &self.columns {
            let what = format!("trường “{}”", entry.field.label());
            let Some(col) = check_column(&entry.column, &what, &mut errors) else {
                continue;
            };

            let seen = columns.entry(entry.field).or_default();
            if !seen.is_empty() && entry.field != DailyField::QuantityAggregate {
                errors.push(ProfileError::new(
                    "PROFILE_FIELD_DUPLICATE",
                    format!(
                        "Trường “{}” được gán nhiều hơn một cột.",
                        entry.field.label()
                    ),
                ));
            }
            seen.push(col);

            if Some(col) == code_column {
                errors.push(ProfileError::new(
                    "PROFILE_COLUMN_CONFLICT",
                    format!(
                        "Cột {} vừa là cột mã chứng từ vừa là “{}”.",
                        excel_column(col),
                        entry.field.label()
                    ),
                ));
            } else if let Some(other) = used.insert(col, entry.field)
                && !shares_column(other, entry.field)
            {
                errors.push(ProfileError::new(
                    "PROFILE_COLUMN_CONFLICT",
                    format!(
                        "Cột {} được dùng cho cả “{}” và “{}”.",
                        excel_column(col),
                        other.label(),
                        entry.field.label()
                    ),
                ));
            }

            if let Some(header) = &entry.header {
                check_label(&header.label, &what, &mut errors);
                if let Some(header_column) =
                    check_column(&header.column, &format!("tiêu đề {what}"), &mut errors)
                {
                    anchors.push(Anchor {
                        field: entry.field,
                        data_column: col,
                        header_column,
                        label: header.label.trim().to_string(),
                    });
                }
            }
        }

        for field in required {
            if !columns.contains_key(field) {
                errors.push(ProfileError::new(
                    "PROFILE_FIELD_MISSING",
                    format!("Chưa gán cột cho trường bắt buộc “{}”.", field.label()),
                ));
            }
        }

        match (errors.is_empty(), code_column) {
            (true, Some(code_column)) => Ok(DailyLayout {
                header_label: self.header_label.trim().to_string(),
                code_column,
                columns,
                anchors,
            }),
            _ => Err(errors),
        }
    }
}

// ---------------------------------------------------------------------------
// Invoice detail
// ---------------------------------------------------------------------------

/// A field of the invoice-detail export: stable key, the label the parser
/// knows it by (the standard `KiotViet` header), and whether it is required.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
pub struct InvoiceFieldSpec {
    pub key: &'static str,
    pub label: &'static str,
    pub required: bool,
    /// `"invoice"` (repeated on every line) or `"line"`.
    pub level: &'static str,
}

const fn invoice_field(key: &'static str, label: &'static str, required: bool) -> InvoiceFieldSpec {
    InvoiceFieldSpec {
        key,
        label,
        required,
        level: "invoice",
    }
}

const fn line_field(key: &'static str, label: &'static str, required: bool) -> InvoiceFieldSpec {
    InvoiceFieldSpec {
        key,
        label,
        required,
        level: "line",
    }
}

/// Every field the invoice-detail parser reads.
pub const INVOICE_FIELDS: [InvoiceFieldSpec; 34] = [
    invoice_field("invoice_code", "Mã hóa đơn", true),
    invoice_field("invoice_time", "Thời gian", true),
    invoice_field("created_at", "Thời gian tạo", false),
    invoice_field("updated_at", "Ngày cập nhật", false),
    invoice_field("return_code", "Mã trả hàng", false),
    invoice_field("customer_code", "Mã khách hàng", false),
    invoice_field("customer_name", "Tên khách hàng", false),
    invoice_field("price_list", "Bảng giá", false),
    invoice_field("seller_name", "Người bán", false),
    invoice_field("creator_name", "Người tạo", false),
    invoice_field("note", "Ghi chú", false),
    invoice_field("status", "Trạng thái", false),
    invoice_field("gross_amount", "Tổng tiền hàng", false),
    invoice_field("discount_amount", "Giảm giá hóa đơn", false),
    invoice_field("other_income_amount", "Thu khác", false),
    invoice_field("payable_amount", "Khách cần trả", false),
    invoice_field("paid_amount", "Khách đã trả", false),
    invoice_field("cash", "Tiền mặt", false),
    invoice_field("card", "Thẻ", false),
    invoice_field("wallet", "Ví", false),
    invoice_field("transfer", "Chuyển khoản", false),
    line_field("product_barcode", "Mã vạch", false),
    line_field("product_code", "Mã hàng", false),
    line_field("product_name", "Tên hàng", true),
    line_field("category_name", "Nhóm hàng", false),
    line_field("brand_name", "Thương hiệu", false),
    line_field("unit_name", "ĐVT", false),
    line_field("line_note", "Ghi chú hàng hóa", false),
    line_field("quantity", "Số lượng", true),
    line_field("unit_price", "Đơn giá", false),
    line_field("discount_percent", "Giảm giá %", false),
    line_field("unit_discount", "Giảm giá", false),
    line_field("net_unit_price", "Giá bán", false),
    line_field("line_total", "Thành tiền", false),
];

/// Mapping of the invoice-detail export: field key → header label in the file.
/// A field left out (or blank) is not read.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct InvoiceProfile {
    pub fields: BTreeMap<String, String>,
}

impl Default for InvoiceProfile {
    fn default() -> Self {
        Self {
            fields: INVOICE_FIELDS
                .iter()
                .map(|spec| (spec.key.to_string(), spec.label.to_string()))
                .collect(),
        }
    }
}

/// A validated [`InvoiceProfile`]: standard label → header label in the file.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct InvoiceLayout {
    labels: HashMap<&'static str, String>,
}

impl InvoiceLayout {
    /// The built-in layout (version 1).
    ///
    /// # Panics
    ///
    /// Never in practice: the default profile is covered by tests.
    #[must_use]
    pub fn builtin() -> Self {
        InvoiceProfile::default()
            .validate()
            .expect("the built-in invoice profile is valid")
    }

    /// Header label in the file for the field the parser calls `standard`.
    #[must_use]
    pub fn source_label(&self, standard: &str) -> Option<&str> {
        self.labels.get(standard).map(String::as_str)
    }

    /// `(standard label, file label)` pairs of every mapped field.
    pub fn mapped(&self) -> impl Iterator<Item = (&'static str, &str)> {
        self.labels
            .iter()
            .map(|(standard, label)| (*standard, label.as_str()))
    }
}

/// Checks a label map against a field catalog; returns standard label →
/// label in the file for every mapped field.
fn validate_fields(
    fields: &BTreeMap<String, String>,
    catalog: &'static [InvoiceFieldSpec],
    file_kind: &str,
) -> Result<HashMap<&'static str, String>, Vec<ProfileError>> {
    let mut errors = Vec::new();
    let mut labels = HashMap::new();
    let mut seen: HashSet<String> = HashSet::new();

    for (key, label) in fields {
        let Some(spec) = catalog.iter().find(|spec| spec.key == key) else {
            errors.push(ProfileError::new(
                "PROFILE_FIELD_UNKNOWN",
                format!("Trường “{key}” không có trong danh mục {file_kind}."),
            ));
            continue;
        };
        let trimmed = label.trim();
        if trimmed.is_empty() {
            continue;
        }
        check_label(trimmed, &format!("trường “{}”", spec.label), &mut errors);
        if !seen.insert(trimmed.to_lowercase()) {
            errors.push(ProfileError::new(
                "PROFILE_LABEL_DUPLICATE",
                format!("Tiêu đề “{trimmed}” được gán cho nhiều trường."),
            ));
        }
        labels.insert(spec.label, trimmed.to_string());
    }

    for spec in catalog.iter().filter(|spec| spec.required) {
        if !labels.contains_key(spec.label) {
            errors.push(ProfileError::new(
                "PROFILE_FIELD_MISSING",
                format!("Chưa gán tiêu đề cho trường bắt buộc “{}”.", spec.label),
            ));
        }
    }

    if errors.is_empty() {
        Ok(labels)
    } else {
        Err(errors)
    }
}

impl InvoiceProfile {
    /// Maps `key` to `label` (helper for callers and tests).
    pub fn set(&mut self, key: &str, label: &str) {
        self.fields.insert(key.to_string(), label.to_string());
    }

    /// Checks the profile.
    ///
    /// # Errors
    ///
    /// Every problem found, each with a stable code.
    pub fn validate(&self) -> Result<InvoiceLayout, Vec<ProfileError>> {
        validate_fields(&self.fields, &INVOICE_FIELDS, "chi tiết hóa đơn")
            .map(|labels| InvoiceLayout { labels })
    }
}

// ---------------------------------------------------------------------------
// Returns export (WF-060): mapped by header label like the invoice detail.
// Standard columns: the owner's "DanhSachChiTietTraHang" export of 05/12/2026
// (40 columns, one row per returned product; return-level values repeat on
// every line of the same return).
// ---------------------------------------------------------------------------

/// Every column of the standard returns export, in file order.
pub const RETURN_FIELDS: [InvoiceFieldSpec; 40] = [
    invoice_field("branch_name", "Chi nhánh", false),
    invoice_field("return_code", "Mã trả hàng", true),
    invoice_field("return_time", "Thời gian", true),
    invoice_field("created_at", "Thời gian tạo", false),
    invoice_field("invoice_code", "Mã hóa đơn", false),
    invoice_field("sale_waybill", "Mã vận đơn bán", false),
    invoice_field("return_waybill", "Mã vận đơn trả", false),
    invoice_field("seller_name", "Người bán", false),
    invoice_field("customer_code", "Mã khách hàng", false),
    invoice_field("customer_name", "Tên khách hàng", false),
    invoice_field("receiver_name", "Người nhận trả", false),
    invoice_field("sales_channel", "Kênh bán", false),
    invoice_field("creator_name", "Người tạo", false),
    invoice_field("note", "Ghi chú", false),
    invoice_field("gross_amount", "Tổng tiền hàng trả", false),
    invoice_field("discount_amount", "Giảm giá phiếu trả", false),
    invoice_field("net_amount", "Tổng sau giảm giá", false),
    invoice_field("other_income_refund", "Thu khác hoàn lại", false),
    invoice_field("return_fee", "Phí trả hàng", false),
    invoice_field("payable_to_customer", "Cần trả khách", false),
    invoice_field("paid_to_customer", "Đã trả khách", false),
    invoice_field("cash", "Tiền mặt", false),
    invoice_field("card", "Thẻ", false),
    invoice_field("transfer", "Chuyển khoản", false),
    invoice_field("wallet", "Ví", false),
    invoice_field("points", "Điểm", false),
    invoice_field("status", "Trạng thái", false),
    line_field("product_code", "Mã hàng", false),
    line_field("product_barcode", "Mã vạch", false),
    line_field("product_name", "Tên hàng", false),
    line_field("brand_name", "Thương hiệu", false),
    line_field("unit_name", "ĐVT", false),
    line_field("line_note", "Ghi chú hàng hóa", false),
    line_field("quantity", "Số lượng", false),
    line_field("sale_price", "Giá bán", false),
    line_field("unit_discount", "Giảm giá", false),
    line_field("discount_percent", "Giảm giá %", false),
    line_field("restock_price", "Giá nhập lại", false),
    invoice_field("adjustment_status", "Trạng thái HĐDC", false),
    invoice_field("adjustment_number", "Mã số HĐDC", false),
];

/// Fields of the 04/12/2026 column list that the standard export does not
/// have. Known (a saved mapping may name them) but not read by default.
pub const RETURN_FIELDS_LEGACY: [InvoiceFieldSpec; 2] = [
    invoice_field("tax_refund", "Giảm thuế hoàn lại", false),
    invoice_field("delivery_status", "Trạng thái giao hàng", false),
];

/// Every known return field: the standard ones, then the legacy ones.
#[must_use]
pub fn return_field_catalog() -> &'static [InvoiceFieldSpec] {
    static ALL: std::sync::OnceLock<Vec<InvoiceFieldSpec>> = std::sync::OnceLock::new();
    ALL.get_or_init(|| {
        RETURN_FIELDS
            .iter()
            .chain(&RETURN_FIELDS_LEGACY)
            .copied()
            .collect()
    })
}

/// Mapping of the returns export: field key → header label in the file.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ReturnProfile {
    pub fields: BTreeMap<String, String>,
}

impl Default for ReturnProfile {
    fn default() -> Self {
        Self {
            fields: RETURN_FIELDS
                .iter()
                .map(|spec| (spec.key.to_string(), spec.label.to_string()))
                .collect(),
        }
    }
}

impl ReturnProfile {
    pub fn set(&mut self, key: &str, label: &str) {
        self.fields.insert(key.to_string(), label.to_string());
    }

    /// Checks the profile.
    ///
    /// # Errors
    ///
    /// Every problem found, each with a stable code.
    pub fn validate(&self) -> Result<InvoiceLayout, Vec<ProfileError>> {
        validate_fields(&self.fields, return_field_catalog(), "trả hàng")
            .map(|labels| InvoiceLayout { labels })
    }
}

// ---------------------------------------------------------------------------
// Short codes of the source files (owner, 05/12/2026): what the app writes
// for each kind of file in step descriptions and labels. Presentation only;
// the codes never change how a file is read or compared.
// ---------------------------------------------------------------------------

/// File kinds that have a short code: kind, built-in code, name.
pub const SOURCE_CODE_DEFAULTS: [(&str, &str, &str); 3] = [
    ("DAILY_SUMMARY", "BC", "Báo cáo cuối ngày"),
    ("INVOICE_DETAIL", "HDCT", "Hóa đơn chi tiết"),
    ("RETURN_DETAIL", "HDTH", "Hóa đơn trả hàng"),
];

const MAX_SOURCE_CODE_CHARS: usize = 10;

/// Short code of each kind of source file, e.g. `INVOICE_DETAIL` → `HDCT`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct SourceCodes {
    pub codes: BTreeMap<String, String>,
}

impl Default for SourceCodes {
    fn default() -> Self {
        Self {
            codes: SOURCE_CODE_DEFAULTS
                .iter()
                .map(|(kind, code, _)| ((*kind).to_string(), (*code).to_string()))
                .collect(),
        }
    }
}

impl SourceCodes {
    /// Checks the codes: one per file kind, 1–10 capital letters A–Z or
    /// digits, no two alike.
    ///
    /// # Errors
    ///
    /// Every problem found, each with a stable code.
    pub fn validate(&self) -> Result<(), Vec<ProfileError>> {
        let mut errors = Vec::new();
        let mut seen: HashSet<&str> = HashSet::new();
        for kind in self.codes.keys() {
            if !SOURCE_CODE_DEFAULTS
                .iter()
                .any(|(known, _, _)| known == kind)
            {
                errors.push(ProfileError::new(
                    "SOURCE_CODE_KIND_UNKNOWN",
                    format!("Loại tệp “{kind}” không có trong danh mục."),
                ));
            }
        }
        for (kind, _, name) in SOURCE_CODE_DEFAULTS {
            let Some(code) = self.codes.get(kind) else {
                errors.push(ProfileError::new(
                    "SOURCE_CODE_MISSING",
                    format!("Chưa có mã cho “{name}”."),
                ));
                continue;
            };
            let valid = !code.is_empty()
                && code.chars().count() <= MAX_SOURCE_CODE_CHARS
                && code
                    .chars()
                    .all(|c| c.is_ascii_uppercase() || c.is_ascii_digit());
            if !valid {
                errors.push(ProfileError::new(
                    "SOURCE_CODE_INVALID",
                    format!(
                        "Mã “{code}” của “{name}” chỉ gồm chữ in hoa A–Z và số, tối đa \
                         {MAX_SOURCE_CODE_CHARS} ký tự."
                    ),
                ));
            } else if !seen.insert(code.as_str()) {
                errors.push(ProfileError::new(
                    "SOURCE_CODE_DUPLICATE",
                    format!("Mã “{code}” dùng cho hai loại tệp."),
                ));
            }
        }
        if errors.is_empty() {
            Ok(())
        } else {
            Err(errors)
        }
    }
}
