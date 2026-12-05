//! Tauri commands exposed to the React shell.

use std::path::{Path, PathBuf};
use std::sync::MutexGuard;

use audit_core::repository::{
    self, AuditRun, KeywordSaveError, KeywordVersion, ReviewError, ReviewStatus, RunSummary,
    StoredFinding,
};
use audit_core::rules::POLICY_VERSION;
use import_engine::ImportError;
use import_engine::persist::{self, ImportResult, PersistError};
use import_engine::time::now_vietnam_iso;
use import_engine::validation::{Severity, ValidationReport};
use rusqlite::params;
use serde::Serialize;
use tauri::State;

use crate::AppState;
use crate::db::Database;
use crate::views::{
    AppStatus, AuditRunView, BillLineView, BillView, BusinessDayView, DailySummaryRowView,
    FindingDetailView, FindingView, ImportBatchView, ImportOutcome, InvoiceRowView, KeywordSetView,
    KeywordVersionView, ReportRowView, ReviewEventView, RunSummaryView, ValidationIssueView,
    ValidationReportView,
};

/// Error returned by every command: a stable code for support and a
/// Vietnamese message for the accountant (UI contract 0.3.0, FOUND-008).
#[derive(Debug, Serialize)]
pub struct CommandError {
    pub code: &'static str,
    pub message: String,
}

impl CommandError {
    fn busy() -> Self {
        Self {
            code: "DATABASE_BUSY",
            message: "Cơ sở dữ liệu đang bận. Vui lòng thử lại.".to_string(),
        }
    }

    /// A failed read of the local ledger. The SQLite message carries no row
    /// data, so it is safe to log.
    pub(crate) fn database(context: &str, error: &rusqlite::Error) -> Self {
        log::error!("command failed: code=DATABASE_ERROR context={context:?} error={error}");
        Self {
            code: "DATABASE_ERROR",
            message: format!("{context}: {error}"),
        }
    }
}

pub(crate) fn lock_database<'a>(
    state: &'a State<'_, AppState>,
) -> Result<MutexGuard<'a, Database>, CommandError> {
    state.database.lock().map_err(|_| CommandError::busy())
}

fn file_name(path: &Path) -> String {
    path.file_name().map_or_else(
        || path.display().to_string(),
        |name| name.to_string_lossy().into_owned(),
    )
}

fn import_error(error: &PersistError) -> CommandError {
    CommandError {
        code: error.code(),
        message: import_message(error),
    }
}

fn import_message(error: &PersistError) -> String {
    if let PersistError::Validation(report) = error {
        return validation_refusal(report);
    }
    if let PersistError::Import(ImportError::FileDateMismatch {
        file_date,
        content_date,
    }) = error
    {
        return format!(
            "Không thể nhập tệp: ngày trên tên tệp ({}) không khớp ngày trong tệp ({}). \
             Hãy kiểm tra lại đã chọn đúng tệp của ngày cần nhập.",
            dmy(file_date),
            dmy(content_date)
        );
    }
    format!("Không thể nhập tệp: {error}")
}

/// How many errors a refusal message spells out before summarising the rest.
const ERRORS_IN_MESSAGE: usize = 3;

fn validation_refusal(report: &ValidationReport) -> String {
    let errors: Vec<_> = report
        .issues
        .iter()
        .filter(|issue| issue.severity == Severity::Error)
        .collect();
    let mut message = format!("Không thể nhập tệp: tệp có {} lỗi cần sửa.", errors.len());
    for issue in errors.iter().take(ERRORS_IN_MESSAGE) {
        message.push(' ');
        match (issue.row, issue.column.as_deref()) {
            (Some(row), Some(column)) => message.push_str(&format!("Dòng {row}, cột “{column}”: ")),
            (Some(row), None) => message.push_str(&format!("Dòng {row}: ")),
            (None, Some(column)) => message.push_str(&format!("Cột “{column}”: ")),
            (None, None) => {}
        }
        message.push_str(&issue.message);
    }
    if errors.len() > ERRORS_IN_MESSAGE {
        message.push_str(&format!(
            " … và {} lỗi khác.",
            errors.len() - ERRORS_IN_MESSAGE
        ));
    }
    message
}

