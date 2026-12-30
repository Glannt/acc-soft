//! FOUND-010 — startup and offline smoke test.
//!
//! Builds the app on Tauri's mock runtime with the *same* command list as the
//! real shell, opens a real SQLite file in a temporary app-data directory, and
//! drives the commands through the IPC layer the React UI uses:
//! startup → status → create a workflow → run it → view → verify (CR-005).
//! Nothing here needs a network connection.

use std::path::Path;

use serde_json::{Value, json};
use tauri::ipc::{CallbackFn, InvokeBody};
use tauri::test::{INVOKE_KEY, MockRuntime, get_ipc_response, mock_builder};
use tauri::webview::InvokeRequest;
use tauri::{App, WebviewWindow, WebviewWindowBuilder};

use crate::db::Database;
use crate::{AppState, with_commands};

/// The origin the bundled UI is served from; any other origin is remote and
/// must not reach the commands.
const APP_ORIGIN: &str = if cfg!(windows) {
    "http://tauri.localhost"
} else {
    "tauri://localhost"
};

fn app(data_dir: &Path) -> (App<MockRuntime>, WebviewWindow<MockRuntime>) {
    app_with_session(data_dir, Some(full_session()))
}

fn full_session() -> licensing::Session {
    licensing::Session {
        account_id: "acc-test".into(),
        display_name: "Test".into(),
        perms: licensing::Perm::ALL.into_iter().collect(),
        expires_at: chrono::Utc::now() + chrono::Duration::days(7),
        mode: licensing::Mode::Full,
    }
}

fn app_with_session(
    data_dir: &Path,
    session: Option<licensing::Session>,
) -> (App<MockRuntime>, WebviewWindow<MockRuntime>) {
    let database = Database::open(data_dir.join("audit.sqlite")).expect("open database");
    let app = with_commands(mock_builder())
        .manage(AppState::new(database, session))
        // The real context: real capabilities (ACL) and the real window label.
        .build(tauri::generate_context!())
        .expect("build mock app");
    let webview = WebviewWindowBuilder::new(&app, "main", Default::default())
        .build()
        .expect("build webview");
    (app, webview)
}

fn invoke(webview: &WebviewWindow<MockRuntime>, cmd: &str, args: Value) -> Result<Value, Value> {
    invoke_from(webview, APP_ORIGIN, cmd, args)
}

fn invoke_from(
    webview: &WebviewWindow<MockRuntime>,
    origin: &str,
    cmd: &str,
    args: Value,
) -> Result<Value, Value> {
    get_ipc_response(
        webview,
        InvokeRequest {
            cmd: cmd.into(),
            callback: CallbackFn(0),
            error: CallbackFn(1),
            url: origin.parse().unwrap(),
            body: InvokeBody::Json(args),
            headers: Default::default(),
            invoke_key: INVOKE_KEY.to_string(),
        },
    )
    .map(|body| body.deserialize::<Value>().expect("json response"))
}

fn invoice_workbook(dir: &Path, name: &str) -> String {
    use rust_xlsxwriter::{ExcelDateTime, Format, Workbook};

    let mut workbook = Workbook::new();
    let sheet = workbook.add_worksheet();
    for (col, header) in [
        "Mã hóa đơn",
        "Thời gian",
        "Khách cần trả",
        "Tên hàng",
        "Số lượng",
    ]
    .iter()
    .enumerate()
    {
        sheet
            .write_string(0, u16::try_from(col).unwrap(), *header)
            .unwrap();
    }
    let time = ExcelDateTime::parse_from_str("2026-12-03 09:15:00").unwrap();
    let date_format = Format::new().set_num_format("dd/mm/yyyy hh:mm:ss");
    for (index, code) in ["HD1", "HD2"].iter().enumerate() {
        let row = u32::try_from(index).unwrap() + 1;
        sheet.write_string(row, 0, *code).unwrap();
        sheet
            .write_datetime_with_format(row, 1, &time, &date_format)
            .unwrap();
        sheet.write_number(row, 2, 228_000.0).unwrap();
        sheet.write_string(row, 3, "Sản phẩm mẫu").unwrap();
        sheet.write_number(row, 4, 1.0).unwrap();
    }
    let path = dir.join(name);
    workbook.save(&path).unwrap();
    path.display().to_string()
}

/// Saves a file schema and a keyword check, then creates a workflow from the
/// CR-005 kinds (Bấm chạy → Tệp Excel → Kiểm tra → Lưu lần đối soát);
/// returns its key. Its v1 runs on `reconcile_workbooks`' invoice lines.
fn create_file_check_workflow(webview: &WebviewWindow<MockRuntime>) -> String {
    let schema = json!({
        "name": "Hóa đơn chi tiết", "code": "HDCT",
        "sheet": { "kind": "FIRST" },
        "layout": { "kind": "HEADER", "header_row": null },
        "columns": [
            { "key": "invoice", "label": "Mã hóa đơn", "type": "CODE", "required": true },
            { "key": "item", "label": "Tên hàng", "type": "TEXT" }
        ]
    });
    invoke(
        webview,
        "save_source_schema",
        json!({ "key": "hdct", "definition": schema, "reason": null }),
    )
    .unwrap();
    let criteria = json!({
        "name": "Có áo",
        "criteria": [{ "id": "c1", "column": "item", "test": { "op": "CONTAINS_KEYWORD", "keywords": ["áo"] } }],
        "combination": { "kind": "EXPRESSION", "expr": { "op": "CRITERION", "id": "c1" } },
        "severity": { "FULL_MATCH": "WARNING" },
        "message": "Cần xác minh với chứng từ nguồn"
    });
    invoke(
        webview,
        "save_criteria_set",
        json!({ "key": "ao", "definition": criteria, "reason": null }),
    )
    .unwrap();
    let workflow = json!({
        "schema_version": 1,
        "name": "Kiểm tra tệp",
        "nodes": [
            { "id": "start", "type": "trigger.manual", "params": {}, "position": { "x": 0, "y": 0 } },
            { "id": "lines", "type": "source.excel", "params": { "schema": "hdct", "schema_version": 1 }, "position": { "x": 200, "y": 0 } },
            { "id": "check", "type": "check.criteria", "params": { "criteria": "ao", "criteria_version": 1 }, "position": { "x": 400, "y": 0 } },
            { "id": "save", "type": "output.store_run", "params": {}, "position": { "x": 600, "y": 0 } }
        ],
        "edges": [
            { "from": { "node": "start", "port": "start" }, "to": { "node": "lines", "port": "start" } },
            { "from": { "node": "lines", "port": "table" }, "to": { "node": "check", "port": "table" } },
            { "from": { "node": "check", "port": "findings" }, "to": { "node": "save", "port": "findings" } }
        ]
    });
    invoke(
        webview,
        "create_workflow",
        json!({ "name": "Kiểm tra tệp", "definition": workflow }),
    )
    .unwrap()
    .as_str()
    .unwrap()
    .to_string()
}

// WF-096: a fresh ledger has no workflow; creating one stores exactly one
// workflow with its v1.
#[test]
fn the_app_starts_offline_with_no_workflow_until_one_is_created_through_ipc() {
    let data_dir = tempfile::tempdir().unwrap();
    let (_app, webview) = app(data_dir.path());

    // Startup: an empty, migrated ledger and no built-in workflow.
    let status = invoke(&webview, "app_status", json!({})).unwrap();
    assert!(
        status["databasePath"]
            .as_str()
            .unwrap()
            .ends_with("audit.sqlite")
    );
    assert_eq!(
        status.as_object().unwrap().len(),
        1,
        "only the path (CR-011)"
    );
    let workflows = invoke(&webview, "list_workflows", json!({})).unwrap();
    assert_eq!(workflows, json!([]));

    let definition = json!({
        "schema_version": 1,
        "name": "x",
        "nodes": [{ "id": "start", "type": "trigger.manual" }],
        "edges": []
    });
    let key = invoke(
        &webview,
        "create_workflow",
        json!({ "name": "Đối soát ngày", "definition": definition }),
    )
    .unwrap();
    let workflows = invoke(&webview, "list_workflows", json!({})).unwrap();
    assert_eq!(workflows.as_array().map(Vec::len), Some(1), "{workflows}");
    assert_eq!(workflows[0]["key"], key);
    assert_eq!(workflows[0]["name"], "Đối soát ngày");
    let versions = invoke(&webview, "list_workflow_versions", json!({ "key": key })).unwrap();
    assert_eq!(versions.as_array().map(Vec::len), Some(1), "{versions}");
    assert_eq!(versions[0]["version"], 1);
}

#[test]
fn reopening_the_ledger_keeps_created_workflows() {
    let data_dir = tempfile::tempdir().unwrap();
    let key = {
        let (_app, webview) = app(data_dir.path());
        create_file_check_workflow(&webview)
    };

    // A second start on the same app-data directory sees the same ledger.
    let (_app, webview) = app(data_dir.path());
    let workflows = invoke(&webview, "list_workflows", json!({})).unwrap();
    assert_eq!(workflows.as_array().map(Vec::len), Some(1), "{workflows}");
    assert_eq!(workflows[0]["key"], key.as_str());
}

