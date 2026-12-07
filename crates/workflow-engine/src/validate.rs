//! Refuses any workflow the engine could not run safely (WF-FR-001), listing
//! every problem with the node or edge at fault.

use std::collections::{BTreeSet, HashMap, HashSet, VecDeque};

use serde::Serialize;
use serde_json::{Map, Value};

use crate::catalog::{self, DataType, NodeSpec, NodeStatus, ParamKind, resolve};
use crate::model::{SCHEMA_VERSION, Workflow};

const MAX_NODES: usize = 100;
const MAX_EDGES: usize = 400;
const MAX_NAME_CHARS: usize = 80;
const MAX_ID_CHARS: usize = 40;

/// One problem. `code` is stable; `message` is Vietnamese; `node` is the
/// node id and `edge` the 0-based edge index when the problem has one.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct WorkflowError {
    pub code: &'static str,
    pub message: String,
    pub node: Option<String>,
    pub edge: Option<usize>,
}

impl WorkflowError {
    fn new(code: &'static str, message: String) -> Self {
        Self {
            code,
            message,
            node: None,
            edge: None,
        }
    }

    fn at_node(mut self, node: &str) -> Self {
        self.node = Some(node.to_string());
        self
    }

    fn at_edge(mut self, edge: usize) -> Self {
        self.edge = Some(edge);
        self
    }
}

/// A workflow that passed every check, with its execution order.
#[derive(Debug, Clone, PartialEq)]
pub struct ValidatedWorkflow {
    pub workflow: Workflow,
    /// Node ids in topological order; ties keep declaration order, so the
    /// same definition always runs in the same order.
    pub order: Vec<String>,
    outputs: HashMap<(String, String), DataType>,
}

impl ValidatedWorkflow {
    /// Data type of an output port once parameters are applied.
    #[must_use]
    pub fn output_type(&self, node: &str, port: &str) -> Option<DataType> {
        self.outputs
            .get(&(node.to_string(), port.to_string()))
            .copied()
    }
}

/// Parses and validates a stored definition.
///
/// # Errors
///
/// Every problem found; `WORKFLOW_SCHEMA_INVALID` alone when the JSON does
/// not have the workflow shape.
pub fn validate_json(json: &str) -> Result<ValidatedWorkflow, Vec<WorkflowError>> {
    let workflow: Workflow = serde_json::from_str(json).map_err(|error| {
        vec![WorkflowError::new(
            "WORKFLOW_SCHEMA_INVALID",
            format!("Định nghĩa workflow không đúng cấu trúc: {error}"),
        )]
    })?;
    validate(workflow)
}

fn valid_id(id: &str) -> bool {
    !id.is_empty()
        && id.len() <= MAX_ID_CHARS
        && id
            .chars()
            .all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == '_' || c == '-')
}

fn check_params(
    node: &str,
    spec: &NodeSpec,
    params: &Map<String, Value>,
    errors: &mut Vec<WorkflowError>,
) {
    for name in params.keys() {
        if !spec.params.iter().any(|param| param.name == name) {
            errors.push(
                WorkflowError::new(
                    "PARAM_UNKNOWN",
                    format!("Bước “{node}” không có tham số “{name}”."),
                )
                .at_node(node),
            );
        }
    }
    for param in spec.params {
        let Some(value) = params.get(param.name) else {
            if param.required {
                errors.push(
                    WorkflowError::new(
                        "PARAM_MISSING",
                        format!(
                            "Bước “{node}” thiếu tham số bắt buộc “{}” ({}).",
                            param.label, param.name
                        ),
                    )
                    .at_node(node),
                );
            }
            continue;
        };
        let valid = match param.kind {
            ParamKind::Choice { options } => value.as_str().is_some_and(|v| options.contains(&v)),
            ParamKind::Version => value.as_i64().is_some_and(|v| v >= 1),
            ParamKind::Text { max } => value
                .as_str()
                .is_some_and(|v| !v.trim().is_empty() && v.chars().count() <= max),
        };
        if !valid {
            let expected = match param.kind {
                ParamKind::Choice { options } => format!("một trong: {}", options.join(", ")),
                ParamKind::Version => "số phiên bản từ 1 trở lên".to_string(),
                ParamKind::Text { max } => format!("chữ, tối đa {max} ký tự"),
            };
            errors.push(
                WorkflowError::new(
                    "PARAM_INVALID",
                    format!(
                        "Bước “{node}”: tham số “{}” ({}) = {value} không hợp lệ, cần {expected}.",
                        param.label, param.name
                    ),
                )
                .at_node(node),
            );
        }
    }
}

