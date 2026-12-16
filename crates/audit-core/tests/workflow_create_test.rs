//! WF-086 (WF-FR-015, CR-003): the user creates an empty workflow or clones
//! a version of another one into a new workflow with its own history.

mod common;

use audit_core::workflow_store::{
    VersionStatus, WorkflowStoreError, create_workflow, list_workflows, versions,
};
use common::{database, user_workflow, user_workflow_definition};
use serde_json::{Value, json};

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
    let key = create_workflow(&conn, "LOCAL_USER", "  Đối soát trả hàng  ", &empty("x")).unwrap();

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
    let mut conn = database();
    let source = user_workflow(&mut conn);
    let before = versions(&conn, &source).unwrap();
    let original = user_workflow_definition();

    let key = create_workflow(
        &conn,
        "LOCAL_USER",
        "Bản sao đối soát",
        &original.to_string(),
    )
    .unwrap();

    assert_ne!(key, source);
    assert_eq!(versions(&conn, &source).unwrap(), before);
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
    // Same steps; the definition's name follows the new workflow.
    assert_eq!(stored["nodes"], original["nodes"]);
    assert_eq!(stored["name"], "Bản sao đối soát");
}

#[test]
fn bad_names_and_definitions_are_refused_with_stable_codes() {
    let conn = database();
    create_workflow(&conn, "LOCAL_USER", "Đối soát A", &empty("a")).unwrap();

    let code = |name: &str, definition: &str| {
        create_workflow(&conn, "LOCAL_USER", name, definition)
            .unwrap_err()
            .code()
    };
    assert_eq!(code("   ", &empty("b")), "WORKFLOW_NAME_INVALID");
    assert_eq!(code(&"x".repeat(81), &empty("b")), "WORKFLOW_NAME_INVALID");
    assert_eq!(code("đối soát a", &empty("b")), "WORKFLOW_NAME_TAKEN");
    assert_eq!(code("Đối soát B", "{"), "WORKFLOW_INVALID");
    assert_eq!(list_workflows(&conn).unwrap().len(), 1);
}

/// WF-094 (CR-005): a step kind the catalog no longer lists cannot be
/// brought back by creating or cloning a workflow.
#[test]
fn a_definition_with_a_removed_step_is_not_created() {
    let conn = database();
    let mut old: Value = serde_json::from_str(&empty("x")).unwrap();
    old["nodes"]
        .as_array_mut()
        .unwrap()
        .push(json!({ "id": "step2_reconcile", "type": "rule.bc_reconcile", "params": {} }));

    let error = create_workflow(&conn, "LOCAL_USER", "Bản cũ", &old.to_string()).unwrap_err();
    let WorkflowStoreError::Invalid(problems) = &error else {
        panic!("{error:?}");
    };
    assert_eq!(error.code(), "WORKFLOW_INVALID");
    let unknown = problems
        .iter()
        .find(|p| p.code == "NODE_TYPE_UNKNOWN")
        .unwrap_or_else(|| panic!("{problems:?}"));
    assert_eq!(unknown.node.as_deref(), Some("step2_reconcile"));
    assert_eq!(list_workflows(&conn).unwrap(), Vec::new());
}

// --- WF-086: rename, archive / restore, append-only events ---------------

use audit_core::workflow_store::{
    WorkflowEventKind, archive_workflow, create_workflow_from, rename_workflow, restore_workflow,
    workflow_events,
};

fn sha_of(conn: &rusqlite::Connection, key: &str) -> Vec<String> {
    versions(conn, key)
        .unwrap()
        .into_iter()
        .map(|v| v.sha256)
        .collect()
}

