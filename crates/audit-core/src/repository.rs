//! Loads one business day from the ledger, runs the rules, stores the run.
//!
//! The rules themselves stay pure (`crate::rules`); this module is the only
//! place that reads or writes SQLite for the audit.

use std::collections::BTreeMap;
use std::fmt;
use std::ops::Deref;

use import_engine::daily_summary::is_document_detail;
use import_engine::profile_store::{self, ProfileKind, ProfileStoreError, StoredProfile};
use import_engine::time::now_vietnam_iso;
use rusqlite::{Connection, OptionalExtension, params};
use serde_json::{Value, json};
use uuid::Uuid;

use crate::finding::{Finding, Severity};
use crate::input::{DailyDocument, DailyRow, DocumentKind, InvoiceInput, LineInput};
use crate::reconcile_profile::ReconcileProfile;
use crate::rules::{
    KeywordError, POLICY_VERSION, SaleKeywords, check_discounts, check_returns, reconcile_with,
    validate_keywords,
};
use crate::user_steps::{FileRef, RecordOutcome, UserReconciled};

/// A completed audit of one business day.
#[derive(Debug, Clone)]
pub struct AuditRun {
    pub id: String,
    /// `YYYY-MM-DD`, Vietnam-local.
    pub business_date: String,
    /// `None` for a run made only of "Tệp Excel" steps (WF-078).
    pub invoice_batch_id: Option<String>,
    pub invoice_file: Option<String>,
    pub daily_batch_id: Option<String>,
    pub daily_file: Option<String>,
    pub started_at: String,
    /// `sale_keyword_set.version` used by DG06 in this run; `None` when no
    /// built-in rule ran.
    pub keyword_set_version: Option<i64>,
    /// `mapping_profile` version (kind `RECONCILE`) of the comparison pairs;
    /// `None` when no built-in rule ran.
    pub reconcile_profile_version: Option<i64>,
    pub findings: Vec<StoredFinding>,
}

/// Review state of a finding (FR-REVIEW-002). The four values of the
/// `audit_finding.status` column: Mới phát hiện, Đang xác minh, Đã xử lý,
/// Không phải sai lệch.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ReviewStatus {
    Open,
    Reviewed,
    Resolved,
    Ignored,
}

impl ReviewStatus {
    #[must_use]
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Open => "OPEN",
            Self::Reviewed => "REVIEWED",
            Self::Resolved => "RESOLVED",
            Self::Ignored => "IGNORED",
        }
    }

    /// Parses the stored value.
    #[must_use]
    pub fn parse(value: &str) -> Option<Self> {
        match value {
            "OPEN" => Some(Self::Open),
            "REVIEWED" => Some(Self::Reviewed),
            "RESOLVED" => Some(Self::Resolved),
            "IGNORED" => Some(Self::Ignored),
            _ => None,
        }
    }

    /// Closing a finding needs a written reason (FR-REVIEW-003).
    #[must_use]
    pub fn needs_note(self) -> bool {
        matches!(self, Self::Resolved | Self::Ignored)
    }
}

/// A finding as stored: its id and current review status.
#[derive(Debug, Clone, PartialEq)]
pub struct StoredFinding {
    pub id: String,
    pub status: ReviewStatus,
    pub finding: Finding,
}

impl Deref for StoredFinding {
    type Target = Finding;

    fn deref(&self) -> &Finding {
        &self.finding
    }
}

/// Which sources are imported for one business day.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct BusinessDay {
    pub date: String,
    pub invoice_file: Option<String>,
    pub daily_file: Option<String>,
}

#[derive(Debug)]
pub enum AuditError {
    /// No completed invoice-detail import covers the day.
    MissingInvoiceDetail {
        date: String,
    },
    /// The active comparison pairs cannot be loaded (WF-003).
    Profile(ProfileStoreError),
    /// The audit workflow stored nothing; `code` is the first node error.
    Workflow {
        code: String,
    },
    /// No logged workflow run has this id (WF-021).
    WorkflowRunNotFound,
    Sqlite(rusqlite::Error),
}

impl AuditError {
    /// Stable machine-readable code (UI/support contract).
    #[must_use]
    pub fn code(&self) -> &'static str {
        match self {
            Self::MissingInvoiceDetail { .. } => "AUDIT_INVOICE_DETAIL_MISSING",
            Self::Profile(error) => error.code(),
            Self::Workflow { .. } => "WORKFLOW_FAILED",
            Self::WorkflowRunNotFound => "WORKFLOW_RUN_NOT_FOUND",
            Self::Sqlite(_) => "DATABASE_ERROR",
        }
    }
}

impl fmt::Display for AuditError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::MissingInvoiceDetail { date } => {
                write!(f, "no invoice detail imported for {date}")
            }
            Self::Profile(error) => write!(f, "{error}"),
            Self::Workflow { code } => write!(f, "audit workflow stored nothing ({code})"),
            Self::WorkflowRunNotFound => write!(f, "workflow run not found"),
            Self::Sqlite(error) => write!(f, "database error: {error}"),
        }
    }
}

impl std::error::Error for AuditError {}

impl From<ProfileStoreError> for AuditError {
    fn from(error: ProfileStoreError) -> Self {
        Self::Profile(error)
    }
}

impl From<rusqlite::Error> for AuditError {
    fn from(error: rusqlite::Error) -> Self {
        Self::Sqlite(error)
    }
}

pub(crate) struct Batch {
    pub(crate) id: String,
    pub(crate) file_name: String,
}