/// Maps an engine report to the UI contract, errors first.
pub(crate) fn report_view(report: ValidationReport) -> ValidationReportView {
    let to_i64 = |value: usize| i64::try_from(value).unwrap_or(i64::MAX);
    let error_count = to_i64(report.error_count());
    let warning_count = to_i64(report.warning_count());
    let importable = report.is_importable();

    let mut issues = report.issues;
    issues.sort_by_key(|issue| issue.severity);
    let issues = issues
        .into_iter()
        .map(|issue| ValidationIssueView {
            severity: issue.severity.as_str().to_string(),
            code: issue.code.as_str().to_string(),
            sheet: issue.sheet,
            row: issue.row,
            column: issue.column,
            message: issue.message,
        })
        .collect();

    ValidationReportView {
        file_name: report.file_name,
        sheet: report.sheet,
        data_rows: to_i64(report.data_rows),
        blank_rows: to_i64(report.blank_rows),
        file_date: report.file_date,
        error_count,
        warning_count,
        importable,
        issues,
    }
}

/// Checks an end-of-day workbook and compares it with the ledger, without
/// writing anything (DATA-010, DATA-011).
#[tauri::command]
pub fn validate_daily_summary(
    path: String,
    state: State<'_, AppState>,
) -> Result<ValidationReportView, CommandError> {
    let database = lock_database(&state)?;
    persist::preflight_daily_summary(&database.conn, &PathBuf::from(path))
        .map(report_view)
        .map_err(|error| CommandError {
            code: error.code(),
            message: format!("Không kiểm tra được tệp: {error}"),
        })
}

/// Checks an invoice-detail workbook and compares it with the ledger, without
/// writing anything (DATA-010, DATA-011).
#[tauri::command]
pub fn validate_invoice_detail(
    path: String,
    state: State<'_, AppState>,
) -> Result<ValidationReportView, CommandError> {
    let database = lock_database(&state)?;
    persist::preflight_invoice_detail(&database.conn, &PathBuf::from(path))
        .map(report_view)
        .map_err(|error| CommandError {
            code: error.code(),
            message: format!("Không kiểm tra được tệp: {error}"),
        })
}

/// `true` for a real calendar date written as `YYYY-MM-DD`.
pub(crate) fn is_iso_date(value: &str) -> bool {
    let parts: Vec<&str> = value.split('-').collect();
    let [year, month, day] = parts.as_slice() else {
        return false;
    };
    let numeric =
        |part: &str, len: usize| part.len() == len && part.chars().all(|c| c.is_ascii_digit());
    if !(numeric(year, 4) && numeric(month, 2) && numeric(day, 2)) {
        return false;
    }
    let (Ok(year), Ok(month), Ok(day)) = (
        year.parse::<i32>(),
        month.parse::<u32>(),
        day.parse::<u32>(),
    ) else {
        return false;
    };
    let leap = (year % 4 == 0 && year % 100 != 0) || year % 400 == 0;
    let days = match month {
        1 | 3 | 5 | 7 | 8 | 10 | 12 => 31,
        4 | 6 | 9 | 11 => 30,
        2 if leap => 29,
        2 => 28,
        _ => return false,
    };
    (1..=days).contains(&day)
}

fn finding_view(stored: StoredFinding) -> FindingView {
    let StoredFinding {
        id,
        status,
        finding,
    } = stored;
    let text = |key: &str| {
        finding
            .evidence
            .get(key)
            .and_then(|v| v.as_str())
            .map(str::to_string)
    };
    let origin = text("origin");
    let record = text("record");
    FindingView {
        id,
        status: status.as_str().to_string(),
        origin,
        record,
        rule_code: finding.rule_code,
        severity: finding.severity.as_str().to_string(),
        title: finding.title,
        message: finding.message,
        invoice_code: finding.invoice_code,
        daily_rows: finding.daily_rows,
        detail_rows: finding.detail_rows,
        product_name: finding.product_name,
        expected: finding.expected,
        actual: finding.actual,
        difference: finding.difference,
    }
}

