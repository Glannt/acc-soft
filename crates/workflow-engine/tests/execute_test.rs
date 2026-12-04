//! WF-011: the executor runs nodes in topological order. A failure stops
//! only the nodes that depend on it; independent branches still run, and a
//! run is never shown as complete when something did not run
//! (WF-FR-003, `spec.md` §7.2).

use std::collections::{BTreeMap, HashMap};

use serde_json::json;
use workflow_engine::catalog::NodeSpec;
use workflow_engine::execute::{
    Inputs, NodeHandler, NodeRunStatus, Outcome, RunStatus, SkipReason, execute,
};
use workflow_engine::template::DAILY_AUDIT;
use workflow_engine::{Node, validate_json};

#[derive(Clone, Copy)]
enum Behaviour {
    Fail,
    Insufficient,
    /// Succeed but leave these output ports empty (validation errors, or the
    /// branch not taken).
    Omit(&'static [&'static str]),
}

/// Records calls; every output carries `node.port`, merged inputs are joined.
#[derive(Default)]
struct Fake {
    behaviour: HashMap<&'static str, Behaviour>,
    calls: Vec<String>,
    seen: HashMap<String, BTreeMap<String, Vec<String>>>,
}

impl NodeHandler for Fake {
    type Data = String;

    fn run(&mut self, node: &Node, spec: &NodeSpec, inputs: &Inputs<String>) -> Outcome<String> {
        self.calls.push(node.id.clone());
        self.seen.insert(
            node.id.clone(),
            inputs
                .ports()
                .map(|(port, values)| (port.to_string(), values.to_vec()))
                .collect(),
        );
        let omit: &[&str] = match self.behaviour.get(node.id.as_str()) {
            Some(Behaviour::Fail) => {
                return Outcome::Failed {
                    code: "TEST_FAILURE".to_string(),
                };
            }
            Some(Behaviour::Insufficient) => {
                return Outcome::InsufficientData {
                    code: "TEST_NO_COLUMN".to_string(),
                };
            }
            Some(Behaviour::Omit(ports)) => ports,
            None if spec.kind == "flow.if_findings" => &["no"],
            None => &[],
        };
        let records_in = inputs.ports().map(|(_, values)| values.len()).sum();
        let outputs: BTreeMap<String, String> = spec
            .outputs
            .iter()
            .filter(|port| !omit.contains(&port.name))
            .map(|port| (port.name.to_string(), format!("{}.{}", node.id, port.name)))
            .collect();
        Outcome::Succeeded {
            records_in,
            records_out: outputs.len(),
            outputs,
        }
    }
}

