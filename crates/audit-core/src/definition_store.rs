//! User-defined definitions and their lifecycle (CR-002, ADR-012 §5, WF-071).
//!
//! Source schemas, reconcile sets and criteria sets are saved as validated
//! JSON, versioned and append-only (`config_definition`, migration 0009). The
//! lifecycle is a log of status events (`config_status_event`); the status of
//! a version is its latest event. A production run only takes an `ACTIVE`
//! version; a trial run may take a draft (ADR-012 §5). The user approves their
//! own definitions (Q-1): the actor is passed by the caller ([`LOCAL_USER`] until
//! sign-in supplies the account id).

use std::fmt;

use crate::criteria::{Classification, CriteriaSet, Criterion};
use crate::reconcile_tables::ReconcileSet;
use import_engine::profile::ProfileError;
use import_engine::source_schema::SourceSchema;
use import_engine::time::now_vietnam_iso;
use rusqlite::{Connection, OptionalExtension, Transaction, params};
use serde::de::DeserializeOwned;
use serde::{Deserialize, Serialize};
use serde_json::Value;
use sha2::{Digest, Sha256};

/// Who acts while there are no accounts (CR-002 Q-1).
pub const LOCAL_USER: &str = "LOCAL_USER";
const MAX_KEY_CHARS: usize = 64;
const MAX_REASON_CHARS: usize = 300;
/// Largest definition accepted, in bytes of canonical JSON.
pub const MAX_DEFINITION_BYTES: usize = 256 * 1024;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "SCREAMING_SNAKE_CASE")]
pub enum DefinitionKind {
    SourceSchema,
    ReconcileSet,
    CriteriaSet,
    /// CR-033: one criterion of the shared library.
    Criterion,
    /// CR-044 §5: the conditions of one "Phân loại" step.
    Classification,
}

impl DefinitionKind {
    #[must_use]
    pub fn as_str(self) -> &'static str {
        match self {
            Self::SourceSchema => "SOURCE_SCHEMA",
            Self::ReconcileSet => "RECONCILE_SET",
            Self::CriteriaSet => "CRITERIA_SET",
            Self::Criterion => "CRITERION",
            Self::Classification => "CLASSIFICATION",
        }
    }

    #[must_use]
    pub fn parse(text: &str) -> Option<Self> {
        [
            Self::SourceSchema,
            Self::ReconcileSet,
            Self::CriteriaSet,
            Self::Criterion,
            Self::Classification,
        ]
        .into_iter()
        .find(|kind| kind.as_str() == text)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "SCREAMING_SNAKE_CASE")]
pub enum DefinitionStatus {
    Draft,
    Validated,
    Approved,
    Active,
    Deprecated,
    Archived,
    Rejected,
}

impl DefinitionStatus {
    const ALL: [Self; 7] = [
        Self::Draft,
        Self::Validated,
        Self::Approved,
        Self::Active,
        Self::Deprecated,
        Self::Archived,
        Self::Rejected,
    ];

    #[must_use]
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Draft => "DRAFT",
            Self::Validated => "VALIDATED",
            Self::Approved => "APPROVED",
            Self::Active => "ACTIVE",
            Self::Deprecated => "DEPRECATED",
            Self::Archived => "ARCHIVED",
            Self::Rejected => "REJECTED",
        }
    }

    fn parse(text: &str) -> Option<Self> {
        Self::ALL.into_iter().find(|status| status.as_str() == text)
    }

    /// Allowed next statuses. `DEPRECATED → ACTIVE` is the rollback to a
    /// previously approved version.
    #[must_use]
    pub fn next(self) -> &'static [Self] {
        match self {
            Self::Draft => &[Self::Validated, Self::Rejected, Self::Archived],
            Self::Validated => &[Self::Approved, Self::Rejected, Self::Archived],
            Self::Approved | Self::Deprecated => &[Self::Active, Self::Archived],
            Self::Active => &[Self::Deprecated],
            Self::Rejected => &[Self::Archived],
            Self::Archived => &[],
        }
    }

    /// May run in a trial run (results are not stored as audit results).
    #[must_use]
    pub fn runs_in_trial(self) -> bool {
        !matches!(self, Self::Rejected | Self::Archived)
    }
}

