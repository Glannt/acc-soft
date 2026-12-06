//! WF-002 / WF-010: a workflow is data in a closed node catalog. Anything the
//! engine could not run safely is refused when it is loaded, with the node
//! or edge at fault (WF-FR-001).

use serde_json::{Value, json};
use workflow_engine::catalog::{CATALOG, DataType, NodeStatus};
use workflow_engine::template::DAILY_AUDIT;
use workflow_engine::{WorkflowError, validate_json};

fn template() -> Value {
    serde_json::from_str(DAILY_AUDIT).unwrap()
}

fn errors(workflow: &Value) -> Vec<WorkflowError> {
    validate_json(&workflow.to_string()).unwrap_err()
}

fn codes(workflow: &Value) -> Vec<&'static str> {
    errors(workflow).iter().map(|error| error.code).collect()
}

fn node_index(workflow: &Value, id: &str) -> usize {
    workflow["nodes"]
        .as_array()
        .unwrap()
        .iter()
        .position(|node| node["id"] == id)
        .unwrap()
}

fn edge(from: (&str, &str), to: (&str, &str)) -> Value {
    json!({ "from": { "node": from.0, "port": from.1 }, "to": { "node": to.0, "port": to.1 } })
}

fn push_edge(workflow: &mut Value, from: (&str, &str), to: (&str, &str)) {
    workflow["edges"]
        .as_array_mut()
        .unwrap()
        .push(edge(from, to));
}

fn remove_edges_to(workflow: &mut Value, node: &str, port: &str) {
    workflow["edges"]
        .as_array_mut()
        .unwrap()
        .retain(|edge| !(edge["to"]["node"] == node && edge["to"]["port"] == port));
}

// ---------------------------------------------------------------------------
// The built-in template
// ---------------------------------------------------------------------------

#[test]
fn the_daily_audit_template_is_valid_and_runs_in_a_fixed_order() {
    let validated = validate_json(DAILY_AUDIT).unwrap();
    assert_eq!(validated.workflow.name, "Đối soát ngày");
    let order: Vec<&str> = validated.order.iter().map(String::as_str).collect();
    assert_eq!(order.len(), 17);
    assert_eq!(order[0], "start");
    assert_eq!(*order.last().unwrap(), "save");
    let at = |id: &str| order.iter().position(|o| *o == id).unwrap();
    assert!(at("daily_store") < at("step2_reconcile"));
    assert!(at("invoice_store") < at("step1_sale"));
    assert!(at("merge") < at("save"));
    // Same input, same order (AGENTS.md §4.14).
    assert_eq!(validate_json(DAILY_AUDIT).unwrap().order, validated.order);
}

#[test]
fn ports_take_their_data_type_from_the_file_parameter() {
    let validated = validate_json(DAILY_AUDIT).unwrap();
    assert_eq!(
        validated.output_type("daily_map", "data"),
        Some(DataType::DailyReport)
    );
    assert_eq!(
        validated.output_type("invoice_map", "data"),
        Some(DataType::InvoiceDetail)
    );
    assert_eq!(
        validated.output_type("daily_validate", "report"),
        Some(DataType::ValidationReport)
    );
    assert_eq!(
        validated.output_type("save", "findings"),
        Some(DataType::Findings)
    );
}

// ---------------------------------------------------------------------------
// Shape
// ---------------------------------------------------------------------------

#[test]
fn json_that_is_not_a_workflow_is_refused() {
    let error = validate_json("{ \"nodes\": 3 }").unwrap_err();
    assert_eq!(error[0].code, "WORKFLOW_SCHEMA_INVALID");
    let error = validate_json("not json").unwrap_err();
    assert_eq!(error[0].code, "WORKFLOW_SCHEMA_INVALID");
}

#[test]
fn an_unknown_schema_version_is_refused() {
    let mut workflow = template();
    workflow["schema_version"] = json!(2);
    assert_eq!(codes(&workflow), ["WORKFLOW_SCHEMA_VERSION"]);
}

#[test]
fn node_ids_must_be_unique_and_simple() {
    let mut workflow = template();
    let i = node_index(&workflow, "merge");
    workflow["nodes"][i]["id"] = json!("save");
    let found = codes(&workflow);
    assert!(found.contains(&"NODE_ID_DUPLICATE"), "{found:?}");

    let mut workflow = template();
    let i = node_index(&workflow, "merge");
    workflow["nodes"][i]["id"] = json!("Gộp kết quả");
    assert!(codes(&workflow).contains(&"NODE_ID_INVALID"));
}

