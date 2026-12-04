//! Read-only shapes returned to the React UI.
//!
//! Field names are camelCase so the TypeScript contract mirrors Rust without a
//! hand-written translation layer. This is contract version `0.1.0`.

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