/// One stored version with its current status.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct StoredDefinition {
    pub kind: DefinitionKind,
    pub key: String,
    pub version: i64,
    pub definition: Value,
    pub sha256: String,
    pub status: DefinitionStatus,
    pub author: String,
    pub change_reason: Option<String>,
    pub created_at: String,
}

/// One lifecycle event.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct StatusEvent {
    pub version: i64,
    pub status: DefinitionStatus,
    pub actor: String,
    pub reason: Option<String>,
    pub at: String,
}

/// Production or trial (ADR-012 §5).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum RunMode {
    #[default]
    Production,
    Trial,
}

#[derive(Debug)]
pub enum DefinitionError {
    /// The definition broke rules; one entry per problem.
    Invalid(Vec<ProfileError>),
    /// Same content as the newest version.
    Unchanged {
        version: i64,
    },
    NotFound,
    Transition {
        from: DefinitionStatus,
        to: DefinitionStatus,
    },
    /// No version may run in this mode.
    NotRunnable,
    Corrupt(String),
    Sqlite(rusqlite::Error),
}

impl DefinitionError {
    #[must_use]
    pub fn code(&self) -> &'static str {
        match self {
            Self::Invalid(_) => "DEFINITION_INVALID",
            Self::Unchanged { .. } => "DEFINITION_UNCHANGED",
            Self::NotFound => "DEFINITION_NOT_FOUND",
            Self::Transition { .. } => "DEFINITION_TRANSITION_INVALID",
            Self::NotRunnable => "DEFINITION_NOT_RUNNABLE",
            Self::Corrupt(_) => "DEFINITION_CORRUPT",
            Self::Sqlite(_) => "DATABASE_ERROR",
        }
    }

    #[must_use]
    pub fn details(&self) -> &[ProfileError] {
        match self {
            Self::Invalid(details) => details,
            _ => &[],
        }
    }
}

fn label(status: DefinitionStatus) -> &'static str {
    match status {
        DefinitionStatus::Draft => "Nháp",
        DefinitionStatus::Validated => "Đã kiểm tra",
        DefinitionStatus::Approved => "Đã duyệt",
        DefinitionStatus::Active => "Đang dùng",
        DefinitionStatus::Deprecated => "Ngừng dùng",
        DefinitionStatus::Archived => "Lưu trữ",
        DefinitionStatus::Rejected => "Từ chối",
    }
}

impl fmt::Display for DefinitionError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Invalid(details) => write!(
                f,
                "{}",
                details
                    .iter()
                    .map(|d| d.message.as_str())
                    .collect::<Vec<_>>()
                    .join("\n")
            ),
            Self::Unchanged { version } => {
                write!(f, "Nội dung giống phiên bản {version}; không lưu thêm.")
            }
            Self::NotFound => write!(f, "Không tìm thấy định nghĩa này."),
            Self::Transition { from, to } => write!(
                f,
                "Không chuyển được từ “{}” sang “{}”.",
                label(*from),
                label(*to)
            ),
            Self::NotRunnable => write!(
                f,
                "Chưa có phiên bản “Đang dùng”; lần chạy thật chỉ dùng bản đã duyệt và đang dùng."
            ),
            Self::Corrupt(message) => write!(f, "Dữ liệu định nghĩa hỏng: {message}"),
            Self::Sqlite(error) => write!(f, "Lỗi cơ sở dữ liệu: {error}"),
        }
    }
}

impl std::error::Error for DefinitionError {}

impl From<rusqlite::Error> for DefinitionError {
    fn from(error: rusqlite::Error) -> Self {
        Self::Sqlite(error)
    }
}

fn problem(code: &'static str, message: impl Into<String>) -> ProfileError {
    ProfileError::new(code, message.into())
}

fn valid_key(key: &str) -> bool {
    !key.is_empty()
        && key.len() <= MAX_KEY_CHARS
        && key.starts_with(|c: char| c.is_ascii_lowercase() || c.is_ascii_digit())
        && key
            .chars()
            .all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == '_' || c == '-')
}

/// Canonical text: keys sorted (`serde_json` maps are ordered), no spaces.
fn canonical(value: &Value) -> String {
    value.to_string()
}

fn sha256(text: &str) -> String {
    use std::fmt::Write;
    Sha256::digest(text.as_bytes())
        .iter()
        .fold(String::with_capacity(64), |mut hex, byte| {
            let _ = write!(hex, "{byte:02x}");
            hex
        })
}

