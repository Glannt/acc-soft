//! WF-074: criteria engine (CR-002, ADR-012 §3, §4, §6). Synthetic tables
//! only; the expected results follow the ADR tables, not accounting rules.

#![allow(clippy::needless_pass_by_value)]

use std::collections::BTreeMap;

use audit_core::criteria::{
    CriteriaSet, Criterion, Expr, MAX_CRITERIA, OnMissing, Outcome, Quantifier, Test, Truth,
    evaluate, test_value,
};
use audit_core::finding::Severity;
use import_engine::source_schema::{ColumnGroup, ColumnSpec, ColumnType, SourceSchema, TableGrain};
use import_engine::source_table::{CellValue, TableCell, TableRecord};
use serde_json::json;

fn column(key: &str, data_type: ColumnType, group_value: bool) -> ColumnSpec {
    ColumnSpec {
        key: key.into(),
        label: Some(key.into()),
        letter: None,
        data_type,
        required: false,
        group_value,
    }
}

/// Invoice detail: invoice code, product, line discount, line discount %,
/// invoice discount (one value per invoice).
fn columns() -> Vec<ColumnSpec> {
    vec![
        column("invoice", ColumnType::Code, false),
        column("product", ColumnType::Text, false),
        column("discount", ColumnType::Money, false),
        column("discount_pct", ColumnType::Percent, false),
        column("invoice_discount", ColumnType::Money, true),
    ]
}

fn text(value: &str) -> CellValue {
    CellValue::Text(value.into())
}

fn money(value: i64) -> CellValue {
    CellValue::Money(value)
}

fn pct(value: &str) -> CellValue {
    CellValue::Decimal(value.into())
}

fn record(row: u32, cells: &[(&str, CellValue)]) -> TableRecord {
    let cells: BTreeMap<String, TableCell> = cells
        .iter()
        .map(|(key, value)| {
            let raw = match value {
                CellValue::Text(t) | CellValue::Decimal(t) => Some(t.clone()),
                CellValue::Money(m) => Some(m.to_string()),
                _ => None,
            };
            (
                (*key).to_string(),
                TableCell {
                    raw,
                    value: value.clone(),
                    column: "A".into(),
                    row: None,
                },
            )
        })
        .collect();
    TableRecord {
        row,
        cells,
        group_rows: Vec::new(),
    }
}

fn criterion(id: &str, column: &str, test: Test) -> Criterion {
    Criterion {
        id: id.into(),
        column: column.into(),
        group: None,
        test,
        quantifier: None,
        on_missing: OnMissing::Unknown,
        label: None,
        section: None,
    }
}

fn any_line(mut c: Criterion) -> Criterion {
    c.quantifier = Some(Quantifier::AnyLine);
    c
}

fn id(name: &str) -> Expr {
    Expr::Criterion { id: name.into() }
}

fn set(grain: serde_json::Value, criteria: Vec<Criterion>, expr: Option<Expr>) -> CriteriaSet {
    let combination = match expr {
        Some(expr) => json!({ "kind": "EXPRESSION", "expr": expr }),
        None => json!({ "kind": "CLASSIFY" }),
    };
    serde_json::from_value(json!({
        "name": "Bộ tiêu chí thử",
        "grain": grain,
        "criteria": criteria,
        "combination": combination,
        "severity": { "FULL_MATCH": "ERROR", "INSUFFICIENT_DATA": "INFO" },
        "message": "Chênh lệch cần kiểm tra"
    }))
    .unwrap()
}

fn codes(errors: &[import_engine::profile::ProfileError]) -> Vec<&'static str> {
    errors.iter().map(|e| e.code).collect()
}

const T: Truth = Truth::True;
const F: Truth = Truth::False;
const U: Truth = Truth::Unknown;

// ---------------------------------------------------------------------------
// CR-002 §2.3 worked examples, rebuilt by configuration
// ---------------------------------------------------------------------------

