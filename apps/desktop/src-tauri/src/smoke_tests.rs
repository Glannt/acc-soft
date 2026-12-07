//! FOUND-010 — startup and offline smoke test.
//!
//! Builds the app on Tauri's mock runtime with the *same* command list as the
//! real shell, opens a real SQLite file in a temporary app-data directory, and
//! drives the commands through the IPC layer the React UI uses:
//! startup → status → validate → import → list → repeated import refused.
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
    let database = Database::open(data_dir.join("audit.sqlite")).expect("open database");
    let app = with_commands(mock_builder())
        .manage(AppState::new(database))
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

#[test]
fn the_app_starts_offline_and_runs_the_import_journey_through_ipc() {
    let data_dir = tempfile::tempdir().unwrap();
    let files = tempfile::tempdir().unwrap();
    let (_app, webview) = app(data_dir.path());

    // Startup: an empty, migrated ledger.
    let status = invoke(&webview, "app_status", json!({})).unwrap();
    assert_eq!(status["invoices"], 0);
    assert_eq!(status["importBatches"], 0);

    // Validate before import.
    let path = invoice_workbook(files.path(), "HOA DON NGAY 3.12.26.xlsx");
    let report = invoke(&webview, "validate_invoice_detail", json!({ "path": path })).unwrap();
    assert_eq!(report["importable"], true, "{report}");
    assert_eq!(report["dataRows"], 2);
    assert_eq!(report["fileDate"], "2026-12-03");

    // Import.
    let outcome = invoke(&webview, "import_invoice_detail", json!({ "path": path })).unwrap();
    assert_eq!(outcome["rowCount"], 2);
    assert_eq!(outcome["periodFrom"], "2026-12-03");
    assert!(outcome["completedAt"].as_str().unwrap().ends_with("+07:00"));

    // Read back through the list commands the ledger tab uses.
    let invoices = invoke(
        &webview,
        "list_invoices",
        json!({ "query": "", "limit": 200, "offset": 0 }),
    )
    .unwrap();
    assert_eq!(invoices.as_array().unwrap().len(), 2);
    let batches = invoke(&webview, "list_import_batches", json!({})).unwrap();
    assert_eq!(batches[0]["status"], "COMPLETED");
    let daily = invoke(
        &webview,
        "list_daily_summary",
        json!({ "query": "", "limit": 200, "offset": 0 }),
    )
    .unwrap();
    assert_eq!(daily.as_array().unwrap().len(), 0);

    // The same file again: refused with a stable code, nothing written.
    let again = invoke(&webview, "validate_invoice_detail", json!({ "path": path })).unwrap();
    assert_eq!(again["importable"], false);
    assert_eq!(again["issues"][0]["code"], "DUPLICATE_FILE");
    let error = invoke(&webview, "import_invoice_detail", json!({ "path": path })).unwrap_err();
    assert_eq!(error["code"], "IMPORT_VALIDATION_FAILED", "{error}");
    let status = invoke(&webview, "app_status", json!({})).unwrap();
    assert_eq!(status["importBatches"], 1);
}

#[test]
fn reopening_the_ledger_keeps_imported_data() {
    let data_dir = tempfile::tempdir().unwrap();
    let files = tempfile::tempdir().unwrap();
    let path = invoice_workbook(files.path(), "HOA DON NGAY 3.12.26.xlsx");
    {
        let (_app, webview) = app(data_dir.path());
        invoke(&webview, "import_invoice_detail", json!({ "path": path })).unwrap();
    }

    // A second start on the same app-data directory sees the same ledger.
    let (_app, webview) = app(data_dir.path());
    let status = invoke(&webview, "app_status", json!({})).unwrap();
    assert_eq!(status["invoices"], 2);
    assert_eq!(status["importBatches"], 1);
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
    for cmd in ["app_status", "list_invoices", "import_invoice_detail"] {
        let result = invoke_from(&webview, "https://example.com", cmd, json!({ "path": "x" }));
        assert!(result.is_err(), "{cmd} must be refused for a remote origin");
    }
}

