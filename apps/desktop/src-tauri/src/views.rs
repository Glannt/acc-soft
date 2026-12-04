//! Read-only shapes returned to the React UI.
//!
//! Field names are camelCase so the TypeScript contract mirrors Rust without a
//! hand-written translation layer. This is contract version `0.4.0`.

use serde::Serialize;

/// Local database health and cumulative row counts.
#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct AppStatus {
    pub database_path: String,
    pub daily_summary_rows: i64,
    pub invoices: i64,
    pub import_batches: i64,
}

/// Result of one completed import.
#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ImportOutcome {
    pub batch_id: String,
    pub file_name: String,
    pub file_type: String,
    pub row_count: i64,
    /// Business day read from the `d.m.yy` token in the file name.
    pub file_date: Option<String>,
    /// First and last Vietnam-local business day found in the workbook.
    pub period_from: Option<String>,
    pub period_to: Option<String>,
    pub completed_at: String,
}

/// One row of the end-of-day report.
#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct DailySummaryRowView {
    pub id: String,
    pub document_code: Option<String>,
    pub record_type: String,
    pub payment_method: String,
    pub report_date: String,
    pub quantity: Option<String>,
    pub gross_amount: Option<i64>,
    pub paid_amount: Option<i64>,
    pub debt_amount: Option<i64>,
    pub source_row: Option<i64>,
}

/// One invoice header with its line count.
#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct InvoiceRowView {
    pub id: String,
    pub invoice_code: String,
    pub invoice_date: String,
    pub customer_name: Option<String>,
    pub status: Option<String>,
    pub payable_amount: Option<i64>,
    pub paid_amount: Option<i64>,
    pub debt_amount: Option<i64>,
    pub line_count: i64,
}

/// One import attempt joined with its source file.
#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ImportBatchView {
    pub id: String,
    pub file_name: String,
    pub file_type: String,
    pub status: String,
    pub imported_at: String,
    pub period_from: Option<String>,
    pub period_to: Option<String>,
    pub record_count: i64,
}

/// One located validation issue (DATA-010).
#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ValidationIssueView {
    /// `ERROR` blocks the import; `WARNING` needs review only.
    pub severity: String,
    pub code: String,
    pub sheet: Option<String>,
    /// 1-based Excel row.
    pub row: Option<i64>,
    /// Source header label, or Excel column letter when the export has none.
    pub column: Option<String>,
    pub message: String,
}

/// Validation summary shown before the user confirms an import.
#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ValidationReportView {
    pub file_name: String,
    pub sheet: Option<String>,
    pub data_rows: i64,
    pub blank_rows: i64,
    pub file_date: Option<String>,
    pub error_count: i64,
    pub warning_count: i64,
    pub importable: bool,
    pub issues: Vec<ValidationIssueView>,
}

/// One business day and the files imported for it.
#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct BusinessDayView {
    /// `YYYY-MM-DD`, Vietnam-local.
    pub date: String,
    pub invoice_file: Option<String>,
    pub daily_file: Option<String>,
}

/// One audit finding located in the source files (CR-001).
#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct FindingView {
    pub rule_code: String,
    /// `ERROR`, `WARNING` or `INFO`.
    pub severity: String,
    pub title: String,
    pub message: String,
    pub invoice_code: Option<String>,
    /// 1-based Excel rows in the end-of-day report.
    pub daily_rows: Vec<i64>,
    /// 1-based Excel rows in the invoice detail.
    pub detail_rows: Vec<i64>,
    pub product_name: Option<String>,
    /// End-of-day report value (VND).
    pub expected: Option<i64>,
    /// Value recomputed from the invoice detail (VND).
    pub actual: Option<i64>,
    pub difference: Option<i64>,
}

/// A stored audit run for one business day.
#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct AuditRunView {
    pub id: String,
    pub business_date: String,
    pub invoice_file: String,
    pub daily_file: Option<String>,
    pub started_at: String,
    pub policy_version: String,
    pub error_count: i64,
    pub info_count: i64,
    pub findings: Vec<FindingView>,
}
