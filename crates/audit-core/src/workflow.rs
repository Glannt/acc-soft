//! Node handlers for the audit workflow (WF-012). Each node calls the code
//! the app already used before workflows: `import-engine` for files,
//! `audit-core` rules and repository for findings. Nothing here decides
//! accounting meaning on its own.

use std::collections::{BTreeMap, BTreeSet};
use std::path::PathBuf;
use std::sync::Arc;

use import_engine::persist::{self, file_sha256};
use import_engine::profile_store::{self, ProfileKind};
use import_engine::source_schema::{DOCUMENTS_TABLE, Layout, SourceSchema};
use import_engine::source_table::NamedTable;
use import_engine::time::now_vietnam_iso;
use rusqlite::Connection;
use serde::de::DeserializeOwned;
use serde::{Deserialize, Serialize};
use serde_json::Value;
use uuid::Uuid;
use workflow_engine::catalog::{self, NodeSpec};
use workflow_engine::execute::{Inputs, NodeHandler, Outcome, RunReport, RunStatus, execute};
use workflow_engine::{Node, ValidatedWorkflow};

use crate::combine::{self, Choice, Conflict, FileSet, Stop, Summary};
use crate::criteria::{self, Classification, CriteriaSet};
use crate::definition_store::{self, DefinitionKind, RunMode};
use crate::excel_export;
use crate::finding::{Finding, Severity};
use crate::link::{self, TableLink};
use crate::read_files::{Columns, ReadCache, ReadFile, read_file};
use crate::reconcile_profile::ReconcileProfile;
use crate::reconcile_tables::{self, ReconcileSet, Side};
use crate::repository::{self, AuditRun, ReviewStatus, StoredFinding};
use crate::rules::sort_findings;
use crate::skipped::{self, FolderRest, SkipReason, Skipped};
use crate::user_steps::{
    self, DefRef, FileRef, RecordOutcome, RowGroups, UserReconciled, UserTable, reconcile_outcomes,
};

/// A file given for one "Tệp Excel" step.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct ExcelInput {
    pub path: PathBuf,
    /// SHA-256 the file must still have (a rerun); `None` for a new run.
    pub sha256: Option<String>,
}

/// What one run is for: a business day and the files the sources read.
#[derive(Debug, Clone, Default)]
pub struct DayRequest {
    /// `YYYY-MM-DD`, Vietnam-local.
    pub date: String,
    /// The files of each file step, by step id (WF-078): one, or those of a
    /// folder read as one table (LNK-003).
    pub excel: BTreeMap<String, Vec<ExcelInput>>,
    /// Trial: user definitions that are not active may run, and nothing is
    /// stored (ADR-012 §5).
    pub mode: RunMode,
    /// A rerun: the exact definition versions the run used, by (kind, key),
    /// whatever their status now (WF-079).
    pub replay: BTreeMap<(String, String), i64>,
    /// CR-042 §5: the folder "Xuất Excel" writes to, picked by the user for
    /// this run; `None` (trial, rerun) writes nothing.
    pub output_dir: Option<PathBuf>,
    /// CR-046 §3.1: the files of each folder step's folder left out.
    pub rest: BTreeMap<String, FolderRest>,
    /// CMB-002: the files the run dialog has read.
    pub cache: Option<Arc<ReadCache>>,
    /// CMB-003: "Gộp các tệp" step → the files the user picked.
    pub choices: BTreeMap<String, Vec<Choice>>,
    /// CR-046 §3.3: "Lọc dòng" step → the days picked for this run.
    pub ranges: BTreeMap<String, Days>,
}

/// The days picked for a step, both ends in them (`YYYY-MM-DD`).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Days {
    pub from: String,
    pub to: String,
}

/// What a range of days left out of a table: counts and days only.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Ranged {
    pub from: String,
    pub to: String,
    /// Lines in the range.
    pub kept: usize,
    /// Lines before or after the range.
    pub outside: usize,
    /// Lines with no date or a wrong one: not looked at.
    pub undated: usize,
    /// The first and the last day the table has.
    pub first: Option<String>,
    pub last: Option<String>,
}

/// Findings with what produced them, so the run can store them (CR-023).
#[derive(Debug, Clone, Default)]
pub struct FindingSet {
    pub findings: Vec<Finding>,
    /// Per-record outcomes of user-defined steps (WF-078).
    pub outcomes: Vec<RecordOutcome>,
    /// A user-defined check produced this set (it needs no invoice batch).
    pub user_steps: bool,
    /// WF-093: reconciliation tables behind these outcomes, stored with the
    /// run so its result table shows Trái / Phải / Chênh lệch.
    pub tables: Vec<Arc<UserReconciled>>,
}

impl FindingSet {
    fn absorb(&mut self, other: &FindingSet) {
        self.findings.extend(other.findings.iter().cloned());
        self.outcomes.extend(other.outcomes.iter().cloned());
        self.user_steps |= other.user_steps;
        self.tables.extend(other.tables.iter().cloned());
    }
}

/// What travels between the audit nodes. Tables are shared, not copied, by the
/// steps that read them: one can hold hundreds of thousands of lines.
#[derive(Debug, Clone)]
pub enum Data {
    Signal,
    Findings(Arc<FindingSet>),
    /// A "Tệp Excel" read through its schema.
    Table(Arc<UserTable>),
    /// CMB-003: the files of "Lấy cả thư mục", for "Gộp các tệp" only.
    Files(Arc<FileSet>),
    /// A reconciliation table.
    Reconciled(Arc<UserReconciled>),
    /// CR-034: the one record of a "Tính tổng" step.
    Totals(Arc<user_steps::UserTotals>),
    /// CR-038: the tables of an end-of-day report, first is the default.
    Tables(Arc<Vec<NamedUserTable>>),
}

/// CR-038: one table of a file that has several.
#[derive(Debug, Clone)]
pub struct NamedUserTable {
    pub key: String,
    pub name: String,
    pub table: UserTable,
}

/// CR-038: the table a step reads from an input. A file with several tables
/// gives the one named by the step's `param`, or its "Chứng từ" table when
/// none is named (never another table that happens to come first); a table
/// made by a step, or a file read with declared columns, is that table.
///
/// # Errors
///
/// `TABLE_UNKNOWN` when the named table, or the "Chứng từ" table for no
/// name, is not among the file's tables in use.
pub fn table_input<'a>(
    data: Option<&'a Data>,
    node: &Node,
    param: &str,
) -> std::result::Result<Option<&'a UserTable>, &'static str> {
    let key = node
        .params
        .get(param)
        .and_then(Value::as_str)
        .filter(|key| !key.is_empty());
    match data {
        // A table made by a step: a `table` left from before is not about it.
        Some(Data::Table(table)) => Ok(Some(table)),
        Some(Data::Tables(tables)) => {
            let key = key.unwrap_or(DOCUMENTS_TABLE);
            tables
                .iter()
                .find(|t| t.key == key)
                .map(|t| Some(&t.table))
                .ok_or("TABLE_UNKNOWN")
        }
        _ => Ok(None),
    }
}

