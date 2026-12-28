//! WF-030: a stored workflow version can be read as a diagram (steps with
//! catalog names and positions, connections with what travels on them).
//! WF-031: a logged run can be read step by step — status, counts,
//! duration, why a step was skipped, and which finding codes a check step
//! produced — and the run list says which runs can be run again.

mod common;

use std::collections::BTreeMap;

use audit_core::workflow_store::{
    VersionStatus, graph, list_runs, list_workflows, rerun, run_detail, run_from_editor, save_draft,
};
use serde_json::json;

use common::{database, user_files, user_workbooks, user_workflow, user_workflow_definition};

const DAY: &str = "2026-12-03";

#[test]
fn the_newest_version_reads_as_a_diagram() {
    let mut conn = database();
    let key = user_workflow(&mut conn);

    let workflows = list_workflows(&conn).unwrap();
    let created = workflows.iter().find(|w| w.key == key).unwrap();
    assert_eq!(created.name, "Kiểm tra tệp Excel");
    assert_eq!(created.active_version, None);

    let diagram = graph(&conn, &key, None).unwrap();
    assert_eq!(diagram.info.version, 1);
    assert_eq!(diagram.info.status, VersionStatus::Draft);
    let definition = user_workflow_definition();
    assert_eq!(
        diagram.nodes.len(),
        definition["nodes"].as_array().unwrap().len()
    );
    assert_eq!(
        diagram.edges.len(),
        definition["edges"].as_array().unwrap().len()
    );

    let pair = diagram.nodes.iter().find(|n| n.id == "pair").unwrap();
    assert_eq!(pair.label, "Đối soát hai bảng");
    assert_eq!(pair.position, Some((480.0, 200.0)));
    assert!(!pair.is_rule, "no rule.* step is left in the catalog");
    let lines = diagram.nodes.iter().find(|n| n.id == "lines").unwrap();
    assert_eq!(lines.label, "Lấy một tệp Excel");
    assert_eq!(lines.params["schema"], "hdct");

    let into_pair = diagram
        .edges
        .iter()
        .find(|e| e.to_node == "pair" && e.to_port == "left")
        .unwrap();
    assert_eq!(into_pair.data_label, "Bảng từ tệp Excel");
    let into_side = diagram.edges.iter().find(|e| e.to_node == "side").unwrap();
    assert_eq!(into_side.data_label, "Bảng đối soát");
    let into_save = diagram.edges.iter().find(|e| e.to_node == "save").unwrap();
    assert_eq!(into_save.data_label, "Kết quả đối soát");
}

#[test]
fn an_older_version_can_be_viewed_but_unknown_ones_cannot() {
    let mut conn = database();
    let key = user_workflow(&mut conn);
    let mut without_ao = user_workflow_definition();
    without_ao["nodes"]
        .as_array_mut()
        .unwrap()
        .retain(|node| node["id"] != "ao");
    without_ao["edges"]
        .as_array_mut()
        .unwrap()
        .retain(|edge| edge["from"]["node"] != "ao" && edge["to"]["node"] != "ao");
    save_draft(&conn, &key, &without_ao.to_string(), None).unwrap();

    // Nothing is active (CR-005): the diagram shown by default is the newest.
    let newest = graph(&conn, &key, None).unwrap();
    assert_eq!(newest.info.version, 2);
    assert!(newest.nodes.iter().all(|n| n.id != "ao"));
    let older = graph(&conn, &key, Some(1)).unwrap();
    assert_eq!(older.info.status, VersionStatus::Draft);
    assert!(older.nodes.iter().any(|n| n.id == "ao"));

    assert_eq!(
        graph(&conn, &key, Some(9)).unwrap_err().code(),
        "WORKFLOW_VERSION_NOT_FOUND"
    );
    assert_eq!(
        graph(&conn, "nope", None).unwrap_err().code(),
        "WORKFLOW_NOT_FOUND"
    );
}

