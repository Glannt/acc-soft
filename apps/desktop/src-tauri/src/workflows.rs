//! Read-only commands for the Workflow tab (WF-030, WF-031): the stored
//! workflows, a version drawn as a diagram, the run log and one run's steps.
//! Running again is `commands::rerun_workflow_run`.

use audit_core::workflow_store::{
    self, GraphEdge, GraphNode, NodeLog, RunInputs, RunLog, VersionInfo, WorkflowGraph,
    WorkflowStoreError,
};
use tauri::State;

use crate::AppState;
use crate::commands::{CommandError, lock_database};
use crate::views::{
    WorkflowEdgeView, WorkflowGraphView, WorkflowInputsView, WorkflowNodeRunView, WorkflowNodeView,
    WorkflowRunDetailView, WorkflowRunView, WorkflowSourceView, WorkflowSummaryView,
    WorkflowVersionView,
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
        records_in: node.records_in,
        records_out: node.records_out,
        duration_ms: node.duration_ms,
        missing_inputs: node.missing_inputs,
        rule_codes: node.rule_codes,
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
    }
}

/// Every stored workflow; built-in ones are stored first if missing.
#[tauri::command]
pub fn list_workflows(
    state: State<'_, AppState>,
) -> Result<Vec<WorkflowSummaryView>, CommandError> {
    let database = lock_database(&state)?;
    workflow_store::ensure_builtin_workflows(&database.conn)
        .and_then(|()| workflow_store::list_workflows(&database.conn))
        .map(|workflows| {
            workflows
                .into_iter()
                .map(|w| WorkflowSummaryView {
                    key: w.key,
                    name: w.name,
                    active_version: w.active_version,
                })
                .collect()
        })
        .map_err(|error| CommandError::database("Không đọc được workflow", &error))
}

/// One version of a workflow as a diagram; the active one when `version`
/// is not given (WF-030). Read only.
#[tauri::command]
pub fn get_workflow_graph(
    key: String,
    version: Option<i64>,
    state: State<'_, AppState>,
) -> Result<WorkflowGraphView, CommandError> {
    let database = lock_database(&state)?;
    workflow_store::ensure_builtin_workflows(&database.conn)
        .map_err(|error| CommandError::database("Không đọc được workflow", &error))?;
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
    let database = lock_database(&state)?;
    let limit = limit.unwrap_or(50).clamp(1, MAX_RUNS);
    workflow_store::list_runs(&database.conn, &key, limit)
        .map(|runs| runs.into_iter().map(run_view).collect())
        .map_err(|error| store_error(&error))
}

/// One run with each step's status, counts and duration (WF-031).
#[tauri::command]
pub fn get_workflow_run(
    workflow_run_id: String,
    state: State<'_, AppState>,
) -> Result<WorkflowRunDetailView, CommandError> {
    let database = lock_database(&state)?;
    workflow_store::run_detail(&database.conn, &workflow_run_id)
        .map(|detail| WorkflowRunDetailView {
            run: run_view(detail.run),
            inputs: detail.inputs.map(inputs_view),
            nodes: detail.nodes.into_iter().map(node_run_view).collect(),
            graph: graph_view(detail.graph),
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

/// The node catalog with port types, parameters and the source codes.
#[tauri::command]
pub fn get_workflow_catalog(
    state: State<'_, AppState>,
) -> Result<WorkflowCatalogView, CommandError> {
    use workflow_engine::catalog::{CATALOG, DataType};
    let data_types = [
        DataType::SourceFile,
        DataType::ValidationReport,
        DataType::DailyReport,
        DataType::InvoiceDetail,
        DataType::ReturnDetail,
        DataType::SourceTable,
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
pub fn check_workflow(key: String, definition: serde_json::Value) -> Vec<WorkflowProblemView> {
    problems_view(workflow_store::check(&key, &definition.to_string()))
}

/// Saves a checked definition as a new DRAFT version; it does not run until
/// activated (WF-020).
#[tauri::command]
pub fn save_workflow_draft(
    key: String,
    definition: serde_json::Value,
    note: Option<String>,
    state: State<'_, AppState>,
) -> Result<i64, CommandError> {
    let note = note.map(|n| n.trim().to_string()).filter(|n| !n.is_empty());
    let database = lock_database(&state)?;
    workflow_store::save_draft(
        &database.conn,
        &key,
        &definition.to_string(),
        note.as_deref(),
    )
    .map_err(|error| store_error(&error))
}

/// Makes a saved version the one the Đối soát tab runs; the previous one
/// retires. History is kept.
#[tauri::command]
pub fn activate_workflow_version(
    key: String,
    version: i64,
    note: Option<String>,
    state: State<'_, AppState>,
) -> Result<(), CommandError> {
    let note = note.map(|n| n.trim().to_string()).filter(|n| !n.is_empty());
    let database = lock_database(&state)?;
    workflow_store::activate(&database.conn, &key, version, note.as_deref())
        .map_err(|error| store_error(&error))
}
