//! CR-040: a workflow sent to another account as an independent copy.
//!
//! A package holds one workflow version and the configurations its steps
//! read, nothing else: no author, draft, run, finding or source file. A
//! received package is untrusted; it is checked whole before anything is
//! written, and written in one transaction under new keys.

use std::collections::{BTreeMap, BTreeSet};
use std::fmt;

use rusqlite::{Connection, OptionalExtension, TransactionBehavior};
use serde::Serialize;
use serde_json::{Map, Value, json};
use uuid::Uuid;
use workflow_engine::validate_json;

use crate::definition_store::{self, DefinitionError, DefinitionKind, RunMode};
use crate::workflow_store::{self, DEFINITION_PARAMS, WorkflowEventKind, WorkflowStoreError};

pub const FORMAT: &str = "acc-soft.workflow-copy/1";
/// Largest package, in bytes of JSON. The Worker enforces the same limit.
pub const MAX_PACKAGE_BYTES: usize = 128 * 1024;
/// Longest part of the sender's configuration key kept in the new key.
const KEY_PREFIX_CHARS: usize = 50;

#[derive(Debug)]
pub enum CopyError {
    /// Made by a newer app: a format, step, field or operator unknown here.
    Unsupported,
    Corrupt,
    /// This step names a configuration that is missing.
    Incomplete(String),
    TooLarge,
    /// "Ghi đè" of a workflow someone else made, without the right to edit it.
    NotAllowed,
    Definition(DefinitionError),
    Workflow(WorkflowStoreError),
}

impl CopyError {
    #[must_use]
    pub fn code(&self) -> &'static str {
        match self {
            Self::Unsupported => "COPY_FORMAT_UNSUPPORTED",
            Self::Corrupt => "COPY_CORRUPT",
            Self::Incomplete(_) => "COPY_INCOMPLETE",
            Self::TooLarge => "COPY_TOO_LARGE",
            Self::NotAllowed => "PERMISSION_DENIED",
            Self::Definition(error) => error.code(),
            Self::Workflow(error) => error.code(),
        }
    }
}

impl fmt::Display for CopyError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Unsupported => write!(
                f,
                "Quy trình này được tạo từ bản Sổ Cái mới hơn. Cập nhật Sổ Cái rồi nhận lại."
            ),
            Self::Corrupt => write!(f, "Quy trình được gửi bị hỏng. Nhờ người gửi gửi lại."),
            Self::Incomplete(step) => write!(
                f,
                "Bước “{step}” dùng một cấu hình không có hoặc không dùng được. Mở bước này và chọn lại cấu hình."
            ),
            Self::TooLarge => write!(
                f,
                "Quy trình quá lớn để gửi (tối đa {} KB).",
                MAX_PACKAGE_BYTES / 1024
            ),
            Self::NotAllowed => write!(f, "Tài khoản không có quyền ghi đè quy trình này."),
            Self::Definition(error) => write!(f, "{error}"),
            Self::Workflow(error) => write!(f, "{error}"),
        }
    }
}

impl std::error::Error for CopyError {}

impl From<DefinitionError> for CopyError {
    fn from(error: DefinitionError) -> Self {
        Self::Definition(error)
    }
}

impl From<WorkflowStoreError> for CopyError {
    fn from(error: WorkflowStoreError) -> Self {
        Self::Workflow(error)
    }
}

impl From<rusqlite::Error> for CopyError {
    fn from(error: rusqlite::Error) -> Self {
        Self::Workflow(WorkflowStoreError::Sqlite(error))
    }
}

