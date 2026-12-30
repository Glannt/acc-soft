//! Read-only commands for the Workflow tab (WF-030, WF-031): the stored
//! workflows, a version drawn as a diagram, the run log and one run's steps.
//! Running again is `commands::rerun_workflow_run`.

use audit_core::repository;
use audit_core::skipped::FolderRest;
use audit_core::workflow_store::{
    self, GraphEdge, GraphNode, NodeLog, RunInputs, RunLog, VersionInfo, WorkflowGraph,
    WorkflowStoreError,
};
use tauri::{AppHandle, State};

use crate::AppState;
use crate::commands::{CommandError, in_background, lock_database};
use crate::views::{
    SkippedFileView, VersionDraftView, WorkflowEdgeView, WorkflowGraphView, WorkflowInputsView,
    WorkflowNodeRunView, WorkflowNodeView, WorkflowRunDetailView, WorkflowRunView,
    WorkflowSourceView, WorkflowStatsView, WorkflowSummaryView, WorkflowVersionView,
};

/// Runs shown at most in the run list.
const MAX_RUNS: usize = 200;

fn store_error(error: &WorkflowStoreError) -> CommandError {
    if let WorkflowStoreError::Sqlite(inner) = error {
        return CommandError::database("Không đọc được workflow", inner);
    }
    CommandError {
        code: error.code(),
        message: error.to_string(),
    }
}

pub(crate) fn version_view(info: VersionInfo) -> WorkflowVersionView {
    WorkflowVersionView {
        version: info.version,
        status: info.status.as_str(),
        origin: info.origin.as_str(),
        sha256: info.sha256,
        note: info.note,
        created_at: info.created_at,
    }
}

fn node_view(node: GraphNode) -> WorkflowNodeView {
    WorkflowNodeView {
        id: node.id,
        kind: node.kind,
        label: node.label,
        description: node.description,
        is_rule: node.is_rule,
        params: node.params,
        x: node.position.map(|(x, _)| x),
        y: node.position.map(|(_, y)| y),
    }
}

fn edge_view(edge: GraphEdge) -> WorkflowEdgeView {
    WorkflowEdgeView {
        from_node: edge.from_node,
        from_port: edge.from_port,
        to_node: edge.to_node,
        to_port: edge.to_port,
        data_label: edge.data_label,
        branch: edge.branch,
    }
}

fn graph_view(graph: WorkflowGraph) -> WorkflowGraphView {
    WorkflowGraphView {
        key: graph.key,
        name: graph.name,
        description: graph.description,
        version: version_view(graph.info),
        nodes: graph.nodes.into_iter().map(node_view).collect(),
        edges: graph.edges.into_iter().map(edge_view).collect(),
    }
}

fn run_view(run: RunLog) -> WorkflowRunView {
    WorkflowRunView {
        id: run.id,
        key: run.key,
        version: run.version,
        business_date: run.business_date,
        trigger: run.trigger,
        status: run.status,
        started_at: run.started_at,
        completed_at: run.completed_at,
        audit_run_id: run.audit_run_id,
        rerun_of: run.rerun_of,
        rerunnable: run.rerunnable,
    }
}

fn node_run_view(node: NodeLog) -> WorkflowNodeRunView {
    let skip_field = |name: &str| {
        node.skip
            .as_ref()
            .and_then(|skip| skip[name].as_str())
            .map(str::to_string)
    };
    WorkflowNodeRunView {
        skip_kind: skip_field("kind"),
        skip_node: skip_field("node"),
        seq: node.seq,
        node_id: node.node_id,
        node_kind: node.node_kind,
        status: node.status,
        error_code: node.error_code,
        error_file: node.error_file,
        records_in: node.records_in,
        records_out: node.records_out,
        duration_ms: node.duration_ms,
        missing_inputs: node.missing_inputs,
        rule_codes: node.rule_codes,
        branches: node.branches,
    }
}

fn inputs_view(inputs: RunInputs) -> WorkflowInputsView {
    WorkflowInputsView {
        keyword_version: inputs.keyword_version,
        reconcile_profile_version: inputs.reconcile_profile_version,
        sources: inputs
            .sources
            .into_iter()
            .map(|source| WorkflowSourceView {
                file_type: source.file_type,
                file_name: source.file_name,
                sha256: source.sha256,
                profile_version: source.profile_version,
            })
            .collect(),
        skipped: inputs.skipped.into_iter().map(Into::into).collect(),
        combined: inputs.combined,
        ranged: inputs.ranged,
    }
}

/// Every stored workflow.
#[tauri::command]
pub fn list_workflows(
    state: State<'_, AppState>,
) -> Result<Vec<WorkflowSummaryView>, CommandError> {
    let actor = crate::license_gate::require(&state, licensing::Perm::WorkflowView)?;
    let database = lock_database(&state)?;
    let unreadable = |error| CommandError::database("Không đọc được workflow", &error);
    workflow_store::list_workflows(&database.conn)
        .map_err(unreadable)?
        .into_iter()
        .map(|w| {
            Ok(WorkflowSummaryView {
                owned: workflow_store::is_owner(&database.conn, &w.key, &actor)
                    .map_err(unreadable)?,
                key: w.key,
                name: w.name,
                active_version: w.active_version,
                archived: w.archived,
            })
        })
        .collect()
}