#[test]
fn sale_line_discount_example() {
    // c1 product CONTAINS_KEYWORD "SALE"; c2 discount HAS_VALUE; c3 % HAS_VALUE.
    let sale = set(
        json!({ "kind": "ROW" }),
        vec![
            criterion(
                "c1",
                "product",
                Test::ContainsKeyword {
                    keywords: vec!["sale".into()],
                },
            ),
            criterion("c2", "discount", Test::HasValue),
            criterion("c3", "discount_pct", Test::HasValue),
        ],
        Some(Expr::And {
            items: vec![
                id("c1"),
                Expr::Or {
                    items: vec![id("c2"), id("c3")],
                },
            ],
        }),
    );
    let records = vec![
        record(
            2,
            &[
                ("product", text("Áo SALE-OFF")),
                ("discount", money(10_000)),
            ],
        ),
        record(
            3,
            &[
                ("product", text("Áo WHOLESALE")),
                ("discount", money(10_000)),
            ],
        ),
        record(
            4,
            &[
                ("product", text("(Sale) Quần")),
                ("discount", money(0)),
                ("discount_pct", pct("0.00")),
            ],
        ),
        record(
            5,
            &[
                ("product", text("Sale nón")),
                ("discount", CellValue::Invalid("MONEY_NOT_WHOLE")),
            ],
        ),
    ];
    let results = evaluate(&sale, &columns(), &[], &records).unwrap();
    let outcomes: Vec<Outcome> = results.iter().map(|r| r.outcome).collect();
    assert_eq!(
        outcomes,
        vec![
            Outcome::FullMatch,        // keyword + discount → flagged
            Outcome::NoMatch,          // WHOLESALE is not the word SALE
            Outcome::NoMatch,          // zero discounts are no discount
            Outcome::InsufficientData, // invalid discount, blank % → cannot conclude
        ]
    );
    assert_eq!(results[0].severity, Some(Severity::Error));
    assert_eq!(results[1].severity, None, "no severity chosen → no finding");
    assert_eq!(results[3].severity, Some(Severity::Info));
    assert_eq!(results[3].criteria[1], ("c2".to_string(), U));
}

#[test]
fn discount_applied_twice_on_one_invoice_example() {
    // GROUP by invoice: c1 ANY_LINE(discount HAS_VALUE); c2 ANY_LINE(% HAS_VALUE);
    // c3 invoice_discount (group value) HAS_VALUE. (c1 OR c2) AND c3.
    let twice = set(
        json!({ "kind": "GROUP", "key": ["invoice"] }),
        vec![
            any_line(criterion("c1", "discount", Test::HasValue)),
            any_line(criterion("c2", "discount_pct", Test::HasValue)),
            criterion("c3", "invoice_discount", Test::HasValue),
        ],
        Some(Expr::And {
            items: vec![
                Expr::Or {
                    items: vec![id("c1"), id("c2")],
                },
                id("c3"),
            ],
        }),
    );
    let line = |row, invoice: &str, discount: i64, invoice_discount: Option<i64>| {
        let mut cells = vec![("invoice", text(invoice)), ("discount", money(discount))];
        if let Some(amount) = invoice_discount {
            cells.push(("invoice_discount", money(amount)));
        }
        record(row, &cells)
    };
    let records = vec![
        line(2, "HD1", 5_000, Some(20_000)),
        line(3, "HD2", 0, Some(20_000)),
        line(4, "HD1", 0, Some(20_000)),
        line(5, "HD3", 5_000, Some(20_000)),
        line(6, "HD3", 0, Some(30_000)), // invoice discount differs inside HD3
        line(7, "HD4", 5_000, None),     // no invoice discount at all
        record(8, &[("discount", money(1))]), // no invoice code
    ];
    let results = evaluate(&twice, &columns(), &[], &records).unwrap();
    let summary: Vec<(Option<Vec<String>>, Vec<u32>, Outcome)> = results
        .iter()
        .map(|r| (r.group.clone(), r.rows.clone(), r.outcome))
        .collect();
    let g = |code: &str| Some(vec![code.to_string()]);
    assert_eq!(
        summary,
        vec![
            (g("HD1"), vec![2, 4], Outcome::FullMatch),
            (g("HD2"), vec![3], Outcome::NoMatch),
            (g("HD3"), vec![5, 6], Outcome::InsufficientData),
            (g("HD4"), vec![7], Outcome::NoMatch),
            (None, vec![8], Outcome::InsufficientData),
        ]
    );
}

