//! In-memory inputs for the audit rules, already grouped by document.

/// Kind of a document listed in the end-of-day report.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DocumentKind {
    Invoice,
    Return,
}

/// One row of a document in the end-of-day report. A document paid with
/// several methods appears in several payment sections, one row each.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DailyRow {
    pub source_row: i64,
    pub gross: Option<i64>,
    /// Invoice-level discount as printed in the report (negative).
    pub discount: Option<i64>,
    pub net_revenue: Option<i64>,
    pub other_income: Option<i64>,
    pub vat: Option<i64>,
    pub rounding: Option<i64>,
    pub return_fee: Option<i64>,
    pub paid: Option<i64>,
    pub debt: Option<i64>,
}

/// Every row of one document code in the end-of-day report.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DailyDocument {
    pub code: String,
    pub kind: DocumentKind,
    /// `Khách hàng`, `Nhân viên` and time of the document row (RT01).
    pub customer: Option<String>,
    pub staff: Option<String>,
    /// `YYYY-MM-DDTHH:MM:SS.fff+07:00`.
    pub time: Option<String>,
    pub rows: Vec<DailyRow>,
}

/// One product line of an invoice.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LineInput {
    pub source_row: i64,
    pub product_name: String,
    /// `Giảm giá` per unit.
    pub unit_discount: Option<i64>,
    /// `Giảm giá %` as the source text.
    pub discount_percent: Option<String>,
}

/// One invoice of the invoice-detail export with its lines.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct InvoiceInput {
    pub code: String,
    /// Excel row of the first line (where the header values were read).
    pub source_row: i64,
    pub status: Option<String>,
    pub gross: Option<i64>,
    /// `Giảm giá hóa đơn` (positive).
    pub discount: Option<i64>,
    pub other_income: Option<i64>,
    pub payable: Option<i64>,
    pub paid: Option<i64>,
    /// `Khách cần trả − Khách đã trả` as imported.
    pub debt: Option<i64>,
    pub lines: Vec<LineInput>,
}
