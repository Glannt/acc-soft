//! WF-076: two-table reconciliation (CR-002, ADR-012 §2). Synthetic tables;
//! expected values follow the ADR rules and CR-002 §4.1, not accounting rules.

#![allow(clippy::needless_pass_by_value)]

use std::collections::BTreeMap;

use audit_core::criteria::{Outcome, Truth};
use audit_core::reconcile_tables::{
    Aggregation, BlankAs, Comparison, KeyPair, Presence, ReconcileSet, ReconcileTable, Side, Term,
    reconcile,
};
use import_engine::source_schema::{ColumnSpec, ColumnType};
use import_engine::source_table::{CellValue, TableCell, TableRecord};

fn column(key: &str, data_type: ColumnType) -> ColumnSpec {
    ColumnSpec {
        key: key.into(),
        label: Some(key.into()),
        letter: None,
        data_type,
        required: false,
    }
}

/// Invoice detail: the invoice gross amount repeats on every line.
fn hdct_columns() -> Vec<ColumnSpec> {
    vec![
        column("invoice", ColumnType::Code),
        column("gross", ColumnType::Money),
        column("line_total", ColumnType::Money),
        column("qty", ColumnType::Quantity),
        column("pct", ColumnType::Percent),
    ]
}

/// End-of-day report: one invoice may sit under several payment methods.
fn bc_columns() -> Vec<ColumnSpec> {
    vec![
        column("document_code", ColumnType::Code),
        column("gross_amount", ColumnType::Money),
        column("discount_amount", ColumnType::Money),
        column("quantity", ColumnType::Quantity),
    ]
}

fn cell(value: &CellValue) -> TableCell {
    let raw = match value {
        CellValue::Text(t) | CellValue::Decimal(t) => Some(t.clone()),
        CellValue::Money(m) => Some(m.to_string()),
        _ => None,
    };
    TableCell {
        raw,
        value: value.clone(),
        column: "A".into(),
        row: None,
    }
}

fn record(row: u32, cells: &[(&str, CellValue)]) -> TableRecord {
    let cells: BTreeMap<String, TableCell> = cells
        .iter()
        .map(|(key, value)| ((*key).to_string(), cell(value)))
        .collect();
    TableRecord {
        row: row.into(),
        cells,
        group_rows: Vec::new(),
        parts: Vec::new(),
    }
}

fn code(text: &str) -> CellValue {
    CellValue::Text(text.into())
}

fn money(amount: i64) -> CellValue {
    CellValue::Money(amount)
}

fn dec(text: &str) -> CellValue {
    CellValue::Decimal(text.into())
}

fn plus(column: &str) -> Term {
    Term {
        column: column.into(),
        negate: false,
    }
}

fn minus(column: &str) -> Term {
    Term {
        column: column.into(),
        negate: true,
    }
}

fn comparison(id: &str, left: Vec<Term>, right: Vec<Term>) -> Comparison {
    Comparison {
        id: id.into(),
        left,
        right,
        blank_as: BlankAs::Unknown,
        text: None,
        report: None,
        label: None,
    }
}

fn set(left: Aggregation, right: Aggregation, comparisons: Vec<Comparison>) -> ReconcileSet {
    ReconcileSet {
        name: "HDCT ↔ BC".into(),
        keys: vec![KeyPair {
            left: "invoice".into(),
            right: "document_code".into(),
            trim: true,
            ignore_case: true,
        }],
        left_aggregation: left,
        right_aggregation: right,
        comparisons,
        missing: audit_core::reconcile_tables::MissingReport::default(),
        groups: Vec::new(),
    }
}

fn run(set: &ReconcileSet, left: &[TableRecord], right: &[TableRecord]) -> ReconcileTable {
    reconcile(
        set,
        Side {
            columns: &hdct_columns(),
            records: left,
        },
        Side {
            columns: &bc_columns(),
            records: right,
        },
    )
    .unwrap()
}

