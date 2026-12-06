//! Node handlers for the audit workflow (WF-012). Each node calls the code
//! the app already used before workflows: `import-engine` for files,
//! `audit-core` rules and repository for findings. Nothing here decides
//! accounting meaning on its own.

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

use import_engine::daily_summary::{self, DailySummaryRow};
use import_engine::duplicates;
use import_engine::invoice_detail::{self, InvoiceRecord};
use import_engine::persist::{
    self, FileType, SourceFile, business_period, check_file_date, describe_file, file_sha256,
};
use import_engine::profile::{DailyLayout, DailyProfile, InvoiceLayout, InvoiceProfile};
use import_engine::profile_store::{self, ProfileKind};
use import_engine::source_schema::SourceSchema;
use import_engine::source_table::read_table;
use import_engine::time::now_vietnam_iso;
use import_engine::validation::ValidationReport;
use import_engine::workbook::{read_first_sheet, read_sheet};
use rusqlite::Connection;
use serde::de::DeserializeOwned;
use serde::{Deserialize, Serialize};
use serde_json::Value;
use uuid::Uuid;
use workflow_engine::catalog::NodeSpec;
use workflow_engine::execute::{Inputs, NodeHandler, Outcome, RunReport, execute};
use workflow_engine::{Node, ValidatedWorkflow};

use crate::criteria::CriteriaSet;
use crate::definition_store::{self, DefinitionError, DefinitionKind, RunMode};
use crate::finding::{Finding, Severity};
use crate::reconcile_profile::ReconcileProfile;
use crate::reconcile_tables::{self, ReconcileSet, Side};
use crate::repository::{
    self, AuditRun, ReviewStatus, StoredFinding, active_keywords, keyword_history,
};
use crate::rules::{SaleKeywords, check_discounts, check_returns, reconcile_with, sort_findings};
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
    pub daily_file: Option<PathBuf>,
    pub invoice_file: Option<PathBuf>,
    /// Versions and batches fixed before the run (WF-021).
    pub pins: Pins,
    /// One file per "Tệp Excel" step, by step id (WF-078).
    pub excel: BTreeMap<String, ExcelInput>,
    /// Trial: user definitions that are not active may run, and nothing is
    /// stored (ADR-012 §5).
    pub mode: RunMode,
    /// A rerun: the exact definition versions the run used, by (kind, key),
    /// whatever their status now (WF-079).
    pub replay: BTreeMap<(String, String), i64>,
}

/// What a run uses, fixed before it starts so it can be repeated exactly
/// (WF-021). A node parameter still wins over a pin.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Pins {
    pub keyword_version: Option<i64>,
    pub reconcile_profile_version: Option<i64>,
    /// When `true`, `source.ledger` reads exactly these batches, and a
    /// missing one stays missing; when `false` it reads the latest.
    #[serde(default)]
    pub batches_pinned: bool,
    pub daily_batch_id: Option<String>,
    pub invoice_batch_id: Option<String>,
}

/// Which export a file or batch is.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum FileKind {
    Daily,
    Invoice,
}

/// An imported batch.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct BatchRef {
    pub id: String,
    pub file_name: String,
}

/// Findings with what produced them, so `output.store_run` can record it.
#[derive(Debug, Clone, Default)]
pub struct FindingSet {
    pub findings: Vec<Finding>,
    pub invoice_batch: Option<BatchRef>,
    pub daily_batch: Option<BatchRef>,
    pub keyword_version: Option<i64>,
    pub reconcile_version: Option<i64>,
    /// Set by `output.store_run`.
    pub run_id: Option<String>,
    /// Per-record outcomes of user-defined steps (WF-078).
    pub outcomes: Vec<RecordOutcome>,
    /// A user-defined check produced this set (it needs no invoice batch).
    pub user_steps: bool,
}

impl FindingSet {
    fn absorb(&mut self, other: &FindingSet) {
        self.findings.extend(other.findings.iter().cloned());
        self.invoice_batch = self.invoice_batch.take().or(other.invoice_batch.clone());
        self.daily_batch = self.daily_batch.take().or(other.daily_batch.clone());
        self.keyword_version = self.keyword_version.or(other.keyword_version);
        self.reconcile_version = self.reconcile_version.or(other.reconcile_version);
        self.outcomes.extend(other.outcomes.iter().cloned());
        self.user_steps |= other.user_steps;
    }
}