fn checked<T: DeserializeOwned + Serialize>(
    definition: &Value,
    validate: impl Fn(&T) -> Result<(), Vec<ProfileError>>,
) -> Result<Value, DefinitionError> {
    let parsed: T = serde_json::from_value(definition.clone()).map_err(|error| {
        DefinitionError::Invalid(vec![problem(
            "DEFINITION_SHAPE_INVALID",
            format!("Định nghĩa không đúng cấu trúc: {error}"),
        )])
    })?;
    validate(&parsed).map_err(DefinitionError::Invalid)?;
    serde_json::to_value(&parsed).map_err(|error| DefinitionError::Corrupt(error.to_string()))
}

/// Checks a definition of `kind` and returns its canonical JSON value.
///
/// # Errors
///
/// [`DefinitionError::Invalid`] with every problem found.
pub fn validate_definition(
    kind: DefinitionKind,
    definition: &Value,
) -> Result<Value, DefinitionError> {
    match kind {
        DefinitionKind::SourceSchema => checked(definition, SourceSchema::validate),
        DefinitionKind::ReconcileSet => checked(definition, ReconcileSet::validate),
        DefinitionKind::CriteriaSet => checked(definition, CriteriaSet::validate),
        DefinitionKind::Criterion => checked(definition, Criterion::validate_library),
        DefinitionKind::Classification => checked(definition, Classification::validate),
    }
}

fn clean_reason(reason: Option<&str>) -> Result<Option<String>, DefinitionError> {
    let reason = reason.map(str::trim).filter(|r| !r.is_empty());
    if reason.is_some_and(|r| r.chars().count() > MAX_REASON_CHARS) {
        return Err(DefinitionError::Invalid(vec![problem(
            "DEFINITION_REASON_TOO_LONG",
            format!("Lý do tối đa {MAX_REASON_CHARS} ký tự."),
        )]));
    }
    Ok(reason.map(str::to_string))
}

fn current_status(
    conn: &Connection,
    kind: DefinitionKind,
    key: &str,
    version: i64,
) -> Result<Option<DefinitionStatus>, DefinitionError> {
    let status: Option<String> = conn
        .query_row(
            "SELECT status FROM config_status_event
             WHERE kind = ?1 AND def_key = ?2 AND version = ?3
             ORDER BY event_id DESC LIMIT 1",
            params![kind.as_str(), key, version],
            |row| row.get(0),
        )
        .optional()?;
    status
        .map(|text| {
            DefinitionStatus::parse(&text)
                .ok_or_else(|| DefinitionError::Corrupt(format!("trạng thái “{text}”")))
        })
        .transpose()
}

fn record(
    tx: &Transaction<'_>,
    actor: &str,
    kind: DefinitionKind,
    key: &str,
    version: i64,
    status: DefinitionStatus,
    reason: Option<&str>,
) -> Result<(), DefinitionError> {
    tx.execute(
        "INSERT INTO config_status_event (kind, def_key, version, status, actor, reason, at)
         VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7)",
        params![
            kind.as_str(),
            key,
            version,
            status.as_str(),
            actor,
            reason,
            now_vietnam_iso()
        ],
    )?;
    Ok(())
}

/// Validates and saves a new version as `DRAFT`; returns its number.
///
/// # Errors
///
/// Invalid key or definition, unchanged content, database errors.
pub fn save_draft(
    conn: &mut Connection,
    actor: &str,
    kind: DefinitionKind,
    key: &str,
    definition: &Value,
    reason: Option<&str>,
) -> Result<i64, DefinitionError> {
    let tx = conn.transaction()?;
    let version = insert_draft(&tx, actor, kind, key, definition, reason)?;
    tx.commit()?;
    Ok(version)
}

