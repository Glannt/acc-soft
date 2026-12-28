//! WF-092 (CR-004 §4.4, D-1): key columns of any type and the text
//! comparison. Synthetic tables; expected values follow CR-004 §4.4 and the
//! reconcile rules already in place (ADR-012 §2), not accounting rules.

use std::collections::BTreeMap;

use audit_core::criteria::{Outcome, Truth};
use audit_core::reconcile_tables::{Presence, ReconcileSet, ReconcileTable, Side, reconcile};
use import_engine::source_schema::{ColumnSpec, ColumnType};
use import_engine::source_table::{CellValue, SourceRow, TableCell, TableRecord};

fn column(key: &str, data_type: ColumnType) -> ColumnSpec {
    ColumnSpec {
        key: key.into(),
        label: Some(key.into()),
        letter: None,
        data_type,
        required: false,
    }
}

fn left_columns() -> Vec<ColumnSpec> {
    vec![
        column("invoice", ColumnType::Code),
        column("gross", ColumnType::Money),
        column("line_total", ColumnType::Money),
        column("qty", ColumnType::Quantity),
        column("cash", ColumnType::Money),
        column("label", ColumnType::Text),
        column("sold_at", ColumnType::DateTime),
    ]
}

fn right_columns() -> Vec<ColumnSpec> {
    vec![
        column("document_code", ColumnType::Code),
        column("gross_amount", ColumnType::Money),
        column("discount_amount", ColumnType::Money),
        column("quantity", ColumnType::Quantity),
        column("cash_amount", ColumnType::Money),
        column("payment_group", ColumnType::Text),
    ]
}

/// A cell as the reader gives it: raw text and typed value.
fn cell(raw: Option<&str>, value: CellValue) -> TableCell {
    TableCell {
        raw: raw.map(str::to_string),
        value,
        column: "A".into(),
        row: None,
    }
}

fn text(raw: &str) -> TableCell {
    cell(Some(raw), CellValue::Text(raw.into()))
}

fn money(raw: &str, amount: i64) -> TableCell {
    cell(Some(raw), CellValue::Money(amount))
}

fn blank() -> TableCell {
    cell(None, CellValue::Missing)
}

fn record(row: u32, cells: Vec<(&str, TableCell)>) -> TableRecord {
    let cells: BTreeMap<String, TableCell> = cells
        .into_iter()
        .map(|(key, cell)| (key.to_string(), cell))
        .collect();
    TableRecord {
        row: row.into(),
        cells,
        group_rows: Vec::new(),
        parts: Vec::new(),
    }
}

fn parse(json: &str) -> ReconcileSet {
    serde_json::from_str(json).unwrap()
}

fn run(set: &ReconcileSet, left: &[TableRecord], right: &[TableRecord]) -> ReconcileTable {
    reconcile(
        set,
        Side {
            columns: &left_columns(),
            records: left,
        },
        Side {
            columns: &right_columns(),
            records: right,
        },
    )
    .unwrap()
}

// --- Old definitions -------------------------------------------------------

/// A set saved before WF-092: text keys, two sum comparisons.
const OLD_SET: &str = r#"{"name":"HDCT ↔ BC","keys":[{"left":"invoice","right":"document_code","trim":true,"ignore_case":true}],"left_aggregation":"SUM_BY_KEY","right_aggregation":"SUM_BY_KEY","comparisons":[{"id":"gross","left":[{"column":"gross","negate":false}],"right":[{"column":"gross_amount","negate":false}],"blank_as":"UNKNOWN"},{"id":"net","left":[{"column":"line_total","negate":false}],"right":[{"column":"gross_amount","negate":false},{"column":"discount_amount","negate":true}],"blank_as":"ZERO"}]}"#;

