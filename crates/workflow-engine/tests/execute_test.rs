//! WF-011: the executor runs nodes in topological order. A failure stops
//! only the nodes that depend on it; independent branches still run, and a
//! run is never shown as complete when something did not run
//! (WF-FR-003, `spec.md` §7.2).

use std::collections::{BTreeMap, HashMap};

use workflow_engine::catalog::NodeSpec;
use workflow_engine::execute::{
    Inputs, NodeHandler, NodeRunStatus, Outcome, RunReport, RunStatus, SkipReason, execute,
};
use workflow_engine::{Node, validate_json};

/// start → f1, f2 (`source.excel`) → rec → `chk_rec`; f1 → `chk_file`;
/// both checks → merge → save.
const FIXTURE: &str = include_str!("fixtures/reconcile_and_check.json");

#[derive(Clone, Copy)]
enum Behaviour {
    Fail,
    Insufficient,
    /// Succeed but leave these output ports empty (e.g. a file with
    /// validation errors).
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

fn run_fixture(behaviour: &[(&'static str, Behaviour)]) -> (Fake, RunReport<String>) {
    let validated = validate_json(FIXTURE).unwrap();
    let mut fake = Fake {
        behaviour: behaviour.iter().copied().collect(),
        ..Fake::default()
    };
    let report = execute(&validated, &mut fake);
    (fake, report)
}

fn status(report: &RunReport<String>, node: &str) -> NodeRunStatus {
    report.node(node).unwrap().status
}

#[test]
fn every_node_runs_once_in_order_and_the_run_completes() {
    let validated = validate_json(FIXTURE).unwrap();
    let (fake, report) = run_fixture(&[]);
    assert_eq!(report.status, RunStatus::Completed);
    assert_eq!(fake.calls, validated.order);
    assert!(
        report
            .nodes
            .iter()
            .all(|n| n.status == NodeRunStatus::Succeeded)
    );
    // The merge received every check's findings, in edge order.
    assert_eq!(
        fake.seen["merge"]["findings"],
        ["chk_rec.findings", "chk_file.findings"]
    );
    assert_eq!(fake.seen["rec"]["left"], ["f1.table"]);
    assert_eq!(fake.seen["rec"]["right"], ["f2.table"]);
    assert_eq!(fake.seen["chk_rec"]["reconcile"], ["rec.table"]);
    assert_eq!(fake.seen["chk_file"]["table"], ["f1.table"]);
    assert_eq!(
        report.output("save", "findings"),
        Some(&"save.findings".to_string())
    );
}

#[test]
fn a_source_that_gives_no_table_stops_its_branch_but_not_the_other() {
    let (fake, report) = run_fixture(&[("f2", Behaviour::Omit(&["table"]))]);

    assert_eq!(status(&report, "f2"), NodeRunStatus::Succeeded);
    for blocked in ["rec", "chk_rec"] {
        let run = report.node(blocked).unwrap();
        assert_eq!(run.status, NodeRunStatus::Skipped, "{blocked}");
        assert_eq!(
            run.skip,
            Some(SkipReason::Blocked {
                node: "f2".to_string(),
                port: "table".to_string()
            }),
            "{blocked}: the root cause is named"
        );
        assert!(
            !fake.calls.contains(&blocked.to_string()),
            "{blocked} not called"
        );
    }
    for ran in ["f1", "chk_file", "merge", "save"] {
        assert_eq!(status(&report, ran), NodeRunStatus::Succeeded, "{ran}");
    }
    // The merge ran with the findings it had and says which are missing.
    assert_eq!(fake.seen["merge"]["findings"], ["chk_file.findings"]);
    assert_eq!(report.node("merge").unwrap().missing_inputs, ["chk_rec"]);
    assert_eq!(report.status, RunStatus::Partial);
}

#[test]
fn a_failed_node_skips_what_depends_on_it() {
    let (fake, report) = run_fixture(&[("rec", Behaviour::Fail)]);
    let failed = report.node("rec").unwrap();
    assert_eq!(failed.status, NodeRunStatus::Failed);
    assert_eq!(failed.error_code.as_deref(), Some("TEST_FAILURE"));
    assert_eq!(
        report.node("chk_rec").unwrap().skip,
        Some(SkipReason::UpstreamFailed {
            node: "rec".to_string()
        })
    );
    assert!(!fake.calls.contains(&"chk_rec".to_string()));
    assert_eq!(status(&report, "chk_file"), NodeRunStatus::Succeeded);
    assert_eq!(status(&report, "save"), NodeRunStatus::Succeeded);
    assert_eq!(report.node("merge").unwrap().missing_inputs, ["chk_rec"]);
    assert_eq!(report.status, RunStatus::Partial);
}

#[test]
fn insufficient_data_is_its_own_status_not_a_guess() {
    let (_, report) = run_fixture(&[("chk_file", Behaviour::Insufficient)]);
    let run = report.node("chk_file").unwrap();
    assert_eq!(run.status, NodeRunStatus::InsufficientData);
    assert_eq!(run.error_code.as_deref(), Some("TEST_NO_COLUMN"));
    assert_eq!(report.node("merge").unwrap().missing_inputs, ["chk_file"]);
    assert_eq!(status(&report, "save"), NodeRunStatus::Succeeded);
    assert_eq!(report.status, RunStatus::Partial);
}

#[test]
fn a_run_that_stores_nothing_failed() {
    let (fake, report) =
        run_fixture(&[("chk_rec", Behaviour::Fail), ("chk_file", Behaviour::Fail)]);
    assert_eq!(status(&report, "merge"), NodeRunStatus::Skipped);
    assert_eq!(status(&report, "save"), NodeRunStatus::Skipped);
    assert!(!fake.calls.contains(&"merge".to_string()));
    assert!(!fake.calls.contains(&"save".to_string()));
    assert_eq!(report.status, RunStatus::Failed);
}

#[test]
fn the_same_workflow_and_input_give_the_same_run() {
    let (a_calls, a) = run_fixture(&[("f2", Behaviour::Omit(&["table"]))]);
    let (b_calls, b) = run_fixture(&[("f2", Behaviour::Omit(&["table"]))]);
    assert_eq!(a_calls.calls, b_calls.calls);
    let summary = |r: &RunReport<String>| {
        r.nodes
            .iter()
            .map(|n| {
                (
                    n.node_id.clone(),
                    n.status,
                    n.skip.clone(),
                    n.records_in,
                    n.records_out,
                    n.missing_inputs.clone(),
                )
            })
            .collect::<Vec<_>>()
    };
    assert_eq!(summary(&a), summary(&b));
    assert_eq!(a.status, b.status);
}