struct Graph<'w> {
    /// Node id → declaration index, first occurrence only.
    index: HashMap<&'w str, usize>,
    /// Catalog spec of each declared node with a known type.
    specs: HashMap<&'w str, &'static NodeSpec>,
    /// Edges whose two ends are declared nodes: (from, to) indexes.
    links: Vec<(usize, usize)>,
}

fn check_nodes<'w>(workflow: &'w Workflow, errors: &mut Vec<WorkflowError>) -> Graph<'w> {
    let mut index = HashMap::new();
    let mut specs = HashMap::new();
    for (i, node) in workflow.nodes.iter().enumerate() {
        let id = node.id.as_str();
        if !valid_id(id) {
            errors.push(
                WorkflowError::new(
                    "NODE_ID_INVALID",
                    format!(
                        "Mã bước “{id}” chỉ được dùng chữ thường không dấu, số, “_” và “-” (tối đa {MAX_ID_CHARS} ký tự)."
                    ),
                )
                .at_node(id),
            );
        }
        if index.insert(id, i).is_some() {
            errors.push(
                WorkflowError::new("NODE_ID_DUPLICATE", format!("Mã bước “{id}” bị trùng."))
                    .at_node(id),
            );
            index.insert(id, index[id].min(i));
            continue;
        }
        let Some(spec) = catalog::spec(&node.kind) else {
            errors.push(
                WorkflowError::new(
                    "NODE_TYPE_UNKNOWN",
                    format!(
                        "Bước “{id}” có loại “{}” không có trong danh mục của ứng dụng.",
                        node.kind
                    ),
                )
                .at_node(id),
            );
            continue;
        };
        if spec.status == NodeStatus::Reserved {
            errors.push(
                WorkflowError::new(
                    "NODE_RESERVED",
                    format!(
                        "Bước “{id}” ({}) chưa dùng được: {}",
                        spec.label, spec.description
                    ),
                )
                .at_node(id),
            );
        }
        check_params(id, spec, &node.params, errors);
        specs.insert(id, spec);
    }
    Graph {
        index,
        specs,
        links: Vec::new(),
    }
}

fn params_of<'w>(workflow: &'w Workflow, graph: &Graph<'_>, id: &str) -> &'w Map<String, Value> {
    &workflow.nodes[graph.index[id]].params
}