/// (kind, key, version) of a configuration.
type Reference = (&'static str, String, i64);

/// Packs saved version `version` of `key` under the name it is shown by.
///
/// # Errors
///
/// `COPY_INCOMPLETE` when a step's configuration cannot run, `COPY_TOO_LARGE`,
/// or the store's own errors.
pub fn pack(conn: &Connection, key: &str, version: i64) -> Result<Value, CopyError> {
    let (name, text) = workflow_store::shown_version(conn, key, version)?;
    let mut workflow = canonical_workflow(&text)?;
    workflow["name"] = json!(name);
    let mut definitions: BTreeMap<Reference, Value> = BTreeMap::new();
    for node in workflow["nodes"].as_array_mut().into_iter().flatten() {
        let step = node["id"].as_str().unwrap_or_default().to_string();
        for (kind, key_param, version_param) in DEFINITION_PARAMS {
            let Some(def_key) = node["params"][key_param].as_str().map(str::to_string) else {
                continue;
            };
            let pinned = node["params"][version_param].as_i64();
            let stored =
                definition_store::resolve_for_run(conn, kind, &def_key, pinned, RunMode::Trial)
                    .map_err(|error| match error {
                        DefinitionError::NotFound | DefinitionError::NotRunnable => {
                            CopyError::Incomplete(step.clone())
                        }
                        other => other.into(),
                    })?;
            node["params"][version_param] = json!(stored.version);
            let mut definition = definition_store::validate_definition(kind, &stored.definition)?;
            drop_library_links(&mut definition);
            definitions.insert((kind.as_str(), def_key, stored.version), definition);
        }
    }
    let definitions: Vec<Value> = definitions
        .into_iter()
        .map(|((kind, key, version), definition)| {
            json!({ "kind": kind, "key": key, "version": version, "definition": definition })
        })
        .collect();
    let package = json!({ "format": FORMAT, "workflow": workflow, "definitions": definitions });
    if package.to_string().len() > MAX_PACKAGE_BYTES {
        return Err(CopyError::TooLarge);
    }
    Ok(package)
}

/// A library criterion belongs to one database; its key means nothing in another.
fn drop_library_links(definition: &mut Value) {
    for criterion in definition["criteria"].as_array_mut().into_iter().flatten() {
        if let Some(criterion) = criterion.as_object_mut() {
            criterion.remove("lib");
        }
    }
}

/// SHA-256 of a package, so what is sent is what the sender read.
#[must_use]
pub fn sha256(package: &Value) -> String {
    workflow_store::sha256(&package.to_string())
}

/// The texts of one part of a package, for the sender to read before sending.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct TextGroup {
    pub part: String,
    pub texts: Vec<String>,
}

/// Fields that only hold a fixed word of the format, never what a user typed.
const FIXED_WORDS: [&str; 13] = [
    "type",
    "kind",
    "op",
    "node",
    "port",
    "on_missing",
    "blank_as",
    "report",
    "severity",
    "left_aggregation",
    "right_aggregation",
    "left_only",
    "right_only",
];

/// Every distinct text of a package made by [`pack`], except fixed words of
/// the format. The whole JSON is walked, so a field added later is shown too.
#[must_use]
pub fn texts(package: &Value) -> Vec<TextGroup> {
    fn walk(value: &Value, found: &mut BTreeSet<String>) {
        match value {
            Value::String(text) if !text.trim().is_empty() => {
                found.insert(text.clone());
            }
            Value::Array(items) => items.iter().for_each(|item| walk(item, found)),
            Value::Object(fields) => fields
                .iter()
                .filter(|(name, _)| !FIXED_WORDS.contains(&name.as_str()))
                .for_each(|(_, field)| walk(field, found)),
            _ => {}
        }
    }
    let group = |part: &Value, value: &Value| {
        let mut found = BTreeSet::new();
        walk(value, &mut found);
        TextGroup {
            part: part.as_str().unwrap_or_default().to_string(),
            texts: found.into_iter().collect(),
        }
    };
    let workflow = &package["workflow"];
    std::iter::once(group(&workflow["name"], workflow))
        .chain(
            package["definitions"]
                .as_array()
                .into_iter()
                .flatten()
                .map(|d| group(&d["definition"]["name"], &d["definition"])),
        )
        .collect()
}

/// The workflow JSON as this app writes it.
fn canonical_workflow(text: &str) -> Result<Value, CopyError> {
    let validated = validate_json(text).map_err(WorkflowStoreError::Invalid)?;
    serde_json::to_value(&validated.workflow).map_err(|_| CopyError::Corrupt)
}

