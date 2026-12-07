//! WF-086 (WF-FR-015, CR-003): the user creates an empty workflow or clones
//! a version of another one into a new workflow with its own history.

mod common;

use audit_core::workflow_store::{
    BUILTIN_LEDGER, VersionStatus, create_workflow, ensure_builtin_workflows, list_workflows,
    versions,
};
use common::database;
use serde_json::{Value, json};
use workflow_engine::template::DAILY_AUDIT_LEDGER;

fn empty(name: &str) -> String {
    json!({
        "schema_version": 1,
        "name": name,
        "nodes": [{ "id": "start", "type": "trigger.manual", "position": { "x": 40, "y": 120 } }],
        "edges": []
    })
    .to_string()
}

#[test]
fn an_empty_workflow_starts_as_a_draft_v1() {
    let conn = database();
    let key = create_workflow(&conn, "  Đối soát trả hàng  ", &empty("x")).unwrap();

    assert!(key.starts_with("user-"), "{key}");
    let all = list_workflows(&conn).unwrap();
    let created = all.iter().find(|w| w.key == key).unwrap();
    assert_eq!(created.name, "Đối soát trả hàng");
    assert_eq!(created.active_version, None);
    let history = versions(&conn, &key).unwrap();
    assert_eq!(history.len(), 1);
    assert_eq!(
        (history[0].version, history[0].status),
        (1, VersionStatus::Draft)
    );
}

#[test]
fn a_clone_copies_the_version_and_leaves_the_original_alone() {
    let conn = database();
    ensure_builtin_workflows(&conn).unwrap();
    let before = versions(&conn, BUILTIN_LEDGER).unwrap();

    let key = create_workflow(&conn, "Bản sao đối soát", DAILY_AUDIT_LEDGER).unwrap();

    assert_eq!(versions(&conn, BUILTIN_LEDGER).unwrap(), before);
    let copy = versions(&conn, &key).unwrap();
    assert_eq!(copy.len(), 1);
    let stored: String = conn
        .query_row(
            "SELECT definition_json FROM workflow_version v JOIN workflow w ON w.id = v.workflow_id \
             WHERE w.key = ?1",
            [&key],
            |row| row.get(0),
        )
        .unwrap();
    let stored: Value = serde_json::from_str(&stored).unwrap();
    let original: Value = serde_json::from_str(DAILY_AUDIT_LEDGER).unwrap();
    // Same steps; the definition's name follows the new workflow.
    assert_eq!(stored["nodes"], original["nodes"]);
    assert_eq!(stored["name"], "Bản sao đối soát");
}

#[test]
fn bad_names_and_definitions_are_refused_with_stable_codes() {
    let conn = database();
    create_workflow(&conn, "Đối soát A", &empty("a")).unwrap();

    let code =
        |name: &str, definition: &str| create_workflow(&conn, name, definition).unwrap_err().code();
    assert_eq!(code("   ", &empty("b")), "WORKFLOW_NAME_INVALID");
    assert_eq!(code(&"x".repeat(81), &empty("b")), "WORKFLOW_NAME_INVALID");
    assert_eq!(code("đối soát a", &empty("b")), "WORKFLOW_NAME_TAKEN");
    assert_eq!(code("Đối soát B", "{"), "WORKFLOW_INVALID");
    assert_eq!(list_workflows(&conn).unwrap().len(), 1);
}