// ---------------------------------------------------------------------------
// One fixture per test operator
// ---------------------------------------------------------------------------

#[test]
fn each_operator_on_present_values() {
    let none = OnMissing::Unknown;
    let kw = Test::ContainsKeyword {
        keywords: vec!["XẢ KHO".into(), "KM".into()],
    };
    assert_eq!(test_value(&kw, &text("Áo xả kho 2026"), none), T);
    assert_eq!(test_value(&kw, &text("KMART"), none), F);

    let eq = Test::Equals {
        value: " Hoàn  thành ".into(),
    };
    assert_eq!(test_value(&eq, &text("hoàn thành"), none), T);
    assert_eq!(
        test_value(&eq, &text("Hoan thanh"), none),
        F,
        "accents matter"
    );

    let list = Test::InList {
        values: vec!["Đã hủy".into(), "Nháp".into()],
    };
    assert_eq!(test_value(&list, &text("NHÁP"), none), T);
    assert_eq!(test_value(&list, &text("Hoàn thành"), none), F);

    assert_eq!(test_value(&Test::HasValue, &text("x"), none), T);
    assert_eq!(test_value(&Test::HasValue, &money(0), none), F);
    assert_eq!(test_value(&Test::HasValue, &pct("-0.0"), none), F);
    assert_eq!(test_value(&Test::IsEmpty, &money(0), none), F);

    let gt = Test::Gt {
        value: "100000".into(),
    };
    assert_eq!(test_value(&gt, &money(100_001), none), T);
    assert_eq!(test_value(&gt, &money(100_000), none), F);
    let lt = Test::Lt {
        value: "12.5".into(),
    };
    assert_eq!(test_value(&lt, &pct("12.49"), none), T);
    assert_eq!(test_value(&lt, &pct("12.50"), none), F);
    assert_eq!(test_value(&lt, &pct("-100"), none), T);
    let between = Test::Between {
        min: "-5".into(),
        max: "10".into(),
    };
    assert_eq!(test_value(&between, &money(-5), none), T, "inclusive");
    assert_eq!(test_value(&between, &money(10), none), T, "inclusive");
    assert_eq!(test_value(&between, &money(11), none), F);

    let prefix = Test::PrefixIn {
        prefixes: vec!["hd".into(), "CHHD".into()],
    };
    assert_eq!(test_value(&prefix, &text("HD000123"), none), T);
    assert_eq!(test_value(&prefix, &text("TH000123"), none), F);
}

#[test]
fn blank_and_invalid_cells() {
    let tests = [
        Test::ContainsKeyword {
            keywords: vec!["SALE".into()],
        },
        Test::Equals { value: "x".into() },
        Test::InList {
            values: vec!["x".into()],
        },
        Test::Gt { value: "1".into() },
        Test::Lt { value: "1".into() },
        Test::Between {
            min: "0".into(),
            max: "1".into(),
        },
        Test::PrefixIn {
            prefixes: vec!["HD".into()],
        },
    ];
    for test in &tests {
        // Property: a blank is unknown unless the author chose otherwise.
        assert_eq!(
            test_value(test, &CellValue::Missing, OnMissing::Unknown),
            U,
            "{test:?}"
        );
        assert_eq!(
            test_value(test, &CellValue::Missing, OnMissing::False),
            F,
            "{test:?}"
        );
        assert_eq!(
            test_value(test, &CellValue::Missing, OnMissing::True),
            T,
            "{test:?}"
        );
    }
    for test in tests.iter().chain([Test::HasValue, Test::IsEmpty].iter()) {
        for on_missing in [OnMissing::Unknown, OnMissing::False, OnMissing::True] {
            // Property: an invalid cell is always unknown.
            assert_eq!(
                test_value(test, &CellValue::Invalid("X"), on_missing),
                U,
                "{test:?}"
            );
        }
    }
    // The two emptiness tests are about the blank itself.
    assert_eq!(
        test_value(&Test::HasValue, &CellValue::Missing, OnMissing::Unknown),
        F
    );
    assert_eq!(
        test_value(&Test::IsEmpty, &CellValue::Missing, OnMissing::Unknown),
        T
    );
}