#[test]
fn a_blank_name_is_refused() {
    let mut workflow = template();
    workflow["name"] = json!("  ");
    assert_eq!(codes(&workflow), ["WORKFLOW_NAME_BLANK"]);
}

// ---------------------------------------------------------------------------
// Closed catalog and parameters
// ---------------------------------------------------------------------------

#[test]
fn a_node_type_outside_the_catalog_is_refused_with_its_node() {
    let mut workflow = template();
    let i = node_index(&workflow, "merge");
    workflow["nodes"][i]["type"] = json!("code.javascript");
    let found = errors(&workflow);
    let unknown = found
        .iter()
        .find(|e| e.code == "NODE_TYPE_UNKNOWN")
        .unwrap_or_else(|| panic!("{found:?}"));
    assert_eq!(unknown.node.as_deref(), Some("merge"));
    assert!(unknown.message.contains("code.javascript"));
}

#[test]
fn a_reserved_node_cannot_be_used_yet() {
    let mut workflow = template();
    workflow["nodes"].as_array_mut().unwrap().push(json!({
        "id": "returns_file", "type": "source.return_detail", "params": {}
    }));
    push_edge(&mut workflow, ("start", "start"), ("returns_file", "start"));
    let found = errors(&workflow);
    let reserved = found
        .iter()
        .find(|e| e.code == "NODE_RESERVED")
        .unwrap_or_else(|| panic!("{found:?}"));
    assert_eq!(reserved.node.as_deref(), Some("returns_file"));
}

#[test]
fn parameters_are_checked_against_the_node_spec() {
    let mut workflow = template();
    let i = node_index(&workflow, "daily_map");
    workflow["nodes"][i]["params"] = json!({});
    let found = errors(&workflow);
    let missing = found.iter().find(|e| e.code == "PARAM_MISSING").unwrap();
    assert_eq!(missing.node.as_deref(), Some("daily_map"));
    assert!(missing.message.contains("file"));

    let mut workflow = template();
    let i = node_index(&workflow, "daily_map");
    workflow["nodes"][i]["params"] = json!({ "file": "excel_macro" });
    assert!(codes(&workflow).contains(&"PARAM_INVALID"));

    let mut workflow = template();
    let i = node_index(&workflow, "daily_map");
    workflow["nodes"][i]["params"] = json!({ "file": "daily_report", "script": "rm -rf" });
    assert!(codes(&workflow).contains(&"PARAM_UNKNOWN"));

    let mut workflow = template();
    let i = node_index(&workflow, "daily_map");
    workflow["nodes"][i]["params"] = json!({ "file": "daily_report", "profile_version": 0 });
    assert!(codes(&workflow).contains(&"PARAM_INVALID"));
}

// ---------------------------------------------------------------------------
// Edges
// ---------------------------------------------------------------------------

#[test]
fn connecting_ports_of_different_types_is_refused() {
    let mut workflow = template();
    remove_edges_to(&mut workflow, "step1_sale", "invoices");
    push_edge(
        &mut workflow,
        ("daily_store", "data"),
        ("step1_sale", "invoices"),
    );
    let found = errors(&workflow);
    let mismatch = found
        .iter()
        .find(|e| e.code == "EDGE_TYPE_MISMATCH")
        .unwrap_or_else(|| panic!("{found:?}"));
    assert!(mismatch.edge.is_some());
    assert!(
        mismatch.message.contains("Báo cáo cuối ngày"),
        "{}",
        mismatch.message
    );
    assert!(
        mismatch.message.contains("Chi tiết hóa đơn"),
        "{}",
        mismatch.message
    );
}

#[test]
fn edges_must_point_at_existing_nodes_and_ports() {
    let mut workflow = template();
    push_edge(&mut workflow, ("ghost", "findings"), ("merge", "findings"));
    assert!(codes(&workflow).contains(&"EDGE_NODE_UNKNOWN"));

    let mut workflow = template();
    push_edge(&mut workflow, ("step1_sale", "nope"), ("merge", "findings"));
    assert!(codes(&workflow).contains(&"EDGE_PORT_UNKNOWN"));
}

