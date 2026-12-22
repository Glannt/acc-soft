//! Sign-in, ticket refresh and the PSH inbox (CR-020, LIC-007).
//!
//! Talks to the licensing Worker over HTTPS through the [`Http`] trait so tests
//! never touch the network. Tickets are never logged. Since CR-039 the app has no
//! sign-in of its own: the PSH launcher signs in and drops tickets (and a sign-out
//! marker) into the inbox, which is watched while the app runs.

use std::fs;
use std::io::Read;
use std::path::Path;
use std::time::Duration as StdDuration;

use audit_infrastructure::license_store::{self, TicketSource};
use chrono::{DateTime, Utc};
use licensing::{LicensingError, Mode, ReadOnlyReason, Session};
use serde::Serialize;
use serde_json::{Value, json};
use tauri::{AppHandle, Emitter, Manager, State};

use crate::AppState;
use crate::commands::CommandError;
use crate::license_gate;

const WORKER_URL: &str = "https://portal-worker.tongnguyenthanhdo.workers.dev";
const INBOX_MAX_BYTES: u64 = 64 * 1024;
/// Largest server reply read; a workflow package is at most 128 KiB (CR-040).
const REPLY_MAX_BYTES: u64 = 512 * 1024;
/// Chosen here (ADR-015 leaves the period open).
const REFRESH_EVERY: StdDuration = StdDuration::from_secs(6 * 60 * 60);
/// Dropped by PSH when the launcher signs out; holds the account id (CR-039).
const SIGNOUT_FILE: &str = "psh-portal.signout";
/// How often the inbox is read while the app runs (local folder, cheap).
const INBOX_POLL: StdDuration = StdDuration::from_secs(2);
/// Emitted to the UI when an inbox ticket or sign-out changed the session.
pub const LICENSE_CHANGED_EVENT: &str = "license-changed";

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
        static PROVIDER: std::sync::Once = std::sync::Once::new();
        PROVIDER.call_once(|| {
            // Err means a provider is already installed; either is fine.
            #[allow(deprecated)] // ring has no post-quantum suites; classical TLS is enough here
            let _ = rustls::crypto::ring::default_provider().install_default();
        });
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
        let mut body = String::new();
        std::io::Read::take(response, REPLY_MAX_BYTES + 1)
            .read_to_string(&mut body)
            .map_err(|_| NetError)?;
        if body.len() as u64 > REPLY_MAX_BYTES {
            return Err(NetError);
        }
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

#[cfg(test)]
fn network_unavailable() -> CommandError {
    err(
        "NETWORK_UNAVAILABLE",
        "Không kết nối được máy chủ giấy phép. Vui lòng kiểm tra mạng và thử lại.",
    )
}

#[cfg(test)]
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
    license_gate::persist_now(state);
}

/// A server ticket the app refuses to install (replayed, mismatched with the
/// server clock, or not currently valid). The current state is left unchanged.
enum ApplyError {
    Rejected,
    Failed(CommandError),
}

impl From<CommandError> for ApplyError {
    fn from(error: CommandError) -> Self {
        Self::Failed(error)
    }
}

/// `issuedAt` of a verified ticket (the format fixes the TTL).
fn issued_at(session: &Session) -> DateTime<Utc> {
    // Millisecond precision, the same the store keeps, so equal tickets compare equal.
    use chrono::SubsecRound;
    (session.expires_at - license_format::TICKET_TTL).trunc_subsecs(3)
}

/// How far a ticket's `issuedAt` may sit from the Worker's `Date` header.
const ISSUED_SKEW: chrono::Duration = chrono::Duration::minutes(5);