/// The latest completed batch of `file_type` whose period covers `date`.
pub(crate) fn latest_batch(
    conn: &Connection,
    file_type: &str,
    date: &str,
) -> rusqlite::Result<Option<Batch>> {
    conn.query_row(
        "SELECT batch.id, file.file_name
         FROM import_batch batch
         JOIN source_file file ON file.import_batch_id = batch.id
         WHERE file.file_type = ?1 AND batch.status = 'COMPLETED'
           AND batch.period_from <= ?2 AND batch.period_to >= ?2
         ORDER BY batch.created_at DESC
         LIMIT 1",
        params![file_type, date],
        |row| {
            Ok(Batch {
                id: row.get(0)?,
                file_name: row.get(1)?,
            })
        },
    )
    .optional()
}

/// Business days that have at least one completed import, newest first, with
/// the file used for each source.
///
/// # Errors
///
/// Returns a database error when the ledger cannot be read.
pub fn business_days(conn: &Connection) -> rusqlite::Result<Vec<BusinessDay>> {
    let mut statement = conn.prepare(
        "SELECT DISTINCT batch.period_from
         FROM import_batch batch
         WHERE batch.status = 'COMPLETED' AND batch.period_from IS NOT NULL
         ORDER BY batch.period_from DESC",
    )?;
    let dates: Vec<String> = statement
        .query_map([], |row| row.get(0))?
        .collect::<rusqlite::Result<_>>()?;

    dates
        .into_iter()
        .map(|date| {
            Ok(BusinessDay {
                invoice_file: latest_batch(conn, "INVOICE_DETAIL", &date)?.map(|b| b.file_name),
                daily_file: latest_batch(conn, "DAILY_SUMMARY", &date)?.map(|b| b.file_name),
                date,
            })
        })
        .collect()
}

/// Runs every CR-001 rule for `date` and stores the run with its findings.
///
/// Uses the latest completed invoice-detail and end-of-day imports covering
/// the day. Without an end-of-day report only the discount rules run and a
/// `SOURCE_MISSING` information finding says so.
///
/// # Errors
///
/// [`AuditError::MissingInvoiceDetail`] when no invoice detail is imported
/// for the day; a database error when the ledger cannot be read or written.
pub fn run_audit(conn: &mut Connection, date: &str) -> Result<AuditRun, AuditError> {
    let started_at = now_vietnam_iso();
    let invoice_batch = latest_batch(conn, "INVOICE_DETAIL", date)?.ok_or_else(|| {
        AuditError::MissingInvoiceDetail {
            date: date.to_string(),
        }
    })?;
    let daily_batch = latest_batch(conn, "DAILY_SUMMARY", date)?;

    let keywords = active_keywords(conn)?;
    let (reconcile_profile_version, pairs) = active_reconcile(conn)?;
    let invoices = load_invoices(conn, &invoice_batch.id)?;
    let mut findings = check_discounts(&invoices, &keywords);
    match &daily_batch {
        Some(batch) => {
            let daily = load_daily(conn, &batch.id)?;
            findings.extend(reconcile_with(&daily, &invoices, &pairs));
            findings.extend(check_returns(&daily, &pairs.return_pairing));
        }
        None => findings.push(source_missing(date)),
    }

    let run = AuditRun {
        id: Uuid::new_v4().to_string(),
        business_date: date.to_string(),
        invoice_batch_id: Some(invoice_batch.id),
        invoice_file: Some(invoice_batch.file_name),
        daily_batch_id: daily_batch.as_ref().map(|batch| batch.id.clone()),
        daily_file: daily_batch.map(|batch| batch.file_name),
        started_at,
        keyword_set_version: Some(keywords.version),
        reconcile_profile_version: Some(reconcile_profile_version),
        findings: findings
            .into_iter()
            .map(|finding| StoredFinding {
                id: Uuid::new_v4().to_string(),
                status: ReviewStatus::Open,
                finding,
            })
            .collect(),
    };
    store(conn, &run, &[], &[])?;

    let errors = run
        .findings
        .iter()
        .filter(|f| f.severity == Severity::Error)
        .count();
    log_run(&run, errors);
    Ok(run)
}

/// INFO finding of a day audited without its end-of-day report: only the
/// discount rules ran.
#[must_use]
pub fn source_missing(date: &str) -> Finding {
    Finding {
        rule_code: "SOURCE_MISSING".to_string(),
        severity: Severity::Info,
        title: "Chưa nhập báo cáo cuối ngày".to_string(),
        message: format!(
            "Chưa có báo cáo cuối ngày cho ngày {date}; chỉ kiểm tra giảm giá (DG01, DG06), \
             chưa đối chiếu BC01–BC05."
        ),
        invoice_code: None,
        daily_rows: Vec::new(),
        detail_rows: Vec::new(),
        product_name: None,
        expected: None,
        actual: None,
        difference: None,
        evidence: json!({ "policy_version": POLICY_VERSION }),
    }
}

/// Codes and counts only: findings can contain product and customer text,
/// which must not reach ordinary logs (AGENTS.md §6.3).
pub(crate) fn log_run(run: &AuditRun, errors: usize) {
    let mut rules: Vec<&str> = run.findings.iter().map(|f| f.rule_code.as_str()).collect();
    rules.sort_unstable();
    rules.dedup();
    log::info!(
        "audit completed: date={} run={} findings={} errors={errors} rules={}",
        run.business_date,
        run.id,
        run.findings.len(),
        rules.join(",")
    );
}

