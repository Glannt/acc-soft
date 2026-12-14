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
        "SELECT ticket, account_id, received_at, source, blocked FROM license_ticket WHERE id = 1",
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

/// Replaces the ticket in use and clears `blocked`.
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

/// Keeps the ticket but marks the account blocked, until the next [`save_ticket`].
///
/// # Errors
///
/// Database errors.
pub fn mark_blocked(conn: &Connection) -> rusqlite::Result<()> {
    conn.execute("UPDATE license_ticket SET blocked = 1 WHERE id = 1", [])?;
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
