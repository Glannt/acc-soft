//! Tauri commands exposed to the React shell.

use std::path::{Path, PathBuf};
use std::sync::MutexGuard;

use import_engine::ImportError;
use import_engine::persist::{self, ImportResult, PersistError};
use import_engine::time::now_vietnam_iso;
use rusqlite::params;
use tauri::State;

use crate::AppState;
use crate::db::Database;
use crate::views::{
    AppStatus, DailySummaryRowView, ImportBatchView, ImportOutcome, InvoiceRowView,
};

fn lock_database<'a>(state: &'a State<'_, AppState>) -> Result<MutexGuard<'a, Database>, String> {
    state
        .database
        .lock()
        .map_err(|_| "Cơ sở dữ liệu đang bận. Vui lòng thử lại.".to_string())
}

fn file_name(path: &Path) -> String {
    path.file_name().map_or_else(
        || path.display().to_string(),
        |name| name.to_string_lossy().into_owned(),
    )
}

fn import_error(error: &PersistError) -> String {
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
pub fn app_status(state: State<'_, AppState>) -> Result<AppStatus, String> {
    let database = lock_database(&state)?;
    database
        .status()
        .map_err(|error| format!("Không đọc được trạng thái cơ sở dữ liệu: {error}"))
}

#[tauri::command]
pub fn import_daily_summary(
    path: String,
    state: State<'_, AppState>,
) -> Result<ImportOutcome, String> {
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
) -> Result<ImportOutcome, String> {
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
) -> Result<Vec<DailySummaryRowView>, String> {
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
        .map_err(|error| format!("Không đọc được bảng tổng hợp: {error}"))?;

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
        .map_err(|error| format!("Không đọc được bảng tổng hợp: {error}"))?;

    rows.collect::<rusqlite::Result<Vec<_>>>()
        .map_err(|error| format!("Không đọc được bảng tổng hợp: {error}"))
}

#[tauri::command]
pub fn list_invoices(
    query: Option<String>,
    limit: Option<i64>,
    offset: Option<i64>,
    state: State<'_, AppState>,
) -> Result<Vec<InvoiceRowView>, String> {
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
        .map_err(|error| format!("Không đọc được danh sách hóa đơn: {error}"))?;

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
        .map_err(|error| format!("Không đọc được danh sách hóa đơn: {error}"))?;

    rows.collect::<rusqlite::Result<Vec<_>>>()
        .map_err(|error| format!("Không đọc được danh sách hóa đơn: {error}"))
}

#[tauri::command]
pub fn list_import_batches(state: State<'_, AppState>) -> Result<Vec<ImportBatchView>, String> {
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
        .map_err(|error| format!("Không đọc được lịch sử nhập: {error}"))?;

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
        .map_err(|error| format!("Không đọc được lịch sử nhập: {error}"))?;

    rows.collect::<rusqlite::Result<Vec<_>>>()
        .map_err(|error| format!("Không đọc được lịch sử nhập: {error}"))
}

#[cfg(test)]
mod tests {
    use std::path::Path;

    use import_engine::persist::ImportResult;

    use import_engine::ImportError;
    use import_engine::persist::PersistError;

    use super::{import_error, outcome_from};

    #[test]
    fn a_date_mismatch_is_explained_in_vietnamese_with_dd_mm_yyyy_dates() {
        let error = PersistError::Import(ImportError::FileDateMismatch {
            file_date: "2026-12-04".to_string(),
            content_date: "2026-12-03".to_string(),
        });

        assert_eq!(
            import_error(&error),
            "Không thể nhập tệp: ngày trên tên tệp (04/12/2026) không khớp ngày trong tệp \
             (03/12/2026). Hãy kiểm tra lại đã chọn đúng tệp của ngày cần nhập."
        );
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