pub(crate) fn load_invoices(
    conn: &Connection,
    batch_id: &str,
) -> rusqlite::Result<Vec<InvoiceInput>> {
    let mut lines: BTreeMap<String, Vec<LineInput>> = BTreeMap::new();
    let mut statement = conn.prepare(
        "SELECT line.invoice_id, line.source_row, line.product_name, line.unit_discount,
                line.discount_percent
         FROM invoice_line line
         JOIN invoice ON invoice.id = line.invoice_id
         WHERE invoice.import_batch_id = ?1
         ORDER BY line.source_row",
    )?;
    let rows = statement.query_map([batch_id], |row| {
        Ok((
            row.get::<_, String>(0)?,
            LineInput {
                source_row: row.get::<_, Option<i64>>(1)?.unwrap_or_default(),
                product_name: row.get(2)?,
                unit_discount: row.get(3)?,
                discount_percent: row.get(4)?,
            },
        ))
    })?;
    for row in rows {
        let (invoice_id, line) = row?;
        lines.entry(invoice_id).or_default().push(line);
    }

    let mut statement = conn.prepare(
        "SELECT id, invoice_code, source_row, status, gross_amount, discount_amount,
                other_income_amount, payable_amount, paid_amount, debt_amount
         FROM invoice
         WHERE import_batch_id = ?1
         ORDER BY source_row",
    )?;
    let invoices = statement.query_map([batch_id], |row| {
        let id: String = row.get(0)?;
        Ok(InvoiceInput {
            lines: lines.remove(&id).unwrap_or_default(),
            code: row.get(1)?,
            source_row: row.get::<_, Option<i64>>(2)?.unwrap_or_default(),
            status: row.get(3)?,
            gross: row.get(4)?,
            discount: row.get(5)?,
            other_income: row.get(6)?,
            payable: row.get(7)?,
            paid: row.get(8)?,
            debt: row.get(9)?,
        })
    })?;
    invoices.collect()
}

pub(crate) fn load_daily(
    conn: &Connection,
    batch_id: &str,
) -> rusqlite::Result<Vec<DailyDocument>> {
    let mut statement = conn.prepare(
        "SELECT document_code, record_type, source_row, gross_amount, discount_amount,
                net_revenue_amount, other_income_amount, paid_amount, vat_amount,
                rounding_amount, return_fee_amount, debt_amount,
                customer_name, staff_name, document_time
         FROM daily_summary
         WHERE import_batch_id = ?1 AND document_code IS NOT NULL
           AND record_type IN ('INVOICE', 'RETURN')
         ORDER BY source_row",
    )?;
    let rows = statement.query_map([batch_id], |row| {
        Ok((
            row.get::<_, String>(0)?,
            row.get::<_, String>(1)?,
            DailyRow {
                source_row: row.get::<_, Option<i64>>(2)?.unwrap_or_default(),
                gross: row.get(3)?,
                discount: row.get(4)?,
                net_revenue: row.get(5)?,
                other_income: row.get(6)?,
                paid: row.get(7)?,
                vat: row.get(8)?,
                rounding: row.get(9)?,
                return_fee: row.get(10)?,
                debt: row.get(11)?,
            },
            (
                row.get::<_, Option<String>>(12)?,
                row.get::<_, Option<String>>(13)?,
                row.get::<_, Option<String>>(14)?,
            ),
        ))
    })?;

    let mut documents: Vec<DailyDocument> = Vec::new();
    let mut index: BTreeMap<String, usize> = BTreeMap::new();
    for row in rows {
        let (code, record_type, daily_row, (customer, staff, time)) = row?;
        // Subtotal rows such as "Hóa đơn: 301" share the record type.
        if !is_document_detail(&code) {
            continue;
        }
        let position = *index.entry(code.clone()).or_insert_with(|| {
            documents.push(DailyDocument {
                code: code.clone(),
                kind: if record_type == "RETURN" {
                    DocumentKind::Return
                } else {
                    DocumentKind::Invoice
                },
                customer: None,
                staff: None,
                time: None,
                rows: Vec::new(),
            });
            documents.len() - 1
        });
        let document = &mut documents[position];
        // A document paid by several methods repeats its row; the first row
        // that carries a value wins.
        document.customer = document.customer.take().or(customer);
        document.staff = document.staff.take().or(staff);
        document.time = document.time.take().or(time);
        document.rows.push(daily_row);
    }
    Ok(documents)
}

/// Stores a run, its findings, the per-record outcomes of user-defined
/// steps (`record_outcome`, `criterion_result`) and their reconciliation
/// tables (`reconcile_result`, WF-093) in one transaction.
pub(crate) fn store(
    conn: &mut Connection,
    run: &AuditRun,
    outcomes: &[RecordOutcome],
    tables: &[&UserReconciled],
) -> rusqlite::Result<()> {
    let tx = conn.transaction()?;
    tx.execute(
        "INSERT INTO audit_run (
             id, import_batch_id, status, started_at, completed_at,
             business_date, daily_batch_id, rule_policy_version, keyword_set_version,
             reconcile_profile_version
         ) VALUES (?1, ?2, 'COMPLETED', ?3, ?4, ?5, ?6, ?7, ?8, ?9)",
        params![
            run.id,
            run.invoice_batch_id,
            run.started_at,
            now_vietnam_iso(),
            run.business_date,
            run.daily_batch_id,
            POLICY_VERSION,
            run.keyword_set_version,
            run.reconcile_profile_version
        ],
    )?;

    let created_at = now_vietnam_iso();
    for finding in &run.findings {
        let currency = |amount: Option<i64>| amount.map(|_| "VND");
        tx.execute(
            "INSERT INTO audit_finding (
                 id, audit_run_id, rule_code, severity, status, title, message,
                 expected_amount, expected_amount_currency,
                 actual_amount, actual_amount_currency,
                 difference, difference_currency,
                 evidence_json, created_at
             ) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11, ?12, ?13, ?14, ?15)",
            params![
                finding.id,
                run.id,
                finding.rule_code,
                finding.severity.as_str(),
                finding.status.as_str(),
                finding.title,
                finding.message,
                finding.expected,
                currency(finding.expected),
                finding.actual,
                currency(finding.actual),
                finding.difference,
                currency(finding.difference),
                evidence(finding).to_string(),
                created_at,
            ],
        )?;
    }
    store_outcomes(&tx, run, outcomes)?;
    for table in tables {
        let file = |file: &FileRef, name: &str| {
            json!({
                "file_name": file.file_name,
                "sha256": file.sha256,
                "sheet": file.sheet,
                "schema": file.schema,
                "name": name,
            })
            .to_string()
        };
        tx.execute(
            "INSERT INTO reconcile_result (audit_run_id, node_id, def_key, def_version, def_sha256,
                                           left_file, right_file, table_json)
             VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8)",
            params![
                run.id,
                table.node,
                table.set.key,
                table.set.version,
                table.set.sha256,
                file(&table.left, &table.left_name),
                file(&table.right, &table.right_name),
                json!(table.table).to_string(),
            ],
        )?;
    }
    tx.commit()
}