fn sale_discount_workbook(dir: &Path) -> String {
    use rust_xlsxwriter::{ExcelDateTime, Format, Workbook};

    let mut workbook = Workbook::new();
    let sheet = workbook.add_worksheet();
    let headers = [
        "Mã hóa đơn",
        "Thời gian",
        "Tổng tiền hàng",
        "Giảm giá hóa đơn",
        "Khách cần trả",
        "Khách đã trả",
        "Tên hàng",
        "Số lượng",
        "Đơn giá",
        "Giảm giá %",
        "Giảm giá",
        "Thành tiền",
    ];
    for (col, header) in headers.iter().enumerate() {
        sheet
            .write_string(0, u16::try_from(col).unwrap(), *header)
            .unwrap();
    }
    let time = ExcelDateTime::parse_from_str("2026-12-03 09:15:00").unwrap();
    let date_format = Format::new().set_num_format("dd/mm/yyyy hh:mm:ss");
    sheet.write_string(1, 0, "HD9").unwrap();
    sheet
        .write_datetime_with_format(1, 1, &time, &date_format)
        .unwrap();
    for (col, value) in [(2, 95_000.0), (3, 0.0), (4, 95_000.0), (5, 95_000.0)] {
        sheet.write_number(1, col, value).unwrap();
    }
    sheet.write_string(1, 6, "Kem dưỡng SALE").unwrap();
    for (col, value) in [
        (7, 1.0),
        (8, 100_000.0),
        (9, 5.0),
        (10, 5_000.0),
        (11, 95_000.0),
    ] {
        sheet.write_number(1, col, value).unwrap();
    }
    let path = dir.join("HOA DON NGAY 3.12.26.xlsx");
    workbook.save(&path).unwrap();
    path.display().to_string()
}

#[test]
fn the_audit_runs_for_an_imported_day_through_ipc() {
    let data_dir = tempfile::tempdir().unwrap();
    let files = tempfile::tempdir().unwrap();
    let (_app, webview) = app(data_dir.path());
    let path = sale_discount_workbook(files.path());
    invoke(&webview, "import_invoice_detail", json!({ "path": path })).unwrap();

    let days = invoke(&webview, "list_business_days", json!({})).unwrap();
    assert_eq!(days[0]["date"], "2026-12-03", "{days}");
    assert_eq!(days[0]["invoiceFile"], "HOA DON NGAY 3.12.26.xlsx");
    assert_eq!(days[0]["dailyFile"], Value::Null);

    let run = invoke(&webview, "run_audit", json!({ "date": "2026-12-03" })).unwrap();
    assert_eq!(run["businessDate"], "2026-12-03");
    // WF-014: run through the ledger workflow; no report imported → PARTIAL.
    assert_eq!(run["workflowStatus"], "PARTIAL");
    assert_eq!(run["workflowVersion"], 1);
    assert!(run["workflowRunId"].is_string());

    // WF-021: re-running the logged run gives the same findings.
    let again = invoke(
        &webview,
        "rerun_workflow_run",
        json!({ "workflowRunId": run["workflowRunId"] }),
    )
    .unwrap();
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

    let versions = invoke(
        &webview,
        "list_workflow_versions",
        json!({ "key": "daily-audit-ledger" }),
    )
    .unwrap();
    assert_eq!(versions[0]["status"], "ACTIVE");
    assert_eq!(versions[0]["origin"], "BUILTIN");

    // WF-030/031: the Workflow tab reads the diagram, the run log and one run.
    let workflows = invoke(&webview, "list_workflows", json!({})).unwrap();
    assert!(
        workflows
            .as_array()
            .unwrap()
            .iter()
            .any(|w| w["key"] == "daily-audit-ledger" && w["activeVersion"] == 1),
        "{workflows}"
    );
    let graph = invoke(
        &webview,
        "get_workflow_graph",
        json!({ "key": "daily-audit-ledger" }),
    )
    .unwrap();
    assert_eq!(graph["version"]["status"], "ACTIVE");
    let reconcile = graph["nodes"]
        .as_array()
        .unwrap()
        .iter()
        .find(|n| n["id"] == "step2_reconcile")
        .unwrap();
    assert_eq!(reconcile["isRule"], true);
    assert!(reconcile["x"].is_number());
    assert!(graph["edges"][0]["dataLabel"].is_string());
    let error = invoke(
        &webview,
        "get_workflow_graph",
        json!({ "key": "daily-audit-ledger", "version": 99 }),
    )
    .unwrap_err();
    assert_eq!(error["code"], "WORKFLOW_VERSION_NOT_FOUND");

    let runs = invoke(
        &webview,
        "list_workflow_runs",
        json!({ "key": "daily-audit-ledger" }),
    )
    .unwrap();
    assert_eq!(runs[0]["id"], again["workflowRunId"]);
    assert_eq!(runs[0]["rerunOf"], run["workflowRunId"]);
    assert_eq!(runs[0]["rerunnable"], true);
    let detail = invoke(
        &webview,
        "get_workflow_run",
        json!({ "workflowRunId": run["workflowRunId"] }),
    )
    .unwrap();
    assert_eq!(detail["run"]["status"], "PARTIAL");
    let sale = detail["nodes"]
        .as_array()
        .unwrap()
        .iter()
        .find(|n| n["nodeId"] == "step1_sale")
        .unwrap();
    assert_eq!(sale["ruleCodes"], json!(["DG06"]));
    let skipped = detail["nodes"]
        .as_array()
        .unwrap()
        .iter()
        .find(|n| n["nodeId"] == "step2_reconcile")
        .unwrap();
    assert_eq!(skipped["status"], "SKIPPED");
    assert_eq!(skipped["skipKind"], "UPSTREAM_FAILED");
    assert_eq!(skipped["skipNode"], "daily");
    assert_eq!(
        detail["inputs"]["sources"][0]["fileName"],
        "HOA DON NGAY 3.12.26.xlsx"
    );
    let error = invoke(
        &webview,
        "get_workflow_run",
        json!({ "workflowRunId": "nope" }),
    )
    .unwrap_err();
    assert_eq!(error["code"], "WORKFLOW_RUN_NOT_FOUND");
    assert_eq!(run["errorCount"], 1, "{run}");
    let sale = run["findings"]
        .as_array()
        .unwrap()
        .iter()
        .find(|finding| finding["ruleCode"] == "DG06")
        .unwrap_or_else(|| panic!("{run}"));
    assert_eq!(sale["invoiceCode"], "HD9");
    assert_eq!(sale["detailRows"], json!([2]));
    assert_eq!(sale["productName"], "Kem dưỡng SALE");
    assert_eq!(sale["severity"], "ERROR");
}