#[test]
fn an_input_takes_one_edge_unless_it_collects_findings() {
    let mut workflow = template();
    push_edge(
        &mut workflow,
        ("daily_store", "data"),
        ("step2_reconcile", "daily"),
    );
    let found = errors(&workflow);
    let twice = found
        .iter()
        .find(|e| e.code == "INPUT_ALREADY_CONNECTED")
        .unwrap();
    assert_eq!(twice.node.as_deref(), Some("step2_reconcile"));
}

#[test]
fn a_required_input_left_open_is_refused() {
    let mut workflow = template();
    remove_edges_to(&mut workflow, "step2_reconcile", "invoices");
    let found = errors(&workflow);
    let open = found
        .iter()
        .find(|e| e.code == "INPUT_UNCONNECTED")
        .unwrap();
    assert_eq!(open.node.as_deref(), Some("step2_reconcile"));
    assert!(open.message.contains("invoices"));
}

#[test]
fn a_cycle_is_refused_and_named() {
    let mut workflow = template();
    workflow["nodes"].as_array_mut().unwrap().push(json!({
        "id": "merge2", "type": "flow.merge_findings", "params": {}
    }));
    push_edge(&mut workflow, ("merge", "findings"), ("merge2", "findings"));
    push_edge(&mut workflow, ("merge2", "findings"), ("merge", "findings"));
    let found = errors(&workflow);
    let cycle = found
        .iter()
        .find(|e| e.code == "WORKFLOW_CYCLE")
        .unwrap_or_else(|| panic!("{found:?}"));
    assert!(cycle.message.contains("merge"), "{}", cycle.message);
    assert!(cycle.message.contains("merge2"), "{}", cycle.message);
}

// ---------------------------------------------------------------------------
// Whole-graph rules
// ---------------------------------------------------------------------------

#[test]
fn exactly_one_trigger_starts_a_workflow() {
    let mut workflow = template();
    workflow["nodes"].as_array_mut().unwrap().push(json!({
        "id": "start2", "type": "trigger.manual", "params": {}
    }));
    assert!(codes(&workflow).contains(&"TRIGGER_MULTIPLE"));

    let mut workflow = template();
    workflow["nodes"]
        .as_array_mut()
        .unwrap()
        .retain(|node| node["id"] != "start");
    workflow["edges"]
        .as_array_mut()
        .unwrap()
        .retain(|edge| edge["from"]["node"] != "start");
    assert!(codes(&workflow).contains(&"TRIGGER_MISSING"));
}

#[test]
fn every_rule_result_must_be_stored() {
    let mut workflow = template();
    workflow["nodes"]
        .as_array_mut()
        .unwrap()
        .retain(|node| node["id"] != "save");
    workflow["edges"]
        .as_array_mut()
        .unwrap()
        .retain(|edge| edge["to"]["node"] != "save");
    let found = errors(&workflow);
    let not_stored: Vec<&str> = found
        .iter()
        .filter(|e| e.code == "FINDINGS_NOT_STORED")
        .filter_map(|e| e.node.as_deref())
        .collect();
    assert_eq!(
        not_stored,
        [
            "step1_sale",
            "step1_stacked",
            "step2_reconcile",
            "step4_returns"
        ]
    );
}

#[test]
fn a_node_the_trigger_cannot_reach_is_refused() {
    let mut workflow = template();
    workflow["nodes"].as_array_mut().unwrap().push(json!({
        "id": "orphan", "type": "source.daily_report", "params": {}
    }));
    let found = errors(&workflow);
    assert!(
        found
            .iter()
            .any(|e| e.code == "INPUT_UNCONNECTED" && e.node.as_deref() == Some("orphan"))
    );
    assert!(
        found
            .iter()
            .any(|e| e.code == "NODE_UNREACHABLE" && e.node.as_deref() == Some("orphan"))
    );
}

#[test]
fn every_problem_is_reported_at_once() {
    let mut workflow = template();
    workflow["name"] = json!("");
    let i = node_index(&workflow, "merge");
    workflow["nodes"][i]["type"] = json!("http.request");
    push_edge(
        &mut workflow,
        ("daily_store", "data"),
        ("step2_reconcile", "daily"),
    );
    let found = codes(&workflow);
    for expected in [
        "WORKFLOW_NAME_BLANK",
        "NODE_TYPE_UNKNOWN",
        "INPUT_ALREADY_CONNECTED",
    ] {
        assert!(found.contains(&expected), "{expected} in {found:?}");
    }
}

