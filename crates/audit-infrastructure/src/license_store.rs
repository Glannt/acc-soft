//! License ticket and clock watermark storage (CR-020, LIC-004). Stores raw
//! values only; verifying a ticket is the `licensing` crate's job. Times are
//! RFC 3339 UTC with `Z`.
//!
//! Clock rollback rule (decided here, record in ADR-015): `now` more than
//! [`ROLLBACK_TOLERANCE`] before the largest time ever seen is a rollback.

use chrono::{DateTime, Duration, SecondsFormat, Utc};
use rusqlite::{Connection, OptionalExtension, params};

/// How far the machine clock may lag the watermark before it counts as a rollback.
pub const ROLLBACK_TOLERANCE: Duration = Duration::minutes(5);

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TicketSource {
    Login,
    Refresh,
    Inbox,
}

impl TicketSource {
    fn as_str(self) -> &'static str {
        match self {
            Self::Login => "LOGIN",
            Self::Refresh => "REFRESH",
            Self::Inbox => "INBOX",
        }
    }

    fn parse(text: &str) -> Option<Self> {
        [Self::Login, Self::Refresh, Self::Inbox]
            .into_iter()
            .find(|s| s.as_str() == text)
    }
}

/// The ticket in use on this machine.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct StoredTicket {
    pub ticket: String,
    pub account_id: String,
    pub received_at: DateTime<Utc>,
    pub source: TicketSource,
    pub blocked: bool,
}

/// Result of [`observe_clock`].
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ClockReading {
    /// `max(machine clock, largest time ever seen)`.
    pub now: DateTime<Utc>,
    /// The machine clock is more than [`ROLLBACK_TOLERANCE`] behind the watermark.
    pub rolled_back: bool,
}

fn stamp(time: DateTime<Utc>) -> String {
    time.to_rfc3339_opts(SecondsFormat::Millis, true)
}

fn parse_stamp(text: &str) -> rusqlite::Result<DateTime<Utc>> {
    DateTime::parse_from_rfc3339(text)
        .map(|t| t.with_timezone(&Utc))
        .map_err(|e| {
            rusqlite::Error::FromSqlConversionFailure(0, rusqlite::types::Type::Text, e.into())
        })
}

/// # Errors
///
/// Database errors, or a stored row that is not valid.
pub fn load_ticket(conn: &Connection) -> rusqlite::Result<Option<StoredTicket>> {
    conn.query_row(
        "SELECT ticket, account_id, received_at, source,
                blocked OR EXISTS (SELECT 1 FROM license_blocked b WHERE b.account_id = license_ticket.account_id)
         FROM license_ticket WHERE id = 1",
        [],
        |row| {
            let source: String = row.get(3)?;
            Ok(StoredTicket {
                ticket: row.get(0)?,
                account_id: row.get(1)?,
                received_at: parse_stamp(&row.get::<_, String>(2)?)?,
                source: TicketSource::parse(&source).ok_or(rusqlite::Error::InvalidQuery)?,
                blocked: row.get::<_, i64>(4)? != 0,
            })
        },
    )
    .optional()
}

/// Replaces the ticket in use. Never touches `license_blocked`; see [`unblock`] and
/// [`install_ticket`].
///
/// # Errors
///
/// Database errors.
pub fn save_ticket(
    conn: &Connection,
    ticket: &str,
    account_id: &str,
    source: TicketSource,
    now: DateTime<Utc>,
) -> rusqlite::Result<()> {
    conn.execute(
        "INSERT INTO license_ticket (id, ticket, account_id, received_at, source, blocked)
         VALUES (1, ?1, ?2, ?3, ?4, 0)
         ON CONFLICT (id) DO UPDATE SET ticket = ?1, account_id = ?2, received_at = ?3,
             source = ?4, blocked = 0",
        params![ticket, account_id, stamp(now), source.as_str()],
    )?;
    Ok(())
}

/// Keeps the ticket and records its account as blocked. The block outlives
/// [`clear_ticket`]; only [`unblock`] lifts it.
///
/// # Errors
///
/// Database errors.
pub fn mark_blocked(conn: &Connection) -> rusqlite::Result<()> {
    conn.execute("UPDATE license_ticket SET blocked = 1 WHERE id = 1", [])?;
    conn.execute(
        "INSERT OR IGNORE INTO license_blocked (account_id, at)
         SELECT account_id, strftime('%Y-%m-%dT%H:%M:%fZ', 'now') FROM license_ticket WHERE id = 1",
        [],
    )?;
    Ok(())
}

/// Sign-out: removes the ticket. The clock watermark stays.
///
/// # Errors
///
/// Database errors.
pub fn clear_ticket(conn: &Connection) -> rusqlite::Result<()> {
    conn.execute("DELETE FROM license_ticket WHERE id = 1", [])?;
    Ok(())
}

/// Records `now` into the watermark when it is the largest seen, and returns
/// the time to trust (never earlier than the watermark) with the rollback flag.
///
/// # Errors
///
/// Database errors.
pub fn observe_clock(conn: &Connection, now: DateTime<Utc>) -> rusqlite::Result<ClockReading> {
    let seen: Option<String> = conn
        .query_row("SELECT max_seen FROM license_clock WHERE id = 1", [], |r| {
            r.get(0)
        })
        .optional()?;
    let max_seen = seen.as_deref().map(parse_stamp).transpose()?;
    let effective = max_seen.map_or(now, |m| m.max(now));
    if max_seen.is_none_or(|m| now > m) {
        conn.execute(
            "INSERT INTO license_clock (id, max_seen) VALUES (1, ?1)
             ON CONFLICT (id) DO UPDATE SET max_seen = ?1",
            [stamp(now)],
        )?;
    }
    Ok(ClockReading {
        now: effective,
        rolled_back: max_seen.is_some_and(|m| now < m - ROLLBACK_TOLERANCE),
    })
}