// ---------------------------------------------------------------------------
// Classification and three-valued logic (ADR-012 §4), exhaustively
// ---------------------------------------------------------------------------

fn all_truth_vectors(len: usize) -> Vec<Vec<Truth>> {
    (0..3_usize.pow(u32::try_from(len).unwrap()))
        .map(|mut n| {
            (0..len)
                .map(|_| {
                    let t = [T, F, U][n % 3];
                    n /= 3;
                    t
                })
                .collect()
        })
        .collect()
}

#[test]
fn classification_follows_the_adr_table_for_every_combination() {
    for len in 1..=5 {
        for truths in all_truth_vectors(len) {
            let expected = if truths.contains(&U) {
                Outcome::InsufficientData
            } else if truths.iter().all(|t| *t == T) {
                Outcome::FullMatch
            } else if truths.iter().all(|t| *t == F) {
                Outcome::NoMatch
            } else {
                Outcome::PartialMatch
            };
            assert_eq!(Outcome::classify(&truths), expected, "{truths:?}");
        }
    }
}

#[test]
fn kleene_logic_is_never_more_certain_than_its_inputs() {
    for pair in all_truth_vectors(2) {
        let (a, b) = (pair[0], pair[1]);
        assert_eq!(a.and(b), b.and(a));
        assert_eq!(a.or(b), b.or(a));
        assert_eq!(!a.and(b), (!a).or(!b), "De Morgan");
        // Replacing an unknown by either truth value never contradicts the
        // result computed with the unknown.
        for (x, y) in [(a, b), (b, a)] {
            if x == U {
                for fill in [T, F] {
                    for (with_u, with_fill) in [(x.and(y), fill.and(y)), (x.or(y), fill.or(y))] {
                        assert!(with_u == U || with_u == with_fill, "{a:?} {b:?}");
                    }
                }
            }
        }
    }
}

#[test]
fn group_quantifiers_combine_lines_with_kleene_logic() {
    let base = |quantifier| {
        let mut c = criterion("c1", "discount", Test::HasValue);
        c.quantifier = Some(quantifier);
        set(
            json!({ "kind": "GROUP", "key": ["invoice"] }),
            vec![c],
            None,
        )
    };
    let lines = |values: &[CellValue]| -> Vec<TableRecord> {
        values
            .iter()
            .enumerate()
            .map(|(i, v)| {
                record(
                    u32::try_from(i).unwrap() + 2,
                    &[("invoice", text("HD1")), ("discount", v.clone())],
                )
            })
            .collect()
    };
    let truth = |q, values: &[CellValue]| {
        evaluate(&base(q), &columns(), &[], &lines(values)).unwrap()[0].criteria[0].1
    };
    let invalid = CellValue::Invalid("X");
    assert_eq!(truth(Quantifier::AnyLine, &[money(0), money(5)]), T);
    assert_eq!(truth(Quantifier::AnyLine, &[money(0), invalid.clone()]), U);
    assert_eq!(truth(Quantifier::AnyLine, &[money(5), invalid.clone()]), T);
    assert_eq!(truth(Quantifier::AllLines, &[money(5), money(0)]), F);
    assert_eq!(truth(Quantifier::AllLines, &[money(5), invalid.clone()]), U);
    assert_eq!(truth(Quantifier::AllLines, &[money(0), invalid]), F);
}

// ---------------------------------------------------------------------------
// Validation and limits (ADR-012 §6)
// ---------------------------------------------------------------------------