/// One version of a workflow as a diagram; the active one when `version`
/// is not given (WF-030). Read only.
#[tauri::command]
pub fn get_workflow_graph(
    key: String,
    version: Option<i64>,
    state: State<'_, AppState>,
) -> Result<WorkflowGraphView, CommandError> {
    crate::license_gate::require(&state, licensing::Perm::WorkflowView)?;
    let database = lock_database(&state)?;
    workflow_store::graph(&database.conn, &key, version)
        .map(graph_view)
        .map_err(|error| store_error(&error))
}

/// The latest runs of a workflow, newest first (WF-031).
#[tauri::command]
pub fn list_workflow_runs(
    key: String,
    limit: Option<usize>,
    state: State<'_, AppState>,
) -> Result<Vec<WorkflowRunView>, CommandError> {
    crate::license_gate::require(&state, licensing::Perm::RunView)?;
    let database = lock_database(&state)?;
    let limit = limit.unwrap_or(50).clamp(1, MAX_RUNS);
    workflow_store::list_runs(&database.conn, &key, limit)
        .map(|runs| runs.into_iter().map(run_view).collect())
        .map_err(|error| store_error(&error))
}

/// How a workflow has been used: runs by status, average duration, latest
/// run (WF-160, CR-015 §5.4). Read only.
#[tauri::command]
pub fn get_workflow_stats(
    key: String,
    state: State<'_, AppState>,
) -> Result<WorkflowStatsView, CommandError> {
    crate::license_gate::require(&state, licensing::Perm::RunView)?;
    let database = lock_database(&state)?;
    let created_by = workflow_store::workflow_events(&database.conn, &key)
        .map_err(|error| store_error(&error))?
        .into_iter()
        .find(|e| {
            matches!(
                e.kind,
                workflow_store::WorkflowEventKind::Created
                    | workflow_store::WorkflowEventKind::ClonedFrom
            )
        })
        .map(|e| e.actor);
    workflow_store::run_stats(&database.conn, &key)
        .map(|stats| WorkflowStatsView {
            total: stats.total,
            completed: stats.completed,
            partial: stats.partial,
            failed: stats.failed,
            average_duration_ms: stats.average_duration_ms,
            last_run: stats.last_run.map(run_view),
            created_by,
        })
        .map_err(|error| store_error(&error))
}

/// One run with each step's status, counts and duration (WF-031).
#[tauri::command]
pub fn get_workflow_run(
    workflow_run_id: String,
    state: State<'_, AppState>,
) -> Result<WorkflowRunDetailView, CommandError> {
    crate::license_gate::require(&state, licensing::Perm::RunView)?;
    let database = lock_database(&state)?;
    workflow_store::run_detail(&database.conn, &workflow_run_id)
        .map(|detail| WorkflowRunDetailView {
            run: run_view(detail.run),
            inputs: detail.inputs.map(inputs_view),
            nodes: detail.nodes.into_iter().map(node_run_view).collect(),
            graph: graph_view(detail.graph),
            definitions: crate::definitions::run_definitions(detail.definitions),
            snapshot_exact: detail.snapshot_exact,
        })
        .map_err(|error| store_error(&error))
}

// ---------------------------------------------------------------------------
// Editing (WF-040, WF-041): drafts are checked by the Rust validator; only
// a valid draft is saved, and only a saved version can be activated.
// ---------------------------------------------------------------------------

/// What a data type is called in the editor.
#[derive(Debug, serde::Serialize)]
#[serde(rename_all = "camelCase")]
pub struct DataTypeView {
    #[serde(rename = "type")]
    pub data: workflow_engine::catalog::DataType,
    pub label: &'static str,
}

/// The closed node catalog the editor may place (ADR-011).
#[derive(Debug, serde::Serialize)]
#[serde(rename_all = "camelCase")]
pub struct WorkflowCatalogView {
    pub schema_version: u32,
    pub nodes: &'static [workflow_engine::catalog::NodeSpec],
    pub data_types: Vec<DataTypeView>,
    /// Short code of each kind of source file (`INVOICE_DETAIL` → `HDCT`); the
    /// UI writes them for the `{BC}`, `{HDCT}`, `{HDTH}` marks of the labels.
    pub source_codes: std::collections::BTreeMap<String, String>,
}

/// One problem of a definition, located at a step or a connection.
#[derive(Debug, serde::Serialize)]
#[serde(rename_all = "camelCase")]
pub struct WorkflowProblemView {
    pub code: &'static str,
    pub message: String,
    pub node: Option<String>,
    /// Index in `edges`.
    pub edge: Option<usize>,
}

/// CR-046 §7: the page that explains the steps; each has a section on it.
const GUIDE_PAGE: &str =
    "https://glannt-docs.tongnguyenthanhdo.workers.dev/acc-soft/huong-dan/thanh-phan/loai-buoc/";

/// The guide address of a step kind; `None` for a kind not in the catalog.
fn guide_url(kind: &str) -> Option<String> {
    workflow_engine::catalog::spec(kind).map(|spec| format!("{GUIDE_PAGE}#{}", spec.guide))
}

