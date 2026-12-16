use chrono::{DateTime, Utc};
use ed25519_dalek::SigningKey;
use license_format::{Account, IssuerCert, Permission, issue_cert, issue_ticket};
use licensing::{
    Mode, PRODUCT, Perm, ROOT_PUBLIC_KEY, ReadOnlyReason, Session, require, role_template,
    session_from_ticket_with_root,
};
use std::collections::BTreeSet;
use uuid::Uuid;

fn t(s: &str) -> DateTime<Utc> {
    s.parse().unwrap()
}

fn sk(seed: u8) -> SigningKey {
    SigningKey::from_bytes(&[seed; 32])
}

fn cert() -> IssuerCert {
    issue_cert(
        "worker",
        &sk(2).verifying_key(),
        vec![
            "acc-soft:*".parse().unwrap(),
            "other-app:*".parse().unwrap(),
        ],
        t("2026-01-01T00:00:00Z"),
        None,
        &sk(1),
    )
}

fn ticket(perms: &[&str], issued: &str) -> String {
    let perms: Vec<Permission> = perms.iter().map(|p| p.parse().unwrap()).collect();
    issue_ticket(
        Uuid::from_u128(1),
        Account {
            id: "acc-1".into(),
            display_name: "An".into(),
        },
        perms,
        t(issued),
        &cert(),
        &sk(2),
    )
    .unwrap()
}

fn session(key: &str, now: &str, blocked: bool) -> Result<Session, licensing::LicensingError> {
    session_from_ticket_with_root(key, &sk(1).verifying_key(), t(now), blocked)
}

const FULL: [&str; 4] = [
    "acc-soft:workflow.view",
    "acc-soft:run.view",
    "acc-soft:run.export",
    "acc-soft:license.view",
];

#[test]
fn valid_ticket_is_full_mode() {
    let key = ticket(&FULL, "2026-12-14T00:00:00Z");
    let s = session(&key, "2026-12-15T00:00:00Z", false).unwrap();
    assert_eq!(s.mode, Mode::Full);
    assert_eq!(s.account_id, "acc-1");
    assert_eq!(s.display_name, "An");
    assert_eq!(s.perms.len(), 4);
    assert!(s.perms.contains(&Perm::RunExport));
    assert_eq!(s.expires_at, t("2026-12-21T00:00:00Z"));
}

#[test]
fn expired_ticket_is_read_only_with_two_perms() {
    let key = ticket(&FULL, "2026-12-14T00:00:00Z");
    // now == expiresAt is already expired.
    let s = session(&key, "2026-12-21T00:00:00Z", false).unwrap();
    assert_eq!(s.mode, Mode::ReadOnly(ReadOnlyReason::Expired));
    assert_eq!(s.perms, BTreeSet::from([Perm::RunView, Perm::LicenseView]));
}

#[test]
fn blocked_ticket_is_read_only() {
    let key = ticket(&FULL, "2026-12-14T00:00:00Z");
    let s = session(&key, "2026-12-15T00:00:00Z", true).unwrap();
    assert_eq!(s.mode, Mode::ReadOnly(ReadOnlyReason::Blocked));
    assert!(!s.perms.contains(&Perm::RunExport));
    assert!(s.perms.contains(&Perm::RunView));
}

#[test]
fn read_only_intersects_with_ticket_perms() {
    let key = ticket(
        &["acc-soft:workflow.view", "acc-soft:license.view"],
        "2026-12-14T00:00:00Z",
    );
    let s = session(&key, "2027-01-01T00:00:00Z", false).unwrap();
    assert_eq!(s.perms, BTreeSet::from([Perm::LicenseView]));
}

#[test]
fn other_product_ticket_rejected() {
    let key = ticket(&["other-app:run.view"], "2026-12-14T00:00:00Z");
    let e = session(&key, "2026-12-15T00:00:00Z", false).unwrap_err();
    assert_eq!(e.code(), "LICENSE_NO_PRODUCT_ACCESS");
}

