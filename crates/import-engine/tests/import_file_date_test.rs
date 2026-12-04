//! Both importers map the `d.m.yy` date in the file name to the business day
//! and refuse a workbook whose content belongs to another day.

use std::path::{Path, PathBuf};

use audit_infrastructure::{apply_migrations, open_in_memory};
use import_engine::ImportError;
use import_engine::invoice_detail::InvoiceRecord;
use import_engine::persist::{
    FileType, PersistError, SourceFile, check_file_date, import_daily_summary,
    import_invoice_detail, persist_invoice_detail,
};
use import_engine::validation::IssueCode;
use import_engine::{daily_summary, invoice_detail};

fn database() -> rusqlite::Connection {
    let mut conn = open_in_memory().unwrap();
    apply_migrations(&mut conn).unwrap();
    conn
}

fn invoice(code: &str, invoice_date: &str) -> InvoiceRecord {
    InvoiceRecord {
        invoice_code: code.to_string(),
        invoice_date: invoice_date.to_string(),
        source_created_at: None,
        source_updated_at: None,
        return_code: None,
        customer_code: None,
        customer_name: None,
        price_list: None,
        seller_name: None,
        creator_name: None,
        note: None,
        status: None,
        gross_amount: None,
        discount_amount: None,
        other_income_amount: None,
        payable_amount: None,
        paid_amount: None,
        debt_amount: None,
        source_sheet: "Sheet1".to_string(),
        source_row: 2,
        lines: Vec::new(),
        payments: Vec::new(),
    }
}

#[test]
fn file_date_matches_the_daily_report_date() {
    let date = check_file_date("BAO CAO CUOI NGAY 3.12.26.xls", ["2026-12-03"]).unwrap();
    assert_eq!(date.as_deref(), Some("2026-12-03"));
}

#[test]
fn early_morning_invoices_belong_to_the_vietnam_day_not_the_utc_day() {
    // 00:30 in Vietnam is still 2 December in UTC; it must count as 3 December.
    let date = check_file_date(
        "HOA DON NGAY 3.12.26.xlsx",
        [
            "2026-12-03T00:30:00.000+07:00",
            "2026-12-03T23:59:59.999+07:00",
        ],
    )
    .unwrap();
    assert_eq!(date.as_deref(), Some("2026-12-03"));
}

#[test]
fn content_from_another_day_is_rejected() {
    let error = check_file_date("BAO CAO CUOI NGAY 4.12.26.xls", ["2026-12-03"]).unwrap_err();
    match error {
        ImportError::FileDateMismatch {
            file_date,
            content_date,
        } => {
            assert_eq!(file_date, "2026-12-04");
            assert_eq!(content_date, "2026-12-03");
        }
        other => panic!("unexpected error: {other:?}"),
    }
}

#[test]
fn a_name_without_a_date_is_not_checked() {
    assert_eq!(
        check_file_date("daily-summary.xls", ["2026-12-03"]).unwrap(),
        None
    );
}

#[test]
fn invoice_batch_period_is_the_vietnam_business_date() {
    let mut conn = database();
    let source = SourceFile {
        file_name: "HOA DON NGAY 3.12.26.xlsx".to_string(),
        file_type: FileType::InvoiceDetail,
        file_hash: "hash".to_string(),
        file_size: 1,
        profile_version: None,
    };
    let invoices = vec![
        invoice("HD1", "2026-12-03T00:30:00.000+07:00"),
        invoice("HD2", "2026-12-03T19:46:28.797+07:00"),
    ];

    let result = persist_invoice_detail(&mut conn, &source, &invoices).unwrap();
    assert_eq!(result.period_from.as_deref(), Some("2026-12-03"));
    assert_eq!(result.period_to.as_deref(), Some("2026-12-03"));

    let (from, to): (String, String) = conn
        .query_row(
            "SELECT period_from, period_to FROM import_batch WHERE id = ?1",
            [&result.import_batch_id],
            |row| Ok((row.get(0)?, row.get(1)?)),
        )
        .unwrap();
    assert_eq!((from.as_str(), to.as_str()), ("2026-12-03", "2026-12-03"));

    // The invoice timestamp itself keeps its full UTC+7 value.
    let stored: String = conn
        .query_row(
            "SELECT invoice_date FROM invoice WHERE invoice_code = 'HD1'",
            [],
            |row| row.get(0),
        )
        .unwrap();
    assert_eq!(stored, "2026-12-03T00:30:00.000+07:00");
}

