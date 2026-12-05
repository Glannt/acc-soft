//! WF-072: the `KIOTVIET_DAILY_REPORT` preset read into the generic table
//! (CR-002 Q-2). Same anonymized layout as `daily_summary_test.rs`.

use calamine::{Cell, Data, Range};
use import_engine::source_schema::{Layout, RowFilter, SheetSelector, SourceSchema};
use import_engine::source_table::{CellValue, SourceTable, TableRecord, read_table};

fn text(row: u32, col: u32, value: &str) -> Cell<Data> {
    Cell::new((row, col), Data::String(value.to_string()))
}

fn int(row: u32, col: u32, value: i64) -> Cell<Data> {
    Cell::new((row, col), Data::Int(value))
}

fn fixture() -> Range<Data> {
    Range::from_sparse(vec![
        text(1, 1, "Ngày lập: 04/12/2026 10:13"),
        text(4, 1, "Ngày bán:  03/12/2026"),
        text(9, 1, "Mã chứng từ"),
        // Invoice subtotal; its discount is wrapped onto the next line.
        text(11, 1, "Hóa đơn: 12"),
        int(11, 7, 24),
        int(11, 12, 9_000_000),
        int(11, 15, 8_950_000),
        int(12, 13, -50_000),
        text(76, 1, "TM"),
        int(76, 8, 9),
        int(76, 12, 5_000_000),
        text(79, 1, "HD900201"),
        int(79, 10, 1),
        int(79, 12, 125_000),
        int(79, 15, 125_000),
        // A detail row with an amount that is not a whole number.
        text(80, 1, "HD900202"),
        int(80, 10, 1),
        text(80, 12, "12,5"),
    ])
    .unwrap()
}

fn preset(row_filter: Option<RowFilter>, group_key: Vec<String>) -> SourceSchema {
    SourceSchema {
        name: "Báo cáo cuối ngày".into(),
        code: "BC".into(),
        sheet: SheetSelector::First,
        layout: Layout::KiotvietDailyReport,
        row_filter,
        columns: Vec::new(),
        group_key,
    }
}

fn record<'a>(table: &'a SourceTable, code: &str) -> &'a TableRecord {
    table
        .records
        .iter()
        .find(|r| r.cells["document_code"].raw.as_deref() == Some(code))
        .unwrap_or_else(|| panic!("no record {code}"))
}

fn value(record: &TableRecord, key: &str) -> CellValue {
    record.cells[key].value.clone()
}

#[test]
fn the_preset_schema_validates_with_its_fixed_keys() {
    assert!(preset(None, Vec::new()).validate().is_ok());
    let filtered = preset(
        Some(RowFilter::PrefixIn {
            column: "document_code".into(),
            prefixes: vec!["HD".into()],
        }),
        vec!["document_code".into()],
    );
    assert!(filtered.validate().is_ok());
    let unknown = preset(None, vec!["invoice_code".into()]);
    let codes: Vec<&str> = unknown
        .validate()
        .unwrap_err()
        .iter()
        .map(|p| p.code)
        .collect();
    assert_eq!(codes, vec!["SCHEMA_GROUP_KEY_UNKNOWN"]);
    assert_eq!(preset(None, Vec::new()).effective_columns().len(), 17);
}