// WF-086: clone, rename, archive and restore through IPC.
#[test]
fn a_workflow_is_cloned_renamed_archived_and_restored_through_ipc() {
    let data_dir = tempfile::tempdir().unwrap();
    let (_app, webview) = app(data_dir.path());
    let key = create_file_check_workflow(&webview);

    let copy = invoke(
        &webview,
        "create_workflow",
        json!({
            "name": "Bản sao",
            "definition": { "schema_version": 1, "name": "x", "nodes": [
                { "id": "start", "type": "trigger.manual" }], "edges": [] },
            "sourceKey": key,
            "sourceVersion": 1
        }),
    )
    .unwrap();
    invoke(
        &webview,
        "rename_workflow",
        json!({ "key": copy, "name": "Đổi tên" }),
    )
    .unwrap();
    let taken = invoke(
        &webview,
        "rename_workflow",
        json!({ "key": copy, "name": "kiểm tra tệp" }),
    )
    .unwrap_err();
    assert_eq!(taken["code"], "WORKFLOW_NAME_TAKEN", "{taken}");
    invoke(&webview, "archive_workflow", json!({ "key": copy })).unwrap();

    let workflows = invoke(&webview, "list_workflows", json!({})).unwrap();
    let listed = workflows
        .as_array()
        .unwrap()
        .iter()
        .find(|w| w["key"] == copy)
        .unwrap();
    assert_eq!(
        (listed["name"].as_str(), listed["archived"].as_bool()),
        (Some("Đổi tên"), Some(true))
    );

    invoke(&webview, "restore_workflow", json!({ "key": copy })).unwrap();
    let again = invoke(&webview, "restore_workflow", json!({ "key": copy })).unwrap_err();
    assert_eq!(again["code"], "WORKFLOW_NOT_ARCHIVED", "{again}");
}

#[test]
fn the_operator_catalog_is_listed() {
    // WF-113: the UI reads the operators from the enums.
    let data_dir = tempfile::tempdir().unwrap();
    let (_app, webview) = app(data_dir.path());
    let listed = invoke(&webview, "list_operators", json!({})).unwrap();
    let codes: Vec<&str> = listed
        .as_array()
        .unwrap()
        .iter()
        .filter_map(|op| op["code"].as_str())
        .collect();
    for code in ["GTE", "DIV", "STARTS_WITH", "MATCHES", "IS_EMPTY"] {
        assert!(codes.contains(&code), "{listed}");
    }
}

#[test]
fn an_unknown_command_is_rejected() {
    let data_dir = tempfile::tempdir().unwrap();
    let (_app, webview) = app(data_dir.path());
    assert!(invoke(&webview, "delete_everything", json!({})).is_err());
}

#[test]
fn a_remote_origin_cannot_call_the_commands() {
    // Capabilities only grant the bundled UI; a page from the Internet must
    // not reach the ledger even if it were loaded into the window.
    let data_dir = tempfile::tempdir().unwrap();
    let (_app, webview) = app(data_dir.path());
    for cmd in [
        "app_status",
        "list_workflows",
        "run_workflow_from_editor",
        "run_workflow_draft",
    ] {
        let result = invoke_from(&webview, "https://example.com", cmd, json!({ "path": "x" }));
        assert!(result.is_err(), "{cmd} must be refused for a remote origin");
    }
}

// WF-021, WF-030/031: a user workflow's run is logged, read and re-run.
#[test]
fn a_user_workflow_run_is_logged_read_and_rerun_through_ipc() {
    let dir = tempfile::tempdir().unwrap();
    let (_app, webview) = app(dir.path());
    let (left_path, _) = reconcile_workbooks(dir.path());
    let key = create_file_check_workflow(&webview);

    let run = invoke(
        &webview,
        "run_workflow_from_editor",
        json!({ "key": key, "version": 1, "date": "2026-12-03", "files": { "lines": [left_path] }, "options": { "store": true } }),
    )
    .unwrap();
    assert_eq!(run["status"], "COMPLETED", "{run}");
    assert!(run["workflowRunId"].is_string(), "{run}");

    // WF-021: re-running the logged run gives the same findings.
    let again = invoke(
        &webview,
        "rerun_workflow_run",
        json!({ "workflowRunId": run["workflowRunId"] }),
    )
    .unwrap();
    assert_eq!(again["workflowVersion"], 1);
    assert_eq!(
        again["findings"].as_array().unwrap().len(),
        run["findings"].as_array().unwrap().len()
    );
    assert_ne!(again["workflowRunId"], run["workflowRunId"]);
    let error = invoke(
        &webview,
        "rerun_workflow_run",
        json!({ "workflowRunId": "nope" }),
    )
    .unwrap_err();
    assert_eq!(error["code"], "WORKFLOW_RUN_NOT_FOUND");

    // WF-030/031: the diagram, the run log and one run.
    let graph = invoke(
        &webview,
        "get_workflow_graph",
        json!({ "key": key, "version": 1 }),
    )
    .unwrap();
    let check = graph["nodes"]
        .as_array()
        .unwrap()
        .iter()
        .find(|n| n["id"] == "check")
        .unwrap();
    assert_eq!(check["kind"], "check.criteria");
    assert!(graph["edges"][0]["dataLabel"].is_string());
    let error = invoke(
        &webview,
        "get_workflow_graph",
        json!({ "key": key, "version": 99 }),
    )
    .unwrap_err();
    assert_eq!(error["code"], "WORKFLOW_VERSION_NOT_FOUND");

    let runs = invoke(&webview, "list_workflow_runs", json!({ "key": key })).unwrap();
    assert_eq!(runs[0]["id"], again["workflowRunId"]);
    assert_eq!(runs[0]["rerunOf"], run["workflowRunId"]);
    assert_eq!(runs[0]["rerunnable"], true);
    let stats = invoke(&webview, "get_workflow_stats", json!({ "key": key })).unwrap();
    assert_eq!(stats["total"], runs.as_array().unwrap().len());
    assert_eq!(stats["lastRun"]["id"], again["workflowRunId"]);
    assert!(
        stats["createdBy"].is_string(),
        "LIC-023: creator from the creation event"
    );
    let detail = invoke(
        &webview,
        "get_workflow_run",
        json!({ "workflowRunId": run["workflowRunId"] }),
    )
    .unwrap();
    assert_eq!(detail["run"]["status"], "COMPLETED");
    // CR-041: the run brings its own copy of the configurations it read.
    assert_eq!(detail["snapshotExact"], true);
    assert_eq!(
        detail["definitions"]["criteria"][0]["key"], "ao",
        "{detail}"
    );
    let step = detail["nodes"]
        .as_array()
        .unwrap()
        .iter()
        .find(|n| n["nodeId"] == "check")
        .unwrap_or_else(|| panic!("{detail}"));
    assert_eq!(step["status"], "SUCCEEDED", "{detail}");
    assert_eq!(step["ruleCodes"], json!(["ao"]));
    let error = invoke(
        &webview,
        "get_workflow_run",
        json!({ "workflowRunId": "nope" }),
    )
    .unwrap_err();
    assert_eq!(error["code"], "WORKFLOW_RUN_NOT_FOUND");
}

// WF-098: chạy → xem → xác minh.
#[test]
fn a_user_workflow_run_is_loaded_and_its_finding_verified_through_ipc() {
    let dir = tempfile::tempdir().unwrap();
    let (_app, webview) = app(dir.path());
    let (left_path, _) = reconcile_workbooks(dir.path());
    let key = create_file_check_workflow(&webview);

    let run = invoke(
        &webview,
        "run_workflow_from_editor",
        json!({ "key": key, "version": 1, "date": "2026-12-03", "files": { "lines": [left_path] }, "options": { "store": true } }),
    )
    .unwrap();
    let audit_run_id = run["auditRunId"]
        .as_str()
        .unwrap_or_else(|| panic!("{run}"));

    // APP-014: the stored run is reopened without running the rules again.
    let loaded = invoke(&webview, "load_audit_run", json!({ "runId": audit_run_id })).unwrap();
    assert_eq!(loaded["businessDate"], "2026-12-03");
    assert_eq!(
        loaded["findings"].as_array().map(Vec::len),
        Some(1),
        "{loaded}"
    );
    let finding = loaded["findings"][0].clone();
    assert_eq!(finding["status"], "OPEN");
    assert_eq!(finding["origin"], "USER_DEFINED");
    let finding_id = finding["id"].as_str().unwrap().to_string();

    // APP-010: the detail with its run.
    let detail = invoke(
        &webview,
        "get_finding_detail",
        json!({ "findingId": finding_id }),
    )
    .unwrap();
    assert_eq!(detail["run"]["id"], audit_run_id, "{detail}");

    // APP-011/012: closing needs a note; the history is kept.
    let error = invoke(
        &webview,
        "set_finding_status",
        json!({ "findingId": finding_id, "status": "RESOLVED", "note": "" }),
    )
    .unwrap_err();
    assert_eq!(error["code"], "REVIEW_NOTE_REQUIRED", "{error}");
    let error = invoke(
        &webview,
        "set_finding_status",
        json!({ "findingId": finding_id, "status": "DONE", "note": "x" }),
    )
    .unwrap_err();
    assert_eq!(error["code"], "INVALID_INPUT", "{error}");
    let updated = invoke(
        &webview,
        "set_finding_status",
        json!({ "findingId": finding_id, "status": "RESOLVED", "note": "Đã đối chiếu chứng từ" }),
    )
    .unwrap();
    assert_eq!(updated["status"], "RESOLVED");
    let detail = invoke(
        &webview,
        "get_finding_detail",
        json!({ "findingId": finding_id }),
    )
    .unwrap();
    assert_eq!(detail["events"][0]["toStatus"], "RESOLVED");
    assert_eq!(detail["events"][0]["note"], "Đã đối chiếu chứng từ");

    // Reopened with the new status.
    let reopened = invoke(&webview, "load_audit_run", json!({ "runId": audit_run_id })).unwrap();
    assert_eq!(reopened["findings"][0]["status"], "RESOLVED");
}