/// A reconciliation table stored with a run (WF-093), as JSON: the same shape
/// a preview returns, so a stored run is shown without reading the files.
#[derive(Debug, Clone, PartialEq)]
pub struct StoredReconcile {
    pub node_id: String,
    pub def_key: String,
    pub def_version: i64,
    /// File name, SHA-256, sheet, schema and schema name of each side.
    pub left: Value,
    pub right: Value,
    pub table: Value,
}

/// The reconciliation tables of a run, in step order of storing; empty for a
/// run stored before WF-093 or without a "Đối soát" step.
///
/// # Errors
///
/// A database error, or stored JSON that no longer parses.
pub fn load_reconcile_results(
    conn: &Connection,
    run_id: &str,
) -> rusqlite::Result<Vec<StoredReconcile>> {
    let mut statement = conn.prepare(
        "SELECT node_id, def_key, def_version, left_file, right_file, table_json
         FROM reconcile_result WHERE audit_run_id = ?1 ORDER BY rowid",
    )?;
    let parse = |index: usize, text: String| {
        serde_json::from_str::<Value>(&text).map_err(|error| {
            rusqlite::Error::FromSqlConversionFailure(
                index,
                rusqlite::types::Type::Text,
                error.into(),
            )
        })
    };
    statement
        .query_map([run_id], |row| {
            Ok(StoredReconcile {
                node_id: row.get(0)?,
                def_key: row.get(1)?,
                def_version: row.get(2)?,
                left: parse(3, row.get(3)?)?,
                right: parse(4, row.get(4)?)?,
                table: parse(5, row.get(5)?)?,
            })
        })?
        .collect()
}

/// `record_outcome` and `criterion_result` rows of a run (WF-078). A user
/// check's finding has the same node and record as its outcome.
fn store_outcomes(
    tx: &rusqlite::Transaction<'_>,
    run: &AuditRun,
    outcomes: &[RecordOutcome],
) -> rusqlite::Result<()> {
    let finding_ids: BTreeMap<(String, String), &str> = run
        .findings
        .iter()
        .filter_map(|finding| {
            let node = finding.evidence.get("node")?.as_str()?;
            let record = finding.evidence.get("record_ref")?;
            Some(((node.to_string(), record.to_string()), finding.id.as_str()))
        })
        .collect();
    for outcome in outcomes {
        let record = outcome.record_ref.to_string();
        let finding_id = outcome
            .has_finding
            .then(|| finding_ids.get(&(outcome.node.clone(), record.clone())))
            .flatten();
        let outcome_text = serde_json::to_value(outcome.outcome)
            .ok()
            .and_then(|value| value.as_str().map(str::to_string))
            .unwrap_or_default();
        tx.execute(
            "INSERT INTO record_outcome (audit_run_id, node_id, def_kind, def_key, def_version,
                                         record_ref, outcome, severity, finding_id)
             VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9)",
            params![
                run.id,
                outcome.node,
                outcome.kind.as_str(),
                outcome.definition.key,
                outcome.definition.version,
                record,
                outcome_text,
                outcome.severity.map(Severity::as_str),
                finding_id,
            ],
        )?;
        for (criterion, truth) in &outcome.criteria {
            tx.execute(
                "INSERT INTO criterion_result (audit_run_id, node_id, def_key, def_version,
                                               record_ref, criterion_id, outcome)
                 VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7)",
                params![
                    run.id,
                    outcome.node,
                    outcome.definition.key,
                    outcome.definition.version,
                    record,
                    criterion,
                    json!(truth).as_str(),
                ],
            )?;
        }
    }
    Ok(())
}

/// The finding's own evidence plus its location, so a stored finding can be
/// traced back to its rows without the in-memory struct.
fn evidence(finding: &Finding) -> Value {
    let mut value = finding.evidence.clone();
    if let Value::Object(map) = &mut value {
        map.insert("invoice_code".into(), json!(finding.invoice_code));
        map.insert("daily_rows".into(), json!(finding.daily_rows));
        map.insert("detail_rows".into(), json!(finding.detail_rows));
        map.insert("product_name".into(), json!(finding.product_name));
    }
    value
}

// ---------------------------------------------------------------------------
// Comparison pairs (WF-003)
// ---------------------------------------------------------------------------

/// Active comparison pairs and their `mapping_profile` version.
///
/// # Errors
///
/// [`ProfileStoreError::Corrupt`] when the stored pairs no longer validate.
pub fn active_reconcile(conn: &Connection) -> Result<(i64, ReconcileProfile), ProfileStoreError> {
    let (version, profile): (i64, ReconcileProfile) =
        profile_store::active_typed(conn, ProfileKind::Reconcile)?;
    if profile.validate().is_err() {
        return Err(ProfileStoreError::Corrupt {
            kind: ProfileKind::Reconcile,
            version,
        });
    }
    Ok((version, profile))
}

