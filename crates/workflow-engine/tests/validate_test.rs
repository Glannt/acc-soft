//! WF-002 / WF-010: a workflow is data in a closed node catalog. Anything the
//! engine could not run safely is refused when it is loaded, with the node
//! or edge at fault (WF-FR-001). CR-005: the catalog holds only the dynamic
//! kinds; the fixture is built from them.

use serde_json::{Value, json};
use workflow_engine::catalog::{CATALOG, DataType, NodeStatus};
use workflow_engine::{WorkflowError, validate_json};

/// start → f1, f2 (`source.excel`) → rec → `chk_rec`; f1 → `chk_file`;
/// both checks → merge → save.
const FIXTURE: &str = include_str!("fixtures/reconcile_and_check.json");

fn base() -> Value {
    serde_json::from_str(FIXTURE).unwrap()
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
// A valid definition
// ---------------------------------------------------------------------------

#[test]
fn a_definition_of_the_kept_kinds_is_valid_and_runs_in_a_fixed_order() {
    let validated = validate_json(FIXTURE).unwrap();
    assert_eq!(validated.workflow.name, "Đối soát hai tệp");
    let order: Vec<&str> = validated.order.iter().map(String::as_str).collect();
    assert_eq!(
        order,
        [
            "start", "f1", "f2", "rec", "chk_rec", "chk_file", "merge", "save"
        ]
    );
    assert_eq!(
        validated.output_type("f1", "table"),
        Some(DataType::SourceTable)
    );
    assert_eq!(
        validated.output_type("rec", "table"),
        Some(DataType::ReconcileTable)
    );
    assert_eq!(
        validated.output_type("save", "findings"),
        Some(DataType::Findings)
    );
    // Same input, same order (AGENTS.md §4.14).
    assert_eq!(validate_json(FIXTURE).unwrap().order, validated.order);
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
    let mut workflow = base();
    workflow["schema_version"] = json!(2);
    assert_eq!(codes(&workflow), ["WORKFLOW_SCHEMA_VERSION"]);
}

#[test]
fn node_ids_must_be_unique_and_simple() {
    let mut workflow = base();
    let i = node_index(&workflow, "merge");
    workflow["nodes"][i]["id"] = json!("save");
    let found = codes(&workflow);
    assert!(found.contains(&"NODE_ID_DUPLICATE"), "{found:?}");

    let mut workflow = base();
    let i = node_index(&workflow, "merge");
    workflow["nodes"][i]["id"] = json!("Gộp kết quả");
    assert!(codes(&workflow).contains(&"NODE_ID_INVALID"));
}

#[test]
fn a_blank_name_is_refused() {
    let mut workflow = base();
    workflow["name"] = json!("  ");
    assert_eq!(codes(&workflow), ["WORKFLOW_NAME_BLANK"]);
}

// ---------------------------------------------------------------------------
// Closed catalog and parameters
// ---------------------------------------------------------------------------

#[test]
fn a_node_type_outside_the_catalog_is_refused_with_its_node() {
    let mut workflow = base();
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

/// CR-005: the fixed built-in steps are gone; a stored definition still
/// using one is refused, not run.
#[test]
fn a_removed_built_in_kind_is_refused_with_its_node() {
    let mut workflow = base();
    let i = node_index(&workflow, "chk_rec");
    workflow["nodes"][i]["type"] = json!("rule.bc_reconcile");
    workflow["nodes"][i]["params"] = json!({});
    let found = errors(&workflow);
    let unknown = found
        .iter()
        .find(|e| e.code == "NODE_TYPE_UNKNOWN")
        .unwrap_or_else(|| panic!("{found:?}"));
    assert_eq!(unknown.node.as_deref(), Some("chk_rec"));
    assert!(unknown.message.contains("rule.bc_reconcile"));
}

#[test]
fn parameters_are_checked_against_the_node_spec() {
    let mut workflow = base();
    let i = node_index(&workflow, "f1");
    workflow["nodes"][i]["params"] = json!({});
    let found = errors(&workflow);
    let missing = found.iter().find(|e| e.code == "PARAM_MISSING").unwrap();
    assert_eq!(missing.node.as_deref(), Some("f1"));
    assert!(missing.message.contains("schema"));

    for bad in [json!("  "), json!(7), json!("x".repeat(65))] {
        let mut workflow = base();
        let i = node_index(&workflow, "f1");
        workflow["nodes"][i]["params"] = json!({ "schema": bad });
        assert!(codes(&workflow).contains(&"PARAM_INVALID"), "{bad}");
    }

    let mut workflow = base();
    let i = node_index(&workflow, "f1");
    workflow["nodes"][i]["params"] = json!({ "schema": "hdct", "script": "rm -rf" });
    assert!(codes(&workflow).contains(&"PARAM_UNKNOWN"));

    let mut workflow = base();
    let i = node_index(&workflow, "f1");
    workflow["nodes"][i]["params"] = json!({ "schema": "hdct", "schema_version": 0 });
    assert!(codes(&workflow).contains(&"PARAM_INVALID"));

    let mut workflow = base();
    let i = node_index(&workflow, "f1");
    workflow["nodes"][i]["params"] = json!({ "schema": "hdct", "schema_version": 3 });
    assert!(validate_json(&workflow.to_string()).is_ok());
}

// ---------------------------------------------------------------------------
// Edges
// ---------------------------------------------------------------------------

#[test]
fn connecting_ports_of_different_types_is_refused() {
    let mut workflow = base();
    remove_edges_to(&mut workflow, "chk_file", "table");
    push_edge(&mut workflow, ("f1", "table"), ("chk_file", "reconcile"));
    let found = errors(&workflow);
    let mismatch = found
        .iter()
        .find(|e| e.code == "EDGE_TYPE_MISMATCH")
        .unwrap_or_else(|| panic!("{found:?}"));
    assert!(mismatch.edge.is_some());
    assert!(
        mismatch.message.contains("Bảng từ tệp Excel"),
        "{}",
        mismatch.message
    );
    assert!(
        mismatch.message.contains("Bảng đối soát"),
        "{}",
        mismatch.message
    );
}

#[test]
fn edges_must_point_at_existing_nodes_and_ports() {
    let mut workflow = base();
    push_edge(&mut workflow, ("ghost", "findings"), ("merge", "findings"));
    assert!(codes(&workflow).contains(&"EDGE_NODE_UNKNOWN"));

    let mut workflow = base();
    push_edge(&mut workflow, ("chk_rec", "nope"), ("merge", "findings"));
    assert!(codes(&workflow).contains(&"EDGE_PORT_UNKNOWN"));
}

#[test]
fn an_input_takes_one_edge_unless_it_collects_findings() {
    // The fixture already sends two checks into the merge, and is valid.
    let workflow = base();
    let into_merge = workflow["edges"]
        .as_array()
        .unwrap()
        .iter()
        .filter(|edge| edge["to"]["node"] == "merge")
        .count();
    assert_eq!(into_merge, 2);
    assert!(validate_json(&workflow.to_string()).is_ok());

    let mut workflow = base();
    push_edge(&mut workflow, ("f2", "table"), ("rec", "left"));
    let found = errors(&workflow);
    let twice = found
        .iter()
        .find(|e| e.code == "INPUT_ALREADY_CONNECTED")
        .unwrap_or_else(|| panic!("{found:?}"));
    assert_eq!(twice.node.as_deref(), Some("rec"));
}

#[test]
fn a_required_input_left_open_is_refused() {
    let mut workflow = base();
    remove_edges_to(&mut workflow, "rec", "right");
    let found = errors(&workflow);
    let open = found
        .iter()
        .find(|e| e.code == "INPUT_UNCONNECTED")
        .unwrap_or_else(|| panic!("{found:?}"));
    assert_eq!(open.node.as_deref(), Some("rec"));
    assert!(open.message.contains("right"));
}

#[test]
fn a_cycle_is_refused_and_named() {
    let mut workflow = base();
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
    let mut workflow = base();
    workflow["nodes"].as_array_mut().unwrap().push(json!({
        "id": "start2", "type": "trigger.manual", "params": {}
    }));
    assert!(codes(&workflow).contains(&"TRIGGER_MULTIPLE"));

    let mut workflow = base();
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
fn a_node_the_trigger_cannot_reach_is_refused() {
    let mut workflow = base();
    workflow["nodes"].as_array_mut().unwrap().push(json!({
        "id": "orphan", "type": "source.excel", "params": { "schema": "hdct" }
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
    let mut workflow = base();
    workflow["name"] = json!("");
    let i = node_index(&workflow, "merge");
    workflow["nodes"][i]["type"] = json!("http.request");
    push_edge(&mut workflow, ("f2", "table"), ("rec", "left"));
    let found = codes(&workflow);
    for expected in [
        "WORKFLOW_NAME_BLANK",
        "NODE_TYPE_UNKNOWN",
        "INPUT_ALREADY_CONNECTED",
    ] {
        assert!(found.contains(&expected), "{expected} in {found:?}");
    }
}

/// WF-075: a check reads a file table or a reconciliation table, exactly one.
#[test]
fn a_check_step_takes_exactly_one_input() {
    let base = || {
        let mut workflow = base();
        remove_edges_to(&mut workflow, "chk_rec", "reconcile");
        workflow
    };
    let at_check = |workflow: &Value| -> Vec<&'static str> {
        validate_json(&workflow.to_string())
            .err()
            .unwrap_or_default()
            .into_iter()
            .filter(|e| e.node.as_deref() == Some("chk_rec") && e.code.starts_with("INPUT_"))
            .map(|e| e.code)
            .collect()
    };

    assert_eq!(at_check(&base()), vec!["INPUT_UNCONNECTED"]);
    let mut one = base();
    push_edge(&mut one, ("f1", "table"), ("chk_rec", "table"));
    assert_eq!(at_check(&one), Vec::<&str>::new());
    let mut on_table = base();
    push_edge(&mut on_table, ("rec", "table"), ("chk_rec", "reconcile"));
    assert_eq!(at_check(&on_table), Vec::<&str>::new());
    let mut both = one.clone();
    push_edge(&mut both, ("rec", "table"), ("chk_rec", "reconcile"));
    assert_eq!(at_check(&both), vec!["INPUT_CHOICE_AMBIGUOUS"]);
}

/// CR-023: findings are gathered after the run, so a workflow needs no
/// “Gộp kết quả” / “Lưu lần đối soát” step and a check may leave its
/// findings port unconnected; versions saved with those steps still validate.
#[test]
fn a_workflow_without_merge_or_store_steps_is_valid_and_old_ones_still_are() {
    assert!(validate_json(&base().to_string()).is_ok());
    let mut bare = base();
    let legacy = |kind: &Value| kind == "flow.merge_findings" || kind == "output.store_run";
    let gone: Vec<Value> = bare["nodes"]
        .as_array()
        .unwrap()
        .iter()
        .filter(|n| legacy(&n["type"]))
        .map(|n| n["id"].clone())
        .collect();
    assert_ne!(gone.len(), 0);
    bare["nodes"]
        .as_array_mut()
        .unwrap()
        .retain(|n| !legacy(&n["type"]));
    bare["edges"]
        .as_array_mut()
        .unwrap()
        .retain(|e| !gone.contains(&e["from"]["node"]) && !gone.contains(&e["to"]["node"]));
    assert!(validate_json(&bare.to_string()).is_ok());
}

// ---------------------------------------------------------------------------
// Catalog
// ---------------------------------------------------------------------------

/// CR-005: only the dynamic kinds remain; CR-023 adds "Lọc bảng", CR-042 "Xuất Excel".
#[test]
fn the_catalog_lists_exactly_the_dynamic_kinds() {
    let kinds: Vec<&str> = CATALOG.iter().map(|spec| spec.kind).collect();
    assert_eq!(
        kinds,
        [
            "trigger.manual",
            "source.excel",
            "source.files",
            "table.combine",
            "source.folder",
            "reconcile.tables",
            "check.criteria",
            "table.filter",
            "table.group",
            "table.totals",
            "table.link",
            "table.classify",
            "flow.merge_findings",
            "output.excel",
            "output.store_run",
        ]
    );
}

/// CR-042 §5: colours are `#RRGGBB` only, and every default is one.
#[test]
fn a_fill_colour_is_six_hex_digits() {
    use workflow_engine::catalog::{ParamKind, parse_color, spec};
    assert_eq!(parse_color("#FFc7CE"), Some(0x00FF_C7CE));
    for bad in [
        "FFC7CE",
        "#FFF",
        "#GGGGGG",
        "#+12345",
        "#FFC7CE00",
        "red",
        "",
    ] {
        assert_eq!(parse_color(bad), None, "{bad}");
    }
    for param in spec("output.excel").unwrap().params {
        if let ParamKind::Color { default } = param.kind {
            assert!(parse_color(default).is_some(), "{}", param.name);
        }
    }
}

#[test]
fn the_catalog_is_closed_and_has_no_code_or_network_nodes() {
    for spec in CATALOG {
        let kind = spec.kind;
        let group = kind.split('.').next().unwrap();
        assert!(
            [
                "trigger",
                "source",
                "reconcile",
                "check",
                "table",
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
        let legacy = ["flow.merge_findings", "output.store_run"].contains(&kind);
        let expected = if legacy {
            NodeStatus::Legacy
        } else {
            NodeStatus::Available
        };
        assert_eq!(spec.status, expected, "{kind}");
    }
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

/// CR-044 §4: the shape of a "Ghép bảng" step; the columns are checked when
/// it runs.
#[test]
fn a_link_step_needs_keys_and_columns_of_a_known_shape() {
    let good = json!({
        "id": "k1", "name": "Đơn mua",
        "keys": [{ "left": "a", "right": "b" }],
        "conditions": [{ "left": "a", "op": "NE", "right": "b" }],
        "time": { "left": "a", "right": "b", "before_minutes": 0, "after_minutes": 5 },
        "columns": [{ "side": "left", "column": "a", "key": "a", "name": "A" }]
    });
    let ok = |change: &dyn Fn(&mut Value)| {
        let mut link = good.clone();
        change(&mut link);
        let mut workflow = base();
        workflow["nodes"].as_array_mut().unwrap().push(json!({
            "id": "ghep", "type": "table.link", "params": { "link": link }
        }));
        push_edge(&mut workflow, ("f1", "table"), ("ghep", "left"));
        push_edge(&mut workflow, ("f1", "table"), ("ghep", "right"));
        validate_json(&workflow.to_string())
            .err()
            .unwrap_or_default()
            .iter()
            .all(|e| e.code != "PARAM_INVALID")
    };
    assert!(ok(&|_| {}));
    let remove = |field: &'static str| {
        move |link: &mut Value| {
            link.as_object_mut().unwrap().remove(field);
        }
    };
    assert!(ok(&remove("conditions")) && ok(&remove("time")));
    for field in ["id", "name", "keys", "columns"] {
        assert!(!ok(&remove(field)), "{field}");
    }
    let key = json!({ "left": "a", "right": "b" });
    for (path, value) in [
        ("/id", json!("K 1")),
        ("/keys", json!([])),
        ("/keys", json!(vec![key; 6])),
        ("/keys/0/right", json!(" ")),
        ("/conditions/0/op", json!("BETWEEN")),
        ("/time/after_minutes", json!(-1)),
        ("/time/after_minutes", json!(2.5)),
        ("/time/after_minutes", json!(527_041)),
        ("/columns", json!([])),
        ("/columns/0/side", json!("up")),
    ] {
        assert!(
            !ok(&|link| *link.pointer_mut(path).unwrap() = value.clone()),
            "{path}"
        );
    }
    assert!(!ok(&|link| link["script"] = json!("x")));
}

/// CR-023: "Lọc bảng" takes a list of columns; an empty list or a blank
/// item is refused, as is a list longer than its limit.
#[test]
fn a_filter_step_needs_a_list_of_columns() {
    let filter = |columns: Value| {
        let mut workflow = base();
        workflow["nodes"].as_array_mut().unwrap().push(json!({
            "id": "keep", "type": "table.filter", "params": { "columns": columns },
            "position": { "x": 0, "y": 0 }
        }));
        push_edge(&mut workflow, ("f1", "table"), ("keep", "table"));
        validate_json(&workflow.to_string())
            .err()
            .unwrap_or_default()
            .into_iter()
            .filter(|e| e.node.as_deref() == Some("keep"))
            .map(|e| e.code)
            .collect::<Vec<_>>()
    };
    assert_eq!(filter(json!(["ma_hd", "tong"])), Vec::<&str>::new());
    assert_eq!(filter(json!([])), vec!["PARAM_INVALID"]);
    assert_eq!(filter(json!(["ma_hd", "  "])), vec!["PARAM_INVALID"]);
    assert_eq!(filter(json!("ma_hd")), vec!["PARAM_INVALID"]);
    let too_many: Vec<String> = (0..201).map(|i| format!("c{i}")).collect();
    assert_eq!(filter(json!(too_many)), vec!["PARAM_INVALID"]);
}

/// CR-034: "Tính tổng" takes a list of totals, each with an id, a name and
/// 1–20 columns from the left or right table; ids and names do not repeat.
#[test]
fn a_totals_step_needs_well_formed_totals() {
    let totals = |totals: Value| {
        let mut workflow = base();
        workflow["nodes"].as_array_mut().unwrap().push(json!({
            "id": "sum", "type": "table.totals", "params": { "totals": totals },
            "position": { "x": 0, "y": 0 }
        }));
        push_edge(&mut workflow, ("f1", "table"), ("sum", "left"));
        validate_json(&workflow.to_string())
            .err()
            .unwrap_or_default()
            .into_iter()
            .filter(|e| e.node.as_deref() == Some("sum"))
            .map(|e| e.code)
            .collect::<Vec<_>>()
    };
    let one = |id: &str, name: &str, side: &str| json!({ "id": id, "name": name, "columns": [{ "side": side, "column": "tong" }] });
    // One table only: the right input is optional.
    assert_eq!(
        totals(json!([
            one("a", "Tổng A", "left"),
            one("b", "Tổng B", "right")
        ])),
        Vec::<&str>::new()
    );
    assert_eq!(totals(json!([])), vec!["PARAM_INVALID"]);
    assert_eq!(
        totals(json!([one("a", "A", "left"), one("a", "B", "left")])),
        vec!["PARAM_INVALID"]
    );
    assert_eq!(
        totals(json!([one("a", "Tổng", "left"), one("b", "tổng", "left")])),
        vec!["PARAM_INVALID"]
    );
    assert_eq!(
        totals(json!([one("a", "A", "middle")])),
        vec!["PARAM_INVALID"]
    );
    assert_eq!(
        totals(json!([{ "id": "a", "name": "A", "columns": [] }])),
        vec!["PARAM_INVALID"]
    );
    let wide: Vec<Value> = (0..21)
        .map(|i| json!({ "side": "left", "column": format!("c{i}") }))
        .collect();
    assert_eq!(
        totals(json!([{ "id": "a", "name": "A", "columns": wide }])),
        vec!["PARAM_INVALID"]
    );
    let many: Vec<Value> = (0..51)
        .map(|i| one(&format!("t{i}"), &format!("T{i}"), "left"))
        .collect();
    assert_eq!(totals(json!(many)), vec!["PARAM_INVALID"]);
}

/// LNK-003: merged files need the column a repeated code is looked for in.
#[test]
fn a_merged_folder_needs_its_code_column() {
    let folder = |params: serde_json::Value| {
        let workflow = json!({
            "schema_version": 1, "name": "n",
            "nodes": [
                { "id": "start", "type": "trigger.manual", "params": {}, "position": { "x": 0, "y": 0 } },
                { "id": "days", "type": "source.folder", "params": params, "position": { "x": 0, "y": 0 } }
            ],
            "edges": [{ "from": { "node": "start", "port": "start" }, "to": { "node": "days", "port": "start" } }]
        });
        match validate_json(&workflow.to_string()) {
            Ok(_) => Vec::new(),
            Err(errors) => errors.into_iter().map(|e| e.code).collect::<Vec<_>>(),
        }
    };
    assert_eq!(folder(json!({ "schema": "a" })), [""; 0]);
    assert_eq!(
        folder(json!({ "schema": "a", "mode": "each_day" })),
        [""; 0]
    );
    assert_eq!(
        folder(json!({ "schema": "a", "mode": "merged", "code_column": "c" })),
        [""; 0]
    );
    assert_eq!(
        folder(json!({ "schema": "a", "mode": "merged" })),
        ["PARAM_MISSING"]
    );
    assert_eq!(
        folder(json!({ "schema": "a", "mode": "all" })),
        ["PARAM_INVALID"]
    );
}

// ---------------------------------------------------------------------------
// Outputs worked out from a step's parameters (CR-044 §5.1, LNK-004)
// ---------------------------------------------------------------------------

/// f1 → split; each of `wired` (an output of split) → a check of its own.
fn split(classes: &Value, wired: &[&str]) -> Value {
    let mut workflow = base();
    let nodes = workflow["nodes"].as_array_mut().unwrap();
    nodes.push(json!({ "id": "split", "type": "table.classify", "params": {
        "classification": "c", "classes": classes, "column": "loai", "column_name": "Loại" } }));
    for (i, _) in wired.iter().enumerate() {
        nodes.push(json!({ "id": format!("c{i}"), "type": "check.criteria", "params": { "criteria": "x" } }));
    }
    push_edge(&mut workflow, ("f1", "table"), ("split", "table"));
    for (i, port) in wired.iter().enumerate() {
        push_edge(&mut workflow, ("split", port), (&format!("c{i}"), "table"));
    }
    workflow
}

fn split_codes(classes: &Value, wired: &[&str]) -> Vec<&'static str> {
    match validate_json(&split(classes, wired).to_string()) {
        Ok(_) => Vec::new(),
        Err(errors) => errors.iter().map(|error| error.code).collect(),
    }
}

#[test]
fn a_step_has_one_output_for_each_class_the_user_made() {
    let classes = json!([{ "id": "k1", "name": "Loại một" }, { "id": "k2", "name": "Loại hai" }]);
    let params = json!({ "classes": classes });
    let spec = workflow_engine::catalog::spec("table.classify").unwrap();
    let outputs = workflow_engine::catalog::outputs_of(spec, params.as_object().unwrap());
    let shown: Vec<_> = outputs
        .iter()
        .map(|o| (o.name.as_str(), o.label.as_deref().unwrap()))
        .collect();
    assert_eq!(
        shown,
        [
            ("class:k1", "Loại một"),
            ("class:k2", "Loại hai"),
            ("unclassified", "Chưa phân loại"),
            ("insufficient", "Chưa đủ dữ liệu"),
            ("all", "Tất cả"),
        ]
    );
    assert!(
        outputs
            .iter()
            .all(|o| o.data == Some(DataType::SourceTable))
    );
    let every = [
        "class:k1",
        "class:k2",
        "unclassified",
        "insufficient",
        "all",
    ];
    assert_eq!(split_codes(&classes, &every), Vec::<&str>::new());
}

/// AC-7: a wire holds the class's id, so its name and place may change.
#[test]
fn renaming_or_reordering_classes_keeps_their_wires() {
    let after = json!([{ "id": "k2", "name": "Tên khác" }, { "id": "k1", "name": "Loại hai" }]);
    assert_eq!(
        split_codes(&after, &["class:k1", "class:k2"]),
        Vec::<&str>::new()
    );
}

#[test]
fn a_wire_from_a_class_that_is_gone_is_a_problem() {
    let left = json!([{ "id": "k1", "name": "Loại một" }]);
    assert_eq!(
        split_codes(&left, &["class:k1", "class:k2"]),
        // The check the wire fed has no table any more.
        ["EDGE_PORT_UNKNOWN", "INPUT_UNCONNECTED"]
    );
    // A class never takes the place of a fixed output.
    let named_all = json!([{ "id": "all", "name": "Mọi thứ" }]);
    assert_eq!(
        split_codes(&named_all, &["all", "class:all"]),
        Vec::<&str>::new()
    );
}

#[test]
fn classes_have_unique_ids_and_names_and_at_most_twelve() {
    let class = |id: &str, name: &str| json!({ "id": id, "name": name });
    let many = |n: usize| {
        json!(
            (0..n)
                .map(|i| class(&format!("k{i}"), &format!("Loại {i}")))
                .collect::<Vec<_>>()
        )
    };
    assert_eq!(split_codes(&many(12), &[]), Vec::<&str>::new());
    for wrong in [
        many(0),
        many(13),
        json!("k1"),
        json!([class("k1", "A"), class("k1", "B")]),
        json!([class("k1", "A"), class("k2", " a ")]),
        json!([class("Khóa", "A")]),
        json!([class("k1", "tất cả")]),
        json!([class("k1", " ")]),
        json!([class("k1", &"a".repeat(81))]),
        json!([{ "id": "k1", "name": "A", "script": "x" }]),
    ] {
        assert_eq!(split_codes(&wrong, &[]), ["PARAM_INVALID"], "{wrong}");
    }
}

/// CR-046 §3.5: only a complete "Tách thành cột" passes, before any run.
#[test]
fn a_split_parameter_needs_its_column_values_and_measure() {
    let problems = |split: serde_json::Value| {
        let definition = json!({
            "schema_version": 1,
            "name": "Tách",
            "nodes": [
                { "id": "start", "type": "trigger.manual", "params": {} },
                { "id": "file", "type": "source.excel", "params": { "schema": "s" } },
                { "id": "group", "type": "table.group", "params": { "group_by": ["ma"], "split": split } }
            ],
            "edges": [
                { "from": { "node": "start", "port": "start" }, "to": { "node": "file", "port": "start" } },
                { "from": { "node": "file", "port": "table" }, "to": { "node": "group", "port": "table" } }
            ]
        });
        validate_json(&definition.to_string())
            .err()
            .map(|errors| errors.iter().map(|e| e.code).collect::<Vec<_>>())
            .unwrap_or_default()
    };
    let values = json!([{ "id": "tm", "value": "TM" }, { "id": "ck", "value": "CK" }]);
    let ok = json!({ "column": "pt", "values": values, "how": "sum", "measure": "tien" });
    assert_eq!(problems(ok.clone()), Vec::<&str>::new());
    let count = json!({ "column": "pt", "values": values, "how": "count" });
    assert_eq!(problems(count), Vec::<&str>::new());

    let changed = |key: &str, value: serde_json::Value| {
        let mut split = ok.clone();
        split[key] = value;
        split
    };
    let many: Vec<_> = (0..13)
        .map(|i| json!({ "id": format!("v{i}"), "value": format!("V{i}") }))
        .collect();
    for wrong in [
        changed("how", "count".into()),
        changed("how", "avg".into()),
        changed("column", " ".into()),
        changed("extra", 1.into()),
        changed("values", json!([])),
        changed("values", many.into()),
        // The same value whatever the case, a repeated id, the id of the rest.
        changed(
            "values",
            json!([{ "id": "a", "value": "TM" }, { "id": "b", "value": " tm" }]),
        ),
        changed(
            "values",
            json!([{ "id": "a", "value": "TM" }, { "id": "a", "value": "CK" }]),
        ),
        changed("values", json!([{ "id": "other", "value": "TM" }])),
    ] {
        assert_eq!(problems(wrong.clone()), ["PARAM_INVALID"], "{wrong}");
    }
}