fn definition_of(graph: &Value) -> Value {
    let nodes: Vec<Value> = graph["nodes"]
        .as_array()
        .unwrap()
        .iter()
        .map(|n| {
            json!({
                "id": n["id"],
                "type": n["kind"],
                "params": n["params"],
                "position": { "x": n["x"], "y": n["y"] },
            })
        })
        .collect();
    let edges: Vec<Value> = graph["edges"]
        .as_array()
        .unwrap()
        .iter()
        .map(|e| {
            json!({
                "from": { "node": e["fromNode"], "port": e["fromPort"] },
                "to": { "node": e["toNode"], "port": e["toPort"] },
            })
        })
        .collect();
    let mut definition =
        json!({ "schema_version": 1, "name": graph["name"], "nodes": nodes, "edges": edges });
    if graph["description"].is_string() {
        definition["description"] = graph["description"].clone();
    }
    definition
}

#[test]
fn a_new_workflow_is_created_and_listed_through_ipc() {
    let dir = tempfile::tempdir().unwrap();
    let (_app, webview) = app(dir.path());
    let definition = json!({
        "schema_version": 1,
        "name": "x",
        "nodes": [{ "id": "start", "type": "trigger.manual" }],
        "edges": []
    });

    let key = invoke(
        &webview,
        "create_workflow",
        json!({ "name": "Đối soát trả hàng", "definition": definition }),
    )
    .unwrap();
    let key = key.as_str().unwrap().to_string();
    let listed = invoke(&webview, "list_workflows", json!({})).unwrap();
    assert!(
        listed
            .as_array()
            .unwrap()
            .iter()
            .any(|w| w["key"] == key.as_str() && w["name"] == "Đối soát trả hàng"),
        "{listed}"
    );
    let graph = invoke(
        &webview,
        "get_workflow_graph",
        json!({ "key": key, "version": 1 }),
    )
    .unwrap();
    assert_eq!(graph["version"]["status"], "DRAFT", "{graph}");

    let taken = invoke(
        &webview,
        "create_workflow",
        json!({ "name": "đối soát trả hàng", "definition": definition }),
    )
    .unwrap_err();
    assert!(taken.to_string().contains("WORKFLOW_NAME_TAKEN"), "{taken}");
}

#[test]
fn a_workflow_is_edited_and_saved_as_draft_through_ipc() {
    let dir = tempfile::tempdir().unwrap();
    let (_app, webview) = app(dir.path());
    let key = create_file_check_workflow(&webview);

    // WF-040: the editor reads the closed catalog with typed ports.
    let catalog = invoke(&webview, "get_workflow_catalog", json!({})).unwrap();
    let reconcile = catalog["nodes"]
        .as_array()
        .unwrap()
        .iter()
        .find(|n| n["kind"] == "reconcile.tables")
        .unwrap_or_else(|| panic!("{catalog}"));
    assert!(reconcile["inputs"].as_array().is_some_and(|p| p.len() == 2));
    assert!(
        catalog["dataTypes"]
            .as_array()
            .is_some_and(|t| !t.is_empty())
    );
    assert_eq!(catalog["sourceCodes"]["INVOICE_DETAIL"], "HDCT");

    let graph = invoke(
        &webview,
        "get_workflow_graph",
        json!({ "key": key, "version": 1 }),
    )
    .unwrap();
    let mut definition = definition_of(&graph);
    let problems = invoke(
        &webview,
        "check_workflow",
        json!({ "definition": definition }),
    )
    .unwrap();
    assert_eq!(problems, json!([]));

    // A moved step and a new name.
    definition["name"] = json!("Kiểm tra tệp (sửa)");
    definition["nodes"][0]["position"] = json!({ "x": 40, "y": 40 });
    // CR-007: "Lưu nháp" keeps a draft of v1 without making a version.
    invoke(
        &webview,
        "save_version_draft",
        json!({ "key": key, "version": 1, "definition": definition }),
    )
    .unwrap();
    let draft = invoke(
        &webview,
        "get_version_draft",
        json!({ "key": key, "version": 1 }),
    )
    .unwrap();
    assert_eq!(draft["baseVersion"], 1);
    assert_eq!(draft["definition"], definition);
    let versions = invoke(&webview, "list_workflow_versions", json!({ "key": key })).unwrap();
    assert_eq!(versions.as_array().map(Vec::len), Some(1), "{versions}");
    invoke(
        &webview,
        "overwrite_workflow_version",
        json!({ "key": key, "version": 1, "definition": definition }),
    )
    .unwrap();
    let draft = invoke(
        &webview,
        "get_version_draft",
        json!({ "key": key, "version": 1 }),
    )
    .unwrap();
    assert!(draft.is_null(), "saving removes the draft: {draft}");
    let versions = invoke(&webview, "list_workflow_versions", json!({ "key": key })).unwrap();
    // CR-041: "Lưu" never makes a version.
    assert_eq!(versions.as_array().map(Vec::len), Some(1), "{versions}");

    // A kind outside the CR-005 catalog: refused with a located problem.
    let mut broken = definition.clone();
    broken["nodes"][0]["type"] = json!("trigger.folder");
    let problems = invoke(&webview, "check_workflow", json!({ "definition": broken })).unwrap();
    assert!(
        problems
            .as_array()
            .unwrap()
            .iter()
            .any(|p| p["code"] == "NODE_TYPE_UNKNOWN" && p["node"].is_string()),
        "{problems}"
    );
    let error = invoke(
        &webview,
        "overwrite_workflow_version",
        json!({ "key": key, "version": 1, "definition": broken }),
    )
    .unwrap_err();
    assert_eq!(error["code"], "WORKFLOW_INVALID");
}

#[test]
fn workbook_columns_are_listed_with_suggested_types_through_ipc() {
    let dir = tempfile::tempdir().unwrap();
    let (_app, webview) = app(dir.path());
    let files = tempfile::tempdir().expect("files dir");
    let path = invoice_workbook(files.path(), "HOA DON NGAY 3.12.26.xlsx");

    let found = invoke(
        &webview,
        "inspect_workbook_columns",
        json!({ "path": path }),
    )
    .unwrap();
    assert_eq!(found["headerRow"], 1, "{found}");
    assert_eq!(found["firstDataRow"], 2);
    assert_eq!(found["columns"][0]["label"], "Mã hóa đơn");
    assert_eq!(found["columns"][0]["suggestedType"], "CODE");
    // A header sheet shows labels, never data values.
    assert!(!found.to_string().contains("HD1"), "{found}");

    let missing = invoke(
        &webview,
        "inspect_workbook_columns",
        json!({ "path": files.path().join("none.xlsx") }),
    )
    .unwrap_err();
    assert!(
        missing.to_string().contains("Không đọc được tệp"),
        "{missing}"
    );
}

#[test]
fn an_excel_file_schema_is_saved_over_its_version_through_ipc() {
    let dir = tempfile::tempdir().unwrap();
    let (_app, webview) = app(dir.path());

    // WF-073: the catalog offers the "Tệp Excel" node.
    let catalog = invoke(&webview, "get_workflow_catalog", json!({})).unwrap();
    let excel = catalog["nodes"]
        .as_array()
        .unwrap()
        .iter()
        .find(|n| n["kind"] == "source.excel")
        .unwrap_or_else(|| panic!("{catalog}"));
    assert_eq!(excel["status"], "AVAILABLE");
    assert_eq!(excel["outputs"][0]["data"]["type"], "SOURCE_TABLE");

    let schema = |name: &str| {
        json!({
            "name": name,
            "code": "HDCT",
            "sheet": { "kind": "FIRST" },
            "layout": { "kind": "HEADER", "header_row": null },
            "columns": [
                { "key": "invoice", "label": "Mã hóa đơn", "type": "CODE", "required": true }
            ]
        })
    };
    let first = invoke(
        &webview,
        "save_source_schema",
        json!({ "key": "hdct", "definition": schema("Hóa đơn chi tiết"), "reason": null }),
    )
    .unwrap();
    assert_eq!(
        (first["version"].as_i64(), first["status"].as_str()),
        (Some(1), Some("DRAFT"))
    );
    // Saving the same content again keeps version 1.
    let again = invoke(
        &webview,
        "save_source_schema",
        json!({ "key": "hdct", "definition": schema("Hóa đơn chi tiết"), "reason": null }),
    )
    .unwrap();
    assert_eq!(again["version"], 1);
    let second = invoke(
        &webview,
        "save_source_schema",
        json!({ "key": "hdct", "definition": schema("Hóa đơn chi tiết (sửa)"), "reason": "Đổi tên" }),
    )
    .unwrap();
    // CR-023 §3.5: "Lưu" overwrites; no new version.
    assert_eq!(second["version"], 1);

    let list = invoke(&webview, "list_source_schemas", json!({})).unwrap();
    assert_eq!(list.as_array().map(Vec::len), Some(1));
    assert_eq!(list[0]["version"], 1);
    assert_eq!(list[0]["definition"]["name"], "Hóa đơn chi tiết (sửa)");
    assert_eq!(list[0]["columns"][0]["key"], "invoice");

    let mut broken = schema("Sai");
    broken["code"] = json!("hd ct");
    let error = invoke(
        &webview,
        "save_source_schema",
        json!({ "key": "hdct", "definition": broken, "reason": null }),
    )
    .unwrap_err();
    assert_eq!(error["code"], "DEFINITION_INVALID");
}