/// Validates and saves comparison pairs as a new version.
///
/// # Errors
///
/// [`ProfileStoreError::Invalid`], [`ProfileStoreError::Unchanged`] or a
/// database error.
pub fn save_reconcile(
    conn: &Connection,
    profile: &ReconcileProfile,
    note: Option<&str>,
) -> Result<StoredProfile, ProfileStoreError> {
    profile.validate().map_err(ProfileStoreError::Invalid)?;
    profile_store::append(conn, ProfileKind::Reconcile, profile, note)
}

// ---------------------------------------------------------------------------
// SALE keywords (AC-DG-001, spec §10.2)
// ---------------------------------------------------------------------------

/// One stored version of the SALE keyword list.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct KeywordVersion {
    pub version: i64,
    pub keywords: Vec<String>,
    pub note: Option<String>,
    pub created_at: String,
}

fn keyword_version(row: &rusqlite::Row<'_>) -> rusqlite::Result<KeywordVersion> {
    let json: String = row.get(1)?;
    let keywords: Vec<String> = serde_json::from_str(&json).map_err(|error| {
        rusqlite::Error::FromSqlConversionFailure(1, rusqlite::types::Type::Text, Box::new(error))
    })?;
    Ok(KeywordVersion {
        version: row.get(0)?,
        keywords,
        note: row.get(2)?,
        created_at: row.get(3)?,
    })
}

/// The newest keyword version, used by every new audit run.
///
/// # Errors
///
/// Returns a database error when the keyword table cannot be read.
pub fn active_keywords(conn: &Connection) -> rusqlite::Result<SaleKeywords> {
    let latest = conn.query_row(
        "SELECT version, keywords_json, note, created_at FROM sale_keyword_set
         ORDER BY version DESC LIMIT 1",
        [],
        keyword_version,
    )?;
    Ok(SaleKeywords {
        version: latest.version,
        keywords: latest.keywords,
    })
}

/// Every keyword version, newest first.
///
/// # Errors
///
/// Returns a database error when the keyword table cannot be read.
pub fn keyword_history(conn: &Connection) -> rusqlite::Result<Vec<KeywordVersion>> {
    let mut statement = conn.prepare(
        "SELECT version, keywords_json, note, created_at FROM sale_keyword_set
         ORDER BY version DESC",
    )?;
    statement.query_map([], keyword_version)?.collect()
}

/// Why keywords could not be saved.
#[derive(Debug)]
pub enum KeywordSaveError {
    Invalid(KeywordError),
    Unchanged,
    Sqlite(rusqlite::Error),
}

impl KeywordSaveError {
    #[must_use]
    pub fn code(&self) -> &'static str {
        match self {
            Self::Invalid(error) => error.code(),
            Self::Unchanged => "KEYWORDS_UNCHANGED",
            Self::Sqlite(_) => "DATABASE_ERROR",
        }
    }
}

impl From<rusqlite::Error> for KeywordSaveError {
    fn from(error: rusqlite::Error) -> Self {
        Self::Sqlite(error)
    }
}

/// Validates `keywords` and stores them as a new version. Earlier versions
/// are kept, so restoring one is saving its list again; past runs keep the
/// version they used.
///
/// # Errors
///
/// [`KeywordSaveError::Invalid`] for a list that fails validation,
/// [`KeywordSaveError::Unchanged`] when it equals the active version, and a
/// database error when it cannot be stored.
pub fn save_keywords(
    conn: &Connection,
    keywords: &[String],
    note: Option<&str>,
) -> Result<KeywordVersion, KeywordSaveError> {
    let keywords = validate_keywords(keywords).map_err(KeywordSaveError::Invalid)?;
    let active = active_keywords(conn)?;
    if active.keywords == keywords {
        return Err(KeywordSaveError::Unchanged);
    }

    let version = active.version + 1;
    let note = note.map(str::trim).filter(|note| !note.is_empty());
    let created_at = now_vietnam_iso();
    conn.execute(
        "INSERT INTO sale_keyword_set (version, keywords_json, note, created_at)
         VALUES (?1, ?2, ?3, ?4)",
        params![version, json!(keywords).to_string(), note, created_at],
    )?;
    log::info!(
        "sale keywords saved: version={version} count={}",
        keywords.len()
    );
    Ok(KeywordVersion {
        version,
        keywords,
        note: note.map(str::to_string),
        created_at,
    })
}

// ---------------------------------------------------------------------------
// Run history (APP-014)
// ---------------------------------------------------------------------------

/// One stored audit run, without its findings.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RunSummary {
    pub id: String,
    pub business_date: Option<String>,
    pub started_at: String,
    pub invoice_file: Option<String>,
    pub daily_file: Option<String>,
    pub policy_version: Option<String>,
    pub keyword_set_version: Option<i64>,
    pub error_count: i64,
    pub info_count: i64,
    /// Errors and warnings still `OPEN`; information findings need no action.
    pub open_count: i64,
}

const RUN_SUMMARY_SQL: &str = "
    SELECT run.id, run.business_date, run.started_at, invoice_file.file_name,
           daily_file.file_name, run.rule_policy_version, run.keyword_set_version,
           (SELECT COUNT(*) FROM audit_finding f WHERE f.audit_run_id = run.id AND f.severity = 'ERROR'),
           (SELECT COUNT(*) FROM audit_finding f WHERE f.audit_run_id = run.id AND f.severity = 'INFO'),
           (SELECT COUNT(*) FROM audit_finding f WHERE f.audit_run_id = run.id AND f.status = 'OPEN' AND f.severity <> 'INFO')
    FROM audit_run run
    LEFT JOIN source_file invoice_file ON invoice_file.import_batch_id = run.import_batch_id
    LEFT JOIN source_file daily_file ON daily_file.import_batch_id = run.daily_batch_id";