/// CR-027: the invoice detail after a "Gom nhóm" step by invoice that takes
/// `gross` once (it used to be a "giá trị của nhóm" column).
fn gross_once(lines: Vec<TableRecord>) -> (Vec<ColumnSpec>, Vec<TableRecord>) {
    use audit_core::user_steps::{TableGroup, group_table};
    use import_engine::source_table::SourceTable;
    let table = SourceTable {
        sheet: "Sheet1".into(),
        header_row: Some(1),
        records: lines,
        blank_rows: 0,
        filtered_rows: 0,
        issues: Vec::new(),
    };
    let step = TableGroup {
        by: vec!["invoice".into()],
        once: vec!["gross".into()],
        ..TableGroup::default()
    };
    let (columns, table) = group_table(&hdct_columns(), &table, &step).unwrap();
    (columns, table.records)
}

fn run_grouped(
    set: &ReconcileSet,
    lines: Vec<TableRecord>,
    right: &[TableRecord],
) -> ReconcileTable {
    let (columns, left) = gross_once(lines);
    reconcile(
        set,
        Side {
            columns: &columns,
            records: &left,
        },
        Side {
            columns: &bc_columns(),
            records: right,
        },
    )
    .unwrap()
}

fn gross_set(right: Aggregation) -> ReconcileSet {
    set(
        Aggregation::SumByKey,
        right,
        vec![comparison(
            "gross",
            vec![plus("gross")],
            vec![plus("gross_amount")],
        )],
    )
}

#[test]
fn the_cr002_example_table_is_rebuilt_by_configuration() {
    let hdct = vec![
        record(2, &[("invoice", code("HD1")), ("gross", money(500_000))]),
        record(3, &[("invoice", code("HD1")), ("gross", money(500_000))]),
        record(4, &[("invoice", code("HD2")), ("gross", money(300_000))]),
        record(5, &[("invoice", code("HD3")), ("gross", money(150_000))]),
    ];
    let bc = vec![
        record(
            20,
            &[
                ("document_code", code("HD1")),
                ("gross_amount", money(300_000)),
            ],
        ),
        record(
            21,
            &[
                ("document_code", code("HD2")),
                ("gross_amount", money(280_000)),
            ],
        ),
        record(
            22,
            &[
                ("document_code", code(" hd1 ")),
                ("gross_amount", money(200_000)),
            ],
        ),
    ];
    let table = run_grouped(&gross_set(Aggregation::SumByKey), hdct, &bc);
    let rows: Vec<_> = table
        .rows
        .iter()
        .map(|r| {
            let c = &r.comparisons[0];
            (
                r.key[0].as_str(),
                r.presence,
                c.left.clone(),
                c.right.clone(),
                c.difference.clone(),
                r.outcome,
            )
        })
        .collect();
    assert_eq!(
        rows,
        vec![
            // The gross amount repeated on two lines is taken once by the
            // "Gom nhóm" step; the report
            // sums HD1 over its two payment-method rows.
            (
                "HD1",
                Presence::Both,
                money(500_000),
                money(500_000),
                Some(money(0)),
                Outcome::FullMatch
            ),
            (
                "HD2",
                Presence::Both,
                money(300_000),
                money(280_000),
                Some(money(20_000)),
                Outcome::NoMatch
            ),
            (
                "HD3",
                Presence::LeftOnly,
                money(150_000),
                CellValue::Missing,
                None,
                Outcome::InsufficientData
            ),
        ]
    );
    assert_eq!(table.rows[0].left_rows, vec![2, 3]);
    assert_eq!(table.rows[0].right_rows, vec![20, 22]);
}

#[test]
fn a_repeated_key_without_summing_is_reported_never_collapsed() {
    let hdct = vec![record(
        2,
        &[("invoice", code("HD1")), ("gross", money(500_000))],
    )];
    let bc = vec![
        record(
            20,
            &[
                ("document_code", code("HD1")),
                ("gross_amount", money(250_000)),
            ],
        ),
        record(
            21,
            &[
                ("document_code", code("HD1")),
                ("gross_amount", money(250_000)),
            ],
        ),
    ];
    let table = run(&gross_set(Aggregation::None), &hdct, &bc);
    let row = &table.rows[0];
    assert!(row.right_duplicate && !row.left_duplicate);
    assert_eq!(row.right_rows, vec![20, 21], "both rows kept as evidence");
    assert_eq!(
        row.comparisons[0].right,
        CellValue::Invalid("KEY_DUPLICATE")
    );
    assert_eq!(row.comparisons[0].truth, Truth::Unknown);
    assert_eq!(row.outcome, Outcome::InsufficientData);

    // Even with no comparison at all, a duplicate is not a match.
    let presence_only = set(Aggregation::SumByKey, Aggregation::None, vec![]);
    let table = run(&presence_only, &hdct, &bc);
    assert_eq!(table.rows[0].outcome, Outcome::InsufficientData);
}