/// Two synthetic files for WF-077: invoice lines (header layout, the invoice
/// total repeated on every line) and a report read by letter, where one
/// invoice appears under two payment methods.
fn reconcile_workbooks(dir: &Path) -> (String, String) {
    use rust_xlsxwriter::Workbook;

    let mut lines = Workbook::new();
    let sheet = lines.add_worksheet();
    for (col, label) in ["Mã hóa đơn", "Tên hàng", "Tổng tiền hàng"]
        .iter()
        .enumerate()
    {
        sheet
            .write_string(0, u16::try_from(col).unwrap(), *label)
            .unwrap();
    }
    let rows = [
        ("HD1", "Áo", 500_000.0),
        ("HD1", "Quần", 500_000.0),
        ("HD2", "Mũ", 300_000.0),
        ("HD3", "Giày", 150_000.0),
    ];
    for (index, (code, item, total)) in rows.iter().enumerate() {
        let row = u32::try_from(index + 1).unwrap();
        sheet.write_string(row, 0, *code).unwrap();
        sheet.write_string(row, 1, *item).unwrap();
        sheet.write_number(row, 2, *total).unwrap();
    }
    let left = dir.join("hdct.xlsx");
    lines.save(&left).unwrap();

    let mut report = Workbook::new();
    let sheet = report.add_worksheet();
    sheet.write_string(0, 0, "Báo cáo").unwrap();
    let rows = [
        ("HD1", 300_000.0),
        ("HD1", 200_000.0),
        ("HD2", 280_000.0),
        ("CHHD9", 100_000.0),
    ];
    for (index, (code, amount)) in rows.iter().enumerate() {
        let row = u32::try_from(index + 2).unwrap();
        sheet.write_string(row, 1, *code).unwrap();
        sheet.write_number(row, 2, *amount).unwrap();
    }
    let right = dir.join("bc.xlsx");
    report.save(&right).unwrap();
    (
        left.to_string_lossy().into_owned(),
        right.to_string_lossy().into_owned(),
    )
}

#[test]
fn a_reconcile_set_previews_the_cr002_table_through_ipc() {
    let dir = tempfile::tempdir().unwrap();
    let (_app, webview) = app(dir.path());
    let (left_path, right_path) = reconcile_workbooks(dir.path());

    // WF-077: the catalog offers the "Đối soát" node with two table inputs.
    let catalog = invoke(&webview, "get_workflow_catalog", json!({})).unwrap();
    let node = catalog["nodes"]
        .as_array()
        .unwrap()
        .iter()
        .find(|n| n["kind"] == "reconcile.tables")
        .unwrap_or_else(|| panic!("{catalog}"));
    assert_eq!(node["inputs"][0]["data"]["type"], "SOURCE_TABLE");
    assert_eq!(node["inputs"][1]["data"]["type"], "SOURCE_TABLE");
    assert_eq!(node["outputs"][0]["data"]["type"], "RECONCILE_TABLE");

    let left_schema = json!({
        "name": "Hóa đơn chi tiết", "code": "HDCT",
        "sheet": { "kind": "FIRST" },
        "layout": { "kind": "HEADER", "header_row": null },
        "columns": [
            { "key": "invoice", "label": "Mã hóa đơn", "type": "CODE", "required": true },
            { "key": "total", "label": "Tổng tiền hàng", "type": "MONEY" }
        ]
    });
    let right_schema = json!({
        "name": "Báo cáo", "code": "BC",
        "sheet": { "kind": "FIRST" },
        "layout": { "kind": "POSITION", "first_data_row": 3 },
        "columns": [
            { "key": "code", "letter": "B", "type": "CODE", "required": true },
            { "key": "amount", "letter": "C", "type": "MONEY" }
        ]
    });
    // CR-027: Tổng tiền hàng repeats on every line of an invoice; a "Gom
    // nhóm" step by invoice takes it once before the comparison.
    let left_group = json!({ "group_by": ["invoice"], "once": ["total"] });
    let set = json!({
        "name": "HDCT ↔ BC",
        "keys": [{ "left": "invoice", "right": "code", "trim": true, "ignore_case": false }],
        "left_aggregation": "SUM_BY_KEY",
        "right_aggregation": "SUM_BY_KEY",
        "comparisons": [{ "id": "total", "left": [{ "column": "total" }], "right": [{ "column": "amount" }] }]
    });
    let saved = invoke(
        &webview,
        "save_reconcile_set",
        json!({ "key": "hdct_bc", "definition": set, "reason": null }),
    )
    .unwrap();
    assert_eq!(saved["version"], 1);
    let listed = invoke(&webview, "list_reconcile_sets", json!({})).unwrap();
    assert_eq!(listed[0]["key"], "hdct_bc");

    let preview = invoke(
        &webview,
        "preview_reconcile",
        json!({
            "left": { "path": left_path, "schema": left_schema, "group": left_group },
            "right": { "path": right_path, "schema": right_schema },
            "definition": set
        }),
    )
    .unwrap();
    assert_eq!(preview["left"]["records"], 4);
    assert_eq!(preview["right"]["records"], 4);
    // One file alone (WF-087: the Excel file modal checks a chosen file).
    let side = invoke(
        &webview,
        "preview_source_table",
        json!({ "source": { "path": left_path, "schema": left_schema } }),
    )
    .unwrap();
    assert_eq!(side["records"], 4);
    assert_eq!(side["issues"], json!([]));
    let rows: Vec<(String, String, String)> = preview["table"]["rows"]
        .as_array()
        .unwrap()
        .iter()
        .map(|row| {
            (
                row["key"][0].as_str().unwrap().to_string(),
                row["presence"].as_str().unwrap().to_string(),
                row["outcome"].as_str().unwrap().to_string(),
            )
        })
        .collect();
    let expected = [
        ("HD1", "BOTH", "FULL_MATCH"),
        ("HD2", "BOTH", "NO_MATCH"),
        ("HD3", "LEFT_ONLY", "INSUFFICIENT_DATA"),
        ("CHHD9", "RIGHT_ONLY", "INSUFFICIENT_DATA"),
    ]
    .map(|(a, b, c)| (a.to_string(), b.to_string(), c.to_string()));
    assert_eq!(rows, expected);
    // HD2: 300 000 − 280 000.
    assert_eq!(
        preview["table"]["rows"][1]["comparisons"][0]["difference"],
        json!({ "kind": "MONEY", "value": 20000 })
    );

    // A column the schema does not have is refused before reading.
    let mut wrong = set.clone();
    wrong["keys"][0]["right"] = json!("missing");
    let error = invoke(
        &webview,
        "preview_reconcile",
        json!({
            "left": { "path": left_path, "schema": left_schema, "group": left_group },
            "right": { "path": right_path, "schema": right_schema },
            "definition": wrong
        }),
    )
    .unwrap_err();
    assert_eq!(error["code"], "DEFINITION_INVALID");
}

