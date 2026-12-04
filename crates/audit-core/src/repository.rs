//! Loads one business day from the ledger, runs the rules, stores the run.
//!
//! The rules themselves stay pure (`crate::rules`); this module is the only
//! place that reads or writes SQLite for the audit.

use std::collections::BTreeMap;
use std::fmt;

use import_engine::daily_summary::is_document_detail;
use import_engine::time::now_vietnam_iso;
use rusqlite::{Connection, OptionalExtension, params};
use serde_json::{Value, json};
use uuid::Uuid;

use crate::finding::{Finding, Severity};
use crate::input::{DailyDocument, DailyRow, DocumentKind, InvoiceInput, LineInput};
use crate::rules::{POLICY_VERSION, check_discounts, reconcile};

/// A completed audit of one business day.
#[derive(Debug, Clone)]
pub struct AuditRun {
    pub id: String,
    /// `YYYY-MM-DD`, Vietnam-local.
    pub business_date: String,
    pub invoice_batch_id: String,
    pub invoice_file: String,
    pub daily_batch_id: Option<String>,
    pub daily_file: Option<String>,
    pub started_at: String,
    pub findings: Vec<Finding>,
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
    Sqlite(rusqlite::Error),
}

impl AuditError {
    /// Stable machine-readable code (UI/support contract).
    #[must_use]
    pub fn code(&self) -> &'static str {
        match self {
            Self::MissingInvoiceDetail { .. } => "AUDIT_INVOICE_DETAIL_MISSING",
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
            Self::Sqlite(error) => write!(f, "database error: {error}"),
        }
    }
}

impl std::error::Error for AuditError {}

impl From<rusqlite::Error> for AuditError {
    fn from(error: rusqlite::Error) -> Self {
        Self::Sqlite(error)
    }
}

struct Batch {
    id: String,
    file_name: String,
}

/// The latest completed batch of `file_type` whose period covers `date`.
fn latest_batch(conn: &Connection, file_type: &str, date: &str) -> rusqlite::Result<Option<Batch>> {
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

    let invoices = load_invoices(conn, &invoice_batch.id)?;
    let mut findings = check_discounts(&invoices);
    match &daily_batch {
        Some(batch) => findings.extend(reconcile(&load_daily(conn, &batch.id)?, &invoices)),
        None => findings.push(Finding {
            rule_code: "SOURCE_MISSING",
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
        }),
    }

    let run = AuditRun {
        id: Uuid::new_v4().to_string(),
        business_date: date.to_string(),
        invoice_batch_id: invoice_batch.id,
        invoice_file: invoice_batch.file_name,
        daily_batch_id: daily_batch.as_ref().map(|batch| batch.id.clone()),
        daily_file: daily_batch.map(|batch| batch.file_name),
        started_at,
        findings,
    };
    store(conn, &run)?;

    let errors = run
        .findings
        .iter()
        .filter(|f| f.severity == Severity::Error)
        .count();
    log_run(&run, errors);
    Ok(run)
}

/// Codes and counts only: findings can contain product and customer text,
/// which must not reach ordinary logs (AGENTS.md §6.3).
fn log_run(run: &AuditRun, errors: usize) {
    let mut rules: Vec<&str> = run.findings.iter().map(|f| f.rule_code).collect();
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

fn load_invoices(conn: &Connection, batch_id: &str) -> rusqlite::Result<Vec<InvoiceInput>> {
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
                other_income_amount, payable_amount, paid_amount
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
        })
    })?;
    invoices.collect()
}

fn load_daily(conn: &Connection, batch_id: &str) -> rusqlite::Result<Vec<DailyDocument>> {
    let mut statement = conn.prepare(
        "SELECT document_code, record_type, source_row, gross_amount, discount_amount,
                net_revenue_amount, other_income_amount, paid_amount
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
            },
        ))
    })?;

    let mut documents: Vec<DailyDocument> = Vec::new();
    let mut index: BTreeMap<String, usize> = BTreeMap::new();
    for row in rows {
        let (code, record_type, daily_row) = row?;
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
                rows: Vec::new(),
            });
            documents.len() - 1
        });
        documents[position].rows.push(daily_row);
    }
    Ok(documents)
}

fn store(conn: &mut Connection, run: &AuditRun) -> rusqlite::Result<()> {
    let tx = conn.transaction()?;
    tx.execute(
        "INSERT INTO audit_run (
             id, import_batch_id, status, started_at, completed_at,
             business_date, daily_batch_id, rule_policy_version
         ) VALUES (?1, ?2, 'COMPLETED', ?3, ?4, ?5, ?6, ?7)",
        params![
            run.id,
            run.invoice_batch_id,
            run.started_at,
            now_vietnam_iso(),
            run.business_date,
            run.daily_batch_id,
            POLICY_VERSION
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
             ) VALUES (?1, ?2, ?3, ?4, 'OPEN', ?5, ?6, ?7, ?8, ?9, ?10, ?11, ?12, ?13, ?14)",
            params![
                Uuid::new_v4().to_string(),
                run.id,
                finding.rule_code,
                finding.severity.as_str(),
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
    tx.commit()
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