#[test]
fn the_audit_rejects_a_malformed_date_and_a_day_without_data() {
    let data_dir = tempfile::tempdir().unwrap();
    let (_app, webview) = app(data_dir.path());

    let error = invoke(&webview, "run_audit", json!({ "date": "03/12/2026" })).unwrap_err();
    assert_eq!(error["code"], "INVALID_INPUT", "{error}");

    let error = invoke(&webview, "run_audit", json!({ "date": "2026-12-03" })).unwrap_err();
    assert_eq!(error["code"], "AUDIT_INVOICE_DETAIL_MISSING", "{error}");
}

#[test]
fn findings_are_reviewed_reopened_and_keywords_versioned_through_ipc() {
    let data_dir = tempfile::tempdir().unwrap();
    let files = tempfile::tempdir().unwrap();
    let (_app, webview) = app(data_dir.path());
    let path = sale_discount_workbook(files.path());
    invoke(&webview, "import_invoice_detail", json!({ "path": path })).unwrap();

    let run = invoke(&webview, "run_audit", json!({ "date": "2026-12-03" })).unwrap();
    assert_eq!(run["keywordSetVersion"], 1);
    let finding = run["findings"][0].clone();
    assert_eq!(finding["status"], "OPEN");
    let finding_id = finding["id"].as_str().unwrap().to_string();

    // APP-010: detail with the bill and its lines.
    let detail = invoke(
        &webview,
        "get_finding_detail",
        json!({ "findingId": finding_id }),
    )
    .unwrap();
    assert_eq!(detail["bill"]["code"], "HD9", "{detail}");
    assert_eq!(detail["bill"]["lines"][0]["productName"], "Kem dưỡng SALE");
    assert_eq!(detail["run"]["policyVersion"], "CR-001/1");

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
        json!({ "findingId": finding_id, "status": "RESOLVED", "note": "Đã sửa trên KiotViet" }),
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
    assert_eq!(detail["events"][0]["note"], "Đã sửa trên KiotViet");

    // APP-014: the run is listed and reopened with the new status.
    let runs = invoke(&webview, "list_audit_runs", json!({ "date": "2026-12-03" })).unwrap();
    assert_eq!(runs[0]["id"], run["id"]);
    assert_eq!(runs[0]["openCount"], 0);
    let reopened = invoke(&webview, "load_audit_run", json!({ "runId": run["id"] })).unwrap();
    assert_eq!(reopened["findings"][0]["status"], "RESOLVED");

    // AC-DG-001: keywords are versioned; invalid lists are refused.
    let keywords = invoke(&webview, "get_sale_keywords", json!({})).unwrap();
    assert_eq!(keywords["active"]["keywords"], json!(["SALE"]));
    let error = invoke(
        &webview,
        "save_sale_keywords",
        json!({ "keywords": ["SALE", "sale"], "note": null }),
    )
    .unwrap_err();
    assert_eq!(error["code"], "KEYWORD_DUPLICATE", "{error}");
    let saved = invoke(
        &webview,
        "save_sale_keywords",
        json!({ "keywords": ["SALE", "xả kho"], "note": "Thêm xả kho" }),
    )
    .unwrap();
    assert_eq!(saved["active"]["version"], 2);
    assert_eq!(saved["active"]["keywords"], json!(["SALE", "XẢ KHO"]));
    assert_eq!(saved["history"].as_array().unwrap().len(), 2);
}

