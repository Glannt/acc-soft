//! Sign-in, ticket refresh and the PSH inbox (CR-020, LIC-007).
//!
//! Talks to the licensing Worker over HTTPS through the [`Http`] trait so tests
//! never touch the network. Passwords live only in the `license_login` call and
//! are never logged or stored; tickets are never logged.

use std::fs;
use std::path::Path;
use std::time::Duration as StdDuration;

use audit_infrastructure::license_store::{self, TicketSource};
use chrono::{DateTime, Utc};
use licensing::{LicensingError, Mode, ReadOnlyReason, Session};
use serde::Serialize;
use serde_json::{Value, json};
use tauri::{AppHandle, Manager, State};

use crate::AppState;
use crate::commands::CommandError;
use crate::license_gate;

const WORKER_URL: &str = "https://portal-worker.tongnguyenthanhdo.workers.dev";
const INBOX_MAX_BYTES: u64 = 64 * 1024;
/// Chosen here (ADR-015 leaves the period open).
const REFRESH_EVERY: StdDuration = StdDuration::from_secs(6 * 60 * 60);

// ---------------------------------------------------------------- transport

pub struct Reply {
    pub status: u16,
    pub body: String,
    /// HTTP `Date` response header, when present and parsable.
    pub date: Option<DateTime<Utc>>,
}

#[derive(Debug)]
pub struct NetError;

pub trait Http: Send + Sync {
    /// # Errors
    ///
    /// `NetError` when no HTTP reply was obtained (DNS, TLS, timeout, redirect...).
    fn post(&self, path: &str, body: &Value) -> Result<Reply, NetError>;
}

type Verify = dyn Fn(&str, DateTime<Utc>) -> Result<Session, LicensingError> + Send + Sync;

fn verify_embedded(ticket: &str, now: DateTime<Utc>) -> Result<Session, LicensingError> {
    licensing::session_from_ticket(ticket, now, false)
}

pub struct ReqwestHttp;

impl Http for ReqwestHttp {
    fn post(&self, path: &str, body: &Value) -> Result<Reply, NetError> {
        let client = reqwest::blocking::Client::builder()
            .timeout(StdDuration::from_secs(10))
            .redirect(reqwest::redirect::Policy::none())
            .https_only(true)
            .build()
            .map_err(|_| NetError)?;
        let response = client
            .post(format!("{WORKER_URL}{path}"))
            .json(body)
            .send()
            .map_err(|_| NetError)?;
        let status = response.status().as_u16();
        let date = response
            .headers()
            .get(reqwest::header::DATE)
            .and_then(|v| v.to_str().ok())
            .and_then(|v| DateTime::parse_from_rfc2822(v).ok())
            .map(|d| d.with_timezone(&Utc));
        let body = response.text().map_err(|_| NetError)?;
        Ok(Reply { status, body, date })
    }
}

// -------------------------------------------------------------------- views

#[derive(Debug, Serialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct LicenseView {
    pub signed_in: bool,
    pub account_id: Option<String>,
    pub display_name: Option<String>,
    pub perms: Vec<String>,
    pub expires_at: Option<String>,
    /// `FULL` or `READ_ONLY`; `None` while signed out.
    pub mode: Option<&'static str>,
    pub reason: Option<&'static str>,
}

fn to_view(session: Option<&Session>) -> LicenseView {
    let Some(s) = session else {
        return LicenseView {
            signed_in: false,
            account_id: None,
            display_name: None,
            perms: Vec::new(),
            expires_at: None,
            mode: None,
            reason: None,
        };
    };
    let (mode, reason) = match s.mode {
        Mode::Full => ("FULL", None),
        Mode::ReadOnly(r) => (
            "READ_ONLY",
            Some(match r {
                ReadOnlyReason::Expired => "EXPIRED",
                ReadOnlyReason::Blocked => "BLOCKED",
                ReadOnlyReason::ClockRollback => "CLOCK_ROLLBACK",
            }),
        ),
    };
    LicenseView {
        signed_in: true,
        account_id: Some(s.account_id.clone()),
        display_name: Some(s.display_name.clone()),
        perms: s.perms.iter().map(|p| p.code().to_string()).collect(),
        expires_at: Some(
            s.expires_at
                .to_rfc3339_opts(chrono::SecondsFormat::Secs, true),
        ),
        mode: Some(mode),
        reason,
    }
}