#[test]
fn unknown_perm_and_bad_signature_use_format_codes() {
    let key = ticket(&["acc-soft:nope.nope"], "2026-12-14T00:00:00Z");
    let e = session(&key, "2026-12-15T00:00:00Z", false).unwrap_err();
    assert_eq!(e.code(), "LICENSE_UNKNOWN_PERMISSION");
    let good = ticket(&FULL, "2026-12-14T00:00:00Z");
    let e = session_from_ticket_with_root(
        &good,
        &sk(9).verifying_key(),
        t("2026-12-15T00:00:00Z"),
        false,
    )
    .unwrap_err();
    assert_eq!(e.code(), "LICENSE_SIGNATURE_INVALID");
}

#[test]
fn require_three_branches() {
    assert_eq!(
        require(None, Perm::RunView).unwrap_err().code(),
        "LICENSE_REQUIRED"
    );
    let key = ticket(&FULL, "2026-12-14T00:00:00Z");
    let s = session(&key, "2026-12-15T00:00:00Z", false).unwrap();
    assert!(require(Some(&s), Perm::RunExport).is_ok());
    assert_eq!(
        require(Some(&s), Perm::SettingsEdit).unwrap_err().code(),
        "PERMISSION_DENIED"
    );
}

#[test]
fn perm_codes_and_all() {
    let codes: Vec<&str> = Perm::ALL.iter().map(Perm::code).collect();
    assert_eq!(
        codes,
        [
            "workflow.view",
            "workflow.edit",
            "workflow.run",
            "run.view",
            "run.export",
            "config.reconcile.edit",
            "config.criteria.edit",
            "settings.edit",
            "license.view"
        ]
    );
    assert_eq!(PRODUCT, "acc-soft");
}

#[test]
fn role_templates_match_cr020() {
    use Perm::*;
    assert_eq!(role_template("owner").unwrap(), Perm::ALL);
    assert_eq!(role_template("admin").unwrap(), Perm::ALL);
    assert_eq!(
        role_template("account").unwrap(),
        [WorkflowView, WorkflowRun, RunView, RunExport, LicenseView]
    );
    assert_eq!(
        role_template("sale").unwrap(),
        [WorkflowView, RunView, LicenseView]
    );
    assert_eq!(
        role_template("online_sale").unwrap(),
        role_template("sale").unwrap()
    );
    assert!(role_template("root").is_none());
}

#[test]
fn root_key_decodes_to_32_bytes() {
    use base64::{Engine, engine::general_purpose::URL_SAFE_NO_PAD};
    assert_eq!(URL_SAFE_NO_PAD.decode(ROOT_PUBLIC_KEY).unwrap().len(), 32);
    // Embedded root must be a valid curve point; a throwaway-signed ticket must not verify with it.
    let key = ticket(&FULL, "2026-12-14T00:00:00Z");
    assert!(licensing::session_from_ticket(&key, t("2026-12-15T00:00:00Z"), false).is_err());
}

#[test]
fn clock_rollback_forces_read_only() {
    let key = ticket(&FULL, "2026-12-14T00:00:00Z");
    let s = session(&key, "2026-12-15T00:00:00Z", false).unwrap();
    let s = licensing::force_read_only(s, ReadOnlyReason::ClockRollback);
    assert_eq!(s.mode, Mode::ReadOnly(ReadOnlyReason::ClockRollback));
    assert_eq!(s.perms, BTreeSet::from([Perm::RunView, Perm::LicenseView]));
    // Already-blocked stays blocked: the first reason wins.
    let b = session(&key, "2026-12-15T00:00:00Z", true).unwrap();
    let b = licensing::force_read_only(b, ReadOnlyReason::ClockRollback);
    assert_eq!(b.mode, Mode::ReadOnly(ReadOnlyReason::Blocked));
}
