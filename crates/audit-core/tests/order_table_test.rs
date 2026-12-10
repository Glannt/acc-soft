//! WF-089 (CR-004 §4.3, D-2, P-3): computed columns per group and the order
//! table. Synthetic cells only; the real 3.12 sample test is `#[ignore]`d
//! and prints counts only.

use std::collections::BTreeMap;

use audit_core::criteria::Outcome;
use audit_core::order_table::{order_table, select};
use audit_core::reconcile_tables::{
    Aggregation, BlankAs, Comparison, KeyPair, ReconcileSet, Side, Term, reconcile,
};
use import_engine::source_schema::{
    ColumnSpec, ColumnType, ComputedColumn, Formula, GroupTerm, LABEL_MANY, LABEL_NONE, Layout,
    SheetSelector, SourceSchema, TableGrain,
};
use import_engine::source_table::{CellValue, SourceTable, TableCell, TableRecord};
use serde_json::json;

fn column(key: &str, label: &str, data_type: ColumnType, group_value: bool) -> ColumnSpec {
    ColumnSpec {
        key: key.into(),
        label: Some(label.into()),
        letter: None,
        data_type,
        required: false,
        group_value,
    }
}

fn sum(key: &str, column: &str, terms: &[(&str, bool)]) -> ComputedColumn {
    ComputedColumn {
        key: key.into(),
        name: "Tổng tiền đơn".into(),
        formula: Formula::GroupSum {
            column: column.into(),
            terms: terms
                .iter()
                .map(|(c, negate)| GroupTerm {
                    column: (*c).into(),
                    negate: *negate,
                })
                .collect(),
            blank_as_zero: false,
        },
    }
}

fn label(key: &str, columns: &[&str]) -> ComputedColumn {
    ComputedColumn {
        key: key.into(),
        name: "Phương thức".into(),
        formula: Formula::PaymentLabel {
            columns: columns.iter().map(|c| (*c).to_string()).collect(),
            labels: BTreeMap::new(),
        },
    }
}

/// Invoice code, a line amount, a line quantity, two invoice-level amounts
/// and three payment columns.
fn schema(computed: Vec<ComputedColumn>) -> SourceSchema {
    SourceSchema {
        name: "Hóa đơn chi tiết".into(),
        code: "HDCT".into(),
        sheet: SheetSelector::First,
        layout: Layout::Header { header_row: None },
        row_filter: None,
        columns: vec![
            column("invoice", "Mã hóa đơn", ColumnType::Code, false),
            column("line_total", "Thành tiền", ColumnType::Money, false),
            column("qty", "Số lượng", ColumnType::Quantity, false),
            column("discount", "Giảm giá hóa đơn", ColumnType::Money, true),
            column("other", "Thu khác", ColumnType::Money, true),
            column("cash", "Tiền mặt", ColumnType::Money, true),
            column("card", "Thẻ", ColumnType::Money, true),
            column("transfer", "Chuyển khoản", ColumnType::Money, true),
        ],
        group_key: vec!["invoice".into()],
        computed_columns: computed,
        column_groups: Vec::new(),
    }
}

fn cell(value: CellValue) -> TableCell {
    let raw = match &value {
        CellValue::Text(t) | CellValue::Decimal(t) => Some(t.clone()),
        CellValue::Money(m) => Some(m.to_string()),
        CellValue::Invalid(_) => Some("x".into()),
        _ => None,
    };
    TableCell {
        raw,
        value,
        column: "A".into(),
        row: None,
    }
}

fn line(row: u32, invoice: &str, cells: &[(&str, CellValue)]) -> TableRecord {
    let mut all = BTreeMap::from([("invoice".to_string(), cell(CellValue::Text(invoice.into())))]);
    for (key, value) in cells {
        all.insert((*key).to_string(), cell(value.clone()));
    }
    TableRecord {
        row,
        cells: all,
        group_rows: Vec::new(),
    }
}