/// Verifies and installs a ticket from the Worker: replaces the session,
/// persists the ticket and resets the clock watermark to the server's time,
/// never below the newest `issuedAt` ever accepted. A ticket older than that,
/// not currently valid, or more than 5 minutes away from the `Date` header
/// (a replay under a forged clock) is rejected.
fn apply_server_ticket(
    state: &AppState,
    verify: &Verify,
    ticket: &str,
    source: TicketSource,
    server_date: Option<DateTime<Utc>>,
    expected_prior: Option<&str>,
) -> Result<(), ApplyError> {
    let floor = {
        let db = state.database.lock().map_err(|_| CommandError::busy())?;
        license_store::max_issued_at(&db.conn).map_err(|e| busy_or_db(&e))?
    };
    let probe = verify(ticket, server_date.unwrap_or_else(|| trusted_now(state)))
        .map_err(|_| ApplyError::Rejected)?;
    let issued = issued_at(&probe);
    if floor.is_some_and(|f| issued <= f)
        || server_date.is_some_and(|d| (issued - d).abs() > ISSUED_SKEW)
    {
        return Err(ApplyError::Rejected);
    }
    let new_wm = server_date
        .unwrap_or_else(|| trusted_now(state))
        .max(issued);
    let session = verify(ticket, new_wm).map_err(|_| ApplyError::Rejected)?;
    if session.mode != Mode::Full {
        return Err(ApplyError::Rejected);
    }
    // Session lock first (same order as the inbox), held until the session is
    // replaced so a sign-out cannot slip between the write and the swap.
    let mut current = state.session.lock().map_err(|_| unavailable())?;
    let installed = {
        let db = state.database.lock().map_err(|_| CommandError::busy())?;
        license_store::install_ticket(
            &db.conn,
            &license_store::Install {
                ticket,
                account_id: &session.account_id,
                source,
                now: new_wm,
                issued_at: issued,
                server: true,
                expected_prior,
            },
        )
    };
    match installed {
        Ok(()) => {}
        Err(license_store::InstallError::Rejected) => return Err(ApplyError::Rejected),
        Err(license_store::InstallError::Db(e)) => return Err(busy_or_db(&e).into()),
    }
    let mut wm = state.watermark.lock().map_err(|_| unavailable())?;
    *wm = new_wm;
    if let Ok(mut persisted) = state.persisted.lock() {
        *persisted = new_wm;
    }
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

#[cfg(test)]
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
    match apply_server_ticket(
        state,
        verify,
        &ticket,
        TicketSource::Login,
        reply.date,
        None,
    ) {
        Ok(()) => {}
        Err(ApplyError::Rejected) => {
            return Err(login_error(&Reply {
                status: 401,
                body: String::new(),
                date: None,
            }));
        }
        Err(ApplyError::Failed(error)) => return Err(error),
    }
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
                match apply_server_ticket(
                    state,
                    verify,
                    &ticket,
                    TicketSource::Refresh,
                    reply.date,
                    Some(&stored.ticket),
                ) {
                    Ok(()) => RefreshOutcome::Renewed,
                    Err(ApplyError::Rejected) => RefreshOutcome::Rejected,
                    Err(ApplyError::Failed(error)) => return Err(error),
                }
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
    /// A launcher sign-out for the account in use cleared the session.
    pub signed_out: bool,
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
    let marker = inbox.join(SIGNOUT_FILE);
    if fs::symlink_metadata(&marker).is_ok_and(|m| m.file_type().is_file()) {
        let account = read_capped(&marker).map(|t| t.trim().to_owned());
        let current = state
            .session
            .lock()
            .ok()
            .and_then(|s| s.as_ref().map(|s| s.account_id.clone()));
        // The stored ticket too: a session that failed to verify at start still has one.
        let stored = state.database.lock().ok().and_then(|db| {
            license_store::load_ticket(&db.conn)
                .ok()
                .flatten()
                .map(|t| t.account_id)
        });
        // A marker for another account is stale (that account already left): ignored.
        let matches = account.is_some() && (account == current || account == stored);
        let done = !matches
            || match logout_with(state) {
                Ok(_) => {
                    summary.signed_out = true;
                    log::info!("launcher signed out: session cleared");
                    true
                }
                // Marker kept: the next poll tries again, so a sign-out is never lost.
                Err(error) => {
                    log::warn!("launcher sign-out not applied: code={}", error.code);
                    false
                }
            };
        if done {
            move_to(&marker, &processed);
        }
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
    if files.is_empty() {
        return summary;
    }
    for file in files {
        // PSH re-delivers the ticket in use before each "Mở": not new, not rejected.
        if read_capped(&file).is_some_and(|text| is_current_ticket(state, text.trim())) {
            move_to(&file, &processed);
            continue;
        }
        let ok =
            read_capped(&file).is_some_and(|text| install_inbox_ticket(state, verify, text.trim()));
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

fn is_current_ticket(state: &AppState, ticket: &str) -> bool {
    state.database.lock().is_ok_and(|db| {
        license_store::load_ticket(&db.conn)
            .ok()
            .flatten()
            .is_some_and(|t| t.ticket == ticket)
    })
}

/// Reads at most `INBOX_MAX_BYTES`; a longer file is refused, not truncated.
fn read_capped(path: &Path) -> Option<String> {
    let mut text = String::new();
    fs::File::open(path)
        .ok()?
        .take(INBOX_MAX_BYTES + 1)
        .read_to_string(&mut text)
        .ok()?;
    (text.len() as u64 <= INBOX_MAX_BYTES).then_some(text)
}

fn install_inbox_ticket(state: &AppState, verify: &Verify, ticket: &str) -> bool {
    let now = trusted_now(state);
    let Ok(session) = verify(ticket, now) else {
        return false;
    };
    if session.mode != Mode::Full {
        return false;
    }
    let Ok(mut current) = state.session.lock() else {
        return false;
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
    let issued = issued_at(&session);
    let was_blocked = license_store::is_blocked(&db.conn, &session.account_id).unwrap_or(true);
    let install = license_store::Install {
        ticket,
        account_id: &session.account_id,
        source: TicketSource::Inbox,
        now,
        issued_at: issued,
        server: false,
        expected_prior: None,
    };
    if license_store::install_ticket(&db.conn, &install).is_err() {
        return false;
    }
    if let Some(old) = current.as_ref()
        && old.account_id != session.account_id
    {
        log::info!(
            "inbox ticket switches account: from={} to={}",
            old.account_id,
            session.account_id
        );
    }
    let mut session = session;
    if was_blocked {
        session = licensing::force_read_only(session, ReadOnlyReason::Blocked);
    }
    *current = Some(session);
    true
}

/// App start: read the inbox now (local, quick), keep reading it every
/// `INBOX_POLL` so a launcher sign-in, account switch or sign-out shows at once,
/// and refresh in the background every 6 hours. Never blocks startup; failures
/// only log a code.
pub fn start(app: &AppHandle, inbox: &Path) {
    process_inbox(&app.state::<AppState>(), &verify_embedded, inbox);
    let watcher = app.clone();
    let watched = inbox.to_path_buf();
    std::thread::spawn(move || {
        loop {
            std::thread::sleep(INBOX_POLL);
            let s = process_inbox(&watcher.state::<AppState>(), &verify_embedded, &watched);
            if (s.applied > 0 || s.signed_out)
                && let Err(error) = watcher.emit(LICENSE_CHANGED_EVENT, ())
            {
                log::warn!("license change not sent to the UI: {error}");
            }
        }
    });
    let app = app.clone();
    std::thread::spawn(move || {
        loop {
            let tick = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
                refresh_with(&ReqwestHttp, &verify_embedded, &app.state::<AppState>())
            }));
            match tick {
                Ok(Ok(outcome)) => log::info!("license refresh: code={}", outcome.code()),
                Ok(Err(error)) => log::warn!("license refresh failed: code={}", error.code),
                Err(_) => log::error!("license refresh failed: code=REFRESH_PANIC"),
            }
            std::thread::sleep(REFRESH_EVERY);
        }
    });
}

// ----------------------------------------------------------------- commands

pub(crate) async fn blocking<R, T, F>(app: AppHandle<R>, work: F) -> Result<T, CommandError>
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
        let t = good(0);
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
    fn launcher_sign_out_clears_only_the_matching_account() {
        let (d, s) = state();
        let inbox = d.path().join("inbox");
        login(&ok(&good(1)), &s).unwrap();
        drop_file(&inbox, SIGNOUT_FILE, "someone-else\r\n");
        assert!(!process_inbox(&s, &verify, &inbox).signed_out);
        assert!(view(&s).unwrap().signed_in);
        assert!(
            !inbox.join(SIGNOUT_FILE).exists(),
            "stale marker is moved away"
        );

        drop_file(&inbox, SIGNOUT_FILE, "acc-1\r\n");
        assert!(process_inbox(&s, &verify, &inbox).signed_out);
        assert!(!view(&s).unwrap().signed_in);
        assert!(stored(&s).is_none());

        // A marker still matches a stored ticket when the session is gone.
        login(&ok(&good(1)), &s).unwrap();
        *s.session.lock().unwrap() = None;
        drop_file(&inbox, SIGNOUT_FILE, "acc-1");
        assert!(process_inbox(&s, &verify, &inbox).signed_out);
        assert!(stored(&s).is_none());

        // Signing in at the launcher again delivers a fresh ticket.
        drop_file(&inbox, "psh-portal.key", &good(0));
        assert_eq!(process_inbox(&s, &verify, &inbox).applied, 1);
        assert!(view(&s).unwrap().signed_in);
    }

    #[test]
    fn the_ticket_in_use_delivered_again_is_neither_applied_nor_rejected() {
        let (d, s) = state();
        let inbox = d.path().join("inbox");
        let current = good(1);
        login(&ok(&current), &s).unwrap();
        drop_file(&inbox, "psh-portal.key", &current);
        let summary = process_inbox(&s, &verify, &inbox);
        assert_eq!((summary.applied, summary.rejected), (0, 0));
        assert!(inbox.join("processed").join("psh-portal.key").exists());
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
                rejected: 4,
                signed_out: false,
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
                rejected: 0,
                signed_out: false,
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

    fn with_date(ticket: &str, date: DateTime<Utc>) -> Fake {
        Fake(Some((
            200,
            json!({ "ticket": ticket }).to_string(),
            Some(date),
        )))
    }

    fn watermark(s: &AppState) -> DateTime<Utc> {
        *s.watermark.lock().unwrap()
    }

    #[test]
    fn a_replayed_old_ticket_under_a_past_date_extends_nothing() {
        let (_d, s) = state();
        let current = good(1);
        login(&ok(&current), &s).unwrap();
        let wm = watermark(&s);
        let old = good(72);
        let past = Utc::now() - Duration::hours(72);
        let outcome = refresh_with(&with_date(&old, past), &verify, &s).unwrap();
        assert_eq!(outcome, RefreshOutcome::Rejected);
        assert_eq!(stored(&s).unwrap().ticket, current);
        assert!(watermark(&s) >= wm);
        // Login refuses the same replay and keeps the session.
        let err = login(&with_date(&old, past), &s).unwrap_err();
        assert_eq!(err.code, "LOGIN_FAILED");
        assert_eq!(stored(&s).unwrap().ticket, current);
    }

    #[test]
    fn a_far_past_date_cannot_lower_the_watermark_below_max_issued_at() {
        let (_d, s) = state();
        let t = good(0);
        // Date inside the 5 minute window but earlier than the ticket's issuedAt.
        let date = Utc::now() - Duration::minutes(3);
        login(&with_date(&t, date), &s).unwrap();
        let issued = license_store::max_issued_at(&s.database.lock().unwrap().conn)
            .unwrap()
            .unwrap();
        assert!(watermark(&s) >= issued);
        // A Date far from issuedAt is refused outright.
        let (_d2, s2) = state();
        let far = Utc::now() - Duration::days(3);
        assert_eq!(
            login(&with_date(&good(0), far), &s2).unwrap_err().code,
            "LOGIN_FAILED"
        );
        assert!(stored(&s2).is_none());
    }

    #[test]
    fn a_login_ticket_that_is_not_currently_valid_is_refused() {
        let (_d, s) = state();
        assert_eq!(
            login(&ok(&good(24 * 8)), &s).unwrap_err().code,
            "LOGIN_FAILED"
        );
        assert!(stored(&s).is_none());
    }

    #[test]
    fn a_block_survives_logout_and_an_offline_inbox_replay() {
        let (d, s) = state();
        let inbox = d.path().join("inbox");
        let t = good(1);
        login(&ok(&t), &s).unwrap();
        refresh_with(&failing(403, "ACCOUNT_BLOCKED"), &verify, &s).unwrap();
        logout_with(&s).unwrap();
        drop_file(&inbox, "again.key", &t);
        assert_eq!(process_inbox(&s, &verify, &inbox).applied, 1);
        let v = view(&s).unwrap();
        assert_eq!((v.mode, v.reason), (Some("READ_ONLY"), Some("BLOCKED")));
        // A successful refresh for that account lifts the block.
        refresh_with(&ok(&good(0)), &verify, &s).unwrap();
        assert_eq!(view(&s).unwrap().mode, Some("FULL"));
    }

    #[test]
    fn inbox_refuses_a_ticket_older_than_the_newest_ever_accepted() {
        let (d, s) = state();
        let inbox = d.path().join("inbox");
        login(&ok(&good(1)), &s).unwrap();
        logout_with(&s).unwrap();
        drop_file(&inbox, "old.key", &good(48));
        assert_eq!(process_inbox(&s, &verify, &inbox).rejected, 1);
        assert!(!view(&s).unwrap().signed_in);
    }

    /// Manual: `cargo test -p audit-desktop -- --ignored live_tls`. Sends a
    /// junk ticket (no account, no password) to prove the rustls/ring handshake.
    #[test]
    #[ignore = "needs network"]
    fn live_tls_handshake_with_the_worker() {
        let reply = ReqwestHttp
            .post("/v1/refresh", &json!({ "ticket": "junk" }))
            .expect("TLS request");
        assert!(matches!(reply.status, 400 | 401), "status {}", reply.status);
        assert!(reply.date.is_some());
    }

    #[test]
    fn replaying_the_current_ticket_with_its_own_date_is_rejected() {
        let (_d, s) = state();
        let t = good(1);
        login(&ok(&t), &s).unwrap();
        refresh_with(&failing(403, "ACCOUNT_BLOCKED"), &verify, &s).unwrap();
        let wm = watermark(&s);
        let issued = issued_at(&verify(&t, Utc::now()).unwrap());
        let outcome = refresh_with(&with_date(&t, issued), &verify, &s).unwrap();
        assert_eq!(outcome, RefreshOutcome::Rejected);
        assert!(watermark(&s) >= wm);
        assert!(watermark(&s) - wm < Duration::seconds(5));
        assert!(stored(&s).unwrap().blocked);
        assert_eq!(view(&s).unwrap().reason, Some("BLOCKED"));
        // Same through login.
        assert_eq!(
            login(&with_date(&t, issued), &s).unwrap_err().code,
            "LOGIN_FAILED"
        );
        assert!(stored(&s).unwrap().blocked);
    }

    #[test]
    fn an_inbox_install_never_touches_the_block_row() {
        let (d, s) = state();
        let inbox = d.path().join("inbox");
        login(&ok(&good(3)), &s).unwrap();
        refresh_with(&failing(403, "ACCOUNT_BLOCKED"), &verify, &s).unwrap();
        {
            let db = s.database.lock().unwrap();
            db.conn
                .execute_batch(
                    "CREATE TABLE block_log (op TEXT);
                     CREATE TRIGGER b_del AFTER DELETE ON license_blocked
                       BEGIN INSERT INTO block_log VALUES ('delete'); END;
                     CREATE TRIGGER b_ins AFTER INSERT ON license_blocked
                       BEGIN INSERT INTO block_log VALUES ('insert'); END;",
                )
                .unwrap();
        }
        drop_file(&inbox, "new.key", &good(1));
        assert_eq!(process_inbox(&s, &verify, &inbox).applied, 1);
        let db = s.database.lock().unwrap();
        let ops: i64 = db
            .conn
            .query_row("SELECT count(*) FROM block_log", [], |r| r.get(0))
            .unwrap();
        assert_eq!(ops, 0, "inbox must not delete or re-insert the block");
        assert!(license_store::is_blocked(&db.conn, "acc-1").unwrap());
    }

    /// Runs `before` while the request is "in flight", then answers with `reply`.
    struct Hook<F: Fn() + Send + Sync>(F, Fake);

    impl<F: Fn() + Send + Sync> Http for Hook<F> {
        fn post(&self, path: &str, body: &Value) -> Result<Reply, NetError> {
            (self.0)();
            self.1.post(path, body)
        }
    }

    #[test]
    fn a_refresh_reply_after_logout_does_not_sign_the_user_back_in() {
        let (_d, s) = state();
        login(&ok(&good(2)), &s).unwrap();
        let http = Hook(
            || {
                logout_with(&s).unwrap();
            },
            ok(&good(0)),
        );
        assert_eq!(
            refresh_with(&http, &verify, &s).unwrap(),
            RefreshOutcome::Rejected
        );
        assert!(stored(&s).is_none());
        assert!(!view(&s).unwrap().signed_in);
    }

    #[test]
    fn a_refresh_reply_for_x_does_not_replace_a_newer_login_of_y() {
        let (_d, s) = state();
        login(&ok(&good(2)), &s).unwrap();
        let y = ticket_for("acc-soft", "acc-2", Utc::now() - Duration::minutes(30));
        let http = Hook(
            || {
                login(&ok(&y), &s).unwrap();
            },
            ok(&good(0)),
        );
        assert_eq!(
            refresh_with(&http, &verify, &s).unwrap(),
            RefreshOutcome::Rejected
        );
        assert_eq!(stored(&s).unwrap().ticket, y);
        assert_eq!(view(&s).unwrap().account_id.as_deref(), Some("acc-2"));
    }
}