fn view(state: &AppState) -> Result<LicenseView, CommandError> {
    Ok(to_view(license_gate::current_session(state)?.as_ref()))
}

// ------------------------------------------------------------------- errors

fn err(code: &'static str, message: &str) -> CommandError {
    CommandError {
        code,
        message: message.to_string(),
    }
}

fn network_unavailable() -> CommandError {
    err(
        "NETWORK_UNAVAILABLE",
        "Không kết nối được máy chủ giấy phép. Vui lòng kiểm tra mạng và thử lại.",
    )
}

fn login_error(reply: &Reply) -> CommandError {
    let code = serde_json::from_str::<Value>(&reply.body)
        .ok()
        .and_then(|v| v["code"].as_str().map(str::to_owned));
    let code = match (code.as_deref(), reply.status) {
        (Some("LOGIN_LOCKED"), _) | (None, 429) => "LOGIN_LOCKED",
        (Some("ACCOUNT_BLOCKED"), _) | (None, 403) => "ACCOUNT_BLOCKED",
        (Some("LOGIN_FAILED" | "BAD_REQUEST"), _) | (None, 400 | 401) => "LOGIN_FAILED",
        _ => return network_unavailable(),
    };
    match code {
        "LOGIN_LOCKED" => err(
            code,
            "Đăng nhập tạm thời bị khóa do nhập sai nhiều lần. Vui lòng thử lại sau.",
        ),
        "ACCOUNT_BLOCKED" => err(code, "Tài khoản đang bị chặn. Vui lòng liên hệ quản trị."),
        _ => err(code, "Tên đăng nhập hoặc mật khẩu không đúng."),
    }
}

fn busy_or_db(error: &rusqlite::Error) -> CommandError {
    CommandError::database("Không ghi được giấy phép", error)
}

// -------------------------------------------------------------------- state

fn trusted_now(state: &AppState) -> DateTime<Utc> {
    let wm = state.watermark.lock().map_or_else(|_| Utc::now(), |w| *w);
    wm.max(Utc::now())
}

/// Writes the in-memory watermark to `license_clock` (sign-in, refresh, tick).
fn persist_watermark(state: &AppState) {
    let wm = trusted_now(state);
    if let Ok(db) = state.database.lock()
        && let Err(error) = license_store::observe_clock(&db.conn, wm)
    {
        log::error!("license clock not saved: {error}");
    }
}

/// Verifies and installs a ticket from the Worker: replaces the session,
/// persists the ticket and resets the clock watermark to the server's time.
fn apply_server_ticket(
    state: &AppState,
    verify: &Verify,
    ticket: &str,
    source: TicketSource,
    server_date: Option<DateTime<Utc>>,
) -> Result<(), CommandError> {
    let new_wm = server_date.unwrap_or_else(|| trusted_now(state));
    let session = verify(ticket, new_wm)?;
    {
        let db = state.database.lock().map_err(|_| CommandError::busy())?;
        license_store::save_ticket(&db.conn, ticket, &session.account_id, source, new_wm)
            .map_err(|e| busy_or_db(&e))?;
        license_store::reset_clock(&db.conn, new_wm).map_err(|e| busy_or_db(&e))?;
    }
    let mut current = state.session.lock().map_err(|_| unavailable())?;
    let mut wm = state.watermark.lock().map_err(|_| unavailable())?;
    *wm = new_wm;
    *current = Some(session);
    Ok(())
}

fn unavailable() -> CommandError {
    err(
        "LICENSE_STATE_UNAVAILABLE",
        "Không đọc được trạng thái giấy phép. Vui lòng khởi động lại ứng dụng.",
    )
}

fn ticket_of(reply: &Reply) -> Option<String> {
    serde_json::from_str::<Value>(&reply.body)
        .ok()?
        .get("ticket")?
        .as_str()
        .map(str::to_owned)
}