fn audit_view(run: AuditRun) -> AuditRunView {
    let count = |severity: audit_core::Severity| {
        let total = run
            .findings
            .iter()
            .filter(|f| f.severity == severity)
            .count();
        i64::try_from(total).unwrap_or(i64::MAX)
    };
    let error_count = count(audit_core::Severity::Error);
    let info_count = count(audit_core::Severity::Info);

    AuditRunView {
        id: run.id,
        business_date: run.business_date,
        invoice_file: run.invoice_file,
        daily_file: run.daily_file,
        started_at: run.started_at,
        policy_version: POLICY_VERSION.to_string(),
        keyword_set_version: run.keyword_set_version,
        reconcile_profile_version: run.reconcile_profile_version,
        workflow_run_id: None,
        workflow_status: None,
        workflow_version: None,
        error_count,
        info_count,
        findings: run.findings.into_iter().map(finding_view).collect(),
    }
}

fn run_summary_view(run: RunSummary) -> RunSummaryView {
    RunSummaryView {
        id: run.id,
        business_date: run.business_date,
        started_at: run.started_at,
        invoice_file: run.invoice_file,
        daily_file: run.daily_file,
        policy_version: run.policy_version,
        keyword_set_version: run.keyword_set_version,
        error_count: run.error_count,
        info_count: run.info_count,
        open_count: run.open_count,
    }
}

fn review_error(error: &ReviewError) -> CommandError {
    let message = match error {
        ReviewError::RunNotFound => "Không tìm thấy lần đối soát này.".to_string(),
        ReviewError::FindingNotFound => "Không tìm thấy kết quả đối soát này.".to_string(),
        ReviewError::NoteRequired => {
            "Cần ghi chú lý do khi chuyển sang “Đã xử lý” hoặc “Không phải sai lệch”.".to_string()
        }
        ReviewError::StatusUnchanged => "Kết quả đã ở trạng thái này.".to_string(),
        ReviewError::Sqlite(inner) => {
            return CommandError::database("Không đọc/ghi được kết quả đối soát", inner);
        }
    };
    CommandError {
        code: error.code(),
        message,
    }
}

fn keyword_view(version: KeywordVersion) -> KeywordVersionView {
    KeywordVersionView {
        version: version.version,
        keywords: version.keywords,
        note: version.note,
        created_at: version.created_at,
    }
}

fn keyword_set(conn: &rusqlite::Connection) -> Result<KeywordSetView, CommandError> {
    let mut history: Vec<KeywordVersionView> = repository::keyword_history(conn)
        .map_err(|error| CommandError::database("Không đọc được từ khóa SALE", &error))?
        .into_iter()
        .map(keyword_view)
        .collect();
    if history.is_empty() {
        return Err(CommandError {
            code: "DATABASE_ERROR",
            message: "Chưa có bộ từ khóa SALE nào.".to_string(),
        });
    }
    let active = history.remove(0);
    let mut all = vec![KeywordVersionView {
        version: active.version,
        keywords: active.keywords.clone(),
        note: active.note.clone(),
        created_at: active.created_at.clone(),
    }];
    all.extend(history);
    Ok(KeywordSetView {
        active,
        history: all,
    })
}

/// Business days with imported data, newest first.
#[tauri::command]
pub fn list_business_days(
    state: State<'_, AppState>,
) -> Result<Vec<BusinessDayView>, CommandError> {
    let database = lock_database(&state)?;
    let days = repository::business_days(&database.conn)
        .map_err(|error| CommandError::database("Không đọc được danh sách ngày đã nhập", &error))?;
    Ok(days
        .into_iter()
        .map(|day| BusinessDayView {
            date: day.date,
            invoice_file: day.invoice_file,
            daily_file: day.daily_file,
        })
        .collect())
}

/// Runs the CR-001 audit (BC01–BC05, DG01, DG06) for one business day and
/// stores the run.
#[tauri::command]
pub fn run_audit(date: String, state: State<'_, AppState>) -> Result<AuditRunView, CommandError> {
    let date = date.trim().to_string();
    if !is_iso_date(&date) {
        return Err(invalid_date(&date));
    }

    let mut database = lock_database(&state)?;
    // WF-014: the tab runs the "from the ledger" workflow; the result and
    // the error codes are the same as the direct audit.
    audit_core::workflow_store::run_day(&mut database.conn, &date)
        .map(day_view)
        .map_err(|error| audit_error(&error))
}