fn check_edges(
    workflow: &Workflow,
    graph: &mut Graph<'_>,
    errors: &mut Vec<WorkflowError>,
) -> HashMap<(String, String), usize> {
    let mut connected: HashMap<(String, String), usize> = HashMap::new();
    for (i, edge) in workflow.edges.iter().enumerate() {
        let (from, to) = (edge.from.node.as_str(), edge.to.node.as_str());
        let mut ends_known = true;
        for id in [from, to] {
            if !graph.index.contains_key(id) {
                ends_known = false;
                errors.push(
                    WorkflowError::new(
                        "EDGE_NODE_UNKNOWN",
                        format!(
                            "Cạnh {} nối tới bước “{id}” không có trong workflow.",
                            i + 1
                        ),
                    )
                    .at_edge(i),
                );
            }
        }
        if !ends_known {
            continue;
        }
        graph.links.push((graph.index[from], graph.index[to]));

        let (Some(from_spec), Some(to_spec)) = (graph.specs.get(from), graph.specs.get(to)) else {
            continue;
        };
        let out = from_spec.output(&edge.from.port);
        let inp = to_spec.input(&edge.to.port);
        for (port, node, missing) in [
            (&edge.from.port, from, out.is_none()),
            (&edge.to.port, to, inp.is_none()),
        ] {
            if missing {
                errors.push(
                    WorkflowError::new(
                        "EDGE_PORT_UNKNOWN",
                        format!("Cạnh {}: bước “{node}” không có cổng “{port}”.", i + 1),
                    )
                    .at_edge(i)
                    .at_node(node),
                );
            }
        }
        let (Some(out), Some(inp)) = (out, inp) else {
            continue;
        };

        let count = connected
            .entry((to.to_string(), edge.to.port.clone()))
            .or_insert(0);
        *count += 1;
        if *count == 2 && !inp.many {
            errors.push(
                WorkflowError::new(
                    "INPUT_ALREADY_CONNECTED",
                    format!("Cổng “{}” của bước “{to}” chỉ nhận một cạnh.", edge.to.port),
                )
                .at_edge(i)
                .at_node(to),
            );
        }

        let given = resolve(&out.data, params_of(workflow, graph, from));
        let wanted = resolve(&inp.data, params_of(workflow, graph, to));
        if let (Some(given), Some(wanted)) = (given, wanted)
            && given != wanted
        {
            errors.push(
                WorkflowError::new(
                    "EDGE_TYPE_MISMATCH",
                    format!(
                        "Cạnh {}: cổng “{}” của “{from}” cho {}, nhưng cổng “{}” của “{to}” cần {}.",
                        i + 1,
                        edge.from.port,
                        given.label(),
                        edge.to.port,
                        wanted.label()
                    ),
                )
                .at_edge(i),
            );
        }
    }
    connected
}

fn check_inputs(
    workflow: &Workflow,
    graph: &Graph<'_>,
    connected: &HashMap<(String, String), usize>,
    errors: &mut Vec<WorkflowError>,
) {
    for node in &workflow.nodes {
        let Some(spec) = graph.specs.get(node.id.as_str()) else {
            continue;
        };
        for port in spec.inputs.iter().filter(|port| port.required) {
            if !connected.contains_key(&(node.id.clone(), port.name.to_string())) {
                errors.push(
                    WorkflowError::new(
                        "INPUT_UNCONNECTED",
                        format!("Bước “{}” chưa được nối vào cổng “{}”.", node.id, port.name),
                    )
                    .at_node(&node.id),
                );
            }
        }
        // A node whose inputs are all optional (a check reading a file table or
        // a reconciliation table) takes exactly one of them.
        if spec.inputs.len() > 1 && spec.inputs.iter().all(|port| !port.required) {
            let count = spec
                .inputs
                .iter()
                .filter(|port| connected.contains_key(&(node.id.clone(), port.name.to_string())))
                .count();
            if count != 1 {
                errors.push(
                    WorkflowError::new(
                        if count == 0 {
                            "INPUT_UNCONNECTED"
                        } else {
                            "INPUT_CHOICE_AMBIGUOUS"
                        },
                        format!("Bước “{}” cần nối đúng một cổng vào.", node.id),
                    )
                    .at_node(&node.id),
                );
            }
        }
    }
}

/// Kahn's algorithm; ready nodes taken in declaration order.
fn topological_order(workflow: &Workflow, graph: &Graph<'_>) -> (Vec<usize>, Vec<usize>) {
    let count = workflow.nodes.len();
    let mut indegree = vec![0_usize; count];
    let mut next: Vec<Vec<usize>> = vec![Vec::new(); count];
    for &(from, to) in &graph.links {
        indegree[to] += 1;
        next[from].push(to);
    }
    let declared: BTreeSet<usize> = graph.index.values().copied().collect();
    let mut ready: BTreeSet<usize> = declared
        .iter()
        .copied()
        .filter(|&i| indegree[i] == 0)
        .collect();
    let mut order = Vec::new();
    while let Some(i) = ready.pop_first() {
        order.push(i);
        for &to in &next[i] {
            indegree[to] -= 1;
            if indegree[to] == 0 {
                ready.insert(to);
            }
        }
    }
    let placed: HashSet<usize> = order.iter().copied().collect();
    let stuck = declared
        .into_iter()
        .filter(|i| !placed.contains(i))
        .collect();
    (order, stuck)
}