// ----------------------------------------------------------------- use cases

fn login_with(
    http: &dyn Http,
    verify: &Verify,
    state: &AppState,
    account_id: &str,
    password: &str,
) -> Result<LicenseView, CommandError> {
    let reply = http
        .post(
            "/v1/login",
            &json!({ "accountId": account_id, "password": password }),
        )
        .map_err(|_| network_unavailable())?;
    if reply.status != 200 {
        return Err(login_error(&reply));
    }
    let ticket = ticket_of(&reply).ok_or_else(network_unavailable)?;
    apply_server_ticket(state, verify, &ticket, TicketSource::Login, reply.date)?;
    persist_watermark(state);
    view(state)
}

#[derive(Debug, PartialEq, Eq)]
pub enum RefreshOutcome {
    Renewed,
    Blocked,
    /// Worker refused the ticket (idle too long); ticket kept, expiry will downgrade.
    Rejected,
    /// No reply or a server error; nothing changed.
    Offline,
    NoTicket,
}

impl RefreshOutcome {
    fn code(&self) -> &'static str {
        match self {
            Self::Renewed => "REFRESHED",
            Self::Blocked => "ACCOUNT_BLOCKED",
            Self::Rejected => "REFRESH_REJECTED",
            Self::Offline => "NETWORK_UNAVAILABLE",
            Self::NoTicket => "LICENSE_REQUIRED",
        }
    }
}

fn refresh_with(
    http: &dyn Http,
    verify: &Verify,
    state: &AppState,
) -> Result<RefreshOutcome, CommandError> {
    let stored = {
        let db = state.database.lock().map_err(|_| CommandError::busy())?;
        license_store::load_ticket(&db.conn).map_err(|e| busy_or_db(&e))?
    };
    let Some(stored) = stored else {
        return Ok(RefreshOutcome::NoTicket);
    };
    let Ok(reply) = http.post("/v1/refresh", &json!({ "ticket": stored.ticket })) else {
        return Ok(RefreshOutcome::Offline);
    };
    let outcome = match reply.status {
        200 => match ticket_of(&reply) {
            Some(ticket) => {
                apply_server_ticket(state, verify, &ticket, TicketSource::Refresh, reply.date)?;
                RefreshOutcome::Renewed
            }
            None => RefreshOutcome::Offline,
        },
        403 => {
            {
                let db = state.database.lock().map_err(|_| CommandError::busy())?;
                license_store::mark_blocked(&db.conn).map_err(|e| busy_or_db(&e))?;
            }
            let mut session = state.session.lock().map_err(|_| unavailable())?;
            if let Some(current) = session.as_mut() {
                current.mode = Mode::ReadOnly(ReadOnlyReason::Blocked);
                *current = licensing::force_read_only(current.clone(), ReadOnlyReason::Blocked);
            }
            RefreshOutcome::Blocked
        }
        401 => RefreshOutcome::Rejected,
        _ => RefreshOutcome::Offline,
    };
    persist_watermark(state);
    Ok(outcome)
}

fn logout_with(state: &AppState) -> Result<LicenseView, CommandError> {
    {
        let db = state.database.lock().map_err(|_| CommandError::busy())?;
        license_store::clear_ticket(&db.conn).map_err(|e| busy_or_db(&e))?;
    }
    *state.session.lock().map_err(|_| unavailable())? = None;
    persist_watermark(state);
    view(state)
}

// -------------------------------------------------------------------- inbox

#[derive(Debug, Default, PartialEq, Eq)]
pub struct InboxSummary {
    pub applied: usize,
    pub rejected: usize,
}

fn move_to(file: &Path, dir: &Path) {
    let Some(name) = file.file_name() else { return };
    let mut dest = dir.join(name);
    if dest.exists() {
        let stamp = Utc::now().timestamp_millis();
        dest = dir.join(format!("{stamp}-{}", name.to_string_lossy()));
    }
    if let Err(error) = fs::rename(file, &dest) {
        log::warn!("inbox file not moved: {error}");
    }
}