fn day_view(day: audit_core::workflow_store::DayRun) -> AuditRunView {
    let mut view = audit_view(day.run);
    view.workflow_run_id = Some(day.workflow_run_id);
    view.workflow_status = Some(day.status.as_str().to_string());
    view.workflow_version = Some(day.workflow_version);
    view
}

pub(crate) fn audit_error(error: &repository::AuditError) -> CommandError {
    let message = match error {
        repository::AuditError::MissingInvoiceDetail { date } => format!(
            "Chưa nhập chi tiết hóa đơn cho ngày {}. Hãy nhập tệp “HOA DON NGAY …” của ngày này trước.",
            dmy(date)
        ),
        repository::AuditError::Profile(inner) => format!("Không chạy được đối soát: {inner}"),
        repository::AuditError::Workflow { code } => {
            log::error!("command failed: code=WORKFLOW_FAILED node_code={code}");
            format!("Không chạy được đối soát: một bước của quy trình bị lỗi (mã {code}).")
        }
        repository::AuditError::WorkflowRunNotFound => {
            "Không tìm thấy lần chạy này để chạy lại.".to_string()
        }
        repository::AuditError::Sqlite(inner) => {
            log::error!("command failed: code=DATABASE_ERROR context=\"run_audit\" error={inner}");
            format!("Không chạy được đối soát: {inner}")
        }
    };
    CommandError {
        code: error.code(),
        message,
    }
}

/// Runs a logged run again with exactly what it used (WF-021): same
/// workflow version, keywords, comparison pairs and imported batches.
#[tauri::command]
pub fn rerun_workflow_run(
    workflow_run_id: String,
    state: State<'_, AppState>,
) -> Result<AuditRunView, CommandError> {
    let mut database = lock_database(&state)?;
    audit_core::workflow_store::rerun(&mut database.conn, &workflow_run_id)
        .map(day_view)
        .map_err(|error| audit_error(&error))
}

/// Versions of a workflow with their status (WF-020).
#[tauri::command]
pub fn list_workflow_versions(
    key: String,
    state: State<'_, AppState>,
) -> Result<Vec<crate::views::WorkflowVersionView>, CommandError> {
    let database = lock_database(&state)?;
    audit_core::workflow_store::ensure_builtin_workflows(&database.conn)
        .map_err(|error| CommandError::database("Không đọc được workflow", &error))?;
    audit_core::workflow_store::versions(&database.conn, &key)
        .map(|versions| {
            versions
                .into_iter()
                .map(|v| crate::views::WorkflowVersionView {
                    version: v.version,
                    status: v.status.as_str(),
                    origin: v.origin.as_str(),
                    sha256: v.sha256,
                    note: v.note,
                    created_at: v.created_at,
                })
                .collect()
        })
        .map_err(|error| CommandError {
            code: error.code(),
            message: error.to_string(),
        })
}

/// Stored runs of one business day, newest first (APP-014).
#[tauri::command]
pub fn list_audit_runs(
    date: String,
    state: State<'_, AppState>,
) -> Result<Vec<RunSummaryView>, CommandError> {
    let date = date.trim().to_string();
    if !is_iso_date(&date) {
        return Err(invalid_date(&date));
    }
    let database = lock_database(&state)?;
    repository::list_runs(&database.conn, &date)
        .map(|runs| runs.into_iter().map(run_summary_view).collect())
        .map_err(|error| CommandError::database("Không đọc được lịch sử đối soát", &error))
}

/// Re-opens a stored run without running the rules again (APP-014).
#[tauri::command]
pub fn load_audit_run(
    run_id: String,
    state: State<'_, AppState>,
) -> Result<AuditRunView, CommandError> {
    let database = lock_database(&state)?;
    repository::load_run(&database.conn, &run_id)
        .map(audit_view)
        .map_err(|error| review_error(&error))
}

