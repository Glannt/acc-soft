//! Read-only shapes returned to the React UI.
//!
//! Field names are camelCase so the TypeScript contract mirrors Rust without a
//! hand-written translation layer. This is contract version `0.10.0`.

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
    pub id: String,
    /// Review status: `OPEN`, `REVIEWED`, `RESOLVED` or `IGNORED`.
    pub status: String,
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
    /// `USER_DEFINED` for a check the user made ("Quy tắc do bạn tạo", Q-4).
    pub origin: Option<String>,
    /// The record a user check flagged: its row, group or reconciliation key.
    pub record: Option<String>,
}

/// A stored audit run for one business day.
#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct AuditRunView {
    pub id: String,
    pub business_date: String,
    /// `None` for a run of "Tệp Excel" steps only (WF-078).
    pub invoice_file: Option<String>,
    pub daily_file: Option<String>,
    pub started_at: String,
    pub policy_version: String,
    /// SALE keyword version used by DG06; `None` when no built-in rule ran.
    pub keyword_set_version: Option<i64>,
    /// Version of the comparison pairs the run used (WF-003); `None` when no
    /// built-in rule ran.
    pub reconcile_profile_version: Option<i64>,
    /// Set when the run was just made through a workflow (WF-014).
    pub workflow_run_id: Option<String>,
    /// `COMPLETED`, `PARTIAL` or `FAILED`.
    pub workflow_status: Option<String>,
    pub workflow_version: Option<i64>,
    pub error_count: i64,
    pub info_count: i64,
    pub findings: Vec<FindingView>,
}

/// One stored run of a business day, without findings (APP-014).
#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct RunSummaryView {
    pub id: String,
    pub business_date: Option<String>,
    pub started_at: String,
    pub invoice_file: Option<String>,
    pub daily_file: Option<String>,
    pub policy_version: Option<String>,
    pub keyword_set_version: Option<i64>,
    pub error_count: i64,
    pub info_count: i64,
    pub open_count: i64,
}

/// One review status change (APP-012).
#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ReviewEventView {
    pub from_status: String,
    pub to_status: String,
    pub note: Option<String>,
    pub created_at: String,
}

/// One product line of the bill behind a finding.
#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct BillLineView {
    pub source_row: i64,
    pub product_code: Option<String>,
    pub product_name: String,
    pub quantity: String,
    pub unit_price: Option<i64>,
    pub discount_percent: Option<String>,
    pub unit_discount: Option<i64>,
    pub net_unit_price: Option<i64>,
    pub line_total: Option<i64>,
}

/// The invoice-detail bill behind a finding.
#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct BillView {
    pub code: String,
    pub source_row: i64,
    pub status: Option<String>,
    pub gross: Option<i64>,
    pub discount: Option<i64>,
    pub other_income: Option<i64>,
    pub payable: Option<i64>,
    pub paid: Option<i64>,
    pub lines: Vec<BillLineView>,
}

/// One end-of-day report row behind a finding.
#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ReportRowView {
    pub source_row: i64,
    pub gross: Option<i64>,
    pub discount: Option<i64>,
    pub net_revenue: Option<i64>,
    pub other_income: Option<i64>,
    pub paid: Option<i64>,
    pub debt: Option<i64>,
}

/// Everything shown when a finding is opened (APP-010).
#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct FindingDetailView {
    pub finding: FindingView,
    /// Rule evidence (matched keyword, policy version, discounted lines...).
    pub evidence: serde_json::Value,
    pub run: RunSummaryView,
    pub events: Vec<ReviewEventView>,
    pub bill: Option<BillView>,
    pub daily_rows: Vec<ReportRowView>,
}

/// One version of the SALE keyword list.
#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct KeywordVersionView {
    pub version: i64,
    pub keywords: Vec<String>,
    pub note: Option<String>,
    pub created_at: String,
}

/// The active SALE keyword list and every earlier version.
#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct KeywordSetView {
    pub active: KeywordVersionView,
    pub history: Vec<KeywordVersionView>,
}

/// One stored version of a mapping profile. `definition` is the profile as
/// stored (snake_case keys), edited by the UI and sent back unchanged.
#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ProfileVersionView {
    pub version: i64,
    pub definition: serde_json::Value,
    pub note: Option<String>,
    pub created_at: String,
}

/// The active version of one profile kind and every version, newest first.
#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ProfileSetView {
    pub kind: &'static str,
    pub active: ProfileVersionView,
    pub history: Vec<ProfileVersionView>,
}

/// A field the user can map or compare.
#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct FieldView {
    pub key: &'static str,
    pub label: &'static str,
    /// Plain-language meaning shown under the field.
    pub description: &'static str,
    pub required: bool,
    /// `invoice` / `line` for invoice-detail fields, otherwise empty.
    pub level: &'static str,
}