/// `true` when everything in `sent` is still in `read`: this app understood
/// all of it. Fields `read` adds are defaults an older app did not write.
fn keeps_all(sent: &Value, read: &Value) -> bool {
    match (sent, read) {
        (Value::Object(sent), Value::Object(read)) => sent.iter().all(|(name, value)| {
            read.get(name)
                .map_or(value.is_null(), |kept| keeps_all(value, kept))
        }),
        (Value::Array(sent), Value::Array(read)) => {
            sent.len() == read.len() && sent.iter().zip(read).all(|(s, r)| keeps_all(s, r))
        }
        // `1` and `1.0` are the same canvas position.
        (Value::Number(sent), Value::Number(read)) => {
            sent == read || (sent.as_f64() == read.as_f64() && (sent.is_f64() || read.is_f64()))
        }
        _ => sent == read,
    }
}

/// A package that passed every check.
struct Checked {
    workflow: Value,
    definitions: BTreeMap<Reference, (DefinitionKind, Value)>,
}

fn checked(package: &Value) -> Result<Checked, CopyError> {
    if package.to_string().len() > MAX_PACKAGE_BYTES {
        return Err(CopyError::Corrupt);
    }
    match package["format"].as_str() {
        Some(FORMAT) => {}
        Some(_) => return Err(CopyError::Unsupported),
        None => return Err(CopyError::Corrupt),
    }
    let workflow = canonical_workflow(&package["workflow"].to_string()).map_err(|error| {
        let newer = matches!(&error, CopyError::Workflow(inner) if inner.details().iter().any(|d| {
            matches!(
                d.code,
                "WORKFLOW_SCHEMA_INVALID"
                    | "WORKFLOW_SCHEMA_VERSION"
                    | "NODE_TYPE_UNKNOWN"
                    | "NODE_RESERVED"
                    | "PARAM_UNKNOWN"
                    | "EDGE_PORT_UNKNOWN"
            )
        }));
        if newer { CopyError::Unsupported } else { error }
    })?;
    if !keeps_all(&package["workflow"], &workflow) {
        return Err(CopyError::Unsupported);
    }

    let mut definitions = BTreeMap::new();
    for item in package["definitions"]
        .as_array()
        .ok_or(CopyError::Corrupt)?
    {
        let (Some(kind), Some(key), Some(version)) = (
            item["kind"].as_str(),
            item["key"].as_str(),
            item["version"].as_i64(),
        ) else {
            return Err(CopyError::Corrupt);
        };
        let kind = DefinitionKind::parse(kind).ok_or(CopyError::Unsupported)?;
        let sent = &item["definition"];
        let mut read = definition_store::validate_definition(kind, sent).map_err(|error| {
            let newer = error
                .details()
                .iter()
                .any(|d| d.code == "DEFINITION_SHAPE_INVALID");
            if kind == DefinitionKind::Criterion {
                CopyError::Corrupt
            } else if newer {
                CopyError::Unsupported
            } else {
                error.into()
            }
        })?;
        if !keeps_all(sent, &read) {
            return Err(CopyError::Unsupported);
        }
        drop_library_links(&mut read);
        let reference = (kind.as_str(), key.to_string(), version);
        if definitions.insert(reference, (kind, read)).is_some() {
            return Err(CopyError::Corrupt);
        }
    }

    let mut used = BTreeSet::new();
    for node in workflow["nodes"].as_array().into_iter().flatten() {
        for (kind, key_param, version_param) in DEFINITION_PARAMS {
            let Some(key) = node["params"][key_param].as_str() else {
                continue;
            };
            let reference = node["params"][version_param]
                .as_i64()
                .map(|version| (kind.as_str(), key.to_string(), version))
                .filter(|reference| definitions.contains_key(reference))
                .ok_or_else(|| {
                    CopyError::Incomplete(node["id"].as_str().unwrap_or_default().to_string())
                })?;
            used.insert(reference);
        }
    }
    // A step can only name the kinds above, so this refuses CRITERION too.
    if used.len() != definitions.len() {
        return Err(CopyError::Corrupt);
    }
    Ok(Checked {
        workflow,
        definitions,
    })
}