fn run_summary(row: &rusqlite::Row<'_>) -> rusqlite::Result<RunSummary> {
    Ok(RunSummary {
        id: row.get(0)?,
        business_date: row.get(1)?,
        started_at: row.get(2)?,
        invoice_file: row.get(3)?,
        daily_file: row.get(4)?,
        policy_version: row.get(5)?,
        keyword_set_version: row.get(6)?,
        error_count: row.get(7)?,
        info_count: row.get(8)?,
        open_count: row.get(9)?,
    })
}

/// Completed runs for one business day, newest first.
///
/// # Errors
///
/// Returns a database error when the ledger cannot be read.
pub fn list_runs(conn: &Connection, date: &str) -> rusqlite::Result<Vec<RunSummary>> {
    let mut statement = conn.prepare(&format!(
        "{RUN_SUMMARY_SQL}
         WHERE run.business_date = ?1 AND run.status = 'COMPLETED'
         ORDER BY run.started_at DESC, run.rowid DESC"
    ))?;
    statement.query_map([date], run_summary)?.collect()
}

fn summary_by_id(conn: &Connection, run_id: &str) -> rusqlite::Result<Option<RunSummary>> {
    conn.query_row(
        &format!("{RUN_SUMMARY_SQL} WHERE run.id = ?1"),
        [run_id],
        run_summary,
    )
    .optional()
}

/// Why a stored run, finding or review action is not available.
#[derive(Debug)]
pub enum ReviewError {
    RunNotFound,
    FindingNotFound,
    NoteRequired,
    StatusUnchanged,
    Sqlite(rusqlite::Error),
}

impl ReviewError {
    /// Stable machine-readable code.
    #[must_use]
    pub fn code(&self) -> &'static str {
        match self {
            Self::RunNotFound => "AUDIT_RUN_NOT_FOUND",
            Self::FindingNotFound => "FINDING_NOT_FOUND",
            Self::NoteRequired => "REVIEW_NOTE_REQUIRED",
            Self::StatusUnchanged => "REVIEW_STATUS_UNCHANGED",
            Self::Sqlite(_) => "DATABASE_ERROR",
        }
    }
}

impl fmt::Display for ReviewError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::RunNotFound => write!(f, "audit run not found"),
            Self::FindingNotFound => write!(f, "finding not found"),
            Self::NoteRequired => write!(f, "a note is required to close a finding"),
            Self::StatusUnchanged => write!(f, "the finding already has this status"),
            Self::Sqlite(error) => write!(f, "database error: {error}"),
        }
    }
}

impl std::error::Error for ReviewError {}

impl From<rusqlite::Error> for ReviewError {
    fn from(error: rusqlite::Error) -> Self {
        Self::Sqlite(error)
    }
}

const FINDING_SQL: &str = "
    SELECT id, audit_run_id, rule_code, severity, status, title, message,
           expected_amount, actual_amount, difference, evidence_json
    FROM audit_finding";

fn rows_of(value: &Value) -> Vec<i64> {
    value
        .as_array()
        .map(|rows| rows.iter().filter_map(Value::as_i64).collect())
        .unwrap_or_default()
}

/// Rebuilds a stored finding; the location kept in `evidence_json` goes
/// back to its own fields.
fn stored_finding(row: &rusqlite::Row<'_>) -> rusqlite::Result<(String, StoredFinding)> {
    let text = |index: usize, value: &str| {
        rusqlite::Error::FromSqlConversionFailure(
            index,
            rusqlite::types::Type::Text,
            format!("unexpected value {value:?}").into(),
        )
    };
    let severity: String = row.get(3)?;
    let severity = match severity.as_str() {
        "ERROR" => Severity::Error,
        "WARNING" => Severity::Warning,
        "INFO" => Severity::Info,
        other => return Err(text(3, other)),
    };
    let status: String = row.get(4)?;
    let status = ReviewStatus::parse(&status).ok_or_else(|| text(4, &status))?;
    let evidence: Option<String> = row.get(10)?;
    let mut evidence: Value = evidence
        .as_deref()
        .map(serde_json::from_str)
        .transpose()
        .map_err(|error| {
            rusqlite::Error::FromSqlConversionFailure(
                10,
                rusqlite::types::Type::Text,
                Box::new(error),
            )
        })?
        .unwrap_or_else(|| json!({}));

    let mut take = |key: &str| {
        evidence
            .as_object_mut()
            .and_then(|map| map.remove(key))
            .unwrap_or(Value::Null)
    };
    let invoice_code = take("invoice_code").as_str().map(str::to_string);
    let daily_rows = rows_of(&take("daily_rows"));
    let detail_rows = rows_of(&take("detail_rows"));
    let product_name = take("product_name").as_str().map(str::to_string);

    Ok((
        row.get(1)?,
        StoredFinding {
            id: row.get(0)?,
            status,
            finding: Finding {
                rule_code: row.get(2)?,
                severity,
                title: row.get(5)?,
                message: row.get(6)?,
                invoice_code,
                daily_rows,
                detail_rows,
                product_name,
                expected: row.get(7)?,
                actual: row.get(8)?,
                difference: row.get(9)?,
                evidence,
            },
        },
    ))
}

