//! Sending a copy of a workflow to another account through the Worker, and
//! receiving one (CR-040). Packages and tickets are never logged; the network
//! is never called while the database is locked.

use audit_core::definition_store::DefinitionError;
use audit_core::workflow_copy::{self, CopyError, SameName, TextGroup};
use audit_core::workflow_store::WorkflowStoreError;
use audit_infrastructure::license_store;
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use tauri::AppHandle;

use crate::AppState;
use crate::commands::CommandError;
use crate::license_client::{Http, ReqwestHttp, blocking};

fn err(code: &'static str, message: &str) -> CommandError {
    CommandError {
        code,
        message: message.to_string(),
    }
}

fn copy_error(error: &CopyError) -> CommandError {
    if let CopyError::Workflow(WorkflowStoreError::Sqlite(inner))
    | CopyError::Definition(DefinitionError::Sqlite(inner)) = error
    {
        return CommandError::database("Không đọc hay lưu được quy trình", inner);
    }
    CommandError {
        code: error.code(),
        message: error.to_string(),
    }
}

/// The Worker's error as a stable code and a message for the user.
fn server_error(status: u16, body: &str) -> CommandError {
    let code = serde_json::from_str::<Value>(body)
        .ok()
        .and_then(|v| v["code"].as_str().map(str::to_owned));
    match code.as_deref() {
        Some("LOGIN_FAILED") => err(
            "LOGIN_FAILED",
            "Phiên đăng nhập đã hết hạn. Mở lại Sổ Cái từ PortableSoftwareHub.",
        ),
        Some("ACCOUNT_BLOCKED") => err(
            "ACCOUNT_BLOCKED",
            "Tài khoản đang bị chặn. Vui lòng liên hệ quản trị.",
        ),
        Some("FORBIDDEN") => err(
            "PERMISSION_DENIED",
            "Tài khoản hiện tại không có quyền thực hiện thao tác này.",
        ),
        Some("SHARING_OFF") => err(
            "SHARING_OFF",
            "Bật “Cho phép chia sẻ quy trình” để gửi và nhận quy trình.",
        ),
        Some("RECIPIENT_NOT_FOUND") => err(
            "RECIPIENT_NOT_FOUND",
            "Không có mã nhận này. Kiểm tra lại mã, hoặc nhờ người nhận bật “Cho phép chia sẻ quy trình”.",
        ),
        Some("RECIPIENT_SELF") => err("RECIPIENT_SELF", "Đây là mã nhận của chính bạn."),
        Some("RECIPIENT_UNAVAILABLE") => err(
            "RECIPIENT_UNAVAILABLE",
            "Tài khoản này hiện không nhận được quy trình.",
        ),
        Some("INBOX_FULL") => err(
            "INBOX_FULL",
            "Hộp nhận của người này đã đầy. Nhờ họ nhận hoặc bỏ qua bớt rồi gửi lại.",
        ),
        Some("COPY_TOO_LARGE") => copy_error(&CopyError::TooLarge),
        Some("NOT_FOUND") => err(
            "TRANSFER_NOT_FOUND",
            "Mục này không còn. Có thể đã được nhận, bỏ qua hoặc hết hạn.",
        ),
        Some("BAD_REQUEST" | "TRANSFER_CONFLICT") => err(
            "TRANSFER_REJECTED",
            "Máy chủ không nhận yêu cầu này. Nếu tên quy trình có biểu tượng cảm xúc, đổi tên rồi gửi lại.",
        ),
        _ => {
            log::warn!("transfer call failed: status={status}");
            unreachable_server()
        }
    }
}

fn unreachable_server() -> CommandError {
    err(
        "NETWORK_UNAVAILABLE",
        "Không kết nối được máy chủ. Vui lòng kiểm tra mạng và thử lại.",
    )
}

/// The stored ticket of `account`: the one the gate just checked.
fn ticket(state: &AppState, account: &str) -> Result<String, CommandError> {
    let db = state.database.lock().map_err(|_| CommandError::busy())?;
    license_store::load_ticket(&db.conn)
        .map_err(|error| CommandError::database("Không đọc được giấy phép", &error))?
        .filter(|stored| stored.account_id == account)
        .map(|stored| stored.ticket)
        .ok_or_else(|| {
            err(
                "LICENSE_REQUIRED",
                "Cần đăng nhập để sử dụng chức năng này.",
            )
        })
}

