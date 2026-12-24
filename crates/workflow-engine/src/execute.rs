//! Runs a validated workflow (WF-011, WF-FR-003).
//!
//! The executor knows no accounting: a [`NodeHandler`] does the work of each
//! node and returns what it produced. The executor decides only what runs:
//!
//! - nodes run in the validated topological order, each at most once;
//! - a node set up wrongly (`ValidatedWorkflow::broken`) is `FAILED` without
//!   running, so the other branches still run (CR-042 §3);
//! - a node runs when each connected input has a value; otherwise it is
//!   `SKIPPED`, naming the root cause (a failed node, a port left empty by a
//!   node that succeeded, or a branch not taken);
//! - an input that collects several edges (`flow.merge_findings`) runs with
//!   the values it has and records the missing ones, so one failed step does
//!   not hide the findings of independent steps;
//! - the run is `COMPLETED` only when everything ran, `FAILED` when nothing
//!   was stored, `PARTIAL` otherwise. It is never shown as complete when a
//!   step did not run (`spec.md` §7.2).

use std::collections::{BTreeMap, HashMap};
use std::time::Instant;

use serde::Serialize;

use crate::catalog::{self, DataType, NodeSpec};
use crate::model::Node;
use crate::validate::ValidatedWorkflow;

/// Values on each input port, in edge declaration order.
#[derive(Debug, Clone)]
pub struct Inputs<D> {
    ports: BTreeMap<String, Vec<D>>,
}

impl<D> Inputs<D> {
    /// The single value of a port, if any.
    #[must_use]
    pub fn one(&self, port: &str) -> Option<&D> {
        self.ports.get(port).and_then(|values| values.first())
    }

    /// Every value of a port (several for a collecting port).
    #[must_use]
    pub fn all(&self, port: &str) -> &[D] {
        self.ports.get(port).map_or(&[], Vec::as_slice)
    }

    pub fn ports(&self) -> impl Iterator<Item = (&str, &[D])> {
        self.ports
            .iter()
            .map(|(port, values)| (port.as_str(), values.as_slice()))
    }
}

/// What a node produced.
#[derive(Debug, Clone)]
pub enum Outcome<D> {
    /// Output ports left out carry nothing: a data port left out blocks what
    /// follows (e.g. a file with validation errors); a signal port left out is
    /// a branch not taken.
    Succeeded {
        outputs: BTreeMap<String, D>,
        records_in: usize,
        records_out: usize,
    },
    /// Stable error code only: node logs never carry cell values (WF-FR-004).
    Failed { code: String },
    /// A required column or value is missing; nothing is guessed.
    InsufficientData { code: String },
}

/// Does the work of each node.
pub trait NodeHandler {
    type Data: Clone;

    fn run(
        &mut self,
        node: &Node,
        spec: &NodeSpec,
        inputs: &Inputs<Self::Data>,
    ) -> Outcome<Self::Data>;
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "SCREAMING_SNAKE_CASE")]
pub enum NodeRunStatus {
    Succeeded,
    Failed,
    Skipped,
    InsufficientData,
}

impl NodeRunStatus {
    #[must_use]
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Succeeded => "SUCCEEDED",
            Self::Failed => "FAILED",
            Self::Skipped => "SKIPPED",
            Self::InsufficientData => "INSUFFICIENT_DATA",
        }
    }
}

/// Why a node did not run; always the root cause, not the nearest skip.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(tag = "kind", rename_all = "SCREAMING_SNAKE_CASE")]
pub enum SkipReason {
    /// A node it depends on failed or lacked data.
    UpstreamFailed { node: String },
    /// A node it depends on succeeded but left this data port empty.
    Blocked { node: String, port: String },
    /// A branch node chose the other way: not a problem.
    BranchNotTaken { node: String, port: String },
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct NodeRun {
    pub node_id: String,
    pub node_kind: String,
    pub status: NodeRunStatus,
    pub skip: Option<SkipReason>,
    pub error_code: Option<String>,
    pub records_in: usize,
    pub records_out: usize,
    pub duration_ms: u64,
    /// For a collecting input: upstream nodes whose values did not arrive.
    pub missing_inputs: Vec<String>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "SCREAMING_SNAKE_CASE")]
pub enum RunStatus {
    Completed,
    Partial,
    Failed,
}

impl RunStatus {
    #[must_use]
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Completed => "COMPLETED",
            Self::Partial => "PARTIAL",
            Self::Failed => "FAILED",
        }
    }
}

#[derive(Debug, Clone)]
pub struct RunReport<D> {
    pub status: RunStatus,
    /// One entry per node, in execution order.
    pub nodes: Vec<NodeRun>,
    outputs: HashMap<(String, String), D>,
}