/// One finding with its bill, report rows and review history (APP-010).
#[tauri::command]
pub fn get_finding_detail(
    finding_id: String,
    state: State<'_, AppState>,
) -> Result<FindingDetailView, CommandError> {
    let database = lock_database(&state)?;
    let detail = repository::finding_detail(&database.conn, &finding_id)
        .map_err(|error| review_error(&error))?;
    let evidence = detail.finding.evidence.clone();
    Ok(FindingDetailView {
        finding: finding_view(detail.finding),
        evidence,
        run: run_summary_view(detail.run),
        events: detail
            .events
            .into_iter()
            .map(|event| ReviewEventView {
                from_status: event.from_status.as_str().to_string(),
                to_status: event.to_status.as_str().to_string(),
                note: event.note,
                created_at: event.created_at,
            })
            .collect(),
        bill: detail.bill.map(|bill| BillView {
            code: bill.code,
            source_row: bill.source_row,
            status: bill.status,
            gross: bill.gross,
            discount: bill.discount,
            other_income: bill.other_income,
            payable: bill.payable,
            paid: bill.paid,
            lines: bill
                .lines
                .into_iter()
                .map(|line| BillLineView {
                    source_row: line.source_row,
                    product_code: line.product_code,
                    product_name: line.product_name,
                    quantity: line.quantity,
                    unit_price: line.unit_price,
                    discount_percent: line.discount_percent,
                    unit_discount: line.unit_discount,
                    net_unit_price: line.net_unit_price,
                    line_total: line.line_total,
                })
                .collect(),
        }),
        daily_rows: detail
            .daily_rows
            .into_iter()
            .map(|row| ReportRowView {
                source_row: row.source_row,
                gross: row.gross,
                discount: row.discount,
                net_revenue: row.net_revenue,
                other_income: row.other_income,
                paid: row.paid,
                debt: row.debt,
            })
            .collect(),
    })
}

/// Changes the review status of a finding (APP-011, APP-012).
#[tauri::command]
pub fn set_finding_status(
    finding_id: String,
    status: String,
    note: Option<String>,
    state: State<'_, AppState>,
) -> Result<FindingView, CommandError> {
    let Some(status) = ReviewStatus::parse(status.trim()) else {
        return Err(CommandError {
            code: "INVALID_INPUT",
            message: format!("Trạng thái không hợp lệ: “{status}”."),
        });
    };
    let mut database = lock_database(&state)?;
    repository::set_finding_status(&mut database.conn, &finding_id, status, note.as_deref())
        .map(finding_view)
        .map_err(|error| review_error(&error))
}

/// The active SALE keyword list and its history (AC-DG-001).
#[tauri::command]
pub fn get_sale_keywords(state: State<'_, AppState>) -> Result<KeywordSetView, CommandError> {
    let database = lock_database(&state)?;
    keyword_set(&database.conn)
}

/// Saves a new SALE keyword version; earlier runs keep theirs.
#[tauri::command]
pub fn save_sale_keywords(
    keywords: Vec<String>,
    note: Option<String>,
    state: State<'_, AppState>,
) -> Result<KeywordSetView, CommandError> {
    let database = lock_database(&state)?;
    repository::save_keywords(&database.conn, &keywords, note.as_deref()).map_err(|error| {
        match &error {
            KeywordSaveError::Invalid(inner) => CommandError {
                code: error.code(),
                message: inner.message(),
            },
            KeywordSaveError::Unchanged => CommandError {
                code: error.code(),
                message: "Danh sách từ khóa không thay đổi.".to_string(),
            },
            KeywordSaveError::Sqlite(inner) => {
                CommandError::database("Không lưu được từ khóa SALE", inner)
            }
        }
    })?;
    keyword_set(&database.conn)
}

pub(crate) fn invalid_date(date: &str) -> CommandError {
    CommandError {
        code: "INVALID_INPUT",
        message: format!("Ngày đối soát không hợp lệ: “{date}”. Cần dạng YYYY-MM-DD."),
    }
}

/// `YYYY-MM-DD` → `DD/MM/YYYY` for messages shown to the accountant.
fn dmy(iso_date: &str) -> String {
    let mut parts = iso_date.splitn(3, '-');
    match (parts.next(), parts.next(), parts.next()) {
        (Some(year), Some(month), Some(day)) => format!("{day}/{month}/{year}"),
        _ => iso_date.to_string(),
    }
}