fn old_fixture() -> (Vec<TableRecord>, Vec<TableRecord>) {
    let left = vec![
        record(
            2,
            vec![
                ("invoice", text("HD1")),
                ("gross", money("500000", 500_000)),
                ("line_total", money("300000", 300_000)),
            ],
        ),
        record(
            3,
            vec![
                ("invoice", text("HD1")),
                ("gross", money("500000", 500_000)),
                ("line_total", money("200000", 200_000)),
            ],
        ),
        record(
            4,
            vec![
                ("invoice", text(" hd2")),
                ("gross", money("300000", 300_000)),
                ("line_total", blank()),
            ],
        ),
        record(
            5,
            vec![
                ("invoice", text("HD3")),
                (
                    "gross",
                    cell(Some("x"), CellValue::Invalid("MONEY_NOT_A_NUMBER")),
                ),
                ("line_total", money("1", 1)),
            ],
        ),
        record(6, vec![("invoice", blank()), ("gross", money("7", 7))]),
    ];
    let right = vec![
        record(
            20,
            vec![
                ("document_code", text("HD1")),
                ("gross_amount", money("300000", 300_000)),
                ("discount_amount", blank()),
            ],
        ),
        record(
            21,
            vec![
                ("document_code", text("HD1")),
                ("gross_amount", money("200000", 200_000)),
                ("discount_amount", money("0", 0)),
            ],
        ),
        record(
            22,
            vec![
                ("document_code", text("HD2 ")),
                ("gross_amount", money("280000", 280_000)),
                ("discount_amount", money("10000", 10_000)),
            ],
        ),
        record(
            23,
            vec![
                ("document_code", text("CHHD9")),
                ("gross_amount", money("-5", -5)),
            ],
        ),
    ];
    (left, right)
}

/// The result of `OLD_SET` on `old_fixture`, recorded with the code at
/// f74bd54 (before WF-092). Any change here is a behaviour change.
const OLD_RESULT: &str = r#"{"rows":[{"key":["HD1"],"presence":"BOTH","left_rows":[2,3],"right_rows":[20,21],"left_duplicate":false,"right_duplicate":false,"comparisons":[{"id":"gross","left":{"kind":"MONEY","value":500000},"right":{"kind":"MONEY","value":500000},"difference":{"kind":"MONEY","value":0},"truth":"TRUE"},{"id":"net","left":{"kind":"MONEY","value":500000},"right":{"kind":"MONEY","value":500000},"difference":{"kind":"MONEY","value":0},"truth":"TRUE"}],"outcome":"FULL_MATCH"},{"key":["HD2"],"presence":"BOTH","left_rows":[4],"right_rows":[22],"left_duplicate":false,"right_duplicate":false,"comparisons":[{"id":"gross","left":{"kind":"MONEY","value":300000},"right":{"kind":"MONEY","value":280000},"difference":{"kind":"MONEY","value":20000},"truth":"FALSE"},{"id":"net","left":{"kind":"MONEY","value":0},"right":{"kind":"MONEY","value":270000},"difference":{"kind":"MONEY","value":-270000},"truth":"FALSE"}],"outcome":"NO_MATCH"},{"key":["HD3"],"presence":"LEFT_ONLY","left_rows":[5],"right_rows":[],"left_duplicate":false,"right_duplicate":false,"comparisons":[{"id":"gross","left":{"kind":"INVALID","value":"MONEY_NOT_A_NUMBER"},"right":{"kind":"MISSING"},"difference":null,"truth":"UNKNOWN"},{"id":"net","left":{"kind":"MONEY","value":1},"right":{"kind":"MISSING"},"difference":null,"truth":"UNKNOWN"}],"outcome":"INSUFFICIENT_DATA"},{"key":["CHHD9"],"presence":"RIGHT_ONLY","left_rows":[],"right_rows":[23],"left_duplicate":false,"right_duplicate":false,"comparisons":[{"id":"gross","left":{"kind":"MISSING"},"right":{"kind":"MONEY","value":-5},"difference":null,"truth":"UNKNOWN"},{"id":"net","left":{"kind":"MISSING"},"right":{"kind":"MONEY","value":-5},"difference":null,"truth":"UNKNOWN"}],"outcome":"INSUFFICIENT_DATA"}],"keyless_left":[6],"keyless_right":[]}"#;