#[test]
fn structural_problems_have_stable_codes() {
    let mut bad = set(
        json!({ "kind": "ROW" }),
        vec![
            criterion("C1", "product", Test::HasValue),
            criterion("c2", "", Test::InList { values: vec![] }),
            criterion(
                "c2",
                "discount",
                Test::Between {
                    min: "10".into(),
                    max: "1".into(),
                },
            ),
            criterion(
                "c4",
                "discount",
                Test::Gt {
                    value: "1,5".into(),
                },
            ),
            any_line(criterion("c5", "discount", Test::HasValue)),
        ],
        Some(Expr::Or {
            items: vec![id("c9")],
        }),
    );
    bad.message = "Có dấu hiệu gian lận".into();
    let found = codes(&bad.validate().unwrap_err());
    for code in [
        "CRITERION_ID_INVALID",
        "CRITERION_COLUMN_MISSING",
        "CRITERION_VALUES_INVALID",
        "CRITERION_ID_DUPLICATE",
        "CRITERION_RANGE_INVALID",
        "CRITERION_NUMBER_INVALID",
        "CRITERION_QUANTIFIER_UNEXPECTED",
        "EXPRESSION_CRITERION_UNKNOWN",
        "CRITERIA_MESSAGE_NOT_NEUTRAL",
    ] {
        assert!(found.contains(&code), "{code} missing from {found:?}");
    }
}

#[test]
fn limits_are_enforced() {
    let many: Vec<Criterion> = (0..=MAX_CRITERIA)
        .map(|i| criterion(&format!("c{i}"), "discount", Test::HasValue))
        .collect();
    let too_many = set(json!({ "kind": "ROW" }), many, None);
    assert!(codes(&too_many.validate().unwrap_err()).contains(&"CRITERIA_COUNT_INVALID"));

    let mut deep = id("c1");
    for _ in 0..5 {
        deep = Expr::Not {
            item: Box::new(deep),
        };
    }
    let too_deep = set(
        json!({ "kind": "ROW" }),
        vec![criterion("c1", "discount", Test::HasValue)],
        Some(deep),
    );
    assert_eq!(
        codes(&too_deep.validate().unwrap_err()),
        vec!["EXPRESSION_TOO_DEEP"]
    );

    let keywords: Vec<String> = (0..=100).map(|i| format!("K{i}")).collect();
    let too_many_keywords = set(
        json!({ "kind": "ROW" }),
        vec![criterion(
            "c1",
            "product",
            Test::ContainsKeyword { keywords },
        )],
        None,
    );
    assert!(
        codes(&too_many_keywords.validate().unwrap_err()).contains(&"CRITERION_KEYWORDS_INVALID")
    );
}

#[test]
fn tests_must_fit_the_column_types_and_grain() {
    let row = set(
        json!({ "kind": "ROW" }),
        vec![
            criterion(
                "c1",
                "discount",
                Test::ContainsKeyword {
                    keywords: vec!["SALE".into()],
                },
            ),
            criterion("c2", "product", Test::Gt { value: "1".into() }),
            criterion(
                "c3",
                "product",
                Test::PrefixIn {
                    prefixes: vec!["HD".into()],
                },
            ),
            criterion(
                "c4",
                "discount",
                Test::Gt {
                    value: "1.5".into(),
                },
            ),
            criterion("c5", "missing", Test::HasValue),
        ],
        None,
    );
    let found = codes(&row.check_columns(&columns(), &[]).unwrap_err());
    assert_eq!(
        found,
        vec![
            "CRITERION_TEST_NOT_FOR_TYPE",
            "CRITERION_TEST_NOT_FOR_TYPE",
            "CRITERION_TEST_NOT_FOR_TYPE",
            "CRITERION_MONEY_NOT_WHOLE",
            "CRITERION_COLUMN_UNKNOWN",
        ]
    );
    assert!(
        evaluate(&row, &columns(), &[], &[]).is_err(),
        "evaluation refuses an unfit set"
    );

    let group = set(
        json!({ "kind": "GROUP", "key": ["nope"] }),
        vec![
            criterion("c1", "discount", Test::HasValue),
            any_line(criterion("c2", "invoice_discount", Test::HasValue)),
        ],
        None,
    );
    assert_eq!(
        codes(&group.check_columns(&columns(), &[]).unwrap_err()),
        vec![
            "CRITERIA_GROUP_KEY_UNKNOWN",
            "CRITERION_QUANTIFIER_MISSING",
            "CRITERION_QUANTIFIER_UNEXPECTED",
        ]
    );
}