/// `import_batch_id, business_date, started_at, daily_batch_id, keyword_set_version,
/// reconcile_profile_version`.
type RunRow = (
    Option<String>,
    Option<String>,
    String,
    Option<String>,
    Option<i64>,
    Option<i64>,
);

/// Re-opens a stored run with its findings and their current review status,
/// without running the rules again.
///
/// # Errors
///
/// [`ReviewError::RunNotFound`] for an unknown id; a database error when the
/// ledger cannot be read.
pub fn load_run(conn: &Connection, run_id: &str) -> Result<AuditRun, ReviewError> {
    let row: Option<RunRow> = conn
        .query_row(
            "SELECT run.import_batch_id, run.business_date, run.started_at, run.daily_batch_id,
                    run.keyword_set_version, run.reconcile_profile_version
             FROM audit_run run WHERE run.id = ?1",
            [run_id],
            |row| {
                Ok((
                    row.get(0)?,
                    row.get(1)?,
                    row.get(2)?,
                    row.get(3)?,
                    row.get(4)?,
                    row.get(5)?,
                ))
            },
        )
        .optional()?;
    let Some((
        invoice_batch_id,
        business_date,
        started_at,
        daily_batch_id,
        keyword_set_version,
        reconcile_profile_version,
    )) = row
    else {
        return Err(ReviewError::RunNotFound);
    };
    let summary = summary_by_id(conn, run_id)?.ok_or(ReviewError::RunNotFound)?;
    let built_in = invoice_batch_id.is_some();

    let mut statement = conn.prepare(&format!(
        "{FINDING_SQL} WHERE audit_run_id = ?1 ORDER BY rowid"
    ))?;
    let findings = statement
        .query_map([run_id], stored_finding)?
        .map(|row| row.map(|(_, finding)| finding))
        .collect::<rusqlite::Result<Vec<_>>>()?;

    Ok(AuditRun {
        id: run_id.to_string(),
        business_date: business_date.unwrap_or_default(),
        invoice_batch_id,
        invoice_file: summary.invoice_file,
        daily_batch_id,
        daily_file: summary.daily_file,
        started_at,
        // Built-in runs stored before migrations 0003 / 0004 used the
        // built-in CR-001 keyword and BC02–BC05; a run of Excel file steps
        // only (no invoice batch) used neither.
        keyword_set_version: keyword_set_version.or(built_in.then_some(1)),
        reconcile_profile_version: reconcile_profile_version.or(built_in.then_some(1)),
        findings,
    })
}

// ---------------------------------------------------------------------------
// Review (APP-011, APP-012)
// ---------------------------------------------------------------------------

/// One recorded status change.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ReviewEvent {
    pub from_status: ReviewStatus,
    pub to_status: ReviewStatus,
    pub note: Option<String>,
    pub created_at: String,
}

fn find(conn: &Connection, finding_id: &str) -> Result<(String, StoredFinding), ReviewError> {
    conn.query_row(
        &format!("{FINDING_SQL} WHERE id = ?1"),
        [finding_id],
        stored_finding,
    )
    .optional()?
    .ok_or(ReviewError::FindingNotFound)
}

/// Changes the review status of a finding and records the change.
///
/// The finding's rule result is never changed; only `status` moves, and the
/// append-only `audit_finding_event` keeps who-did-what history
/// (AGENTS.md §3). `RESOLVED` and `IGNORED` need a note.
///
/// # Errors
///
/// [`ReviewError::FindingNotFound`], [`ReviewError::NoteRequired`],
/// [`ReviewError::StatusUnchanged`], or a database error.
pub fn set_finding_status(
    conn: &mut Connection,
    finding_id: &str,
    to: ReviewStatus,
    note: Option<&str>,
) -> Result<StoredFinding, ReviewError> {
    let (_, mut stored) = find(conn, finding_id)?;
    let note = note.map(str::trim).filter(|note| !note.is_empty());
    if stored.status == to {
        return Err(ReviewError::StatusUnchanged);
    }
    if to.needs_note() && note.is_none() {
        return Err(ReviewError::NoteRequired);
    }

    let tx = conn.transaction()?;
    tx.execute(
        "INSERT INTO audit_finding_event (id, audit_finding_id, from_status, to_status, note, created_at)
         VALUES (?1, ?2, ?3, ?4, ?5, ?6)",
        params![
            Uuid::new_v4().to_string(),
            finding_id,
            stored.status.as_str(),
            to.as_str(),
            note,
            now_vietnam_iso()
        ],
    )?;
    tx.execute(
        "UPDATE audit_finding SET status = ?1 WHERE id = ?2",
        params![to.as_str(), finding_id],
    )?;
    tx.commit()?;

    log::info!(
        "finding reviewed: finding={finding_id} from={} to={}",
        stored.status.as_str(),
        to.as_str()
    );
    stored.status = to;
    Ok(stored)
}

// ---------------------------------------------------------------------------
// Finding detail (APP-010)
// ---------------------------------------------------------------------------

/// One product line of the bill behind a finding.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct BillLine {
    pub source_row: i64,
    pub product_code: Option<String>,
    pub product_name: String,
    pub quantity: String,
    pub unit_price: Option<i64>,
    pub discount_percent: Option<String>,
    pub unit_discount: Option<i64>,
    pub net_unit_price: Option<i64>,
    pub line_total: Option<i64>,
}

/// The invoice-detail bill behind a finding, as imported.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Bill {
    pub code: String,
    pub source_row: i64,
    pub status: Option<String>,
    pub gross: Option<i64>,
    pub discount: Option<i64>,
    pub other_income: Option<i64>,
    pub payable: Option<i64>,
    pub paid: Option<i64>,
    pub lines: Vec<BillLine>,
}