#[test]
fn every_report_row_becomes_one_record_with_its_place_in_the_file() {
    let table = read_table(&fixture(), "S", &preset(None, Vec::new()));
    assert_eq!(table.header_row, Some(10));
    assert_eq!(table.records.len(), 4);

    let subtotal = record(&table, "Hóa đơn: 12");
    assert_eq!(subtotal.row, 12);
    assert_eq!(
        value(subtotal, "record_type"),
        CellValue::Text("INVOICE".into())
    );
    assert_eq!(
        value(subtotal, "document_count"),
        CellValue::Decimal("12".into())
    );
    assert_eq!(value(subtotal, "quantity"), CellValue::Decimal("24".into()));
    assert_eq!(value(subtotal, "gross_amount"), CellValue::Money(9_000_000));
    assert_eq!(subtotal.cells["gross_amount"].column, "M");
    assert_eq!(subtotal.cells["gross_amount"].row, None);
    // The wrapped discount keeps its own row.
    assert_eq!(
        value(subtotal, "discount_amount"),
        CellValue::Money(-50_000)
    );
    assert_eq!(subtotal.cells["discount_amount"].row, Some(13));
    // Subtotal rows have no document time even though the column is shared.
    assert_eq!(value(subtotal, "document_time"), CellValue::Missing);

    let cash = record(&table, "TM");
    assert_eq!(
        value(cash, "record_type"),
        CellValue::Text("PAYMENT_METHOD".into())
    );
    assert_eq!(
        value(cash, "payment_method"),
        CellValue::Text("CASH".into())
    );

    let invoice = record(&table, "HD900201");
    assert_eq!(value(invoice, "quantity"), CellValue::Decimal("1".into()));
    assert_eq!(
        value(invoice, "net_revenue_amount"),
        CellValue::Money(125_000)
    );
    assert_eq!(
        value(invoice, "debt_amount"),
        CellValue::Missing,
        "missing stays missing"
    );
}

#[test]
fn an_amount_that_is_not_whole_vnd_is_invalid_not_zero() {
    let table = read_table(&fixture(), "S", &preset(None, Vec::new()));
    let row = record(&table, "HD900202");
    assert_eq!(
        value(row, "gross_amount"),
        CellValue::Invalid("MONEY_NOT_A_NUMBER")
    );
    let found = table
        .issues
        .iter()
        .find(|i| i.code == "MONEY_NOT_A_NUMBER")
        .expect("reported");
    assert_eq!(found.rows, vec![81]);
    assert!(
        !found.message.contains("12,5"),
        "issues carry no cell values"
    );
    assert!(table.is_usable());
}

#[test]
fn the_row_filter_applies_to_preset_records() {
    let filter = RowFilter::PrefixIn {
        column: "document_code".into(),
        prefixes: vec!["HD".into()],
    };
    let table = read_table(&fixture(), "S", &preset(Some(filter), Vec::new()));
    assert_eq!(table.records.len(), 2);
    assert_eq!(table.filtered_rows, 2);
}

#[test]
fn a_sheet_that_is_not_an_end_of_day_report_is_refused() {
    let range = Range::from_sparse(vec![text(0, 0, "Mã hóa đơn"), text(1, 0, "HD1")]).unwrap();
    let table = read_table(&range, "S", &preset(None, Vec::new()));
    assert_eq!(table.issues[0].code, "PRESET_NOT_RECOGNIZED");
    assert!(!table.is_usable());
    assert_eq!(table.records.len(), 0);
}

// Real export (gitignored, skipped in CI). Compares counts only; no values.
#[test]
fn the_real_report_gives_one_record_per_parsed_row_without_invalid_amounts() {
    let path = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../samples/local/BAO CAO CUOI NGAY 3.12.26.xls");
    if !path.exists() {
        eprintln!("skipping: real sample not present");
        return;
    }
    let (sheet, range) = import_engine::workbook::read_sheet(&path, &SheetSelector::First).unwrap();
    let parsed = import_engine::daily_summary::parse_range(&range, &sheet).unwrap();
    let table = read_table(&range, &sheet, &preset(None, Vec::new()));
    assert!(table.is_usable());
    assert_eq!(table.records.len(), parsed.len());
    let codes: Vec<&str> = table.issues.iter().map(|i| i.code).collect();
    assert!(codes.is_empty(), "issue codes: {codes:?}");
    for (record, row) in table.records.iter().zip(&parsed) {
        assert_eq!(i64::from(record.row), row.source_row);
        let money = |key: &str| match record.cells[key].value {
            CellValue::Money(v) => Some(v),
            _ => None,
        };
        assert!(
            money("gross_amount") == row.gross_amount,
            "gross_amount differs at row {}",
            record.row
        );
        assert!(
            money("discount_amount") == row.discount_amount,
            "discount_amount differs at row {}",
            record.row
        );
        assert!(
            money("paid_amount") == row.paid_amount,
            "paid_amount differs at row {}",
            record.row
        );
    }
}