// ---------------------------------------------------------------------------
// Catalog
// ---------------------------------------------------------------------------

#[test]
fn the_catalog_is_closed_and_has_no_code_or_network_nodes() {
    for spec in CATALOG {
        let kind = spec.kind;
        let group = kind.split('.').next().unwrap();
        assert!(
            // ADR-012 adds the generic `reconcile` and `check` families.
            [
                "trigger",
                "source",
                "import",
                "reconcile",
                "check",
                "rule",
                "flow",
                "output"
            ]
            .contains(&group),
            "{kind}"
        );
        for forbidden in ["code", "script", "http", "shell", "email", "webhook"] {
            assert!(!kind.contains(forbidden), "{kind}");
        }
        assert!(
            !spec.label.is_empty() && !spec.description.is_empty(),
            "{kind}"
        );
    }
    let reserved: Vec<&str> = CATALOG
        .iter()
        .filter(|spec| spec.status == NodeStatus::Reserved)
        .map(|spec| spec.kind)
        .collect();
    assert_eq!(
        reserved,
        [
            "source.return_detail",
            "rule.return_reconcile",
            "output.export_excel",
            "output.notify_local",
        ]
    );
    // WF-Q3: no schedule trigger.
    assert!(!CATALOG.iter().any(|spec| spec.kind == "trigger.schedule"));
}

#[test]
fn the_json_schema_lists_exactly_the_catalog() {
    let schema: Value =
        serde_json::from_str(include_str!("../../../docs/workflow/workflow.schema.json")).unwrap();
    let listed: Vec<&str> = schema["$defs"]["node"]["properties"]["type"]["enum"]
        .as_array()
        .unwrap()
        .iter()
        .map(|value| value.as_str().unwrap())
        .collect();
    let catalog: Vec<&str> = CATALOG.iter().map(|spec| spec.kind).collect();
    assert_eq!(listed, catalog);
    assert_eq!(schema["properties"]["schema_version"]["const"], 1);
}

#[test]
fn every_builtin_workflow_is_valid() {
    for (key, definition) in workflow_engine::template::BUILTIN {
        let validated = validate_json(definition).unwrap_or_else(|e| panic!("{key}: {e:?}"));
        assert_eq!(validated.order[0], "start", "{key}");
    }
}

/// WF-075: a check reads a file table or a reconciliation table, exactly one.
#[test]
fn a_check_step_takes_exactly_one_input() {
    let base = || {
        let mut workflow = template();
        let nodes = workflow["nodes"].as_array_mut().unwrap();
        nodes.push(json!({ "id": "f1", "type": "source.excel", "params": { "schema": "hdct" } }));
        nodes.push(json!({ "id": "f2", "type": "source.excel", "params": { "schema": "bc" } }));
        nodes.push(
            json!({ "id": "rec", "type": "reconcile.tables", "params": { "set": "hdct_bc" } }),
        );
        nodes.push(
            json!({ "id": "chk", "type": "check.criteria", "params": { "criteria": "sale" } }),
        );
        push_edge(&mut workflow, ("start", "start"), ("f1", "start"));
        push_edge(&mut workflow, ("start", "start"), ("f2", "start"));
        push_edge(&mut workflow, ("f1", "table"), ("rec", "left"));
        push_edge(&mut workflow, ("f2", "table"), ("rec", "right"));
        workflow
    };
    let at_check = |workflow: &Value| -> Vec<&'static str> {
        validate_json(&workflow.to_string())
            .err()
            .unwrap_or_default()
            .into_iter()
            .filter(|e| e.node.as_deref() == Some("chk") && e.code.starts_with("INPUT_"))
            .map(|e| e.code)
            .collect()
    };

    assert_eq!(at_check(&base()), vec!["INPUT_UNCONNECTED"]);
    let mut one = base();
    push_edge(&mut one, ("f1", "table"), ("chk", "table"));
    assert_eq!(at_check(&one), Vec::<&str>::new());
    let mut on_table = base();
    push_edge(&mut on_table, ("rec", "table"), ("chk", "reconcile"));
    assert_eq!(at_check(&on_table), Vec::<&str>::new());
    let mut both = one.clone();
    push_edge(&mut both, ("rec", "table"), ("chk", "reconcile"));
    assert_eq!(at_check(&both), vec!["INPUT_CHOICE_AMBIGUOUS"]);
}