#[test]
fn a_set_round_trips_as_plain_json_and_evaluation_is_deterministic() {
    let sale = set(
        json!({ "kind": "ROW" }),
        vec![criterion(
            "c1",
            "product",
            Test::ContainsKeyword {
                keywords: vec!["SALE".into()],
            },
        )],
        Some(id("c1")),
    );
    let text = serde_json::to_string(&sale).unwrap();
    assert_eq!(serde_json::from_str::<CriteriaSet>(&text).unwrap(), sale);
    let records = vec![record(2, &[("product", text_cell())])];
    let first = evaluate(&sale, &columns(), &[], &records).unwrap();
    assert_eq!(first, evaluate(&sale, &columns(), &[], &records).unwrap());
}

fn text_cell() -> CellValue {
    text("Áo SALE")
}

// ---------------------------------------------------------------------------
// WF-090 (CR-004 §4.5, D-5): column groups in a criterion
// ---------------------------------------------------------------------------

fn groups() -> Vec<ColumnGroup> {
    vec![
        ColumnGroup {
            name: "Giảm giá sản phẩm".into(),
            columns: vec!["discount".into(), "discount_pct".into()],
        },
        ColumnGroup {
            name: "Giảm giá hóa đơn".into(),
            columns: vec!["invoice_discount".into()],
        },
        ColumnGroup {
            name: "Trộn".into(),
            columns: vec!["discount".into(), "invoice_discount".into()],
        },
    ]
}

fn on_group(id: &str, group: &str, test: Test) -> Criterion {
    Criterion {
        group: Some(group.into()),
        ..criterion(id, "", test)
    }
}

fn invalid() -> CellValue {
    CellValue::Invalid("MONEY_NOT_A_NUMBER")
}