fn table(records: Vec<TableRecord>) -> SourceTable {
    SourceTable {
        sheet: "S".into(),
        header_row: Some(1),
        records,
        blank_rows: 0,
        filtered_rows: 0,
        issues: Vec::new(),
    }
}

fn money(amount: i64) -> CellValue {
    CellValue::Money(amount)
}

fn value<'a>(table: &'a SourceTable, invoice: &str, key: &str) -> &'a CellValue {
    let record = table
        .records
        .iter()
        .find(|r| r.cells["invoice"].raw.as_deref() == Some(invoice))
        .expect("order row");
    &record.cells[key].value
}

#[test]
fn the_order_total_is_the_line_sum_plus_and_minus_group_values_in_whole_vnd() {
    let schema = schema(vec![sum(
        "order_total",
        "line_total",
        &[("discount", true), ("other", false)],
    )]);
    assert!(schema.validate().is_ok());
    let lines = table(vec![
        line(
            2,
            "HD1",
            &[
                ("line_total", money(100_000)),
                ("discount", money(20_000)),
                ("other", money(5_000)),
            ],
        ),
        line(
            3,
            "HD2",
            &[
                ("line_total", money(40_000)),
                ("discount", money(0)),
                ("other", money(0)),
            ],
        ),
        line(
            4,
            "HD1",
            &[
                ("line_total", money(250_000)),
                ("discount", money(20_000)),
                ("other", money(5_000)),
            ],
        ),
    ]);
    let orders = order_table(&schema, &lines).unwrap();
    assert_eq!(orders.records.len(), 2);
    // 100 000 + 250 000 − 20 000 (once) + 5 000 (once).
    assert_eq!(value(&orders, "HD1", "order_total"), &money(335_000));
    assert_eq!(value(&orders, "HD2", "order_total"), &money(40_000));
    // Group values appear once; line columns are not in the order table.
    assert_eq!(value(&orders, "HD1", "discount"), &money(20_000));
    assert!(!orders.records[0].cells.contains_key("line_total"));
    // Provenance: first row, and every row of the code.
    assert_eq!(orders.records[0].row, 2);
    assert_eq!(orders.records[0].group_rows, [2, 4]);
    assert_eq!(orders.records[1].group_rows, [3]);
    assert_eq!(orders.records[0].source_rows(), [2, 4]);
    assert_eq!(orders.issues, []);
    let keys: Vec<String> = schema.order_columns().into_iter().map(|c| c.key).collect();
    assert_eq!(
        keys,
        [
            "invoice",
            "discount",
            "other",
            "cash",
            "card",
            "transfer",
            "order_total"
        ]
    );
}

#[test]
fn a_quantity_sum_stays_an_exact_decimal() {
    let schema = schema(vec![sum("qty_total", "qty", &[])]);
    assert!(schema.validate().is_ok());
    let lines = table(vec![
        line(2, "HD1", &[("qty", CellValue::Decimal("1.5".into()))]),
        line(3, "HD1", &[("qty", CellValue::Decimal("2.25".into()))]),
    ]);
    let orders = order_table(&schema, &lines).unwrap();
    assert_eq!(
        value(&orders, "HD1", "qty_total"),
        &CellValue::Decimal("3.75".into())
    );
    assert_eq!(
        schema.order_columns().last().unwrap().data_type,
        ColumnType::Quantity
    );
}

#[test]
fn a_group_value_that_differs_between_lines_makes_the_total_insufficient_data() {
    let schema = schema(vec![sum(
        "order_total",
        "line_total",
        &[("discount", true)],
    )]);
    let lines = table(vec![
        line(
            2,
            "HD1",
            &[("line_total", money(100_000)), ("discount", money(10_000))],
        ),
        line(
            3,
            "HD1",
            &[("line_total", money(50_000)), ("discount", money(5_000))],
        ),
    ]);
    let orders = order_table(&schema, &lines).unwrap();
    assert_eq!(
        value(&orders, "HD1", "order_total"),
        &CellValue::Invalid("GROUP_VALUE_MISMATCH")
    );
    assert_eq!(
        value(&orders, "HD1", "discount"),
        &CellValue::Invalid("GROUP_VALUE_MISMATCH")
    );
    let unknown: Vec<(&str, Vec<u32>)> = orders
        .issues
        .iter()
        .map(|i| (i.code, i.rows.clone()))
        .collect();
    assert_eq!(unknown, [("COMPUTED_VALUE_UNKNOWN", vec![2])]);
}