/// The run report and the stored audit run, if one was stored.
pub struct WorkflowRun {
    pub report: RunReport<Data>,
    pub audit_run_id: Option<String>,
    /// The code when storing the gathered findings failed (CR-023).
    pub store_error: Option<String>,
    /// What the user-defined steps read, for the run log (WF-078).
    pub used: Used,
}

/// The [`Branch`] of an "Đối soát" step that counts the keys it could not
/// compare; not a port.
const UNDECIDED_KEYS: &str = "undecided_keys";

/// CR-044 §5: one output of a "Phân loại" step and how many records it got.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Branch {
    pub port: String,
    pub label: String,
    pub records: usize,
}

/// Files and definition versions the user-defined steps used.
#[derive(Debug, Clone, Default)]
pub struct Used {
    /// Step id → the files it read; only of a step that read them all.
    pub files: BTreeMap<String, Vec<(PathBuf, FileRef)>>,
    /// LNK-003: step id → the name of the file that stopped it.
    pub problem_files: BTreeMap<String, String>,
    pub definitions: Vec<(DefinitionKind, DefRef)>,
    /// CR-041: the content of each of `definitions`, for the run's own copy.
    pub contents: Vec<Value>,
    /// CR-044 §5: "Phân loại" step → its outputs, so records no step reads
    /// ("Chưa đủ dữ liệu" not connected) are still counted.
    pub branches: BTreeMap<String, Vec<Branch>>,
    /// CR-046 §3.1: folder step → the files of its folder it did not read.
    pub skipped: BTreeMap<String, Vec<Skipped>>,
    /// CMB-003: "Gộp các tệp" step → what it did.
    pub combined: BTreeMap<String, Summary>,
    /// CMB-003: "Gộp các tệp" step → what the user has to pick a file for.
    /// Holds cell values: for the screen, never stored or logged.
    pub conflicts: BTreeMap<String, Vec<Conflict>>,
    /// CR-046 §3.3: "Lọc dòng" step → what its range of days left out.
    pub ranged: BTreeMap<String, Ranged>,
    /// The lines it left out, by list name: for the screen, never stored.
    pub left_out: BTreeMap<String, [(&'static str, UserTable); 2]>,
    /// CR-042 §5: the workbooks "Xuất Excel" steps wrote.
    pub exported: Vec<PathBuf>,
}

/// Runs `workflow` for one business day.
pub fn run_workflow(
    conn: &mut Connection,
    workflow: &ValidatedWorkflow,
    request: &DayRequest,
) -> WorkflowRun {
    let started = std::time::Instant::now();
    // One view of the definitions for the whole run: another command may save
    // one meanwhile. When it cannot start, the steps report the same error.
    let snapshot = conn.execute_batch("BEGIN").is_ok();
    let mut handler = AuditHandler {
        workflow: &workflow.workflow,
        conn,
        request,
        started_at: now_vietnam_iso(),
        used: Used::default(),
        succeeded: BTreeSet::new(),
    };
    let mut report = execute(workflow, &mut handler);
    if snapshot && let Err(error) = handler.conn.execute_batch("COMMIT") {
        log::warn!("workflow run: read snapshot not closed: {error}");
    }
    // CR-046 §3.1: a run that lacks a file's data is never shown as complete.
    let lacks_data = handler.used.skipped.values().flatten().any(|f| f.affects)
        // Lines whose order or day is not known (CR-046 §3.2, §3.4).
        || handler.used.combined.values().any(|c| c.keyless + c.undated > 0)
        || handler.used.ranged.values().any(|r| r.undated > 0);
    if lacks_data && report.status == RunStatus::Completed {
        report.status = RunStatus::Partial;
    }
    // CR-023: a stored run gathers every step's findings once, after the run.
    let mut store_error = None;
    let mut audit_run_id = None;
    if let (RunMode::Production, Some(set)) = (request.mode, gather(&report, true)) {
        if let Ok(id) = store_gathered(handler.conn, &request.date, &handler.started_at, set) {
            audit_run_id = Some(id);
        } else {
            report.status = RunStatus::Failed;
            store_error = Some("DATABASE_ERROR".to_string());
        }
    }
    // Node ids, statuses and codes only (AGENTS.md §6.3).
    for run in &report.nodes {
        log::info!(
            "workflow node: node={} kind={} status={} code={} in={} out={} ms={}",
            run.node_id,
            run.node_kind,
            run.status.as_str(),
            run.error_code.as_deref().unwrap_or("-"),
            run.records_in,
            run.records_out,
            run.duration_ms
        );
    }
    log::info!(
        "workflow run: date={} status={} nodes={} duration_ms={}",
        request.date,
        report.status.as_str(),
        report.nodes.len(),
        started.elapsed().as_millis()
    );
    WorkflowRun {
        report,
        audit_run_id,
        store_error,
        used: handler.used,
    }
}

struct AuditHandler<'a> {
    workflow: &'a workflow_engine::Workflow,
    conn: &'a mut Connection,
    request: &'a DayRequest,
    started_at: String,
    used: Used,
    /// Steps that gave their outputs so far.
    succeeded: BTreeSet<String>,
}

/// Lines before or after a range of days kept to be shown.
pub(crate) const LEFT_OUT_SHOWN: usize = 500;

type Result<T> = std::result::Result<T, Outcome<Data>>;

fn failed<T>(code: &str) -> Result<T> {
    Err(Outcome::Failed {
        code: code.to_string(),
    })
}

fn db<T>(result: rusqlite::Result<T>) -> Result<T> {
    result.map_err(|_| Outcome::Failed {
        code: "DATABASE_ERROR".to_string(),
    })
}

fn done(outputs: Vec<(&str, Data)>, records_in: usize, records_out: usize) -> Outcome<Data> {
    Outcome::Succeeded {
        outputs: outputs
            .into_iter()
            .map(|(port, data)| (port.to_string(), data))
            .collect(),
        records_in,
        records_out,
    }
}

fn version_param(node: &Node, name: &str) -> Option<i64> {
    node.params.get(name).and_then(Value::as_i64)
}

/// The finding codes a rule node can produce, so the run inspector can show
/// a node's own findings (WF-031). `rule.bc_reconcile` produces BC01 and one
/// code per comparison pair of the profile version it ran with (the node's
/// `profile_version`, else `pinned_reconcile_version`, else the active one).
/// Empty for nodes that produce no findings of their own.
#[must_use]
pub fn rule_codes(
    conn: &Connection,
    node: &Node,
    pinned_reconcile_version: Option<i64>,
) -> Vec<String> {
    match node.kind.as_str() {
        "rule.dg06_sale_line_discount" => vec!["DG06".to_string()],
        "rule.dg01_stacked_discount" => vec!["DG01".to_string()],
        "rule.return_pairing" => vec!["RT01".to_string()],
        "source.folder" if catalog::merges_days(&node.kind, &node.params) => node
            .params
            .get("schema")
            .and_then(Value::as_str)
            .map(|key| vec![key.to_string()])
            .unwrap_or_default(),
        // A user check's findings carry its criteria set key as code; a
        // reconcile step's (WF-104) its reconcile set key.
        "check.criteria" | "reconcile.tables" => node
            .params
            .get(if node.kind == "check.criteria" {
                "criteria"
            } else {
                "set"
            })
            .and_then(Value::as_str)
            .map(|key| vec![key.to_string()])
            .unwrap_or_default(),
        "rule.bc_reconcile" => {
            let version = version_param(node, "profile_version").or(pinned_reconcile_version);
            let mut codes = vec!["BC01".to_string()];
            if let Ok((_, profile)) = reconcile_profile(conn, version) {
                codes.extend(profile.pairs.iter().map(|pair| pair.code.clone()));
            }
            codes
        }
        _ => Vec::new(),
    }
}

/// A stored profile version, or the active one when `version` is `None`.
fn profile_at<T: DeserializeOwned + Default>(
    conn: &Connection,
    kind: ProfileKind,
    version: Option<i64>,
) -> Result<(i64, T)> {
    let Some(version) = version else {
        return profile_store::active_typed(conn, kind).map_err(|error| Outcome::Failed {
            code: error.code().to_string(),
        });
    };
    let stored = db(profile_store::history(conn, kind))?
        .into_iter()
        .find(|stored| stored.version == version);
    let Some(stored) = stored else {
        return failed("PROFILE_VERSION_NOT_FOUND");
    };
    serde_json::from_value(stored.definition)
        .map(|profile| (version, profile))
        .or_else(|_| failed("PROFILE_CORRUPT"))
}

fn reconcile_profile(conn: &Connection, version: Option<i64>) -> Result<(i64, ReconcileProfile)> {
    let (version, profile): (i64, ReconcileProfile) =
        profile_at(conn, ProfileKind::Reconcile, version)?;
    profile.validate().or_else(|_| failed("PROFILE_CORRUPT"))?;
    Ok((version, profile))
}

impl AuditHandler<'_> {
    /// Whether the data reaching `port` lacks files of this run's days.
    fn unread_before(&self, node: &Node, port: &str) -> bool {
        let edges = &self.workflow.edges;
        let lacks = |step: &str| {
            let files = self.used.skipped.get(step);
            files.is_some_and(|files| files.iter().any(|f| f.affects))
        };
        edges
            .iter()
            .filter(|e| e.to.node == node.id && e.to.port == port)
            .any(|e| {
                lacks(&e.from.node)
                    || excel_export::steps_before(edges, &e.from.node)
                        .into_iter()
                        .any(lacks)
            })
    }