fn call<T: for<'de> Deserialize<'de>>(
    http: &dyn Http,
    ticket: &str,
    path: &str,
    mut body: Value,
) -> Result<T, CommandError> {
    body["ticket"] = json!(ticket);
    let reply = http
        .post(&format!("/v1/transfers/{path}"), &body)
        .map_err(|_| unreachable_server())?;
    if reply.status != 200 {
        return Err(server_error(reply.status, &reply.body));
    }
    serde_json::from_str(&reply.body).map_err(|_| unreachable_server())
}

#[derive(Debug, Serialize, Deserialize)]
pub struct SharingView {
    pub enabled: bool,
    /// The account's receive code; `None` while sharing is off.
    pub code: Option<String>,
}

#[derive(Debug, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct RecipientView {
    pub display_name: String,
    pub code: String,
}

#[derive(Debug, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ReceivedView {
    pub id: String,
    pub name: String,
    pub sender_name: String,
    pub created_at: String,
}

#[derive(Debug, Serialize)]
pub struct CopyPreview {
    /// Of the package shown; sending refuses anything else.
    pub sha256: String,
    pub groups: Vec<TextGroup>,
}

#[derive(Deserialize)]
struct Inbox {
    transfers: Vec<ReceivedView>,
}

#[derive(Deserialize)]
struct Received {
    package: Value,
}

fn packed(state: &AppState, key: &str, version: i64) -> Result<(Value, String), CommandError> {
    let db = state.database.lock().map_err(|_| CommandError::busy())?;
    let package =
        workflow_copy::pack(&db.conn, key, version).map_err(|error| copy_error(&error))?;
    let sha256 = workflow_copy::sha256(&package);
    Ok((package, sha256))
}

struct Sending<'a> {
    id: &'a str,
    key: &'a str,
    version: i64,
    sha256: &'a str,
    code: &'a str,
}

fn send_with(
    http: &dyn Http,
    state: &AppState,
    account: &str,
    sending: &Sending<'_>,
) -> Result<(), CommandError> {
    let ticket = ticket(state, account)?;
    let (package, sha256) = packed(state, sending.key, sending.version)?;
    if sha256 != sending.sha256 {
        return Err(err(
            "COPY_CHANGED",
            "Quy trình vừa thay đổi. Đóng hộp này, mở lại và soát nội dung trước khi gửi.",
        ));
    }
    let body = json!({
        "id": sending.id,
        "code": sending.code,
        "name": package["workflow"]["name"],
        "package": package,
    });
    call::<Value>(http, &ticket, "send", body)?;
    Ok(())
}

/// What the user chose for a workflow of the same name (CR-045).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum SameNameChoice {
    Ask,
    New,
    Replace,
}

/// Stores the copy first, then tells the server. If that last call fails the
/// item stays in the inbox, and receiving it again makes no second copy.
fn receive_with(
    http: &dyn Http,
    state: &AppState,
    account: &str,
    id: &str,
    on_same_name: SameName,
) -> Result<String, CommandError> {
    let ticket = ticket(state, account)?;
    let received: Received = call(http, &ticket, "get", json!({ "id": id }))?;
    let key = {
        let mut db = state.database.lock().map_err(|_| CommandError::busy())?;
        workflow_copy::receive(&mut db.conn, account, id, &received.package, on_same_name)
            .map_err(|error| copy_error(&error))?
    };
    if let Err(error) = call::<Value>(http, &ticket, "done", json!({ "id": id })) {
        log::warn!("received workflow not removed: code={}", error.code);
    }
    Ok(key)
}

/// Reads the switch "Cho phép chia sẻ quy trình"; sets it when `enabled` is given.
#[tauri::command]
pub async fn sharing_settings<R: tauri::Runtime>(
    app: AppHandle<R>,
    enabled: Option<bool>,
) -> Result<SharingView, CommandError> {
    blocking(app, move |state| {
        let account = crate::license_gate::require(state, licensing::Perm::WorkflowView)?;
        let body = enabled.map_or_else(|| json!({}), |on| json!({ "enabled": on }));
        call(&ReqwestHttp, &ticket(state, &account)?, "settings", body)
    })
    .await
}

/// Every text a copy of this version would carry, for the sender to read.
#[tauri::command]
pub async fn prepare_workflow_copy<R: tauri::Runtime>(
    app: AppHandle<R>,
    key: String,
    version: i64,
) -> Result<CopyPreview, CommandError> {
    blocking(app, move |state| {
        crate::license_gate::require(state, licensing::Perm::WorkflowEdit)?;
        let (package, sha256) = packed(state, &key, version)?;
        Ok(CopyPreview {
            sha256,
            groups: workflow_copy::texts(&package),
        })
    })
    .await
}