#[test]
fn right_only_keys_and_keyless_rows_are_listed() {
    let hdct = vec![
        record(2, &[("invoice", code("HD1")), ("gross", money(1))]),
        record(3, &[("gross", money(1))]),
    ];
    let bc = vec![
        record(
            20,
            &[
                ("document_code", code("CHHD9")),
                ("gross_amount", money(-5)),
            ],
        ),
        record(
            21,
            &[("document_code", code("HD1")), ("gross_amount", money(1))],
        ),
        record(
            22,
            &[("document_code", code("   ")), ("gross_amount", money(7))],
        ),
    ];
    let table = run(&gross_set(Aggregation::SumByKey), &hdct, &bc);
    let keys: Vec<(&str, Presence)> = table
        .rows
        .iter()
        .map(|r| (r.key[0].as_str(), r.presence))
        .collect();
    assert_eq!(
        keys,
        vec![("HD1", Presence::Both), ("CHHD9", Presence::RightOnly)]
    );
    assert_eq!(table.rows[1].outcome, Outcome::InsufficientData);
    assert_eq!(
        (table.keyless_left.clone(), table.keyless_right.clone()),
        (vec![3.into()], vec![22.into()])
    );
}

#[test]
fn key_normalisation_is_only_what_the_author_chose() {
    let mut exact = gross_set(Aggregation::SumByKey);
    exact.keys[0].trim = false;
    exact.keys[0].ignore_case = false;
    let hdct = vec![record(2, &[("invoice", code("HD1")), ("gross", money(1))])];
    let bc = vec![record(
        20,
        &[("document_code", code("hd1 ")), ("gross_amount", money(1))],
    )];
    let table = run(&exact, &hdct, &bc);
    assert_eq!(table.rows.len(), 2, "no match without trim / ignore case");
}

#[test]
fn blanks_are_unknown_unless_counted_as_zero_invalid_is_always_unknown() {
    let net = |blank_as| {
        let mut c = comparison(
            "net",
            vec![plus("line_total")],
            vec![plus("gross_amount"), minus("discount_amount")],
        );
        c.blank_as = blank_as;
        set(Aggregation::SumByKey, Aggregation::SumByKey, vec![c])
    };
    let hdct = vec![record(
        2,
        &[("invoice", code("HD1")), ("line_total", money(90))],
    )];
    let bc = vec![record(
        20,
        &[("document_code", code("HD1")), ("gross_amount", money(90))],
    )];
    let unknown = run(&net(BlankAs::Unknown), &hdct, &bc);
    assert_eq!(unknown.rows[0].comparisons[0].right, CellValue::Missing);
    assert_eq!(unknown.rows[0].outcome, Outcome::InsufficientData);
    let zero = run(&net(BlankAs::Zero), &hdct, &bc);
    assert_eq!(zero.rows[0].comparisons[0].right, money(90));
    assert_eq!(zero.rows[0].outcome, Outcome::FullMatch);

    let bad = vec![record(
        20,
        &[
            ("document_code", code("HD1")),
            ("gross_amount", money(90)),
            ("discount_amount", CellValue::Invalid("MONEY_NOT_WHOLE")),
        ],
    )];
    let invalid = run(&net(BlankAs::Zero), &hdct, &bad);
    assert_eq!(
        invalid.rows[0].comparisons[0].right,
        CellValue::Invalid("MONEY_NOT_WHOLE")
    );
    assert_eq!(invalid.rows[0].comparisons[0].truth, Truth::Unknown);
}