#[test]
fn a_group_has_a_value_when_one_of_its_columns_has_one() {
    type Case<'a> = (&'a [(&'a str, CellValue)], Truth, Truth);
    let check = set(
        json!({ "kind": "ROW" }),
        vec![
            on_group("c1", "Giảm giá sản phẩm", Test::HasValue),
            on_group("c2", "giảm  GIÁ sản phẩm", Test::IsEmpty),
        ],
        None,
    );
    // (discount, discount %) → (has value, blank).
    let cases: [Case; 8] = [
        (&[], F, T),
        (&[("discount", money(5_000))], T, F),
        (&[("discount_pct", pct("10"))], T, F),
        (
            &[("discount", money(5_000)), ("discount_pct", pct("10"))],
            T,
            F,
        ),
        // Zero is no value, as for one column.
        (
            &[("discount", money(0)), ("discount_pct", pct("0.0"))],
            F,
            T,
        ),
        // Invalid and nothing else: unknown, never "blank".
        (&[("discount", invalid())], U, U),
        (
            &[("discount", invalid()), ("discount_pct", invalid())],
            U,
            U,
        ),
        // Mixed: one value is enough.
        (
            &[("discount", invalid()), ("discount_pct", pct("10"))],
            T,
            F,
        ),
    ];
    for (cells, has, blank) in cases {
        let result = &evaluate(&check, &columns(), &groups(), &[record(2, cells)]).unwrap()[0];
        assert_eq!(
            result.criteria,
            [("c1".to_string(), has), ("c2".to_string(), blank)],
            "{cells:?}"
        );
    }
}

#[test]
fn a_group_criterion_combines_with_and_or_not() {
    // R1 (CR-004 D-6): SALE product AND the product discount group has a value.
    let r1 = set(
        json!({ "kind": "ROW" }),
        vec![
            criterion(
                "sale",
                "product",
                Test::ContainsKeyword {
                    keywords: vec!["SALE".into()],
                },
            ),
            on_group("disc", "Giảm giá sản phẩm", Test::HasValue),
        ],
        Some(Expr::And {
            items: vec![id("sale"), id("disc")],
        }),
    );
    let records = vec![
        record(
            2,
            &[("product", text("Áo SALE")), ("discount_pct", pct("10"))],
        ),
        record(3, &[("product", text("Áo SALE"))]),
        record(4, &[("product", text("Áo SALE")), ("discount", invalid())]),
        record(5, &[("product", text("Áo")), ("discount", money(1_000))]),
    ];
    let outcomes = |set: &CriteriaSet| -> Vec<Outcome> {
        evaluate(set, &columns(), &groups(), &records)
            .unwrap()
            .iter()
            .map(|r| r.outcome)
            .collect()
    };
    assert_eq!(
        outcomes(&r1),
        [
            Outcome::FullMatch,
            Outcome::NoMatch,
            Outcome::InsufficientData,
            Outcome::NoMatch
        ]
    );
    let not = set(
        json!({ "kind": "ROW" }),
        vec![on_group("disc", "Giảm giá sản phẩm", Test::HasValue)],
        Some(Expr::Not {
            item: Box::new(id("disc")),
        }),
    );
    assert_eq!(
        outcomes(&not),
        [
            Outcome::NoMatch,
            Outcome::FullMatch,
            Outcome::InsufficientData,
            Outcome::NoMatch
        ]
    );
}

#[test]
fn a_group_in_group_grain_follows_its_columns() {
    let lines = vec![
        record(
            2,
            &[
                ("invoice", text("HD1")),
                ("invoice_discount", money(10_000)),
            ],
        ),
        record(3, &[("invoice", text("HD1")), ("discount", money(2_000))]),
        record(4, &[("invoice", text("HD2"))]),
    ];
    // Line columns: "có dòng nào"; whole-group columns: read once.
    let check = set(
        json!({ "kind": "GROUP", "key": ["invoice"] }),
        vec![
            any_line(on_group("c1", "Giảm giá sản phẩm", Test::HasValue)),
            on_group("c2", "Giảm giá hóa đơn", Test::HasValue),
        ],
        None,
    );
    let truths: Vec<Vec<Truth>> = evaluate(&check, &columns(), &groups(), &lines)
        .unwrap()
        .iter()
        .map(|r| r.criteria.iter().map(|(_, t)| *t).collect())
        .collect();
    assert_eq!(truths, [vec![T, T], vec![F, F]]);
    let codes_of = |criteria: Vec<Criterion>| {
        codes(
            &set(
                json!({ "kind": "GROUP", "key": ["invoice"] }),
                criteria,
                None,
            )
            .check_columns(&columns(), &groups())
            .unwrap_err(),
        )
    };
    assert_eq!(
        codes_of(vec![on_group("c1", "Giảm giá sản phẩm", Test::HasValue)]),
        ["CRITERION_QUANTIFIER_MISSING"]
    );
    assert_eq!(
        codes_of(vec![any_line(on_group(
            "c1",
            "Giảm giá hóa đơn",
            Test::HasValue
        ))]),
        ["CRITERION_QUANTIFIER_UNEXPECTED"]
    );
    assert_eq!(
        codes_of(vec![any_line(on_group("c1", "Trộn", Test::HasValue))]),
        ["CRITERION_GROUP_MIXED_GRAIN"]
    );
    // A mixed group is fine row by row.
    let row = set(
        json!({ "kind": "ROW" }),
        vec![on_group("c1", "Trộn", Test::HasValue)],
        None,
    );
    assert!(row.check_columns(&columns(), &groups()).is_ok());
}

#[test]
fn group_criteria_are_refused_with_stable_codes() {
    // Only "có giá trị" / "trống" on a group.
    let gt = set(
        json!({ "kind": "ROW" }),
        vec![on_group(
            "c1",
            "Giảm giá sản phẩm",
            Test::Gt { value: "0".into() },
        )],
        None,
    );
    assert_eq!(
        codes(&gt.validate().unwrap_err()),
        ["CRITERION_TEST_NOT_FOR_GROUP"]
    );
    // A column and a group at once, or a blank group name.
    let mut both = on_group("c1", "Giảm giá sản phẩm", Test::HasValue);
    both.column = "discount".into();
    let blank = on_group("c2", " ", Test::HasValue);
    assert_eq!(
        codes(
            &set(json!({ "kind": "ROW" }), vec![both, blank], None)
                .validate()
                .unwrap_err()
        ),
        ["CRITERION_TARGET_INVALID", "CRITERION_TARGET_INVALID"]
    );
    // A group the schema does not have; no groups at all (reconciliation table).
    let unknown = set(
        json!({ "kind": "ROW" }),
        vec![on_group("c1", "Không có", Test::HasValue)],
        None,
    );
    assert_eq!(
        codes(&unknown.check_columns(&columns(), &groups()).unwrap_err()),
        ["CRITERION_GROUP_UNKNOWN"]
    );
    let known = set(
        json!({ "kind": "ROW" }),
        vec![on_group("c1", "Giảm giá sản phẩm", Test::HasValue)],
        None,
    );
    assert_eq!(
        codes(&known.check_columns(&columns(), &[]).unwrap_err()),
        ["CRITERION_GROUP_UNKNOWN"]
    );
    assert!(evaluate(&known, &columns(), &[], &[]).is_err());
}

#[test]
fn on_the_order_table_only_groups_of_its_columns_are_usable() {
    let schema: SourceSchema = serde_json::from_value(json!({
        "name": "Hóa đơn chi tiết",
        "code": "HDCT",
        "sheet": { "kind": "FIRST" },
        "layout": { "kind": "HEADER", "header_row": null },
        "columns": [
            { "key": "invoice", "label": "Mã hóa đơn", "type": "CODE", "required": true, "group_value": false },
            { "key": "discount", "label": "Giảm giá", "type": "MONEY", "required": false, "group_value": false },
            { "key": "discount_pct", "label": "Giảm giá %", "type": "PERCENT", "required": false, "group_value": false },
            { "key": "invoice_discount", "label": "Giảm giá hóa đơn", "type": "MONEY", "required": false, "group_value": true }
        ],
        "group_key": ["invoice"],
        "column_groups": [
            { "name": "Giảm giá sản phẩm", "columns": ["discount", "discount_pct"] },
            { "name": "Giảm giá hóa đơn", "columns": ["invoice_discount"] }
        ]
    }))
    .unwrap();
    schema.validate().unwrap();
    let order = schema.columns_for(TableGrain::Order);
    let line_group = set(
        json!({ "kind": "ROW" }),
        vec![on_group("c1", "Giảm giá sản phẩm", Test::HasValue)],
        None,
    );
    assert_eq!(
        codes(
            &line_group
                .check_columns(&order, &schema.column_groups)
                .unwrap_err()
        ),
        ["CRITERION_GROUP_NOT_IN_TABLE"]
    );
    assert!(
        line_group
            .check_columns(&schema.columns_for(TableGrain::Line), &schema.column_groups)
            .is_ok()
    );
    let order_group = set(
        json!({ "kind": "ROW" }),
        vec![on_group("c1", "Giảm giá hóa đơn", Test::IsEmpty)],
        None,
    );
    assert!(
        order_group
            .check_columns(&order, &schema.column_groups)
            .is_ok()
    );
}

#[test]
fn a_set_saved_before_wf090_reads_saves_and_evaluates_as_before() {
    let old = json!({
        "name": "SALE có giảm giá",
        "grain": { "kind": "ROW" },
        "criteria": [
            { "id": "c1", "column": "product", "test": { "op": "CONTAINS_KEYWORD", "keywords": ["SALE"] }, "on_missing": "UNKNOWN" },
            { "id": "c2", "column": "discount", "test": { "op": "HAS_VALUE" }, "on_missing": "UNKNOWN" }
        ],
        "combination": { "kind": "EXPRESSION", "expr": { "op": "AND", "items": [
            { "op": "CRITERION", "id": "c1" }, { "op": "CRITERION", "id": "c2" }
        ] } },
        "severity": { "FULL_MATCH": "ERROR" },
        "message": "Chênh lệch cần kiểm tra"
    });
    let parsed: CriteriaSet = serde_json::from_value(old.clone()).unwrap();
    assert!(parsed.criteria.iter().all(|c| c.group.is_none()));
    assert_eq!(serde_json::to_value(&parsed).unwrap(), old);
    let records = vec![
        record(
            2,
            &[("product", text("Áo SALE")), ("discount", money(5_000))],
        ),
        record(3, &[("product", text("Áo SALE")), ("discount", invalid())]),
        record(4, &[("product", text("Áo"))]),
    ];
    // Groups in the schema change nothing for a set that does not use them.
    assert_eq!(
        evaluate(&parsed, &columns(), &groups(), &records).unwrap(),
        evaluate(&parsed, &columns(), &[], &records).unwrap()
    );
}