#[tauri::command]
pub async fn find_recipient<R: tauri::Runtime>(
    app: AppHandle<R>,
    code: String,
) -> Result<RecipientView, CommandError> {
    blocking(app, move |state| {
        let account = crate::license_gate::require(state, licensing::Perm::WorkflowEdit)?;
        let body = json!({ "code": code });
        call(&ReqwestHttp, &ticket(state, &account)?, "find", body)
    })
    .await
}

/// `id` names this sending: sent again after a timeout, it arrives once.
#[tauri::command]
pub async fn send_workflow_copy<R: tauri::Runtime>(
    app: AppHandle<R>,
    id: String,
    key: String,
    version: i64,
    sha256: String,
    code: String,
) -> Result<(), CommandError> {
    blocking(app, move |state| {
        let account = crate::license_gate::require(state, licensing::Perm::WorkflowEdit)?;
        let sending = Sending {
            id: &id,
            key: &key,
            version,
            sha256: &sha256,
            code: &code,
        };
        send_with(&ReqwestHttp, state, &account, &sending)
    })
    .await
}

#[tauri::command]
pub async fn list_received_workflows<R: tauri::Runtime>(
    app: AppHandle<R>,
) -> Result<Vec<ReceivedView>, CommandError> {
    blocking(app, |state| {
        let account = crate::license_gate::require(state, licensing::Perm::WorkflowRun)?;
        let inbox: Inbox = call(&ReqwestHttp, &ticket(state, &account)?, "inbox", json!({}))?;
        Ok(inbox.transfers)
    })
    .await
}

/// "Nhận": returns the key of the new workflow, or of the one written over.
/// `ask` answers `WORKFLOW_NAME_TAKEN` when the name is in use.
#[tauri::command]
pub async fn receive_workflow<R: tauri::Runtime>(
    app: AppHandle<R>,
    id: String,
    on_same_name: SameNameChoice,
) -> Result<String, CommandError> {
    blocking(app, move |state| {
        let account = crate::license_gate::require(state, licensing::Perm::WorkflowRun)?;
        let on_same_name = match on_same_name {
            SameNameChoice::Ask => SameName::Ask,
            SameNameChoice::New => SameName::New,
            // Without this right only a workflow the account made is written over.
            SameNameChoice::Replace => SameName::Replace {
                may_edit: crate::license_gate::require(state, licensing::Perm::WorkflowEdit)
                    .is_ok(),
            },
        };
        receive_with(&ReqwestHttp, state, &account, &id, on_same_name)
    })
    .await
}

/// "Bỏ qua".
#[tauri::command]
pub async fn dismiss_received_workflow<R: tauri::Runtime>(
    app: AppHandle<R>,
    id: String,
) -> Result<(), CommandError> {
    blocking(app, move |state| {
        let account = crate::license_gate::require(state, licensing::Perm::WorkflowRun)?;
        let body = json!({ "id": id });
        call::<Value>(&ReqwestHttp, &ticket(state, &account)?, "done", body)?;
        Ok(())
    })
    .await
}

#[cfg(test)]
mod tests {
    use std::collections::BTreeMap;
    use std::sync::Mutex;

    use audit_core::definition_store::{self, DefinitionKind};
    use audit_core::workflow_store::{create_workflow, list_workflows};
    use audit_infrastructure::license_store::{Install, TicketSource, install_ticket};
    use chrono::Utc;

    use super::*;
    use crate::db::Database;
    use crate::license_client::{NetError, Reply};