    /// The definition version a user-defined step runs with (CR-005).
    fn definition<T: DeserializeOwned>(
        &mut self,
        node: &Node,
        kind: DefinitionKind,
        (key_param, version_name): (&str, &str),
    ) -> Result<(DefRef, T)> {
        let Some(key) = node.params.get(key_param).and_then(Value::as_str) else {
            return failed("NODE_PARAM_MISSING");
        };
        let replayed = self
            .request
            .replay
            .get(&(kind.as_str().to_string(), key.to_string()));
        // CR-005: no "Đang dùng" gate in any run; the step's pinned version,
        // else the newest. A rerun: the version the run recorded.
        let stored = match replayed {
            Some(version) => definition_store::load(self.conn, kind, key, *version),
            None => definition_store::resolve_for_run(
                self.conn,
                kind,
                key,
                version_param(node, version_name),
                RunMode::Trial,
            ),
        }
        .map_err(|error| Outcome::Failed {
            code: error.code().to_string(),
        })?;
        let parsed = serde_json::from_value(stored.definition.clone())
            .or_else(|_| failed("DEFINITION_CORRUPT"))?;
        let reference = DefRef {
            key: stored.key,
            version: stored.version,
            sha256: stored.sha256,
        };
        self.used.contents.push(stored.definition);
        self.used.definitions.push((kind, reference.clone()));
        Ok((reference, parsed))
    }