/// Reads tickets dropped by the PSH launcher. A valid `acc-soft` ticket newer
/// than the one in use replaces it (`source = INBOX`); anything else goes to
/// `rejected\` and the ticket in use is untouched. A `blocked` flag survives an
/// inbox ticket for the same account until a refresh succeeds.
fn process_inbox(state: &AppState, verify: &Verify, inbox: &Path) -> InboxSummary {
    let mut summary = InboxSummary::default();
    let processed = inbox.join("processed");
    let rejected = inbox.join("rejected");
    if fs::create_dir_all(&processed).is_err() || fs::create_dir_all(&rejected).is_err() {
        log::warn!("inbox folders not created");
        return summary;
    }
    let Ok(entries) = fs::read_dir(inbox) else {
        return summary;
    };
    let mut files: Vec<_> = entries
        .filter_map(Result::ok)
        .map(|e| e.path())
        .filter(|p| {
            // symlink_metadata: a link is not a regular file, so it is never followed.
            fs::symlink_metadata(p).is_ok_and(|m| m.file_type().is_file())
                && p.extension()
                    .and_then(|x| x.to_str())
                    .is_some_and(|x| x.eq_ignore_ascii_case("key") || x.eq_ignore_ascii_case("txt"))
        })
        .collect();
    files.sort();
    for file in files {
        let ok = fs::symlink_metadata(&file).is_ok_and(|m| m.len() <= INBOX_MAX_BYTES)
            && fs::read_to_string(&file)
                .is_ok_and(|text| install_inbox_ticket(state, verify, text.trim()));
        if ok {
            summary.applied += 1;
            move_to(&file, &processed);
        } else {
            summary.rejected += 1;
            move_to(&file, &rejected);
        }
    }
    log::info!(
        "inbox processed: applied={} rejected={}",
        summary.applied,
        summary.rejected
    );
    summary
}

fn install_inbox_ticket(state: &AppState, verify: &Verify, ticket: &str) -> bool {
    let now = trusted_now(state);
    let Ok(session) = verify(ticket, now) else {
        return false;
    };
    if session.mode != Mode::Full {
        return false;
    }
    let mut current = match state.session.lock() {
        Ok(c) => c,
        Err(_) => return false,
    };
    if current
        .as_ref()
        .is_some_and(|c| c.expires_at >= session.expires_at)
    {
        return false;
    }
    let Ok(db) = state.database.lock() else {
        return false;
    };
    let was_blocked = license_store::load_ticket(&db.conn)
        .ok()
        .flatten()
        .is_some_and(|s| s.blocked && s.account_id == session.account_id);
    if license_store::save_ticket(
        &db.conn,
        ticket,
        &session.account_id,
        TicketSource::Inbox,
        now,
    )
    .is_err()
    {
        return false;
    }
    let mut session = session;
    if was_blocked {
        let _ = license_store::mark_blocked(&db.conn);
        session.mode = Mode::ReadOnly(ReadOnlyReason::Blocked);
        session = licensing::force_read_only(session, ReadOnlyReason::Blocked);
    }
    *current = Some(session);
    true
}

/// App start: read the inbox now (local, quick), then refresh in the
/// background every 6 hours. Never blocks startup; failures only log a code.
pub fn start(app: &AppHandle, inbox: &Path) {
    process_inbox(&app.state::<AppState>(), &verify_embedded, inbox);
    let app = app.clone();
    std::thread::spawn(move || {
        loop {
            match refresh_with(&ReqwestHttp, &verify_embedded, &app.state::<AppState>()) {
                Ok(outcome) => log::info!("license refresh: code={}", outcome.code()),
                Err(error) => log::warn!("license refresh failed: code={}", error.code),
            }
            std::thread::sleep(REFRESH_EVERY);
        }
    });
}

// ----------------------------------------------------------------- commands

async fn blocking<R, T, F>(app: AppHandle<R>, work: F) -> Result<T, CommandError>
where
    R: tauri::Runtime,
    T: Send + 'static,
    F: FnOnce(&AppState) -> Result<T, CommandError> + Send + 'static,
{
    tauri::async_runtime::spawn_blocking(move || work(&app.state::<AppState>()))
        .await
        .map_err(|_| unavailable())?
}