    /// One stored package; answers as the Worker does and keeps what was sent.
    #[derive(Default)]
    struct Server {
        calls: Mutex<Vec<(String, Value)>>,
        held: Mutex<BTreeMap<String, Value>>,
        fail: Option<(&'static str, Option<(u16, &'static str)>)>,
    }

    impl Http for Server {
        fn post(&self, path: &str, body: &Value) -> Result<Reply, NetError> {
            self.calls.lock().unwrap().push((path.into(), body.clone()));
            let reply = |status, body: Value| Reply {
                status,
                body: body.to_string(),
                date: None,
            };
            let step = path.rsplit('/').next().unwrap();
            if let Some((at, answer)) = self.fail
                && at == step
            {
                return answer
                    .map(|(status, code)| reply(status, json!({ "code": code })))
                    .ok_or(NetError);
            }
            let mut held = self.held.lock().unwrap();
            let id = body["id"].as_str().unwrap_or_default().to_string();
            Ok(match step {
                "send" => {
                    held.insert(id.clone(), body["package"].clone());
                    reply(200, json!({ "id": id }))
                }
                "get" => held.get(&id).map_or_else(
                    || reply(404, json!({ "code": "NOT_FOUND" })),
                    |package| reply(200, json!({ "id": id, "package": package })),
                ),
                "done" => {
                    held.remove(&id);
                    reply(200, json!({}))
                }
                other => panic!("{other}"),
            })
        }
    }

    fn state(account: &str) -> (tempfile::TempDir, AppState) {
        let dir = tempfile::tempdir().unwrap();
        let db = Database::open(dir.path().join("a.sqlite")).unwrap();
        install_ticket(
            &db.conn,
            &Install {
                ticket: &format!("ticket-{account}"),
                account_id: account,
                source: TicketSource::Login,
                now: Utc::now(),
                issued_at: Utc::now(),
                server: false,
                expected_prior: None,
            },
        )
        .unwrap_or_else(|_| panic!("ticket not stored"));
        (dir, AppState::new(db, None))
    }

    fn sender() -> (tempfile::TempDir, AppState, String) {
        let (dir, state) = state("a");
        let key = {
            let mut db = state.database.lock().unwrap();
            let schema = json!({
                "name": "Báo cáo", "code": "BC", "sheet": { "kind": "FIRST" },
                "layout": { "kind": "POSITION", "first_data_row": 3 },
                "columns": [{ "key": "code", "letter": "B", "type": "CODE" }]
            });
            let kind = DefinitionKind::SourceSchema;
            definition_store::save_draft(&mut db.conn, "a", kind, "bc", &schema, None).unwrap();
            let workflow = json!({
                "schema_version": 1, "name": "x",
                "nodes": [
                    { "id": "start", "type": "trigger.manual" },
                    { "id": "bc", "type": "source.excel", "params": { "schema": "bc" } }
                ],
                "edges": [{ "from": { "node": "start", "port": "start" }, "to": { "node": "bc", "port": "start" } }]
            });
            create_workflow(&db.conn, "a", "Đối soát ngày", &workflow.to_string()).unwrap()
        };
        (dir, state, key)
    }

    fn send(server: &Server, state: &AppState, key: &str) -> Result<(), CommandError> {
        let (_, sha256) = packed(state, key, 1)?;
        let sending = Sending {
            id: "t1",
            key,
            version: 1,
            sha256: &sha256,
            code: "K7M2-9QXP",
        };
        send_with(server, state, "a", &sending)
    }

    fn receive(server: &Server, state: &AppState) -> Result<String, CommandError> {
        receive_with(server, state, "b", "t1", SameName::Ask)
    }

    fn names(state: &AppState) -> Vec<String> {
        let db = state.database.lock().unwrap();
        list_workflows(&db.conn)
            .unwrap()
            .into_iter()
            .map(|w| w.name)
            .collect()
    }

    #[test]
    fn a_copy_goes_from_one_machine_to_another_and_leaves_the_server() {
        let server = Server::default();
        let (_a, a, key) = sender();
        let (_b, b) = state("b");
        send(&server, &a, &key).unwrap();
        receive(&server, &b).unwrap();
        assert_eq!(names(&b), ["Đối soát ngày"]);
        assert!(server.held.lock().unwrap().is_empty());
        let calls = server.calls.lock().unwrap();
        assert_eq!(calls[0].1["name"], "Đối soát ngày");
        assert_eq!(calls[0].1["code"], "K7M2-9QXP");
        assert_eq!(calls[0].1["ticket"], "ticket-a");
        assert!(!calls[0].1["package"].to_string().contains("ticket-a"));
        assert!(
            calls[1..]
                .iter()
                .all(|(_, body)| body["ticket"] == "ticket-b")
        );
    }

    #[test]
    fn a_taken_name_waits_on_the_server_until_the_user_chooses() {
        let server = Server::default();
        let (_a, a, key) = sender();
        let (_b, b) = state("b");
        send(&server, &a, &key).unwrap();
        let package = server.held.lock().unwrap()["t1"].clone();
        let mine = receive(&server, &b).unwrap();

        server.held.lock().unwrap().insert("t2".into(), package);
        let error = receive_with(&server, &b, "b", "t2", SameName::Ask).unwrap_err();
        assert_eq!(error.code, "WORKFLOW_NAME_TAKEN");
        assert_eq!(server.held.lock().unwrap().len(), 1);
        let replace = SameName::Replace { may_edit: false };
        let got = receive_with(&server, &b, "b", "t2", replace).unwrap();
        assert_eq!(got, mine);
        assert_eq!(names(&b), ["Đối soát ngày"]);
        assert!(server.held.lock().unwrap().is_empty());
    }

    #[test]
    fn a_lost_removal_makes_no_second_copy() {
        let mut server = Server::default();
        let (_a, a, key) = sender();
        let (_b, b) = state("b");
        send(&server, &a, &key).unwrap();
        server.fail = Some(("done", None));
        let first = receive(&server, &b).unwrap();
        server.fail = None;
        assert_eq!(receive(&server, &b).unwrap(), first);
        assert_eq!(names(&b).len(), 1);
        assert!(server.held.lock().unwrap().is_empty());
    }

    #[test]
    fn a_full_disk_while_receiving_leaves_the_item_to_try_again() {
        let server = Server::default();
        let (_a, a, key) = sender();
        let (_b, b) = state("b");
        send(&server, &a, &key).unwrap();
        b.database
            .lock()
            .unwrap()
            .conn
            .execute_batch(
                "CREATE TRIGGER stop BEFORE INSERT ON config_definition
                 BEGIN SELECT RAISE(ABORT, 'disk full'); END;",
            )
            .unwrap();
        let error = receive(&server, &b).unwrap_err();
        assert_eq!(error.code, "DATABASE_ERROR");
        assert!(names(&b).is_empty());
        assert_eq!(server.held.lock().unwrap().len(), 1);
    }

    #[test]
    fn a_refused_package_stays_on_the_server() {
        let server = Server::default();
        let (_b, b) = state("b");
        let package = json!({ "format": "acc-soft.workflow-copy/2" });
        server.held.lock().unwrap().insert("t1".into(), package);
        let error = receive(&server, &b).unwrap_err();
        assert_eq!(error.code, "COPY_FORMAT_UNSUPPORTED");
        assert_eq!(server.held.lock().unwrap().len(), 1);
        assert!(names(&b).is_empty());
    }

    #[test]
    fn only_what_the_sender_read_is_sent() {
        let server = Server::default();
        let (_a, a, key) = sender();
        let sending = Sending {
            id: "t1",
            key: &key,
            version: 1,
            sha256: "0",
            code: "K7M2-9QXP",
        };
        let error = send_with(&server, &a, "a", &sending).unwrap_err();
        assert_eq!(error.code, "COPY_CHANGED");
        assert!(server.calls.lock().unwrap().is_empty());
    }

    #[test]
    fn a_ticket_of_another_account_is_not_used() {
        let server = Server::default();
        let (_a, a, _) = sender();
        let error = receive_with(&server, &a, "someone-else", "t1", SameName::Ask).unwrap_err();
        assert_eq!(error.code, "LICENSE_REQUIRED");
        assert!(server.calls.lock().unwrap().is_empty());
    }

    #[test]
    fn server_errors_become_stable_codes() {
        let (_a, a, key) = sender();
        for (answer, code) in [
            (None, "NETWORK_UNAVAILABLE"),
            (Some((500, "INTERNAL")), "NETWORK_UNAVAILABLE"),
            (Some((401, "LOGIN_FAILED")), "LOGIN_FAILED"),
            (Some((403, "ACCOUNT_BLOCKED")), "ACCOUNT_BLOCKED"),
            (Some((403, "FORBIDDEN")), "PERMISSION_DENIED"),
            (Some((403, "SHARING_OFF")), "SHARING_OFF"),
            (Some((404, "RECIPIENT_NOT_FOUND")), "RECIPIENT_NOT_FOUND"),
            (Some((409, "RECIPIENT_SELF")), "RECIPIENT_SELF"),
            (
                Some((409, "RECIPIENT_UNAVAILABLE")),
                "RECIPIENT_UNAVAILABLE",
            ),
            (Some((409, "INBOX_FULL")), "INBOX_FULL"),
            (Some((413, "COPY_TOO_LARGE")), "COPY_TOO_LARGE"),
            (Some((400, "BAD_REQUEST")), "TRANSFER_REJECTED"),
            (Some((409, "TRANSFER_CONFLICT")), "TRANSFER_REJECTED"),
        ] {
            let server = Server {
                fail: Some(("send", answer)),
                ..Server::default()
            };
            assert_eq!(send(&server, &a, &key).unwrap_err().code, code);
        }
    }
}