#[test]
fn quantities_are_summed_exactly_and_group_values_must_agree() {
    let qty = set(
        Aggregation::SumByKey,
        Aggregation::SumByKey,
        vec![comparison("qty", vec![plus("qty")], vec![plus("quantity")])],
    );
    let hdct = vec![
        record(2, &[("invoice", code("HD1")), ("qty", dec("0.1"))]),
        record(3, &[("invoice", code("HD1")), ("qty", dec("0.2"))]),
    ];
    let bc = vec![record(
        20,
        &[("document_code", code("HD1")), ("quantity", dec("0.30"))],
    )];
    let table = run(&qty, &hdct, &bc);
    assert_eq!(table.rows[0].comparisons[0].left, dec("0.3"));
    assert_eq!(table.rows[0].comparisons[0].difference, Some(dec("0")));
    assert_eq!(table.rows[0].outcome, Outcome::FullMatch);

    let hdct = vec![
        record(2, &[("invoice", code("HD1")), ("gross", money(500))]),
        record(3, &[("invoice", code("HD1")), ("gross", money(501))]),
    ];
    let bc = vec![record(
        20,
        &[("document_code", code("HD1")), ("gross_amount", money(500))],
    )];
    let table = run_grouped(&gross_set(Aggregation::SumByKey), hdct, &bc);
    assert_eq!(
        table.rows[0].comparisons[0].left,
        CellValue::Invalid("GROUP_VALUE_MISMATCH")
    );
    assert_eq!(table.rows[0].outcome, Outcome::InsufficientData);
}

#[test]
fn an_overflowing_sum_is_invalid_not_wrapped() {
    let total = set(
        Aggregation::SumByKey,
        Aggregation::SumByKey,
        vec![comparison(
            "t",
            vec![plus("line_total")],
            vec![plus("gross_amount")],
        )],
    );
    let hdct = vec![
        record(
            2,
            &[("invoice", code("HD1")), ("line_total", money(i64::MAX))],
        ),
        record(3, &[("invoice", code("HD1")), ("line_total", money(1))]),
    ];
    let bc = vec![record(
        20,
        &[("document_code", code("HD1")), ("gross_amount", money(1))],
    )];
    let table = run(&total, &hdct, &bc);
    assert_eq!(
        table.rows[0].comparisons[0].left,
        CellValue::Invalid("SUM_OVERFLOW")
    );
}

/// Property: summing by key equals the plain sum of each key's lines, and
/// the difference is left − right, for many generated splits.
#[test]
fn sum_by_key_matches_the_plain_sum_for_generated_tables() {
    let mut seed: u64 = 0x5eed;
    let mut next = |bound: u64| {
        seed = seed
            .wrapping_mul(6_364_136_223_846_793_005)
            .wrapping_add(1_442_695_040_888_963_407);
        (seed >> 33) % bound
    };
    let total = set(
        Aggregation::SumByKey,
        Aggregation::SumByKey,
        vec![comparison(
            "t",
            vec![plus("line_total")],
            vec![plus("gross_amount"), minus("discount_amount")],
        )],
    );
    for _ in 0..200 {
        let keys = 1 + next(5);
        let mut hdct = Vec::new();
        let mut bc = Vec::new();
        let mut expected: BTreeMap<String, (i64, i64)> = BTreeMap::new();
        let mut row = 2;
        for _ in 0..=next(30) {
            let key = format!("HD{}", next(keys));
            let amount = i64::try_from(next(2_000_000)).unwrap() - 1_000_000;
            hdct.push(record(
                row,
                &[("invoice", code(&key)), ("line_total", money(amount))],
            ));
            expected.entry(key).or_default().0 += amount;
            row += 1;
        }
        for _ in 0..=next(10) {
            let key = format!("HD{}", next(keys));
            let gross = i64::try_from(next(1_000_000)).unwrap();
            let discount = i64::try_from(next(1_000)).unwrap();
            bc.push(record(
                row,
                &[
                    ("document_code", code(&key)),
                    ("gross_amount", money(gross)),
                    ("discount_amount", money(discount)),
                ],
            ));
            expected.entry(key).or_default().1 += gross - discount;
            row += 1;
        }
        let table = run(&total, &hdct, &bc);
        for r in table.rows.iter().filter(|r| r.presence == Presence::Both) {
            let (left, right) = expected[&r.key[0]];
            let c = &r.comparisons[0];
            assert_eq!(
                (c.left.clone(), c.right.clone()),
                (money(left), money(right))
            );
            assert_eq!(c.difference, Some(money(left - right)));
            assert_eq!(c.truth == Truth::True, left == right);
        }
        let rows: usize = table
            .rows
            .iter()
            .map(|r| r.left_rows.len() + r.right_rows.len())
            .sum();
        assert_eq!(
            rows,
            hdct.len() + bc.len(),
            "every source row is in exactly one key"
        );
    }
}

