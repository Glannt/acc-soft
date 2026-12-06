//! Persistence of parsed workbooks into the SQLite schema.
//!
//! Each call creates one `import_batch` and one `source_file`, then writes all
//! rows inside a single transaction. A failed insert rolls the whole batch
//! back, so the database never exposes a half-imported file.

use std::fmt;
use std::path::Path;

use rusqlite::{Connection, Transaction, params};
use sha2::{Digest, Sha256};
use uuid::Uuid;

use crate::daily_summary::{self, DailySummaryRow};
use crate::duplicates;
use crate::error::ImportError;
use crate::invoice_detail::{self, InvoiceRecord};
use crate::time::{date_to_iso, now_vietnam_iso, parse_file_name_date, vietnam_business_date};
use crate::validation::{Severity, ValidationReport};
use crate::workbook::read_first_sheet;

/// Which importer a source file belongs to.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum FileType {
    DailySummary,
    InvoiceDetail,
}

impl FileType {
    #[must_use]
    pub fn as_str(self) -> &'static str {
        match self {
            Self::DailySummary => "DAILY_SUMMARY",
            Self::InvoiceDetail => "INVOICE_DETAIL",
        }
    }
}

/// Identity of one source workbook.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SourceFile {
    pub file_name: String,
    pub file_type: FileType,
    pub file_hash: String,
    pub file_size: i64,
    /// `mapping_profile.version` that read the file (WF-003); `None` when
    /// the caller parsed it without a stored profile.
    pub profile_version: Option<i64>,
}

/// Summary of a finished import.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ImportResult {
    pub import_batch_id: String,
    pub source_file_id: String,
    pub row_count: usize,
    /// Business day read from the `d.m.yy` token in the file name, if any.
    pub file_date: Option<String>,
    /// First and last Vietnam-local business day found in the content.
    pub period_from: Option<String>,
    pub period_to: Option<String>,
}

/// Failure while persisting an import.
#[derive(Debug)]
pub enum PersistError {
    /// Validation found errors; nothing was written (DATA-010).
    Validation(ValidationReport),
    Import(ImportError),
    Sqlite(rusqlite::Error),
    Io(std::io::Error),
    /// The active source profile cannot be loaded (WF-003).
    Profile(crate::profile_store::ProfileStoreError),
}

impl PersistError {
    /// Stable machine-readable code (part of the UI/support contract).
    /// An import error keeps its own, more specific code.
    #[must_use]
    pub fn code(&self) -> &'static str {
        match self {
            Self::Validation(_) => "IMPORT_VALIDATION_FAILED",
            Self::Import(error) => error.code(),
            Self::Sqlite(_) => "DATABASE_ERROR",
            Self::Io(_) => "FILE_IO_ERROR",
            Self::Profile(error) => error.code(),
        }
    }
}

impl fmt::Display for PersistError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Validation(report) => {
                write!(
                    f,
                    "validation failed with {} error(s)",
                    report.error_count()
                )?;
                if let Some(issue) = report
                    .issues
                    .iter()
                    .find(|issue| issue.severity == Severity::Error)
                {
                    write!(f, ": {}", issue.message)?;
                }
                Ok(())
            }
            Self::Import(error) => write!(f, "{error}"),
            Self::Sqlite(error) => write!(f, "database error: {error}"),
            Self::Io(error) => write!(f, "file error: {error}"),
            Self::Profile(error) => write!(f, "{error}"),
        }
    }
}

impl std::error::Error for PersistError {}

impl From<ImportError> for PersistError {
    fn from(error: ImportError) -> Self {
        Self::Import(error)
    }
}

impl From<rusqlite::Error> for PersistError {
    fn from(error: rusqlite::Error) -> Self {
        Self::Sqlite(error)
    }
}

impl From<crate::profile_store::ProfileStoreError> for PersistError {
    fn from(error: crate::profile_store::ProfileStoreError) -> Self {
        Self::Profile(error)
    }
}

impl From<std::io::Error> for PersistError {
    fn from(error: std::io::Error) -> Self {
        Self::Io(error)
    }
}

