//! WF-101 (CR-007): each workflow version keeps one working draft. "Lưu nháp"
//! overwrites it without making a version; a run always uses the stored
//! version, never the draft.

mod common;

use audit_core::workflow_store::{
    EditorRun, discard_version_draft, run_draft, run_from_editor, save_draft, save_version_draft,
    version_draft, versions,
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

/// CR-042 AC-3: a wrong step fails, what needs it is skipped, and the other
/// branch gives its findings. The run is never shown as complete.
#[test]
fn a_trial_runs_as_far_as_it_goes() {
    let dir = tempfile::tempdir().unwrap();
    let (left, right) = user_workbooks(dir.path());
    let files = user_files(&left, &right);
    let mut conn = database();
    user_workflow(&mut conn);
    let status = |run: &EditorRun, id: &str| {
        let node = run.nodes.iter().find(|n| n.node_id == id).unwrap();
        (node.status.as_str(), node.error_code.clone())
    };
    let whole = run_draft(
        &mut conn,
        &user_workflow_definition().to_string(),
        DAY,
        &files,
    )
    .unwrap();

    let mut wrong = user_workflow_definition();
    wrong["nodes"][3]["params"] = serde_json::json!({});
    let run = run_draft(&mut conn, &wrong.to_string(), DAY, &files).unwrap();
    assert_eq!(
        status(&run, "pair"),
        ("FAILED", Some("PARAM_MISSING".to_string()))
    );
    assert_eq!(status(&run, "side").0, "SKIPPED");
    assert_eq!(status(&run, "lines").0, "SUCCEEDED");
    assert_eq!(status(&run, "ao").0, "SUCCEEDED");
    assert_eq!(run.status.as_str(), "PARTIAL");
    let of_ao = |run: &EditorRun| {
        let found = run.findings.iter().filter(|f| f.rule_code == "ao");
        found.map(|f| f.message.clone()).collect::<Vec<_>>()
    };
    assert_ne!(of_ao(&run), Vec::<String>::new());
    assert_eq!(of_ao(&run), of_ao(&whole));

    // An edge of the wrong type is the fault of the step it feeds.
    let mut mixed = user_workflow_definition();
    mixed["edges"][5]["from"] = serde_json::json!({ "node": "lines", "port": "table" });
    let run = run_draft(&mut conn, &mixed.to_string(), DAY, &files).unwrap();
    assert_eq!(status(&run, "side").0, "FAILED");
    assert_eq!(status(&run, "pair").0, "SUCCEEDED");

    // A loop runs nothing in it, and does not hang.
    let mut looped = user_workflow_definition();
    looped["edges"][4]["from"] = serde_json::json!({ "node": "ao", "port": "findings" });
    let run = run_draft(&mut conn, &looped.to_string(), DAY, &files).unwrap();
    assert_eq!(status(&run, "ao").0, "FAILED");
    assert_eq!(status(&run, "pair").0, "SUCCEEDED");

    // One file not picked: its step fails, the other file's branch runs.
    let one = [("lines".to_string(), vec![left])].into();
    let run = run_draft(
        &mut conn,
        &user_workflow_definition().to_string(),
        DAY,
        &one,
    )
    .unwrap();
    assert_eq!(status(&run, "report").0, "FAILED");
    assert_eq!(of_ao(&run), of_ao(&whole));
}
