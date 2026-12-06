//! Node handlers for the audit workflow (WF-012). Each node calls the code
//! the app already used before workflows: `import-engine` for files,
//! `audit-core` rules and repository for findings. Nothing here decides
//! accounting meaning on its own.

use std::path::{Path, PathBuf};

use import_engine::daily_summary::{self, DailySummaryRow};
use import_engine::duplicates;
use import_engine::invoice_detail::{self, InvoiceRecord};
use import_engine::persist::{
    self, FileType, SourceFile, business_period, check_file_date, describe_file,
};
use import_engine::profile::{DailyLayout, DailyProfile, InvoiceLayout, InvoiceProfile};
use import_engine::profile_store::{self, ProfileKind};
use import_engine::time::now_vietnam_iso;
use import_engine::validation::ValidationReport;
use import_engine::workbook::read_first_sheet;
use rusqlite::Connection;
use serde::de::DeserializeOwned;
use serde::{Deserialize, Serialize};
use serde_json::Value;
use uuid::Uuid;
use workflow_engine::catalog::NodeSpec;
use workflow_engine::execute::{Inputs, NodeHandler, Outcome, RunReport, execute};
use workflow_engine::{Node, ValidatedWorkflow};

use crate::finding::{Finding, Severity};
use crate::reconcile_profile::ReconcileProfile;
use crate::repository::{
    self, AuditRun, ReviewStatus, StoredFinding, active_keywords, keyword_history,
};
use crate::rules::{SaleKeywords, check_discounts, check_returns, reconcile_with, sort_findings};

/// What one run is for: a business day and the files the sources read.
#[derive(Debug, Clone)]
pub struct DayRequest {
    /// `YYYY-MM-DD`, Vietnam-local.
    pub date: String,
    pub daily_file: Option<PathBuf>,
    pub invoice_file: Option<PathBuf>,
    /// Versions and batches fixed before the run (WF-021).
    pub pins: Pins,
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
}

impl FindingSet {
    fn absorb(&mut self, other: &FindingSet) {
        self.findings.extend(other.findings.iter().cloned());
        self.invoice_batch = self.invoice_batch.take().or(other.invoice_batch.clone());
        self.daily_batch = self.daily_batch.take().or(other.daily_batch.clone());
        self.keyword_version = self.keyword_version.or(other.keyword_version);
        self.reconcile_version = self.reconcile_version.or(other.reconcile_version);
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
}

/// The run report and the stored audit run, if one was stored.
pub struct WorkflowRun {
    pub report: RunReport<Data>,
    pub audit_run_id: Option<String>,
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
    }
}

struct AuditHandler<'a> {
    conn: &'a mut Connection,
    request: &'a DayRequest,
    started_at: String,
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

    fn store_run(&mut self, inputs: &Inputs<Data>) -> Result<Outcome<Data>> {
        let Some(Data::Findings(set)) = inputs.one("findings") else {
            return failed("NODE_INPUT_INVALID");
        };
        let Some(invoice_batch) = set.invoice_batch.clone() else {
            return failed("AUDIT_INVOICE_DETAIL_MISSING");
        };
        let pins = &self.request.pins;
        let keyword_set_version = match set.keyword_version.or(pins.keyword_version) {
            Some(version) => version,
            None => db(active_keywords(self.conn))?.version,
        };
        let reconcile_profile_version =
            match set.reconcile_version.or(pins.reconcile_profile_version) {
                Some(version) => version,
                None => reconcile_profile(self.conn, None)?.0,
            };
        let mut findings = set.findings.clone();
        if set.daily_batch.is_none() {
            // As run_audit: say the reconciliation steps had no report.
            findings.push(repository::source_missing(&self.request.date));
        }
        let run = AuditRun {
            id: Uuid::new_v4().to_string(),
            business_date: self.request.date.clone(),
            invoice_batch_id: invoice_batch.id,
            invoice_file: invoice_batch.file_name,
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
        db(repository::store(self.conn, &run))?;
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
            // Reserved nodes never pass validation.
            _ => failed("NODE_NOT_IMPLEMENTED"),
        };
        outcome.unwrap_or_else(|outcome| outcome)
    }
}