/// Sets the watermark to `server_now` even when it is lower than the stored
/// value. Only a trusted server time may call this; it is how a clock rollback
/// is cleared after a successful sign-in or refresh.
///
/// # Errors
///
/// Database errors.
pub fn reset_clock(conn: &Connection, server_now: DateTime<Utc>) -> rusqlite::Result<()> {
    conn.execute(
        "INSERT INTO license_clock (id, max_seen) VALUES (1, ?1)
         ON CONFLICT (id) DO UPDATE SET max_seen = ?1",
        [stamp(server_now)],
    )?;
    Ok(())
}

/// `true` when the Worker blocked this account and no login or refresh has
/// succeeded for it since.
///
/// # Errors
///
/// Database errors.
pub fn is_blocked(conn: &Connection, account_id: &str) -> rusqlite::Result<bool> {
    conn.query_row(
        "SELECT EXISTS (SELECT 1 FROM license_blocked WHERE account_id = ?1)",
        [account_id],
        |r| r.get(0),
    )
}

/// Newest ticket `issuedAt` ever accepted on this machine.
///
/// # Errors
///
/// Database errors, or a stored value that is not valid.
pub fn max_issued_at(conn: &Connection) -> rusqlite::Result<Option<DateTime<Utc>>> {
    let text: Option<Option<String>> = conn
        .query_row(
            "SELECT max_issued_at FROM license_clock WHERE id = 1",
            [],
            |r| r.get(0),
        )
        .optional()?;
    text.flatten().as_deref().map(parse_stamp).transpose()
}

/// Raises the newest accepted `issuedAt`; it never goes down.
///
/// # Errors
///
/// Database errors.
pub fn record_issued_at(conn: &Connection, issued_at: DateTime<Utc>) -> rusqlite::Result<()> {
    conn.execute(
        "INSERT INTO license_clock (id, max_seen, max_issued_at) VALUES (1, ?1, ?1)
         ON CONFLICT (id) DO UPDATE SET max_issued_at = CASE
             WHEN max_issued_at IS NULL OR max_issued_at < ?1 THEN ?1 ELSE max_issued_at END",
        [stamp(issued_at)],
    )?;
    Ok(())
}

/// Lifts the block on `account_id`. Only a successful server login or refresh
/// for that account may call this (through [`install_ticket`]).
///
/// # Errors
///
/// Database errors.
pub fn unblock(conn: &Connection, account_id: &str) -> rusqlite::Result<()> {
    conn.execute(
        "DELETE FROM license_blocked WHERE account_id = ?1",
        [account_id],
    )?;
    Ok(())
}

/// One ticket install, checked and written in a single transaction.
#[derive(Debug, Clone, Copy)]
pub struct Install<'a> {
    pub ticket: &'a str,
    pub account_id: &'a str,
    pub source: TicketSource,
    pub now: DateTime<Utc>,
    pub issued_at: DateTime<Utc>,
    /// A 200 from the Worker (login or refresh): lifts the account's block,
    /// resets the clock to `now`, and needs `issued_at` strictly newer than
    /// `max_issued_at`. An inbox install touches neither and needs `>=`.
    pub server: bool,
    /// For a refresh: the ticket text that was sent. The install is refused
    /// when the stored ticket is no longer exactly this one (sign-out or
    /// another sign-in happened while the request was in flight).
    pub expected_prior: Option<&'a str>,
}

#[derive(Debug)]
pub enum InstallError {
    /// A guard failed (stale reply, replayed ticket); nothing was written.
    Rejected,
    Db(rusqlite::Error),
}

impl From<rusqlite::Error> for InstallError {
    fn from(error: rusqlite::Error) -> Self {
        Self::Db(error)
    }
}

/// Installs a ticket: re-reads the stored ticket and `max_issued_at`, applies
/// the guards of [`Install`], then saves the ticket and raises `max_issued_at`
/// (plus unblock and clock reset for a server install). All in one immediate
/// transaction; any failure rolls everything back.
///
/// # Errors
///
/// [`InstallError::Rejected`] when a guard fails, [`InstallError::Db`] on
/// database errors; nothing is written in either case.
pub fn install_ticket(conn: &Connection, install: &Install<'_>) -> Result<(), InstallError> {
    let tx = rusqlite::Transaction::new_unchecked(conn, rusqlite::TransactionBehavior::Immediate)?;
    if let Some(prior) = install.expected_prior {
        let stored: Option<String> = tx
            .query_row("SELECT ticket FROM license_ticket WHERE id = 1", [], |r| {
                r.get(0)
            })
            .optional()?;
        if stored.as_deref() != Some(prior) {
            return Err(InstallError::Rejected);
        }
    }
    if let Some(floor) = max_issued_at(&tx)?
        && (install.issued_at < floor || (install.server && install.issued_at == floor))
    {
        return Err(InstallError::Rejected);
    }
    save_ticket(
        &tx,
        install.ticket,
        install.account_id,
        install.source,
        install.now,
    )?;
    record_issued_at(&tx, install.issued_at)?;
    if install.server {
        unblock(&tx, install.account_id)?;
        reset_clock(&tx, install.now)?;
    }
    tx.commit()?;
    Ok(())
}