    /// `source.excel`, `source.folder`: reads the step's file through its
    /// schema (WF-072), or every file of a folder into one table (LNK-003).
    /// A file that cannot be used stops the step and is named: a table with
    /// a day silently missing would be read as complete.
    fn excel_source(&mut self, node: &Node) -> Result<Outcome<Data>> {
        let (schema_ref, schema): (DefRef, SourceSchema) = self.definition(
            node,
            DefinitionKind::SourceSchema,
            ("schema", "schema_version"),
        )?;
        let request = self.request;
        if let Some(rest) = request.rest.get(&node.id) {
            // Named even when the step then fails.
            let cache = request.cache.as_deref();
            let files = skipped::resolve(rest, (&schema, &schema_ref.sha256), cache);
            self.used.skipped.insert(node.id.clone(), files);
        }
        let Some(inputs) = request.excel.get(&node.id).filter(|i| !i.is_empty()) else {
            return failed("SOURCE_FILE_NOT_GIVEN");
        };
        let merged = catalog::merges_days(&node.kind, &node.params);
        if inputs.len() > 1 && !merged {
            return failed("SOURCE_FILE_NOT_ONE");
        }
        let mut read: Vec<(PathBuf, FileRef)> = Vec::new();
        let mut tables: Vec<NamedTable> = Vec::new();
        for (index, input) in inputs.iter().enumerate() {
            let Ok(number) = u16::try_from(index) else {
                return failed("SOURCE_TOO_MANY_FILES");
            };
            let name = persist::file_name_of(&input.path);
            let found = read_file(
                &input.path,
                &schema,
                &schema_ref.sha256,
                Columns::Declared,
                input.sha256.as_deref(),
                request.cache.as_deref(),
            );
            let ReadFile {
                sha256,
                sheet,
                tables: found,
                ..
            } = match found {
                Ok(found) => Arc::unwrap_or_clone(found),
                Err(code) => {
                    self.used.problem_files.insert(node.id.clone(), name);
                    return failed(code);
                }
            };
            // A record is named by its file's SHA-256: two equal files would
            // be one, and every line of them would count twice.
            if let Some((_, same)) = read.iter().find(|(_, file)| file.sha256 == sha256) {
                let names = format!("{} + {name}", same.file_name);
                self.used.problem_files.insert(node.id.clone(), names);
                return failed("SOURCE_FILES_IDENTICAL");
            }
            if index == 0 {
                tables = found;
            } else {
                // One schema gives the same tables, in the same order.
                for (table, more) in tables.iter_mut().zip(found) {
                    table.table.append(more.table, number);
                }
            }
            let file = FileRef {
                file_name: name,
                sha256,
                sheet,
                schema: schema_ref.clone(),
            };
            read.push((input.path.clone(), file));
        }
        let files: Vec<FileRef> = read.iter().map(|(_, file)| file.clone()).collect();
        let count = tables.iter().map(|t| t.table.records.len()).sum();
        let preset = matches!(schema.layout, Layout::KiotvietDailyReport);
        let mut named: Vec<NamedUserTable> = tables
            .into_iter()
            .map(|t| NamedUserTable {
                key: t.key,
                name: t.name,
                table: UserTable {
                    files: files.clone(),
                    columns: t.columns,
                    schema: schema.clone(),
                    table: t.table,
                    group_by: Vec::new(),
                    parts: Vec::new(),
                },
            })
            .collect();
        let set = if merged {
            repeated_codes(node, &named)?
        } else {
            FindingSet::default()
        };
        // A file read through declared columns has one table, as before.
        let data = if preset || named.len() != 1 {
            Data::Tables(Arc::new(named))
        } else {
            Data::Table(Arc::new(named.remove(0).table))
        };
        self.used.files.insert(node.id.clone(), read);
        let mut outputs = vec![("table", data)];
        if node.kind == "source.folder" {
            outputs.push(("findings", Data::Findings(Arc::new(set))));
        }
        Ok(done(outputs, inputs.len(), count))
    }

    /// `source.files`: reads every file of a folder (CMB-003). A file that
    /// cannot be used stops the step and is named; the user may untick it.
    fn folder_files(&mut self, node: &Node) -> Result<Outcome<Data>> {
        let (schema_ref, schema): (DefRef, SourceSchema) = self.definition(
            node,
            DefinitionKind::SourceSchema,
            ("schema", "schema_version"),
        )?;
        let request = self.request;
        let mut left_out = request.rest.get(&node.id).map_or_else(Vec::new, |rest| {
            let cache = request.cache.as_deref();
            skipped::resolve(rest, (&schema, &schema_ref.sha256), cache)
        });
        self.used.skipped.insert(node.id.clone(), left_out.clone());
        let mut inputs: Vec<&ExcelInput> =
            request.excel.get(&node.id).into_iter().flatten().collect();
        if inputs.is_empty() {
            return failed("SOURCE_FILE_NOT_GIVEN");
        }
        if inputs.len() > import_engine::folder_scan::MAX_FILES {
            return failed("SOURCE_TOO_MANY_FILES");
        }
        // Which copy of an order is kept follows the names, not the order given.
        inputs.sort_by_key(|input| persist::file_name_of(&input.path));
        let given = inputs.len();
        let mut used: Vec<(PathBuf, FileRef)> = Vec::new();
        let mut read: Vec<Arc<ReadFile>> = Vec::new();
        for input in inputs {
            let name = persist::file_name_of(&input.path);
            let file = read_file(
                &input.path,
                &schema,
                &schema_ref.sha256,
                Columns::All,
                input.sha256.as_deref(),
                request.cache.as_deref(),
            )
            .or_else(|code| {
                let problem = name.clone();
                self.used.problem_files.insert(node.id.clone(), problem);
                failed(code)
            })?;
            if read.iter().any(|other| other.sha256 == file.sha256) {
                left_out.push(Skipped {
                    file_name: name,
                    sha256: Some(file.sha256.clone()),
                    reason: SkipReason::Identical,
                    days: None,
                    other_kind: false,
                    affects: false,
                });
                continue;
            }
            let reference = FileRef {
                file_name: name,
                sha256: file.sha256.clone(),
                sheet: file.sheet.clone(),
                schema: schema_ref.clone(),
            };
            used.push((input.path.clone(), reference));
            read.push(file);
        }
        let count = read
            .iter()
            .filter_map(|file| file.tables.first())
            .map(|t| t.table.records.len())
            .sum();
        let set = FileSet {
            schema,
            files: used.iter().map(|(_, file)| file.clone()).collect(),
            read,
        };
        self.used.files.insert(node.id.clone(), used);
        if left_out.is_empty() {
            self.used.skipped.remove(&node.id);
        } else {
            self.used.skipped.insert(node.id.clone(), left_out);
        }
        let files = Data::Files(Arc::new(set));
        Ok(done(vec![("files", files)], given, count))
    }

    /// `table.combine` (CMB-003).
    fn combine_files(&mut self, node: &Node, inputs: &Inputs<Data>) -> Result<Outcome<Data>> {
        let Some(Data::Files(set)) = inputs.one("files") else {
            return failed("NODE_INPUT_INVALID");
        };
        let keys: Vec<String> = node
            .params
            .get("duplicate_key")
            .and_then(|keys| serde_json::from_value(keys.clone()).ok())
            .unwrap_or_default();
        let spec = combine::Spec {
            date_column: node
                .params
                .get("date_column")
                .and_then(Value::as_str)
                .unwrap_or_default(),
            keys: &keys,
            choices: self
                .request
                .choices
                .get(&node.id)
                .map_or(&[], Vec::as_slice),
        };
        let made = match combine::combine(set, spec) {
            Ok(made) => made,
            Err(Stop::Code(code)) => return failed(code),
            Err(Stop::Conflicts(conflicts)) => {
                self.used.conflicts.insert(node.id.clone(), conflicts);
                return failed("COMBINE_CONFLICTS");
            }
        };
        let before = excel_export::steps_before(&self.workflow.edges, &node.id);
        let left_out = before
            .into_iter()
            .filter_map(|step| self.used.skipped.get(step))
            .flatten()
            .filter(|file| file.reason != SkipReason::Identical && !file.other_kind)
            .count();
        let summary = Summary {
            left_out,
            ..made.summary
        };
        self.used.combined.insert(node.id.clone(), summary);
        let count = |table: &UserTable| table.table.records.len();
        let records_out = made.tables.first().map_or(0, |t| count(&t.table));
        let records_in = records_out + count(&made.duplicates);
        let mut tables = made.tables;
        let table = if matches!(set.schema.layout, Layout::KiotvietDailyReport) {
            Data::Tables(Arc::new(tables))
        } else {
            Data::Table(Arc::new(tables.remove(0).table))
        };
        let duplicates = Data::Table(Arc::new(made.duplicates));
        Ok(done(
            vec![("table", table), ("duplicates", duplicates)],
            records_in,
            records_out,
        ))
    }

