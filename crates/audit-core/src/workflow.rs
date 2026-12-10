//! Node handlers for the audit workflow (WF-012). Each node calls the code
//! the app already used before workflows: `import-engine` for files,
//! `audit-core` rules and repository for findings. Nothing here decides
//! accounting meaning on its own.

use std::collections::BTreeMap;
use std::path::PathBuf;

use import_engine::persist::{self, file_sha256};
use import_engine::profile_store::{self, ProfileKind};
use import_engine::source_schema::SourceSchema;
use import_engine::source_table::read_table;
use import_engine::time::now_vietnam_iso;
use import_engine::workbook::read_sheet;
use rusqlite::Connection;
use serde::de::DeserializeOwned;
use serde_json::Value;
use uuid::Uuid;
use workflow_engine::catalog::NodeSpec;
use workflow_engine::execute::{Inputs, NodeHandler, Outcome, RunReport, execute};
use workflow_engine::{Node, ValidatedWorkflow, findings_reach_store};

use crate::criteria::{self, CriteriaSet};
use crate::definition_store::{self, DefinitionKind, RunMode};
use crate::finding::{Finding, Severity};
use crate::reconcile_profile::ReconcileProfile;
use crate::reconcile_tables::{self, ReconcileSet, Side};
use crate::repository::{self, AuditRun, ReviewStatus, StoredFinding};
use crate::rules::sort_findings;
use crate::user_steps::{
    self, DefRef, FileRef, RecordOutcome, UserReconciled, UserTable, reconcile_outcomes,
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
    /// One file per "Tệp Excel" step, by step id (WF-078).
    pub excel: BTreeMap<String, ExcelInput>,
    /// Trial: user definitions that are not active may run, and nothing is
    /// stored (ADR-012 §5).
    pub mode: RunMode,
    /// A rerun: the exact definition versions the run used, by (kind, key),
    /// whatever their status now (WF-079).
    pub replay: BTreeMap<(String, String), i64>,
}

/// Findings with what produced them, so `output.store_run` can record it.
#[derive(Debug, Clone, Default)]
pub struct FindingSet {
    pub findings: Vec<Finding>,
    /// Set by `output.store_run`.
    pub run_id: Option<String>,
    /// Per-record outcomes of user-defined steps (WF-078).
    pub outcomes: Vec<RecordOutcome>,
    /// A user-defined check produced this set (it needs no invoice batch).
    pub user_steps: bool,
    /// WF-093: reconciliation tables behind these outcomes, stored with the
    /// run so its result table shows Trái / Phải / Chênh lệch.
    pub tables: Vec<UserReconciled>,
}

impl FindingSet {
    fn absorb(&mut self, other: &FindingSet) {
        self.findings.extend(other.findings.iter().cloned());
        self.outcomes.extend(other.outcomes.iter().cloned());
        self.user_steps |= other.user_steps;
        self.tables.extend(other.tables.iter().cloned());
    }
}

/// What travels between the audit nodes.
#[derive(Debug, Clone)]
pub enum Data {
    Signal,
    Findings(FindingSet),
    /// A "Tệp Excel" read through its schema.
    Table(Box<UserTable>),
    /// A reconciliation table.
    Reconciled(Box<UserReconciled>),
}

/// The run report and the stored audit run, if one was stored.
pub struct WorkflowRun {
    pub report: RunReport<Data>,
    pub audit_run_id: Option<String>,
    /// What the user-defined steps read, for the run log (WF-078).
    pub used: Used,
}

/// Files and definition versions the user-defined steps used.
#[derive(Debug, Clone, Default)]
pub struct Used {
    /// Step id → the file it read.
    pub files: BTreeMap<String, (PathBuf, FileRef)>,
    pub definitions: Vec<(DefinitionKind, DefRef)>,
}

/// Runs `workflow` for one business day.
pub fn run_workflow(
    conn: &mut Connection,
    workflow: &ValidatedWorkflow,
    request: &DayRequest,
) -> WorkflowRun {
    let started = std::time::Instant::now();
    let mut handler = AuditHandler {
        conn,
        workflow,
        request,
        started_at: now_vietnam_iso(),
        used: Used::default(),
    };
    let report = execute(workflow, &mut handler);
    let audit_run_id = report
        .nodes
        .iter()
        .filter(|run| run.node_kind == "output.store_run")
        .find_map(|run| match report.output(&run.node_id, "findings") {
            Some(Data::Findings(set)) => set.run_id.clone(),
            _ => None,
        });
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
        used: handler.used,
    }
}