/// CR-027: `gross` used to be a "giá trị của nhóm" column, counted once per
/// key. That now is a "Gom nhóm" step before the comparison (by invoice,
/// `gross` once, `line_total` summed); the result is the one recorded
/// before, except that the keyless line 6 is listed by the step
/// (`GROUP_KEY_MISSING`) instead of by the comparison.
#[test]
fn an_old_definition_reads_hashes_and_reconciles_as_before() {
    use audit_core::user_steps::{TableGroup, group_table};
    use import_engine::source_table::SourceTable;

    let set = parse(OLD_SET);
    assert_eq!(
        serde_json::to_string(&set).unwrap(),
        OLD_SET,
        "stored JSON (and so its hash) unchanged"
    );
    let (left, right) = old_fixture();
    let lines = SourceTable {
        sheet: "Sheet1".into(),
        header_row: Some(1),
        records: left,
        blank_rows: 0,
        filtered_rows: 0,
        issues: Vec::new(),
    };
    let step = TableGroup {
        by: vec!["invoice".into()],
        once: vec!["gross".into()],
        sum: vec!["line_total".into()],
        join: Vec::new(),
        ..TableGroup::default()
    };
    let (columns, grouped) = group_table(&left_columns(), &lines, &step).unwrap();
    let issues: Vec<(&str, &[SourceRow])> = grouped
        .issues
        .iter()
        .map(|i| (i.code, i.rows.as_slice()))
        .collect();
    // Line 5 has an invalid gross: listed as a group value not known.
    assert_eq!(
        issues,
        [
            ("GROUP_KEY_MISSING", &[6.into()][..]),
            ("GROUP_VALUE_UNKNOWN", &[5.into()][..])
        ]
    );
    let table = reconcile(
        &set,
        Side {
            columns: &columns,
            records: &grouped.records,
        },
        Side {
            columns: &right_columns(),
            records: &right,
        },
    )
    .unwrap();
    assert_eq!(
        serde_json::to_string(&table).unwrap(),
        OLD_RESULT.replace(r#""keyless_left":[6]"#, r#""keyless_left":[]"#)
    );
}

// --- Keys of any type ------------------------------------------------------

fn key_set(left: &str, right: &str) -> ReconcileSet {
    parse(&format!(
        r#"{{"name":"Khóa","keys":[{{"left":"{left}","right":"{right}","trim":false,"ignore_case":false}}],"left_aggregation":"SUM_BY_KEY","right_aggregation":"SUM_BY_KEY"}}"#
    ))
}

fn keys(table: &ReconcileTable) -> Vec<(String, Outcome)> {
    table
        .rows
        .iter()
        .map(|r| (r.key.join("|"), r.outcome))
        .collect()
}

#[test]
fn a_money_key_matches_by_its_number_not_its_text() {
    let set = key_set("cash", "cash_amount");
    let left = vec![
        record(2, vec![("cash", money("125000.0", 125_000))]),
        record(3, vec![("cash", blank())]),
        record(
            4,
            vec![(
                "cash",
                cell(Some("abc"), CellValue::Invalid("MONEY_NOT_A_NUMBER")),
            )],
        ),
    ];
    let right = vec![record(20, vec![("cash_amount", money("125000", 125_000))])];
    let table = run(&set, &left, &right);
    assert_eq!(keys(&table), vec![("125000".into(), Outcome::FullMatch)]);
    // A blank or invalid key cell is keyless, as an empty key always was.
    assert_eq!(table.keyless_left, vec![3, 4]);
}

#[test]
fn a_quantity_key_matches_a_money_key_of_the_same_number() {
    let set = key_set("qty", "cash_amount");
    let decimal = |raw: &str| cell(Some(raw), CellValue::Decimal(raw.into()));
    let left = vec![
        record(2, vec![("qty", decimal("125000.0"))]),
        record(3, vec![("qty", decimal("1.50"))]),
    ];
    let right = vec![record(20, vec![("cash_amount", money("125000", 125_000))])];
    let table = run(&set, &left, &right);
    let presence: Vec<_> = table
        .rows
        .iter()
        .map(|r| (r.key[0].as_str(), r.presence))
        .collect();
    assert_eq!(
        presence,
        vec![("125000", Presence::Both), ("1.5", Presence::LeftOnly)]
    );
}

#[test]
fn a_date_time_key_uses_its_normalized_value() {
    let at = chrono::NaiveDate::from_ymd_opt(2026, 12, 3)
        .unwrap()
        .and_hms_opt(9, 5, 0)
        .unwrap();
    let set = key_set("sold_at", "document_code");
    let left = vec![record(
        2,
        vec![(
            "sold_at",
            cell(Some("03/12/2026 09:05"), CellValue::DateTime(at)),
        )],
    )];
    let right = vec![record(
        20,
        vec![("document_code", text("2026-12-03 09:05:00"))],
    )];
    assert_eq!(
        keys(&run(&set, &left, &right)),
        vec![("2026-12-03 09:05:00".into(), Outcome::FullMatch)]
    );
}

#[test]
fn text_keys_still_compare_their_raw_text() {
    let mut set = key_set("invoice", "document_code");
    let left = vec![
        record(2, vec![("invoice", text("HD1"))]),
        record(3, vec![("invoice", text("007"))]),
    ];
    let right = vec![
        record(20, vec![("document_code", text(" hd1"))]),
        record(21, vec![("document_code", text("7"))]),
    ];
    assert_eq!(
        run(&set, &left, &right).rows.len(),
        4,
        "no trim, no case, never read as numbers"
    );
    set.keys[0].trim = true;
    set.keys[0].ignore_case = true;
    let table = run(&set, &left, &right);
    assert_eq!(table.rows.len(), 3);
    assert_eq!(table.rows[0].key, vec!["HD1".to_string()]);
}

#[test]
fn every_column_type_is_accepted_as_a_key() {
    for (left, right) in [
        ("cash", "cash_amount"),
        ("qty", "quantity"),
        ("sold_at", "payment_group"),
        ("label", "document_code"),
    ] {
        assert!(
            key_set(left, right)
                .check_columns(&left_columns(), &right_columns())
                .is_ok(),
            "{left} ↔ {right}"
        );
    }
    let codes: Vec<&str> = key_set("nope", "cash_amount")
        .check_columns(&left_columns(), &right_columns())
        .unwrap_err()
        .iter()
        .map(|e| e.code)
        .collect();
    assert_eq!(codes, vec!["RECONCILE_COLUMN_UNKNOWN"]);
}

// --- Text comparison -------------------------------------------------------

fn text_set(trim: bool, ignore_case: bool, aggregation: &str) -> ReconcileSet {
    parse(&format!(
        r#"{{"name":"Nhóm thanh toán","keys":[{{"left":"invoice","right":"document_code","trim":true,"ignore_case":false}}],"left_aggregation":"{aggregation}","right_aggregation":"NONE","comparisons":[{{"id":"pttt","left":[{{"column":"label"}}],"right":[{{"column":"payment_group"}}],"text":{{"trim":{trim},"ignore_case":{ignore_case}}}}}]}}"#
    ))
}

fn label_pair(
    row: u32,
    invoice: &str,
    label: TableCell,
    group: TableCell,
) -> (TableRecord, TableRecord) {
    (
        record(row, vec![("invoice", text(invoice)), ("label", label)]),
        record(
            row + 100,
            vec![("document_code", text(invoice)), ("payment_group", group)],
        ),
    )
}

fn text_cases() -> Vec<(TableRecord, TableRecord)> {
    vec![
        label_pair(2, "HD1", text("TM"), text("TM")),
        label_pair(3, "HD2", text("TM"), text("CK")),
        label_pair(4, "HD3", text(" TM "), text("TM")),
        label_pair(5, "HD4", text("tm"), text("TM")),
        label_pair(6, "HD5", blank(), text("TM")),
        label_pair(
            7,
            "HD6",
            cell(Some("#N/A"), CellValue::Invalid("CELL_ERROR")),
            text("TM"),
        ),
    ]
}

fn truths(set: &ReconcileSet) -> Vec<Truth> {
    let (left, right): (Vec<_>, Vec<_>) = text_cases().into_iter().unzip();
    run(set, &left, &right)
        .rows
        .iter()
        .map(|r| r.comparisons[0].truth)
        .collect()
}

#[test]
fn the_text_comparison_is_equal_different_or_unknown() {
    use Truth::{False, True, Unknown};
    assert_eq!(
        truths(&text_set(false, false, "NONE")),
        vec![True, False, False, False, Unknown, Unknown]
    );
    assert_eq!(
        truths(&text_set(true, false, "NONE")),
        vec![True, False, True, False, Unknown, Unknown]
    );
    assert_eq!(
        truths(&text_set(false, true, "NONE")),
        vec![True, False, False, True, Unknown, Unknown]
    );
    assert_eq!(
        truths(&text_set(true, true, "NONE")),
        vec![True, False, True, True, Unknown, Unknown]
    );
}

#[test]
fn the_text_comparison_keeps_the_cells_and_never_coerces() {
    let (left, right): (Vec<_>, Vec<_>) = text_cases().into_iter().unzip();
    let table = run(&text_set(true, true, "NONE"), &left, &right);
    let first = &table.rows[0].comparisons[0];
    assert_eq!(first.left, CellValue::Text("TM".into()));
    assert_eq!(first.difference, None);
    assert_eq!(table.rows[4].comparisons[0].left, CellValue::Missing);
    assert_eq!(
        table.rows[5].comparisons[0].left,
        CellValue::Invalid("CELL_ERROR")
    );
    assert_eq!(table.rows[4].outcome, Outcome::InsufficientData);
    assert_eq!(table.rows[1].outcome, Outcome::NoMatch);
}

#[test]
fn text_over_several_lines_must_agree() {
    let line = |row: u32, invoice: &str, label: TableCell| {
        record(row, vec![("invoice", text(invoice)), ("label", label)])
    };
    let left = vec![
        line(2, "HD1", text("TM")),
        line(3, "HD1", text("TM")),
        line(4, "HD2", text("TM")),
        line(5, "HD2", text("CK")),
        line(6, "HD3", text("TM")),
        line(7, "HD3", blank()),
    ];
    let right: Vec<_> = ["HD1", "HD2", "HD3"]
        .iter()
        .zip(20..)
        .map(|(code, row)| {
            record(
                row,
                vec![("document_code", text(code)), ("payment_group", text("TM"))],
            )
        })
        .collect();
    let table = run(&text_set(false, false, "SUM_BY_KEY"), &left, &right);
    let sides: Vec<(CellValue, Truth)> = table
        .rows
        .iter()
        .map(|r| (r.comparisons[0].left.clone(), r.comparisons[0].truth))
        .collect();
    assert_eq!(
        sides,
        vec![
            (CellValue::Text("TM".into()), Truth::True),
            (CellValue::Invalid("TEXT_VALUES_DIFFER"), Truth::Unknown),
            (CellValue::Missing, Truth::Unknown),
        ]
    );
    // Without summing, a repeated key is a duplicate, as for amounts.
    let table = run(&text_set(false, false, "NONE"), &left, &right);
    assert_eq!(
        table.rows[0].comparisons[0].left,
        CellValue::Invalid("KEY_DUPLICATE")
    );
}

#[test]
fn a_text_comparison_needs_one_text_column_per_side() {
    let bad = parse(
        r#"{"name":"X","keys":[{"left":"invoice","right":"document_code","trim":true,"ignore_case":false}],"left_aggregation":"NONE","right_aggregation":"NONE","comparisons":[
            {"id":"two","left":[{"column":"label"},{"column":"invoice"}],"right":[{"column":"payment_group"}],"text":{"trim":true,"ignore_case":true}},
            {"id":"zero","left":[{"column":"label"}],"right":[{"column":"payment_group"}],"blank_as":"ZERO","text":{"trim":true,"ignore_case":true}}]}"#,
    );
    let codes: Vec<&str> = bad.validate().unwrap_err().iter().map(|e| e.code).collect();
    assert_eq!(
        codes,
        vec!["COMPARISON_TEXT_INVALID", "COMPARISON_TEXT_INVALID"]
    );

    let money_text = parse(
        r#"{"name":"X","keys":[{"left":"invoice","right":"document_code","trim":true,"ignore_case":false}],"left_aggregation":"NONE","right_aggregation":"NONE","comparisons":[
            {"id":"m","left":[{"column":"cash"}],"right":[{"column":"payment_group"}],"text":{"trim":true,"ignore_case":true}}]}"#,
    );
    let codes: Vec<&str> = money_text
        .check_columns(&left_columns(), &right_columns())
        .unwrap_err()
        .iter()
        .map(|e| e.code)
        .collect();
    assert_eq!(codes, vec!["COMPARISON_TYPE_INVALID"]);
}