/// Maps the `d.m.yy` date in `file_name` to a business day and checks that
/// every content date falls on that same Vietnam-local day.
///
/// Content dates may be date-only (`YYYY-MM-DD`) or timestamps with an offset;
/// timestamps are compared on their `UTC+7` calendar day, never their UTC day.
/// Returns the file date, or `None` when the name carries no date.
///
/// # Errors
///
/// Returns [`ImportError::FileDateMismatch`] for the first content date that
/// belongs to another day, and [`ImportError::Invalid`] for a content date
/// that cannot be read.
pub fn check_file_date<'a>(
    file_name: &str,
    content_dates: impl IntoIterator<Item = &'a str>,
) -> Result<Option<String>, ImportError> {
    let Some(file_date) = parse_file_name_date(file_name).map(date_to_iso) else {
        return Ok(None);
    };

    for value in content_dates {
        let content_date = vietnam_business_date(value).ok_or_else(|| ImportError::Invalid {
            field: "business date",
            value: value.to_string(),
        })?;
        if content_date != file_date {
            return Err(ImportError::FileDateMismatch {
                file_date,
                content_date,
            });
        }
    }

    Ok(Some(file_date))
}

/// First and last Vietnam-local business day of `values`.
pub fn business_period<'a>(
    values: impl IntoIterator<Item = &'a str>,
) -> (Option<String>, Option<String>) {
    let dates: Vec<String> = values
        .into_iter()
        .filter_map(vietnam_business_date)
        .collect();
    (dates.iter().min().cloned(), dates.iter().max().cloned())
}

/// The file name of `path` (without directories), as stored in `source_file`.
#[must_use]
pub fn file_name_of(path: &Path) -> String {
    path.file_name()
        .map(|name| name.to_string_lossy().into_owned())
        .unwrap_or_default()
}

/// SHA-256 (lowercase hex) of a file's bytes.
///
/// # Errors
///
/// Returns [`PersistError`] when the file cannot be read.
pub fn file_sha256(path: &Path) -> Result<String, PersistError> {
    let mut hasher = Sha256::new();
    hasher.update(std::fs::read(path)?);
    Ok(format!("{:x}", hasher.finalize()))
}

/// Hashes and describes a workbook before importing it.
///
/// # Errors
///
/// Returns [`PersistError`] when the file cannot be read.
pub fn describe_file(path: &Path, file_type: FileType) -> Result<SourceFile, PersistError> {
    let bytes = std::fs::read(path)?;
    let mut hasher = Sha256::new();
    hasher.update(&bytes);
    let file_hash = format!("{:x}", hasher.finalize());

    Ok(SourceFile {
        file_name: file_name_of(path),
        file_type,
        file_hash,
        file_size: i64::try_from(bytes.len()).unwrap_or(i64::MAX),
        profile_version: None,
    })
}

/// Runs one import and logs its outcome for support (FOUND-008).
///
/// Logs carry the file type, the file name (never the full path, which can
/// contain the Windows user name), batch id, counts, duration and stable
/// codes. They never carry cell values or issue messages, which may contain
/// customer data (AGENTS.md §6.3).
fn logged(
    file_type: FileType,
    path: &Path,
    run: impl FnOnce() -> Result<ImportResult, PersistError>,
) -> Result<ImportResult, PersistError> {
    let file = file_name_of(path);
    let kind = file_type.as_str();
    let started = std::time::Instant::now();
    log::info!("import started: type={kind} file={file:?}");

    let outcome = run();
    let duration_ms = started.elapsed().as_millis();
    match &outcome {
        Ok(result) => log::info!(
            "import completed: type={kind} file={file:?} batch={} records={} duration_ms={duration_ms}",
            result.import_batch_id,
            result.row_count
        ),
        Err(error @ PersistError::Validation(report)) => {
            let mut codes: Vec<&str> = report
                .issues
                .iter()
                .map(|issue| issue.code.as_str())
                .collect();
            codes.sort_unstable();
            codes.dedup();
            log::warn!(
                "import refused: type={kind} file={file:?} code={} errors={} warnings={} issues={} duration_ms={duration_ms}",
                error.code(),
                report.error_count(),
                report.warning_count(),
                codes.join(",")
            );
        }
        Err(error) => log::error!(
            "import failed: type={kind} file={file:?} code={} duration_ms={duration_ms}",
            error.code()
        ),
    }
    outcome
}