#[test]
fn a_blank_line_amount_is_unknown_unless_counted_as_zero() {
    let mut computed = sum("order_total", "line_total", &[]);
    let lines = table(vec![
        line(2, "HD1", &[("line_total", money(100_000))]),
        line(3, "HD1", &[("line_total", CellValue::Missing)]),
    ]);
    let orders = order_table(&schema(vec![computed.clone()]), &lines).unwrap();
    assert_eq!(value(&orders, "HD1", "order_total"), &CellValue::Missing);
    if let Formula::GroupSum { blank_as_zero, .. } = &mut computed.formula {
        *blank_as_zero = true;
    }
    let orders = order_table(&schema(vec![computed]), &lines).unwrap();
    assert_eq!(value(&orders, "HD1", "order_total"), &money(100_000));
}

#[test]
fn the_payment_label_names_one_method_many_or_none_and_is_unknown_on_an_invalid_cell() {
    let schema = schema(vec![label("method", &["cash", "card", "transfer"])]);
    assert!(schema.validate().is_ok());
    let pay = |cash: CellValue, card: CellValue, transfer: CellValue| {
        [("cash", cash), ("card", card), ("transfer", transfer)]
    };
    let lines = table(vec![
        line(2, "ONE", &pay(money(0), money(150_000), CellValue::Missing)),
        line(3, "ONE", &pay(money(0), money(150_000), CellValue::Missing)),
        line(4, "MANY", &pay(money(50_000), money(0), money(100_000))),
        line(5, "NONE", &pay(money(0), CellValue::Missing, money(0))),
        line(
            6,
            "BAD",
            &pay(
                money(10_000),
                CellValue::Invalid("MONEY_NOT_A_NUMBER"),
                money(0),
            ),
        ),
        line(7, "SPLIT", &pay(money(10_000), money(0), money(0))),
        line(8, "SPLIT", &pay(money(20_000), money(0), money(0))),
    ]);
    let orders = order_table(&schema, &lines).unwrap();
    let text = |s: &str| CellValue::Text(s.into());
    assert_eq!(value(&orders, "ONE", "method"), &text("Thẻ"));
    assert_eq!(value(&orders, "MANY", "method"), &text(LABEL_MANY));
    assert_eq!(value(&orders, "NONE", "method"), &text(LABEL_NONE));
    assert_eq!(
        value(&orders, "BAD", "method"),
        &CellValue::Invalid("MONEY_NOT_A_NUMBER")
    );
    // Lines of one code disagree on a payment column: unknown, not a guess.
    assert_eq!(
        value(&orders, "SPLIT", "method"),
        &CellValue::Invalid("GROUP_VALUE_MISMATCH")
    );
    assert_eq!(
        schema.order_columns().last().unwrap().data_type,
        ColumnType::Text
    );
}

/// `label` with user-typed output labels.
fn labelled(columns: &[&str], labels: &[(&str, &str)]) -> ComputedColumn {
    let mut computed = label("method", columns);
    if let Formula::PaymentLabel { labels: map, .. } = &mut computed.formula {
        for (key, text) in labels {
            map.insert((*key).into(), (*text).into());
        }
    }
    computed
}

