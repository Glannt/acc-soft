//! Versions of source profiles and comparison pairs in `mapping_profile`
//! (migration 0004, WF-003). Append-only: the newest version is active, an old
//! version is restored by saving it again.

use std::fmt;

use rusqlite::{Connection, OptionalExtension, params};
use serde::Serialize;
use serde::de::DeserializeOwned;
use serde_json::Value;

use crate::profile::{
    DailyLayout, DailyProfile, InvoiceLayout, InvoiceProfile, ProfileError, ReturnProfile,
    SourceCodes,
};
use crate::time::now_vietnam_iso;

const MAX_NOTE_CHARS: usize = 200;

/// What a profile maps (`mapping_profile.kind`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "SCREAMING_SNAKE_CASE")]
pub enum ProfileKind {
    DailySummary,
    InvoiceDetail,
    Reconcile,
    /// Returns export (WF-060).
    ReturnDetail,
    /// Short codes of the source files (BC, HDCT, HDTH), migration 0008.
    SourceCodes,
}

impl ProfileKind {
    #[must_use]
    pub fn as_str(self) -> &'static str {
        match self {
            Self::DailySummary => "DAILY_SUMMARY",
            Self::InvoiceDetail => "INVOICE_DETAIL",
            Self::Reconcile => "RECONCILE",
            Self::ReturnDetail => "RETURN_DETAIL",
            Self::SourceCodes => "SOURCE_CODES",
        }
    }
}

/// One stored version.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct StoredProfile {
    pub version: i64,
    pub definition: Value,
    pub note: Option<String>,
    pub created_at: String,
}

/// Why a profile could not be loaded or saved.
#[derive(Debug)]
pub enum ProfileStoreError {
    /// The definition breaks the profile rules; nothing was saved.
    Invalid(Vec<ProfileError>),
    /// Same as the active version; nothing was saved.
    Unchanged,
    /// The active version cannot be read by this build.
    Corrupt {
        kind: ProfileKind,
        version: i64,
    },
    Sqlite(rusqlite::Error),
}

impl ProfileStoreError {
    #[must_use]
    pub fn code(&self) -> &'static str {
        match self {
            Self::Invalid(_) => "PROFILE_INVALID",
            Self::Unchanged => "PROFILE_UNCHANGED",
            Self::Corrupt { .. } => "PROFILE_CORRUPT",
            Self::Sqlite(_) => "DATABASE_ERROR",
        }
    }

    /// Each rule the definition broke (empty for other errors).
    #[must_use]
    pub fn details(&self) -> &[ProfileError] {
        match self {
            Self::Invalid(errors) => errors,
            _ => &[],
        }
    }
}

impl fmt::Display for ProfileStoreError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Invalid(errors) => {
                let messages: Vec<&str> = errors.iter().map(|e| e.message.as_str()).collect();
                write!(f, "Cấu hình mapping chưa hợp lệ: {}", messages.join(" "))
            }
            Self::Unchanged => write!(f, "Cấu hình không đổi so với phiên bản đang dùng."),
            Self::Corrupt { kind, version } => write!(
                f,
                "Không đọc được cấu hình mapping {} phiên bản {version}. \
                 Hãy lưu lại hoặc khôi phục một phiên bản khác trước khi nhập.",
                kind.as_str()
            ),
            Self::Sqlite(error) => write!(f, "database error: {error}"),
        }
    }
}

impl std::error::Error for ProfileStoreError {}

impl From<rusqlite::Error> for ProfileStoreError {
    fn from(error: rusqlite::Error) -> Self {
        Self::Sqlite(error)
    }
}

fn stored(row: &rusqlite::Row<'_>) -> rusqlite::Result<StoredProfile> {
    let json: String = row.get(1)?;
    let definition = serde_json::from_str(&json).map_err(|error| {
        rusqlite::Error::FromSqlConversionFailure(1, rusqlite::types::Type::Text, Box::new(error))
    })?;
    Ok(StoredProfile {
        version: row.get(0)?,
        definition,
        note: row.get(2)?,
        created_at: row.get(3)?,
    })
}

/// The newest version of `kind`, if any.
///
/// # Errors
///
/// A database error when the table cannot be read.
pub fn active(conn: &Connection, kind: ProfileKind) -> rusqlite::Result<Option<StoredProfile>> {
    conn.query_row(
        "SELECT version, definition_json, note, created_at FROM mapping_profile
         WHERE kind = ?1 ORDER BY version DESC LIMIT 1",
        [kind.as_str()],
        stored,
    )
    .optional()
}

/// Every version of `kind`, newest first.
///
/// # Errors
///
/// A database error when the table cannot be read.
pub fn history(conn: &Connection, kind: ProfileKind) -> rusqlite::Result<Vec<StoredProfile>> {
    let mut statement = conn.prepare(
        "SELECT version, definition_json, note, created_at FROM mapping_profile
         WHERE kind = ?1 ORDER BY version DESC",
    )?;
    statement.query_map([kind.as_str()], stored)?.collect()
}

/// The active version parsed as `T`; the built-in `T::default()` as
/// version 1 if the table is empty (a ledger migrated without seed rows).
///
/// # Errors
///
/// [`ProfileStoreError::Corrupt`] when the stored JSON does not fit `T`.
pub fn active_typed<T: DeserializeOwned + Default>(
    conn: &Connection,
    kind: ProfileKind,
) -> Result<(i64, T), ProfileStoreError> {
    match active(conn, kind)? {
        None => Ok((1, T::default())),
        Some(stored) => serde_json::from_value(stored.definition)
            .map(|profile| (stored.version, profile))
            .map_err(|_| ProfileStoreError::Corrupt {
                kind,
                version: stored.version,
            }),
    }
}