#[tauri::command]
pub fn license_status(state: State<'_, AppState>) -> Result<LicenseView, CommandError> {
    view(&state)
}

#[tauri::command]
pub async fn license_login<R: tauri::Runtime>(
    app: AppHandle<R>,
    account_id: String,
    password: String,
) -> Result<LicenseView, CommandError> {
    blocking(app, move |state| {
        login_with(
            &ReqwestHttp,
            &verify_embedded,
            state,
            &account_id,
            &password,
        )
    })
    .await
}

#[tauri::command]
pub fn license_logout(state: State<'_, AppState>) -> Result<LicenseView, CommandError> {
    logout_with(&state)
}

#[tauri::command]
pub async fn license_refresh<R: tauri::Runtime>(
    app: AppHandle<R>,
) -> Result<LicenseView, CommandError> {
    blocking(app, |state| {
        refresh_with(&ReqwestHttp, &verify_embedded, state)?;
        view(state)
    })
    .await
}

#[cfg(test)]
mod tests {
    use chrono::Duration;
    use ed25519_dalek::SigningKey;
    use license_format::{Account, IssuerCert, Permission, issue_cert, issue_ticket};
    use uuid::Uuid;

    use super::*;
    use crate::db::Database;

    fn sk(seed: u8) -> SigningKey {
        SigningKey::from_bytes(&[seed; 32])
    }

    fn cert(products: &[&str]) -> IssuerCert {
        issue_cert(
            "worker",
            &sk(2).verifying_key(),
            products.iter().map(|p| p.parse().unwrap()).collect(),
            Utc::now() - Duration::days(30),
            None,
            &sk(1),
        )
    }

    fn ticket_for(product: &str, account: &str, issued: DateTime<Utc>) -> String {
        let perms: Vec<Permission> = ["workflow.view", "run.view", "license.view"]
            .iter()
            .map(|p| format!("{product}:{p}").parse().unwrap())
            .collect();
        issue_ticket(
            Uuid::new_v4(),
            Account {
                id: account.into(),
                display_name: "An".into(),
            },
            perms,
            issued,
            &cert(&["acc-soft:*", "other-app:*"]),
            &sk(2),
        )
        .unwrap()
    }

    fn good(issued_ago_hours: i64) -> String {
        ticket_for(
            "acc-soft",
            "acc-1",
            Utc::now() - Duration::hours(issued_ago_hours),
        )
    }

    fn verify(ticket: &str, now: DateTime<Utc>) -> Result<Session, LicensingError> {
        licensing::session_from_ticket_with_root(ticket, &sk(1).verifying_key(), now, false)
    }

    struct Fake(Option<(u16, String, Option<DateTime<Utc>>)>);

    impl Http for Fake {
        fn post(&self, _: &str, _: &Value) -> Result<Reply, NetError> {
            self.0
                .clone()
                .map(|(status, body, date)| Reply { status, body, date })
                .ok_or(NetError)
        }
    }

    fn ok(ticket: &str) -> Fake {
        Fake(Some((200, json!({ "ticket": ticket }).to_string(), None)))
    }

    fn failing(status: u16, code: &str) -> Fake {
        Fake(Some((status, json!({ "code": code }).to_string(), None)))
    }

    fn state() -> (tempfile::TempDir, AppState) {
        let dir = tempfile::tempdir().unwrap();
        let db = Database::open(dir.path().join("a.sqlite")).unwrap();
        (dir, AppState::new(db, None))
    }

    fn login(http: &Fake, s: &AppState) -> Result<LicenseView, CommandError> {
        login_with(http, &verify, s, "acc-1", "pw")
    }

    fn stored(s: &AppState) -> Option<license_store::StoredTicket> {
        license_store::load_ticket(&s.database.lock().unwrap().conn).unwrap()
    }