#[test]
fn the_mapping_is_read_checked_and_versioned_through_ipc() {
    let dir = tempfile::tempdir().expect("temp dir");
    let (_app, webview) = app(dir.path());

    let mapping = invoke(&webview, "get_mapping", json!({})).unwrap();
    // 0005 added customer/staff/time to the end-of-day profile (v2).
    assert_eq!(mapping["daily"]["active"]["version"], 2);
    for kind in ["invoice", "reconcile", "sourceCodes"] {
        assert_eq!(mapping[kind]["active"]["version"], 1, "{kind}");
    }
    // 0008: the standard returns export (40 columns) and the file codes.
    assert_eq!(mapping["returns"]["active"]["version"], 2);
    assert_eq!(
        mapping["returns"]["active"]["definition"]["fields"]["discount_amount"],
        "Giảm giá phiếu trả"
    );
    assert_eq!(
        mapping["sourceCodes"]["active"]["definition"]["codes"]["RETURN_DETAIL"],
        "HDTH"
    );
    assert_eq!(
        mapping["catalog"]["sourceKinds"].as_array().map(Vec::len),
        Some(3)
    );
    assert_eq!(
        mapping["daily"]["active"]["definition"]["codeColumn"],
        json!(null)
    );
    assert_eq!(mapping["daily"]["active"]["definition"]["code_column"], "B");
    assert_eq!(
        mapping["reconcile"]["active"]["definition"]["pairs"][3]["code"],
        "BC05"
    );
    assert!(
        mapping["catalog"]["invoiceFields"]
            .as_array()
            .unwrap()
            .iter()
            .any(|field| field["key"] == "invoice_code" && field["required"] == true)
    );
    assert_eq!(
        mapping["catalog"]["reservedCodes"],
        json!(["BC01", "DG01", "DG06", "RT01"])
    );

    // A draft is checked against a file before it is saved.
    let path = invoice_workbook(dir.path(), "HOA DON NGAY 3.12.26.xlsx");
    let mut draft = mapping["invoice"]["active"]["definition"].clone();
    draft["fields"]["invoice_code"] = json!("Mã HĐ");
    let report = invoke(
        &webview,
        "check_with_mapping",
        json!({ "kind": "INVOICE_DETAIL", "path": path, "definition": draft }),
    )
    .unwrap();
    assert_eq!(report["importable"], false);
    assert_eq!(report["issues"][0]["code"], "HEADER_MISSING");

    // Invalid pairs are refused with each reason.
    let mut pairs = mapping["reconcile"]["active"]["definition"].clone();
    pairs["pairs"][0]["code"] = json!("DG01");
    let error = invoke(
        &webview,
        "save_mapping",
        json!({ "kind": "RECONCILE", "definition": pairs, "note": null }),
    )
    .unwrap_err();
    assert_eq!(error["code"], "PROFILE_INVALID");
    assert!(error["message"].as_str().unwrap().contains("DG01"));

    // A definition that does not even fit the shape is refused too.
    let error = invoke(
        &webview,
        "save_mapping",
        json!({ "kind": "RECONCILE", "definition": { "pairs": 3 }, "note": null }),
    )
    .unwrap_err();
    assert_eq!(error["code"], "PROFILE_INVALID");

    let mut pairs = mapping["reconcile"]["active"]["definition"].clone();
    pairs["pairs"][3]["enabled"] = json!(false);
    let saved = invoke(
        &webview,
        "save_mapping",
        json!({ "kind": "RECONCILE", "definition": pairs, "note": "Tắt BC05" }),
    )
    .unwrap();
    assert_eq!(saved["reconcile"]["active"]["version"], 2);
    assert_eq!(saved["reconcile"]["active"]["note"], "Tắt BC05");
    assert_eq!(saved["reconcile"]["history"].as_array().unwrap().len(), 2);

    invoke(&webview, "import_invoice_detail", json!({ "path": path })).unwrap();
    let run = invoke(&webview, "run_audit", json!({ "date": "2026-12-03" })).unwrap();
    assert_eq!(run["reconcileProfileVersion"], 2);

    let error = invoke(
        &webview,
        "save_mapping",
        json!({ "kind": "RETURNS", "definition": {}, "note": null }),
    )
    .unwrap_err();
    assert_eq!(error["code"], "INVALID_INPUT");
}