#[test]
fn definitions_are_checked_against_both_tables() {
    let mut bad = set(
        Aggregation::SumByKey,
        Aggregation::None,
        vec![
            comparison("mixed", vec![plus("gross")], vec![plus("quantity")]),
            comparison("pct", vec![plus("pct")], vec![plus("gross_amount")]),
            comparison("gone", vec![plus("nope")], vec![plus("gross_amount")]),
        ],
    );
    bad.keys.push(KeyPair {
        left: "gross".into(),
        right: "document_code".into(),
        trim: true,
        ignore_case: true,
    });
    let errors = bad
        .check_columns(&hdct_columns(), &bc_columns())
        .unwrap_err();
    let codes: Vec<&str> = errors.iter().map(|e| e.code).collect();
    assert_eq!(
        codes,
        // WF-092: a money key column is accepted (no RECONCILE_KEY_TYPE_INVALID).
        vec![
            "COMPARISON_TYPES_MIXED",
            "COMPARISON_TYPE_INVALID",
            "RECONCILE_COLUMN_UNKNOWN",
        ]
    );

    let mut broken = set(Aggregation::None, Aggregation::None, vec![]);
    broken.keys.clear();
    broken.comparisons = (0..=20)
        .map(|i| comparison(&format!("c{i}"), vec![], vec![plus("x")]))
        .collect();
    let codes: Vec<&str> = broken
        .validate()
        .unwrap_err()
        .iter()
        .map(|e| e.code)
        .collect();
    assert!(codes.contains(&"RECONCILE_KEYS_INVALID"), "{codes:?}");
    assert!(
        codes.contains(&"RECONCILE_COMPARISONS_TOO_MANY"),
        "{codes:?}"
    );
    assert!(codes.contains(&"COMPARISON_TERMS_INVALID"), "{codes:?}");
}