/// Opens a step's guide in the default browser (CR-046 §7). The UI names the
/// step, never an address, and nothing about the user goes with it.
#[tauri::command]
pub fn open_step_guide(state: State<'_, AppState>, kind: String) -> Result<(), CommandError> {
    crate::license_gate::require(&state, licensing::Perm::WorkflowView)?;
    let Some(url) = guide_url(&kind) else {
        return Err(CommandError {
            code: "STEP_UNKNOWN",
            message: "Bước này không có trong danh mục.".to_string(),
        });
    };
    tauri_plugin_opener::open_url(&url, None::<&str>).map_err(|error| {
        log::warn!("guide not opened: {error}");
        CommandError {
            code: "GUIDE_NOT_OPENED",
            message: format!("Không mở được trình duyệt. Sao chép địa chỉ này: {url}"),
        }
    })
}

/// The node catalog with port types, parameters and the source codes.
#[tauri::command]
pub fn get_workflow_catalog(
    state: State<'_, AppState>,
) -> Result<WorkflowCatalogView, CommandError> {
    crate::license_gate::require(&state, licensing::Perm::WorkflowView)?;
    use workflow_engine::catalog::{CATALOG, DataType};
    let data_types = [
        DataType::SourceFile,
        DataType::ValidationReport,
        DataType::DailyReport,
        DataType::InvoiceDetail,
        DataType::ReturnDetail,
        DataType::SourceTable,
        DataType::SourceFiles,
        DataType::ReconcileTable,
        DataType::Findings,
        DataType::Signal,
    ]
    .into_iter()
    .map(|data| DataTypeView {
        data,
        label: data.label(),
    })
    .collect();
    let database = lock_database(&state)?;
    let (_, codes) =
        import_engine::profile_store::active_source_codes(&database.conn).map_err(|error| {
            CommandError {
                code: error.code(),
                message: "Không đọc được mã các loại tệp.".to_string(),
            }
        })?;
    Ok(WorkflowCatalogView {
        schema_version: workflow_engine::model::SCHEMA_VERSION,
        nodes: CATALOG,
        data_types,
        source_codes: codes.codes,
    })
}

fn problems_view(problems: Vec<workflow_engine::WorkflowError>) -> Vec<WorkflowProblemView> {
    problems
        .into_iter()
        .map(|problem| WorkflowProblemView {
            code: problem.code,
            message: problem.message,
            node: problem.node,
            edge: problem.edge,
        })
        .collect()
}

/// Checks a definition being edited without saving it. Empty = can be saved.
#[tauri::command]
pub fn check_workflow(
    definition: serde_json::Value,
    state: State<'_, AppState>,
) -> Result<Vec<WorkflowProblemView>, CommandError> {
    crate::license_gate::require(&state, licensing::Perm::WorkflowView)?;
    Ok(problems_view(workflow_store::check(
        &definition.to_string(),
    )))
}

/// CR-023 §3.5 "Lưu": rewrites `version` in place (no new version) and
/// removes its draft.
#[tauri::command]
pub fn overwrite_workflow_version(
    key: String,
    version: i64,
    definition: serde_json::Value,
    state: State<'_, AppState>,
) -> Result<(), CommandError> {
    crate::license_gate::require_or_owner(&state, licensing::Perm::WorkflowEdit, |conn, actor| {
        workflow_store::is_owner(conn, &key, actor)
    })?;
    let database = lock_database(&state)?;
    workflow_store::overwrite_version(&database.conn, &key, version, &definition.to_string())
        .map_err(|error| store_error(&error))
}

/// The working draft of one version (CR-007, WF-101), if any.
#[tauri::command]
pub fn get_version_draft(
    key: String,
    version: i64,
    state: State<'_, AppState>,
) -> Result<Option<VersionDraftView>, CommandError> {
    crate::license_gate::require(&state, licensing::Perm::WorkflowView)?;
    let database = lock_database(&state)?;
    let draft = workflow_store::version_draft(&database.conn, &key, version)
        .map_err(|error| store_error(&error))?;
    Ok(draft.map(|draft| VersionDraftView {
        base_version: draft.base_version,
        // Stored by save_version_draft from a JSON object; unreadable would be a bug.
        definition: serde_json::from_str(&draft.definition).unwrap_or(serde_json::Value::Null),
        updated_at: draft.updated_at,
    }))
}

/// "Lưu nháp": overwrites the draft of `version`; no version is made (CR-007).
#[tauri::command]
pub fn save_version_draft(
    key: String,
    version: i64,
    definition: serde_json::Value,
    state: State<'_, AppState>,
) -> Result<(), CommandError> {
    crate::license_gate::require_or_owner(&state, licensing::Perm::WorkflowEdit, |conn, actor| {
        workflow_store::is_owner(conn, &key, actor)
    })?;
    let database = lock_database(&state)?;
    workflow_store::save_version_draft(&database.conn, &key, version, &definition.to_string())
        .map_err(|error| store_error(&error))
}

/// "Bỏ bản nháp": removes the draft of `version` (CR-007).
#[tauri::command]
pub fn discard_version_draft(
    key: String,
    version: i64,
    state: State<'_, AppState>,
) -> Result<(), CommandError> {
    crate::license_gate::require_or_owner(&state, licensing::Perm::WorkflowEdit, |conn, actor| {
        workflow_store::is_owner(conn, &key, actor)
    })?;
    let database = lock_database(&state)?;
    workflow_store::discard_version_draft(&database.conn, &key, version)
        .map_err(|error| store_error(&error))
}