struct AuditHandler<'a> {
    conn: &'a mut Connection,
    /// The workflow version being run (WF-104: where a step's findings go).
    workflow: &'a ValidatedWorkflow,
    request: &'a DayRequest,
    started_at: String,
    used: Used,
}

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
        let parsed =
            serde_json::from_value(stored.definition).or_else(|_| failed("DEFINITION_CORRUPT"))?;
        let reference = DefRef {
            key: stored.key,
            version: stored.version,
            sha256: stored.sha256,
        };
        self.used.definitions.push((kind, reference.clone()));
        Ok((reference, parsed))
    }

    /// `source.excel`: reads the step's file through its schema (WF-072).
    fn excel_source(&mut self, node: &Node) -> Result<Outcome<Data>> {
        let (schema_ref, schema): (DefRef, SourceSchema) = self.definition(
            node,
            DefinitionKind::SourceSchema,
            ("schema", "schema_version"),
        )?;
        let Some(input) = self.request.excel.get(&node.id) else {
            return failed("SOURCE_FILE_NOT_GIVEN");
        };
        let sha256 = file_sha256(&input.path).or_else(|e| failed(e.code()))?;
        if input
            .sha256
            .as_ref()
            .is_some_and(|expected| *expected != sha256)
        {
            return failed("SOURCE_FILE_CHANGED");
        }
        let (sheet, range) =
            read_sheet(&input.path, &schema.sheet).or_else(|e| failed(e.code()))?;
        let table = read_table(&range, &sheet, &schema);
        if let Some(issue) = table.issues.iter().find(|issue| issue.blocking) {
            return failed(issue.code);
        }
        let file = FileRef {
            file_name: persist::file_name_of(&input.path),
            sha256,
            sheet,
            schema: schema_ref,
        };
        self.used
            .files
            .insert(node.id.clone(), (input.path.clone(), file.clone()));
        let count = table.records.len();
        Ok(done(
            vec![(
                "table",
                Data::Table(Box::new(UserTable {
                    file,
                    columns: schema.effective_columns(),
                    schema,
                    table,
                })),
            )],
            1,
            count,
        ))
    }

    /// `reconcile.tables`: the reconciliation table of two files (WF-076).
    fn reconcile_tables(&mut self, node: &Node, inputs: &Inputs<Data>) -> Result<Outcome<Data>> {
        let (Some(Data::Table(left)), Some(Data::Table(right))) =
            (inputs.one("left"), inputs.one("right"))
        else {
            return failed("NODE_INPUT_INVALID");
        };
        let (set_ref, set): (DefRef, ReconcileSet) =
            self.definition(node, DefinitionKind::ReconcileSet, ("set", "set_version"))?;
        // WF-104: the set used reports one-sided keys but this version does
        // not store them (the set changed after the workflow was saved):
        // fail rather than drop the findings silently (AGENTS.md §6.1).
        if set.reports() && !findings_reach_store(&self.workflow.workflow, &node.id) {
            return failed("FINDINGS_NOT_STORED");
        }
        // WF-089: the line or order table of each file, as the set says.
        let (left_columns, left_table) = left.pick(set.left_table).or_else(|e| failed(e.code))?;
        let (right_columns, right_table) =
            right.pick(set.right_table).or_else(|e| failed(e.code))?;
        let table = reconcile_tables::reconcile(
            &set,
            Side {
                columns: &left_columns,
                records: &left_table.records,
            },
            Side {
                columns: &right_columns,
                records: &right_table.records,
            },
        )
        .or_else(|_| failed("DEFINITION_COLUMNS_MISMATCH"))?;
        let records_in = left_table.records.len() + right_table.records.len();
        let count = table.rows.len();
        let comparison_names = set
            .comparisons
            .iter()
            .map(|c| {
                (
                    c.id.clone(),
                    ReconcileSet::comparison_name(c, &left_columns, &right_columns),
                )
            })
            .collect();
        let reconciled = UserReconciled {
            node: node.id.clone(),
            columns: set.table_columns(&left_columns),
            set: set_ref,
            definition: set,
            table,
            left: left.file.clone(),
            right: right.file.clone(),
            left_name: left.schema.name.clone(),
            right_name: right.schema.name.clone(),
            comparison_names,
        };
        // WF-104: the optional findings port; empty unless the set reports
        // one-sided keys. Its outcomes are the table rows, as a check stores.
        let (findings, outcomes) = user_steps::missing_findings(&reconciled);
        let findings = Data::Findings(FindingSet {
            findings,
            outcomes,
            user_steps: true,
            tables: vec![reconciled.clone()],
            ..FindingSet::default()
        });
        Ok(done(
            vec![
                ("table", Data::Reconciled(Box::new(reconciled))),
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
        let (records_in, checked, mut outcomes, tables) =
            match (inputs.one("table"), inputs.one("reconcile")) {
                (Some(Data::Table(table)), None) => (
                    table.table.records.len(),
                    user_steps::check_file(&node.id, &criteria_ref, &set, table),
                    Vec::new(),
                    Vec::new(),
                ),
                (None, Some(Data::Reconciled(reconciled))) => (
                    reconciled.table.rows.len(),
                    user_steps::check_reconciled(&node.id, &criteria_ref, &set, reconciled),
                    reconcile_outcomes(reconciled),
                    vec![(**reconciled).clone()],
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
                failed("DEFINITION_COLUMNS_MISMATCH")
            }
        })?;
        outcomes.extend(checked_outcomes);
        let count = findings.len();
        Ok(findings_out(
            FindingSet {
                findings,
                outcomes,
                user_steps: true,
                tables,
                ..FindingSet::default()
            },
            records_in,
            count,
        ))
    }

    fn store_run(&mut self, inputs: &Inputs<Data>) -> Result<Outcome<Data>> {
        let Some(Data::Findings(set)) = inputs.one("findings") else {
            return failed("NODE_INPUT_INVALID");
        };
        if !set.user_steps {
            return failed("NODE_INPUT_INVALID");
        }
        if self.request.mode == RunMode::Trial {
            // A trial run shows its findings but stores nothing (ADR-012 §5).
            let count = set.findings.len();
            return Ok(findings_out(set.clone(), count, count));
        }
        let findings = set.findings.clone();
        // Two checks on one reconciliation table both carry its rows; the
        // copy with a finding (WF-104: from the reconcile step) is kept.
        let mut seen: std::collections::HashMap<_, usize> = std::collections::HashMap::new();
        let mut outcomes: Vec<RecordOutcome> = Vec::new();
        for o in &set.outcomes {
            let key = (o.node.clone(), o.kind.as_str(), o.record_ref.to_string());
            if let Some(&i) = seen.get(&key) {
                if o.has_finding && !outcomes[i].has_finding {
                    outcomes[i] = o.clone();
                }
            } else {
                seen.insert(key, outcomes.len());
                outcomes.push(o.clone());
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
            business_date: self.request.date.clone(),
            started_at: self.started_at.clone(),
            findings: findings
                .into_iter()
                .map(|finding| StoredFinding {
                    id: Uuid::new_v4().to_string(),
                    status: ReviewStatus::Open,
                    finding,
                })
                .collect(),
        };
        db(repository::store(self.conn, &run, &outcomes, &tables))?;
        let errors = run
            .findings
            .iter()
            .filter(|f| f.severity == Severity::Error)
            .count();
        repository::log_run(&run, errors);
        let mut stored = set.clone();
        stored.run_id = Some(run.id);
        let count = stored.findings.len();
        Ok(findings_out(stored, count, count))
    }
}

fn findings_out(set: FindingSet, records_in: usize, records_out: usize) -> Outcome<Data> {
    done(
        vec![("findings", Data::Findings(set))],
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
            "output.store_run" => self.store_run(inputs),
            "source.excel" => self.excel_source(node),
            "reconcile.tables" => self.reconcile_tables(node, inputs),
            "check.criteria" => self.check_criteria(node, inputs),
            // Steps outside the catalog (CR-005 removed 17) never pass validation.
            _ => failed("NODE_NOT_IMPLEMENTED"),
        };
        outcome.unwrap_or_else(|outcome| outcome)
    }
}
