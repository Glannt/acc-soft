//! Tauri commands exposed to the React shell.

use std::sync::MutexGuard;

use audit_core::repository::{
    self, AuditRun, ReviewError, ReviewStatus, RunSummary, StoredFinding,
};
use audit_core::rules::POLICY_VERSION;
use serde::Serialize;
use tauri::State;

use crate::AppState;
use crate::db::Database;
use crate::views::{
    AppStatus, AuditRunView, BillLineView, BillView, FindingDetailView, FindingView, ReportRowView,
    ReviewEventView, RunSummaryView,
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

fn day_view(day: audit_core::workflow_store::DayRun) -> AuditRunView {
    let mut view = audit_view(day.run);
    view.workflow_run_id = Some(day.workflow_run_id);
    view.workflow_status = Some(day.status.as_str().to_string());
    view.workflow_version = Some(day.workflow_version);
    view
}

pub(crate) fn review_error(error: &ReviewError) -> CommandError {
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

#[tauri::command]
pub fn app_status(state: State<'_, AppState>) -> Result<AppStatus, CommandError> {
    let database = lock_database(&state)?;
    database
        .status()
        .map_err(|error| CommandError::database("Không đọc được trạng thái cơ sở dữ liệu", &error))
}

#[cfg(test)]
mod tests {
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
        let json = serde_json::to_value(&error).unwrap();
        assert_eq!(json["code"], "DATABASE_BUSY");
    }
}
