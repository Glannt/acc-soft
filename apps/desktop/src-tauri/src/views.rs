//! Read-only shapes returned to the React UI.
//!
//! Field names are camelCase so the TypeScript contract mirrors Rust without a
//! hand-written translation layer. This is contract version `0.11.0`
//! (CR-011: no import counts, run files or invoice bill any more).

use serde::Serialize;

/// Where the local database lives.
#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct AppStatus {
    pub database_path: String,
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
    /// The rows it blames: numbers, or "Tất cả" for the whole order.
    pub rows_text: String,
    /// The files and rows a user check's finding is about.
    pub sources: Vec<crate::workflows::EditorSourceView>,
    /// The step that made it; `None` in runs of the old fixed rules.
    pub node_id: Option<String>,
}

/// A stored audit run for one business day.
#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct AuditRunView {
    pub id: String,
    pub business_date: String,
    pub started_at: String,
    pub policy_version: String,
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
    pub policy_version: Option<String>,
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

/// Everything shown when a finding is opened (APP-010).
#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct FindingDetailView {
    pub finding: FindingView,
    /// Rule evidence (node, record, criteria, policy version...).
    pub evidence: serde_json::Value,
    pub run: RunSummaryView,
    pub events: Vec<ReviewEventView>,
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
    /// "Lưu trữ" (WF-086): the list hides it unless asked.
    pub archived: bool,
    /// CR-042 §2: the signed-in account made it, so may change it.
    pub owned: bool,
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
    pub branch: Option<String>,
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

/// How a workflow has been used (WF-160): counts by status, average
/// duration (`None` = unknown, never 0) and the latest run.
#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct WorkflowStatsView {
    pub total: i64,
    pub completed: i64,
    pub partial: i64,
    pub failed: i64,
    pub average_duration_ms: Option<i64>,
    pub last_run: Option<WorkflowRunView>,
    /// Account id that created (or cloned) the workflow; `LOCAL_USER` for data from before
    /// sign-in existed; `None` when no creation event was logged (LIC-023).
    pub created_by: Option<String>,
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
    /// LNK-003: the file that stopped the step.
    pub error_file: Option<String>,
    pub records_in: i64,
    pub records_out: i64,
    pub duration_ms: i64,
    pub missing_inputs: Vec<String>,
    pub rule_codes: Vec<String>,
    /// CR-044 §5: how many records each output of a "Phân loại" step got.
    pub branches: Vec<audit_core::workflow::Branch>,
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
    /// CR-046 §3.1: the files of the folders the run did not read.
    pub skipped: Vec<SkippedFileView>,
    /// CMB-003: "Gộp các tệp" step → what it did.
    pub combined: std::collections::BTreeMap<String, audit_core::combine::Summary>,
    /// CR-046 §3.3: "Lọc dòng" step → what its range of days left out.
    pub ranged: std::collections::BTreeMap<String, audit_core::workflow::Ranged>,
}

/// A file a run did not read, why, and the days it holds (`null`: unknown).
#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct SkippedFileView {
    pub file_name: String,
    pub reason: audit_core::skipped::SkipReason,
    pub days: Option<Vec<String>>,
    /// The run lacks data because of it.
    pub affects: bool,
}

impl From<audit_core::skipped::Skipped> for SkippedFileView {
    fn from(file: audit_core::skipped::Skipped) -> Self {
        Self {
            file_name: file.file_name,
            reason: file.reason,
            days: file.days,
            affects: file.affects,
        }
    }
}

/// A run with each step and its own copy of what it ran (WF-031, CR-041).
#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct WorkflowRunDetailView {
    pub run: WorkflowRunView,
    pub inputs: Option<WorkflowInputsView>,
    pub nodes: Vec<WorkflowNodeRunView>,
    pub graph: WorkflowGraphView,
    pub definitions: crate::definitions::RunDefinitionsView,
    /// False for a run older than CR-041: its diagram was copied at the upgrade.
    pub snapshot_exact: bool,
}

/// The working draft of one version (CR-007, WF-101).
#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct VersionDraftView {
    pub base_version: i64,
    pub definition: serde_json::Value,
    pub updated_at: String,
}