/// Q-3 (CR-002 §4.1): a check reads the reconciliation table, read-only.
#[test]
#[allow(clippy::too_many_lines)]
fn a_check_reads_the_reconciliation_table_columns() {
    use audit_core::criteria::{
        Combination, CriteriaSet, Criterion, Expr, OnMissing, Test, evaluate,
    };
    use audit_core::finding::Severity;

    let hdct = vec![
        record(2, &[("invoice", code("HD1")), ("gross", money(500_000))]),
        record(3, &[("invoice", code("HD2")), ("gross", money(300_000))]),
        record(4, &[("invoice", code("HD3")), ("gross", money(150_000))]),
        record(5, &[("invoice", code("HD4")), ("gross", money(180_000))]),
    ];
    let bc = vec![
        record(
            20,
            &[
                ("document_code", code("HD1")),
                ("gross_amount", money(500_000)),
            ],
        ),
        record(
            21,
            &[
                ("document_code", code("HD2")),
                ("gross_amount", money(280_000)),
            ],
        ),
        record(
            22,
            &[
                ("document_code", code("HD4")),
                ("gross_amount", money(100_000)),
            ],
        ),
        record(
            23,
            &[
                ("document_code", code("CHHD9")),
                ("gross_amount", money(90_000)),
            ],
        ),
    ];
    let reconcile_set = gross_set(Aggregation::SumByKey);
    let table = run(&reconcile_set, &hdct, &bc);
    let columns = reconcile_set.table_columns(&hdct_columns());
    let keys: Vec<(&str, ColumnType)> = columns
        .iter()
        .map(|c| (c.key.as_str(), c.data_type))
        .collect();
    assert_eq!(
        keys,
        vec![
            ("key", ColumnType::Code),
            ("presence", ColumnType::Code),
            ("outcome", ColumnType::Code),
            ("gross_left", ColumnType::Money),
            ("gross_right", ColumnType::Money),
            ("gross_diff", ColumnType::Money),
            ("gross_result", ColumnType::Code),
        ]
    );
    let records = table.as_records(&reconcile_set);
    let criterion = |id: &str, column: &str, test: Test| Criterion {
        id: id.into(),
        column: column.into(),
        test,
        on_missing: OnMissing::Unknown,
        label: None,
        section: None,
        lib: None,
    };
    let check = |criteria: Vec<Criterion>, expr: Expr| CriteriaSet {
        name: "Trên bảng đối soát".into(),
        criteria,
        combination: Combination::Expression { expr },
        severity: BTreeMap::from([(Outcome::FullMatch, Severity::Error)]),
        message: "Chênh lệch cần kiểm tra".into(),
    };
    let id = |id: &str| Expr::Criterion { id: id.into() };
    let outcomes = |set: &CriteriaSet| -> Vec<(String, Outcome)> {
        evaluate(set, &columns, &records)
            .unwrap()
            .into_iter()
            .map(|r| {
                (
                    table.rows[r.rows[0].row as usize - 1].key[0].clone(),
                    r.outcome,
                )
            })
            .collect()
    };

    // "Chênh lệch lớn hơn 50.000".
    let large = check(
        vec![criterion(
            "c1",
            "gross_diff",
            Test::Gt {
                value: "50000".into(),
            },
        )],
        id("c1"),
    );
    assert_eq!(
        outcomes(&large),
        vec![
            ("HD1".into(), Outcome::NoMatch),
            ("HD2".into(), Outcome::NoMatch),
            ("HD3".into(), Outcome::InsufficientData),
            ("HD4".into(), Outcome::FullMatch),
            ("CHHD9".into(), Outcome::InsufficientData),
        ]
    );

    // "Chỉ có ở một bên" và "Mã bắt đầu bằng HD".
    let one_side = check(
        vec![
            criterion(
                "c1",
                "presence",
                Test::InList {
                    values: vec!["LEFT_ONLY".into(), "RIGHT_ONLY".into()],
                },
            ),
            criterion(
                "c2",
                "key",
                Test::PrefixIn {
                    prefixes: vec!["HD".into()],
                },
            ),
        ],
        Expr::And {
            items: vec![id("c1"), id("c2")],
        },
    );
    assert_eq!(
        outcomes(&one_side),
        vec![
            ("HD1".into(), Outcome::NoMatch),
            ("HD2".into(), Outcome::NoMatch),
            ("HD3".into(), Outcome::FullMatch),
            ("HD4".into(), Outcome::NoMatch),
            ("CHHD9".into(), Outcome::NoMatch),
        ]
    );
}

/// CR-029: two groups share one comparison; each group has its own result.
fn grouped_set() -> ReconcileSet {
    let mut set = set(
        Aggregation::None,
        Aggregation::None,
        vec![
            comparison("gross", vec![plus("gross")], vec![plus("gross_amount")]),
            comparison(
                "disc",
                vec![plus("line_total")],
                vec![plus("discount_amount")],
            ),
        ],
    );
    set.comparisons[0].label = Some("Tiền hàng".into());
    set.groups = vec![
        audit_core::reconcile_tables::ComparisonGroup {
            id: "tien".into(),
            name: "Tiền hàng".into(),
            comparisons: vec!["gross".into()],
            report: None,
        },
        audit_core::reconcile_tables::ComparisonGroup {
            id: "du".into(),
            name: "Đủ hai phép so".into(),
            comparisons: vec!["gross".into(), "disc".into()],
            report: None,
        },
    ];
    set
}