/// Turns the diagram the Workflow tab reads back into a stored definition.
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
fn a_workflow_is_edited_saved_as_draft_and_activated_through_ipc() {
    let dir = tempfile::tempdir().unwrap();
    let (_app, webview) = app(dir.path());
    let key = "daily-audit-ledger";

    // WF-040: the editor reads the closed catalog with typed ports.
    let catalog = invoke(&webview, "get_workflow_catalog", json!({})).unwrap();
    let reconcile = catalog["nodes"]
        .as_array()
        .unwrap()
        .iter()
        .find(|n| n["kind"] == "rule.bc_reconcile")
        .unwrap_or_else(|| panic!("{catalog}"));
    assert!(reconcile["inputs"].as_array().is_some_and(|p| p.len() == 2));
    assert!(
        catalog["dataTypes"]
            .as_array()
            .is_some_and(|t| !t.is_empty())
    );
    assert_eq!(catalog["sourceCodes"]["INVOICE_DETAIL"], "HDCT");

    let graph = invoke(&webview, "get_workflow_graph", json!({ "key": key })).unwrap();
    let mut definition = definition_of(&graph);
    let problems = invoke(
        &webview,
        "check_workflow",
        json!({ "key": key, "definition": definition }),
    )
    .unwrap();
    assert_eq!(problems, json!([]));

    // Unchanged → refused; a moved step and a new name → a new draft.
    let error = invoke(
        &webview,
        "save_workflow_draft",
        json!({ "key": key, "definition": definition }),
    )
    .unwrap_err();
    assert_eq!(error["code"], "WORKFLOW_UNCHANGED");
    definition["name"] = json!("Đối soát ngày (sửa)");
    definition["nodes"][0]["position"] = json!({ "x": 40, "y": 40 });
    let version = invoke(
        &webview,
        "save_workflow_draft",
        json!({ "key": key, "definition": definition, "note": "  Dời bước  " }),
    )
    .unwrap();
    assert_eq!(version, 2);
    let workflows = invoke(&webview, "list_workflows", json!({})).unwrap();
    assert_eq!(workflows[0]["activeVersion"], 1, "a draft does not run");

    // A ledger workflow may not read files: refused with a located problem.
    let mut broken = definition.clone();
    broken["nodes"][0]["type"] = json!("trigger.folder");
    let problems = invoke(
        &webview,
        "check_workflow",
        json!({ "key": key, "definition": broken }),
    )
    .unwrap();
    assert!(
        problems
            .as_array()
            .unwrap()
            .iter()
            .any(|p| p["code"] == "WORKFLOW_LEDGER_TRIGGER" && p["node"].is_string()),
        "{problems}"
    );
    let error = invoke(
        &webview,
        "save_workflow_draft",
        json!({ "key": key, "definition": broken }),
    )
    .unwrap_err();
    assert_eq!(error["code"], "WORKFLOW_INVALID");

    // WF-020/041: activating the draft retires v1 and renames the workflow.
    invoke(
        &webview,
        "activate_workflow_version",
        json!({ "key": key, "version": 2, "note": "Dùng bản sửa" }),
    )
    .unwrap();
    let workflows = invoke(&webview, "list_workflows", json!({})).unwrap();
    let ledger = workflows
        .as_array()
        .unwrap()
        .iter()
        .find(|w| w["key"] == key)
        .unwrap();
    assert_eq!(ledger["activeVersion"], 2);
    assert_eq!(ledger["name"], "Đối soát ngày (sửa)");
    let error = invoke(
        &webview,
        "activate_workflow_version",
        json!({ "key": key, "version": 9 }),
    )
    .unwrap_err();
    assert_eq!(error["code"], "WORKFLOW_VERSION_NOT_FOUND");
}