/// Creates a workflow from `definition` (a "Bấm chạy" step for a new one, or
/// a copy of another workflow's version) as its v1 draft; returns its key
/// (WF-086, WF-FR-015).
#[tauri::command]
pub fn create_workflow(
    name: String,
    definition: serde_json::Value,
    source_key: Option<String>,
    source_version: Option<i64>,
    state: State<'_, AppState>,
) -> Result<String, CommandError> {
    // CR-042 §2: a copy of one's own workflow; a new one still needs the permission.
    let actor = crate::license_gate::require_or_owner(
        &state,
        licensing::Perm::WorkflowEdit,
        |conn, actor| {
            source_key
                .as_deref()
                .zip(source_version)
                .map_or(Ok(false), |(key, _)| {
                    workflow_store::is_owner(conn, key, actor)
                })
        },
    )?;
    let database = lock_database(&state)?;
    let source = source_key.as_deref().zip(source_version);
    workflow_store::create_workflow_from(
        &database.conn,
        &actor,
        &name,
        &definition.to_string(),
        source,
    )
    .map_err(|error| store_error(&error))
}

/// "Đổi tên": only the display name; versions and runs stay (WF-086).
#[tauri::command]
pub fn rename_workflow(
    key: String,
    name: String,
    state: State<'_, AppState>,
) -> Result<(), CommandError> {
    let actor = crate::license_gate::require_or_owner(
        &state,
        licensing::Perm::WorkflowEdit,
        |conn, actor| workflow_store::is_owner(conn, &key, actor),
    )?;
    let database = lock_database(&state)?;
    workflow_store::rename_workflow(&database.conn, &actor, &key, &name)
        .map_err(|error| store_error(&error))
}

/// "Lưu trữ": hidden from the default list, never deleted (WF-086).
#[tauri::command]
pub fn archive_workflow(key: String, state: State<'_, AppState>) -> Result<(), CommandError> {
    let actor = crate::license_gate::require_or_owner(
        &state,
        licensing::Perm::WorkflowEdit,
        |conn, actor| workflow_store::is_owner(conn, &key, actor),
    )?;
    let database = lock_database(&state)?;
    workflow_store::archive_workflow(&database.conn, &actor, &key)
        .map_err(|error| store_error(&error))
}

/// "Hiện lại" an archived workflow (WF-086).
#[tauri::command]
pub fn restore_workflow(key: String, state: State<'_, AppState>) -> Result<(), CommandError> {
    let actor = crate::license_gate::require_or_owner(
        &state,
        licensing::Perm::WorkflowEdit,
        |conn, actor| workflow_store::is_owner(conn, &key, actor),
    )?;
    let database = lock_database(&state)?;
    workflow_store::restore_workflow(&database.conn, &actor, &key)
        .map_err(|error| store_error(&error))
}

// ---------------------------------------------------------------------------
// Running from the editor (WF-078)
// ---------------------------------------------------------------------------

/// One step of a run started from the editor: codes and counts only.
#[derive(Debug, serde::Serialize)]
#[serde(rename_all = "camelCase")]
pub struct EditorNodeView {
    pub node_id: String,
    pub node_kind: String,
    pub status: &'static str,
    pub error_code: Option<String>,
    /// LNK-003: the file that stopped the step.
    pub error_file: Option<String>,
    pub records_in: usize,
    pub records_out: usize,
    /// CR-019: the finding codes this step produces.
    pub rule_codes: Vec<String>,
    /// CR-044 §5: how many records each output of a "Phân loại" step got.
    pub branches: Vec<audit_core::workflow::Branch>,
}

/// Where a user check's finding comes from: a file, its sheet and rows.
#[derive(Debug, serde::Serialize)]
#[serde(rename_all = "camelCase")]
pub struct EditorSourceView {
    pub file_name: String,
    pub sheet: String,
    pub rows: Vec<u32>,
}

/// One finding of a run started from the editor, stored or not.
#[derive(Debug, serde::Serialize)]
#[serde(rename_all = "camelCase")]
pub struct EditorFindingView {
    pub rule_code: String,
    pub severity: &'static str,
    pub title: String,
    pub message: String,
    /// `USER_DEFINED` for a user check ("Quy tắc do bạn tạo").
    pub origin: Option<String>,
    pub record: Option<String>,
    /// The rows it blames: numbers, or "Tất cả" for the whole order.
    pub rows_text: String,
    /// The step that made it.
    pub node_id: Option<String>,
    pub sources: Vec<EditorSourceView>,
}