#[test]
fn a_criteria_set_previews_on_a_file_and_on_a_reconciliation_table_through_ipc() {
    let dir = tempfile::tempdir().unwrap();
    let (_app, webview) = app(dir.path());
    let (left_path, right_path) = reconcile_workbooks(dir.path());

    let catalog = invoke(&webview, "get_workflow_catalog", json!({})).unwrap();
    let node = catalog["nodes"]
        .as_array()
        .unwrap()
        .iter()
        .find(|n| n["kind"] == "check.criteria")
        .unwrap_or_else(|| panic!("{catalog}"));
    assert_eq!(node["inputs"][0]["data"]["type"], "SOURCE_TABLE");
    assert_eq!(node["inputs"][1]["data"]["type"], "RECONCILE_TABLE");

    let lines_schema = json!({
        "name": "Hóa đơn chi tiết", "code": "HDCT",
        "sheet": { "kind": "FIRST" },
        "layout": { "kind": "HEADER", "header_row": null },
        "columns": [
            { "key": "invoice", "label": "Mã hóa đơn", "type": "CODE", "required": true },
            { "key": "item", "label": "Tên hàng", "type": "TEXT" },
            { "key": "total", "label": "Tổng tiền hàng", "type": "MONEY" }
        ]
    });
    let report_schema = json!({
        "name": "Báo cáo", "code": "BC",
        "sheet": { "kind": "FIRST" },
        "layout": { "kind": "POSITION", "first_data_row": 3 },
        "columns": [
            { "key": "code", "letter": "B", "type": "CODE", "required": true },
            { "key": "amount", "letter": "C", "type": "MONEY" }
        ]
    });
    // CR-027: the invoice total is taken once per invoice by a "Gom nhóm" step.
    let lines_group = json!({ "group_by": ["invoice"], "once": ["total"] });
    let reconcile_set = json!({
        "name": "HDCT ↔ BC",
        "keys": [{ "left": "invoice", "right": "code", "trim": true, "ignore_case": false }],
        "left_aggregation": "SUM_BY_KEY",
        "right_aggregation": "SUM_BY_KEY",
        "comparisons": [{ "id": "total", "left": [{ "column": "total" }], "right": [{ "column": "amount" }] }]
    });
    let check = |criteria: Value, expr: Value| {
        json!({
            "name": "Kiểm tra",
            "criteria": criteria,
            "combination": { "kind": "EXPRESSION", "expr": expr },
            "severity": { "FULL_MATCH": "ERROR", "INSUFFICIENT_DATA": "INFO" },
            "message": "Chênh lệch cần kiểm tra"
        })
    };

    // A row check on the file: the keyword as a whole word.
    let keyword = check(
        json!([{ "id": "c1", "column": "item", "test": { "op": "CONTAINS_KEYWORD", "keywords": ["áo"] } }]),
        json!({ "op": "CRITERION", "id": "c1" }),
    );
    let saved = invoke(
        &webview,
        "save_criteria_set",
        json!({ "key": "ao", "definition": keyword, "reason": null }),
    )
    .unwrap();
    assert_eq!(saved["version"], 1);
    let on_file = invoke(
        &webview,
        "preview_criteria",
        json!({
            "input": { "kind": "FILE", "source": { "path": left_path, "schema": lines_schema } },
            "definition": keyword
        }),
    )
    .unwrap();
    let rows: Vec<(String, String)> = on_file["results"]
        .as_array()
        .unwrap()
        .iter()
        .map(|r| {
            (
                r["label"].as_str().unwrap().to_string(),
                r["outcome"].as_str().unwrap().to_string(),
            )
        })
        .collect();
    assert_eq!(
        rows,
        [
            ("HD1 · Dòng 2", "FULL_MATCH"),
            ("HD1 · Dòng 3", "NO_MATCH"),
            ("HD2 · Dòng 4", "NO_MATCH"),
            ("HD3 · Dòng 5", "NO_MATCH"),
        ]
        .map(|(a, b)| (a.to_string(), b.to_string()))
    );

    // Q-3: the reconciliation table's columns, then a check on them.
    let columns = invoke(
        &webview,
        "reconcile_table_columns",
        json!({ "definition": reconcile_set, "leftColumns": lines_schema["columns"] }),
    )
    .unwrap();
    let keys: Vec<&str> = columns
        .as_array()
        .unwrap()
        .iter()
        .map(|c| c["key"].as_str().unwrap())
        .collect();
    assert_eq!(
        keys,
        [
            "key",
            "presence",
            "outcome",
            "total_left",
            "total_right",
            "total_diff",
            "total_result"
        ]
    );
    let large = check(
        json!([{ "id": "c1", "column": "total_diff", "test": { "op": "GT", "value": "10000" } }]),
        json!({ "op": "CRITERION", "id": "c1" }),
    );
    let on_table = invoke(
        &webview,
        "preview_criteria",
        json!({
            "input": {
                "kind": "RECONCILE",
                "left": { "path": left_path, "schema": lines_schema, "group": lines_group },
                "right": { "path": right_path, "schema": report_schema },
                "set": reconcile_set
            },
            "definition": large
        }),
    )
    .unwrap();
    let rows: Vec<(String, String, Option<String>)> = on_table["results"]
        .as_array()
        .unwrap()
        .iter()
        .map(|r| {
            (
                r["label"].as_str().unwrap().to_string(),
                r["outcome"].as_str().unwrap().to_string(),
                r["severity"].as_str().map(str::to_string),
            )
        })
        .collect();
    assert_eq!(
        rows,
        vec![
            ("HD1".into(), "NO_MATCH".into(), None),
            ("HD2".into(), "FULL_MATCH".into(), Some("ERROR".into())),
            (
                "HD3".into(),
                "INSUFFICIENT_DATA".into(),
                Some("INFO".into())
            ),
            (
                "CHHD9".into(),
                "INSUFFICIENT_DATA".into(),
                Some("INFO".into())
            ),
        ]
    );
    assert_eq!(on_table["sides"].as_array().map(Vec::len), Some(2));
    // WF-093: each record points at the source rows of its key on both sides.
    assert_eq!(
        on_table["results"][0]["sources"][0]["fileName"],
        "hdct.xlsx"
    );
    assert_eq!(on_table["results"][0]["sources"][0]["rows"], json!([2, 3]));
    assert_eq!(on_table["results"][0]["sources"][1]["fileName"], "bc.xlsx");
    assert_eq!(on_table["results"][0]["sources"][1]["rows"], json!([3, 4]));
    assert_eq!(on_file["results"][1]["sources"][0]["rows"], json!([3]));
}

#[test]
fn a_workflow_with_excel_steps_runs_and_is_stored_from_a_draft_through_ipc() {
    let dir = tempfile::tempdir().unwrap();
    let (_app, webview) = app(dir.path());
    let (left_path, _) = reconcile_workbooks(dir.path());

    let key = create_file_check_workflow(&webview);
    let version = 1;

    let run = invoke(
        &webview,
        "run_workflow_from_editor",
        json!({
            "key": key, "version": version, "date": "2026-12-03",
            "files": { "lines": [left_path] }, "options": { "store": true }
        }),
    )
    .unwrap();
    // CR-005: a draft runs and is stored.
    assert_eq!(run["trial"], false, "{run}");
    assert_eq!(run["status"], "COMPLETED", "{run}");
    assert!(run["auditRunId"].is_string(), "{run}");
    let findings = run["findings"].as_array().unwrap();
    assert_eq!(findings.len(), 1, "{run}");
    assert_eq!(findings[0]["origin"], "USER_DEFINED");
    assert_eq!(findings[0]["severity"], "WARNING");
    assert_eq!(findings[0]["record"], "HD1 · Dòng 2");
    assert_eq!(findings[0]["rowsText"], "2");
    assert_eq!(findings[0]["sources"][0]["fileName"], "hdct.xlsx");
    assert_eq!(findings[0]["sources"][0]["rows"], json!([2]));

    let bad_date = invoke(
        &webview,
        "run_workflow_from_editor",
        json!({ "key": key, "version": version, "date": "3/12", "files": {} }),
    )
    .unwrap_err();
    assert_eq!(bad_date["code"], "INVALID_INPUT", "{bad_date}");
}

/// Saves every definition and the workflow of a seed file through IPC;
/// returns the new workflow's key.
// WF-097: the run dialog shows a picked file as the step will read it.
#[test]
fn a_picked_file_reads_one_page_of_rows_through_its_schema() {
    let dir = tempfile::tempdir().unwrap();
    let (_app, webview) = app(dir.path());
    let (left_path, _) = reconcile_workbooks(dir.path());
    let schema = json!({
        "name": "Hóa đơn chi tiết", "code": "HDCT",
        "sheet": { "kind": "FIRST" },
        "layout": { "kind": "HEADER", "header_row": null },
        "columns": [
            { "key": "invoice", "label": "Mã hóa đơn", "type": "CODE", "required": true },
            { "key": "total", "label": "Tổng tiền hàng", "type": "MONEY" }
        ]
    });
    invoke(
        &webview,
        "save_source_schema",
        json!({ "key": "hdct", "definition": schema, "reason": null }),
    )
    .unwrap();

    let page = invoke(
        &webview,
        "read_source_rows",
        json!({ "path": left_path, "schema": "hdct", "schemaVersion": 1, "offset": 1, "limit": 2 }),
    )
    .unwrap();
    assert_eq!(page["fileName"], "hdct.xlsx");
    assert_eq!(page["schemaVersion"], 1);
    assert_eq!(page["total"], 4);
    assert_eq!(page["columns"].as_array().unwrap().len(), 2);
    let rows = page["rows"].as_array().unwrap();
    assert_eq!(rows.len(), 2);
    assert_eq!(rows[0]["row"], 3);
    assert_eq!(rows[0]["cells"]["invoice"]["raw"], "HD1");
    assert_eq!(
        rows[0]["cells"]["total"]["value"],
        json!({ "kind": "MONEY", "value": 500_000 })
    );
    assert_eq!(rows[1]["cells"]["invoice"]["raw"], "HD2");

    // CR-044 §6: the lines of a card, only of the file that was read.
    let sha = import_engine::persist::file_sha256(std::path::Path::new(&left_path)).unwrap();
    let card = |sha: &str| {
        invoke(
            &webview,
            "read_card_lines",
            json!({ "path": left_path, "sha256": sha, "schema": "hdct", "schemaVersion": 1, "rows": [3, 4] }),
        )
    };
    let lines = card(&sha).unwrap();
    let numbers: Vec<_> = lines["rows"]
        .as_array()
        .unwrap()
        .iter()
        .map(|r| r["row"].clone())
        .collect();
    assert_eq!(numbers, [3, 4]);
    assert_eq!(card("khac").unwrap_err()["code"], "SOURCE_FILE_CHANGED");

    // No version given: the newest one.
    let newest = invoke(
        &webview,
        "read_source_rows",
        json!({ "path": left_path, "schema": "hdct", "offset": 0, "limit": 500 }),
    )
    .unwrap();
    assert_eq!(newest["rows"].as_array().unwrap().len(), 4);

    let unknown = invoke(
        &webview,
        "read_source_rows",
        json!({ "path": left_path, "schema": "khong-co", "offset": 0, "limit": 10 }),
    )
    .unwrap_err();
    assert_eq!(unknown["code"], "DEFINITION_NOT_FOUND", "{unknown}");
}

fn install_seed(webview: &WebviewWindow<MockRuntime>, seed: &Value) -> String {
    for (kind, command) in [
        ("source_schemas", "save_source_schema"),
        ("reconcile_sets", "save_reconcile_set"),
        ("criteria_sets", "save_criteria_set"),
    ] {
        for (key, definition) in seed[kind].as_object().unwrap() {
            invoke(
                webview,
                command,
                json!({ "key": key, "definition": definition, "reason": "Quy trình theo đơn (CR-004)" }),
            )
            .unwrap_or_else(|e| panic!("{key}: {e}"));
        }
    }
    let workflow = &seed["workflow"];
    invoke(
        webview,
        "create_workflow",
        json!({ "name": workflow["name"], "definition": workflow["definition"] }),
    )
    .unwrap_or_else(|e| panic!("workflow: {e}"))
    .as_str()
    .unwrap()
    .to_string()
}

