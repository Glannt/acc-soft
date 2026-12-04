use std::io::Write;

use audit_infrastructure::{apply_migrations, open_in_memory};
use import_engine::daily_summary::DailySummaryRow;
use import_engine::invoice_detail::{
    InvoiceLineRecord, InvoiceRecord, PaymentMethod, PaymentRecord,
};
use import_engine::persist::{
    FileType, SourceFile, describe_file, persist_daily_summary, persist_invoice_detail,
};
use import_engine::{PaymentMethod as SharedPaymentMethod, RecordType};

fn database() -> rusqlite::Connection {
    let mut conn = open_in_memory().unwrap();
    apply_migrations(&mut conn).unwrap();
    conn
}

fn daily_source() -> SourceFile {
    SourceFile {
        file_name: "daily-summary.xls".to_string(),
        file_type: FileType::DailySummary,
        file_hash: "hash".to_string(),
        file_size: 42,
        profile_version: None,
    }
}

fn invoice_source() -> SourceFile {
    SourceFile {
        file_name: "invoice-detail.xlsx".to_string(),
        file_type: FileType::InvoiceDetail,
        file_hash: "hash".to_string(),
        file_size: 42,
        profile_version: None,
    }
}

fn daily_row(document_code: &str) -> DailySummaryRow {
    DailySummaryRow {
        report_date: "2026-12-03".to_string(),
        payment_date: Some("2026-12-03".to_string()),
        generated_at: Some("2026-12-04T10:13:00.000+07:00".to_string()),
        branch_name: Some("KHO HÀNG MẪU".to_string()),
        record_type: RecordType::Invoice,
        payment_method: SharedPaymentMethod::All,
        document_code: Some(document_code.to_string()),
        document_count: None,
        quantity: Some("1".to_string()),
        gross_amount: Some(125_000),
        discount_amount: None,
        net_revenue_amount: Some(125_000),
        other_income_amount: None,
        vat_amount: None,
        rounding_amount: None,
        return_fee_amount: None,
        paid_amount: Some(125_000),
        debt_amount: None,
        customer_name: None,
        staff_name: None,
        document_time: None,
        source_sheet: "EndOfDayDocumentLC".to_string(),
        source_row: 79,
    }
}

#[test]
fn persists_daily_summary_rows_with_currency_and_completed_batch() {
    let mut conn = database();
    let rows = vec![
        daily_row("HD300383"),
        DailySummaryRow {
            gross_amount: None,
            ..daily_row("HD300384")
        },
    ];

    let result = persist_daily_summary(&mut conn, &daily_source(), &rows).unwrap();
    assert_eq!(result.row_count, 2);

    let (status, completed_at): (String, Option<String>) = conn
        .query_row(
            "SELECT status, completed_at FROM import_batch WHERE id = ?1",
            [&result.import_batch_id],
            |row| Ok((row.get(0)?, row.get(1)?)),
        )
        .unwrap();
    assert_eq!(status, "COMPLETED");
    assert!(completed_at.is_some());

    let (file_type, file_name): (String, String) = conn
        .query_row(
            "SELECT file_type, file_name FROM source_file WHERE id = ?1",
            [&result.source_file_id],
            |row| Ok((row.get(0)?, row.get(1)?)),
        )
        .unwrap();
    assert_eq!(file_type, "DAILY_SUMMARY");
    assert_eq!(file_name, "daily-summary.xls");

    let (gross, currency, paid, debt): (Option<i64>, Option<String>, Option<i64>, Option<i64>) =
        conn.query_row(
            "SELECT gross_amount, gross_amount_currency, paid_amount, debt_amount
             FROM daily_summary WHERE document_code = 'HD300383'",
            [],
            |row| Ok((row.get(0)?, row.get(1)?, row.get(2)?, row.get(3)?)),
        )
        .unwrap();
    assert_eq!(gross, Some(125_000));
    assert_eq!(currency.as_deref(), Some("VND"));
    assert_eq!(paid, Some(125_000));
    assert_eq!(debt, None);

    let missing_gross: Option<i64> = conn
        .query_row(
            "SELECT gross_amount FROM daily_summary WHERE document_code = 'HD300384'",
            [],
            |row| row.get(0),
        )
        .unwrap();
    assert_eq!(missing_gross, None);
}

