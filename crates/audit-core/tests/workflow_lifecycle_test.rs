//! WF-020 (after CR-005): every saved version is a draft that runs; an
//! invalid or unchanged definition is not stored.
//! WF-021: a run runs again with the workflow version of the original run.
//! WF-094 (CR-005): a run of a version with a step the catalog no longer
//! lists is still listed and viewable, but never runs again.

mod common;

use audit_core::repository::AuditError;
use audit_core::workflow_store::{
    VersionStatus, graph, list_runs, rerun, run_detail, run_from_editor, save_draft, versions,
};
use common::{database, user_files, user_workbooks, user_workflow, user_workflow_definition};
use rusqlite::{Connection, params};
use serde_json::json;

const DAY: &str = "2026-12-03";

fn count(conn: &Connection, sql: &str) -> i64 {
    conn.query_row(sql, [], |row| row.get(0)).unwrap()
}

#[test]
fn invalid_or_unchanged_definitions_are_refused() {
    let mut conn = database();
    let key = user_workflow(&mut conn);

    let error = save_draft(&conn, &key, "{\"schema_version\": 1}", None).unwrap_err();
    assert_eq!(error.code(), "WORKFLOW_INVALID");
    let mut cycle = user_workflow_definition();
    cycle["edges"].as_array_mut().unwrap().push(json!({
        "from": { "node": "save", "port": "findings" },
        "to": { "node": "merge", "port": "findings" }
    }));
    let error = save_draft(&conn, &key, &cycle.to_string(), None).unwrap_err();
    assert_eq!(error.code(), "WORKFLOW_INVALID");
    assert!(error.details().iter().any(|d| d.code == "WORKFLOW_CYCLE"));

    let unchanged = user_workflow_definition().to_string();
    let error = save_draft(&conn, &key, &unchanged, None).unwrap_err();
    assert_eq!(error.code(), "WORKFLOW_UNCHANGED");
    let history = versions(&conn, &key).unwrap();
    assert_eq!(history.len(), 1, "nothing was stored");
    assert_eq!(history[0].status, VersionStatus::Draft);
}

#[test]
fn a_rerun_uses_the_workflow_version_of_the_original_run() {
    let dir = tempfile::tempdir().unwrap();
    let (lines, report) = user_workbooks(dir.path());
    let mut conn = database();
    let key = user_workflow(&mut conn);
    let first =
        run_from_editor(&mut conn, &key, 1, DAY, &user_files(&lines, &report), true).unwrap();
    assert!(first.findings.iter().any(|f| f.rule_code == "ao"));

    let mut without_ao = user_workflow_definition();
    without_ao["nodes"]
        .as_array_mut()
        .unwrap()
        .retain(|node| node["id"] != "ao");
    without_ao["edges"]
        .as_array_mut()
        .unwrap()
        .retain(|edge| edge["from"]["node"] != "ao" && edge["to"]["node"] != "ao");
    assert_eq!(
        save_draft(&conn, &key, &without_ao.to_string(), None).unwrap(),
        2
    );

    let again = rerun(&mut conn, first.workflow_run_id.as_ref().unwrap()).unwrap();
    assert_eq!(again.workflow_version, 1, "an older version still re-runs");
    assert!(again.run.findings.iter().any(|f| f.rule_code == "ao"));

    // CR-043 §4: the upgrade removed version 1; the run still has its copy.
    let upgrade = audit_infrastructure::MIGRATIONS
        .iter()
        .find(|m| m.name == "0020_one_version_per_workflow")
        .unwrap();
    conn.execute_batch(upgrade.sql).unwrap();
    assert_eq!(versions(&conn, &key).unwrap().len(), 1);
    let again = rerun(&mut conn, first.workflow_run_id.as_ref().unwrap()).unwrap();
    assert_eq!(again.workflow_version, 1);
    assert!(again.run.findings.iter().any(|f| f.rule_code == "ao"));
}

#[test]
fn an_unknown_run_cannot_be_rerun() {
    let mut conn = database();
    assert_eq!(
        rerun(&mut conn, "nope").unwrap_err().code(),
        "WORKFLOW_RUN_NOT_FOUND"
    );
}