/// One row of the end-of-day report behind a finding.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ReportRowDetail {
    pub source_row: i64,
    pub gross: Option<i64>,
    pub discount: Option<i64>,
    pub net_revenue: Option<i64>,
    pub other_income: Option<i64>,
    pub paid: Option<i64>,
    pub debt: Option<i64>,
}

/// Everything shown when a finding is opened.
#[derive(Debug, Clone, PartialEq)]
pub struct FindingDetail {
    pub finding: StoredFinding,
    pub run: RunSummary,
    pub events: Vec<ReviewEvent>,
    /// The bill with this invoice code in the run's invoice-detail import.
    pub bill: Option<Bill>,
    /// Rows with this code in the run's end-of-day report import.
    pub daily_rows: Vec<ReportRowDetail>,
}

/// Loads a finding with its run, review history and source records.
///
/// # Errors
///
/// [`ReviewError::FindingNotFound`] for an unknown id; a database error when
/// the ledger cannot be read.
pub fn finding_detail(conn: &Connection, finding_id: &str) -> Result<FindingDetail, ReviewError> {
    let (run_id, finding) = find(conn, finding_id)?;
    let run = summary_by_id(conn, &run_id)?.ok_or(ReviewError::RunNotFound)?;
    let (invoice_batch, daily_batch): (Option<String>, Option<String>) = conn.query_row(
        "SELECT import_batch_id, daily_batch_id FROM audit_run WHERE id = ?1",
        [&run_id],
        |row| Ok((row.get(0)?, row.get(1)?)),
    )?;

    let mut statement = conn.prepare(
        "SELECT from_status, to_status, note, created_at FROM audit_finding_event
         WHERE audit_finding_id = ?1 ORDER BY created_at, rowid",
    )?;
    let events = statement
        .query_map([finding_id], |row| {
            let parse = |index: usize| -> rusqlite::Result<ReviewStatus> {
                let value: String = row.get(index)?;
                ReviewStatus::parse(&value).ok_or_else(|| {
                    rusqlite::Error::FromSqlConversionFailure(
                        index,
                        rusqlite::types::Type::Text,
                        format!("unexpected status {value:?}").into(),
                    )
                })
            };
            Ok(ReviewEvent {
                from_status: parse(0)?,
                to_status: parse(1)?,
                note: row.get(2)?,
                created_at: row.get(3)?,
            })
        })?
        .collect::<rusqlite::Result<Vec<_>>>()?;

    let (bill, daily_rows) = match (finding.invoice_code.as_deref(), invoice_batch.as_deref()) {
        (Some(code), Some(invoice_batch)) => (
            load_bill(conn, invoice_batch, code)?,
            match daily_batch.as_deref() {
                Some(batch) => load_report_rows(conn, batch, code)?,
                None => Vec::new(),
            },
        ),
        _ => (None, Vec::new()),
    };

    Ok(FindingDetail {
        finding,
        run,
        events,
        bill,
        daily_rows,
    })
}

fn load_bill(conn: &Connection, batch_id: &str, code: &str) -> rusqlite::Result<Option<Bill>> {
    let header = conn
        .query_row(
            "SELECT id, source_row, status, gross_amount, discount_amount, other_income_amount,
                    payable_amount, paid_amount
             FROM invoice WHERE import_batch_id = ?1 AND invoice_code = ?2
             ORDER BY source_row LIMIT 1",
            params![batch_id, code],
            |row| {
                Ok((
                    row.get::<_, String>(0)?,
                    Bill {
                        code: code.to_string(),
                        source_row: row.get::<_, Option<i64>>(1)?.unwrap_or_default(),
                        status: row.get(2)?,
                        gross: row.get(3)?,
                        discount: row.get(4)?,
                        other_income: row.get(5)?,
                        payable: row.get(6)?,
                        paid: row.get(7)?,
                        lines: Vec::new(),
                    },
                ))
            },
        )
        .optional()?;
    let Some((invoice_id, mut bill)) = header else {
        return Ok(None);
    };

    let mut statement = conn.prepare(
        "SELECT source_row, product_code, product_name, quantity, unit_price, discount_percent,
                unit_discount, net_unit_price, line_total
         FROM invoice_line WHERE invoice_id = ?1 ORDER BY source_row",
    )?;
    bill.lines = statement
        .query_map([invoice_id], |row| {
            Ok(BillLine {
                source_row: row.get::<_, Option<i64>>(0)?.unwrap_or_default(),
                product_code: row.get(1)?,
                product_name: row.get(2)?,
                quantity: row.get(3)?,
                unit_price: row.get(4)?,
                discount_percent: row.get(5)?,
                unit_discount: row.get(6)?,
                net_unit_price: row.get(7)?,
                line_total: row.get(8)?,
            })
        })?
        .collect::<rusqlite::Result<Vec<_>>>()?;
    Ok(Some(bill))
}

fn load_report_rows(
    conn: &Connection,
    batch_id: &str,
    code: &str,
) -> rusqlite::Result<Vec<ReportRowDetail>> {
    let mut statement = conn.prepare(
        "SELECT source_row, gross_amount, discount_amount, net_revenue_amount,
                other_income_amount, paid_amount, debt_amount
         FROM daily_summary WHERE import_batch_id = ?1 AND document_code = ?2
         ORDER BY source_row",
    )?;
    statement
        .query_map(params![batch_id, code], |row| {
            Ok(ReportRowDetail {
                source_row: row.get::<_, Option<i64>>(0)?.unwrap_or_default(),
                gross: row.get(1)?,
                discount: row.get(2)?,
                net_revenue: row.get(3)?,
                other_income: row.get(4)?,
                paid: row.get(5)?,
                debt: row.get(6)?,
            })
        })?
        .collect()
}
