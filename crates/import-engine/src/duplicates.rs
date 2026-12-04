//! Repeated-import detection against the ledger (DATA-011, AGENTS.md §6).
//!
//! Only completed batches count. Identical content is an error because a
//! second copy would double every amount. Everything else that merely looks
//! repeated is a warning: no duplicate-key rule is approved yet, so nothing
//! is merged or dropped and both copies stay as evidence.

use std::collections::HashSet;

use rusqlite::{Connection, OptionalExtension, params};

use crate::invoice_detail::InvoiceRecord;
use crate::persist::SourceFile;
use crate::validation::{IssueCode, Severity, ValidationReport, dmy, dmy_hm};

/// How many repeated invoice codes a warning spells out.
const CODES_IN_MESSAGE: usize = 5;

/// Adds file-level duplicate findings to `report`.
///
/// Returns `true` when the same content was already imported, in which case
/// the caller should not add further, redundant findings.
///
/// # Errors
///
/// Returns a database error when the ledger cannot be queried.
pub fn check_file(
    conn: &Connection,
    report: &mut ValidationReport,
    source: &SourceFile,
    period: (Option<&str>, Option<&str>),
) -> rusqlite::Result<bool> {
    let same_content: Option<(String, String, String)> = conn
        .query_row(
            "SELECT file.file_name, file.imported_at, batch.id
             FROM source_file file
             JOIN import_batch batch ON batch.id = file.import_batch_id
             WHERE file.file_hash = ?1 AND batch.status = 'COMPLETED'
             ORDER BY file.imported_at
             LIMIT 1",
            [&source.file_hash],
            |row| Ok((row.get(0)?, row.get(1)?, row.get(2)?)),
        )
        .optional()?;

    if let Some((file_name, imported_at, batch_id)) = same_content {
        report.push(
            Severity::Error,
            IssueCode::DuplicateFile,
            None,
            None,
            format!(
                "Nội dung tệp này đã được nhập lúc {} (tệp “{file_name}”, lô {}). \
                 Nhập lại sẽ tạo dữ liệu trùng.",
                dmy_hm(&imported_at),
                short_id(&batch_id)
            ),
        );
        return Ok(true);
    }

    let same_name: Option<String> = conn
        .query_row(
            "SELECT file.imported_at
             FROM source_file file
             JOIN import_batch batch ON batch.id = file.import_batch_id
             WHERE file.file_name = ?1 AND file.file_hash <> ?2
               AND batch.status = 'COMPLETED'
             ORDER BY file.imported_at DESC
             LIMIT 1",
            params![source.file_name, source.file_hash],
            |row| row.get(0),
        )
        .optional()?;

    if let Some(imported_at) = same_name {
        report.push(
            Severity::Warning,
            IssueCode::FileNameReused,
            None,
            None,
            format!(
                "Một tệp cùng tên “{}” nhưng nội dung khác đã được nhập lúc {}. \
                 Kiểm tra xem đây có phải bản xuất lại của cùng dữ liệu không.",
                source.file_name,
                dmy_hm(&imported_at)
            ),
        );
    }

    if let (Some(from), Some(to)) = period {
        let overlapping: Option<(String, Option<String>, Option<String>)> = conn
            .query_row(
                "SELECT file.file_name, batch.period_from, batch.period_to
                 FROM import_batch batch
                 JOIN source_file file ON file.import_batch_id = batch.id
                 WHERE file.file_type = ?1 AND batch.status = 'COMPLETED'
                   AND batch.period_from <= ?3 AND batch.period_to >= ?2
                 ORDER BY batch.created_at
                 LIMIT 1",
                params![source.file_type.as_str(), from, to],
                |row| Ok((row.get(0)?, row.get(1)?, row.get(2)?)),
            )
            .optional()?;

        if let Some((file_name, existing_from, existing_to)) = overlapping {
            report.push(
                Severity::Warning,
                IssueCode::PeriodAlreadyImported,
                None,
                None,
                format!(
                    "Sổ đã có dữ liệu cùng loại cho {} từ tệp “{file_name}”. Nhập tiếp sẽ có \
                     hai lô cho cùng kỳ; cần kế toán xác định lô nào dùng để đối chiếu.",
                    period_label(existing_from.as_deref(), existing_to.as_deref())
                ),
            );
        }
    }

    Ok(false)
}

/// Warns about invoice codes of this file that already exist in the ledger.
///
/// # Errors
///
/// Returns a database error when the ledger cannot be queried.
pub fn check_invoice_codes(
    conn: &Connection,
    report: &mut ValidationReport,
    invoices: &[InvoiceRecord],
) -> rusqlite::Result<()> {
    let mut statement = conn.prepare(
        "SELECT EXISTS (
             SELECT 1 FROM invoice
             JOIN import_batch batch ON batch.id = invoice.import_batch_id
             WHERE invoice.invoice_code = ?1 AND batch.status = 'COMPLETED'
         )",
    )?;

    let mut checked = HashSet::new();
    let mut repeated: Vec<&InvoiceRecord> = Vec::new();
    for invoice in invoices {
        if !checked.insert(invoice.invoice_code.as_str()) {
            continue;
        }
        let exists: bool = statement.query_row([&invoice.invoice_code], |row| row.get(0))?;
        if exists {
            repeated.push(invoice);
        }
    }

    repeated.sort_by_key(|invoice| invoice.source_row);
    let Some(first_row) = repeated.first().map(|invoice| invoice.source_row) else {
        return Ok(());
    };
    let examples: Vec<&str> = repeated
        .iter()
        .take(CODES_IN_MESSAGE)
        .map(|invoice| invoice.invoice_code.as_str())
        .collect();
    let more = repeated.len().saturating_sub(CODES_IN_MESSAGE);
    let tail = if more > 0 {
        format!(" và {more} mã khác")
    } else {
        String::new()
    };

    report.push(
        Severity::Warning,
        IssueCode::InvoiceCodeAlreadyImported,
        Some(first_row),
        Some("Mã hóa đơn"),
        format!(
            "{} mã hóa đơn đã có trong sổ từ lần nhập trước ({}{tail}). Chưa có quy tắc \
             nhận diện trùng được duyệt: nếu nhập tiếp, cả hai bản đều được giữ để kế toán \
             xem lại.",
            repeated.len(),
            examples.join(", ")
        ),
    );
    Ok(())
}

fn period_label(from: Option<&str>, to: Option<&str>) -> String {
    match (from, to) {
        (Some(from), Some(to)) if from == to => format!("ngày {}", dmy(from)),
        (Some(from), Some(to)) => format!("kỳ {} – {}", dmy(from), dmy(to)),
        _ => "cùng kỳ".to_string(),
    }
}

fn short_id(id: &str) -> &str {
    id.get(..8).unwrap_or(id)
}
