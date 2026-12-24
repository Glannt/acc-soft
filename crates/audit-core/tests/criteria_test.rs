//! WF-074: criteria engine (CR-002, ADR-012 §3, §4, §6). Synthetic tables
//! only; the expected results follow the ADR tables, not accounting rules.

#![allow(clippy::needless_pass_by_value)]

use std::collections::BTreeMap;

use audit_core::criteria::{
    CriteriaSet, Criterion, Expr, MAX_CRITERIA, OnMissing, Outcome, Test, Truth, evaluate,
    test_value,
};
use audit_core::finding::Severity;
use import_engine::source_schema::{ColumnSpec, ColumnType};
use import_engine::source_table::{CellValue, TableCell, TableRecord};
use serde_json::json;

fn column(key: &str, data_type: ColumnType) -> ColumnSpec {
    ColumnSpec {
        key: key.into(),
        label: Some(key.into()),
        letter: None,
        data_type,
        required: false,
    }
}

/// Invoice detail: invoice code, product, line discount, line discount %,
/// invoice discount (one value per invoice).
fn columns() -> Vec<ColumnSpec> {
    vec![
        column("invoice", ColumnType::Code),
        column("product", ColumnType::Text),
        column("discount", ColumnType::Money),
        column("discount_pct", ColumnType::Percent),
        column("invoice_discount", ColumnType::Money),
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
        row: row.into(),
        cells,
        group_rows: Vec::new(),
        parts: Vec::new(),
    }
}

fn criterion(id: &str, column: &str, test: Test) -> Criterion {
    Criterion {
        id: id.into(),
        column: column.into(),
        test,
        on_missing: OnMissing::Unknown,
        label: None,
        section: None,
        lib: None,
    }
}

fn id(name: &str) -> Expr {
    Expr::Criterion { id: name.into() }
}

fn set(criteria: Vec<Criterion>, expr: Option<Expr>) -> CriteriaSet {
    let combination = match expr {
        Some(expr) => json!({ "kind": "EXPRESSION", "expr": expr }),
        None => json!({ "kind": "CLASSIFY" }),
    };
    serde_json::from_value(json!({
        "name": "Bộ tiêu chí thử",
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
    let results = evaluate(&sale, &columns(), &records).unwrap();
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

// ---------------------------------------------------------------------------
// Validation and limits (ADR-012 §6)
// ---------------------------------------------------------------------------

#[test]
fn structural_problems_have_stable_codes() {
    let mut bad = set(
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
    let too_many = set(many, None);
    assert!(codes(&too_many.validate().unwrap_err()).contains(&"CRITERIA_COUNT_INVALID"));

    let mut deep = id("c1");
    for _ in 0..5 {
        deep = Expr::Not {
            item: Box::new(deep),
        };
    }
    let too_deep = set(
        vec![criterion("c1", "discount", Test::HasValue)],
        Some(deep),
    );
    assert_eq!(
        codes(&too_deep.validate().unwrap_err()),
        vec!["EXPRESSION_TOO_DEEP"]
    );

    let keywords: Vec<String> = (0..=100).map(|i| format!("K{i}")).collect();
    let too_many_keywords = set(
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
fn tests_must_fit_the_column_types() {
    let row = set(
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
    let found = codes(&row.check_columns(&columns()).unwrap_err());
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
        evaluate(&row, &columns(), &[]).is_err(),
        "evaluation refuses an unfit set"
    );
}

#[test]
fn a_set_round_trips_as_plain_json_and_evaluation_is_deterministic() {
    let sale = set(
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
    let first = evaluate(&sale, &columns(), &records).unwrap();
    assert_eq!(first, evaluate(&sale, &columns(), &records).unwrap());
}

fn text_cell() -> CellValue {
    text("Áo SALE")
}

fn invalid() -> CellValue {
    CellValue::Invalid("MONEY_NOT_A_NUMBER")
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
    // CR-027: the grain is no longer part of a set; it is dropped, nothing else.
    let mut kept = old.clone();
    kept.as_object_mut().unwrap().remove("grain");
    assert_eq!(serde_json::to_value(&parsed).unwrap(), kept);
    let records = vec![
        record(
            2,
            &[("product", text("Áo SALE")), ("discount", money(5_000))],
        ),
        record(3, &[("product", text("Áo SALE")), ("discount", invalid())]),
        record(4, &[("product", text("Áo"))]),
    ];
    let outcomes: Vec<Outcome> = evaluate(&parsed, &columns(), &records)
        .unwrap()
        .iter()
        .map(|r| r.outcome)
        .collect();
    assert_eq!(
        outcomes,
        [
            Outcome::FullMatch,
            Outcome::InsufficientData,
            Outcome::NoMatch
        ]
    );
}
