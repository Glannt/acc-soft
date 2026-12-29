//! Refuses any workflow the engine could not run safely (WF-FR-001), listing
//! every problem with the node or edge at fault.

use std::collections::{BTreeMap, BTreeSet, HashMap, HashSet, VecDeque};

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
    /// CR-042 §3: steps set up wrongly, with the code of their first problem.
    /// They fail without running. Empty unless made by [`validate_partial`].
    pub broken: BTreeMap<String, String>,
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
    validate(parse(json)?)
}

fn parse(json: &str) -> Result<Workflow, Vec<WorkflowError>> {
    serde_json::from_str(json).map_err(|error| {
        vec![WorkflowError::new(
            "WORKFLOW_SCHEMA_INVALID",
            format!("Định nghĩa workflow không đúng cấu trúc: {error}"),
        )]
    })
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
            ParamKind::Color { .. } => value
                .as_str()
                .is_some_and(|v| crate::catalog::parse_color(v).is_some()),
            ParamKind::List {
                max_items,
                max_chars,
            } => value.as_array().is_some_and(|items| {
                (1..=max_items).contains(&items.len())
                    && items.iter().all(|item| {
                        item.as_str()
                            .is_some_and(|v| !v.trim().is_empty() && v.chars().count() <= max_chars)
                    })
            }),
            ParamKind::Totals {
                max_items,
                max_columns,
                max_chars,
            } => totals_valid(value, max_items, max_columns, max_chars),
            ParamKind::Classes {
                max_items,
                max_chars,
            } => classes_valid(value, spec, max_items, max_chars),
            ParamKind::Split {
                max_items,
                max_chars,
            } => split_valid(value, max_items, max_chars),
            ParamKind::Link { .. } => link_valid(value, param.kind),
        };
        if !valid {
            let expected = expected(param.kind);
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

/// What a parameter must look like, in words.
fn expected(kind: ParamKind) -> String {
    match kind {
        ParamKind::Choice { options } => format!("một trong: {}", options.join(", ")),
        ParamKind::Version => "số phiên bản từ 1 trở lên".to_string(),
        ParamKind::Text { max } => format!("chữ, tối đa {max} ký tự"),
        ParamKind::Color { .. } => "màu dạng #RRGGBB".to_string(),
        ParamKind::List {
            max_items,
            max_chars,
        } => format!("danh sách 1–{max_items} mục, mỗi mục tối đa {max_chars} ký tự"),
        ParamKind::Totals {
            max_items,
            max_columns,
            ..
        } => format!(
            "1–{max_items} tổng, mỗi tổng có mã, tên không trùng và 1–{max_columns} cột (bảng trái hoặc phải)"
        ),
        ParamKind::Classes {
            max_items,
            max_chars,
        } => format!(
            "1–{max_items} loại, mỗi loại có mã (chữ thường, số, _ hoặc -) và tên không trùng nhau hay trùng tên nhánh có sẵn, tên tối đa {max_chars} ký tự"
        ),
        ParamKind::Split {
            max_items,
            max_chars,
        } => format!(
            "cột cần tách, 1–{max_items} giá trị không trùng nhau, mỗi giá trị tối đa {max_chars} ký tự, và cột cần cộng khi cộng dồn"
        ),
        ParamKind::Link {
            max_keys,
            max_conditions,
            max_columns,
            ..
        } => format!(
            "tên bảng ghép, 1–{max_keys} cặp cột khóa, tối đa {max_conditions} điều kiện, lệch giờ là số phút nguyên và 1–{max_columns} cột lấy ra"
        ),
    }
}

/// CR-034: the shape of a "Tính tổng" list; ids and names unique. Whether a
/// column exists and is Tiền / Số lượng is checked when the step runs.
fn totals_valid(value: &Value, max_items: usize, max_columns: usize, max_chars: usize) -> bool {
    fn text(v: Option<&Value>, max_chars: usize) -> Option<&str> {
        v.and_then(Value::as_str)
            .filter(|t| !t.trim().is_empty() && t.chars().count() <= max_chars)
    }
    let Some(items) = value.as_array() else {
        return false;
    };
    let mut ids = HashSet::new();
    let mut names = HashSet::new();
    (1..=max_items).contains(&items.len())
        && items.iter().all(|item| {
            let (Some(id), Some(name)) = (
                text(item.get("id"), max_chars),
                text(item.get("name"), max_chars),
            ) else {
                return false;
            };
            let columns = item.get("columns").and_then(Value::as_array);
            ids.insert(id.trim())
                && names.insert(name.trim().to_lowercase())
                && columns.is_some_and(|cols| {
                    (1..=max_columns).contains(&cols.len())
                        && cols.iter().all(|c| {
                            matches!(
                                c.get("side").and_then(Value::as_str),
                                Some("left" | "right")
                            ) && text(c.get("column"), max_chars).is_some()
                        })
                })
        })
}

/// CR-044 §5.1: the shape of a list of classes; ids unique, and names too,
/// also against the step's fixed outputs ("Tất cả").
fn classes_valid(value: &Value, spec: &NodeSpec, max_items: usize, max_chars: usize) -> bool {
    let mut ids = HashSet::new();
    let mut names: HashSet<String> = spec
        .outputs
        .iter()
        .filter_map(|port| Some(port.label?.to_lowercase()))
        .collect();
    value.as_array().is_some_and(|items| {
        (1..=max_items).contains(&items.len())
            && items.iter().all(|item| {
                let text = |key: &str| item.get(key).and_then(Value::as_str);
                let (Some(id), Some(name)) = (text("id"), text("name")) else {
                    return false;
                };
                item.as_object().is_some_and(|fields| fields.len() == 2)
                    && valid_id(id)
                    && !name.trim().is_empty()
                    && name.chars().count() <= max_chars
                    && ids.insert(id)
                    && names.insert(name.trim().to_lowercase())
            })
    })
}

/// CR-046 §3.5: the shape of a "Tách thành cột" parameter. Values are compared
/// as the step compares them; `other` is the id of the column for the rest.
/// Whether the columns exist is checked when the step runs.
fn split_valid(value: &Value, max_items: usize, max_chars: usize) -> bool {
    let text = |item: &Value, key: &str| {
        item.get(key)
            .and_then(Value::as_str)
            .map(str::trim)
            .filter(|t| !t.is_empty() && t.chars().count() <= max_chars)
            .map(str::to_lowercase)
    };
    let sum = match value.get("how").and_then(Value::as_str) {
        Some("sum") => true,
        Some("count") => false,
        _ => return false,
    };
    let mut ids = HashSet::from(["other".to_string()]);
    let mut values = HashSet::new();
    value
        .as_object()
        .is_some_and(|fields| fields.len() == if sum { 4 } else { 3 })
        && text(value, "column").is_some()
        && text(value, "measure").is_some() == sum
        && value
            .get("values")
            .and_then(Value::as_array)
            .is_some_and(|items| {
                (1..=max_items).contains(&items.len())
                    && items.iter().all(|item| {
                        let id = item.get("id").and_then(Value::as_str);
                        item.as_object().is_some_and(|fields| fields.len() == 2)
                            && id.is_some_and(|id| valid_id(id) && ids.insert(id.to_string()))
                            && text(item, "value").is_some_and(|v| values.insert(v))
                    })
            })
}

/// CR-044 §4: the shape of a "Ghép bảng" parameter. Whether the columns exist
/// and can be compared is checked when the step runs.
fn link_valid(value: &Value, kind: ParamKind) -> bool {
    let ParamKind::Link {
        max_keys,
        max_conditions,
        max_columns,
        max_minutes,
        max_chars,
    } = kind
    else {
        return false;
    };
    let texts = |item: &Value, fields: &[&str]| {
        fields.iter().all(|field| {
            item.get(*field)
                .and_then(Value::as_str)
                .is_some_and(|t| !t.trim().is_empty() && t.chars().count() <= max_chars)
        })
    };
    let only = |item: &Value, fields: &[&str]| {
        item.as_object()
            .is_some_and(|o| o.keys().all(|key| fields.contains(&key.as_str())))
    };
    let one_of = |item: &Value, field: &str, options: &[&str]| {
        item.get(field)
            .and_then(Value::as_str)
            .is_some_and(|v| options.contains(&v))
    };
    let list = |field: &str| value.get(field).and_then(Value::as_array);
    let minutes = |item: &Value, field: &str| {
        item.get(field)
            .is_none_or(|m| m.as_u64().is_some_and(|m| m <= u64::from(max_minutes)))
    };
    only(
        value,
        &["id", "name", "keys", "conditions", "time", "columns"],
    ) && value
        .get("id")
        .and_then(Value::as_str)
        .is_some_and(valid_id)
        && texts(value, &["name"])
        && list("keys").is_some_and(|keys| {
            (1..=max_keys).contains(&keys.len())
                && keys
                    .iter()
                    .all(|k| only(k, &["left", "right"]) && texts(k, &["left", "right"]))
        })
        && value.get("conditions").is_none_or(|conditions| {
            conditions.as_array().is_some_and(|conditions| {
                conditions.len() <= max_conditions
                    && conditions.iter().all(|c| {
                        only(c, &["left", "op", "right"])
                            && texts(c, &["left", "right"])
                            && one_of(c, "op", &["EQ", "NE", "GT", "LT"])
                    })
            })
        })
        && value.get("time").is_none_or(|time| {
            only(time, &["left", "right", "before_minutes", "after_minutes"])
                && texts(time, &["left", "right"])
                && minutes(time, "before_minutes")
                && minutes(time, "after_minutes")
        })
        && list("columns").is_some_and(|columns| {
            (1..=max_columns).contains(&columns.len())
                && columns.iter().all(|c| {
                    only(c, &["side", "column", "key", "name"])
                        && texts(c, &["column", "key", "name"])
                        && one_of(c, "side", &["left", "right"])
                })
        })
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
        if catalog::merges_days(&node.kind, &node.params)
            && !node.params.contains_key("code_column")
        {
            errors.push(
                WorkflowError::new(
                    "PARAM_MISSING",
                    format!(
                        "Bước “{id}” gộp nhiều ngày nên cần chọn “Cột mã đơn” để báo mã có ở nhiều tệp."
                    ),
                )
                .at_node(id),
            );
        }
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
        let out = catalog::outputs_of(from_spec, params_of(workflow, graph, from))
            .into_iter()
            .find(|output| output.name == edge.from.port);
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

        let given = out.data;
        let wanted = resolve(&inp.data, params_of(workflow, graph, to));
        if let (Some(given), Some(wanted)) = (given, wanted)
            && given != wanted
        {
            let message = if given == DataType::SourceFiles {
                "Lấy cả thư mục chỉ nối được vào Gộp các tệp.".to_string()
            } else {
                format!(
                    "Cạnh {}: cổng “{}” của “{from}” cho {}, nhưng cổng “{}” của “{to}” cần {}.",
                    i + 1,
                    edge.from.port,
                    given.label(),
                    edge.to.port,
                    wanted.label()
                )
            };
            errors.push(WorkflowError::new("EDGE_TYPE_MISMATCH", message).at_edge(i));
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
            "Workflow cần đúng một bước kích hoạt (Bắt đầu hoặc Theo thư mục).".to_string(),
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

    // CR-023: findings are gathered from every step after the run; no step
    // has to reach a store step any more (FINDINGS_NOT_STORED is gone).
}

/// Validates a parsed workflow.
///
/// # Errors
///
/// Every problem found, each with a stable code and its node or edge.
pub fn validate(workflow: Workflow) -> Result<ValidatedWorkflow, Vec<WorkflowError>> {
    let (validated, errors) = inspect(workflow)?;
    if errors.is_empty() {
        Ok(validated)
    } else {
        Err(errors)
    }
}

/// CR-042 §3: a workflow still being edited, to run as far as it goes. A
/// step with a problem, or with a bad edge into it, is in
/// [`ValidatedWorkflow::broken`]; the rest runs.
///
/// # Errors
///
/// The problems that leave no step to blame or nothing safe to run.
pub fn validate_partial(json: &str) -> Result<ValidatedWorkflow, Vec<WorkflowError>> {
    const FATAL: &[&str] = &[
        "NODE_ID_INVALID",
        "NODE_ID_DUPLICATE",
        "NODE_TYPE_UNKNOWN",
        "NODE_RESERVED",
        "EDGE_NODE_UNKNOWN",
        "TRIGGER_MISSING",
    ];
    let (mut validated, errors) = inspect(parse(json)?)?;
    if errors.iter().any(|e| FATAL.contains(&e.code)) {
        return Err(errors);
    }
    for error in errors {
        // A bad edge is the problem of the step it feeds.
        let step = error
            .edge
            .map(|i| validated.workflow.edges[i].to.node.clone())
            .or(error.node);
        if let Some(step) = step {
            validated
                .broken
                .entry(step)
                .or_insert_with(|| error.code.to_string());
        }
    }
    Ok(validated)
}

/// The workflow with every problem that names what is wrong; `Err` when
/// it cannot be looked at.
pub(crate) fn inspect(
    workflow: Workflow,
) -> Result<(ValidatedWorkflow, Vec<WorkflowError>), Vec<WorkflowError>> {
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

    let (mut order, stuck) = topological_order(&workflow, &graph);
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

    let mut outputs = HashMap::new();
    for node in &workflow.nodes {
        let Some(spec) = graph.specs.get(node.id.as_str()) else {
            continue;
        };
        for output in catalog::outputs_of(spec, &node.params) {
            if let Some(data) = output.data {
                outputs.insert((node.id.clone(), output.name), data);
            }
        }
    }
    // Steps in or after a loop have no order; only a partial run lists them.
    let broken = stuck
        .iter()
        .map(|&i| (workflow.nodes[i].id.clone(), "WORKFLOW_CYCLE".to_string()))
        .collect();
    order.extend(stuck);
    let order = order
        .into_iter()
        .map(|i| workflow.nodes[i].id.clone())
        .collect();
    let validated = ValidatedWorkflow {
        workflow,
        order,
        broken,
        outputs,
    };
    Ok((validated, errors))
}