/// What to do when a live workflow already has the received one's name (CR-045).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SameName {
    /// Store nothing and answer `WORKFLOW_NAME_TAKEN`, so the user chooses.
    Ask,
    /// Make a new workflow named "… (2)".
    New,
    /// Write over that workflow. `may_edit` = the account may edit workflows
    /// it did not make.
    Replace { may_edit: bool },
}

/// Stores a received package for `actor` and returns the workflow's key: a
/// new one, or the one of the same name when `on_same_name` says to write
/// over it. Transfer `transfer_id` is stored at most once: received again,
/// the same key comes back and nothing is written.
///
/// # Errors
///
/// `WORKFLOW_NAME_TAKEN` for [`SameName::Ask`], `PERMISSION_DENIED` when the
/// workflow to write over is not `actor`'s, any problem of the package, or a
/// database error; then nothing is stored.
pub fn receive(
    conn: &mut Connection,
    actor: &str,
    transfer_id: &str,
    package: &Value,
    on_same_name: SameName,
) -> Result<String, CopyError> {
    let Checked {
        mut workflow,
        definitions,
    } = checked(package)?;
    let tx = conn.transaction_with_behavior(TransactionBehavior::Immediate)?;
    let received: Option<String> = tx
        .query_row(
            "SELECT w.key FROM workflow_event e JOIN workflow w ON w.id = e.workflow_id
             WHERE e.kind IN ('CREATED', 'REPLACED') AND e.source_key = ?1",
            [transfer_id],
            |row| row.get(0),
        )
        .optional()?;
    if let Some(key) = received {
        return Ok(key);
    }

    let wanted = workflow["name"].as_str().unwrap_or_default().to_string();
    let target = match (workflow_store::same_name(&tx, &wanted)?, on_same_name) {
        (None, _) | (_, SameName::New) => None,
        (Some(_), SameName::Ask) => return Err(WorkflowStoreError::NameTaken.into()),
        (Some(key), SameName::Replace { may_edit }) => {
            if !may_edit && !workflow_store::is_owner(&tx, &key, actor)? {
                return Err(CopyError::NotAllowed);
            }
            Some(key)
        }
    };

    // Always new configurations: other workflows may read the old ones.
    let mut new_keys: BTreeMap<Reference, String> = BTreeMap::new();
    for (reference, (kind, definition)) in definitions {
        let prefix: String = reference.1.chars().take(KEY_PREFIX_CHARS).collect();
        let suffix = Uuid::new_v4().simple().to_string();
        let key = format!("{prefix}-{}", &suffix[..12]);
        definition_store::insert_draft(&tx, actor, kind, &key, &definition, Some("Được gửi"))?;
        new_keys.insert(reference, key);
    }
    for node in workflow["nodes"].as_array_mut().into_iter().flatten() {
        let Some(params) = node["params"].as_object_mut() else {
            continue;
        };
        for (kind, key_param, version_param) in DEFINITION_PARAMS {
            if let Some(key) = renamed(params, kind, key_param, version_param, &new_keys) {
                params.insert(key_param.to_string(), json!(key));
                params.insert(version_param.to_string(), json!(1));
            }
        }
    }
    let key = if let Some(key) = target {
        workflow_store::replace_workflow(&tx, actor, &key, workflow, transfer_id)?;
        key
    } else {
        let name = workflow_store::free_name(&tx, &wanted)?;
        let event = WorkflowEventKind::Created.with_source(actor, (transfer_id, 1));
        workflow_store::insert_workflow(&tx, &name, &workflow.to_string(), event)?
    };
    tx.commit()?;
    log::info!("workflow received: key={key}");
    Ok(key)
}

fn renamed(
    params: &Map<String, Value>,
    kind: DefinitionKind,
    key_param: &str,
    version_param: &str,
    new_keys: &BTreeMap<Reference, String>,
) -> Option<String> {
    let key = params.get(key_param)?.as_str()?;
    let version = params.get(version_param)?.as_i64()?;
    new_keys
        .get(&(kind.as_str(), key.to_string(), version))
        .cloned()
}