// ---------------------------------------------------------------------------
// Real `KiotViet` exports. They live in `samples/local/` (gitignored), so these
// checks run on a developer machine and are skipped elsewhere.
// ---------------------------------------------------------------------------

fn sample(name: &str) -> Option<PathBuf> {
    let path = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../samples/local")
        .join(name);
    if path.exists() {
        Some(path)
    } else {
        eprintln!("skipping: sample {name} not present");
        None
    }
}

fn batch_count(conn: &rusqlite::Connection) -> i64 {
    conn.query_row("SELECT COUNT(*) FROM import_batch", [], |row| row.get(0))
        .unwrap()
}

#[test]
fn imports_the_real_daily_report_for_3_12_26() {
    let Some(path) = sample("BAO CAO CUOI NGAY 3.12.26.xls") else {
        return;
    };
    let mut conn = database();
    let result = import_daily_summary(&mut conn, &path).unwrap();

    assert_eq!(result.file_date.as_deref(), Some("2026-12-03"));
    assert_eq!(result.period_from.as_deref(), Some("2026-12-03"));
    assert_eq!(result.period_to.as_deref(), Some("2026-12-03"));
    assert!(result.row_count > 0);
}

#[test]
fn imports_the_real_invoice_detail_for_3_12_26() {
    let Some(path) = sample("HOA DON NGAY 3.12.26.xlsx") else {
        return;
    };
    let mut conn = database();
    let result = import_invoice_detail(&mut conn, &path).unwrap();

    assert_eq!(result.file_date.as_deref(), Some("2026-12-03"));
    assert_eq!(result.period_from.as_deref(), Some("2026-12-03"));
    assert_eq!(result.period_to.as_deref(), Some("2026-12-03"));

    let offsets: i64 = conn
        .query_row(
            "SELECT COUNT(*) FROM invoice WHERE invoice_date NOT LIKE '%+07:00'",
            [],
            |row| row.get(0),
        )
        .unwrap();
    assert_eq!(offsets, 0, "every invoice timestamp must be UTC+7");
}

#[test]
fn a_real_report_renamed_to_another_day_is_rejected_without_writing() {
    let Some(path) = sample("BAO CAO CUOI NGAY 3.12.26.xls") else {
        return;
    };
    let dir = tempfile::tempdir().unwrap();
    let renamed = dir.path().join("BAO CAO CUOI NGAY 4.12.26.xls");
    std::fs::copy(&path, &renamed).unwrap();

    let mut conn = database();
    let error = import_daily_summary(&mut conn, &renamed).unwrap_err();
    let PersistError::Validation(report) = error else {
        panic!("unexpected error: {error:?}");
    };
    assert!(
        report
            .issues
            .iter()
            .any(|issue| issue.code == IssueCode::FileDateMismatch),
        "{:#?}",
        report.issues
    );
    assert_eq!(batch_count(&conn), 0);
}

#[test]
fn the_real_3_12_26_workbooks_validate_without_errors() {
    for (name, report) in [
        (
            "BAO CAO CUOI NGAY 3.12.26.xls",
            sample("BAO CAO CUOI NGAY 3.12.26.xls").map(|p| daily_summary::validate_file(&p)),
        ),
        (
            "HOA DON NGAY 3.12.26.xlsx",
            sample("HOA DON NGAY 3.12.26.xlsx").map(|p| invoice_detail::validate_file(&p)),
        ),
    ] {
        let Some(report) = report else { continue };
        assert_eq!(report.error_count(), 0, "{name}: {:#?}", report.issues);
        assert!(report.data_rows > 0, "{name}");
        eprintln!(
            "{name}: data_rows={} blank_rows={} warnings={}",
            report.data_rows,
            report.blank_rows,
            report.warning_count()
        );
    }
}