// ---------------------------------------------------------------------------
// WF-094: runs logged before CR-005
// ---------------------------------------------------------------------------

/// The "Đối soát ngày từ dữ liệu đã nhập" definition shipped before CR-005,
/// trimmed; `source.ledger` and both `rule.*` kinds are removed.
const OLD_LEDGER: &str = r#"{
  "schema_version": 1,
  "name": "Đối soát ngày từ dữ liệu đã nhập",
  "nodes": [
    { "id": "start", "type": "trigger.manual", "params": {}, "position": { "x": 0, "y": 200 } },
    { "id": "invoices", "type": "source.ledger", "params": { "file": "invoice_detail" }, "position": { "x": 220, "y": 320 } },
    { "id": "step1_sale", "type": "rule.dg06_sale_line_discount", "params": {}, "position": { "x": 480, "y": 400 } },
    { "id": "step2_reconcile", "type": "rule.bc_reconcile", "params": {}, "position": { "x": 480, "y": 200 } },
    { "id": "merge", "type": "flow.merge_findings", "params": {}, "position": { "x": 740, "y": 260 } },
    { "id": "save", "type": "output.store_run", "params": {}, "position": { "x": 960, "y": 260 } }
  ],
  "edges": [
    { "from": { "node": "start", "port": "start" }, "to": { "node": "invoices", "port": "start" } },
    { "from": { "node": "invoices", "port": "data" }, "to": { "node": "step1_sale", "port": "invoices" } },
    { "from": { "node": "invoices", "port": "data" }, "to": { "node": "step2_reconcile", "port": "invoices" } },
    { "from": { "node": "step1_sale", "port": "findings" }, "to": { "node": "merge", "port": "findings" } },
    { "from": { "node": "step2_reconcile", "port": "findings" }, "to": { "node": "merge", "port": "findings" } },
    { "from": { "node": "merge", "port": "findings" }, "to": { "node": "save", "port": "findings" } }
  ]
}"#;

/// Stores the built-in ledger workflow, its active version and one logged
/// run with its steps, the way the code before CR-005 did. Returns the run id.
fn old_ledger_run(conn: &Connection) -> String {
    let id = "wf-ledger";
    let at = "2026-12-04T10:00:00+07:00";
    conn.execute(
        "INSERT INTO workflow (id, key, name, created_at)
         VALUES (?1, 'daily-audit-ledger', ?2, ?3)",
        params![id, "Đối soát ngày từ dữ liệu đã nhập", at],
    )
    .unwrap();
    conn.execute(
        "INSERT INTO workflow_version
             (workflow_id, version, status, schema_version, definition_json, sha256, note,
              created_at, origin)
         VALUES (?1, 1, 'ACTIVE', 1, ?2, ?3, NULL, ?4, 'BUILTIN')",
        params![id, OLD_LEDGER, "a".repeat(64), at],
    )
    .unwrap();
    conn.execute(
        "INSERT INTO workflow_version_event (workflow_id, version, status, note, created_at)
         VALUES (?1, 1, 'ACTIVE', NULL, ?2)",
        params![id, at],
    )
    .unwrap();
    let inputs = json!({
        "keyword_version": 1,
        "reconcile_profile_version": 1,
        "daily_batch_id": null,
        "invoice_batch_id": "batch-1",
        "sources": [{ "file_type": "INVOICE_DETAIL", "file_name": "HOA DON NGAY 3.12.26.xlsx",
                      "sha256": "b".repeat(64), "profile_version": 1, "batch_id": "batch-1" }]
    });
    let run_id = "run-old";
    conn.execute(
        "INSERT INTO workflow_run (id, workflow_key, version, business_date, trigger, status,
                                   started_at, completed_at, audit_run_id, inputs_json, rerun_of,
                                   snapshot_json)
         VALUES (?1, 'daily-audit-ledger', 1, ?2, 'manual', 'PARTIAL', ?3, ?3, NULL, ?4, NULL,
                 json_object('definition', json(?5), 'definitions', json('[]'),
                             'copied_at_upgrade', json('true')))",
        params![run_id, DAY, at, inputs.to_string(), OLD_LEDGER],
    )
    .unwrap();
    let skipped = r#"{"kind":"UPSTREAM_FAILED","node":"daily"}"#;
    let steps = [
        ("start", "trigger.manual", "SUCCEEDED", None),
        ("invoices", "source.ledger", "SUCCEEDED", None),
        (
            "step1_sale",
            "rule.dg06_sale_line_discount",
            "SUCCEEDED",
            None,
        ),
        (
            "step2_reconcile",
            "rule.bc_reconcile",
            "SKIPPED",
            Some(skipped),
        ),
        ("merge", "flow.merge_findings", "SUCCEEDED", None),
        ("save", "output.store_run", "SUCCEEDED", None),
    ];
    for (seq, (node, kind, status, skip)) in steps.iter().enumerate() {
        conn.execute(
            "INSERT INTO workflow_node_run (run_id, seq, node_id, node_kind, status, skip_json,
                                            error_code, records_in, records_out, duration_ms,
                                            missing_inputs_json)
             VALUES (?1, ?2, ?3, ?4, ?5, ?6, NULL, 0, 0, 1, '[]')",
            params![
                run_id,
                i64::try_from(seq).unwrap(),
                node,
                kind,
                status,
                skip
            ],
        )
        .unwrap();
    }
    run_id.to_string()
}