    /// CR-023 `table.filter`: the lines and columns to keep, as they are.
    fn filter_step(&mut self, node: &Node, inputs: &Inputs<Data>) -> Result<Outcome<Data>> {
        let Some(table) = table_input(inputs.one("table"), node, "table").or_else(failed)? else {
            return failed("NODE_INPUT_INVALID");
        };
        let texts = |name: &str| -> Option<Vec<String>> {
            serde_json::from_value(node.params.get(name)?.clone()).ok()
        };
        let text = |name: &str| node.params.get(name).and_then(Value::as_str);
        let Some(columns) = texts("columns") else {
            return failed("NODE_PARAM_MISSING");
        };
        let rows = match (text("row_column"), texts("row_values")) {
            (Some(column), Some(values)) => Some((column.to_string(), values)),
            (None, None) => None,
            // One without the other cannot say which lines to keep.
            _ => return failed("FILTER_ROWS_INCOMPLETE"),
        };
        let picked = self.request.ranges.get(&node.id);
        let days = match (text("range_column"), picked) {
            (None, _) => None,
            (Some(_), None) => return failed("FILTER_RANGE_MISSING"),
            (Some(column), Some(days)) => match day_range(days) {
                Some(range) => Some((column.to_string(), range)),
                None => return failed("FILTER_RANGE_INVALID"),
            },
        };
        let filter = user_steps::TableFilter {
            columns,
            rows,
            days,
        };
        let filtered =
            user_steps::filter_table(table, &filter, LEFT_OUT_SHOWN).or_else(|e| failed(e.code))?;
        let count = |table: &UserTable| table.table.records.len();
        let (records_in, records_out) = (count(table), count(&filtered.table));
        let outputs = vec![("table", Data::Table(Arc::new(filtered.table)))];
        if let (Some(by_day), Some(days)) = (filtered.by_day, picked) {
            let ranged = Ranged {
                from: days.from.clone(),
                to: days.to.clone(),
                kept: records_out,
                outside: by_day.outside_count,
                undated: count(&by_day.undated),
                first: by_day.first.map(|day| day.to_string()),
                last: by_day.last.map(|day| day.to_string()),
            };
            self.used.ranged.insert(node.id.clone(), ranged);
            let lists = [("outside", by_day.outside), ("undated", by_day.undated)];
            self.used.left_out.insert(node.id.clone(), lists);
        }
        Ok(done(outputs, records_in, records_out))
    }

    /// `reconcile.tables`: the reconciliation table of two files (WF-076).
    fn reconcile_tables(&mut self, node: &Node, inputs: &Inputs<Data>) -> Result<Outcome<Data>> {
        let (Some(left), Some(right)) = (
            table_input(inputs.one("left"), node, "left_table").or_else(failed)?,
            table_input(inputs.one("right"), node, "right_table").or_else(failed)?,
        ) else {
            return failed("NODE_INPUT_INVALID");
        };
        let (set_ref, set): (DefRef, ReconcileSet) =
            self.definition(node, DefinitionKind::ReconcileSet, ("set", "set_version"))?;
        let (left_columns, left_table) = (&left.columns, &left.table);
        let (right_columns, right_table) = (&right.columns, &right.table);
        let mut table = reconcile_tables::reconcile(
            &set,
            Side {
                columns: left_columns,
                records: &left_table.records,
            },
            Side {
                columns: right_columns,
                records: &right_table.records,
            },
        )
        .or_else(|_| failed("DEFINITION_COLUMNS_MISMATCH"))?;
        table.mark_unread(
            self.unread_before(node, "left"),
            self.unread_before(node, "right"),
        );
        // Counted like undecided rows, so the run is not shown as clean.
        let undecided = table.undecided_keys();
        if undecided > 0 {
            let keys = Branch {
                port: UNDECIDED_KEYS.to_string(),
                label: "Mã chưa đủ dữ liệu".to_string(),
                records: undecided,
            };
            self.used.branches.insert(node.id.clone(), vec![keys]);
        }
        let records_in = left_table.records.len() + right_table.records.len();
        let count = table.rows.len();
        let comparison_names = set
            .comparisons
            .iter()
            .map(|c| {
                (
                    c.id.clone(),
                    ReconcileSet::comparison_name(c, left_columns, right_columns),
                )
            })
            .collect();
        let reconciled = UserReconciled {
            node: node.id.clone(),
            columns: set.table_columns(left_columns),
            set: set_ref,
            definition: set,
            table,
            left: left.files.clone(),
            right: right.files.clone(),
            left_name: left.schema.name.clone(),
            right_name: right.schema.name.clone(),
            comparison_names,
        };
        // WF-104: the optional findings port; empty unless the set reports
        // one-sided keys. Its outcomes are the table rows, as a check stores.
        let (findings, outcomes) = user_steps::missing_findings(&reconciled);
        let reconciled = Arc::new(reconciled);
        let findings = Data::Findings(Arc::new(FindingSet {
            findings,
            outcomes,
            user_steps: true,
            tables: vec![Arc::clone(&reconciled)],
        }));
        Ok(done(
            vec![
                ("table", Data::Reconciled(reconciled)),
                ("findings", findings),
            ],
            records_in,
            count,
        ))
    }