/// A run started from the editor: a trial (nothing stored) or a real run.
#[derive(Debug, serde::Serialize)]
#[serde(rename_all = "camelCase")]
pub struct EditorRunView {
    pub trial: bool,
    pub trial_reasons: Vec<String>,
    pub status: &'static str,
    pub nodes: Vec<EditorNodeView>,
    pub workflow_run_id: Option<String>,
    pub audit_run_id: Option<String>,
    pub findings: Vec<EditorFindingView>,
    /// The records that passed every step, and those not decided.
    pub records: audit_core::passed::RunRecords,
    /// CR-022: each "Đối soát" step's table and the checks by record, as a stored run shows them.
    pub reconciles: Vec<RunReconcileView>,
    pub checks: Vec<RunCheckView>,
    /// CR-023: what "Lưu lần đối soát" sends back; `None` for a draft run.
    pub inputs: Option<serde_json::Value>,
    /// CR-023: what each "Lọc bảng" step kept (first rows only).
    pub filters: Vec<FilterTableView>,
    /// Each "Kiểm tra" step's input lines and every record's result.
    pub check_tables: Vec<CheckTableView>,
    /// CR-042 §5: the workbooks written, as full paths.
    pub exported: Vec<String>,
    /// CR-046 §3.1: the files of the folders this run did not read.
    pub skipped: Vec<SkippedFileView>,
    /// CMB-003: "Gộp các tệp" step → what it did.
    pub combined: std::collections::BTreeMap<String, audit_core::combine::Summary>,
    /// CR-046 §3.3: "Lọc dòng" step → what its range of days left out.
    pub ranged: std::collections::BTreeMap<String, audit_core::workflow::Ranged>,
    /// CMB-003: when not empty, nothing ran: the user picks a file for each.
    pub conflicts: std::collections::BTreeMap<String, Vec<audit_core::combine::Conflict>>,
}

/// A "Kiểm tra" step after a run: the lines it read and each record's result.
#[derive(Debug, serde::Serialize)]
#[serde(rename_all = "camelCase")]
pub struct CheckTableView {
    pub node_id: String,
    pub input: Option<FilterTableView>,
    pub total: usize,
    pub results: Vec<CheckResultView>,
}

/// One record's result: where it is (file rows or keys), the outcome, the
/// severity when flagged and each criterion's truth by id.
#[derive(Debug, serde::Serialize)]
#[serde(rename_all = "camelCase")]
pub struct CheckResultView {
    pub record: serde_json::Value,
    pub outcome: audit_core::criteria::Outcome,
    pub severity: Option<audit_core::finding::Severity>,
    pub criteria: Vec<(String, audit_core::criteria::Truth)>,
    pub has_finding: bool,
    /// CR-044 §5.2: the lines of a group, by their place in `input`.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub lines: Vec<CheckLineView>,
}

#[derive(Debug, serde::Serialize)]
pub struct CheckLineView {
    pub index: usize,
    pub outcome: audit_core::criteria::Outcome,
    pub severity: Option<audit_core::finding::Severity>,
}

fn filter_view(t: audit_core::workflow_store::FilterTable) -> FilterTableView {
    FilterTableView {
        node_id: t.node_id,
        port: t.port,
        file_name: t.file_name,
        files: t.files,
        parts: t.parts,
        sources: t.sources,
        sheet: t.sheet,
        columns: t.columns,
        total: t.total,
        filtered_rows: t.filtered_rows,
        rows: t.rows,
        issues: t.issues,
    }
}

/// The file, sheet and rows a finding's evidence points at.
pub(crate) fn evidence_sources(evidence: &serde_json::Value) -> Vec<EditorSourceView> {
    evidence["sources"]
        .as_array()
        .map(|sources| {
            sources
                .iter()
                .map(|source| EditorSourceView {
                    file_name: source["file_name"].as_str().unwrap_or_default().to_string(),
                    sheet: source["sheet"].as_str().unwrap_or_default().to_string(),
                    rows: serde_json::from_value(source["rows"].clone()).unwrap_or_default(),
                })
                .collect()
        })
        .unwrap_or_default()
}

fn editor_finding(finding: audit_core::Finding) -> EditorFindingView {
    let evidence = &finding.evidence;
    let text = |key: &str| evidence[key].as_str().map(str::to_string);
    let sources = evidence_sources(evidence);
    EditorFindingView {
        origin: text("origin"),
        record: text("record"),
        rows_text: audit_core::user_steps::rows_text(evidence),
        node_id: text("node"),
        sources,
        rule_code: finding.rule_code,
        severity: finding.severity.as_str(),
        title: finding.title,
        message: finding.message,
    }
}

/// The files picked for each step, by step id.
type PickedFiles = std::collections::BTreeMap<String, Vec<String>>;

fn paths_of(files: PickedFiles) -> std::collections::BTreeMap<String, Vec<std::path::PathBuf>> {
    files
        .into_iter()
        .map(|(node, paths)| (node, paths.into_iter().map(Into::into).collect()))
        .collect()
}

/// CR-046 §3.1: the files of a step's folder left out of a run over the days
/// `from`..=`to`.
#[derive(Debug, serde::Deserialize)]
pub struct LeftOutFiles {
    from: String,
    to: String,
    files: Vec<audit_core::skipped::LeftOut>,
}

type LeftOut = std::collections::BTreeMap<String, LeftOutFiles>;

/// What the user chose in the run dialog besides the files.
#[derive(Debug, Default, serde::Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct RunChoices {
    store: bool,
    /// CR-042 §5: where "Xuất Excel" steps write.
    output_dir: Option<String>,
    left_out: LeftOut,
    /// CMB-003: "Gộp các tệp" step → the files picked for orders that differ.
    choices: Choices,
    /// CR-046 §3.3: "Lọc dòng" step → the days picked for it.
    ranges: Ranges,
}

type Ranges = std::collections::BTreeMap<String, audit_core::workflow::Days>;

type Choices = std::collections::BTreeMap<String, Vec<audit_core::combine::Choice>>;

