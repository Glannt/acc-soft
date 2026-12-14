//! Offline license ticket session and permission model (CR-020 §3.4, LIC-002/003).
//!
//! Pure: no I/O, no network. Verification is delegated to `license_format::verify_license`.
use base64::{Engine, engine::general_purpose::URL_SAFE_NO_PAD};
use chrono::{DateTime, Utc};
use ed25519_dalek::VerifyingKey;
use license_format::{GrantStatus, LicenseError, ProductId, verify_license};
use std::collections::BTreeSet;
use std::fmt;

/// Root public key (base64url, 32 bytes) that certifies ticket issuers.
pub const ROOT_PUBLIC_KEY: &str = "TiT12bqbjQfKLVF86fw7qrHnpTOT1i90CPjtHK8UUQg";
pub const PRODUCT: &str = "acc-soft";

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum Perm {
    WorkflowView,
    WorkflowEdit,
    WorkflowRun,
    RunView,
    RunExport,
    ConfigReconcileEdit,
    ConfigCriteriaEdit,
    SettingsEdit,
    LicenseView,
}

impl Perm {
    pub const ALL: [Perm; 9] = [
        Perm::WorkflowView,
        Perm::WorkflowEdit,
        Perm::WorkflowRun,
        Perm::RunView,
        Perm::RunExport,
        Perm::ConfigReconcileEdit,
        Perm::ConfigCriteriaEdit,
        Perm::SettingsEdit,
        Perm::LicenseView,
    ];

    /// Short code as written in tickets (without the `acc-soft:` prefix).
    #[must_use]
    pub fn code(&self) -> &'static str {
        match self {
            Perm::WorkflowView => "workflow.view",
            Perm::WorkflowEdit => "workflow.edit",
            Perm::WorkflowRun => "workflow.run",
            Perm::RunView => "run.view",
            Perm::RunExport => "run.export",
            Perm::ConfigReconcileEdit => "config.reconcile.edit",
            Perm::ConfigCriteriaEdit => "config.criteria.edit",
            Perm::SettingsEdit => "settings.edit",
            Perm::LicenseView => "license.view",
        }
    }

    fn from_code(code: &str) -> Option<Perm> {
        Perm::ALL.into_iter().find(|p| p.code() == code)
    }
}

/// Role templates of CR-020 §3.4. `license.view` is in every role.
#[must_use]
pub fn role_template(role: &str) -> Option<&'static [Perm]> {
    use Perm::{LicenseView, RunExport, RunView, WorkflowRun, WorkflowView};
    match role {
        "owner" | "admin" => Some(&Perm::ALL),
        "account" => Some(&[WorkflowView, WorkflowRun, RunView, RunExport, LicenseView]),
        "sale" | "online_sale" => Some(&[WorkflowView, RunView, LicenseView]),
        _ => None,
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ReadOnlyReason {
    Expired,
    Blocked,
    ClockRollback,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Mode {
    Full,
    ReadOnly(ReadOnlyReason),
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Session {
    pub account_id: String,
    pub display_name: String,
    pub perms: BTreeSet<Perm>,
    pub expires_at: DateTime<Utc>,
    pub mode: Mode,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum LicensingError {
    LicenseRequired,
    PermissionDenied(Perm),
    /// Wrapped `license_format` error; keeps its stable code.
    Format(LicenseError),
    /// Embedded or supplied root key is unusable (build defect).
    BadRootKey,
}

impl LicensingError {
    #[must_use]
    pub fn code(&self) -> &'static str {
        match self {
            Self::LicenseRequired => "LICENSE_REQUIRED",
            Self::PermissionDenied(_) => "PERMISSION_DENIED",
            Self::Format(e) => e.code(),
            Self::BadRootKey => "LICENSE_ROOT_KEY_INVALID",
        }
    }
}

impl fmt::Display for LicensingError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::LicenseRequired => write!(f, "LICENSE_REQUIRED: cần đăng nhập để có vé hợp lệ"),
            Self::PermissionDenied(p) => {
                write!(
                    f,
                    "PERMISSION_DENIED: tài khoản không có quyền {}",
                    p.code()
                )
            }
            Self::Format(e) => write!(f, "{e}"),
            Self::BadRootKey => write!(f, "LICENSE_ROOT_KEY_INVALID"),
        }
    }
}