#[test]
fn the_header_row_of_a_workbook_is_read_without_data_values() {
    let dir = tempfile::tempdir().expect("temp dir");
    let (_app, webview) = app(dir.path());
    let files = tempfile::tempdir().expect("files dir");
    let path = invoice_workbook(files.path(), "HOA DON NGAY 3.12.26.xlsx");

    let headers = invoke(&webview, "read_workbook_headers", json!({ "path": path })).unwrap();
    assert_eq!(headers["fileName"], "HOA DON NGAY 3.12.26.xlsx");
    assert_eq!(headers["headerRow"], 1);
    assert_eq!(
        headers["columns"][0],
        json!({ "column": "A", "label": "Mã hóa đơn" })
    );
    assert_eq!(headers["columns"].as_array().map(Vec::len), Some(5));
    assert!(
        !headers.to_string().contains("HD1"),
        "no data value: {headers}"
    );

    let missing = invoke(
        &webview,
        "read_workbook_headers",
        json!({ "path": files.path().join("none.xlsx") }),
    )
    .unwrap_err();
    assert!(
        missing.to_string().contains("Không đọc được tệp"),
        "{missing}"
    );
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
fn an_excel_file_schema_is_saved_as_versioned_drafts_through_ipc() {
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
            ],
            "group_key": ["invoice"]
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
    assert_eq!(second["version"], 2);

    let list = invoke(&webview, "list_source_schemas", json!({})).unwrap();
    assert_eq!(list.as_array().map(Vec::len), Some(1));
    assert_eq!(list[0]["version"], 2);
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
            { "key": "total", "label": "Tổng tiền hàng", "type": "MONEY", "group_value": true }
        ],
        "group_key": ["invoice"]
    });
    let right_schema = json!({
        "name": "Báo cáo", "code": "BC",
        "sheet": { "kind": "FIRST" },
        "layout": { "kind": "POSITION", "first_data_row": 3 },
        "columns": [
            { "key": "code", "letter": "B", "type": "CODE", "required": true },
            { "key": "amount", "letter": "C", "type": "MONEY" }
        ],
        "group_key": []
    });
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
            "left": { "path": left_path, "schema": left_schema },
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
            "left": { "path": left_path, "schema": left_schema },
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
            { "key": "total", "label": "Tổng tiền hàng", "type": "MONEY", "group_value": true }
        ],
        "group_key": ["invoice"]
    });
    let report_schema = json!({
        "name": "Báo cáo", "code": "BC",
        "sheet": { "kind": "FIRST" },
        "layout": { "kind": "POSITION", "first_data_row": 3 },
        "columns": [
            { "key": "code", "letter": "B", "type": "CODE", "required": true },
            { "key": "amount", "letter": "C", "type": "MONEY" }
        ],
        "group_key": []
    });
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
            "grain": { "kind": "ROW" },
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
            ("Dòng 2", "FULL_MATCH"),
            ("Dòng 3", "NO_MATCH"),
            ("Dòng 4", "NO_MATCH"),
            ("Dòng 5", "NO_MATCH"),
        ]
        .map(|(a, b)| (a.to_string(), b.to_string()))
    );

    // Q-3: the reconciliation table's columns, then a check on them.
    let columns = invoke(
        &webview,
        "reconcile_table_columns",
        json!({ "definition": reconcile_set, "leftSchema": lines_schema }),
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
                "left": { "path": left_path, "schema": lines_schema },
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
}