fn rest_of(
    left_out: LeftOut,
) -> Result<std::collections::BTreeMap<String, FolderRest>, CommandError> {
    left_out
        .into_iter()
        .map(|(step, LeftOutFiles { from, to, files })| {
            let (from, to) = (run_date(&from)?, run_date(&to)?);
            Ok((step, FolderRest::Look { from, to, files }))
        })
        .collect()
}

fn run_date(date: &str) -> Result<String, CommandError> {
    let date = date.trim();
    if crate::commands::is_iso_date(date) {
        Ok(date.to_string())
    } else {
        Err(crate::commands::invalid_date(date))
    }
}

/// Runs a saved version of a workflow for `date` with the files of
/// each file step, keyed by step id. CR-023: kept in memory only, unless `store`
/// ("Luôn lưu khi chạy"); the result's `inputs` let "Lưu lần đối soát"
/// ([`save_workflow_run`]) store it later. Logs carry step ids, codes and
/// counts only, never paths or cell values.
#[tauri::command]
pub async fn run_workflow_from_editor<R: tauri::Runtime>(
    key: String,
    version: i64,
    date: String,
    files: PickedFiles,
    options: Option<RunChoices>,
    app: AppHandle<R>,
) -> Result<EditorRunView, CommandError> {
    let date = run_date(&date)?;
    let RunChoices {
        store,
        output_dir,
        left_out,
        choices,
        ranges,
    } = options.unwrap_or_default();
    let rest = rest_of(left_out)?;
    in_background(app, move |state, conn| {
        crate::license_gate::require(state, licensing::Perm::WorkflowRun)?;
        // CR-042 §5: "Xuất Excel" takes data out of the app.
        if output_dir.is_some() {
            crate::license_gate::require(state, licensing::Perm::RunExport)?;
        }
        let options = workflow_store::RunOptions {
            store,
            output_dir: output_dir.map(Into::into),
            rest,
            cache: Some(std::sync::Arc::clone(&state.read_cache)),
            choices,
            ranges,
        };
        workflow_store::run_with(conn, &key, version, &date, &paths_of(files), options)
            .map(editor_run_view)
            .map_err(|error| crate::commands::audit_error(&error))
    })
    .await
}

/// CR-023 "Lưu lần đối soát": stores the run `run_workflow_from_editor`
/// showed, run again with the same files (refused if changed) and the same
/// definition versions, given back as its `inputs`.
#[tauri::command]
pub async fn save_workflow_run<R: tauri::Runtime>(
    key: String,
    version: i64,
    date: String,
    inputs: serde_json::Value,
    app: AppHandle<R>,
) -> Result<EditorRunView, CommandError> {
    let date = run_date(&date)?;
    in_background(app, move |state, conn| {
        crate::license_gate::require(state, licensing::Perm::WorkflowRun)?;
        workflow_store::save_editor_run(conn, &key, version, &date, &inputs)
            .map(editor_run_view)
            .map_err(|error| crate::commands::audit_error(&error))
    })
    .await
}

/// CR-019: "Chạy thử" in the editor runs its unsaved definition once and
/// stores nothing, not even the run log.
#[tauri::command]
pub async fn run_workflow_draft<R: tauri::Runtime>(
    definition: serde_json::Value,
    date: String,
    files: PickedFiles,
    options: Option<RunChoices>,
    app: AppHandle<R>,
) -> Result<EditorRunView, CommandError> {
    let date = run_date(&date)?;
    // A trial neither stores nor exports.
    let RunChoices {
        left_out,
        choices,
        ranges,
        ..
    } = options.unwrap_or_default();
    let rest = rest_of(left_out)?;
    in_background(app, move |state, conn| {
        crate::license_gate::require(state, licensing::Perm::WorkflowRun)?;
        let options = workflow_store::RunOptions {
            rest,
            choices,
            ranges,
            cache: Some(std::sync::Arc::clone(&state.read_cache)),
            ..workflow_store::RunOptions::default()
        };
        workflow_store::run_draft_with(
            conn,
            &definition.to_string(),
            &date,
            &paths_of(files),
            options,
        )
        .map(editor_run_view)
        .map_err(|error| crate::commands::audit_error(&error))
    })
    .await
}

/// CR-044 §6: what a "Ghép bảng" step of the editor's definition does with
/// sample files, and why each candidate is left out. Nothing is stored; the
/// message of an error is the code of what stopped it, put in words by the UI.
#[tauri::command]
pub async fn preview_link<R: tauri::Runtime>(
    definition: serde_json::Value,
    step: String,
    files: PickedFiles,
    query: String,
    app: AppHandle<R>,
) -> Result<audit_core::link::LinkPreview, CommandError> {
    in_background(app, move |state, conn| {
        crate::license_gate::require(state, licensing::Perm::WorkflowView)?;
        let seen = workflow_store::preview_link(
            conn,
            &definition.to_string(),
            &step,
            &paths_of(files),
            &query,
        )
        .map_err(|error| match error {
            audit_core::repository::AuditError::Workflow { code } => CommandError {
                code: "WORKFLOW_FAILED",
                message: code,
            },
            error => crate::commands::audit_error(&error),
        })?;
        log::info!("link preview: records={}", seen.total);
        Ok(seen)
    })
    .await
}