impl<D> RunReport<D> {
    #[must_use]
    pub fn node(&self, id: &str) -> Option<&NodeRun> {
        self.nodes.iter().find(|run| run.node_id == id)
    }

    /// What a node put on an output port.
    #[must_use]
    pub fn output(&self, node: &str, port: &str) -> Option<&D> {
        self.outputs.get(&(node.to_string(), port.to_string()))
    }
}

fn not_run(
    node: &Node,
    status: NodeRunStatus,
    skip: Option<SkipReason>,
    error_code: Option<String>,
) -> NodeRun {
    NodeRun {
        node_id: node.id.clone(),
        node_kind: node.kind.clone(),
        status,
        skip,
        error_code,
        records_in: 0,
        records_out: 0,
        duration_ms: 0,
        missing_inputs: Vec::new(),
    }
}

/// Why `node.port` gave nothing, given how that node ended.
fn missing_reason(
    from: &str,
    port: &str,
    runs: &HashMap<String, NodeRun>,
    workflow: &ValidatedWorkflow,
) -> SkipReason {
    let Some(run) = runs.get(from) else {
        return SkipReason::UpstreamFailed {
            node: from.to_string(),
        };
    };
    match run.status {
        NodeRunStatus::Skipped => run.skip.clone().unwrap_or(SkipReason::UpstreamFailed {
            node: from.to_string(),
        }),
        NodeRunStatus::Failed | NodeRunStatus::InsufficientData => SkipReason::UpstreamFailed {
            node: from.to_string(),
        },
        NodeRunStatus::Succeeded => {
            if workflow.output_type(from, port) == Some(DataType::Signal) {
                SkipReason::BranchNotTaken {
                    node: from.to_string(),
                    port: port.to_string(),
                }
            } else {
                SkipReason::Blocked {
                    node: from.to_string(),
                    port: port.to_string(),
                }
            }
        }
    }
}

fn is_collecting(spec: &NodeSpec, port: &str) -> bool {
    spec.input(port).is_some_and(|input| input.many)
}

/// Runs `workflow` with `handler`.
///
/// # Panics
///
/// Never for a [`ValidatedWorkflow`]: its node types are all in the catalog.
pub fn execute<H: NodeHandler>(
    workflow: &ValidatedWorkflow,
    handler: &mut H,
) -> RunReport<H::Data> {
    let nodes: HashMap<&str, &Node> = workflow
        .workflow
        .nodes
        .iter()
        .map(|node| (node.id.as_str(), node))
        .collect();
    let mut outputs: HashMap<(String, String), H::Data> = HashMap::new();
    let mut runs: HashMap<String, NodeRun> = HashMap::new();
    let mut ordered = Vec::new();

    for id in &workflow.order {
        let node = nodes[id.as_str()];
        let spec = catalog::spec(&node.kind).expect("validated node type");

        let mut ports: BTreeMap<String, Vec<H::Data>> = BTreeMap::new();
        let mut missing: Vec<(String, SkipReason)> = Vec::new();
        let mut blocked: Option<SkipReason> = None;
        for edge in workflow.workflow.edges.iter().filter(|e| e.to.node == *id) {
            let key = (edge.from.node.clone(), edge.from.port.clone());
            if let Some(value) = outputs.get(&key) {
                ports
                    .entry(edge.to.port.clone())
                    .or_default()
                    .push(value.clone());
                continue;
            }
            let reason = missing_reason(&edge.from.node, &edge.from.port, &runs, workflow);
            if is_collecting(spec, &edge.to.port) {
                missing.push((edge.from.node.clone(), reason));
            } else if blocked.is_none() {
                blocked = Some(reason);
            }
        }
        // A collecting port with nothing at all cannot run either.
        if blocked.is_none() {
            for port in spec.inputs.iter().filter(|p| p.many && p.required) {
                if !ports.contains_key(port.name)
                    && let Some((_, reason)) = missing.first()
                {
                    blocked = Some(reason.clone());
                }
            }
        }

        let run = if let Some(code) = workflow.broken.get(id) {
            not_run(node, NodeRunStatus::Failed, None, Some(code.clone()))
        } else if let Some(reason) = blocked {
            not_run(node, NodeRunStatus::Skipped, Some(reason), None)
        } else {
            let inputs = Inputs { ports };
            let started = Instant::now();
            let outcome = handler.run(node, spec, &inputs);
            let duration_ms = u64::try_from(started.elapsed().as_millis()).unwrap_or(u64::MAX);
            let mut run = NodeRun {
                node_id: node.id.clone(),
                node_kind: node.kind.clone(),
                status: NodeRunStatus::Succeeded,
                skip: None,
                error_code: None,
                records_in: 0,
                records_out: 0,
                duration_ms,
                missing_inputs: missing
                    .iter()
                    .filter(|(_, reason)| !matches!(reason, SkipReason::BranchNotTaken { .. }))
                    .map(|(node, _)| node.clone())
                    .collect(),
            };
            match outcome {
                Outcome::Succeeded {
                    outputs: produced,
                    records_in,
                    records_out,
                } => {
                    run.records_in = records_in;
                    run.records_out = records_out;
                    for (port, value) in produced {
                        // Only declared ports travel on.
                        if workflow.output_type(&node.id, &port).is_some() {
                            outputs.insert((node.id.clone(), port), value);
                        }
                    }
                }
                Outcome::Failed { code } => {
                    run.status = NodeRunStatus::Failed;
                    run.error_code = Some(code);
                }
                Outcome::InsufficientData { code } => {
                    run.status = NodeRunStatus::InsufficientData;
                    run.error_code = Some(code);
                }
            }
            run
        };
        runs.insert(node.id.clone(), run.clone());
        ordered.push(run);
    }

    let status = run_status(&ordered);
    RunReport {
        status,
        nodes: ordered,
        outputs,
    }
}