impl std::error::Error for LicensingError {}

impl From<LicenseError> for LicensingError {
    fn from(e: LicenseError) -> Self {
        Self::Format(e)
    }
}

fn root_key() -> Result<VerifyingKey, LicensingError> {
    let bytes: [u8; 32] = URL_SAFE_NO_PAD
        .decode(ROOT_PUBLIC_KEY)
        .ok()
        .and_then(|b| b.try_into().ok())
        .ok_or(LicensingError::BadRootKey)?;
    VerifyingKey::from_bytes(&bytes).map_err(|_| LicensingError::BadRootKey)
}

/// Verify a ticket against the embedded root key.
///
/// # Errors
/// Wrapped `license_format` errors (bad signature, other product, ...).
pub fn session_from_ticket(
    key: &str,
    now: DateTime<Utc>,
    blocked: bool,
) -> Result<Session, LicensingError> {
    session_from_ticket_with_root(key, &root_key()?, now, blocked)
}

/// Same as [`session_from_ticket`] with an explicit root; for tests with throwaway keys.
///
/// # Errors
/// As [`session_from_ticket`].
#[doc(hidden)]
pub fn session_from_ticket_with_root(
    key: &str,
    root: &VerifyingKey,
    now: DateTime<Utc>,
    blocked: bool,
) -> Result<Session, LicensingError> {
    let product: ProductId = PRODUCT.parse()?;
    let codes: Vec<&str> = Perm::ALL.iter().map(Perm::code).collect();
    let grant = verify_license(key, root, &product, &codes, now)?;
    let mut perms: BTreeSet<Perm> = grant
        .permissions
        .iter()
        .filter_map(|c| Perm::from_code(c))
        .collect();
    // Blocked wins over expired: it is the stronger server-side signal.
    let mode = if blocked {
        Mode::ReadOnly(ReadOnlyReason::Blocked)
    } else if grant.status == GrantStatus::Expired {
        Mode::ReadOnly(ReadOnlyReason::Expired)
    } else {
        Mode::Full
    };
    if matches!(mode, Mode::ReadOnly(_)) {
        perms.retain(|p| matches!(p, Perm::RunView | Perm::LicenseView));
    }
    // Ticket TTL is fixed (7 days) by the format crate; expiry is not exposed by Grant,
    // so recover it from the verified ticket below.
    let expires_at = expires_at_of(key, root, now)?;
    Ok(Session {
        account_id: grant.account.id,
        display_name: grant.account.display_name,
        perms,
        expires_at,
        mode,
    })
}

/// `Grant` has no expiry field; derive it from `issued_at + TICKET_TTL` of the verified ticket.
fn expires_at_of(
    key: &str,
    root: &VerifyingKey,
    now: DateTime<Utc>,
) -> Result<DateTime<Utc>, LicensingError> {
    let t = license_format::verify_ticket_any_product(key, root, now)?;
    Ok(t.issued_at + license_format::TICKET_TTL)
}

/// Drops a session to read-only for `reason` (e.g. a clock rollback seen at
/// startup). A session that is already read-only keeps its original reason.
#[must_use]
pub fn force_read_only(mut session: Session, reason: ReadOnlyReason) -> Session {
    if session.mode == Mode::Full {
        session.mode = Mode::ReadOnly(reason);
    }
    session
        .perms
        .retain(|p| matches!(p, Perm::RunView | Perm::LicenseView));
    session
}

/// Gate for a Tauri command.
///
/// # Errors
/// `LICENSE_REQUIRED` with no session; `PERMISSION_DENIED` when the permission is missing.
pub fn require(session: Option<&Session>, perm: Perm) -> Result<(), LicensingError> {
    let s = session.ok_or(LicensingError::LicenseRequired)?;
    if s.perms.contains(&perm) {
        Ok(())
    } else {
        Err(LicensingError::PermissionDenied(perm))
    }
}