    /// `check.criteria`: findings and per-record outcomes (WF-074, Q-3).
    fn check_criteria(&mut self, node: &Node, inputs: &Inputs<Data>) -> Result<Outcome<Data>> {
        let (criteria_ref, set): (DefRef, CriteriaSet) = self.definition(
            node,
            DefinitionKind::CriteriaSet,
            ("criteria", "criteria_version"),
        )?;
        let picked = table_input(inputs.one("table"), node, "table").or_else(failed)?;
        let groups = row_groups(node)?;
        let (records_in, checked, mut outcomes, tables) =
            match (inputs.one("table"), inputs.one("reconcile")) {
                (Some(Data::Table(_) | Data::Tables(_)), None) if picked.is_some() => {
                    let table = picked.unwrap_or_else(|| unreachable!("checked by the guard"));
                    (
                        table.table.records.len(),
                        match &groups {
                            Some(by) => {
                                user_steps::check_groups(&node.id, &criteria_ref, &set, table, by)
                            }
                            None => user_steps::check_file(&node.id, &criteria_ref, &set, table),
                        },
                        Vec::new(),
                        Vec::new(),
                    )
                }
                // Totals and reconciled keys are one record each already.
                _ if groups.is_some() => return failed("CHECK_GROUP_NEEDS_LINES"),
                (Some(Data::Totals(totals)), None) => (
                    1,
                    user_steps::check_totals(&node.id, &criteria_ref, &set, totals),
                    Vec::new(),
                    Vec::new(),
                ),
                (None, Some(Data::Reconciled(reconciled))) => (
                    reconciled.table.rows.len(),
                    user_steps::check_reconciled(&node.id, &criteria_ref, &set, reconciled),
                    reconcile_outcomes(reconciled),
                    vec![Arc::clone(reconciled)],
                ),
                _ => return failed("NODE_INPUT_INVALID"),
            };
        let (findings, checked_outcomes) = checked.or_else(|errors| {
            // CR-014 §3.7: the places are listed in the criteria preview.
            if errors
                .iter()
                .any(|e| criteria::STOP_CODES.contains(&e.code))
            {
                failed("CRITERIA_UNDETERMINED")
            } else {
                failed(match errors.first().map(|e| e.code) {
                    Some("CHECK_GROUP_COLUMN_UNKNOWN") => "CHECK_GROUP_COLUMN_UNKNOWN",
                    Some("CHECK_GROUP_SET_UNSUPPORTED") => "CHECK_GROUP_SET_UNSUPPORTED",
                    _ => "DEFINITION_COLUMNS_MISMATCH",
                })
            }
        })?;
        if groups.is_some() {
            self.used
                .branches
                .insert(node.id.clone(), group_counts(&checked_outcomes));
        }
        outcomes.extend(checked_outcomes);
        let count = findings.len();
        Ok(findings_out(
            FindingSet {
                findings,
                outcomes,
                user_steps: true,
                tables,
            },
            records_in,
            count,
        ))
    }

    /// `output.store_run` in a version saved before CR-023: passes its
    /// findings on. Storing is done once after the run ([`store_gathered`]),
    /// so findings that also reach this step are not stored twice.
    fn store_run(inputs: &Inputs<Data>) -> Result<Outcome<Data>> {
        let Some(Data::Findings(set)) = inputs.one("findings") else {
            return failed("NODE_INPUT_INVALID");
        };
        let count = set.findings.len();
        let findings = Data::Findings(Arc::clone(set));
        Ok(done(vec![("findings", findings)], count, count))
    }
}

/// LNK-003: the codes a merged folder has in more than one of its files.
fn repeated_codes(node: &Node, tables: &[NamedUserTable]) -> Result<FindingSet> {
    let column = node
        .params
        .get("code_column")
        .and_then(Value::as_str)
        .unwrap_or_default();
    let mut with_code = tables
        .iter()
        .filter(|t| t.table.columns.iter().any(|c| c.key == column))
        .peekable();
    if with_code.peek().is_none() {
        return failed("CODE_COLUMN_UNKNOWN");
    }
    Ok(FindingSet {
        findings: with_code
            .flat_map(|t| user_steps::codes_in_several_files(&node.id, &t.table, column))
            .collect(),
        user_steps: true,
        ..FindingSet::default()
    })
}

/// CR-044 §5.2: the groups a check step judges; `None` = line by line.
fn row_groups(node: &Node) -> Result<Option<RowGroups>> {
    let param = |name: &str| node.params.get(name).filter(|v| !v.is_null());
    match (param("group_column"), param("group_pass")) {
        (None, None) => Ok(None),
        (Some(column), Some(pass)) => {
            let column = column.as_str().map(str::to_string);
            let pass = serde_json::from_value(pass.clone()).ok();
            match (column, pass) {
                (Some(column), Some(pass)) => Ok(Some(RowGroups { column, pass })),
                _ => failed("NODE_PARAM_MISSING"),
            }
        }
        _ => failed("NODE_PARAM_MISSING"),
    }
}

/// CR-044 §5.2: how many groups passed, did not, and are not known, kept with
/// the run like the outputs of a "Phân loại" step.
fn group_counts(outcomes: &[RecordOutcome]) -> Vec<Branch> {
    [
        ("pass", "Nhóm đạt", criteria::Outcome::NoMatch),
        ("fail", "Nhóm cần kiểm tra", criteria::Outcome::FullMatch),
        (
            "insufficient",
            "Nhóm chưa đủ dữ liệu",
            criteria::Outcome::InsufficientData,
        ),
    ]
    .map(|(port, label, outcome)| Branch {
        port: port.to_string(),
        label: label.to_string(),
        records: outcomes.iter().filter(|o| o.outcome == outcome).count(),
    })
    .into()
}

/// Steps whose `findings` port carries what the run found (CR-023).
const PRODUCERS: &[&str] = &["check.criteria", "reconcile.tables"];

/// CR-023: the findings of every check and reconcile step that succeeded,
/// gathered by step (not by edge, so nothing counts twice). As the merge
/// step did, one failed step does not hide independent findings: the run is
/// then logged as PARTIAL with the steps it missed. With `to_store`, `None`
/// when no such step succeeded (nothing to store).
#[must_use]
pub fn gather(report: &RunReport<Data>, to_store: bool) -> Option<FindingSet> {
    let producers: Vec<_> = report
        .nodes
        .iter()
        .filter(|node| node.status == workflow_engine::execute::NodeRunStatus::Succeeded)
        .filter(|node| {
            PRODUCERS.contains(&node.node_kind.as_str())
                // LNK-003: a folder read as one table reports repeated codes.
                // Without any it is no result: a run whose check failed must
                // not be stored as one that found nothing.
                || matches!(report.output(&node.node_id, "findings"),
                    Some(Data::Findings(set)) if node.node_kind == "source.folder" && !set.findings.is_empty())
        })
        .collect();
    if to_store && producers.is_empty() {
        return None;
    }
    let mut set = FindingSet::default();
    for node in producers {
        if let Some(Data::Findings(found)) = report.output(&node.node_id, "findings") {
            set.absorb(found);
        }
    }
    sort_findings(&mut set.findings);
    Some(set)
}