/// What can be mapped and compared (closed catalog, ADR-011).
#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct MappingCatalogView {
    pub daily_fields: Vec<FieldView>,
    pub invoice_fields: Vec<FieldView>,
    /// Columns of the returns export (WF-060).
    pub return_fields: Vec<FieldView>,
    /// Kinds of source file that have a short code (BC, HDCT, HDTH).
    pub source_kinds: Vec<SourceKindView>,
    pub report_fields: Vec<FieldView>,
    pub detail_fields: Vec<FieldView>,
    pub reserved_codes: Vec<&'static str>,
    pub max_pairs: usize,
}

/// A kind of source file and its built-in short code.
#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct SourceKindView {
    pub kind: &'static str,
    pub default_code: &'static str,
    pub name: &'static str,
}

/// One header cell of a workbook: column letter and label.
#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct HeaderCellView {
    pub column: String,
    pub label: String,
}

/// The header row of a workbook (labels only, never data values).
#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct WorkbookHeadersView {
    pub file_name: String,
    pub sheet: String,
    /// 1-based row number.
    pub header_row: u32,
    pub columns: Vec<HeaderCellView>,
}

/// Every mapping profile with its catalog (WF-003).
#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct MappingView {
    pub daily: ProfileSetView,
    pub invoice: ProfileSetView,
    pub reconcile: ProfileSetView,
    pub returns: ProfileSetView,
    /// Short codes of the source files (owner, 05/12/2026).
    pub source_codes: ProfileSetView,
    pub catalog: MappingCatalogView,
}

/// One version of a workflow (WF-020).
#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct WorkflowVersionView {
    pub version: i64,
    /// `DRAFT`, `ACTIVE` or `RETIRED`.
    pub status: &'static str,
    /// `BUILTIN` or `USER`.
    pub origin: &'static str,
    pub sha256: String,
    pub note: Option<String>,
    pub created_at: String,
}

/// A stored workflow (WF-030).
#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct WorkflowSummaryView {
    pub key: String,
    pub name: String,
    pub active_version: Option<i64>,
}

/// One step of the diagram.
#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct WorkflowNodeView {
    pub id: String,
    pub kind: String,
    pub label: String,
    pub description: String,
    pub is_rule: bool,
    pub params: serde_json::Map<String, serde_json::Value>,
    /// Canvas position from the definition; `null` when it has none.
    pub x: Option<f64>,
    pub y: Option<f64>,
}

/// One connection of the diagram.
#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct WorkflowEdgeView {
    pub from_node: String,
    pub from_port: String,
    pub to_node: String,
    pub to_port: String,
    pub data_label: String,
}

/// A workflow version drawn as a diagram, read only (WF-030).
#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct WorkflowGraphView {
    pub key: String,
    pub name: String,
    pub description: Option<String>,
    pub version: WorkflowVersionView,
    pub nodes: Vec<WorkflowNodeView>,
    pub edges: Vec<WorkflowEdgeView>,
}

/// One logged workflow run (WF-031).
#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct WorkflowRunView {
    pub id: String,
    pub key: String,
    pub version: i64,
    pub business_date: String,
    /// `manual` or `rerun`.
    pub trigger: String,
    /// `COMPLETED`, `PARTIAL` or `FAILED`.
    pub status: String,
    pub started_at: String,
    pub completed_at: String,
    pub audit_run_id: Option<String>,
    pub rerun_of: Option<String>,
    pub rerunnable: bool,
}

/// One step of a logged run: codes and counts only.
#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct WorkflowNodeRunView {
    pub seq: i64,
    pub node_id: String,
    pub node_kind: String,
    /// `SUCCEEDED`, `FAILED`, `SKIPPED` or `INSUFFICIENT_DATA`.
    pub status: String,
    /// `UPSTREAM_FAILED`, `BLOCKED` or `BRANCH_NOT_TAKEN`.
    pub skip_kind: Option<String>,
    /// The step the skip started from.
    pub skip_node: Option<String>,
    pub error_code: Option<String>,
    pub records_in: i64,
    pub records_out: i64,
    pub duration_ms: i64,
    pub missing_inputs: Vec<String>,
    pub rule_codes: Vec<String>,
}

/// A source file a run used.
#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct WorkflowSourceView {
    pub file_type: String,
    pub file_name: String,
    pub sha256: String,
    pub profile_version: Option<i64>,
}

/// What a run was pinned to (WF-021).
#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct WorkflowInputsView {
    pub keyword_version: Option<i64>,
    pub reconcile_profile_version: Option<i64>,
    pub sources: Vec<WorkflowSourceView>,
}

/// A run with each step and the version it ran (WF-031).
#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct WorkflowRunDetailView {
    pub run: WorkflowRunView,
    pub inputs: Option<WorkflowInputsView>,
    pub nodes: Vec<WorkflowNodeRunView>,
    pub graph: WorkflowGraphView,
}