/// [`save_draft`] inside the caller's transaction.
pub(crate) fn insert_draft(
    tx: &Transaction<'_>,
    actor: &str,
    kind: DefinitionKind,
    key: &str,
    definition: &Value,
    reason: Option<&str>,
) -> Result<i64, DefinitionError> {
    let (text, hash, reason) = prepared(kind, key, definition, reason)?;
    let newest: Option<(i64, String)> = tx
        .query_row(
            "SELECT version, sha256 FROM config_definition
             WHERE kind = ?1 AND def_key = ?2 ORDER BY version DESC LIMIT 1",
            params![kind.as_str(), key],
            |row| Ok((row.get(0)?, row.get(1)?)),
        )
        .optional()?;
    if let Some((version, existing)) = &newest {
        if *existing == hash {
            return Err(DefinitionError::Unchanged { version: *version });
        }
    }
    let version = newest.map_or(1, |(version, _)| version + 1);
    tx.execute(
        "INSERT INTO config_definition
             (kind, def_key, version, definition_json, sha256, author, change_reason, created_at)
         VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8)",
        params![
            kind.as_str(),
            key,
            version,
            text,
            hash,
            actor,
            reason,
            now_vietnam_iso()
        ],
    )?;
    record(
        tx,
        actor,
        kind,
        key,
        version,
        DefinitionStatus::Draft,
        reason.as_deref(),
    )?;
    Ok(version)
}

/// A definition checked for saving: its canonical text, SHA-256 and reason.
fn prepared(
    kind: DefinitionKind,
    key: &str,
    definition: &Value,
    reason: Option<&str>,
) -> Result<(String, String, Option<String>), DefinitionError> {
    if !valid_key(key) {
        return Err(DefinitionError::Invalid(vec![problem(
            "DEFINITION_KEY_INVALID",
            format!(
                "Mã định nghĩa “{key}” chỉ gồm a–z, 0–9, _ và -, tối đa {MAX_KEY_CHARS} ký tự."
            ),
        )]));
    }
    let value = validate_definition(kind, definition)?;
    let text = canonical(&value);
    if text.len() > MAX_DEFINITION_BYTES {
        return Err(DefinitionError::Invalid(vec![problem(
            "DEFINITION_TOO_LARGE",
            format!(
                "Định nghĩa quá lớn (tối đa {} KB).",
                MAX_DEFINITION_BYTES / 1024
            ),
        )]));
    }
    let reason = clean_reason(reason)?;
    let hash = sha256(&text);
    Ok((text, hash, reason))
}

/// CR-023 §3.5 "Lưu" (owner decision, 10/12/2026): rewrites the content of
/// the newest version of `key` in place and returns its number; v1 when the
/// key has none. Nothing makes a second version any more (CR-041). The
/// rewrite is recorded as a `DRAFT` event, so an approval of
/// the old content never carries over to the new one.
///
/// # Errors
///
/// As [`save_draft`], except that unchanged content is not an error.
pub fn save_overwrite(
    conn: &mut Connection,
    actor: &str,
    kind: DefinitionKind,
    key: &str,
    definition: &Value,
    reason: Option<&str>,
) -> Result<i64, DefinitionError> {
    let newest: Option<(i64, String)> = conn
        .query_row(
            "SELECT version, sha256 FROM config_definition
             WHERE kind = ?1 AND def_key = ?2 ORDER BY version DESC LIMIT 1",
            params![kind.as_str(), key],
            |row| Ok((row.get(0)?, row.get(1)?)),
        )
        .optional()?;
    let Some((version, _)) = newest else {
        return save_draft(conn, actor, kind, key, definition, reason);
    };
    let (text, hash, reason) = prepared(kind, key, definition, reason)?;
    let tx = conn.transaction()?;
    let changed = tx.execute(
        "UPDATE config_definition SET definition_json = ?4, sha256 = ?5, change_reason = ?6
         WHERE kind = ?1 AND def_key = ?2 AND version = ?3 AND sha256 <> ?5",
        params![kind.as_str(), key, version, text, hash, reason],
    )?;
    if changed > 0 {
        record(
            &tx,
            actor,
            kind,
            key,
            version,
            DefinitionStatus::Draft,
            Some("Ghi đè khi Lưu"),
        )?;
    }
    tx.commit()?;
    Ok(version)
}