/// Stores a gathered set as one audit run; returns its id.
fn store_gathered(
    conn: &mut Connection,
    date: &str,
    started_at: &str,
    set: FindingSet,
) -> rusqlite::Result<String> {
    // Two checks on one reconciliation table both carry its rows; the
    // copy with a finding (WF-104: from the reconcile step) is kept.
    let mut seen: std::collections::HashMap<_, usize> = std::collections::HashMap::new();
    let mut outcomes: Vec<RecordOutcome> = Vec::new();
    for o in set.outcomes {
        let key = (o.node.clone(), o.kind.as_str(), o.record_ref.to_string());
        if let Some(&i) = seen.get(&key) {
            if o.has_finding && !outcomes[i].has_finding {
                outcomes[i] = o;
            }
        } else {
            seen.insert(key, outcomes.len());
            outcomes.push(o);
        }
    }
    // WF-093: one table per reconcile step, however many checks read it.
    let mut tables: Vec<&UserReconciled> = Vec::new();
    for table in &set.tables {
        if !tables.iter().any(|t| t.node == table.node) {
            tables.push(table);
        }
    }
    let run = AuditRun {
        id: Uuid::new_v4().to_string(),
        business_date: date.to_string(),
        started_at: started_at.to_string(),
        findings: set
            .findings
            .into_iter()
            .map(|finding| StoredFinding {
                id: Uuid::new_v4().to_string(),
                status: ReviewStatus::Open,
                finding,
            })
            .collect(),
    };
    repository::store(conn, &run, &outcomes, &tables)?;
    let errors = run
        .findings
        .iter()
        .filter(|f| f.severity == Severity::Error)
        .count();
    repository::log_run(&run, errors);
    Ok(run.id)
}

/// `None` for days that are no dates or the wrong way round.
fn day_range(days: &Days) -> Option<user_steps::DayRange> {
    let day = |text: &str| chrono::NaiveDate::parse_from_str(text, "%Y-%m-%d").ok();
    let (from, to) = (day(&days.from)?, day(&days.to)?);
    (from <= to).then_some(user_steps::DayRange { from, to })
}

/// CR-027 `table.group`: the input table grouped, one record per group.
fn group_step(node: &Node, inputs: &Inputs<Data>) -> Result<Outcome<Data>> {
    let Some(table) = table_input(inputs.one("table"), node, "table").or_else(failed)? else {
        return failed("NODE_INPUT_INVALID");
    };
    // The step's parameters are the group's fields; the validator knows them all.
    let group: user_steps::TableGroup = serde_json::from_value(Value::Object(node.params.clone()))
        .or_else(|_| failed("NODE_PARAM_INVALID"))?;
    let (columns, grouped) = user_steps::group_table(&table.columns, &table.table, &group)
        .or_else(|errors| failed(errors.first().map_or("NODE_PARAM_INVALID", |e| e.code)))?;
    let grouped = UserTable {
        columns,
        table: grouped,
        group_by: group.by,
        parts: Vec::new(),
        files: table.files.clone(),
        schema: table.schema.clone(),
    };
    let (records_in, records_out) = (table.table.records.len(), grouped.table.records.len());
    Ok(done(
        vec![("table", Data::Table(Arc::new(grouped)))],
        records_in,
        records_out,
    ))
}

/// The two tables and the parameters of a `table.link` step.
pub(crate) fn link_inputs<'a>(
    node: &Node,
    left: Option<&'a Data>,
    right: Option<&'a Data>,
) -> std::result::Result<(&'a UserTable, &'a UserTable, TableLink), &'static str> {
    let left = table_input(left, node, "left_table")?.ok_or("NODE_INPUT_INVALID")?;
    let right = table_input(right, node, "right_table")?.ok_or("NODE_INPUT_INVALID")?;
    let link = node
        .params
        .get("link")
        .and_then(|v| serde_json::from_value(v.clone()).ok())
        .ok_or("NODE_PARAM_INVALID")?;
    Ok((left, right, link))
}

/// CR-044 §4 `table.link`: each left record with every right record that
/// meets the conditions.
fn link_step(node: &Node, inputs: &Inputs<Data>, right_unread: bool) -> Result<Outcome<Data>> {
    let (left, right, link) =
        link_inputs(node, inputs.one("left"), inputs.one("right")).or_else(failed)?;
    let made = link::link_table(left, right, &link, right_unread)
        .or_else(|errors| failed(errors.first().map_or("NODE_PARAM_INVALID", |e| e.code)))?;
    let records_in = left.table.records.len() + right.table.records.len();
    let records_out = made.table.records.len();
    Ok(done(
        vec![("table", Data::Table(Arc::new(made)))],
        records_in,
        records_out,
    ))
}

/// CR-034 `table.totals`: the totals of one or two tables, one record.
fn totals_step(node: &Node, inputs: &Inputs<Data>) -> Result<Outcome<Data>> {
    let Some(left) = table_input(inputs.one("left"), node, "left_table").or_else(failed)? else {
        return failed("NODE_INPUT_INVALID");
    };
    let right = match inputs.one("right") {
        None => None,
        Some(data) => match table_input(Some(data), node, "right_table").or_else(failed)? {
            Some(right) => Some(right),
            None => return failed("NODE_INPUT_INVALID"),
        },
    };
    let Some(totals) = node
        .params
        .get("totals")
        .and_then(|v| serde_json::from_value::<Vec<user_steps::TotalSpec>>(v.clone()).ok())
    else {
        return failed("NODE_PARAM_INVALID");
    };
    let made = user_steps::totals_table(left, right, &totals)
        .or_else(|errors| failed(errors.first().map_or("NODE_PARAM_INVALID", |e| e.code)))?;
    let records_in = left.table.records.len() + right.map_or(0, |r| r.table.records.len());
    Ok(done(
        vec![("table", Data::Totals(Arc::new(made)))],
        records_in,
        1,
    ))
}