/// A workbook that passed every check and is ready to be written.
struct Checked<T> {
    source: SourceFile,
    records: Vec<T>,
}

/// Validates an end-of-day workbook and compares it with the ledger
/// (DATA-010, DATA-011) without writing anything.
///
/// # Errors
///
/// Returns [`PersistError`] only when the file cannot be hashed or the ledger
/// cannot be queried; every problem with the workbook itself is in the report.
pub fn preflight_daily_summary(
    conn: &Connection,
    path: &Path,
) -> Result<ValidationReport, PersistError> {
    Ok(check_daily_summary(conn, path)?.0)
}

/// Validates an invoice-detail workbook and compares it with the ledger
/// (DATA-010, DATA-011) without writing anything.
///
/// # Errors
///
/// Returns [`PersistError`] only when the file cannot be hashed or the ledger
/// cannot be queried; every problem with the workbook itself is in the report.
pub fn preflight_invoice_detail(
    conn: &Connection,
    path: &Path,
) -> Result<ValidationReport, PersistError> {
    Ok(check_invoice_detail(conn, path)?.0)
}

fn check_daily_summary(
    conn: &Connection,
    path: &Path,
) -> Result<(ValidationReport, Option<Checked<DailySummaryRow>>), PersistError> {
    let file_name = file_name_of(path);
    let (sheet, range) = match read_first_sheet(path) {
        Ok(loaded) => loaded,
        Err(error) => {
            return Ok((
                ValidationReport::unreadable(&file_name, &error.to_string()),
                None,
            ));
        }
    };
    let (profile_version, layout) = crate::profile_store::active_daily_layout(conn)?;
    let mut report = daily_summary::validate_range_with(&range, &sheet, &file_name, &layout);
    if !report.is_importable() {
        return Ok((report, None));
    }

    let rows = daily_summary::parse_range_with(&range, &sheet, &layout)?;
    let mut source = describe_file(path, FileType::DailySummary)?;
    source.profile_version = Some(profile_version);
    let (from, to) = business_period(rows.iter().map(|row| row.report_date.as_str()));
    duplicates::check_file(conn, &mut report, &source, (from.as_deref(), to.as_deref()))?;

    let checked = report.is_importable().then_some(Checked {
        source,
        records: rows,
    });
    Ok((report, checked))
}

fn check_invoice_detail(
    conn: &Connection,
    path: &Path,
) -> Result<(ValidationReport, Option<Checked<InvoiceRecord>>), PersistError> {
    let file_name = file_name_of(path);
    let (sheet, range) = match read_first_sheet(path) {
        Ok(loaded) => loaded,
        Err(error) => {
            return Ok((
                ValidationReport::unreadable(&file_name, &error.to_string()),
                None,
            ));
        }
    };
    let (profile_version, layout) = crate::profile_store::active_invoice_layout(conn)?;
    let mut report = invoice_detail::validate_range_with(&range, &sheet, &file_name, &layout);
    if !report.is_importable() {
        return Ok((report, None));
    }

    let invoices = invoice_detail::parse_range_with(&range, &sheet, &layout)?;
    let mut source = describe_file(path, FileType::InvoiceDetail)?;
    source.profile_version = Some(profile_version);
    // Defence in depth: the parsed content must still match the file date.
    check_file_date(
        &source.file_name,
        invoices.iter().map(|invoice| invoice.invoice_date.as_str()),
    )?;
    let (from, to) = business_period(invoices.iter().map(|invoice| invoice.invoice_date.as_str()));
    let same_content =
        duplicates::check_file(conn, &mut report, &source, (from.as_deref(), to.as_deref()))?;
    if !same_content {
        duplicates::check_invoice_codes(conn, &mut report, &invoices)?;
    }

    let checked = report.is_importable().then_some(Checked {
        source,
        records: invoices,
    });
    Ok((report, checked))
}