/// CR-044 §5: stores the conditions of a "Phân loại" step and returns their
/// (key, version): those of `based_on` when nothing changed, else a new key.
/// A stored classification is never rewritten here: the step's outputs repeat
/// its classes, so a workflow that was not saved, or another one, would no
/// longer match it.
///
/// # Errors
///
/// As [`save_draft`].
pub fn save_classification(
    conn: &mut Connection,
    actor: &str,
    based_on: Option<&str>,
    definition: &Value,
) -> Result<(String, i64), DefinitionError> {
    let kind = DefinitionKind::Classification;
    if let Some(key) = based_on {
        let (_, hash, _) = prepared(kind, key, definition, None)?;
        let same = versions(conn, kind, key)?
            .into_iter()
            .find(|v| v.sha256 == hash && v.status.runs_in_trial());
        if let Some(same) = same {
            return Ok((key.to_string(), same.version));
        }
    }
    let key = format!("phan-loai-{}", uuid::Uuid::new_v4().simple());
    let version = save_draft(conn, actor, kind, &key, definition, None)?;
    Ok((key, version))
}

/// CR-042 §2: `true` when `actor` made definition `key`, or no such
/// definition exists yet. The maker is the first entry of the append-only
/// status log, so a later save by someone else does not change it.
///
/// # Errors
///
/// A database error.
pub fn is_owner_or_new(
    conn: &Connection,
    kind: DefinitionKind,
    key: &str,
    actor: &str,
) -> rusqlite::Result<bool> {
    let first: Option<String> = conn
        .query_row(
            "SELECT actor FROM config_status_event
             WHERE kind = ?1 AND def_key = ?2 ORDER BY event_id LIMIT 1",
            params![kind.as_str(), key],
            |row| row.get(0),
        )
        .optional()?;
    Ok(first.is_none_or(|maker| maker == actor))
}

/// What saving a library criterion did to the sets that copy it (CR-033).
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct LibrarySave {
    pub version: i64,
    /// Criteria sets and classifications whose copy was rewritten.
    pub updated: Vec<String>,
    /// Those left as they were: the update made them invalid.
    pub refused: Vec<(String, Vec<ProfileError>)>,
}

/// CR-033 §2.1: saves library criterion `key` ("Lưu", as
/// [`save_overwrite`]) and rewrites, in the newest version of every criteria
/// set and classification, each criterion whose `lib` is `key` with the library's content (its
/// id in the set stays). A set the new content makes invalid is left as it
/// was and listed in [`LibrarySave::refused`].
///
/// # Errors
///
/// As [`save_overwrite`] for the criterion itself; database errors.
pub fn save_library_criterion(
    conn: &mut Connection,
    actor: &str,
    key: &str,
    definition: &Value,
    reason: Option<&str>,
) -> Result<LibrarySave, DefinitionError> {
    let version = save_overwrite(
        conn,
        actor,
        DefinitionKind::Criterion,
        key,
        definition,
        reason,
    )?;
    let stored = load(conn, DefinitionKind::Criterion, key, version)?;
    let library: Criterion = serde_json::from_value(stored.definition)
        .map_err(|error| DefinitionError::Corrupt(error.to_string()))?;
    let mut done = LibrarySave {
        version,
        updated: Vec::new(),
        refused: Vec::new(),
    };
    let mut sets = latest(conn, DefinitionKind::CriteriaSet)?;
    sets.extend(latest(conn, DefinitionKind::Classification)?);
    for set in sets {
        let mut value = set.definition;
        let Ok(mut criteria) = serde_json::from_value::<Vec<Criterion>>(value["criteria"].clone())
        else {
            continue;
        };
        let mut uses = false;
        for criterion in criteria
            .iter_mut()
            .filter(|c| c.lib.as_deref() == Some(key))
        {
            *criterion = Criterion {
                id: criterion.id.clone(),
                lib: criterion.lib.clone(),
                ..library.clone()
            };
            uses = true;
        }
        if !uses {
            continue;
        }
        value["criteria"] = serde_json::to_value(&criteria)
            .map_err(|error| DefinitionError::Corrupt(error.to_string()))?;
        match save_overwrite(
            conn,
            actor,
            set.kind,
            &set.key,
            &value,
            Some("Cập nhật tiêu chí thư viện"),
        ) {
            Ok(_) => done.updated.push(set.key),
            Err(DefinitionError::Invalid(problems)) => done.refused.push((set.key, problems)),
            Err(other) => return Err(other),
        }
    }
    Ok(done)
}