#[test]
fn a_rename_changes_only_the_name_and_is_recorded() {
    let conn = database();
    let key = create_workflow(&conn, "LOCAL_USER", "Đối soát A", &empty("a")).unwrap();
    create_workflow(&conn, "LOCAL_USER", "Đối soát B", &empty("b")).unwrap();
    let before = sha_of(&conn, &key);

    let code = |name: &str| {
        rename_workflow(&conn, "LOCAL_USER", &key, name)
            .unwrap_err()
            .code()
    };
    assert_eq!(code(" "), "WORKFLOW_NAME_INVALID");
    assert_eq!(code("đối soát b"), "WORKFLOW_NAME_TAKEN");
    assert_eq!(
        rename_workflow(&conn, "LOCAL_USER", "user-none", "X")
            .unwrap_err()
            .code(),
        "WORKFLOW_NOT_FOUND"
    );

    rename_workflow(&conn, "LOCAL_USER", &key, "  Đối soát mới ").unwrap();
    let info = list_workflows(&conn)
        .unwrap()
        .into_iter()
        .find(|w| w.key == key)
        .unwrap();
    assert_eq!(info.name, "Đối soát mới");
    assert_eq!(sha_of(&conn, &key), before);

    let events = workflow_events(&conn, &key).unwrap();
    let kinds: Vec<WorkflowEventKind> = events.iter().map(|e| e.kind).collect();
    assert_eq!(
        kinds,
        [WorkflowEventKind::Created, WorkflowEventKind::Renamed]
    );
    assert_eq!(events[1].old_name.as_deref(), Some("Đối soát A"));
    assert_eq!(events[1].new_name.as_deref(), Some("Đối soát mới"));
    assert_eq!(events[1].actor, "LOCAL_USER");
}

#[test]
fn archive_hides_without_deleting_and_restore_brings_it_back() {
    let conn = database();
    let key = create_workflow(&conn, "LOCAL_USER", "Đối soát A", &empty("a")).unwrap();

    archive_workflow(&conn, "LOCAL_USER", &key).unwrap();
    let info = list_workflows(&conn)
        .unwrap()
        .into_iter()
        .find(|w| w.key == key)
        .unwrap();
    assert!(info.archived);
    assert_eq!(versions(&conn, &key).unwrap().len(), 1);
    // An archived workflow frees its name.
    let other = create_workflow(&conn, "LOCAL_USER", "Đối soát A", &empty("a")).unwrap();
    assert_eq!(
        archive_workflow(&conn, "LOCAL_USER", &key)
            .unwrap_err()
            .code(),
        "WORKFLOW_ALREADY_ARCHIVED"
    );

    // Restoring would make two live workflows share a name.
    assert_eq!(
        restore_workflow(&conn, "LOCAL_USER", &key)
            .unwrap_err()
            .code(),
        "WORKFLOW_NAME_TAKEN"
    );
    rename_workflow(&conn, "LOCAL_USER", &other, "Đối soát C").unwrap();
    restore_workflow(&conn, "LOCAL_USER", &key).unwrap();
    assert!(
        !list_workflows(&conn)
            .unwrap()
            .into_iter()
            .find(|w| w.key == key)
            .unwrap()
            .archived
    );
    assert_eq!(
        restore_workflow(&conn, "LOCAL_USER", &key)
            .unwrap_err()
            .code(),
        "WORKFLOW_NOT_ARCHIVED"
    );

    let kinds: Vec<WorkflowEventKind> = workflow_events(&conn, &key)
        .unwrap()
        .iter()
        .map(|e| e.kind)
        .collect();
    assert_eq!(
        kinds,
        [
            WorkflowEventKind::Created,
            WorkflowEventKind::Archived,
            WorkflowEventKind::Restored
        ]
    );
}

#[test]
fn a_clone_records_where_it_came_from() {
    let mut conn = database();
    let source = user_workflow(&mut conn);
    let key = create_workflow_from(
        &conn,
        "acct-7",
        "Bản sao",
        &user_workflow_definition().to_string(),
        Some((&source, 1)),
    )
    .unwrap();

    let events = workflow_events(&conn, &key).unwrap();
    assert_eq!(events.len(), 1);
    assert_eq!(events[0].kind, WorkflowEventKind::ClonedFrom);
    assert_eq!(events[0].actor, "acct-7");
    assert_eq!(events[0].source_key.as_deref(), Some(source.as_str()));
    assert_eq!(events[0].source_version, Some(1));
    assert_eq!(
        create_workflow_from(
            &conn,
            "LOCAL_USER",
            "Bản sao 2",
            &empty("x"),
            Some(("user-none", 1))
        )
        .unwrap_err()
        .code(),
        "WORKFLOW_NOT_FOUND"
    );
}

#[test]
fn workflow_events_cannot_be_changed_or_deleted() {
    let conn = database();
    create_workflow(&conn, "LOCAL_USER", "Đối soát A", &empty("a")).unwrap();
    assert!(
        conn.execute("UPDATE workflow_event SET new_name = 'x'", [])
            .is_err()
    );
    assert!(conn.execute("DELETE FROM workflow_event", []).is_err());
}