/// Validates, checks for repeated imports, then imports an end-of-day
/// workbook from disk.
///
/// # Errors
///
/// Returns [`PersistError::Validation`] when validation or duplicate
/// detection finds any error (and writes nothing), or another
/// [`PersistError`] when the workbook cannot be read, hashed, or written.
pub fn import_daily_summary(
    conn: &mut Connection,
    path: &Path,
) -> Result<ImportResult, PersistError> {
    logged(
        FileType::DailySummary,
        path,
        || match check_daily_summary(conn, path)? {
            (_, Some(checked)) => persist_daily_summary(conn, &checked.source, &checked.records),
            (report, None) => Err(PersistError::Validation(report)),
        },
    )
}

/// Validates, checks for repeated imports, then imports an invoice-detail
/// workbook from disk.
///
/// # Errors
///
/// Returns [`PersistError::Validation`] when validation or duplicate
/// detection finds any error (and writes nothing), or another
/// [`PersistError`] when the workbook cannot be read, hashed, or written.
pub fn import_invoice_detail(
    conn: &mut Connection,
    path: &Path,
) -> Result<ImportResult, PersistError> {
    logged(
        FileType::InvoiceDetail,
        path,
        || match check_invoice_detail(conn, path)? {
            (_, Some(checked)) => persist_invoice_detail(conn, &checked.source, &checked.records),
            (report, None) => Err(PersistError::Validation(report)),
        },
    )
}

/// Writes already-parsed daily-summary rows.
///
/// # Errors
///
/// Returns [`PersistError`] when a row violates the schema or the transaction
/// cannot be committed.
pub fn persist_daily_summary(
    conn: &mut Connection,
    source: &SourceFile,
    rows: &[DailySummaryRow],
) -> Result<ImportResult, PersistError> {
    let (period_from, period_to) = business_period(rows.iter().map(|row| row.report_date.as_str()));

    let tx = conn.transaction()?;
    let now = now_vietnam_iso();
    let ids = begin_import(
        &tx,
        source,
        period_from.as_deref(),
        period_to.as_deref(),
        &now,
    )?;

    for row in rows {
        insert_daily_summary(&tx, &ids, row, &now)?;
    }

    finish_import(&tx, &ids.batch_id, &now)?;
    tx.commit()?;

    Ok(ImportResult {
        import_batch_id: ids.batch_id,
        source_file_id: ids.source_file_id,
        row_count: rows.len(),
        file_date: parse_file_name_date(&source.file_name).map(date_to_iso),
        period_from,
        period_to,
    })
}

/// Writes already-parsed invoice graphs.
///
/// # Errors
///
/// Returns [`PersistError`] when a row violates the schema or the transaction
/// cannot be committed.
pub fn persist_invoice_detail(
    conn: &mut Connection,
    source: &SourceFile,
    invoices: &[InvoiceRecord],
) -> Result<ImportResult, PersistError> {
    let (period_from, period_to) =
        business_period(invoices.iter().map(|invoice| invoice.invoice_date.as_str()));

    let tx = conn.transaction()?;
    let now = now_vietnam_iso();
    let ids = begin_import(
        &tx,
        source,
        period_from.as_deref(),
        period_to.as_deref(),
        &now,
    )?;

    for invoice in invoices {
        insert_invoice(&tx, &ids, invoice)?;
    }

    finish_import(&tx, &ids.batch_id, &now)?;
    tx.commit()?;

    Ok(ImportResult {
        import_batch_id: ids.batch_id,
        source_file_id: ids.source_file_id,
        row_count: invoices.len(),
        file_date: parse_file_name_date(&source.file_name).map(date_to_iso),
        period_from,
        period_to,
    })
}

struct ImportIds {
    batch_id: String,
    source_file_id: String,
}