#[test]
fn a_text_comparison_gives_text_columns_and_no_difference_to_a_check() {
    let set = text_set(true, true, "NONE");
    let columns: Vec<(String, ColumnType)> = set
        .table_columns(&left_columns())
        .into_iter()
        .map(|c| (c.key, c.data_type))
        .collect();
    assert_eq!(
        columns[3..],
        [
            ("pttt_left".to_string(), ColumnType::Text),
            ("pttt_right".to_string(), ColumnType::Text),
            ("pttt_result".to_string(), ColumnType::Code),
        ]
    );
    let (left, right): (Vec<_>, Vec<_>) = text_cases().into_iter().unzip();
    let records = run(&set, &left, &right).as_records(&set);
    assert!(!records[0].cells.contains_key("pttt_diff"));
    assert_eq!(
        records[1].cells["pttt_result"].value,
        CellValue::Text("FALSE".into())
    );
    let json = serde_json::to_string(&set).unwrap();
    assert!(
        json.contains(r#""text":{"trim":true,"ignore_case":true}"#),
        "{json}"
    );
}

/// HDCT (invoice code and the payment columns) and the end-of-day preset.
fn real_schemas() -> (
    import_engine::source_schema::SourceSchema,
    import_engine::source_schema::SourceSchema,
) {
    use import_engine::source_schema::{Layout, SheetSelector, SourceSchema};
    let spec = |key: &str, label: &str, data_type| ColumnSpec {
        key: key.into(),
        label: Some(label.into()),
        letter: None,
        data_type,
        required: false,
    };
    let hdct = SourceSchema {
        name: "Hóa đơn chi tiết".into(),
        code: "HDCT".into(),
        sheet: SheetSelector::First,
        layout: Layout::Header { header_row: None },
        row_filter: None,
        columns: vec![
            spec("invoice", "Mã hóa đơn", ColumnType::Code),
            spec("cash", "Tiền mặt", ColumnType::Money),
            spec("card", "Thẻ", ColumnType::Money),
            spec("wallet", "Ví", ColumnType::Money),
            spec("transfer", "Chuyển khoản", ColumnType::Money),
        ],
        tables: None,
        payment_methods: None,
    };
    let bc = SourceSchema {
        name: "Báo cáo cuối ngày".into(),
        code: "BC".into(),
        sheet: SheetSelector::First,
        layout: Layout::KiotvietDailyReport,
        row_filter: None,
        columns: Vec::new(),
        tables: None,
        payment_methods: None,
    };
    (hdct, bc)
}

// --- Real 3.12 samples (gitignored): counts only, no cell values ------------

/// WF-104 (CR-008 §5): counts only, for the manual check; no expectation is
/// set on them (no approved number). CR-027: the invoices come from a
/// "Gom nhóm" step on the invoice code (was the order table).
#[test]
#[ignore = "needs samples/local/HOA DON NGAY 3.12.26.xlsx and BAO CAO CUOI NGAY 3.12.26.xls"]
fn the_real_3_12_files_count_keys_on_one_side_only() {
    use audit_core::user_steps::{TableGroup, group_table};
    use import_engine::source_table::read_table;
    use import_engine::workbook::read_sheet;

    let (hdct, bc) = real_schemas();
    let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../samples/local");
    let (sheet, range) = read_sheet(&root.join("HOA DON NGAY 3.12.26.xlsx"), &hdct.sheet).unwrap();
    let lines = read_table(&range, &sheet, &hdct);
    let by_invoice = TableGroup {
        by: vec!["invoice".into()],
        ..TableGroup::default()
    };
    let (left_columns, orders) =
        group_table(&hdct.effective_columns(), &lines, &by_invoice).unwrap();
    assert_eq!(orders.records.len(), 301, "CR-004 §2: 301 invoices");
    let (sheet, range) =
        read_sheet(&root.join("BAO CAO CUOI NGAY 3.12.26.xls"), &bc.sheet).unwrap();
    let report = read_table(&range, &sheet, &bc);
    let right_columns = bc.effective_columns();
    let set = parse(
        r#"{"name":"HDCT theo đơn ↔ BC","keys":[{"left":"invoice","right":"document_code","trim":true,"ignore_case":false}],"left_aggregation":"NONE","right_aggregation":"SUM_BY_KEY","comparisons":[],"missing":{"left_only":"WARNING","right_only":"WARNING"}}"#,
    );
    let table = reconcile(
        &set,
        Side {
            columns: &left_columns,
            records: &orders.records,
        },
        Side {
            columns: &right_columns,
            records: &report.records,
        },
    )
    .unwrap();
    let count = |presence: Presence| table.rows.iter().filter(|r| r.presence == presence).count();
    eprintln!(
        "missing: orders={} keys={} both={} left_only={} right_only={} keyless_left={} keyless_right={}",
        orders.records.len(),
        table.rows.len(),
        count(Presence::Both),
        count(Presence::LeftOnly),
        count(Presence::RightOnly),
        table.keyless_left.len(),
        table.keyless_right.len(),
    );
}
