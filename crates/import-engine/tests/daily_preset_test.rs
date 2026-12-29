//! WF-072: the `KIOTVIET_DAILY_REPORT` preset read into the generic table
//! (CR-002 Q-2). Same anonymized layout as `daily_summary_test.rs`.
//! WF-087 (CR-004, WF-FR-016): only document rows become records; subtotal
//! and payment-group rows are listed apart; documents carry their group.

use calamine::{Cell, Data, Range};
use import_engine::source_schema::{
    Layout, RowFilter, RowGroup, SALE_DATE, Section, SheetSelector, SourceSchema, TableSpec,
    TotalKind, default_daily_tables,
};
use import_engine::source_table::{
    CellValue, NamedTable, SourceRow, SourceTable, TableRecord, read_table, read_tables,
};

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
        tables: None,
        payment_methods: None,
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
    assert_eq!(preset(None).effective_columns().len(), 20);
}

/// CR-046 §3.2: every document and total row says the report's day, and where
/// it is written.
#[test]
fn every_row_carries_the_sale_date_of_the_report() {
    for table in read_tables(&fixture(), "S", &preset(None)) {
        assert!(table.columns.iter().any(|c| c.key == SALE_DATE));
        assert_ne!(table.table.records.len(), 0);
        for record in &table.table.records {
            let cell = &record.cells[SALE_DATE];
            let CellValue::DateTime(day) = cell.value else {
                panic!("{:?}", cell.value);
            };
            assert_eq!(day.to_string(), "2026-12-03 00:00:00");
            assert_eq!(cell.raw.as_deref(), Some("03/12/2026"));
            assert_eq!((cell.column.as_str(), cell.row), ("B", Some(5.into())));
        }
    }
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

fn issue_rows(table: &SourceTable, code: &str) -> Vec<SourceRow> {
    table
        .issues
        .iter()
        .find(|i| i.code == code)
        .map(|i| i.rows.clone())
        .unwrap_or_default()
}

fn rows_of(table: &NamedTable) -> Vec<u32> {
    table.table.records.iter().map(|r| r.row.row).collect()
}

fn text_of(record: &TableRecord, key: &str) -> Option<String> {
    match &record.cells[key].value {
        CellValue::Text(text) => Some(text.clone()),
        _ => None,
    }
}

#[test]
fn subtotal_and_group_rows_go_to_the_default_total_tables() {
    // CR-038 §3.1: totals become tables; only the label-only heading is listed.
    let tables = read_tables(&fixture(), "S", &preset(None));
    let keys: Vec<&str> = tables.iter().map(|t| t.key.as_str()).collect();
    assert_eq!(
        keys,
        [
            "documents",
            "section_totals",
            "payment_totals",
            "return_payment_totals"
        ]
    );
    let documents = &tables[0].table;
    assert_eq!(
        issue_rows(documents, "ROW_EXCLUDED_SECTION_TOTAL"),
        Vec::<u32>::new()
    );
    assert_eq!(
        issue_rows(documents, "ROW_EXCLUDED_PAYMENT_GROUP"),
        vec![32]
    );
    assert!(documents.issues.iter().any(|i| i.code == "PRESET_LAYOUT"));

    // "Hóa đơn: 12" with its discount from the wrapped line below.
    assert_eq!(rows_of(&tables[1]), vec![12]);
    let section = &tables[1].table.records[0];
    assert_eq!(
        text_of(section, "record_type").as_deref(),
        Some("SECTION_TOTAL")
    );
    assert_eq!(text_of(section, "section").as_deref(), Some("Hóa đơn"));
    assert_eq!(
        section.cells["gross_amount"].value,
        CellValue::Money(9_000_000)
    );
    assert_eq!(
        section.cells["discount_amount"].value,
        CellValue::Money(-50_000)
    );
    assert_eq!(section.cells["discount_amount"].row, Some(13.into()));
    assert_eq!(
        section.cells["document_count"].value,
        CellValue::Decimal("12".into())
    );

    // "Khác" (with numbers) and "TM" are methods of the invoice part.
    assert_eq!(rows_of(&tables[2]), vec![31, 77]);
    let methods: Vec<_> = tables[2]
        .table
        .records
        .iter()
        .map(|r| (text_of(r, "record_type"), text_of(r, "payment_method")))
        .collect();
    assert_eq!(
        methods,
        [
            (Some("PAYMENT_METHOD".into()), Some("Khác".into())),
            (Some("PAYMENT_METHOD".into()), Some("TM".into()))
        ]
    );
    // "Trả hàng: 1" opens the return part.
    assert_eq!(rows_of(&tables[3]), vec![91]);
    assert_eq!(
        text_of(&tables[3].table.records[0], "section").as_deref(),
        Some("Trả hàng")
    );
    assert!(tables.iter().all(|t| t.table.is_usable()));
    // The first table is still what read_table gives.
    assert_eq!(read_table(&fixture(), "S", &preset(None)), tables[0].table);
}

#[test]
fn the_user_merges_splits_and_turns_off_tables() {
    // CR-038 Q-38.1: one table of every total, section totals of the return
    // part left out, documents off, a column off.
    let all = |kind| [Section::Invoice, Section::Return].map(|section| RowGroup { kind, section });
    let mut rows: Vec<RowGroup> = Vec::new();
    rows.extend(all(TotalKind::PaymentMethod));
    rows.extend(all(TotalKind::PaymentAccount));
    rows.push(RowGroup {
        kind: TotalKind::SectionTotal,
        section: Section::Invoice,
    });
    let mut schema = preset(None);
    let mut documents = default_daily_tables().remove(0);
    documents.enabled = false;
    schema.tables = Some(vec![
        documents,
        TableSpec {
            key: "all_totals".into(),
            name: "Mọi dòng tổng".into(),
            enabled: true,
            rows,
            off: vec!["label".into()],
        },
    ]);
    assert_eq!(schema.validate(), Ok(()));
    let tables = read_tables(&fixture(), "S", &schema);
    assert_eq!(tables.len(), 1);
    assert_eq!(rows_of(&tables[0]), vec![12, 31, 77]);
    assert!(!tables[0].columns.iter().any(|c| c.key == "label"));
    // "Trả hàng: 1" is in no table: listed, never dropped silently.
    assert_eq!(
        issue_rows(&tables[0].table, "ROW_EXCLUDED_SECTION_TOTAL"),
        vec![91]
    );
}

#[test]
fn tables_that_cannot_be_read_are_refused() {
    let mut schema = preset(None);
    let mut tables = default_daily_tables();
    for table in &mut tables {
        table.enabled = false;
    }
    tables[1].rows.clear();
    tables.push(tables[2].clone());
    schema.tables = Some(tables);
    let codes: Vec<&str> = schema
        .validate()
        .unwrap_err()
        .iter()
        .map(|e| e.code)
        .collect();
    assert!(codes.contains(&"SCHEMA_TABLES_ALL_OFF"), "{codes:?}");
    assert!(codes.contains(&"SCHEMA_TABLE_ROWS_INVALID"), "{codes:?}");
    assert!(codes.contains(&"SCHEMA_TABLE_KEY_INVALID"), "{codes:?}");
}

#[test]
fn rows_under_a_method_are_its_accounts_and_label_only_rows_are_headings() {
    // CR-038 Q-38.3, the 3.12.26 shape: "CK" then a bank; "Ví" then "Ví";
    // the second of two same-label rows is an account, a heading has no numbers.
    let range = Range::from_sparse(vec![
        text(4, 1, "Ngày bán:  03/12/2026"),
        text(9, 1, "Mã chứng từ"),
        text(11, 1, "Hóa đơn: 3"),
        int(11, 12, 600),
        text(13, 1, "CK"),
        int(13, 12, 300),
        text(14, 1, "Ngân hàng A - 0000"),
        int(14, 12, 300),
        text(15, 1, "HD1"),
        int(15, 10, 1),
        int(15, 12, 300),
        text(16, 1, "Ví"),
        int(16, 12, 300),
        text(17, 1, "Ví"),
        int(17, 12, 300),
        text(18, 1, "Ví"),
        text(19, 1, "HD2"),
        int(19, 10, 1),
        int(19, 12, 300),
    ])
    .unwrap();
    let tables = read_tables(&range, "S", &preset(None));
    let payments = &tables[2];
    let kinds: Vec<_> = payments
        .table
        .records
        .iter()
        .map(|r| {
            (
                r.row.row,
                text_of(r, "record_type").unwrap(),
                text_of(r, "payment_method").unwrap(),
            )
        })
        .collect();
    assert_eq!(
        kinds,
        [
            (14, "PAYMENT_METHOD".into(), "CK".into()),
            (15, "PAYMENT_ACCOUNT".into(), "CK".into()),
            (17, "PAYMENT_METHOD".into(), "Ví".into()),
            (18, "PAYMENT_ACCOUNT".into(), "Ví".into()),
        ]
    );
    assert_eq!(
        issue_rows(&tables[0].table, "ROW_EXCLUDED_PAYMENT_GROUP"),
        vec![19]
    );
}

#[test]
fn the_transaction_code_layout_is_recognised() {
    // CR-038 §3.0, the "EndOfDayDocument" shape: header "Mã giao dịch", data
    // under its label, no gross / discount / paid columns.
    let range = Range::from_sparse(vec![
        text(3, 1, "Ngày bán:  15/12/2026"),
        text(8, 1, "Mã giao dịch"),
        text(8, 2, "Thời gian"),
        text(8, 4, "SL"),
        text(8, 6, "Doanh thu"),
        text(8, 7, "Thu khác"),
        text(8, 8, "VAT"),
        text(8, 9, "Làm tròn"),
        text(8, 10, "Phí trả hàng"),
        text(9, 1, "Hóa đơn: 2"),
        int(9, 4, 3),
        int(9, 6, 500),
        text(10, 1, "HD10"),
        int(10, 4, 1),
        int(10, 6, 200),
        text(11, 1, "HD11"),
        int(11, 4, 2),
        int(11, 6, 300),
    ])
    .unwrap();
    let tables = read_tables(&range, "S", &preset(None));
    let documents = &tables[0];
    assert!(documents.table.is_usable(), "{:?}", documents.table.issues);
    assert_eq!(rows_of(documents), vec![11, 12]);
    let first = &documents.table.records[0];
    assert_eq!(
        first.cells["net_revenue_amount"].value,
        CellValue::Money(200)
    );
    assert_eq!(
        first.cells["quantity"].value,
        CellValue::Decimal("1".into())
    );
    assert_eq!(
        first.cells["gross_amount"].value,
        CellValue::Missing,
        "not in this layout"
    );
    assert!(
        documents
            .table
            .issues
            .iter()
            .any(|i| i.code == "PRESET_LAYOUT" && i.message.contains("Mã giao dịch"))
    );
    assert_eq!(rows_of(&tables[1]), vec![10]);
    assert_eq!(
        tables[1].table.records[0].cells["quantity"].value,
        CellValue::Decimal("3".into())
    );
}

#[test]
fn subtotal_and_group_rows_are_never_blocking() {
    let table = read_table(&fixture(), "S", &preset(None));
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
    assert_eq!((cell.column.as_str(), cell.row), ("B", Some(77.into())));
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
        .filter(|code| !code.starts_with("ROW_EXCLUDED") && *code != "PRESET_LAYOUT")
        .collect();
    assert!(codes.is_empty(), "issue codes: {codes:?}");
    let excluded: usize = table
        .issues
        .iter()
        .filter(|i| i.code.starts_with("ROW_EXCLUDED"))
        .map(|i| i.rows.len())
        .sum();
    // CR-038: every other coded row is in one of the default total tables.
    let tables = read_tables(&range, &sheet, &preset(None));
    let totals: usize = tables[1..].iter().map(|t| t.table.records.len()).sum();
    assert_eq!(excluded + documents.len() + totals, parsed.len());
    let rows = |index: usize| -> Vec<u32> {
        tables[index]
            .table
            .records
            .iter()
            .map(|r| r.row.row)
            .collect()
    };
    assert_eq!(rows(1), vec![12]);
    assert_eq!(rows(2), vec![14, 77, 248, 249, 251, 252]);
    assert_eq!(rows(3), vec![324, 326, 332, 336, 337]);
    assert!(
        table
            .records
            .iter()
            .all(|r| matches!(r.cells["payment_group"].value, CellValue::Text(_))),
        "every document of the real report sits under a group"
    );
    for (record, row) in table.records.iter().zip(documents) {
        assert_eq!(i64::from(record.row.row), row.source_row);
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

// Real "Mã giao dịch" export (gitignored, skipped in CI). Counts only.
#[test]
fn the_real_transaction_code_report_is_read() {
    let path = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../samples/local/EndOfDayDocument(1).xls");
    if !path.exists() {
        eprintln!("skipping: real sample not present");
        return;
    }
    let (sheet, range) = import_engine::workbook::read_sheet(&path, &SheetSelector::First).unwrap();
    let tables = read_tables(&range, &sheet, &preset(None));
    let documents = &tables[0].table;
    assert!(documents.is_usable(), "{:?}", documents.issues);
    assert_eq!(documents.records.len(), 20);
    assert!(
        documents
            .records
            .iter()
            .all(|r| matches!(r.cells["net_revenue_amount"].value, CellValue::Money(_))),
        "every document has its revenue"
    );
    assert_eq!(rows_of(&tables[1]), vec![10]);
}

#[test]
fn a_payment_method_the_user_lists_is_read_as_one() {
    // CR-038 (owner, 15/12/2026): KiotViet prints a method's label in the code
    // column above its documents; a label outside the list is an account.
    let range = Range::from_sparse(vec![
        text(4, 1, "Ngày bán:  03/12/2026"),
        text(9, 1, "Mã chứng từ"),
        text(11, 1, "Hóa đơn: 2"),
        int(11, 12, 600),
        text(13, 1, "TM"),
        int(13, 12, 300),
        text(14, 1, "HD1"),
        int(14, 10, 1),
        int(14, 12, 300),
        text(15, 1, "Điểm"),
        int(15, 12, 300),
        text(16, 1, "HD2"),
        int(16, 10, 1),
        int(16, 12, 300),
    ])
    .unwrap();
    let read = |methods: Option<Vec<String>>| {
        let schema = SourceSchema {
            payment_methods: methods,
            ..preset(None)
        };
        let tables = read_tables(&range, "S", &schema);
        let totals: Vec<_> = tables[2]
            .table
            .records
            .iter()
            .map(|r| (r.row.row, text_of(r, "record_type").unwrap()))
            .collect();
        let documents = &tables[0].table;
        (totals, text_of(record(documents, "HD2"), "payment_method"))
    };
    // Default list: "Điểm" reads as an account under TM and HD2 gets TM:
    // the reason the list is the user's to set.
    let (totals, hd2) = read(None);
    assert_eq!(totals[0], (14, "PAYMENT_METHOD".into()));
    assert_eq!(totals[1].1, "PAYMENT_ACCOUNT");
    assert_eq!(hd2.as_deref(), Some("TM"));
    // Listed: its own method, and the document below takes it.
    let (totals, hd2) = read(Some(vec!["TM".into(), "Điểm".into()]));
    assert_eq!(
        totals,
        [(14, "PAYMENT_METHOD".into()), (16, "PAYMENT_METHOD".into())]
    );
    assert_eq!(hd2.as_deref(), Some("Điểm"));
}

#[test]
fn a_payment_method_list_that_cannot_be_read_is_refused() {
    let codes = |methods: Vec<&str>, layout: Layout| {
        let schema = SourceSchema {
            layout,
            payment_methods: Some(methods.into_iter().map(String::from).collect()),
            ..preset(None)
        };
        schema
            .validate()
            .err()
            .unwrap_or_default()
            .into_iter()
            .map(|e| e.code)
            .collect::<Vec<_>>()
    };
    assert_eq!(
        codes(vec!["TM", "Điểm"], Layout::KiotvietDailyReport),
        Vec::<&str>::new()
    );
    assert_eq!(
        codes(vec![], Layout::KiotvietDailyReport),
        ["SCHEMA_PAYMENT_METHODS_COUNT"]
    );
    for bad in [vec!["TM", "TM"], vec![" TM"], vec![""], vec!["Hóa đơn"]] {
        assert_eq!(
            codes(bad, Layout::KiotvietDailyReport),
            ["SCHEMA_PAYMENT_METHOD_INVALID"]
        );
    }
}