/// What travels between the audit nodes.
#[derive(Debug, Clone)]
pub enum Data {
    Signal,
    File {
        path: PathBuf,
        kind: FileKind,
    },
    Report(ValidationReport),
    DailyRows {
        source: SourceFile,
        rows: Vec<DailySummaryRow>,
    },
    InvoiceRows {
        source: SourceFile,
        invoices: Vec<InvoiceRecord>,
    },
    Batch {
        kind: FileKind,
        batch: BatchRef,
    },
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

fn file_kind(node: &Node) -> Result<FileKind> {
    match node.params.get("file").and_then(Value::as_str) {
        Some("daily_report") => Ok(FileKind::Daily),
        Some("invoice_detail") => Ok(FileKind::Invoice),
        _ => failed("NODE_NOT_IMPLEMENTED"),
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
        // A user check's findings carry its criteria set key as code.
        "check.criteria" => node
            .params
            .get("criteria")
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

fn daily_layout(conn: &Connection, version: Option<i64>) -> Result<(i64, DailyLayout)> {
    let (version, profile): (i64, DailyProfile) =
        profile_at(conn, ProfileKind::DailySummary, version)?;
    let layout = profile.validate().or_else(|_| failed("PROFILE_CORRUPT"))?;
    Ok((version, layout))
}

fn invoice_layout(conn: &Connection, version: Option<i64>) -> Result<(i64, InvoiceLayout)> {
    let (version, profile): (i64, InvoiceProfile) =
        profile_at(conn, ProfileKind::InvoiceDetail, version)?;
    let layout = profile.validate().or_else(|_| failed("PROFILE_CORRUPT"))?;
    Ok((version, layout))
}

fn reconcile_profile(conn: &Connection, version: Option<i64>) -> Result<(i64, ReconcileProfile)> {
    let (version, profile): (i64, ReconcileProfile) =
        profile_at(conn, ProfileKind::Reconcile, version)?;
    profile.validate().or_else(|_| failed("PROFILE_CORRUPT"))?;
    Ok((version, profile))
}

fn keywords(conn: &Connection, version: Option<i64>) -> Result<SaleKeywords> {
    let Some(version) = version else {
        return db(active_keywords(conn));
    };
    db(keyword_history(conn))?
        .into_iter()
        .find(|stored| stored.version == version)
        .map(|stored| SaleKeywords {
            version,
            keywords: stored.keywords,
        })
        .map_or_else(|| failed("KEYWORD_VERSION_NOT_FOUND"), Ok)
}

fn input_file(inputs: &Inputs<Data>) -> Result<(PathBuf, FileKind)> {
    match inputs.one("file") {
        Some(Data::File { path, kind }) => Ok((path.clone(), *kind)),
        _ => failed("NODE_INPUT_INVALID"),
    }
}

fn batch(inputs: &Inputs<Data>, port: &str, want: FileKind) -> Result<BatchRef> {
    match inputs.one(port) {
        Some(Data::Batch { kind, batch }) if *kind == want => Ok(batch.clone()),
        _ => failed("NODE_INPUT_INVALID"),
    }
}

/// Parsed rows, period and source description of a file.
enum Parsed {
    Daily(SourceFile, Vec<DailySummaryRow>),
    Invoice(SourceFile, Vec<InvoiceRecord>),
}

impl AuditHandler<'_> {
    fn validate(&self, node: &Node, inputs: &Inputs<Data>) -> Result<Outcome<Data>> {
        let (path, kind) = input_file(inputs)?;
        if kind != file_kind(node)? {
            return failed("NODE_INPUT_INVALID");
        }
        let file_name = persist::file_name_of(&path);
        let report = match read_first_sheet(&path) {
            Err(error) => ValidationReport::unreadable(&file_name, &error.to_string()),
            Ok((sheet, range)) => match kind {
                FileKind::Daily => {
                    let (_, layout) = daily_layout(self.conn, None)?;
                    daily_summary::validate_range_with(&range, &sheet, &file_name, &layout)
                }
                FileKind::Invoice => {
                    let (_, layout) = invoice_layout(self.conn, None)?;
                    invoice_detail::validate_range_with(&range, &sheet, &file_name, &layout)
                }
            },
        };
        Ok(gate(path, kind, report))
    }

    fn parse(&self, path: &Path, kind: FileKind, version: Option<i64>) -> Result<Parsed> {
        let Ok((sheet, range)) = read_first_sheet(path) else {
            return failed("FILE_UNREADABLE");
        };
        match kind {
            FileKind::Daily => {
                let (version, layout) = daily_layout(self.conn, version)?;
                let rows = daily_summary::parse_range_with(&range, &sheet, &layout)
                    .or_else(|error| failed(error.code()))?;
                let mut source =
                    describe_file(path, FileType::DailySummary).or_else(|e| failed(e.code()))?;
                source.profile_version = Some(version);
                Ok(Parsed::Daily(source, rows))
            }
            FileKind::Invoice => {
                let (version, layout) = invoice_layout(self.conn, version)?;
                let invoices = invoice_detail::parse_range_with(&range, &sheet, &layout)
                    .or_else(|error| failed(error.code()))?;
                let mut source =
                    describe_file(path, FileType::InvoiceDetail).or_else(|e| failed(e.code()))?;
                source.profile_version = Some(version);
                check_file_date(
                    &source.file_name,
                    invoices.iter().map(|invoice| invoice.invoice_date.as_str()),
                )
                .or_else(|error| failed(error.code()))?;
                Ok(Parsed::Invoice(source, invoices))
            }
        }
    }

    fn duplicate_check(&self, node: &Node, inputs: &Inputs<Data>) -> Result<Outcome<Data>> {
        let (path, kind) = input_file(inputs)?;
        if kind != file_kind(node)? {
            return failed("NODE_INPUT_INVALID");
        }
        let file_name = persist::file_name_of(&path);
        let mut report = ValidationReport::new(&file_name, None);
        match self.parse(&path, kind, None)? {
            Parsed::Daily(source, rows) => {
                report.data_rows = rows.len();
                let (from, to) = business_period(rows.iter().map(|row| row.report_date.as_str()));
                db(duplicates::check_file(
                    self.conn,
                    &mut report,
                    &source,
                    (from.as_deref(), to.as_deref()),
                ))?;
            }
            Parsed::Invoice(source, invoices) => {
                report.data_rows = invoices.len();
                let (from, to) =
                    business_period(invoices.iter().map(|invoice| invoice.invoice_date.as_str()));
                let same = db(duplicates::check_file(
                    self.conn,
                    &mut report,
                    &source,
                    (from.as_deref(), to.as_deref()),
                ))?;
                if !same {
                    db(duplicates::check_invoice_codes(
                        self.conn,
                        &mut report,
                        &invoices,
                    ))?;
                }
            }
        }
        Ok(gate(path, kind, report))
    }

    fn map_columns(&self, node: &Node, inputs: &Inputs<Data>) -> Result<Outcome<Data>> {
        let (path, kind) = input_file(inputs)?;
        if kind != file_kind(node)? {
            return failed("NODE_INPUT_INVALID");
        }
        Ok(
            match self.parse(&path, kind, version_param(node, "profile_version"))? {
                Parsed::Daily(source, rows) => {
                    let count = rows.len();
                    done(vec![("data", Data::DailyRows { source, rows })], 1, count)
                }
                Parsed::Invoice(source, invoices) => {
                    let count = invoices.len();
                    done(
                        vec![("data", Data::InvoiceRows { source, invoices })],
                        1,
                        count,
                    )
                }
            },
        )
    }

    fn persist(&mut self, inputs: &Inputs<Data>) -> Result<Outcome<Data>> {
        let (kind, source, result, count) = match inputs.one("data") {
            Some(Data::DailyRows { source, rows }) => (
                FileKind::Daily,
                source,
                persist::persist_daily_summary(self.conn, source, rows),
                rows.len(),
            ),
            Some(Data::InvoiceRows { source, invoices }) => (
                FileKind::Invoice,
                source,
                persist::persist_invoice_detail(self.conn, source, invoices),
                invoices.len(),
            ),
            _ => return failed("NODE_INPUT_INVALID"),
        };
        let result = result.or_else(|error| failed(error.code()))?;
        let batch = BatchRef {
            id: result.import_batch_id,
            file_name: source.file_name.clone(),
        };
        Ok(done(
            vec![("data", Data::Batch { kind, batch })],
            count,
            result.row_count,
        ))
    }

    fn ledger(&self, node: &Node) -> Result<Outcome<Data>> {
        let kind = file_kind(node)?;
        let file_type = match kind {
            FileKind::Daily => "DAILY_SUMMARY",
            FileKind::Invoice => "INVOICE_DETAIL",
        };
        let pins = &self.request.pins;
        let found = if pins.batches_pinned {
            let pinned = match kind {
                FileKind::Daily => pins.daily_batch_id.as_deref(),
                FileKind::Invoice => pins.invoice_batch_id.as_deref(),
            };
            match pinned {
                Some(id) => db(repository::batch_by_id(self.conn, id))?,
                None => None,
            }
        } else {
            db(repository::latest_batch(
                self.conn,
                file_type,
                &self.request.date,
            ))?
        };
        let Some(found) = found else {
            return Err(Outcome::InsufficientData {
                code: "LEDGER_DAY_NOT_IMPORTED".to_string(),
            });
        };
        let batch = BatchRef {
            id: found.id,
            file_name: found.file_name,
        };
        Ok(done(vec![("data", Data::Batch { kind, batch })], 0, 1))
    }

    fn discount_rule(
        &self,
        node: &Node,
        inputs: &Inputs<Data>,
        rule: &str,
    ) -> Result<Outcome<Data>> {
        let invoices = batch(inputs, "invoices", FileKind::Invoice)?;
        let keywords = keywords(
            self.conn,
            version_param(node, "keyword_version").or(self.request.pins.keyword_version),
        )?;
        let loaded = db(repository::load_invoices(self.conn, &invoices.id))?;
        let findings: Vec<Finding> = check_discounts(&loaded, &keywords)
            .into_iter()
            .filter(|finding| finding.rule_code == rule)
            .collect();
        let count = findings.len();
        Ok(findings_out(
            FindingSet {
                findings,
                invoice_batch: Some(invoices),
                keyword_version: (rule == "DG06").then_some(keywords.version),
                ..FindingSet::default()
            },
            loaded.len(),
            count,
        ))
    }

    fn reconcile(&self, node: &Node, inputs: &Inputs<Data>) -> Result<Outcome<Data>> {
        let daily = batch(inputs, "daily", FileKind::Daily)?;
        let invoices = batch(inputs, "invoices", FileKind::Invoice)?;
        let (version, profile) = reconcile_profile(
            self.conn,
            version_param(node, "profile_version").or(self.request.pins.reconcile_profile_version),
        )?;
        let documents = db(repository::load_daily(self.conn, &daily.id))?;
        let loaded = db(repository::load_invoices(self.conn, &invoices.id))?;
        let findings = reconcile_with(&documents, &loaded, &profile);
        let count = findings.len();
        Ok(findings_out(
            FindingSet {
                findings,
                invoice_batch: Some(invoices),
                daily_batch: Some(daily),
                reconcile_version: Some(version),
                ..FindingSet::default()
            },
            documents.len() + loaded.len(),
            count,
        ))
    }

    fn return_pairing(&self, node: &Node, inputs: &Inputs<Data>) -> Result<Outcome<Data>> {
        let daily = batch(inputs, "daily", FileKind::Daily)?;
        let (version, profile) = reconcile_profile(
            self.conn,
            version_param(node, "profile_version").or(self.request.pins.reconcile_profile_version),
        )?;
        let documents = db(repository::load_daily(self.conn, &daily.id))?;
        let findings = check_returns(&documents, &profile.return_pairing);
        let count = findings.len();
        Ok(findings_out(
            FindingSet {
                findings,
                daily_batch: Some(daily),
                reconcile_version: Some(version),
                ..FindingSet::default()
            },
            documents.len(),
            count,
        ))
    }

    /// The definition version a user-defined step runs with. Production: the
    /// `ACTIVE` version (WF-FR-014), so activating or rolling back a version
    /// takes effect without editing the workflow. Trial: the step's pinned
    /// version, else the newest. A rerun: the version the run recorded.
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
        let stored = match (replayed, self.request.mode) {
            (Some(version), _) => definition_store::load(self.conn, kind, key, *version),
            (None, RunMode::Production) => {
                definition_store::resolve_for_run(self.conn, kind, key, None, RunMode::Production)
            }
            (None, RunMode::Trial) => definition_store::resolve_for_run(
                self.conn,
                kind,
                key,
                version_param(node, version_name),
                RunMode::Trial,
            ),
        }
        .map_err(|error| Outcome::Failed {
            code: match error {
                DefinitionError::NotRunnable if self.request.mode == RunMode::Production => {
                    "DEFINITION_NOT_ACTIVE"
                }
                other => other.code(),
            }
            .to_string(),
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
        let table = reconcile_tables::reconcile(
            &set,
            Side {
                columns: &left.columns,
                records: &left.table.records,
            },
            Side {
                columns: &right.columns,
                records: &right.table.records,
            },
        )
        .or_else(|_| failed("DEFINITION_COLUMNS_MISMATCH"))?;
        let records_in = left.table.records.len() + right.table.records.len();
        let count = table.rows.len();
        let reconciled = UserReconciled {
            node: node.id.clone(),
            columns: set.table_columns(&left.columns),
            set: set_ref,
            definition: set,
            table,
            left: left.file.clone(),
            right: right.file.clone(),
        };
        Ok(done(
            vec![("table", Data::Reconciled(Box::new(reconciled)))],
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
        let (records_in, checked, mut outcomes) =
            match (inputs.one("table"), inputs.one("reconcile")) {
                (Some(Data::Table(table)), None) => (
                    table.table.records.len(),
                    user_steps::check_file(&node.id, &criteria_ref, &set, table),
                    Vec::new(),
                ),
                (None, Some(Data::Reconciled(reconciled))) => (
                    reconciled.table.rows.len(),
                    user_steps::check_reconciled(&node.id, &criteria_ref, &set, reconciled),
                    reconcile_outcomes(reconciled),
                ),
                _ => return failed("NODE_INPUT_INVALID"),
            };
        let (findings, checked_outcomes) =
            checked.or_else(|_| failed("DEFINITION_COLUMNS_MISMATCH"))?;
        outcomes.extend(checked_outcomes);
        let count = findings.len();
        Ok(findings_out(
            FindingSet {
                findings,
                outcomes,
                user_steps: true,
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
        let invoice_batch = set.invoice_batch.clone();
        if invoice_batch.is_none() && !set.user_steps {
            return failed("AUDIT_INVOICE_DETAIL_MISSING");
        }
        if self.request.mode == RunMode::Trial {
            // A trial run shows its findings but stores nothing (ADR-012 §5).
            let count = set.findings.len();
            return Ok(findings_out(set.clone(), count, count));
        }
        let built_in = invoice_batch.is_some();
        let pins = &self.request.pins;
        let keyword_set_version = match (built_in, set.keyword_version.or(pins.keyword_version)) {
            (false, _) => None,
            (true, Some(version)) => Some(version),
            (true, None) => Some(db(active_keywords(self.conn))?.version),
        };
        let reconcile_profile_version = match (
            built_in,
            set.reconcile_version.or(pins.reconcile_profile_version),
        ) {
            (false, _) => None,
            (true, Some(version)) => Some(version),
            (true, None) => Some(reconcile_profile(self.conn, None)?.0),
        };
        let mut findings = set.findings.clone();
        if built_in && set.daily_batch.is_none() {
            // As run_audit: say the reconciliation steps had no report.
            findings.push(repository::source_missing(&self.request.date));
        }
        // Two checks on one reconciliation table both carry its rows.
        let mut seen = std::collections::HashSet::new();
        let outcomes: Vec<RecordOutcome> = set
            .outcomes
            .iter()
            .filter(|o| seen.insert((o.node.clone(), o.kind.as_str(), o.record_ref.to_string())))
            .cloned()
            .collect();
        let run = AuditRun {
            id: Uuid::new_v4().to_string(),
            business_date: self.request.date.clone(),
            invoice_batch_id: invoice_batch.as_ref().map(|b| b.id.clone()),
            invoice_file: invoice_batch.map(|b| b.file_name),
            daily_batch_id: set.daily_batch.as_ref().map(|b| b.id.clone()),
            daily_file: set.daily_batch.as_ref().map(|b| b.file_name.clone()),
            started_at: self.started_at.clone(),
            keyword_set_version,
            reconcile_profile_version,
            findings: findings
                .into_iter()
                .map(|finding| StoredFinding {
                    id: Uuid::new_v4().to_string(),
                    status: ReviewStatus::Open,
                    finding,
                })
                .collect(),
        };
        db(repository::store(self.conn, &run, &outcomes))?;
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

/// Passes the file on only when the report has no error.
fn gate(path: PathBuf, kind: FileKind, report: ValidationReport) -> Outcome<Data> {
    let rows = report.data_rows;
    let importable = report.is_importable();
    let mut outputs = vec![("report", Data::Report(report))];
    if importable {
        outputs.push(("file", Data::File { path, kind }));
    }
    done(outputs, 1, rows)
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

fn branch(node: &Node, inputs: &Inputs<Data>) -> Result<Outcome<Data>> {
    let Some(Data::Findings(set)) = inputs.one("findings") else {
        return failed("NODE_INPUT_INVALID");
    };
    let threshold = match node.params.get("min_severity").and_then(Value::as_str) {
        Some("WARNING") => Severity::Warning,
        Some("INFO") => Severity::Info,
        _ => Severity::Error,
    };
    // Severity orders Error < Warning < Info.
    let hit = set.findings.iter().any(|f| f.severity <= threshold);
    let count = set.findings.len();
    Ok(done(
        vec![
            ("findings", Data::Findings(set.clone())),
            (if hit { "yes" } else { "no" }, Data::Signal),
        ],
        count,
        count,
    ))
}

impl NodeHandler for AuditHandler<'_> {
    type Data = Data;

    fn run(&mut self, node: &Node, spec: &NodeSpec, inputs: &Inputs<Data>) -> Outcome<Data> {
        let outcome = match spec.kind {
            "trigger.manual" | "trigger.folder" => Ok(done(vec![("start", Data::Signal)], 0, 0)),
            "source.daily_report" | "source.invoice_detail" => {
                let (path, kind) = if spec.kind == "source.daily_report" {
                    (&self.request.daily_file, FileKind::Daily)
                } else {
                    (&self.request.invoice_file, FileKind::Invoice)
                };
                match path {
                    Some(path) => Ok(done(
                        vec![(
                            "file",
                            Data::File {
                                path: path.clone(),
                                kind,
                            },
                        )],
                        0,
                        1,
                    )),
                    None => failed("SOURCE_FILE_NOT_GIVEN"),
                }
            }
            "source.ledger" => self.ledger(node),
            "import.validate" => self.validate(node, inputs),
            "import.duplicate_check" => self.duplicate_check(node, inputs),
            "import.map_columns" => self.map_columns(node, inputs),
            "import.persist" => self.persist(inputs),
            "rule.dg06_sale_line_discount" => self.discount_rule(node, inputs, "DG06"),
            "rule.dg01_stacked_discount" => self.discount_rule(node, inputs, "DG01"),
            "rule.bc_reconcile" => self.reconcile(node, inputs),
            "rule.return_pairing" => self.return_pairing(node, inputs),
            "flow.merge_findings" => merge(inputs),
            "flow.if_findings" => branch(node, inputs),
            "output.store_run" => self.store_run(inputs),
            "source.excel" => self.excel_source(node),
            "reconcile.tables" => self.reconcile_tables(node, inputs),
            "check.criteria" => self.check_criteria(node, inputs),
            // Reserved nodes never pass validation.
            _ => failed("NODE_NOT_IMPLEMENTED"),
        };
        outcome.unwrap_or_else(|outcome| outcome)
    }
}