#[test]
fn a_workflow_with_excel_steps_runs_and_is_stored_from_a_draft_through_ipc() {
    let dir = tempfile::tempdir().unwrap();
    let (_app, webview) = app(dir.path());
    let (left_path, _) = reconcile_workbooks(dir.path());

    let schema = json!({
        "name": "Hóa đơn chi tiết", "code": "HDCT",
        "sheet": { "kind": "FIRST" },
        "layout": { "kind": "HEADER", "header_row": null },
        "columns": [
            { "key": "invoice", "label": "Mã hóa đơn", "type": "CODE", "required": true },
            { "key": "item", "label": "Tên hàng", "type": "TEXT" }
        ],
        "group_key": []
    });
    invoke(
        &webview,
        "save_source_schema",
        json!({ "key": "hdct", "definition": schema, "reason": null }),
    )
    .unwrap();
    let criteria = json!({
        "name": "Có áo",
        "grain": { "kind": "ROW" },
        "criteria": [{ "id": "c1", "column": "item", "test": { "op": "CONTAINS_KEYWORD", "keywords": ["áo"] } }],
        "combination": { "kind": "EXPRESSION", "expr": { "op": "CRITERION", "id": "c1" } },
        "severity": { "FULL_MATCH": "WARNING" },
        "message": "Cần xác minh với chứng từ nguồn"
    });
    invoke(
        &webview,
        "save_criteria_set",
        json!({ "key": "ao", "definition": criteria, "reason": null }),
    )
    .unwrap();
    invoke(&webview, "list_workflows", json!({})).unwrap();
    let workflow = json!({
        "schema_version": 1,
        "name": "Kiểm tra tệp",
        "nodes": [
            { "id": "start", "type": "trigger.manual", "params": {} },
            { "id": "lines", "type": "source.excel", "params": { "schema": "hdct", "schema_version": 1 } },
            { "id": "check", "type": "check.criteria", "params": { "criteria": "ao", "criteria_version": 1 } },
            { "id": "save", "type": "output.store_run", "params": {} }
        ],
        "edges": [
            { "from": { "node": "start", "port": "start" }, "to": { "node": "lines", "port": "start" } },
            { "from": { "node": "lines", "port": "table" }, "to": { "node": "check", "port": "table" } },
            { "from": { "node": "check", "port": "findings" }, "to": { "node": "save", "port": "findings" } }
        ]
    });
    let version = invoke(
        &webview,
        "save_workflow_draft",
        json!({ "key": "daily-audit-files", "definition": workflow }),
    )
    .unwrap();

    let run = invoke(
        &webview,
        "run_workflow_from_editor",
        json!({
            "key": "daily-audit-files", "version": version, "date": "2026-12-03",
            "files": { "lines": left_path }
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
    assert_eq!(findings[0]["record"], "Dòng 2");
    assert_eq!(findings[0]["sources"][0]["fileName"], "hdct.xlsx");
    assert_eq!(findings[0]["sources"][0]["rows"], json!([2]));

    let bad_date = invoke(
        &webview,
        "run_workflow_from_editor",
        json!({ "key": "daily-audit-files", "version": version, "date": "3/12", "files": {} }),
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
        ],
        "group_key": []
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
            "files": { "hdct": lines, "bc": report }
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
        let table = invoke(
            &webview,
            "preview_reconcile",
            json!({
                "left": { "path": lines, "schema": seed["source_schemas"]["hdct_theo_don"] },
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
                "left": { "path": lines, "schema": seed["source_schemas"]["hdct_theo_don"] },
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
    let version = invoke(
        &webview,
        "save_workflow_draft",
        json!({ "key": key, "definition": definition, "note": reason }),
    )
    .unwrap();
    eprintln!(
        "workflow {key} v{version}: reconcile v{}, check v{}",
        set["version"], check["version"]
    );
}