/// Shapes an engine result for the UI, keeping the business dates the engine
/// mapped from the file name and content (Vietnam-local `YYYY-MM-DD`).
fn outcome_from(result: ImportResult, path: &Path, file_type: &str) -> ImportOutcome {
    ImportOutcome {
        batch_id: result.import_batch_id,
        file_name: file_name(path),
        file_type: file_type.to_string(),
        row_count: i64::try_from(result.row_count).unwrap_or(i64::MAX),
        file_date: result.file_date,
        period_from: result.period_from,
        period_to: result.period_to,
        completed_at: now_vietnam_iso(),
    }
}

#[tauri::command]
pub fn app_status(state: State<'_, AppState>) -> Result<AppStatus, CommandError> {
    let database = lock_database(&state)?;
    database
        .status()
        .map_err(|error| CommandError::database("Không đọc được trạng thái cơ sở dữ liệu", &error))
}

#[tauri::command]
pub fn import_daily_summary(
    path: String,
    state: State<'_, AppState>,
) -> Result<ImportOutcome, CommandError> {
    let path = PathBuf::from(path);
    let mut database = lock_database(&state)?;
    let result = persist::import_daily_summary(&mut database.conn, &path)
        .map_err(|error| import_error(&error))?;

    Ok(outcome_from(result, &path, "DAILY_SUMMARY"))
}

#[tauri::command]
pub fn import_invoice_detail(
    path: String,
    state: State<'_, AppState>,
) -> Result<ImportOutcome, CommandError> {
    let path = PathBuf::from(path);
    let mut database = lock_database(&state)?;
    let result = persist::import_invoice_detail(&mut database.conn, &path)
        .map_err(|error| import_error(&error))?;

    Ok(outcome_from(result, &path, "INVOICE_DETAIL"))
}

#[tauri::command]
pub fn list_daily_summary(
    query: Option<String>,
    limit: Option<i64>,
    offset: Option<i64>,
    state: State<'_, AppState>,
) -> Result<Vec<DailySummaryRowView>, CommandError> {
    let filter = query.unwrap_or_default().trim().to_string();
    let pattern = format!("%{filter}%");
    let limit = limit.unwrap_or(200).clamp(1, 500);
    let offset = offset.unwrap_or(0).max(0);

    let database = lock_database(&state)?;
    let mut statement = database
        .conn
        .prepare(
            "SELECT id, document_code, record_type, payment_method, report_date,
                    quantity, gross_amount, paid_amount, debt_amount, source_row
             FROM daily_summary
             WHERE (?1 = '' OR document_code LIKE ?2)
             ORDER BY created_at DESC, source_row ASC
             LIMIT ?3 OFFSET ?4",
        )
        .map_err(|error| CommandError::database("Không đọc được bảng tổng hợp", &error))?;

    let rows = statement
        .query_map(params![filter, pattern, limit, offset], |row| {
            Ok(DailySummaryRowView {
                id: row.get(0)?,
                document_code: row.get(1)?,
                record_type: row.get(2)?,
                payment_method: row.get(3)?,
                report_date: row.get(4)?,
                quantity: row.get(5)?,
                gross_amount: row.get(6)?,
                paid_amount: row.get(7)?,
                debt_amount: row.get(8)?,
                source_row: row.get(9)?,
            })
        })
        .map_err(|error| CommandError::database("Không đọc được bảng tổng hợp", &error))?;

    rows.collect::<rusqlite::Result<Vec<_>>>()
        .map_err(|error| CommandError::database("Không đọc được bảng tổng hợp", &error))
}