    #[test]
    fn login_success_signs_in_and_stores_the_ticket() {
        let (_d, s) = state();
        let t = good(1);
        let v = login(&ok(&t), &s).unwrap();
        assert!(v.signed_in);
        assert_eq!(v.mode, Some("FULL"));
        assert_eq!(v.account_id.as_deref(), Some("acc-1"));
        let row = stored(&s).unwrap();
        assert_eq!(row.ticket, t);
        assert_eq!(row.source, TicketSource::Login);
    }

    #[test]
    fn login_errors_map_to_stable_codes() {
        let (_d, s) = state();
        for (http, code) in [
            (failing(401, "LOGIN_FAILED"), "LOGIN_FAILED"),
            (failing(429, "LOGIN_LOCKED"), "LOGIN_LOCKED"),
            (failing(403, "ACCOUNT_BLOCKED"), "ACCOUNT_BLOCKED"),
            (failing(500, "INTERNAL"), "NETWORK_UNAVAILABLE"),
            (Fake(None), "NETWORK_UNAVAILABLE"),
        ] {
            assert_eq!(login(&http, &s).unwrap_err().code, code);
        }
        assert!(stored(&s).is_none());
        assert!(!view(&s).unwrap().signed_in);
    }

    #[test]
    fn login_with_a_forged_ticket_is_refused() {
        let (_d, s) = state();
        assert!(login(&ok("junk"), &s).is_err());
        assert!(stored(&s).is_none());
    }

    #[test]
    fn server_date_resets_a_runaway_watermark() {
        let (_d, s) = state();
        let far = Utc::now() + Duration::days(40);
        s.seed_watermark(far);
        license_store::observe_clock(&s.database.lock().unwrap().conn, far).unwrap();
        let server = Utc::now();
        let t = good(1);
        let http = Fake(Some((
            200,
            json!({ "ticket": t }).to_string(),
            Some(server),
        )));
        assert_eq!(login(&http, &s).unwrap().mode, Some("FULL"));
        assert!(*s.watermark.lock().unwrap() - server < Duration::seconds(5));
        let reading =
            license_store::observe_clock(&s.database.lock().unwrap().conn, Utc::now()).unwrap();
        assert!(!reading.rolled_back);
    }

    #[test]
    fn refresh_200_replaces_the_ticket() {
        let (_d, s) = state();
        login(&ok(&good(5)), &s).unwrap();
        let newer = good(1);
        let outcome = refresh_with(&ok(&newer), &verify, &s).unwrap();
        assert_eq!(outcome, RefreshOutcome::Renewed);
        let row = stored(&s).unwrap();
        assert_eq!(row.ticket, newer);
        assert_eq!(row.source, TicketSource::Refresh);
    }

    #[test]
    fn refresh_403_blocks_at_once_and_survives_restart() {
        let (_d, s) = state();
        login(&ok(&good(1)), &s).unwrap();
        let outcome = refresh_with(&failing(403, "ACCOUNT_BLOCKED"), &verify, &s).unwrap();
        assert_eq!(outcome, RefreshOutcome::Blocked);
        let v = view(&s).unwrap();
        assert_eq!((v.mode, v.reason), (Some("READ_ONLY"), Some("BLOCKED")));
        assert!(stored(&s).unwrap().blocked);
    }

    #[test]
    fn refresh_401_and_network_failure_keep_the_ticket() {
        let (_d, s) = state();
        let t = good(1);
        login(&ok(&t), &s).unwrap();
        assert_eq!(
            refresh_with(&failing(401, "TICKET_INVALID"), &verify, &s).unwrap(),
            RefreshOutcome::Rejected
        );
        assert_eq!(
            refresh_with(&Fake(None), &verify, &s).unwrap(),
            RefreshOutcome::Offline
        );
        assert_eq!(stored(&s).unwrap().ticket, t);
        assert_eq!(view(&s).unwrap().mode, Some("FULL"));
    }

    #[test]
    fn refresh_without_a_ticket_does_nothing() {
        let (_d, s) = state();
        assert_eq!(
            refresh_with(&Fake(None), &verify, &s).unwrap(),
            RefreshOutcome::NoTicket
        );
    }

