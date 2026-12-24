//! WF-040/041: a workflow edited in the app is checked before it is saved,
//! steps may be renamed, and a rename of the workflow is a new version.
//! WF-094 (CR-005): a step kind outside the catalog is refused.

mod common;

use std::collections::BTreeMap;

use audit_core::workflow_store::{WorkflowStoreError, check, graph, run_from_editor, save_draft};
use common::{database, user_files, user_workbooks, user_workflow, user_workflow_definition};
use serde_json::{Value, json};
use workflow_engine::execute::RunStatus;

const DAY: &str = "2026-12-03";

fn codes(problems: &[workflow_engine::WorkflowError]) -> Vec<&str> {
    problems.iter().map(|p| p.code).collect()
}

#[test]
fn a_workflow_of_the_catalog_steps_passes_the_check() {
    assert_eq!(
        codes(&check(&user_workflow_definition().to_string())),
        Vec::<&str>::new()
    );
}

#[test]
fn graph_errors_come_with_their_step_or_connection() {
    let mut broken = user_workflow_definition();
    broken["edges"].as_array_mut().unwrap().push(json!({
        "from": { "node": "lines", "port": "table" },
        "to": { "node": "save", "port": "findings" }
    }));
    let problems = check(&broken.to_string());
    assert!(problems.iter().any(|p| p.edge.is_some()), "{problems:?}");
    assert_eq!(codes(&check("{")), ["WORKFLOW_SCHEMA_INVALID"]);
}

#[test]
fn a_draft_with_a_removed_step_is_not_saved() {
    let mut conn = database();
    let key = user_workflow(&mut conn);
    let mut old = user_workflow_definition();
    old["nodes"]
        .as_array_mut()
        .unwrap()
        .push(json!({ "id": "step1_sale", "type": "rule.dg06_sale_line_discount", "params": {} }));

    let problems = check(&old.to_string());
    let error = save_draft(&conn, &key, &old.to_string(), None).unwrap_err();
    let WorkflowStoreError::Invalid(details) = &error else {
        panic!("{error:?}");
    };
    assert_eq!(error.code(), "WORKFLOW_INVALID");
    assert_eq!(details, &problems);
    let unknown = details
        .iter()
        .find(|d| d.code == "NODE_TYPE_UNKNOWN")
        .unwrap_or_else(|| panic!("{details:?}"));
    assert_eq!(unknown.node.as_deref(), Some("step1_sale"));
    assert_eq!(
        audit_core::workflow_store::versions(&conn, &key)
            .unwrap()
            .len(),
        1,
        "nothing was stored"
    );
}

/// Each finding without its random id.
fn found(run: &audit_core::workflow_store::EditorRun) -> Vec<(String, Value)> {
    let mut rows: Vec<_> = run
        .findings
        .iter()
        .map(|f| (f.rule_code.clone(), f.evidence["record"].clone()))
        .collect();
    rows.sort_by(|a, b| format!("{a:?}").cmp(&format!("{b:?}")));
    rows
}

#[test]
fn renamed_steps_and_a_renamed_workflow_still_run_the_same() {
    let dir = tempfile::tempdir().unwrap();
    let (left, right) = user_workbooks(dir.path());
    let mut conn = database();
    let key = user_workflow(&mut conn);
    let before =
        run_from_editor(&mut conn, &key, 1, DAY, &user_files(&left, &right), true).unwrap();
    assert_eq!(before.status, RunStatus::Completed, "{:?}", before.nodes);

    let mut renamed = user_workflow_definition();
    renamed["name"] = json!("Kiểm tra tệp Excel — bản của cửa hàng");
    for node in renamed["nodes"].as_array_mut().unwrap() {
        if node["id"] == "lines" {
            node["id"] = json!("hoa_don");
        }
    }
    for edge in renamed["edges"].as_array_mut().unwrap() {
        for end in ["from", "to"] {
            if edge[end]["node"] == "lines" {
                edge[end]["node"] = json!("hoa_don");
            }
        }
    }
    let version = save_draft(&conn, &key, &renamed.to_string(), Some("Đổi tên")).unwrap();
    assert_eq!(version, 2);
    assert_eq!(
        graph(&conn, &key, Some(version)).unwrap().name,
        "Kiểm tra tệp Excel — bản của cửa hàng"
    );

    // The file goes to the step by its new id.
    let files: BTreeMap<_, _> = [
        ("hoa_don".to_string(), vec![left.clone()]),
        ("report".to_string(), vec![right.clone()]),
    ]
    .into();
    let after = run_from_editor(&mut conn, &key, version, DAY, &files, true).unwrap();
    assert_eq!(after.status, RunStatus::Completed, "{:?}", after.nodes);
    assert_eq!(found(&after), found(&before));
}

#[test]
fn the_same_definition_written_differently_is_not_a_new_version() {
    let mut conn = database();
    let key = user_workflow(&mut conn);
    let stored: String = conn
        .query_row(
            "SELECT definition_json FROM workflow_version v JOIN workflow w ON w.id = v.workflow_id \
             WHERE w.key = ?1",
            [&key],
            |row| row.get(0),
        )
        .unwrap();
    // What the editor sends back: positions as 220.0, keys reordered.
    let mut same: Value = serde_json::from_str(&stored).unwrap();
    for node in same["nodes"].as_array_mut().unwrap() {
        let x = node["position"]["x"].as_f64().unwrap();
        let y = node["position"]["y"].as_f64().unwrap();
        node["position"] = json!({ "y": y, "x": x });
    }
    let text = serde_json::to_string(&same).unwrap();
    assert_ne!(text, stored);
    let error = save_draft(&conn, &key, &text, None).unwrap_err();
    assert_eq!(error.code(), "WORKFLOW_UNCHANGED");

    same["nodes"][0]["position"]["x"] = json!(10.0);
    let moved = serde_json::to_string(&same).unwrap();
    assert_eq!(save_draft(&conn, &key, &moved, None).unwrap(), 2);
}