#[test]
fn cr029_each_group_has_its_own_result_and_a_comparison_counts_in_both() {
    let set = grouped_set();
    let left = [
        record(
            2,
            &[
                ("invoice", code("HD1")),
                ("gross", money(100)),
                ("line_total", money(5)),
            ],
        ),
        record(
            3,
            &[
                ("invoice", code("HD2")),
                ("gross", money(100)),
                ("line_total", money(5)),
            ],
        ),
        record(4, &[("invoice", code("HD3")), ("gross", money(100))]),
    ];
    let right = [
        record(
            2,
            &[
                ("document_code", code("HD1")),
                ("gross_amount", money(100)),
                ("discount_amount", money(5)),
            ],
        ),
        record(
            3,
            &[
                ("document_code", code("HD2")),
                ("gross_amount", money(100)),
                ("discount_amount", money(9)),
            ],
        ),
    ];
    let table = run(&set, &left, &right);
    let groups = |i: usize| {
        table.rows[i]
            .groups
            .iter()
            .map(|g| (g.id.as_str(), g.outcome))
            .collect::<Vec<_>>()
    };
    // HD1: both hold.
    assert_eq!(
        groups(0),
        [("tien", Outcome::FullMatch), ("du", Outcome::FullMatch)]
    );
    // HD2: gross holds, discount does not; the overall result is unchanged (Q-29.1).
    assert_eq!(
        groups(1),
        [("tien", Outcome::FullMatch), ("du", Outcome::PartialMatch)]
    );
    assert_eq!(table.rows[1].outcome, Outcome::PartialMatch);
    // HD3: on one side only, every group lacks data.
    assert_eq!(
        groups(2),
        [
            ("tien", Outcome::InsufficientData),
            ("du", Outcome::InsufficientData)
        ]
    );

    // The table a check reads has a column per group, and names a comparison by its label.
    let columns = set.table_columns(&hdct_columns());
    let labels: Vec<_> = columns
        .iter()
        .map(|c| (c.key.as_str(), c.label.as_deref().unwrap_or("")))
        .collect();
    assert!(labels.contains(&("tien_outcome", "Kết quả · Tiền hàng")));
    assert!(labels.contains(&("du_outcome", "Kết quả · Đủ hai phép so")));
    assert!(labels.contains(&("gross_left", "Tiền hàng · trái")));
    assert!(labels.contains(&("disc_left", "disc · trái")));
    let records = table.as_records(&set);
    let text = |i: usize, key: &str| match &records[i].cells[key].value {
        CellValue::Text(t) => t.clone(),
        other => format!("{other:?}"),
    };
    assert_eq!(text(1, "tien_outcome"), "FULL_MATCH");
    assert_eq!(text(1, "du_outcome"), "PARTIAL_MATCH");
}

#[test]
fn cr029_a_set_without_groups_is_saved_as_before() {
    let plain = set(
        Aggregation::None,
        Aggregation::None,
        vec![comparison(
            "gross",
            vec![plus("gross")],
            vec![plus("gross_amount")],
        )],
    );
    let json = serde_json::to_string(&plain).unwrap();
    assert!(!json.contains("groups") && !json.contains("label"));
    let table = run(&plain, &[], &[]);
    assert_eq!(table.rows.len(), 0);
}

#[test]
fn cr029_groups_are_checked_when_saved() {
    let codes = |set: &ReconcileSet| -> Vec<&'static str> {
        set.validate()
            .err()
            .unwrap_or_default()
            .iter()
            .map(|e| e.code)
            .collect()
    };
    let mut set = grouped_set();
    assert!(set.validate().is_ok());
    set.groups[0].name = " ".into();
    set.groups[1].id = "tien".into();
    set.groups[1].comparisons = vec!["gross".into(), "gross".into(), "nope".into()];
    let found = codes(&set);
    for code in [
        "GROUP_NAME_EMPTY",
        "GROUP_ID_DUPLICATE",
        "GROUP_UNKNOWN_COMPARISON",
    ] {
        assert!(found.contains(&code), "{code} in {found:?}");
    }
    set.groups[1].comparisons.clear();
    assert!(codes(&set).contains(&"GROUP_EMPTY"));
}