// The order-grain seed (apps/desktop/src/seeds) on the real 3.12 samples
// (gitignored, skipped when absent). Counts only; no cell values.
#[test]
fn the_order_seed_installs_and_runs_on_the_real_samples_as_a_trial() {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../..");
    let lines = root.join("samples/local/HOA DON NGAY 3.12.26.xlsx");
    let report = root.join("samples/local/BAO CAO CUOI NGAY 3.12.26.xls");
    let seed: Value = serde_json::from_str(
        &std::fs::read_to_string(root.join("apps/desktop/src/seeds/hdct-bc-theo-don.json"))
            .unwrap(),
    )
    .unwrap();
    let dir = tempfile::tempdir().unwrap();
    let (_app, webview) = app(dir.path());
    let key = install_seed(&webview, &seed);
    if !lines.exists() || !report.exists() {
        eprintln!("skipping run: real samples not present");
        return;
    }
    let run = invoke(
        &webview,
        "run_workflow_from_editor",
        json!({
            "key": key, "version": 1, "date": "2026-12-03",
            "files": { "hdct": [lines], "bc": [report] }, "options": { "store": true }
        }),
    )
    .unwrap();
    assert_eq!(run["status"], "COMPLETED", "{}", run["status"]);
    let mut counts: std::collections::BTreeMap<String, usize> = std::collections::BTreeMap::new();
    for finding in run["findings"].as_array().unwrap() {
        let label = format!(
            "{} | {}",
            finding["severity"].as_str().unwrap_or("?"),
            finding["message"]
                .as_str()
                .or(finding["title"].as_str())
                .unwrap_or("?")
        );
        *counts.entry(label).or_default() += 1;
    }
    for (label, n) in &counts {
        eprintln!("{n:>4}  {label}");
    }
    // Optional full result for manual review; never set in CI.
    if let Ok(out) = std::env::var("ACC_TRIAL_OUT") {
        // CR-027: the reconcile reads the seed's "Gom nhóm" step `gom_hdct`.
        let group = seed["workflow"]["definition"]["nodes"]
            .as_array()
            .unwrap()
            .iter()
            .find(|n| n["id"] == "gom_hdct")
            .unwrap()["params"]
            .clone();
        let table = invoke(
            &webview,
            "preview_reconcile",
            json!({
                "left": { "path": lines, "schema": seed["source_schemas"]["hdct_theo_don"], "group": group },
                "right": { "path": report, "schema": seed["source_schemas"]["bc_cuoi_ngay"] },
                "definition": seed["reconcile_sets"]["hdct_bc_theo_don"]
            }),
        )
        .unwrap();
        // Variant formulas to test against Thực thu + Ghi nợ.
        let mut variant = seed["reconcile_sets"]["hdct_bc_theo_don"].clone();
        let right = json!([{ "column": "paid_amount" }, { "column": "debt_amount" }]);
        variant["comparisons"] = json!([
            { "id": "tth", "left": [{ "column": "tong_tien_hang" }], "right": right },
            { "id": "tth_cong_gghd", "left": [{ "column": "tong_tien_hang" }, { "column": "giam_gia_hoa_don" }], "right": right },
            { "id": "tth_tru_gghd", "left": [{ "column": "tong_tien_hang" }, { "column": "giam_gia_hoa_don", "negate": true }], "right": right },
            { "id": "tth_tru_gghd_cong_tk", "left": [{ "column": "tong_tien_hang" }, { "column": "giam_gia_hoa_don", "negate": true }, { "column": "thu_khac" }], "right": right },
            { "id": "gghd", "left": [{ "column": "giam_gia_hoa_don" }], "right": right },
            { "id": "tk", "left": [{ "column": "thu_khac" }], "right": right }
        ]);
        let variants = invoke(
            &webview,
            "preview_reconcile",
            json!({
                "left": { "path": lines, "schema": seed["source_schemas"]["hdct_theo_don"], "group": group },
                "right": { "path": report, "schema": seed["source_schemas"]["bc_cuoi_ngay"] },
                "definition": variant
            }),
        )
        .unwrap();
        let dump =
            json!({ "run": run, "reconcile": table["table"], "variants": variants["table"] });
        std::fs::write(out, serde_json::to_string_pretty(&dump).unwrap()).unwrap();
    }
}

// Installs the order-grain seed into a real app data folder. Run only on
// purpose: ACC_AUDIT_DATA_DIR=<folder> cargo test install_order_seed -- --ignored
#[test]
#[ignore = "writes into the folder named by ACC_AUDIT_DATA_DIR"]
fn install_order_seed_into_app_data() {
    let dir = std::env::var("ACC_AUDIT_DATA_DIR").expect("ACC_AUDIT_DATA_DIR");
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../..");
    let seed: Value = serde_json::from_str(
        &std::fs::read_to_string(root.join("apps/desktop/src/seeds/hdct-bc-theo-don.json"))
            .unwrap(),
    )
    .unwrap();
    let (_app, webview) = app(Path::new(&dir));
    let key = install_seed(&webview, &seed);
    eprintln!("installed workflow {key}");
}

// Saves the seed's reconcile set and mismatch check as new draft versions
// in a real app data folder and points a new draft of the installed seed
// workflow at them. Run only on purpose:
// ACC_AUDIT_DATA_DIR=<folder> cargo test update_order_seed -- --ignored
#[test]
#[ignore = "writes into the folder named by ACC_AUDIT_DATA_DIR"]
fn update_order_seed_in_app_data() {
    let dir = std::env::var("ACC_AUDIT_DATA_DIR").expect("ACC_AUDIT_DATA_DIR");
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../..");
    let seed: Value = serde_json::from_str(
        &std::fs::read_to_string(root.join("apps/desktop/src/seeds/hdct-bc-theo-don.json"))
            .unwrap(),
    )
    .unwrap();
    let (_app, webview) = app(Path::new(&dir));
    let reason = "Tổng tiền hàng − Giảm giá hóa đơn + Thu khác (CR-004)";
    let set = invoke(
        &webview,
        "save_reconcile_set",
        json!({ "key": "hdct_bc_theo_don", "definition": seed["reconcile_sets"]["hdct_bc_theo_don"], "reason": reason }),
    )
    .unwrap();
    let check = invoke(
        &webview,
        "save_criteria_set",
        json!({ "key": "lech_hdct_bc", "definition": seed["criteria_sets"]["lech_hdct_bc"], "reason": reason }),
    )
    .unwrap();
    let name = &seed["workflow"]["name"];
    let workflows = invoke(&webview, "list_workflows", json!({})).unwrap();
    let key = workflows
        .as_array()
        .unwrap()
        .iter()
        .find(|w| &w["name"] == name)
        .expect("seed workflow not installed")["key"]
        .clone();
    let mut definition = seed["workflow"]["definition"].clone();
    for node in definition["nodes"].as_array_mut().unwrap() {
        match node["id"].as_str() {
            Some("doi_soat") => node["params"]["set_version"] = set["version"].clone(),
            Some("lech") => node["params"]["criteria_version"] = check["version"].clone(),
            _ => {}
        }
    }
    let versions = invoke(&webview, "list_workflow_versions", json!({ "key": key })).unwrap();
    let version = versions[0]["version"].clone();
    invoke(
        &webview,
        "overwrite_workflow_version",
        json!({ "key": key, "version": version, "definition": definition }),
    )
    .unwrap();
    eprintln!(
        "workflow {key} v{version}: reconcile v{}, check v{}",
        set["version"], check["version"]
    );
}