#[tauri::command]
pub fn list_invoices(
    query: Option<String>,
    limit: Option<i64>,
    offset: Option<i64>,
    state: State<'_, AppState>,
) -> Result<Vec<InvoiceRowView>, CommandError> {
    let filter = query.unwrap_or_default().trim().to_string();
    let pattern = format!("%{filter}%");
    let limit = limit.unwrap_or(200).clamp(1, 500);
    let offset = offset.unwrap_or(0).max(0);

    let database = lock_database(&state)?;
    let mut statement = database
        .conn
        .prepare(
            "SELECT i.id, i.invoice_code, i.invoice_date, i.customer_name, i.status,
                    i.payable_amount, i.paid_amount, i.debt_amount,
                    (SELECT COUNT(*) FROM invoice_line line WHERE line.invoice_id = i.id)
                        AS line_count
             FROM invoice i
             WHERE (?1 = '' OR i.invoice_code LIKE ?2 OR COALESCE(i.customer_name, '') LIKE ?2)
             ORDER BY i.created_at DESC, i.invoice_date DESC
             LIMIT ?3 OFFSET ?4",
        )
        .map_err(|error| CommandError::database("Không đọc được danh sách hóa đơn", &error))?;

    let rows = statement
        .query_map(params![filter, pattern, limit, offset], |row| {
            Ok(InvoiceRowView {
                id: row.get(0)?,
                invoice_code: row.get(1)?,
                invoice_date: row.get(2)?,
                customer_name: row.get(3)?,
                status: row.get(4)?,
                payable_amount: row.get(5)?,
                paid_amount: row.get(6)?,
                debt_amount: row.get(7)?,
                line_count: row.get(8)?,
            })
        })
        .map_err(|error| CommandError::database("Không đọc được danh sách hóa đơn", &error))?;

    rows.collect::<rusqlite::Result<Vec<_>>>()
        .map_err(|error| CommandError::database("Không đọc được danh sách hóa đơn", &error))
}

#[tauri::command]
pub fn list_import_batches(
    state: State<'_, AppState>,
) -> Result<Vec<ImportBatchView>, CommandError> {
    let database = lock_database(&state)?;
    let mut statement = database
        .conn
        .prepare(
            "SELECT batch.id, file.file_name, file.file_type, batch.status,
                    file.imported_at, batch.period_from, batch.period_to,
                    CASE file.file_type
                        WHEN 'DAILY_SUMMARY' THEN (
                            SELECT COUNT(*) FROM daily_summary summary
                            WHERE summary.import_batch_id = batch.id
                        )
                        ELSE (
                            SELECT COUNT(*) FROM invoice invoice
                            WHERE invoice.import_batch_id = batch.id
                        )
                    END AS record_count
             FROM import_batch batch
             JOIN source_file file ON file.import_batch_id = batch.id
             ORDER BY batch.created_at DESC
             LIMIT 20",
        )
        .map_err(|error| CommandError::database("Không đọc được lịch sử nhập", &error))?;

    let rows = statement
        .query_map([], |row| {
            Ok(ImportBatchView {
                id: row.get(0)?,
                file_name: row.get(1)?,
                file_type: row.get(2)?,
                status: row.get(3)?,
                imported_at: row.get(4)?,
                period_from: row.get(5)?,
                period_to: row.get(6)?,
                record_count: row.get(7)?,
            })
        })
        .map_err(|error| CommandError::database("Không đọc được lịch sử nhập", &error))?;

    rows.collect::<rusqlite::Result<Vec<_>>>()
        .map_err(|error| CommandError::database("Không đọc được lịch sử nhập", &error))
}

#[cfg(test)]
mod tests {
    use std::path::Path;

    use import_engine::persist::ImportResult;

    use import_engine::ImportError;
    use import_engine::persist::PersistError;

    use import_engine::validation::{IssueCode, Severity, ValidationReport};

    use super::{import_error, outcome_from, report_view};

    fn report_with_errors(count: i64) -> ValidationReport {
        let mut report = ValidationReport::new("HOA DON NGAY 3.12.26.xlsx", Some("Sheet1"));
        report.data_rows = 5;
        report.file_date = Some("2026-12-03".to_string());
        for row in 0..count {
            report.push(
                Severity::Error,
                IssueCode::InvalidValue,
                Some(row + 2),
                Some("Khách cần trả"),
                format!("Giá trị “x{row}” ở cột “Khách cần trả” không phải số tiền nguyên (VND)."),
            );
        }
        report.push(
            Severity::Warning,
            IssueCode::RowWithoutKey,
            Some(40),
            Some("Mã hóa đơn"),
            "Dòng có dữ liệu nhưng thiếu “Mã hóa đơn”; dòng này sẽ không được nhập.".to_string(),
        );
        report
    }