fn line() -> InvoiceLineRecord {
    InvoiceLineRecord {
        product_barcode: Some("8930000000001".to_string()),
        product_code: Some("SP0001".to_string()),
        product_name: "Sản phẩm mẫu".to_string(),
        category_name: Some("Nhóm A".to_string()),
        brand_name: Some("Thương hiệu mẫu".to_string()),
        unit_name: Some("Hộp".to_string()),
        line_note: None,
        quantity: "2".to_string(),
        unit_price: Some(579_000),
        discount_percent: Some("5".to_string()),
        unit_discount: Some(28_950),
        net_unit_price: Some(550_050),
        line_total: Some(1_100_100),
        source_row: 2,
    }
}

fn invoice() -> InvoiceRecord {
    InvoiceRecord {
        invoice_code: "HD300383".to_string(),
        invoice_date: "2026-12-03T19:46:28.797+07:00".to_string(),
        source_created_at: None,
        source_updated_at: None,
        return_code: None,
        customer_code: Some("KH0001".to_string()),
        customer_name: Some("KHÁCH MẪU".to_string()),
        price_list: Some("Bảng giá chung".to_string()),
        seller_name: Some("NHÂN VIÊN MẪU".to_string()),
        creator_name: Some("SHOPEE".to_string()),
        note: None,
        status: Some("Hoàn thành".to_string()),
        gross_amount: Some(499_000),
        discount_amount: Some(0),
        other_income_amount: Some(0),
        payable_amount: Some(499_000),
        paid_amount: Some(499_000),
        debt_amount: Some(0),
        source_sheet: "DanhSachChiTietHoaDon".to_string(),
        source_row: 2,
        lines: vec![line()],
        payments: vec![PaymentRecord {
            payment_method: PaymentMethod::Cash,
            amount: 499_000,
            source_row: 2,
        }],
    }
}

#[test]
fn persists_invoice_graph_with_lines_and_payments() {
    let mut conn = database();

    let result = persist_invoice_detail(&mut conn, &invoice_source(), &[invoice()]).unwrap();
    assert_eq!(result.row_count, 1);

    let (invoice_code, customer_name, debt): (String, String, Option<i64>) = conn
        .query_row(
            "SELECT invoice_code, customer_name, debt_amount
             FROM invoice WHERE import_batch_id = ?1",
            [&result.import_batch_id],
            |row| Ok((row.get(0)?, row.get(1)?, row.get(2)?)),
        )
        .unwrap();
    assert_eq!(invoice_code, "HD300383");
    assert_eq!(customer_name, "KHÁCH MẪU");
    assert_eq!(debt, Some(0));

    let (product_name, quantity, discount_percent, unit_currency): (
        String,
        String,
        Option<String>,
        Option<String>,
    ) = conn
        .query_row(
            "SELECT product_name, quantity, discount_percent, unit_price_currency
             FROM invoice_line",
            [],
            |row| Ok((row.get(0)?, row.get(1)?, row.get(2)?, row.get(3)?)),
        )
        .unwrap();
    assert_eq!(product_name, "Sản phẩm mẫu");
    assert_eq!(quantity, "2");
    assert_eq!(discount_percent.as_deref(), Some("5"));
    assert_eq!(unit_currency.as_deref(), Some("VND"));

    let (method, amount, currency): (String, i64, String) = conn
        .query_row(
            "SELECT payment_method, amount, amount_currency FROM payment",
            [],
            |row| Ok((row.get(0)?, row.get(1)?, row.get(2)?)),
        )
        .unwrap();
    assert_eq!(method, "CASH");
    assert_eq!(amount, 499_000);
    assert_eq!(currency, "VND");
}

#[test]
fn describes_a_file_with_its_sha256_hash_and_size() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("sample.xlsx");
    let mut file = std::fs::File::create(&path).unwrap();
    file.write_all(b"abc").unwrap();

    let source = describe_file(&path, FileType::InvoiceDetail).unwrap();

    assert_eq!(source.file_name, "sample.xlsx");
    assert_eq!(source.file_type, FileType::InvoiceDetail);
    assert_eq!(source.file_size, 3);
    assert_eq!(
        source.file_hash,
        "ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad"
    );
}
