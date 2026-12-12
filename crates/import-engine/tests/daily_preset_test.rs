//! WF-072: the `KIOTVIET_DAILY_REPORT` preset read into the generic table
//! (CR-002 Q-2). Same anonymized layout as `daily_summary_test.rs`.
//! WF-087 (CR-004, WF-FR-016): only document rows become records; subtotal
//! and payment-group rows are listed apart; documents carry their group.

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
        text(30, 1, "Khác"),
        int(30, 12, 300_000),
        text(31, 1, "Khác"),
        text(33, 1, "HD900101"),
        int(33, 10, 1),
        int(33, 12, 300_000),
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
        // Return section: its total resets the group.
        text(90, 1, "Trả hàng: 1"),
        int(90, 12, -50_000),
        text(92, 1, "TH900301"),
        int(92, 10, 1),
        int(92, 12, -50_000),
    ])
    .unwrap()
}

fn preset(row_filter: Option<RowFilter>) -> SourceSchema {
    SourceSchema {
        name: "Báo cáo cuối ngày".into(),
        code: "BC".into(),
        sheet: SheetSelector::First,
        layout: Layout::KiotvietDailyReport,
        row_filter,
        columns: Vec::new(),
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
    assert!(preset(None).validate().is_ok());
    let filtered = preset(Some(RowFilter::PrefixIn {
        column: "document_code".into(),
        prefixes: vec!["HD".into()],
    }));
    assert!(filtered.validate().is_ok());
    let unknown = preset(Some(RowFilter::HasValue {
        column: "invoice_code".into(),
    }));
    let codes: Vec<&str> = unknown
        .validate()
        .unwrap_err()
        .iter()
        .map(|p| p.code)
        .collect();
    assert_eq!(codes, vec!["SCHEMA_FILTER_COLUMN_UNKNOWN"]);
    assert_eq!(preset(None).effective_columns().len(), 19);
}

#[test]
fn only_document_rows_become_records_with_their_place_in_the_file() {
    let table = read_table(&fixture(), "S", &preset(None));
    assert_eq!(table.header_row, Some(10));
    let codes: Vec<&str> = table
        .records
        .iter()
        .map(|r| r.cells["document_code"].raw.as_deref().unwrap())
        .collect();
    assert_eq!(codes, vec!["HD900101", "HD900201", "HD900202", "TH900301"]);

    let invoice = record(&table, "HD900201");
    assert_eq!(invoice.row, 80);
    assert_eq!(
        value(invoice, "record_type"),
        CellValue::Text("INVOICE".into())
    );
    assert_eq!(value(invoice, "quantity"), CellValue::Decimal("1".into()));
    assert_eq!(value(invoice, "gross_amount"), CellValue::Money(125_000));
    assert_eq!(invoice.cells["gross_amount"].column, "M");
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
fn subtotal_and_group_rows_are_listed_apart_with_their_rows() {
    let table = read_table(&fixture(), "S", &preset(None));
    let rows = |code: &str| -> Vec<u32> {
        table
            .issues
            .iter()
            .find(|i| i.code == code)
            .unwrap_or_else(|| panic!("no issue {code}"))
            .rows
            .clone()
    };
    // "Hóa đơn: 12" (its wrapped discount line is part of it) and "Trả hàng: 1".
    assert_eq!(rows("ROW_EXCLUDED_SECTION_TOTAL"), vec![12, 91]);
    // Both "Khác" rows and "TM".
    assert_eq!(rows("ROW_EXCLUDED_PAYMENT_GROUP"), vec![31, 32, 77]);
    for issue in table
        .issues
        .iter()
        .filter(|i| i.code.starts_with("ROW_EXCLUDED"))
    {
        assert!(!issue.blocking, "{}", issue.code);
        assert!(!issue.message.contains("Khác") && !issue.message.contains("TM"));
    }
    assert!(table.is_usable());
}

#[test]
fn each_document_carries_the_payment_group_it_sits_under() {
    let table = read_table(&fixture(), "S", &preset(None));
    let group = |code: &str| value(record(&table, code), "payment_group");
    assert_eq!(group("HD900101"), CellValue::Text("Khác".into()));
    assert_eq!(group("HD900201"), CellValue::Text("TM".into()));
    assert_eq!(group("HD900202"), CellValue::Text("TM".into()));
    // The group cell points at the group heading row (1-based) in column B.
    let cell = &record(&table, "HD900201").cells["payment_group"];
    assert_eq!((cell.column.as_str(), cell.row), ("B", Some(77)));
    // CR-028: the payment method is that heading, not "ALL", and the heading's
    // Excel row is a column of its own.
    let method = |code: &str| value(record(&table, code), "payment_method");
    assert_eq!(method("HD900101"), CellValue::Text("Khác".into()));
    assert_eq!(method("HD900201"), CellValue::Text("TM".into()));
    assert_eq!(
        value(record(&table, "HD900201"), "payment_group_row"),
        CellValue::Text("77".into())
    );
    assert_eq!(method("TH900301"), CellValue::Missing);
    assert_eq!(
        value(record(&table, "TH900301"), "payment_group_row"),
        CellValue::Missing
    );
    // The return total reset the group and no group heading followed.
    assert_eq!(group("TH900301"), CellValue::Missing);
    let unknown = table
        .issues
        .iter()
        .find(|i| i.code == "PAYMENT_GROUP_UNKNOWN")
        .expect("reported");
    assert_eq!(unknown.rows, vec![93]);
    assert!(!unknown.blocking);
}

#[test]
fn an_amount_that_is_not_whole_vnd_is_invalid_not_zero() {
    let table = read_table(&fixture(), "S", &preset(None));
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
    let table = read_table(&fixture(), "S", &preset(Some(filter)));
    assert_eq!(table.records.len(), 3);
    assert_eq!(table.filtered_rows, 1);
    let filtered = table
        .issues
        .iter()
        .find(|i| i.code == "ROW_FILTERED")
        .expect("WF-088: positions reported");
    assert_eq!(filtered.rows.len(), table.filtered_rows);
    assert!(
        table
            .records
            .iter()
            .all(|r| !filtered.rows.contains(&r.row))
    );
}

#[test]
fn a_sheet_that_is_not_an_end_of_day_report_is_refused() {
    let range = Range::from_sparse(vec![text(0, 0, "Mã hóa đơn"), text(1, 0, "HD1")]).unwrap();
    let table = read_table(&range, "S", &preset(None));
    assert_eq!(table.issues[0].code, "PRESET_NOT_RECOGNIZED");
    assert!(!table.is_usable());
    assert_eq!(table.records.len(), 0);
}

// Real export (gitignored, skipped in CI). Compares counts only; no values.
#[test]
fn the_real_report_gives_one_record_per_document_row_without_invalid_amounts() {
    let path = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../samples/local/BAO CAO CUOI NGAY 3.12.26.xls");
    if !path.exists() {
        eprintln!("skipping: real sample not present");
        return;
    }
    let (sheet, range) = import_engine::workbook::read_sheet(&path, &SheetSelector::First).unwrap();
    let parsed = import_engine::daily_summary::parse_range(&range, &sheet).unwrap();
    let table = read_table(&range, &sheet, &preset(None));
    assert!(table.is_usable());
    let documents: Vec<_> = parsed
        .iter()
        .filter(|row| {
            row.document_code
                .as_deref()
                .is_some_and(import_engine::daily_summary::is_document_detail)
        })
        .collect();
    assert_eq!(table.records.len(), documents.len());
    let hd = table
        .records
        .iter()
        .filter(|r| {
            r.cells["document_code"]
                .raw
                .as_deref()
                .unwrap_or("")
                .starts_with("HD")
        })
        .count();
    assert_eq!(hd, 303);
    let codes: Vec<&str> = table
        .issues
        .iter()
        .map(|i| i.code)
        .filter(|code| !code.starts_with("ROW_EXCLUDED"))
        .collect();
    assert!(codes.is_empty(), "issue codes: {codes:?}");
    let excluded: usize = table
        .issues
        .iter()
        .filter(|i| i.code.starts_with("ROW_EXCLUDED"))
        .map(|i| i.rows.len())
        .sum();
    assert_eq!(excluded + documents.len(), parsed.len());
    assert!(
        table
            .records
            .iter()
            .all(|r| matches!(r.cells["payment_group"].value, CellValue::Text(_))),
        "every document of the real report sits under a group"
    );
    for (record, row) in table.records.iter().zip(documents) {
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
