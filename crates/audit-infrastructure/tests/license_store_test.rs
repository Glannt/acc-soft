use audit_infrastructure::license_store::{
    Install, InstallError, TicketSource, clear_ticket, install_ticket, is_blocked, load_ticket,
    mark_blocked, max_issued_at, observe_clock, record_issued_at, reset_clock, save_ticket,
    unblock,
};
use audit_infrastructure::{apply_migrations, open_at, open_in_memory};
use chrono::{DateTime, Duration, Utc};
use rusqlite::Connection;

fn migrated() -> Connection {
    let mut conn = open_in_memory().unwrap();
    apply_migrations(&mut conn).unwrap();
    conn
}

fn t(text: &str) -> DateTime<Utc> {
    text.parse().unwrap()
}

#[test]
fn no_ticket_at_first() {
    assert_eq!(load_ticket(&migrated()).unwrap(), None);
}

#[test]
fn save_then_load_round_trips() {
    let conn = migrated();
    let now = t("2026-12-14T03:00:00Z");
    save_ticket(&conn, "tk.1", "acct-1", TicketSource::Login, now).unwrap();
    let stored = load_ticket(&conn).unwrap().unwrap();
    assert_eq!(stored.ticket, "tk.1");
    assert_eq!(stored.account_id, "acct-1");
    assert_eq!(stored.source, TicketSource::Login);
    assert_eq!(stored.received_at, now);
    assert!(!stored.blocked);
}

#[test]
fn save_replaces_and_keeps_the_block_until_unblock() {
    let conn = migrated();
    let now = t("2026-12-14T03:00:00Z");
    save_ticket(&conn, "tk.1", "acct-1", TicketSource::Login, now).unwrap();
    mark_blocked(&conn).unwrap();
    assert!(load_ticket(&conn).unwrap().unwrap().blocked);
    save_ticket(&conn, "tk.2", "acct-1", TicketSource::Refresh, now).unwrap();
    let stored = load_ticket(&conn).unwrap().unwrap();
    assert_eq!(stored.ticket, "tk.2");
    assert_eq!(stored.source, TicketSource::Refresh);
    assert!(stored.blocked, "save_ticket must not lift a block");
    unblock(&conn, "acct-1").unwrap();
    assert!(!load_ticket(&conn).unwrap().unwrap().blocked);
}

#[test]
fn blocked_survives_reopen() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("a.db");
    {
        let mut conn = open_at(&path).unwrap();
        apply_migrations(&mut conn).unwrap();
        save_ticket(
            &conn,
            "tk",
            "a",
            TicketSource::Inbox,
            t("2026-12-14T03:00:00Z"),
        )
        .unwrap();
        mark_blocked(&conn).unwrap();
    }
    let conn = open_at(&path).unwrap();
    assert!(load_ticket(&conn).unwrap().unwrap().blocked);
}

#[test]
fn mark_blocked_without_ticket_is_harmless() {
    let conn = migrated();
    mark_blocked(&conn).unwrap();
    assert_eq!(load_ticket(&conn).unwrap(), None);
}

#[test]
fn clock_is_monotonic() {
    let conn = migrated();
    let t0 = t("2026-12-14T03:00:00Z");
    let first = observe_clock(&conn, t0).unwrap();
    assert_eq!((first.now, first.rolled_back), (t0, false));
    let later = observe_clock(&conn, t0 + Duration::minutes(30)).unwrap();
    assert_eq!(later.now, t0 + Duration::minutes(30));
    let back = observe_clock(&conn, t0 + Duration::minutes(27)).unwrap();
    assert_eq!(back.now, t0 + Duration::minutes(30));
    assert!(!back.rolled_back, "3 minutes back is within tolerance");
}

#[test]
fn clock_back_ten_minutes_flags_rollback() {
    let conn = migrated();
    let t0 = t("2026-12-14T03:00:00Z");
    observe_clock(&conn, t0).unwrap();
    let seen = observe_clock(&conn, t0 - Duration::minutes(10)).unwrap();
    assert!(seen.rolled_back);
    assert_eq!(seen.now, t0);
    // exactly 5 minutes back is still tolerated
    assert!(
        !observe_clock(&conn, t0 - Duration::minutes(5))
            .unwrap()
            .rolled_back
    );
}

#[test]
fn sign_out_clears_ticket_not_clock() {
    let conn = migrated();
    let t0 = t("2026-12-14T03:00:00Z");
    save_ticket(&conn, "tk", "a", TicketSource::Login, t0).unwrap();
    observe_clock(&conn, t0).unwrap();
    clear_ticket(&conn).unwrap();
    assert_eq!(load_ticket(&conn).unwrap(), None);
    assert!(
        observe_clock(&conn, t0 - Duration::minutes(10))
            .unwrap()
            .rolled_back
    );
}

#[test]
fn reset_clock_sets_the_watermark_even_when_lower() {
    let conn = migrated();
    let high = t("2026-12-20T00:00:00Z");
    observe_clock(&conn, high).unwrap();
    let server = t("2026-12-14T00:00:00Z");
    reset_clock(&conn, server).unwrap();
    // After the reset an honest clock at server time is not a rollback.
    let reading = observe_clock(&conn, server + Duration::minutes(1)).unwrap();
    assert!(!reading.rolled_back);
    assert_eq!(reading.now, server + Duration::minutes(1));
}