impl AuditHandler<'_> {
    /// CR-044 §5 `table.classify`: one table per class, one for the records
    /// of no class, one for those that cannot be decided, and all of them.
    fn classify_step(
        &mut self,
        node: &Node,
        spec: &NodeSpec,
        inputs: &Inputs<Data>,
    ) -> Result<Outcome<Data>> {
        #[derive(Deserialize)]
        struct Named {
            id: String,
            name: String,
        }
        let (_, classification): (DefRef, Classification) = self.definition(
            node,
            DefinitionKind::Classification,
            ("classification", "classification_version"),
        )?;
        let Some(table) = table_input(inputs.one("table"), node, "table").or_else(failed)? else {
            return failed("NODE_INPUT_INVALID");
        };
        let named: Vec<Named> = node
            .params
            .get("classes")
            .and_then(|v| serde_json::from_value(v.clone()).ok())
            .unwrap_or_default();
        // The step names the classes, the configuration holds their
        // conditions: a name on the wrong conditions would mislabel records.
        if !named
            .iter()
            .map(|c| &c.id)
            .eq(classification.classes.iter().map(|c| &c.id))
        {
            return failed("CLASSES_CHANGED");
        }
        let text = |name: &str| node.params.get(name).and_then(Value::as_str);
        let (Some(key), Some(name)) = (text("column"), text("column_name")) else {
            return failed("NODE_PARAM_MISSING");
        };
        let column = user_steps::ClassColumn {
            key: key.to_string(),
            name: name.to_string(),
            classes: named.into_iter().map(|c| c.name).collect(),
        };
        let made = user_steps::classify_table(table, &classification, &column).or_else(|e| {
            failed(match e.first().map(|e| e.code) {
                Some("CLASS_COLUMN_EXISTS") => "CLASS_COLUMN_EXISTS",
                _ => "DEFINITION_COLUMNS_MISMATCH",
            })
        })?;
        let count = made.all.table.records.len();
        // In the order of `outputs_of`: the classes, then the fixed ones.
        let tables =
            made.classes
                .into_iter()
                .chain([made.unclassified, made.insufficient, made.all]);
        let ports = catalog::outputs_of(spec, &node.params);
        let mut branches = Vec::new();
        let mut outputs = Vec::new();
        for (port, table) in ports.iter().zip(tables) {
            branches.push(Branch {
                port: port.name.clone(),
                label: port.label.clone().unwrap_or_default(),
                records: table.table.records.len(),
            });
            outputs.push((port.name.as_str(), Data::Table(Arc::new(table))));
        }
        self.used.branches.insert(node.id.clone(), branches);
        Ok(done(outputs, count, count))
    }

    /// CR-042 §5 "Xuất Excel": the findings of the steps before it, on the
    /// files those steps read.
    fn export_excel(&mut self, node: &Node, inputs: &Inputs<Data>) -> Result<Outcome<Data>> {
        let Outcome::Succeeded { outputs, .. } = merge(inputs)? else {
            return failed("NODE_INPUT_INVALID");
        };
        let Some(Data::Findings(set)) = outputs.get("findings") else {
            return failed("NODE_INPUT_INVALID");
        };
        let found = set.findings.len();
        let Some(folder) = &self.request.output_dir else {
            return Ok(done(Vec::new(), found, 0));
        };
        let before = excel_export::steps_before(&self.workflow.edges, &node.id);
        // Through a merge step too: it succeeds with what arrived.
        let missing = self
            .workflow
            .nodes
            .iter()
            .filter(|n| before.contains(n.id.as_str()) && PRODUCERS.contains(&n.kind.as_str()))
            .filter(|n| !self.succeeded.contains(&n.id))
            .count();
        let count_of = |port: &str| -> usize {
            self.used
                .branches
                .iter()
                .filter(|(step, _)| before.contains(step.as_str()))
                .flat_map(|(_, branches)| branches)
                .filter(|branch| branch.port == port)
                .map(|branch| branch.records)
                .sum()
        };
        let undecided = (count_of("insufficient"), count_of(UNDECIDED_KEYS));
        let combined = self.used.combined.iter();
        let unknown = combined
            .filter(|(step, _)| before.contains(step.as_str()))
            .fold((0, 0), |(keyless, undated), (_, c)| {
                (keyless + c.keyless, undated + c.undated)
            });
        let ranged = self.used.ranged.iter();
        let in_no_range: usize = ranged
            .filter(|(step, _)| before.contains(step.as_str()))
            .map(|(_, r)| r.undated)
            .sum();
        let unknown = (unknown.0, unknown.1 + in_no_range);
        let unread: Vec<&str> = self
            .used
            .skipped
            .iter()
            .filter(|(step, _)| before.contains(step.as_str()))
            .flat_map(|(_, files)| files)
            .filter(|file| file.affects)
            .map(|file| file.file_name.as_str())
            .collect();
        let files: Vec<_> = self
            .used
            .files
            .iter()
            .filter(|(step, _)| before.contains(step.as_str()))
            .flat_map(|(_, files)| files)
            .collect();
        for (path, file) in &files {
            // Rows are marked by number: the file must be the one checked.
            if file_sha256(path).ok().as_deref() != Some(file.sha256.as_str()) {
                return failed("SOURCE_FILE_CHANGED");
            }
        }
        let written = excel_export::write(
            node,
            &self.request.date,
            folder,
            &set.findings,
            &files,
            excel_export::notice(missing, undecided, unknown, &unread),
        )
        .or_else(failed)?;
        let count = written.len();
        self.used.exported.extend(written);
        Ok(done(Vec::new(), found, count))
    }
}

fn findings_out(set: FindingSet, records_in: usize, records_out: usize) -> Outcome<Data> {
    done(
        vec![("findings", Data::Findings(Arc::new(set)))],
        records_in,
        records_out,
    )
}

fn merge(inputs: &Inputs<Data>) -> Result<Outcome<Data>> {
    let mut merged = FindingSet::default();
    for data in inputs.all("findings") {
        let Data::Findings(set) = data else {
            return failed("NODE_INPUT_INVALID");
        };
        merged.absorb(set);
    }
    sort_findings(&mut merged.findings);
    let count = merged.findings.len();
    Ok(findings_out(merged, inputs.all("findings").len(), count))
}

impl NodeHandler for AuditHandler<'_> {
    type Data = Data;

    fn run(&mut self, node: &Node, spec: &NodeSpec, inputs: &Inputs<Data>) -> Outcome<Data> {
        let outcome = match spec.kind {
            "trigger.manual" => Ok(done(vec![("start", Data::Signal)], 0, 0)),
            "flow.merge_findings" => merge(inputs),
            "output.store_run" => Self::store_run(inputs),
            "output.excel" => self.export_excel(node, inputs),
            "source.excel" | "source.folder" => self.excel_source(node),
            "source.files" => self.folder_files(node),
            "table.combine" => self.combine_files(node, inputs),
            "reconcile.tables" => self.reconcile_tables(node, inputs),
            "check.criteria" => self.check_criteria(node, inputs),
            "table.filter" => self.filter_step(node, inputs),
            "table.group" => group_step(node, inputs),
            "table.link" => link_step(node, inputs, self.unread_before(node, "right")),
            "table.totals" => totals_step(node, inputs),
            "table.classify" => self.classify_step(node, spec, inputs),
            // Steps outside the catalog (CR-005 removed 17) never pass validation.
            _ => failed("NODE_NOT_IMPLEMENTED"),
        };
        let outcome = outcome.unwrap_or_else(|outcome| outcome);
        if matches!(outcome, Outcome::Succeeded { .. }) {
            self.succeeded.insert(node.id.clone());
        }
        outcome
    }
}