/// CR-033 (Q-33.2) "Xóa" of a library criterion: its newest version becomes
/// `ARCHIVED` (an `ACTIVE` one is `DEPRECATED` first). Nothing is deleted;
/// the sets that copy it keep their copy.
///
/// # Errors
///
/// [`DefinitionError::NotFound`] when `key` has no version; database errors.
pub fn archive_library_criterion(
    conn: &mut Connection,
    actor: &str,
    key: &str,
) -> Result<(), DefinitionError> {
    let kind = DefinitionKind::Criterion;
    let version = versions(conn, kind, key)?
        .first()
        .map(|v| v.version)
        .ok_or(DefinitionError::NotFound)?;
    let reason = Some("Xóa khỏi thư viện");
    match current_status(conn, kind, key, version)?.ok_or(DefinitionError::NotFound)? {
        DefinitionStatus::Archived => Ok(()),
        DefinitionStatus::Active => {
            transition(
                conn,
                actor,
                kind,
                key,
                version,
                DefinitionStatus::Deprecated,
                reason,
            )?;
            transition(
                conn,
                actor,
                kind,
                key,
                version,
                DefinitionStatus::Archived,
                reason,
            )
        }
        _ => transition(
            conn,
            actor,
            kind,
            key,
            version,
            DefinitionStatus::Archived,
            reason,
        ),
    }
}

/// Moves a version to `to`. `VALIDATED` re-checks the stored definition;
/// `ACTIVE` retires the version that was active (→ `DEPRECATED`), so at
/// most one version of a key is active.
///
/// # Errors
///
/// Unknown version, a transition the lifecycle does not allow, a definition
/// that no longer validates, database errors.
pub fn transition(
    conn: &mut Connection,
    actor: &str,
    kind: DefinitionKind,
    key: &str,
    version: i64,
    to: DefinitionStatus,
    reason: Option<&str>,
) -> Result<(), DefinitionError> {
    let reason = clean_reason(reason)?;
    let tx = conn.transaction()?;
    let from = current_status(&tx, kind, key, version)?.ok_or(DefinitionError::NotFound)?;
    if !from.next().contains(&to) {
        return Err(DefinitionError::Transition { from, to });
    }
    if to == DefinitionStatus::Validated {
        let stored = load(&tx, kind, key, version)?;
        validate_definition(kind, &stored.definition)?;
    }
    if to == DefinitionStatus::Active {
        if let Some(active) = active_version(&tx, kind, key)? {
            record(
                &tx,
                actor,
                kind,
                key,
                active,
                DefinitionStatus::Deprecated,
                Some("Thay bằng phiên bản mới"),
            )?;
        }
    }
    record(&tx, actor, kind, key, version, to, reason.as_deref())?;
    tx.commit()?;
    Ok(())
}

fn active_version(
    conn: &Connection,
    kind: DefinitionKind,
    key: &str,
) -> Result<Option<i64>, DefinitionError> {
    let versions: Vec<i64> = conn
        .prepare("SELECT version FROM config_definition WHERE kind = ?1 AND def_key = ?2")?
        .query_map(params![kind.as_str(), key], |row| row.get(0))?
        .collect::<Result<_, _>>()?;
    for version in versions {
        if current_status(conn, kind, key, version)? == Some(DefinitionStatus::Active) {
            return Ok(Some(version));
        }
    }
    Ok(None)
}

/// One version with its current status.
///
/// # Errors
///
/// [`DefinitionError::NotFound`], corrupt rows, database errors.
pub fn load(
    conn: &Connection,
    kind: DefinitionKind,
    key: &str,
    version: i64,
) -> Result<StoredDefinition, DefinitionError> {
    let row: Option<(String, String, String, Option<String>, String)> = conn
        .query_row(
            "SELECT definition_json, sha256, author, change_reason, created_at
             FROM config_definition WHERE kind = ?1 AND def_key = ?2 AND version = ?3",
            params![kind.as_str(), key, version],
            |row| {
                Ok((
                    row.get(0)?,
                    row.get(1)?,
                    row.get(2)?,
                    row.get(3)?,
                    row.get(4)?,
                ))
            },
        )
        .optional()?;
    let (text, hash, author, change_reason, created_at) = row.ok_or(DefinitionError::NotFound)?;
    if sha256(&text) != hash {
        return Err(DefinitionError::Corrupt(
            "SHA-256 không khớp nội dung".to_string(),
        ));
    }
    let definition: Value =
        serde_json::from_str(&text).map_err(|error| DefinitionError::Corrupt(error.to_string()))?;
    let status = current_status(conn, kind, key, version)?
        .ok_or_else(|| DefinitionError::Corrupt("thiếu trạng thái".to_string()))?;
    Ok(StoredDefinition {
        kind,
        key: key.to_string(),
        version,
        definition,
        sha256: hash,
        status,
        author,
        change_reason,
        created_at,
    })
}