// WF-093: a stored run gives its reconciliation table (Trái / Phải / Chênh
// lệch, source rows) and its checks by record, without reading the files.
#[test]
fn a_stored_run_gives_its_result_tables_through_ipc() {
    let dir = tempfile::tempdir().unwrap();
    let (_app, webview) = app(dir.path());
    let (left_path, right_path) = reconcile_workbooks(dir.path());
    let definitions = [
        (
            "save_source_schema",
            "hdct",
            json!({
                "name": "Hóa đơn chi tiết", "code": "HDCT",
                "sheet": { "kind": "FIRST" },
                "layout": { "kind": "HEADER", "header_row": null },
                "columns": [
                    { "key": "invoice", "label": "Mã hóa đơn", "type": "CODE", "required": true },
                    { "key": "total", "label": "Tổng tiền hàng", "type": "MONEY" }
                ]
            }),
        ),
        (
            "save_source_schema",
            "bc",
            json!({
                "name": "Báo cáo", "code": "BC",
                "sheet": { "kind": "FIRST" },
                "layout": { "kind": "POSITION", "first_data_row": 3 },
                "columns": [
                    { "key": "code", "letter": "B", "type": "CODE", "required": true },
                    { "key": "amount", "letter": "C", "type": "MONEY" }
                ]
            }),
        ),
        (
            "save_reconcile_set",
            "hdct_bc",
            json!({
                "name": "HDCT ↔ BC",
                "keys": [{ "left": "invoice", "right": "code", "trim": true, "ignore_case": false }],
                "left_aggregation": "SUM_BY_KEY",
                "right_aggregation": "SUM_BY_KEY",
                "comparisons": [{ "id": "total", "left": [{ "column": "total" }], "right": [{ "column": "amount" }] }]
            }),
        ),
        (
            "save_criteria_set",
            "lech",
            json!({
                "name": "Đơn lệch",
                "criteria": [{ "id": "c1", "column": "total_diff", "test": { "op": "GT", "value": "0" } }],
                "combination": { "kind": "RULES", "rules": [{
                    "id": "r1", "name": "Lệch tổng", "expr": { "op": "CRITERION", "id": "c1" },
                    "message": "Chênh lệch cần kiểm tra", "severity": "ERROR"
                }] },
                "severity": {},
                "message": "Chênh lệch cần kiểm tra"
            }),
        ),
    ];
    for (command, key, definition) in definitions {
        invoke(
            &webview,
            command,
            json!({ "key": key, "definition": definition, "reason": null }),
        )
        .unwrap_or_else(|e| panic!("{key}: {e}"));
    }
    let workflow = json!({
        "schema_version": 1,
        "name": "Đối soát",
        "nodes": [
            { "id": "start", "type": "trigger.manual", "params": {}, "position": { "x": 0, "y": 0 } },
            { "id": "lines", "type": "source.excel", "params": { "schema": "hdct", "schema_version": 1 }, "position": { "x": 200, "y": 0 } },
            { "id": "report", "type": "source.excel", "params": { "schema": "bc", "schema_version": 1 }, "position": { "x": 200, "y": 200 } },
            { "id": "group", "type": "table.group", "params": { "group_by": ["invoice"], "once": ["total"] }, "position": { "x": 300, "y": 0 } },
            { "id": "pair", "type": "reconcile.tables", "params": { "set": "hdct_bc", "set_version": 1 }, "position": { "x": 400, "y": 0 } },
            { "id": "check", "type": "check.criteria", "params": { "criteria": "lech", "criteria_version": 1 }, "position": { "x": 600, "y": 0 } },
            { "id": "save", "type": "output.store_run", "params": {}, "position": { "x": 800, "y": 0 } }
        ],
        "edges": [
            { "from": { "node": "start", "port": "start" }, "to": { "node": "lines", "port": "start" } },
            { "from": { "node": "start", "port": "start" }, "to": { "node": "report", "port": "start" } },
            { "from": { "node": "lines", "port": "table" }, "to": { "node": "group", "port": "table" } },
            { "from": { "node": "group", "port": "table" }, "to": { "node": "pair", "port": "left" } },
            { "from": { "node": "report", "port": "table" }, "to": { "node": "pair", "port": "right" } },
            { "from": { "node": "pair", "port": "table" }, "to": { "node": "check", "port": "reconcile" } },
            { "from": { "node": "check", "port": "findings" }, "to": { "node": "save", "port": "findings" } }
        ]
    });
    let key = invoke(
        &webview,
        "create_workflow",
        json!({ "name": "Đối soát", "definition": workflow }),
    )
    .unwrap_or_else(|e| panic!("{e}"));
    let run = invoke(
        &webview,
        "run_workflow_from_editor",
        json!({
            "key": key, "version": 1, "date": "2026-12-03",
            "files": { "lines": [left_path], "report": [right_path] }, "options": { "store": true }
        }),
    )
    .unwrap();
    assert_eq!(run["status"], "COMPLETED", "{run}");
    let run_id = run["auditRunId"].as_str().unwrap();

    let results = invoke(&webview, "load_run_results", json!({ "runId": run_id })).unwrap();
    let reconciles = results["reconciles"].as_array().unwrap();
    assert_eq!(reconciles.len(), 1, "{results}");
    assert_eq!(reconciles[0]["nodeId"], "pair");
    assert_eq!(reconciles[0]["setKey"], "hdct_bc");
    assert_eq!(reconciles[0]["left"]["fileName"], "hdct.xlsx");
    assert_eq!(reconciles[0]["right"]["name"], "Báo cáo");
    // HD2: 300 000 − 280 000, as the preview gives it.
    let hd2 = &reconciles[0]["table"]["rows"][1];
    assert_eq!(hd2["key"], json!(["HD2"]));
    assert_eq!(
        hd2["comparisons"][0]["difference"],
        json!({ "kind": "MONEY", "value": 20000 })
    );
    assert_eq!(hd2["left_rows"], json!([4]));

    let checks = results["checks"].as_array().unwrap();
    assert_eq!(checks.len(), 1, "{results}");
    assert_eq!(checks[0]["record"], "HD2");
    assert_eq!(
        checks[0]["failedRules"][0]["message"],
        "Chênh lệch cần kiểm tra"
    );
    assert_eq!(checks[0]["sources"][0]["rows"], json!([4]));

    // "Đạt": HD2 has a finding, so it is not there; the stored run says what the run dialog said.
    assert_eq!(run["findings"][0]["nodeId"], "check");
    let passed = |node: Value| {
        let args = json!({ "runId": run_id, "nodeId": node });
        invoke(&webview, "load_run_records", args).unwrap()
    };
    let all = passed(json!(null));
    assert_eq!(all, run["records"]);
    let all = &all["passed"];
    let labels: Vec<_> = all["records"].as_array().unwrap().iter().collect();
    assert!(labels.iter().all(|r| r["label"] != "HD2"), "{all}");
    assert_eq!(all["records"][0]["label"], "HD1");
    assert_eq!(all["records"][0]["steps"], json!(["pair", "check"]));
    let of_check = passed(json!("check"));
    assert_eq!(of_check["passed"]["records"][0]["steps"], json!(["check"]));

    let missing = invoke(&webview, "load_run_results", json!({ "runId": "nope" })).unwrap_err();
    assert_eq!(missing["code"], "AUDIT_RUN_NOT_FOUND", "{missing}");
}

fn code_of(result: Result<Value, Value>) -> String {
    result.unwrap_err()["code"].as_str().unwrap().to_string()
}

#[test]
fn commands_need_a_session_and_the_right_permission_through_ipc() {
    let dir = tempfile::tempdir().unwrap();

    // No session: business commands are refused, app_status still answers.
    let (_app, webview) = app_with_session(dir.path(), None);
    assert_eq!(
        code_of(invoke(&webview, "list_workflows", json!({}))),
        "LICENSE_REQUIRED"
    );
    assert_eq!(
        code_of(invoke(&webview, "load_audit_run", json!({ "runId": "x" }))),
        "LICENSE_REQUIRED"
    );
    assert!(invoke(&webview, "app_status", json!({})).is_ok());
    drop((_app, webview));

    // Viewer: may list, may not edit or run.
    let mut viewer = full_session();
    viewer.perms = [licensing::Perm::WorkflowView, licensing::Perm::RunView]
        .into_iter()
        .collect();
    let (_app, webview) = app_with_session(dir.path(), Some(viewer));
    assert!(invoke(&webview, "list_workflows", json!({})).is_ok());
    assert_eq!(
        code_of(invoke(
            &webview,
            "create_workflow",
            json!({ "name": "n", "definition": {} })
        )),
        "PERMISSION_DENIED"
    );
    assert_eq!(
        code_of(invoke(
            &webview,
            "save_criteria_set",
            json!({ "key": "k", "definition": {} })
        )),
        "PERMISSION_DENIED"
    );
    drop((_app, webview));

    // Read-only mode (run.view + license.view): stored runs load, a trial run is blocked.
    let read_only = licensing::force_read_only(full_session(), licensing::ReadOnlyReason::Expired);
    let (_app, webview) = app_with_session(dir.path(), Some(read_only));
    let loaded = code_of(invoke(
        &webview,
        "load_audit_run",
        json!({ "runId": "missing" }),
    ));
    assert_eq!(loaded, "AUDIT_RUN_NOT_FOUND");
    assert_eq!(
        code_of(invoke(
            &webview,
            "run_workflow_draft",
            json!({ "definition": {}, "date": "2026-12-01", "files": {} })
        )),
        "PERMISSION_DENIED"
    );
}

#[test]
fn write_and_config_commands_are_gated_by_group_through_ipc() {
    let dir = tempfile::tempdir().unwrap();
    let denied_args = [
        (
            "run_workflow_draft",
            json!({ "definition": {}, "date": "2026-12-01", "files": {} }),
        ),
        ("create_workflow", json!({ "name": "n", "definition": {} })),
        (
            "save_reconcile_set",
            json!({ "key": "k", "definition": {} }),
        ),
        ("save_criteria_set", json!({ "key": "k", "definition": {} })),
    ];

    let (_app, webview) = app_with_session(dir.path(), None);
    for (cmd, args) in &denied_args {
        assert_eq!(
            code_of(invoke(&webview, cmd, args.clone())),
            "LICENSE_REQUIRED",
            "{cmd}"
        );
    }
    drop((_app, webview));

    // A viewer holds neither edit nor config permissions.
    let mut viewer = full_session();
    viewer.perms = [licensing::Perm::WorkflowView, licensing::Perm::RunView]
        .into_iter()
        .collect();
    let (_app, webview) = app_with_session(dir.path(), Some(viewer));
    for (cmd, args) in &denied_args {
        assert_eq!(
            code_of(invoke(&webview, cmd, args.clone())),
            "PERMISSION_DENIED",
            "{cmd}"
        );
    }
    drop((_app, webview));

    // Config permissions are separate: reconcile edit does not unlock criteria edit.
    let mut reconcile_only = full_session();
    reconcile_only.perms = [licensing::Perm::ConfigReconcileEdit].into_iter().collect();
    let (_app, webview) = app_with_session(dir.path(), Some(reconcile_only));
    assert_eq!(
        code_of(invoke(
            &webview,
            "save_criteria_set",
            json!({ "key": "k", "definition": {} })
        )),
        "PERMISSION_DENIED"
    );
    // Past the gate: the empty definition is rejected as input, not as a permission.
    assert_ne!(
        code_of(invoke(
            &webview,
            "save_reconcile_set",
            json!({ "key": "k", "definition": {} })
        )),
        "PERMISSION_DENIED"
    );
    drop((_app, webview));

    // Full permissions: view, edit and run groups all work.
    let (_app, webview) = app_with_session(dir.path(), Some(full_session()));
    assert!(invoke(&webview, "list_workflows", json!({})).is_ok());
    let key = create_file_check_workflow(&webview);
    assert!(!key.is_empty());
    assert_ne!(
        code_of(invoke(
            &webview,
            "run_workflow_draft",
            json!({ "definition": {}, "date": "bad", "files": {} })
        )),
        "PERMISSION_DENIED"
    );
}