#[test]
fn a_typed_payment_label_replaces_the_column_name_and_others_keep_it() {
    let schema = schema(vec![labelled(
        &["cash", "card", "transfer"],
        &[("cash", " TM "), ("transfer", "CK")],
    )]);
    assert!(schema.validate().is_ok());
    let lines = table(vec![
        line(2, "CASH", &[("cash", money(10_000))]),
        line(3, "CARD", &[("card", money(10_000))]),
        line(4, "BANK", &[("transfer", money(10_000))]),
        line(5, "MANY", &[("cash", money(1)), ("transfer", money(1))]),
        line(6, "NONE", &[("cash", money(0))]),
    ]);
    let orders = order_table(&schema, &lines).unwrap();
    let text = |s: &str| CellValue::Text(s.into());
    assert_eq!(value(&orders, "CASH", "method"), &text("TM"));
    assert_eq!(value(&orders, "CARD", "method"), &text("Thẻ"));
    assert_eq!(value(&orders, "BANK", "method"), &text("CK"));
    assert_eq!(value(&orders, "MANY", "method"), &text(LABEL_MANY));
    assert_eq!(value(&orders, "NONE", "method"), &text(LABEL_NONE));
}

#[test]
fn payment_labels_are_refused_when_blank_long_alike_reserved_or_unchosen() {
    let codes = |labels: &[(&str, &str)]| -> Vec<&'static str> {
        schema(vec![labelled(&["cash", "card", "transfer"], labels)])
            .validate()
            .err()
            .unwrap_or_default()
            .iter()
            .map(|e| e.code)
            .collect()
    };
    assert_eq!(codes(&[("cash", "  ")]), ["SCHEMA_COMPUTED_LABEL_INVALID"]);
    assert_eq!(
        codes(&[("cash", &"x".repeat(41))]),
        ["SCHEMA_COMPUTED_LABEL_INVALID"]
    );
    assert!(
        codes(&[("cash", &"ư".repeat(40))]).is_empty(),
        "40 characters, not bytes"
    );
    assert_eq!(
        codes(&[("cash", "TM"), ("card", "tm")]),
        ["SCHEMA_COMPUTED_LABEL_DUPLICATE"]
    );
    // Alike the name of a column left without a label.
    assert_eq!(
        codes(&[("cash", "THẺ")]),
        ["SCHEMA_COMPUTED_LABEL_DUPLICATE"]
    );
    assert_eq!(
        codes(&[("cash", "nhiều phương thức")]),
        ["SCHEMA_COMPUTED_LABEL_RESERVED"]
    );
    assert_eq!(
        codes(&[("cash", LABEL_NONE)]),
        ["SCHEMA_COMPUTED_LABEL_RESERVED"]
    );
    assert_eq!(
        codes(&[("discount", "GG")]),
        ["SCHEMA_COMPUTED_LABEL_COLUMN_UNKNOWN"]
    );
}