fn begin_import(
    conn: &Connection,
    source: &SourceFile,
    period_from: Option<&str>,
    period_to: Option<&str>,
    now: &str,
) -> Result<ImportIds, PersistError> {
    let batch_id = Uuid::new_v4().to_string();
    conn.execute(
        "INSERT INTO import_batch (id, status, period_from, period_to, created_at)
         VALUES (?1, 'PROCESSING', ?2, ?3, ?4)",
        params![batch_id, period_from, period_to, now],
    )?;

    let source_file_id = Uuid::new_v4().to_string();
    conn.execute(
        "INSERT INTO source_file (
             id, import_batch_id, file_name, file_type, file_hash, file_size,
             storage_status, imported_at, profile_version
         ) VALUES (?1, ?2, ?3, ?4, ?5, ?6, 'NOT_STORED', ?7, ?8)",
        params![
            source_file_id,
            batch_id,
            source.file_name,
            source.file_type.as_str(),
            source.file_hash,
            source.file_size,
            now,
            source.profile_version,
        ],
    )?;

    Ok(ImportIds {
        batch_id,
        source_file_id,
    })
}

fn finish_import(conn: &Connection, batch_id: &str, now: &str) -> Result<(), PersistError> {
    conn.execute(
        "UPDATE import_batch SET status = 'COMPLETED', completed_at = ?1 WHERE id = ?2",
        params![now, batch_id],
    )?;
    Ok(())
}

/// Pairs an optional amount with the currency used by every `KiotViet` export.
fn money(amount: Option<i64>) -> (Option<i64>, Option<&'static str>) {
    (amount, amount.map(|_| "VND"))
}

fn insert_daily_summary(
    tx: &Transaction<'_>,
    ids: &ImportIds,
    row: &DailySummaryRow,
    now: &str,
) -> Result<(), PersistError> {
    let (gross, gross_currency) = money(row.gross_amount);
    let (discount, discount_currency) = money(row.discount_amount);
    let (net_revenue, net_revenue_currency) = money(row.net_revenue_amount);
    let (other_income, other_income_currency) = money(row.other_income_amount);
    let (vat, vat_currency) = money(row.vat_amount);
    let (rounding, rounding_currency) = money(row.rounding_amount);
    let (return_fee, return_fee_currency) = money(row.return_fee_amount);
    let (paid, paid_currency) = money(row.paid_amount);
    let (debt, debt_currency) = money(row.debt_amount);

    tx.execute(
        "INSERT INTO daily_summary (
             id, import_batch_id, source_file_id, report_date, payment_date,
             generated_at, branch_name, record_type, payment_method,
             document_code, document_count, quantity,
             gross_amount, gross_amount_currency,
             discount_amount, discount_amount_currency,
             net_revenue_amount, net_revenue_amount_currency,
             other_income_amount, other_income_amount_currency,
             vat_amount, vat_amount_currency,
             rounding_amount, rounding_amount_currency,
             return_fee_amount, return_fee_amount_currency,
             paid_amount, paid_amount_currency,
             debt_amount, debt_amount_currency,
             source_sheet, source_row, created_at,
             customer_name, staff_name, document_time
         ) VALUES (
             ?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11, ?12,
             ?13, ?14, ?15, ?16, ?17, ?18, ?19, ?20, ?21, ?22, ?23, ?24,
             ?25, ?26, ?27, ?28, ?29, ?30, ?31, ?32, ?33, ?34, ?35, ?36
         )",
        params![
            Uuid::new_v4().to_string(),
            ids.batch_id,
            ids.source_file_id,
            row.report_date,
            row.payment_date,
            row.generated_at,
            row.branch_name,
            row.record_type.as_str(),
            row.payment_method.as_str(),
            row.document_code,
            row.document_count,
            row.quantity,
            gross,
            gross_currency,
            discount,
            discount_currency,
            net_revenue,
            net_revenue_currency,
            other_income,
            other_income_currency,
            vat,
            vat_currency,
            rounding,
            rounding_currency,
            return_fee,
            return_fee_currency,
            paid,
            paid_currency,
            debt,
            debt_currency,
            row.source_sheet,
            row.source_row,
            now,
            row.customer_name,
            row.staff_name,
            row.document_time,
        ],
    )?;
    Ok(())
}

