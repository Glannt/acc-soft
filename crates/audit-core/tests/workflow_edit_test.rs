//! WF-040/041: a workflow edited in the app is checked before it is saved
//! (graph rules + what the Đối soát tab needs from its workflow), steps may
//! be renamed, and a rename of the workflow is a new version.

mod common;

use audit_core::repository::AuditError;
use audit_core::workflow_store::{
    BUILTIN_LEDGER, activate, check, ensure_builtin_workflows, list_workflows, run_day, save_draft,
};
use common::database;
use serde_json::{Value, json};
use workflow_engine::template::{DAILY_AUDIT, DAILY_AUDIT_LEDGER};

fn ledger() -> Value {
    serde_json::from_str(DAILY_AUDIT_LEDGER).unwrap()
}

fn codes(problems: &[workflow_engine::WorkflowError]) -> Vec<&str> {
    problems.iter().map(|p| p.code).collect()
}

#[test]
fn the_built_in_workflows_pass_the_check_for_their_place() {
    assert_eq!(
        codes(&check(BUILTIN_LEDGER, DAILY_AUDIT_LEDGER)),
        Vec::<&str>::new()
    );
    // The file-based template is fine elsewhere, not as the Đối soát workflow.
    assert_eq!(
        codes(&check("daily-audit-files", DAILY_AUDIT)),
        Vec::<&str>::new()
    );
    let problems = check(BUILTIN_LEDGER, DAILY_AUDIT);
    assert!(
        codes(&problems).contains(&"WORKFLOW_LEDGER_FILES"),
        "{problems:?}"
    );
    assert!(codes(&problems).contains(&"WORKFLOW_LEDGER_NO_INVOICES"));
    assert!(
        problems.iter().any(|p| p.node.is_some()),
        "located at a step"
    );
}

#[test]
fn a_ledger_workflow_must_be_started_by_the_button_and_read_invoices() {
    let mut folder = ledger();
    folder["nodes"][0]["type"] = json!("trigger.folder");
    folder["nodes"][0]["params"] = json!({ "folder": "C:/KiotViet" });
    let problems = check(BUILTIN_LEDGER, &folder.to_string());
    assert_eq!(codes(&problems), ["WORKFLOW_LEDGER_TRIGGER"]);
    assert_eq!(problems[0].node.as_deref(), Some("start"));

    let mut no_invoices = ledger();
    for node in no_invoices["nodes"].as_array_mut().unwrap() {
        if node["id"] == "invoices" {
            node["params"]["file"] = json!("daily_report");
        }
    }
    let problems = check(BUILTIN_LEDGER, &no_invoices.to_string());
    assert!(
        codes(&problems).contains(&"WORKFLOW_LEDGER_NO_INVOICES"),
        "{problems:?}"
    );
}

#[test]
fn graph_errors_come_with_their_step_or_connection() {
    let mut broken = ledger();
    broken["edges"].as_array_mut().unwrap().push(json!({
        "from": { "node": "daily", "port": "data" },
        "to": { "node": "step1_sale", "port": "invoices" }
    }));
    let problems = check(BUILTIN_LEDGER, &broken.to_string());
    assert!(problems.iter().any(|p| p.edge.is_some()), "{problems:?}");
    assert_eq!(
        codes(&check(BUILTIN_LEDGER, "{")),
        ["WORKFLOW_SCHEMA_INVALID"]
    );
}

#[test]
fn an_incompatible_draft_is_not_saved() {
    let conn = database();
    ensure_builtin_workflows(&conn).unwrap();
    let error = save_draft(&conn, BUILTIN_LEDGER, DAILY_AUDIT, None).unwrap_err();
    assert_eq!(error.code(), "WORKFLOW_INVALID");
    assert!(
        error
            .details()
            .iter()
            .any(|d| d.code == "WORKFLOW_LEDGER_FILES")
    );
}

#[test]
fn renamed_steps_and_a_renamed_workflow_still_run_the_same() {
    let mut conn = database();
    ensure_builtin_workflows(&conn).unwrap();
    let mut renamed = ledger();
    renamed["name"] = json!("Đối soát ngày — bản của cửa hàng");
    for node in renamed["nodes"].as_array_mut().unwrap() {
        if node["id"] == "invoices" {
            node["id"] = json!("hoa_don");
        }
    }
    for edge in renamed["edges"].as_array_mut().unwrap() {
        for end in ["from", "to"] {
            if edge[end]["node"] == "invoices" {
                edge[end]["node"] = json!("hoa_don");
            }
        }
    }
    let version = save_draft(&conn, BUILTIN_LEDGER, &renamed.to_string(), Some("Đổi tên")).unwrap();
    activate(&conn, BUILTIN_LEDGER, version, None).unwrap();

    let ledger_info = list_workflows(&conn)
        .unwrap()
        .into_iter()
        .find(|w| w.key == BUILTIN_LEDGER)
        .unwrap();
    assert_eq!(ledger_info.name, "Đối soát ngày — bản của cửa hàng");
    assert_eq!(ledger_info.active_version, Some(version));

    // Nothing imported: still the "import the invoice detail first" error,
    // found by the step's parameter, not its id.
    match run_day(&mut conn, "2026-12-03") {
        Err(AuditError::MissingInvoiceDetail { date }) => assert_eq!(date, "2026-12-03"),
        other => panic!("{:?}", other.map(|day| day.workflow_run_id)),
    }
}

#[test]
fn the_same_definition_written_differently_is_not_a_new_version() {
    let conn = database();
    ensure_builtin_workflows(&conn).unwrap();
    // What the editor sends back: compact, positions as 220.0, keys reordered.
    let mut same = ledger();
    for node in same["nodes"].as_array_mut().unwrap() {
        let x = node["position"]["x"].as_f64().unwrap();
        let y = node["position"]["y"].as_f64().unwrap();
        node["position"] = json!({ "y": y, "x": x });
    }
    let text = serde_json::to_string(&same).unwrap();
    assert_ne!(text, DAILY_AUDIT_LEDGER);
    let error = save_draft(&conn, BUILTIN_LEDGER, &text, None).unwrap_err();
    assert_eq!(error.code(), "WORKFLOW_UNCHANGED");

    same["nodes"][0]["position"]["x"] = json!(10.0);
    let moved = serde_json::to_string(&same).unwrap();
    assert_eq!(save_draft(&conn, BUILTIN_LEDGER, &moved, None).unwrap(), 2);
}