/// CR-047 §6: a run has a connection of its own, so the other commands can
/// use the shared one meanwhile.
#[test]
fn a_run_leaves_the_shared_database_free() {
    let dir = tempfile::tempdir().unwrap();
    let (app, _webview) = app(dir.path());
    let work = crate::commands::in_background(app.handle().clone(), |state, conn| {
        let shared = state
            .database
            .try_lock()
            .expect("the shared connection is free");
        let count = |conn: &rusqlite::Connection| -> i64 {
            conn.query_row("SELECT count(*) FROM schema_migrations", [], |row| {
                row.get(0)
            })
            .unwrap()
        };
        Ok((count(&shared.conn), count(conn)))
    });
    let (shared, own) = tauri::async_runtime::block_on(work).unwrap();
    assert!(own > 0);
    assert_eq!(shared, own);
}

/// CR-046 §3.1: a file left out reaches the core, and the result and the
/// history name it. Here it is gone, so its days are not known.
#[test]
fn a_file_left_out_is_named_by_the_run_and_its_history() {
    let dir = tempfile::tempdir().unwrap();
    let (_app, webview) = app(dir.path());
    let key = create_file_check_workflow(&webview);
    let path = invoice_workbook(dir.path(), "HD.xlsx");
    let gone = dir.path().join("HD-loi.xlsx").display().to_string();
    let left = |from: &str| json!({ "lines": { "from": from, "to": "2026-12-03", "files": [{ "path": gone, "reason": "UNTICKED" }] } });
    let run = |from: &str| {
        invoke(
            &webview,
            "run_workflow_from_editor",
            json!({
                "key": key, "version": 1, "date": "2026-12-03", "files": { "lines": [path] },
                "options": { "store": true, "leftOut": left(from) }
            }),
        )
    };
    let shown = run("2026-12-03").unwrap();
    assert_eq!(shown["status"], "PARTIAL");
    let named =
        json!([{ "fileName": "HD-loi.xlsx", "reason": "BROKEN", "days": null, "affects": true }]);
    assert_eq!(shown["skipped"], named);
    let detail = invoke(
        &webview,
        "get_workflow_run",
        json!({ "workflowRunId": shown["workflowRunId"] }),
    )
    .unwrap();
    assert_eq!(detail["inputs"]["skipped"], named);
    assert_eq!(run("3/12").unwrap_err()["code"], "INVALID_INPUT");
}

/// CMB-002: a folder is read through IPC before the run, a file that cannot
/// be used is told with its code, and closing the dialog forgets the files.
#[test]
fn a_folder_is_read_before_the_run_and_forgotten_after() {
    let dir = tempfile::tempdir().unwrap();
    let (app, webview) = app(dir.path());
    create_file_check_workflow(&webview);
    let good = invoice_workbook(dir.path(), "a.xlsx");
    let gone = dir.path().join("b.xlsx").display().to_string();
    let read = invoke(
        &webview,
        "read_run_files",
        json!({ "step": "lines", "schema": "hdct", "schemaVersion": 1, "paths": [good, gone] }),
    )
    .unwrap();
    assert_eq!(read[0]["fileName"], "a.xlsx");
    assert_eq!(
        (&read[0]["rows"], &read[0]["errorCode"]),
        (&json!(2), &json!(null))
    );
    // The declaration has no date column: no day is guessed from the name.
    assert_eq!(
        (&read[0]["firstDay"], &read[0]["undated"]),
        (&json!(null), &json!(2))
    );
    assert_eq!(read[1]["errorCode"], "FILE_IO_ERROR");

    let state = tauri::Manager::state::<AppState>(&app);
    assert_eq!(state.read_cache.len(), 1);
    invoke(&webview, "close_run_files", json!({})).unwrap();
    assert_eq!(state.read_cache.len(), 0);
}

/// CMB-003 through the commands, with the names the UI sends and reads: an
/// order that differs between two files waits, then runs with the file picked.
#[test]
fn an_order_that_differs_is_told_and_chosen_through_ipc() {
    use rust_xlsxwriter::Workbook;
    let dir = tempfile::tempdir().unwrap();
    let (_app, webview) = app(dir.path());
    let column = |key: &str, label: &str, data_type: &str| json!({ "key": key, "label": label, "type": data_type });
    let schema = json!({
        "name": "Hóa đơn", "code": "HD", "sheet": { "kind": "FIRST" },
        "layout": { "kind": "HEADER", "header_row": null },
        "columns": [column("code", "Mã", "CODE"), column("time", "Lúc", "DATE_TIME"), column("amount", "Tiền", "MONEY")]
    });
    let args = json!({ "key": "hd", "definition": schema, "reason": null });
    invoke(&webview, "save_source_schema", args).unwrap();
    let edge = |from: &str, port: &str, to: &str, input: &str| json!({ "from": { "node": from, "port": port }, "to": { "node": to, "port": input } });
    let definition = json!({
        "schema_version": 1, "name": "Gộp",
        "nodes": [
            { "id": "start", "type": "trigger.manual", "params": {} },
            { "id": "files", "type": "source.files", "params": { "schema": "hd" } },
            { "id": "all", "type": "table.combine", "params": { "date_column": "time", "duplicate_key": ["code"] } }
        ],
        "edges": [edge("start", "start", "files", "start"), edge("files", "files", "all", "files")]
    });
    let args = json!({ "name": "Gộp", "definition": definition });
    let key = invoke(&webview, "create_workflow", args).unwrap();
    let file = |name: &str, amount: i32| {
        let mut book = Workbook::new();
        let sheet = book.add_worksheet();
        for (col, (label, value)) in (0..).zip([("Mã", "HD1"), ("Lúc", "01/12/2026 08:00")]) {
            sheet.write_string(0, col, label).unwrap();
            sheet.write_string(1, col, value).unwrap();
        }
        sheet.write_string(0, 2, "Tiền").unwrap();
        sheet.write_number(1, 2, amount).unwrap();
        let path = dir.path().join(name);
        book.save(&path).unwrap();
        path.display().to_string()
    };
    let paths = [file("a.xlsx", 1), file("b.xlsx", 2)];
    let read = invoke(
        &webview,
        "read_run_files",
        json!({ "step": "files", "schema": "hd", "schemaVersion": null, "paths": paths, "combine": true }),
    )
    .unwrap();
    assert_eq!(read[0]["lastDay"], "2026-12-01");
    let left = json!({ "files": { "from": "0001-01-01", "to": "9999-12-31", "files": [] } });
    let run = |choices: Value| {
        invoke(
            &webview,
            "run_workflow_from_editor",
            json!({
                "key": key, "version": 1, "date": "2026-12-01", "files": { "files": paths },
                "options": { "store": true, "leftOut": left, "choices": choices }
            }),
        )
        .unwrap()
    };
    let waiting = run(json!({}));
    assert_eq!(waiting["workflowRunId"], json!(null));
    let conflict = &waiting["conflicts"]["all"][0];
    assert_eq!(
        (&conflict["subject"], &conflict["day"]),
        (&json!("ORDER"), &json!("2026-12-01"))
    );
    assert_eq!(conflict["files"][1]["fileName"], "b.xlsx");
    let choice = json!({
        "subject": conflict["subject"], "key": conflict["key"], "sha256": conflict["files"][1]["sha256"]
    });
    let done = run(json!({ "all": [choice] }));
    assert_eq!(done["conflicts"], json!({}));
    assert_eq!(done["combined"]["all"]["chosen"][0]["file_name"], "b.xlsx");
    let ports: Vec<_> = done["filters"]
        .as_array()
        .unwrap()
        .iter()
        .map(|t| &t["port"])
        .collect();
    assert_eq!(ports, ["table", "duplicates"]);
    let args = json!({ "workflowRunId": done["workflowRunId"] });
    let kept = invoke(&webview, "get_workflow_run", args).unwrap();
    assert_eq!(kept["inputs"]["combined"], done["combined"]);
}

/// Owner, 29/12/2026: "Giảm giá bằng 5% tổng tiền hàng" as the criterion dialog
/// sends it. The id made from the name fits; a longer one is refused with a reason.
#[test]
fn a_percentage_criterion_with_a_long_name_is_saved_through_ipc() {
    let dir = tempfile::tempdir().unwrap();
    let (_app, webview) = app(dir.path());
    let save = |id: &str| {
        let right =
            json!({ "op": "MUL", "left": { "column": "tong" }, "right": { "const": "0.05" } });
        let definition = json!({
            "id": id, "label": "Giảm giá bằng 5% tổng tiền hàng", "column": "giam",
            "test": { "op": "COMPARE", "cmp": "EQ", "right": right }, "on_missing": "UNKNOWN"
        });
        let args = json!({ "key": id, "definition": definition, "reason": null });
        invoke(&webview, "save_library_criterion", args)
    };
    let saved = save("giam_gia_bang_5_tong").unwrap();
    assert_eq!(
        saved["saved"]["definition"]["test"]["right"]["right"]["const"],
        "0.05"
    );
    let refused = save("giam_gia_bang_5_tong_tien_hang").unwrap_err();
    let text = refused.to_string();
    assert!(text.contains("tối đa 20 ký tự"), "{text}");
}