fn editor_run_view(run: workflow_store::EditorRun) -> EditorRunView {
    let mut rule_codes = run.rule_codes;
    let mut problem_files = run.problem_files;
    let mut branches = run.branches;
    EditorRunView {
        trial: run.mode == audit_core::definition_store::RunMode::Trial,
        trial_reasons: run.trial_reasons,
        status: run.status.as_str(),
        nodes: run
            .nodes
            .into_iter()
            .map(|node| EditorNodeView {
                status: node.status.as_str(),
                node_kind: node.node_kind,
                error_code: node.error_code,
                error_file: problem_files.remove(&node.node_id),
                records_in: node.records_in,
                records_out: node.records_out,
                rule_codes: rule_codes.remove(&node.node_id).unwrap_or_default(),
                branches: branches.remove(&node.node_id).unwrap_or_default(),
                node_id: node.node_id,
            })
            .collect(),
        exported: run
            .exported
            .iter()
            .map(|path| path.to_string_lossy().into_owned())
            .collect(),
        skipped: run
            .skipped
            .into_values()
            .flatten()
            .map(Into::into)
            .collect(),
        combined: run.combined,
        records: run.records,
        ranged: run.ranged,
        conflicts: run.conflicts,
        workflow_run_id: run.workflow_run_id,
        audit_run_id: run.audit_run_id,
        inputs: run.inputs,
        // A trial stores nothing, so its findings have no id; the order names them.
        checks: run
            .findings
            .iter()
            .enumerate()
            .filter_map(|(n, f)| check_view(format!("trial-{n}"), f))
            .collect(),
        reconciles: run
            .reconciles
            .into_iter()
            .map(std::sync::Arc::unwrap_or_clone)
            .map(|table| RunReconcileView {
                left: RunTableSideView {
                    file_name: audit_core::user_steps::file_names(&table.left),
                    files: table.left.iter().map(|f| f.file_name.clone()).collect(),
                    sheet: audit_core::user_steps::sheet_names(&table.left),
                    name: table.left_name,
                },
                right: RunTableSideView {
                    file_name: audit_core::user_steps::file_names(&table.right),
                    files: table.right.iter().map(|f| f.file_name.clone()).collect(),
                    sheet: audit_core::user_steps::sheet_names(&table.right),
                    name: table.right_name,
                },
                node_id: table.node,
                set_key: table.set.key,
                set_version: table.set.version,
                table: serde_json::json!(table.table),
            })
            .collect(),
        findings: run.findings.into_iter().map(editor_finding).collect(),
        filters: run.filters.into_iter().map(filter_view).collect(),
        check_tables: run
            .check_tables
            .into_iter()
            .map(|t| CheckTableView {
                node_id: t.node_id,
                input: t.input.map(filter_view),
                total: t.total,
                results: t
                    .results
                    .into_iter()
                    .map(|r| CheckResultView {
                        record: r.record_ref,
                        outcome: r.outcome,
                        severity: r.severity,
                        criteria: r.criteria,
                        has_finding: r.has_finding,
                        lines: r
                            .lines
                            .into_iter()
                            .map(|l| CheckLineView {
                                index: l.index,
                                outcome: l.outcome,
                                severity: l.severity,
                            })
                            .collect(),
                    })
                    .collect(),
            })
            .collect(),
    }
}

/// One side of a stored reconciliation table: no cell values.
#[derive(Debug, serde::Serialize)]
#[serde(rename_all = "camelCase")]
pub struct RunTableSideView {
    pub file_name: String,
    /// Every file by its number in the rows (LNK-003).
    pub files: Vec<String>,
    pub sheet: String,
    /// The schema name the step read the file with.
    pub name: String,
}

/// A "Đối soát" step's table as stored with its run (WF-093).
#[derive(Debug, serde::Serialize)]
#[serde(rename_all = "camelCase")]
pub struct RunReconcileView {
    pub node_id: String,
    pub set_key: String,
    pub set_version: i64,
    pub left: RunTableSideView,
    pub right: RunTableSideView,
    /// The table as a preview returns it (`ReconcileTableData`).
    pub table: serde_json::Value,
}

/// A failing rule of a multi-rule check (WF-091).
#[derive(Debug, serde::Serialize)]
pub struct FailedRuleView {
    pub id: String,
    pub name: String,
    pub message: String,
    pub severity: String,
}

/// A user check's finding on one record, with its failing rules and rows.
#[derive(Debug, serde::Serialize)]
#[serde(rename_all = "camelCase")]
pub struct RunCheckView {
    pub finding_id: String,
    pub rule_code: String,
    pub title: String,
    pub message: String,
    pub severity: &'static str,
    /// `INSUFFICIENT_DATA` when the record lacked data.
    pub outcome: Option<String>,
    pub record: Option<String>,
    /// The rows it blames: numbers, or "Tất cả" for the whole order.
    pub rows_text: String,
    pub failed_rules: Vec<FailedRuleView>,
    pub sources: Vec<EditorSourceView>,
}