fn reachable(graph: &Graph<'_>, count: usize, from: impl IntoIterator<Item = usize>) -> Vec<bool> {
    let mut next: Vec<Vec<usize>> = vec![Vec::new(); count];
    for &(a, b) in &graph.links {
        next[a].push(b);
    }
    let mut seen = vec![false; count];
    let mut queue: VecDeque<usize> = from.into_iter().collect();
    while let Some(i) = queue.pop_front() {
        if std::mem::replace(&mut seen[i], true) {
            continue;
        }
        queue.extend(next[i].iter().copied());
    }
    seen
}

/// The nodes the `findings` port of `node` feeds.
fn findings_targets(workflow: &Workflow, graph: &Graph<'_>, node: &str) -> Vec<usize> {
    workflow
        .edges
        .iter()
        .filter(|e| e.from.node == node && e.from.port == "findings")
        .filter_map(|e| graph.index.get(e.to.node.as_str()).copied())
        .collect()
}

/// WF-104: the `findings` port of `node` leads to a store step.
#[must_use]
pub fn findings_reach_store(workflow: &Workflow, node: &str) -> bool {
    let mut errors = Vec::new();
    let mut graph = check_nodes(workflow, &mut errors);
    check_edges(workflow, &mut graph, &mut errors);
    let starts = findings_targets(workflow, &graph, node);
    if starts.is_empty() {
        return false;
    }
    let seen = reachable(&graph, workflow.nodes.len(), starts);
    workflow.nodes.iter().enumerate().any(|(i, n)| {
        seen[i]
            && graph
                .specs
                .get(n.id.as_str())
                .is_some_and(|s| NodeSpec::is_store(s))
    })
}

fn check_graph(workflow: &Workflow, graph: &Graph<'_>, errors: &mut Vec<WorkflowError>) {
    let id_of = |i: usize| workflow.nodes[i].id.as_str();
    let spec_of = |i: usize| graph.specs.get(id_of(i)).copied();
    let declared: Vec<usize> = {
        let mut all: Vec<usize> = graph.index.values().copied().collect();
        all.sort_unstable();
        all
    };

    let triggers: Vec<usize> = declared
        .iter()
        .copied()
        .filter(|&i| spec_of(i).is_some_and(NodeSpec::is_trigger))
        .collect();
    match triggers.as_slice() {
        [] => errors.push(WorkflowError::new(
            "TRIGGER_MISSING",
            "Workflow cần đúng một bước kích hoạt (Bấm chạy hoặc Theo thư mục).".to_string(),
        )),
        [_] => {}
        [_, extra @ ..] => {
            for &i in extra {
                errors.push(
                    WorkflowError::new(
                        "TRIGGER_MULTIPLE",
                        "Workflow chỉ được có một bước kích hoạt.".to_string(),
                    )
                    .at_node(id_of(i)),
                );
            }
        }
    }

    let count = workflow.nodes.len();
    if !triggers.is_empty() {
        let seen = reachable(graph, count, triggers.iter().copied());
        for &i in &declared {
            if !seen[i] {
                errors.push(
                    WorkflowError::new(
                        "NODE_UNREACHABLE",
                        format!(
                            "Bước “{}” không nối từ bước kích hoạt nên sẽ không bao giờ chạy.",
                            id_of(i)
                        ),
                    )
                    .at_node(id_of(i)),
                );
            }
        }
    }

    // Owner 07/12/2026: a check step's findings must reach the store, as rule steps' did.
    // WF-104: so must a reconcile step's findings port once it is connected
    // (whether its set reports anything is checked where sets are read:
    // `audit_core::workflow_store::check_with_definitions`).
    for &rule in &declared {
        let starts: Vec<usize> = match spec_of(rule).map(|spec| spec.kind) {
            Some("check.criteria") => vec![rule],
            Some("reconcile.tables") => {
                let targets = findings_targets(workflow, graph, id_of(rule));
                if targets.is_empty() {
                    continue;
                }
                targets
            }
            _ => continue,
        };
        let downstream = reachable(graph, count, starts);
        let stored = declared
            .iter()
            .any(|&i| downstream[i] && spec_of(i).is_some_and(NodeSpec::is_store));
        if !stored {
            errors.push(
                WorkflowError::new(
                    "FINDINGS_NOT_STORED",
                    format!(
                        "Kết quả của bước “{}” không đi tới “Lưu lần đối soát”, nên sẽ không xem lại được.",
                        id_of(rule)
                    ),
                )
                .at_node(id_of(rule)),
            );
        }
    }
}