#[test]
fn an_old_run_of_a_removed_step_is_viewable_but_does_not_run_again() {
    let mut conn = database();
    let run_id = old_ledger_run(&conn);

    // Listed with the workflow it ran.
    let runs = list_runs(&conn, "daily-audit-ledger", 50).unwrap();
    assert_eq!(runs.len(), 1);
    assert_eq!(runs[0].id, run_id);
    assert_eq!(runs[0].status, "PARTIAL");
    assert!(runs[0].rerunnable);

    // Opens step by step; a removed kind is labelled with its type code.
    let detail = run_detail(&conn, &run_id).unwrap();
    assert_eq!(detail.run.business_date, DAY);
    assert_eq!(detail.nodes.len(), 6);
    assert!(!detail.snapshot_exact, "copied at the upgrade");
    let step = |id: &str| detail.nodes.iter().find(|n| n.node_id == id).unwrap();
    assert_eq!(step("step1_sale").rule_codes, ["DG06"]);
    assert_eq!(step("step2_reconcile").status, "SKIPPED");
    assert_eq!(step("step2_reconcile").rule_codes[0], "BC01");
    let inputs = detail.inputs.as_ref().unwrap();
    assert_eq!(inputs.keyword_version, Some(1));
    assert_eq!(inputs.sources[0].file_name, "HOA DON NGAY 3.12.26.xlsx");

    let node = |id: &str| detail.graph.nodes.iter().find(|n| n.id == id).unwrap();
    let removed = node("step2_reconcile");
    assert_eq!(removed.label, "rule.bc_reconcile");
    assert_eq!(removed.description, "");
    assert_eq!(node("invoices").label, "source.ledger");
    assert_eq!(node("start").label, "Bấm chạy");
    assert_eq!(node("merge").label, "Gộp kết quả");

    // The diagram of the version opens the same way.
    let diagram = graph(&conn, "daily-audit-ledger", None).unwrap();
    assert_eq!(diagram.nodes, detail.graph.nodes);
    assert_eq!(diagram.edges, detail.graph.edges);
    assert_eq!(diagram.info.version, 1);
    assert_eq!(diagram.edges.len(), 6);

    // Running it again is refused; nothing new is logged or stored.
    match rerun(&mut conn, &run_id) {
        Err(AuditError::Workflow { code }) => assert_eq!(code, "WORKFLOW_STEP_REMOVED"),
        other => panic!("{:?}", other.map(|day| day.workflow_run_id)),
    }
    assert_eq!(count(&conn, "SELECT COUNT(*) FROM workflow_run"), 1);
    assert_eq!(count(&conn, "SELECT COUNT(*) FROM workflow_node_run"), 6);
    assert_eq!(count(&conn, "SELECT COUNT(*) FROM audit_run"), 0);
}