/// A user check's finding as the result table shows it; `None` for others.
fn check_view(id: String, f: &audit_core::finding::Finding) -> Option<RunCheckView> {
    if f.evidence["origin"] != audit_core::user_steps::USER_DEFINED
        || !f.evidence["criteria_set"].is_object()
    {
        return None;
    }
    Some(RunCheckView {
        finding_id: id,
        rule_code: f.rule_code.clone(),
        title: f.title.clone(),
        message: f.message.clone(),
        severity: f.severity.as_str(),
        outcome: f.evidence["outcome"].as_str().map(str::to_string),
        record: f.evidence["record"].as_str().map(str::to_string),
        rows_text: audit_core::user_steps::rows_text(&f.evidence),
        failed_rules: f.evidence["failed_rules"]
            .as_array()
            .map(|rules| {
                rules
                    .iter()
                    .map(|r| FailedRuleView {
                        id: r["id"].as_str().unwrap_or_default().to_string(),
                        name: r["name"].as_str().unwrap_or_default().to_string(),
                        message: r["message"].as_str().unwrap_or_default().to_string(),
                        severity: r["severity"].as_str().unwrap_or_default().to_string(),
                    })
                    .collect()
            })
            .unwrap_or_default(),
        sources: evidence_sources(&f.evidence),
    })
}

/// What a stored run shows in its result table (WF-093).
#[derive(Debug, serde::Serialize)]
pub struct RunResultsView {
    pub reconciles: Vec<RunReconcileView>,
    pub checks: Vec<RunCheckView>,
}

/// The result tables of a stored run: its reconciliation tables (empty for a
/// run stored before WF-093) and its user checks' findings by record. Read
/// only; the files are not read again.
#[tauri::command]
pub fn load_run_results(
    run_id: String,
    state: State<'_, AppState>,
) -> Result<RunResultsView, CommandError> {
    crate::license_gate::require(&state, licensing::Perm::RunView)?;
    let database = lock_database(&state)?;
    let run = repository::load_run(&database.conn, &run_id)
        .map_err(|error| crate::commands::review_error(&error))?;
    let stored = repository::load_reconcile_results(&database.conn, &run_id)
        .map_err(|error| CommandError::database("Không đọc được bảng đối soát", &error))?;
    let side = |file: &serde_json::Value| RunTableSideView {
        file_name: file["file_name"].as_str().unwrap_or_default().to_string(),
        // Several files are listed under `files`; one is the side itself.
        files: file["files"]
            .as_array()
            .into_iter()
            .flatten()
            .filter_map(|f| f["file_name"].as_str().map(str::to_string))
            .collect(),
        sheet: file["sheet"].as_str().unwrap_or_default().to_string(),
        name: file["name"].as_str().unwrap_or_default().to_string(),
    };
    let reconciles = stored
        .into_iter()
        .map(|table| RunReconcileView {
            left: side(&table.left),
            right: side(&table.right),
            node_id: table.node_id,
            set_key: table.def_key,
            set_version: table.def_version,
            table: table.table,
        })
        .collect();
    let checks = run
        .findings
        .iter()
        .filter_map(|f| check_view(f.id.clone(), f))
        .collect();
    Ok(RunResultsView { reconciles, checks })
}

/// The records of a stored run that passed or were not decided, or those of one step.
#[tauri::command]
pub async fn load_run_records<R: tauri::Runtime>(
    run_id: String,
    node_id: Option<String>,
    app: AppHandle<R>,
) -> Result<audit_core::passed::RunRecords, CommandError> {
    // One outcome per record: a large run has hundreds of thousands.
    in_background(app, move |state, conn| {
        crate::license_gate::require(state, licensing::Perm::RunView)?;
        audit_core::passed::load_records(conn, &run_id, node_id.as_deref())
            .map_err(|error| CommandError::database("Không đọc được các dòng đạt", &error))
    })
    .await
}

/// CR-023: a "Lọc bảng" step's kept columns and first lines after a run;
/// CR-027: also the table a "Gom nhóm" step made, with its issues.
#[derive(Debug, serde::Serialize)]
#[serde(rename_all = "camelCase")]
pub struct FilterTableView {
    pub node_id: String,
    /// CMB-003: "table", or another list of "Gộp các tệp".
    pub port: &'static str,
    pub file_name: String,
    /// Every file by its number in the rows (LNK-003).
    pub files: Vec<String>,
    /// CR-044 §4: the tables joined into each row, and the files to read its
    /// source lines from; empty for other tables.
    pub parts: Vec<String>,
    pub sources: Vec<workflow_store::TableFile>,
    pub sheet: String,
    pub columns: Vec<import_engine::source_schema::ColumnSpec>,
    pub total: usize,
    pub filtered_rows: usize,
    pub rows: Vec<import_engine::source_table::TableRecord>,
    pub issues: Vec<import_engine::source_table::TableIssue>,
}

#[cfg(test)]
mod tests {
    use workflow_engine::catalog::CATALOG;

    use super::guide_url;

    /// CR-046 AC-15: every step has a section, an address made only from the
    /// catalog, and nothing else gets one.
    #[test]
    fn every_step_has_a_guide_and_an_unknown_kind_has_none() {
        for spec in CATALOG {
            let url = guide_url(spec.kind).unwrap();
            let section = url.split_once("/loai-buoc/#").unwrap().1;
            assert!(!section.is_empty(), "{}", spec.kind);
            assert!(
                section
                    .bytes()
                    .all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || b == b'-'),
                "{section}"
            );
        }
        assert_eq!(guide_url("https://example.com"), None);
        assert_eq!(guide_url("table.filter#x"), None);
    }
}