/// Validates a parsed workflow.
///
/// # Errors
///
/// Every problem found, each with a stable code and its node or edge.
pub fn validate(workflow: Workflow) -> Result<ValidatedWorkflow, Vec<WorkflowError>> {
    if workflow.schema_version != SCHEMA_VERSION {
        return Err(vec![WorkflowError::new(
            "WORKFLOW_SCHEMA_VERSION",
            format!(
                "Workflow dùng định dạng phiên bản {}; ứng dụng này đọc phiên bản {SCHEMA_VERSION}.",
                workflow.schema_version
            ),
        )]);
    }
    let mut errors = Vec::new();
    let name = workflow.name.trim();
    if name.is_empty() {
        errors.push(WorkflowError::new(
            "WORKFLOW_NAME_BLANK",
            "Workflow chưa có tên.".to_string(),
        ));
    } else if name.chars().count() > MAX_NAME_CHARS {
        errors.push(WorkflowError::new(
            "WORKFLOW_NAME_TOO_LONG",
            format!("Tên workflow dài quá {MAX_NAME_CHARS} ký tự."),
        ));
    }
    if workflow.nodes.len() > MAX_NODES || workflow.edges.len() > MAX_EDGES {
        return Err(vec![WorkflowError::new(
            "WORKFLOW_TOO_LARGE",
            format!("Workflow tối đa {MAX_NODES} bước và {MAX_EDGES} cạnh."),
        )]);
    }

    let mut graph = check_nodes(&workflow, &mut errors);
    let connected = check_edges(&workflow, &mut graph, &mut errors);
    check_inputs(&workflow, &graph, &connected, &mut errors);

    let (order, stuck) = topological_order(&workflow, &graph);
    if stuck.is_empty() {
        check_graph(&workflow, &graph, &mut errors);
    } else {
        let names: Vec<&str> = stuck
            .iter()
            .map(|&i| workflow.nodes[i].id.as_str())
            .collect();
        errors.push(WorkflowError::new(
            "WORKFLOW_CYCLE",
            format!(
                "Các bước sau tạo thành vòng lặp (hoặc nằm sau vòng lặp) nên không có thứ tự chạy: {}.",
                names.join(", ")
            ),
        ));
    }

    if !errors.is_empty() {
        return Err(errors);
    }

    let mut outputs = HashMap::new();
    for node in &workflow.nodes {
        let spec = graph.specs[node.id.as_str()];
        for port in spec.outputs {
            if let Some(data) = resolve(&port.data, &node.params) {
                outputs.insert((node.id.clone(), port.name.to_string()), data);
            }
        }
    }
    let order = order
        .into_iter()
        .map(|i| workflow.nodes[i].id.clone())
        .collect();
    Ok(ValidatedWorkflow {
        workflow,
        order,
        outputs,
    })
}