    #[test]
    fn report_view_keeps_location_and_counts_for_the_ui() {
        let view = report_view(report_with_errors(1));

        assert!(!view.importable);
        assert_eq!(view.error_count, 1);
        assert_eq!(view.warning_count, 1);
        assert_eq!(view.data_rows, 5);
        assert_eq!(view.file_date.as_deref(), Some("2026-12-03"));
        let issue = &view.issues[0];
        assert_eq!(issue.severity, "ERROR");
        assert_eq!(issue.code, "INVALID_VALUE");
        assert_eq!(issue.sheet.as_deref(), Some("Sheet1"));
        assert_eq!(issue.row, Some(2));
        assert_eq!(issue.column.as_deref(), Some("Khách cần trả"));
        // Errors are listed before warnings.
        assert_eq!(view.issues[1].severity, "WARNING");
    }

    #[test]
    fn a_refused_import_names_the_first_errors_with_row_and_column() {
        let error = import_error(&PersistError::Validation(report_with_errors(5)));
        assert_eq!(error.code, "IMPORT_VALIDATION_FAILED");
        let message = error.message;

        assert!(
            message.starts_with("Không thể nhập tệp: tệp có 5 lỗi cần sửa."),
            "{message}"
        );
        assert!(
            message.contains("Dòng 2, cột “Khách cần trả”: Giá trị “x0”"),
            "{message}"
        );
        assert!(message.contains("Dòng 4, cột “Khách cần trả”"), "{message}");
        assert!(
            !message.contains("Dòng 5,"),
            "only the first three errors: {message}"
        );
        assert!(message.contains("và 2 lỗi khác"), "{message}");
    }

    #[test]
    fn a_date_mismatch_is_explained_in_vietnamese_with_dd_mm_yyyy_dates() {
        let error = PersistError::Import(ImportError::FileDateMismatch {
            file_date: "2026-12-04".to_string(),
            content_date: "2026-12-03".to_string(),
        });

        let error = import_error(&error);
        assert_eq!(error.code, "IMPORT_FILE_DATE_MISMATCH");
        assert_eq!(
            error.message,
            "Không thể nhập tệp: ngày trên tên tệp (04/12/2026) không khớp ngày trong tệp \
             (03/12/2026). Hãy kiểm tra lại đã chọn đúng tệp của ngày cần nhập."
        );
    }

    #[test]
    fn command_errors_serialize_as_code_and_message_for_the_ui() {
        let error = import_error(&PersistError::Io(std::io::Error::other("disk full")));
        let json = serde_json::to_value(&error).unwrap();
        assert_eq!(json["code"], "FILE_IO_ERROR");
        assert!(
            json["message"]
                .as_str()
                .unwrap()
                .starts_with("Không thể nhập tệp")
        );
    }

    #[test]
    fn only_real_iso_dates_are_accepted_for_an_audit() {
        for date in ["2026-12-03", "2024-02-29", "2026-01-31"] {
            assert!(super::is_iso_date(date), "{date}");
        }
        for date in [
            "03/12/2026",
            "2026-2-3",
            "2026-02-29",
            "2026-13-01",
            "2026-12-32",
            "",
            "2026-12-03x",
        ] {
            assert!(!super::is_iso_date(date), "{date}");
        }
    }

    #[test]
    fn a_busy_database_has_its_own_code() {
        let error = super::CommandError::busy();
        assert_eq!(error.code, "DATABASE_BUSY");
        assert!(error.message.contains("bận"));
    }

    #[test]
    fn outcome_carries_the_business_dates_mapped_by_the_engine() {
        let result = ImportResult {
            import_batch_id: "batch".to_string(),
            source_file_id: "file".to_string(),
            row_count: 301,
            file_date: Some("2026-12-03".to_string()),
            period_from: Some("2026-12-03".to_string()),
            period_to: Some("2026-12-03".to_string()),
        };

        let outcome = outcome_from(
            result,
            Path::new(r"C:\KiotViet\HOA DON NGAY 3.12.26.xlsx"),
            "INVOICE_DETAIL",
        );

        assert!(outcome.file_name.ends_with("HOA DON NGAY 3.12.26.xlsx"));
        assert_eq!(outcome.file_type, "INVOICE_DETAIL");
        assert_eq!(outcome.row_count, 301);
        assert_eq!(outcome.file_date.as_deref(), Some("2026-12-03"));
        assert_eq!(outcome.period_from.as_deref(), Some("2026-12-03"));
        assert_eq!(outcome.period_to.as_deref(), Some("2026-12-03"));
        assert!(outcome.completed_at.ends_with("+07:00"));
    }
}