fn run_template(
    behaviour: &[(&'static str, Behaviour)],
) -> (Fake, workflow_engine::execute::RunReport<String>) {
    let validated = validate_json(DAILY_AUDIT).unwrap();
    let mut fake = Fake {
        behaviour: behaviour.iter().copied().collect(),
        ..Fake::default()
    };
    let report = execute(&validated, &mut fake);
    (fake, report)
}

fn status(report: &workflow_engine::execute::RunReport<String>, node: &str) -> NodeRunStatus {
    report.node(node).unwrap().status
}

#[test]
fn every_node_runs_once_in_order_and_the_run_completes() {
    let validated = validate_json(DAILY_AUDIT).unwrap();
    let (fake, report) = run_template(&[]);
    assert_eq!(report.status, RunStatus::Completed);
    assert_eq!(fake.calls, validated.order);
    assert!(
        report
            .nodes
            .iter()
            .all(|n| n.status == NodeRunStatus::Succeeded)
    );
    // The merge received every rule's findings, in edge order.
    assert_eq!(
        fake.seen["merge"]["findings"],
        [
            "step1_sale.findings",
            "step1_stacked.findings",
            "step2_reconcile.findings",
            "step4_returns.findings"
        ]
    );
    assert_eq!(fake.seen["step2_reconcile"]["daily"], ["daily_store.data"]);
    assert_eq!(
        report.output("save", "findings"),
        Some(&"save.findings".to_string())
    );
}

#[test]
fn a_file_that_fails_validation_stops_its_branch_but_not_the_other() {
    let (fake, report) = run_template(&[("daily_validate", Behaviour::Omit(&["file"]))]);

    assert_eq!(status(&report, "daily_validate"), NodeRunStatus::Succeeded);
    for blocked in [
        "daily_duplicates",
        "daily_map",
        "daily_store",
        "step2_reconcile",
        "step4_returns",
    ] {
        let run = report.node(blocked).unwrap();
        assert_eq!(run.status, NodeRunStatus::Skipped, "{blocked}");
        assert_eq!(
            run.skip,
            Some(SkipReason::Blocked {
                node: "daily_validate".to_string(),
                port: "file".to_string()
            }),
            "{blocked}: the root cause is named"
        );
        assert!(
            !fake.calls.contains(&blocked.to_string()),
            "{blocked} not called"
        );
    }
    for ran in [
        "invoice_store",
        "step1_sale",
        "step1_stacked",
        "merge",
        "save",
    ] {
        assert_eq!(status(&report, ran), NodeRunStatus::Succeeded, "{ran}");
    }
    // The merge ran with the findings it had and says which are missing.
    assert_eq!(fake.seen["merge"]["findings"].len(), 2);
    assert_eq!(
        report.node("merge").unwrap().missing_inputs,
        ["step2_reconcile", "step4_returns"]
    );
    assert_eq!(report.status, RunStatus::Partial);
}

#[test]
fn a_failed_node_skips_what_depends_on_it() {
    let (_, report) = run_template(&[("invoice_map", Behaviour::Fail)]);
    let failed = report.node("invoice_map").unwrap();
    assert_eq!(failed.status, NodeRunStatus::Failed);
    assert_eq!(failed.error_code.as_deref(), Some("TEST_FAILURE"));
    for skipped in [
        "invoice_store",
        "step1_sale",
        "step1_stacked",
        "step2_reconcile",
    ] {
        assert_eq!(
            report.node(skipped).unwrap().skip,
            Some(SkipReason::UpstreamFailed {
                node: "invoice_map".to_string()
            }),
            "{skipped}"
        );
    }
    assert_eq!(status(&report, "step4_returns"), NodeRunStatus::Succeeded);
    assert_eq!(status(&report, "save"), NodeRunStatus::Succeeded);
    assert_eq!(report.status, RunStatus::Partial);
}

#[test]
fn insufficient_data_is_its_own_status_not_a_guess() {
    let (_, report) = run_template(&[("step4_returns", Behaviour::Insufficient)]);
    let run = report.node("step4_returns").unwrap();
    assert_eq!(run.status, NodeRunStatus::InsufficientData);
    assert_eq!(run.error_code.as_deref(), Some("TEST_NO_COLUMN"));
    assert_eq!(
        report.node("merge").unwrap().missing_inputs,
        ["step4_returns"]
    );
    assert_eq!(report.status, RunStatus::Partial);
}

#[test]
fn a_run_that_stores_nothing_failed() {
    let (fake, report) = run_template(&[
        ("step1_sale", Behaviour::Fail),
        ("step1_stacked", Behaviour::Fail),
        ("step2_reconcile", Behaviour::Fail),
        ("step4_returns", Behaviour::Fail),
    ]);
    assert_eq!(status(&report, "merge"), NodeRunStatus::Skipped);
    assert_eq!(status(&report, "save"), NodeRunStatus::Skipped);
    assert!(!fake.calls.contains(&"save".to_string()));
    assert_eq!(report.status, RunStatus::Failed);
}

#[test]
fn a_branch_not_taken_is_not_a_failure() {
    // start → ledger → step 4 → save → if; "no" starts an invoice source.
    let workflow = json!({
        "schema_version": 1,
        "name": "Rẽ nhánh",
        "nodes": [
            { "id": "start", "type": "trigger.manual" },
            { "id": "ledger", "type": "source.ledger", "params": { "file": "daily_report" } },
            { "id": "pairing", "type": "rule.return_pairing" },
            { "id": "save", "type": "output.store_run" },
            { "id": "if_errors", "type": "flow.if_findings" },
            { "id": "follow_up", "type": "source.invoice_detail" }
        ],
        "edges": [
            { "from": { "node": "start", "port": "start" }, "to": { "node": "ledger", "port": "start" } },
            { "from": { "node": "ledger", "port": "data" }, "to": { "node": "pairing", "port": "daily" } },
            { "from": { "node": "pairing", "port": "findings" }, "to": { "node": "save", "port": "findings" } },
            { "from": { "node": "save", "port": "findings" }, "to": { "node": "if_errors", "port": "findings" } },
            { "from": { "node": "if_errors", "port": "no" }, "to": { "node": "follow_up", "port": "start" } }
        ]
    });
    let validated = validate_json(&workflow.to_string()).unwrap();
    // The fake takes the "yes" branch (omits "no").
    let mut fake = Fake::default();
    let report = execute(&validated, &mut fake);
    let follow_up = report.node("follow_up").unwrap();
    assert_eq!(follow_up.status, NodeRunStatus::Skipped);
    assert_eq!(
        follow_up.skip,
        Some(SkipReason::BranchNotTaken {
            node: "if_errors".to_string(),
            port: "no".to_string()
        })
    );
    assert_eq!(report.status, RunStatus::Completed);
}

#[test]
fn the_same_workflow_and_input_give_the_same_run() {
    let (a_calls, a) = run_template(&[("daily_validate", Behaviour::Omit(&["file"]))]);
    let (b_calls, b) = run_template(&[("daily_validate", Behaviour::Omit(&["file"]))]);
    assert_eq!(a_calls.calls, b_calls.calls);
    let summary = |r: &workflow_engine::execute::RunReport<String>| {
        r.nodes
            .iter()
            .map(|n| {
                (
                    n.node_id.clone(),
                    n.status,
                    n.skip.clone(),
                    n.records_in,
                    n.records_out,
                )
            })
            .collect::<Vec<_>>()
    };
    assert_eq!(summary(&a), summary(&b));
    assert_eq!(a.status, b.status);
}