/// Stores an already-validated `profile` as the next version of `kind`.
///
/// # Errors
///
/// [`ProfileStoreError::Unchanged`] when it equals the active version, or a
/// database error.
pub fn append<T: Serialize>(
    conn: &Connection,
    kind: ProfileKind,
    profile: &T,
    note: Option<&str>,
) -> Result<StoredProfile, ProfileStoreError> {
    let definition = serde_json::to_value(profile).map_err(|error| {
        ProfileStoreError::Invalid(vec![ProfileError::new(
            "PROFILE_UNSERIALIZABLE",
            error.to_string(),
        )])
    })?;
    let current = active(conn, kind)?;
    if current
        .as_ref()
        .is_some_and(|stored| stored.definition == definition)
    {
        return Err(ProfileStoreError::Unchanged);
    }
    let version = current.map_or(1, |stored| stored.version) + 1;
    let note = note
        .map(str::trim)
        .filter(|note| !note.is_empty())
        .map(|note| note.chars().take(MAX_NOTE_CHARS).collect::<String>());
    let created_at = now_vietnam_iso();
    conn.execute(
        "INSERT INTO mapping_profile (kind, version, definition_json, note, created_at)
         VALUES (?1, ?2, ?3, ?4, ?5)",
        params![
            kind.as_str(),
            version,
            definition.to_string(),
            note,
            created_at
        ],
    )?;
    log::info!(
        "mapping profile saved: kind={} version={version}",
        kind.as_str()
    );
    Ok(StoredProfile {
        version,
        definition,
        note,
        created_at,
    })
}

/// Active end-of-day profile and its version.
///
/// # Errors
///
/// See [`active_typed`].
pub fn active_daily(conn: &Connection) -> Result<(i64, DailyProfile), ProfileStoreError> {
    active_typed(conn, ProfileKind::DailySummary)
}

/// Active end-of-day layout, ready for the parser.
///
/// # Errors
///
/// See [`active_typed`]; a stored profile that no longer validates is corrupt.
pub fn active_daily_layout(conn: &Connection) -> Result<(i64, DailyLayout), ProfileStoreError> {
    let (version, profile) = active_daily(conn)?;
    let layout = profile.validate().map_err(|_| ProfileStoreError::Corrupt {
        kind: ProfileKind::DailySummary,
        version,
    })?;
    Ok((version, layout))
}

/// Validates and saves an end-of-day profile.
///
/// # Errors
///
/// [`ProfileStoreError::Invalid`], [`ProfileStoreError::Unchanged`] or a
/// database error.
pub fn save_daily(
    conn: &Connection,
    profile: &DailyProfile,
    note: Option<&str>,
) -> Result<StoredProfile, ProfileStoreError> {
    profile.validate().map_err(ProfileStoreError::Invalid)?;
    append(conn, ProfileKind::DailySummary, profile, note)
}

/// Active invoice-detail profile and its version.
///
/// # Errors
///
/// See [`active_typed`].
pub fn active_invoice(conn: &Connection) -> Result<(i64, InvoiceProfile), ProfileStoreError> {
    active_typed(conn, ProfileKind::InvoiceDetail)
}

/// Active invoice-detail layout, ready for the parser.
///
/// # Errors
///
/// See [`active_typed`]; a stored profile that no longer validates is corrupt.
pub fn active_invoice_layout(conn: &Connection) -> Result<(i64, InvoiceLayout), ProfileStoreError> {
    let (version, profile) = active_invoice(conn)?;
    let layout = profile.validate().map_err(|_| ProfileStoreError::Corrupt {
        kind: ProfileKind::InvoiceDetail,
        version,
    })?;
    Ok((version, layout))
}

/// Validates and saves an invoice-detail profile.
///
/// # Errors
///
/// [`ProfileStoreError::Invalid`], [`ProfileStoreError::Unchanged`] or a
/// database error.
pub fn save_invoice(
    conn: &Connection,
    profile: &InvoiceProfile,
    note: Option<&str>,
) -> Result<StoredProfile, ProfileStoreError> {
    profile.validate().map_err(ProfileStoreError::Invalid)?;
    append(conn, ProfileKind::InvoiceDetail, profile, note)
}

/// Active returns-export profile and its version.
///
/// # Errors
///
/// See [`active_typed`].
pub fn active_return(conn: &Connection) -> Result<(i64, ReturnProfile), ProfileStoreError> {
    active_typed(conn, ProfileKind::ReturnDetail)
}

/// Validates and saves a returns-export profile.
///
/// # Errors
///
/// [`ProfileStoreError::Invalid`], [`ProfileStoreError::Unchanged`] or a
/// database error.
pub fn save_return(
    conn: &Connection,
    profile: &ReturnProfile,
    note: Option<&str>,
) -> Result<StoredProfile, ProfileStoreError> {
    profile.validate().map_err(ProfileStoreError::Invalid)?;
    append(conn, ProfileKind::ReturnDetail, profile, note)
}

/// Active short codes of the source files and their version.
///
/// # Errors
///
/// See [`active_typed`].
pub fn active_source_codes(conn: &Connection) -> Result<(i64, SourceCodes), ProfileStoreError> {
    active_typed(conn, ProfileKind::SourceCodes)
}

/// Validates and saves the short codes of the source files.
///
/// # Errors
///
/// [`ProfileStoreError::Invalid`], [`ProfileStoreError::Unchanged`] or a
/// database error.
pub fn save_source_codes(
    conn: &Connection,
    codes: &SourceCodes,
    note: Option<&str>,
) -> Result<StoredProfile, ProfileStoreError> {
    codes.validate().map_err(ProfileStoreError::Invalid)?;
    append(conn, ProfileKind::SourceCodes, codes, note)
}