fn run_status(runs: &[NodeRun]) -> RunStatus {
    let has_store = runs.iter().any(|run| run.node_kind == "output.store_run");
    let stored = runs
        .iter()
        .any(|run| run.node_kind == "output.store_run" && run.status == NodeRunStatus::Succeeded);
    let trigger_failed = runs
        .iter()
        .any(|run| run.node_kind.starts_with("trigger.") && run.status != NodeRunStatus::Succeeded);
    if trigger_failed || (has_store && !stored) {
        return RunStatus::Failed;
    }
    let everything_ran = runs.iter().all(|run| {
        run.missing_inputs.is_empty()
            && (run.status == NodeRunStatus::Succeeded
                || matches!(run.skip, Some(SkipReason::BranchNotTaken { .. })))
    });
    if everything_ran {
        RunStatus::Completed
    } else {
        RunStatus::Partial
    }
}

#[cfg(test)]
mod tests {
    use serde_json::{Value, json};

    use super::*;

    /// Puts `node.port` on every output and one the step does not have.
    #[derive(Default)]
    struct Fake {
        got: HashMap<String, String>,
    }

    impl NodeHandler for Fake {
        type Data = String;

        fn run(
            &mut self,
            node: &Node,
            spec: &NodeSpec,
            inputs: &Inputs<String>,
        ) -> Outcome<String> {
            if let Some(table) = inputs.one("table") {
                self.got.insert(node.id.clone(), table.clone());
            }
            let mut names: Vec<String> = catalog::outputs_of(spec, &node.params)
                .into_iter()
                .map(|output| output.name)
                .collect();
            names.push("class:gone".to_string());
            Outcome::Succeeded {
                outputs: names
                    .into_iter()
                    .map(|name| (name.clone(), format!("{}.{name}", node.id)))
                    .collect(),
                records_in: 0,
                records_out: 0,
            }
        }
    }

    /// CR-044 §5.1: each class's output reaches only the step wired to it.
    /// In here because a workflow with "Phân loại" is refused until LNK-005.
    #[test]
    fn outputs_worked_out_from_parameters_carry_their_own_value() {
        let edge = |from: &str, port: &str, to: &str, input: &str| json!({ "from": { "node": from, "port": port }, "to": { "node": to, "port": input } });
        let check =
            |id: &str| json!({ "id": id, "type": "check.criteria", "params": { "criteria": "x" } });
        let workflow: Value = json!({
            "schema_version": 1,
            "name": "Nhánh",
            "nodes": [
                { "id": "start", "type": "trigger.manual", "params": {} },
                { "id": "f1", "type": "source.excel", "params": { "schema": "s" } },
                { "id": "split", "type": "table.classify", "params": { "classes": [{ "id": "k1", "name": "A" }, { "id": "k2", "name": "B" }] } },
                check("one"), check("two"), check("every"),
            ],
            "edges": [
                edge("start", "start", "f1", "start"),
                edge("f1", "table", "split", "table"),
                edge("split", "class:k1", "one", "table"),
                edge("split", "class:k2", "two", "table"),
                edge("split", "all", "every", "table"),
            ]
        });
        let (validated, errors) =
            crate::validate::inspect(serde_json::from_value(workflow).unwrap()).unwrap();
        let codes: Vec<_> = errors.iter().map(|error| error.code).collect();
        assert_eq!(codes, ["NODE_RESERVED"]);

        let mut fake = Fake::default();
        let report = execute(&validated, &mut fake);
        assert_eq!(report.status, RunStatus::Completed);
        assert_eq!(fake.got["one"], "split.class:k1");
        assert_eq!(fake.got["two"], "split.class:k2");
        assert_eq!(fake.got["every"], "split.all");
        assert_eq!(report.output("split", "class:gone"), None);
    }
}