/// Every version of a key, newest first.
///
/// # Errors
///
/// Corrupt rows, database errors.
pub fn versions(
    conn: &Connection,
    kind: DefinitionKind,
    key: &str,
) -> Result<Vec<StoredDefinition>, DefinitionError> {
    let numbers: Vec<i64> = conn
        .prepare(
            "SELECT version FROM config_definition WHERE kind = ?1 AND def_key = ?2
             ORDER BY version DESC",
        )?
        .query_map(params![kind.as_str(), key], |row| row.get(0))?
        .collect::<Result<_, _>>()?;
    numbers
        .into_iter()
        .map(|version| load(conn, kind, key, version))
        .collect()
}

/// The newest version of every key of `kind`, by key.
///
/// # Errors
///
/// Corrupt rows, database errors.
pub fn latest(
    conn: &Connection,
    kind: DefinitionKind,
) -> Result<Vec<StoredDefinition>, DefinitionError> {
    let rows: Vec<(String, i64)> = conn
        .prepare(
            "SELECT def_key, MAX(version) FROM config_definition WHERE kind = ?1
             GROUP BY def_key ORDER BY def_key",
        )?
        .query_map(params![kind.as_str()], |row| Ok((row.get(0)?, row.get(1)?)))?
        .collect::<Result<_, _>>()?;
    rows.into_iter()
        .map(|(key, version)| load(conn, kind, &key, version))
        .collect()
}

/// Lifecycle events of a key, oldest first.
///
/// # Errors
///
/// Corrupt rows, database errors.
pub fn history(
    conn: &Connection,
    kind: DefinitionKind,
    key: &str,
) -> Result<Vec<StatusEvent>, DefinitionError> {
    let rows: Vec<(i64, String, String, Option<String>, String)> = conn
        .prepare(
            "SELECT version, status, actor, reason, at FROM config_status_event
             WHERE kind = ?1 AND def_key = ?2 ORDER BY event_id",
        )?
        .query_map(params![kind.as_str(), key], |row| {
            Ok((
                row.get(0)?,
                row.get(1)?,
                row.get(2)?,
                row.get(3)?,
                row.get(4)?,
            ))
        })?
        .collect::<Result<_, _>>()?;
    rows.into_iter()
        .map(|(version, status, actor, reason, at)| {
            Ok(StatusEvent {
                version,
                status: DefinitionStatus::parse(&status)
                    .ok_or_else(|| DefinitionError::Corrupt(format!("trạng thái “{status}”")))?,
                actor,
                reason,
                at,
            })
        })
        .collect()
}

/// The version a run uses. Production: the `ACTIVE` version (a pinned
/// version must itself be active). Trial: the pinned version, or else the
/// newest one, unless rejected or archived.
///
/// # Errors
///
/// [`DefinitionError::NotRunnable`] when no version may run in `mode`;
/// [`DefinitionError::NotFound`] for an unknown pinned version.
pub fn resolve_for_run(
    conn: &Connection,
    kind: DefinitionKind,
    key: &str,
    pinned: Option<i64>,
    mode: RunMode,
) -> Result<StoredDefinition, DefinitionError> {
    let chosen = match (pinned, mode) {
        (Some(version), _) => load(conn, kind, key, version)?,
        (None, RunMode::Production) => {
            let version = active_version(conn, kind, key)?.ok_or(DefinitionError::NotRunnable)?;
            load(conn, kind, key, version)?
        }
        (None, RunMode::Trial) => versions(conn, kind, key)?
            .into_iter()
            .next()
            .ok_or(DefinitionError::NotFound)?,
    };
    let runnable = match mode {
        RunMode::Production => chosen.status == DefinitionStatus::Active,
        RunMode::Trial => chosen.status.runs_in_trial(),
    };
    if runnable {
        Ok(chosen)
    } else {
        Err(DefinitionError::NotRunnable)
    }
}
