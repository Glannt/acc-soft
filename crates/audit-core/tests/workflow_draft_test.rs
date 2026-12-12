//! WF-101 (CR-007): each workflow version keeps one working draft. "Lưu nháp"
//! overwrites it without making a version; a run always uses the stored
//! version, never the draft.

mod common;

use audit_core::workflow_store::{
    discard_version_draft, run_from_editor, save_draft, save_version_draft, version_draft, versions,
};
use common::{database, user_files, user_workbooks, user_workflow, user_workflow_definition};
use serde_json::Value;

const DAY: &str = "2026-12-03";

fn without_ao() -> Value {
    let mut definition = user_workflow_definition();
    definition["nodes"]
        .as_array_mut()
        .unwrap()
        .retain(|node| node["id"] != "ao");
    definition["edges"]
        .as_array_mut()
        .unwrap()
        .retain(|edge| edge["from"]["node"] != "ao" && edge["to"]["node"] != "ao");
    definition
}

#[test]
fn a_draft_is_overwritten_without_making_a_version_or_changing_one() {
    let mut conn = database();
    let key = user_workflow(&mut conn);
    let before = versions(&conn, &key).unwrap();
    assert_eq!(version_draft(&conn, &key, 1).unwrap(), None);

    // Work in progress with problems is kept as it is.
    save_version_draft(&conn, &key, 1, r#"{"schema_version": 1}"#).unwrap();
    let edited = without_ao().to_string();
    save_version_draft(&conn, &key, 1, &edited).unwrap();

    let draft = version_draft(&conn, &key, 1).unwrap().unwrap();
    assert_eq!(draft.base_version, 1);
    assert_eq!(draft.definition, edited);
    let after = versions(&conn, &key).unwrap();
    assert_eq!(after.len(), before.len());
    assert_eq!(after[0].sha256, before[0].sha256);
}

#[test]
fn a_draft_must_be_a_json_object_of_an_existing_version() {
    let mut conn = database();
    let key = user_workflow(&mut conn);
    let code = |result: Result<(), audit_core::workflow_store::WorkflowStoreError>| {
        result.unwrap_err().code()
    };
    assert_eq!(
        code(save_version_draft(&conn, &key, 1, "[1]")),
        "WORKFLOW_INVALID"
    );
    assert_eq!(
        code(save_version_draft(&conn, &key, 1, "not json")),
        "WORKFLOW_INVALID"
    );
    assert_eq!(
        code(save_version_draft(&conn, &key, 9, "{}")),
        "WORKFLOW_VERSION_NOT_FOUND"
    );
    assert_eq!(
        code(save_version_draft(&conn, "nope", 1, "{}")),
        "WORKFLOW_NOT_FOUND"
    );
    assert_eq!(
        version_draft(&conn, &key, 9).unwrap_err().code(),
        "WORKFLOW_VERSION_NOT_FOUND"
    );
}

#[test]
fn a_run_uses_the_version_not_its_draft_and_saving_as_a_version_clears_it() {
    let dir = tempfile::tempdir().unwrap();
    let (lines, report) = user_workbooks(dir.path());
    let mut conn = database();
    let key = user_workflow(&mut conn);

    let edited = without_ao().to_string();
    save_version_draft(&conn, &key, 1, &edited).unwrap();
    let run = run_from_editor(&mut conn, &key, 1, DAY, &user_files(&lines, &report), true).unwrap();
    assert!(
        run.findings.iter().any(|f| f.rule_code == "ao"),
        "v1 still has ao"
    );

    let saved = save_draft(&conn, &key, &edited, Some("bỏ ao")).unwrap();
    assert_eq!(saved, 2);
    discard_version_draft(&conn, &key, 1).unwrap();
    assert_eq!(version_draft(&conn, &key, 1).unwrap(), None);
    // No draft left is not an error.
    discard_version_draft(&conn, &key, 1).unwrap();

    let run = run_from_editor(&mut conn, &key, 2, DAY, &user_files(&lines, &report), true).unwrap();
    assert!(run.findings.iter().all(|f| f.rule_code != "ao"));
}