#[test]
fn a_payment_label_without_labels_saves_as_before_and_labels_round_trip() {
    use sha2::{Digest, Sha256};
    let old = json!({ "kind": "PAYMENT_LABEL", "columns": ["cash", "card"] });
    let parsed: Formula = serde_json::from_value(old.clone()).unwrap();
    assert_eq!(
        parsed,
        Formula::PaymentLabel {
            columns: vec!["cash".into(), "card".into()],
            labels: BTreeMap::new()
        }
    );
    let text = old.to_string();
    let again = serde_json::to_value(&parsed).unwrap().to_string();
    assert_eq!(
        Sha256::digest(&text),
        Sha256::digest(&again),
        "stored hash unchanged"
    );

    let labelled = labelled(&["cash", "card"], &[("cash", "TM")]).formula;
    let text = serde_json::to_string(&labelled).unwrap();
    assert!(text.contains(r#""labels":{"cash":"TM"}"#), "{text}");
    let back: Formula = serde_json::from_str(&text).unwrap();
    assert_eq!(back, labelled);
    assert_eq!(
        Sha256::digest(&text),
        Sha256::digest(serde_json::to_string(&back).unwrap())
    );
}

#[test]
fn computed_columns_without_a_group_column_are_refused() {
    let mut schema = schema(vec![sum("order_total", "line_total", &[])]);
    schema.group_key.clear();
    for c in &mut schema.columns {
        c.group_value = false;
    }
    let codes: Vec<&str> = schema
        .validate()
        .unwrap_err()
        .iter()
        .map(|e| e.code)
        .collect();
    assert_eq!(codes, ["SCHEMA_COMPUTED_WITHOUT_GROUP"]);
    assert!(order_table(&schema, &table(Vec::new())).is_none());
    assert_eq!(
        select(&schema, &table(Vec::new()), Some(TableGrain::Order))
            .unwrap_err()
            .code,
        "TABLE_ORDER_UNAVAILABLE"
    );
}

#[test]
fn formulas_only_take_allowed_columns() {
    let codes = |computed: Vec<ComputedColumn>| -> Vec<&'static str> {
        schema(computed)
            .validate()
            .err()
            .unwrap_or_default()
            .iter()
            .map(|e| e.code)
            .collect()
    };
    // The summed column must be a line column; terms must be group values of the same type.
    assert_eq!(
        codes(vec![sum("t", "discount", &[])]),
        ["SCHEMA_COMPUTED_SUM_COLUMN_INVALID"]
    );
    assert_eq!(
        codes(vec![sum("t", "line_total", &[("qty", false)])]),
        ["SCHEMA_COMPUTED_TERM_INVALID"]
    );
    assert_eq!(
        codes(vec![label("m", &["line_total"])]),
        ["SCHEMA_COMPUTED_LABEL_COLUMNS_INVALID"]
    );
    assert_eq!(
        codes(vec![label("m", &[])]),
        ["SCHEMA_COMPUTED_LABEL_COLUMNS_INVALID"]
    );
    assert_eq!(
        codes(vec![label("invoice", &["cash"])]),
        ["SCHEMA_COLUMN_KEY_DUPLICATE"]
    );
}

#[test]
fn a_definition_saved_before_wf089_reads_and_saves_as_before() {
    let old = json!({
        "name": "Hóa đơn chi tiết",
        "code": "HDCT",
        "sheet": { "kind": "FIRST" },
        "layout": { "kind": "HEADER", "header_row": null },
        "columns": [
            { "key": "invoice", "label": "Mã hóa đơn", "type": "CODE", "required": true, "group_value": false }
        ],
        "group_key": ["invoice"]
    });
    let parsed: SourceSchema = serde_json::from_value(old.clone()).unwrap();
    assert_eq!(parsed.computed_columns, []);
    assert!(parsed.validate().is_ok());
    // Re-serialised without the new field: the stored SHA-256 does not change.
    assert_eq!(serde_json::to_value(&parsed).unwrap(), old);
    let set: ReconcileSet = serde_json::from_value(json!({
        "name": "HDCT ↔ BC",
        "keys": [{ "left": "invoice", "right": "document_code", "trim": true, "ignore_case": true }],
        "left_aggregation": "SUM_BY_KEY",
        "right_aggregation": "NONE",
        "comparisons": []
    }))
    .unwrap();
    assert_eq!((set.left_table, set.right_table), (None, None));
    assert!(!serde_json::to_string(&set).unwrap().contains("table"));
}

#[test]
fn a_reconcile_on_the_order_table_keeps_every_source_row_of_the_code() {
    let schema = schema(vec![sum("order_total", "line_total", &[])]);
    let lines = table(vec![
        line(2, "HD1", &[("line_total", money(100_000))]),
        line(3, "HD1", &[("line_total", money(250_000))]),
    ]);
    let (columns, orders) = select(&schema, &lines, Some(TableGrain::Order)).unwrap();
    let report_columns = [
        column("document_code", "Mã chứng từ", ColumnType::Code, false),
        column("gross_amount", "Tổng tiền hàng", ColumnType::Money, false),
    ];
    let mut report = line(7, "HD1", &[("gross_amount", money(350_000))]);
    let code = report.cells.remove("invoice").unwrap();
    report.cells.insert("document_code".into(), code);
    let set = ReconcileSet {
        name: "HDCT ↔ BC".into(),
        keys: vec![KeyPair {
            left: "invoice".into(),
            right: "document_code".into(),
            trim: true,
            ignore_case: true,
        }],
        left_aggregation: Aggregation::None,
        right_aggregation: Aggregation::None,
        comparisons: vec![Comparison {
            id: "tong".into(),
            left: vec![Term {
                column: "order_total".into(),
                negate: false,
            }],
            right: vec![Term {
                column: "gross_amount".into(),
                negate: false,
            }],
            blank_as: BlankAs::Unknown,
            text: None,
            report: None,
        }],
        left_table: Some(TableGrain::Order),
        right_table: None,
        missing: audit_core::reconcile_tables::MissingReport::default(),
    };
    let result = reconcile(
        &set,
        Side {
            columns: &columns,
            records: &orders.records,
        },
        Side {
            columns: &report_columns,
            records: &[report],
        },
    )
    .unwrap();
    assert_eq!(result.rows.len(), 1);
    assert_eq!(result.rows[0].outcome, Outcome::FullMatch);
    assert_eq!(result.rows[0].left_rows, [2, 3]);
    assert_eq!(result.rows[0].right_rows, [7]);
}

/// Real export (gitignored). Checks the CR-004 §2 counts; prints counts only.
#[test]
#[ignore = "needs samples/local/HOA DON NGAY 3.12.26.xlsx"]
fn the_real_3_12_invoice_detail_matches_the_cr004_counts() {
    let path = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../samples/local/HOA DON NGAY 3.12.26.xlsx");
    assert!(path.exists(), "real sample not present");
    let money_col = |key: &str, label: &str, group_value: bool| {
        column(key, label, ColumnType::Money, group_value)
    };
    let real = SourceSchema {
        name: "Hóa đơn chi tiết".into(),
        code: "HDCT".into(),
        sheet: SheetSelector::First,
        layout: Layout::Header { header_row: None },
        row_filter: None,
        columns: vec![
            column("invoice", "Mã hóa đơn", ColumnType::Code, false),
            money_col("line_total", "Thành tiền", false),
            money_col("gross", "Tổng tiền hàng", true),
            money_col("cash", "Tiền mặt", true),
            money_col("card", "Thẻ", true),
            money_col("wallet", "Ví", true),
            money_col("transfer", "Chuyển khoản", true),
        ],
        group_key: vec!["invoice".into()],
        computed_columns: vec![
            sum("order_total", "line_total", &[]),
            label("method", &["cash", "card", "wallet", "transfer"]),
        ],
        column_groups: Vec::new(),
    };
    real.validate().unwrap();
    let (sheet, range) = import_engine::workbook::read_sheet(&path, &real.sheet).unwrap();
    let lines = import_engine::source_table::read_table(&range, &sheet, &real);
    assert!(lines.is_usable());
    let orders = order_table(&real, &lines).unwrap();
    let total_matches = orders
        .records
        .iter()
        .filter(|r| {
            let total = &r.cells["order_total"].value;
            matches!(total, CellValue::Money(_)) && *total == r.cells["gross"].value
        })
        .count();
    let methods = |label: &str| {
        orders
            .records
            .iter()
            .filter(|r| r.cells["method"].value == CellValue::Text(label.into()))
            .count()
    };
    let unknown = orders
        .records
        .iter()
        .filter(|r| {
            matches!(
                r.cells["method"].value,
                CellValue::Invalid(_) | CellValue::Missing
            )
        })
        .count();
    let multi_line = orders
        .records
        .iter()
        .filter(|r| r.group_rows.len() > 1)
        .count();
    eprintln!(
        "lines={} orders={} multi_line_orders={multi_line} total_matches={total_matches} many={} none={} label_unknown={unknown}",
        lines.records.len(),
        orders.records.len(),
        methods(LABEL_MANY),
        methods(LABEL_NONE),
    );
    assert_eq!(orders.records.len(), 301);
    assert_eq!(total_matches, 301);
    assert_eq!(methods(LABEL_MANY), 2);
    assert_eq!(methods(LABEL_NONE), 61);
    assert_eq!(unknown, 0);
}