fn insert_invoice(
    tx: &Transaction<'_>,
    ids: &ImportIds,
    invoice: &InvoiceRecord,
) -> Result<(), PersistError> {
    let (gross, gross_currency) = money(invoice.gross_amount);
    let (discount, discount_currency) = money(invoice.discount_amount);
    let (other_income, other_income_currency) = money(invoice.other_income_amount);
    let (payable, payable_currency) = money(invoice.payable_amount);
    let (paid, paid_currency) = money(invoice.paid_amount);
    let (debt, debt_currency) = money(invoice.debt_amount);

    let invoice_id = Uuid::new_v4().to_string();
    tx.execute(
        "INSERT INTO invoice (
             id, import_batch_id, source_file_id, invoice_code, invoice_date,
             source_created_at, source_updated_at, return_code, customer_code,
             customer_name, price_list, seller_name, creator_name, note, status,
             gross_amount, gross_amount_currency,
             discount_amount, discount_amount_currency,
             other_income_amount, other_income_amount_currency,
             payable_amount, payable_amount_currency,
             paid_amount, paid_amount_currency,
             debt_amount, debt_amount_currency,
             source_sheet, source_row, created_at
         ) VALUES (
             ?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11, ?12, ?13, ?14, ?15,
             ?16, ?17, ?18, ?19, ?20, ?21, ?22, ?23, ?24, ?25, ?26, ?27,
             ?28, ?29, ?30
         )",
        params![
            invoice_id,
            ids.batch_id,
            ids.source_file_id,
            invoice.invoice_code,
            invoice.invoice_date,
            invoice.source_created_at,
            invoice.source_updated_at,
            invoice.return_code,
            invoice.customer_code,
            invoice.customer_name,
            invoice.price_list,
            invoice.seller_name,
            invoice.creator_name,
            invoice.note,
            invoice.status,
            gross,
            gross_currency,
            discount,
            discount_currency,
            other_income,
            other_income_currency,
            payable,
            payable_currency,
            paid,
            paid_currency,
            debt,
            debt_currency,
            invoice.source_sheet,
            invoice.source_row,
            now_vietnam_iso(),
        ],
    )?;

    insert_lines(tx, &invoice_id, invoice)?;
    insert_payments(tx, &invoice_id, invoice)?;

    Ok(())
}

fn insert_lines(
    tx: &Transaction<'_>,
    invoice_id: &str,
    invoice: &InvoiceRecord,
) -> Result<(), PersistError> {
    for line in &invoice.lines {
        let (unit_price, unit_price_currency) = money(line.unit_price);
        let (unit_discount, unit_discount_currency) = money(line.unit_discount);
        let (net_unit_price, net_unit_price_currency) = money(line.net_unit_price);
        let (line_total, line_total_currency) = money(line.line_total);

        tx.execute(
            "INSERT INTO invoice_line (
                 id, invoice_id, product_barcode, product_code, product_name,
                 category_name, brand_name, unit_name, line_note, quantity,
                 unit_price, unit_price_currency, discount_percent,
                 unit_discount, unit_discount_currency,
                 net_unit_price, net_unit_price_currency,
                 line_total, line_total_currency, source_sheet, source_row
             ) VALUES (
                 ?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11, ?12, ?13,
                 ?14, ?15, ?16, ?17, ?18, ?19, ?20, ?21
             )",
            params![
                Uuid::new_v4().to_string(),
                invoice_id,
                line.product_barcode,
                line.product_code,
                line.product_name,
                line.category_name,
                line.brand_name,
                line.unit_name,
                line.line_note,
                line.quantity,
                unit_price,
                unit_price_currency,
                line.discount_percent,
                unit_discount,
                unit_discount_currency,
                net_unit_price,
                net_unit_price_currency,
                line_total,
                line_total_currency,
                invoice.source_sheet,
                line.source_row,
            ],
        )?;
    }
    Ok(())
}

fn insert_payments(
    tx: &Transaction<'_>,
    invoice_id: &str,
    invoice: &InvoiceRecord,
) -> Result<(), PersistError> {
    for payment in &invoice.payments {
        tx.execute(
            "INSERT INTO payment (
                 id, invoice_id, payment_method, amount, amount_currency,
                 paid_at, source_sheet, source_row
             ) VALUES (?1, ?2, ?3, ?4, 'VND', NULL, ?5, ?6)",
            params![
                Uuid::new_v4().to_string(),
                invoice_id,
                payment.payment_method.as_str(),
                payment.amount,
                invoice.source_sheet,
                payment.source_row,
            ],
        )?;
    }
    Ok(())
}