    #[test]
    fn logout_clears_the_ticket_but_keeps_the_clock() {
        let (_d, s) = state();
        login(&ok(&good(1)), &s).unwrap();
        assert!(!logout_with(&s).unwrap().signed_in);
        assert!(stored(&s).is_none());
        let reading =
            license_store::observe_clock(&s.database.lock().unwrap().conn, Utc::now()).unwrap();
        assert!(reading.now <= Utc::now() + Duration::seconds(1));
    }

    #[test]
    fn offline_start_with_a_live_ticket_is_full() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("a.sqlite");
        {
            let db = Database::open(path.clone()).unwrap();
            license_store::save_ticket(
                &db.conn,
                &good(1),
                "acc-1",
                TicketSource::Login,
                Utc::now(),
            )
            .unwrap();
        }
        let db = Database::open(path.clone()).unwrap();
        let reading = license_store::observe_clock(&db.conn, Utc::now()).unwrap();
        let stored = license_store::load_ticket(&db.conn).unwrap().unwrap();
        let session = verify(&stored.ticket, reading.now).unwrap();
        let s = AppState::new(db, Some(session));
        // Offline refresh must not change anything.
        assert_eq!(
            refresh_with(&Fake(None), &verify, &s).unwrap(),
            RefreshOutcome::Offline
        );
        assert_eq!(view(&s).unwrap().mode, Some("FULL"));
    }

    fn drop_file(dir: &Path, name: &str, text: &str) {
        fs::create_dir_all(dir).unwrap();
        fs::write(dir.join(name), text).unwrap();
    }

    #[test]
    fn inbox_applies_valid_rejects_foreign_junk_and_older() {
        let (d, s) = state();
        let inbox = d.path().join("inbox");
        let current = good(3);
        login(&ok(&current), &s).unwrap();
        drop_file(&inbox, "older.key", &good(5));
        drop_file(&inbox, "junk.txt", "not a ticket");
        drop_file(
            &inbox,
            "other.key",
            &ticket_for("other-app", "acc-1", Utc::now() - Duration::hours(1)),
        );
        drop_file(&inbox, "big.key", &"x".repeat(70 * 1024));
        drop_file(&inbox, "ignored.log", "x");
        let summary = process_inbox(&s, &verify, &inbox);
        assert_eq!(
            summary,
            InboxSummary {
                applied: 0,
                rejected: 4
            }
        );
        assert_eq!(stored(&s).unwrap().ticket, current);
        assert!(inbox.join("rejected").join("junk.txt").exists());
        assert!(inbox.join("ignored.log").exists());

        let newer = good(1);
        drop_file(&inbox, "new.KEY", &format!("{newer}\r\n"));
        let summary = process_inbox(&s, &verify, &inbox);
        assert_eq!(
            summary,
            InboxSummary {
                applied: 1,
                rejected: 0
            }
        );
        let row = stored(&s).unwrap();
        assert_eq!((row.ticket, row.source), (newer, TicketSource::Inbox));
        assert!(inbox.join("processed").join("new.KEY").exists());
    }

    #[test]
    fn inbox_ticket_does_not_lift_a_block() {
        let (d, s) = state();
        let inbox = d.path().join("inbox");
        login(&ok(&good(3)), &s).unwrap();
        refresh_with(&failing(403, "ACCOUNT_BLOCKED"), &verify, &s).unwrap();
        drop_file(&inbox, "new.key", &good(1));
        assert_eq!(process_inbox(&s, &verify, &inbox).applied, 1);
        assert!(stored(&s).unwrap().blocked);
        assert_eq!(view(&s).unwrap().reason, Some("BLOCKED"));
    }

    #[test]
    fn inbox_with_no_session_installs_the_first_ticket() {
        let (d, s) = state();
        let inbox = d.path().join("inbox");
        drop_file(&inbox, "t.txt", &good(1));
        assert_eq!(process_inbox(&s, &verify, &inbox).applied, 1);
        assert_eq!(view(&s).unwrap().mode, Some("FULL"));
    }
}