#[test]
fn reset_clock_works_without_a_prior_row() {
    let conn = migrated();
    let server = t("2026-12-14T00:00:00Z");
    reset_clock(&conn, server).unwrap();
    assert!(
        observe_clock(&conn, server - Duration::hours(1))
            .unwrap()
            .rolled_back
    );
}

#[test]
fn max_issued_at_only_grows() {
    let conn = migrated();
    assert_eq!(max_issued_at(&conn).unwrap(), None);
    record_issued_at(&conn, t("2026-12-14T00:00:00Z")).unwrap();
    record_issued_at(&conn, t("2026-12-10T00:00:00Z")).unwrap();
    assert_eq!(
        max_issued_at(&conn).unwrap(),
        Some(t("2026-12-14T00:00:00Z"))
    );
    record_issued_at(&conn, t("2026-12-15T00:00:00Z")).unwrap();
    assert_eq!(
        max_issued_at(&conn).unwrap(),
        Some(t("2026-12-15T00:00:00Z"))
    );
}

#[test]
fn a_block_survives_sign_out_until_save_for_that_account() {
    let conn = migrated();
    let now = t("2026-12-14T03:00:00Z");
    save_ticket(&conn, "tk.1", "acct-1", TicketSource::Login, now).unwrap();
    mark_blocked(&conn).unwrap();
    clear_ticket(&conn).unwrap();
    assert!(is_blocked(&conn, "acct-1").unwrap());
    assert!(!is_blocked(&conn, "acct-2").unwrap());
    save_ticket(&conn, "tk.2", "acct-2", TicketSource::Login, now).unwrap();
    assert!(is_blocked(&conn, "acct-1").unwrap());
    assert!(!load_ticket(&conn).unwrap().unwrap().blocked);
    save_ticket(&conn, "tk.3", "acct-1", TicketSource::Refresh, now).unwrap();
    assert!(is_blocked(&conn, "acct-1").unwrap());
    unblock(&conn, "acct-1").unwrap();
    assert!(!is_blocked(&conn, "acct-1").unwrap());
}

fn inst<'a>(
    ticket: &'a str,
    source: TicketSource,
    at: DateTime<Utc>,
    server: bool,
    prior: Option<&'a str>,
) -> Install<'a> {
    Install {
        ticket,
        account_id: "acct-1",
        source,
        now: at,
        issued_at: at,
        server,
        expected_prior: prior,
    }
}

#[test]
fn install_ticket_is_atomic_and_server_installs_unblock_and_reset() {
    let conn = migrated();
    let now = t("2026-12-14T03:00:00Z");
    save_ticket(&conn, "tk.0", "acct-1", TicketSource::Login, now).unwrap();
    mark_blocked(&conn).unwrap();
    // Inbox install: block row untouched, clock untouched.
    install_ticket(&conn, &inst("tk.1", TicketSource::Inbox, now, false, None)).unwrap();
    assert!(is_blocked(&conn, "acct-1").unwrap());
    assert_eq!(max_issued_at(&conn).unwrap(), Some(now));
    // Server install: unblocks, resets the clock.
    let later = now + Duration::hours(1);
    install_ticket(
        &conn,
        &inst("tk.2", TicketSource::Refresh, later, true, Some("tk.1")),
    )
    .unwrap();
    assert!(!is_blocked(&conn, "acct-1").unwrap());
    assert_eq!(load_ticket(&conn).unwrap().unwrap().ticket, "tk.2");
    assert!(!observe_clock(&conn, later).unwrap().rolled_back);
}

#[test]
fn guards_refuse_stale_prior_and_non_newer_tickets() {
    let conn = migrated();
    let now = t("2026-12-14T03:00:00Z");
    install_ticket(&conn, &inst("tk.1", TicketSource::Login, now, true, None)).unwrap();
    let later = now + Duration::minutes(1);
    // Stored ticket is not the one the refresh sent.
    let stale = inst("tk.2", TicketSource::Refresh, later, true, Some("other"));
    assert!(matches!(
        install_ticket(&conn, &stale),
        Err(InstallError::Rejected)
    ));
    // After sign-out there is no prior at all.
    clear_ticket(&conn).unwrap();
    let after_logout = inst("tk.2", TicketSource::Refresh, later, true, Some("tk.1"));
    assert!(matches!(
        install_ticket(&conn, &after_logout),
        Err(InstallError::Rejected)
    ));
    assert!(load_ticket(&conn).unwrap().is_none());
    // Server needs strictly newer; inbox accepts equal.
    assert!(matches!(
        install_ticket(&conn, &inst("tk.3", TicketSource::Login, now, true, None)),
        Err(InstallError::Rejected)
    ));
    install_ticket(&conn, &inst("tk.3", TicketSource::Inbox, now, false, None)).unwrap();
}

#[test]
fn a_failing_install_changes_nothing() {
    let conn = migrated();
    let now = t("2026-12-14T03:00:00Z");
    save_ticket(&conn, "tk.0", "acct-1", TicketSource::Login, now).unwrap();
    conn.execute_batch("DROP TABLE license_blocked;").unwrap();
    let bad = inst(
        "tk.1",
        TicketSource::Refresh,
        now + Duration::hours(1),
        true,
        None,
    );
    assert!(matches!(
        install_ticket(&conn, &bad),
        Err(InstallError::Db(_))
    ));
    let ticket: String = conn
        .query_row("SELECT ticket FROM license_ticket WHERE id = 1", [], |r| {
            r.get(0)
        })
        .unwrap();
    assert_eq!(ticket, "tk.0");
}