#[test]
fn a_run_reads_step_by_step_with_the_codes_each_check_step_produced() {
    let dir = tempfile::tempdir().unwrap();
    let (lines, _) = user_workbooks(dir.path());
    let mut conn = database();
    let key = user_workflow(&mut conn);

    // No report file: its step fails, the reconcile branch is skipped.
    let files: BTreeMap<_, _> = [("lines".to_string(), vec![lines])].into();
    let first = run_from_editor(&mut conn, &key, 1, DAY, &files, true).unwrap();
    let first_id = first.workflow_run_id.clone().unwrap();
    let detail = run_detail(&conn, &first_id).unwrap();
    assert_eq!(detail.run.status, "PARTIAL");
    assert_eq!(detail.run.trigger, "manual");
    assert_eq!(detail.run.business_date, DAY);
    assert_eq!(detail.run.audit_run_id, first.audit_run_id);
    assert!(detail.run.audit_run_id.is_some());
    assert!(detail.run.rerunnable);
    assert_eq!(detail.graph.info.version, 1);

    let inputs = detail.inputs.as_ref().unwrap();
    assert_eq!(inputs.keyword_version, None);
    assert_eq!(inputs.reconcile_profile_version, None);
    assert_eq!(inputs.sources.len(), 1);
    assert_eq!(inputs.sources[0].file_type, "EXCEL");
    assert_eq!(inputs.sources[0].file_name, "hdct.xlsx");
    assert_eq!(inputs.sources[0].sha256.len(), 64);
    assert_eq!(inputs.sources[0].profile_version, Some(1));

    let step = |id: &str| detail.nodes.iter().find(|n| n.node_id == id).unwrap();
    // Every step of the version is logged, in execution order.
    assert_eq!(detail.nodes.len(), detail.graph.nodes.len());
    assert!(detail.nodes.windows(2).all(|w| w[0].seq < w[1].seq));

    assert_eq!(step("report").status, "FAILED");
    assert_eq!(
        step("report").error_code.as_deref(),
        Some("SOURCE_FILE_NOT_GIVEN")
    );
    let skipped = step("pair");
    assert_eq!(skipped.status, "SKIPPED");
    assert_eq!(skipped.skip.as_ref().unwrap()["kind"], "UPSTREAM_FAILED");
    assert_eq!(skipped.skip.as_ref().unwrap()["node"], "report");
    assert_eq!(step("side").rule_codes, ["one-side"]);

    let ao = step("ao");
    assert_eq!(ao.status, "SUCCEEDED");
    assert_eq!(ao.rule_codes, ["ao"]);
    assert_eq!(ao.records_in, 4);
    let ao_found = first
        .findings
        .iter()
        .filter(|f| f.rule_code == "ao")
        .count();
    assert_eq!(ao.records_out, i64::try_from(ao_found).unwrap());
    assert_eq!(step("merge").rule_codes, Vec::<String>::new());
    assert_eq!(step("merge").missing_inputs, ["side"]);

    // A re-run is listed first and points to the run it repeats.
    let again = rerun(&mut conn, &first_id).unwrap();
    let runs = list_runs(&conn, &key, 50).unwrap();
    assert_eq!(runs.len(), 2);
    assert_eq!(runs[0].id, again.workflow_run_id);
    assert_eq!(runs[0].trigger, "rerun");
    assert_eq!(runs[0].rerun_of.as_deref(), Some(first_id.as_str()));
    assert_eq!(runs[1].id, first_id);
    assert_eq!(list_runs(&conn, &key, 1).unwrap().len(), 1);

    assert_eq!(
        run_detail(&conn, "nope").unwrap_err().code(),
        "WORKFLOW_RUN_NOT_FOUND"
    );
}

#[test]
fn a_full_run_with_both_files_completes_every_step() {
    let dir = tempfile::tempdir().unwrap();
    let (lines, report) = user_workbooks(dir.path());
    let mut conn = database();
    let key = user_workflow(&mut conn);

    let run = run_from_editor(&mut conn, &key, 1, DAY, &user_files(&lines, &report), true).unwrap();
    let detail = run_detail(&conn, run.workflow_run_id.as_ref().unwrap()).unwrap();
    assert_eq!(detail.run.status, "COMPLETED");
    assert!(
        detail.nodes.iter().all(|n| n.status == "SUCCEEDED"),
        "{:?}",
        detail.nodes
    );
    let inputs = detail.inputs.unwrap();
    assert_eq!(inputs.sources.len(), 2);
    let names: Vec<&str> = inputs
        .sources
        .iter()
        .map(|s| s.file_name.as_str())
        .collect();
    assert!(
        names.contains(&"hdct.xlsx") && names.contains(&"bc.xlsx"),
        "{names:?}"
    );
}

/// CR-044 §5.1: a wire from a class shows the name the user gave it.
#[test]
fn a_wire_from_a_class_is_named_after_it() {
    let mut conn = database();
    let key = user_workflow(&mut conn);
    let edge = |port: &str| json!({ "from": { "node": "split", "port": port }, "to": { "node": "after", "port": "table" } });
    let definition = json!({
        "schema_version": 1, "name": "Nhánh",
        "nodes": [
            { "id": "split", "type": "table.classify", "params": { "classes": [{ "id": "k1", "name": "Loại một" }] } },
            { "id": "after", "type": "check.criteria", "params": {} }
        ],
        "edges": [edge("class:k1"), edge("all")]
    });
    // Written directly: the step cannot be saved until LNK-005.
    conn.execute(
        "UPDATE workflow_version SET definition_json = ?1 WHERE workflow_id = (SELECT id FROM workflow WHERE key = ?2)",
        [definition.to_string(), key.clone()],
    )
    .unwrap();
    let labels: Vec<_> = graph(&conn, &key, None)
        .unwrap()
        .edges
        .into_iter()
        .map(|e| (e.data_label, e.branch.unwrap()))
        .collect();
    let table = || "Bảng từ tệp Excel".to_string();
    assert_eq!(
        labels,
        [
            (table(), "Loại một".to_string()),
            (table(), "Tất cả".to_string())
        ]
    );
}
