//! WF-114 (CR-010 §6.1–6.3): comparisons with columns, constants and
//! arithmetic on exact numbers.

use std::collections::BTreeMap;

use audit_core::compare::Exact;
use audit_core::criteria::{CriteriaSet, Truth, evaluate};
use audit_core::operators::Rounding;
use chrono::NaiveDate;
use import_engine::source_schema::{ColumnSpec, ColumnType};
use import_engine::source_table::{CellValue, TableCell, TableRecord};
use serde_json::{Value, json};

const T: Truth = Truth::True;
const F: Truth = Truth::False;
const U: Truth = Truth::Unknown;

fn x(text: &str) -> Exact {
    Exact::parse(text).unwrap()
}

#[test]
fn exact_numbers_never_drift() {
    assert_eq!(x("0.1").plus(x("0.2")), Some(x("0.3")));
    assert_eq!(x("-12.50"), x("-12.5"));
    assert_eq!(x("100").minus(x("250.75")), Some(x("-150.75")));
    assert_eq!(x("1250.5").times(x("3")), Some(x("3751.5")));
    assert_eq!(x("5").over(x("0")), None, "division by zero has no value");
    let huge = x("99999999999999999999999999999");
    assert_eq!(huge.times(huge), None, "overflow has no value");
    for bad in ["", "-", "1,5", "1.", ".5", "1e3", "12a", "--1"] {
        assert!(Exact::parse(bad).is_none(), "{bad}");
    }
}

#[test]
fn division_rounds_as_the_user_chose() {
    let third = x("10000").over(x("3")).unwrap();
    // NONE keeps the exact fraction: × 3 gives back exactly 10 000.
    assert_eq!(
        third.round(Rounding::None).unwrap().times(x("3")),
        Some(x("10000"))
    );
    assert_eq!(third.round(Rounding::Down { scale: 0 }), Some(x("3333")));
    assert_eq!(third.round(Rounding::Up { scale: 0 }), Some(x("3334")));
    assert_eq!(third.round(Rounding::Down { scale: 2 }), Some(x("3333.33")));
    assert_eq!(third.round(Rounding::Up { scale: 2 }), Some(x("3333.34")));
    // Negatives like Excel FLOOR / CEILING (owner 08/12/2026).
    assert_eq!(
        x("-3333.3").round(Rounding::Down { scale: 0 }),
        Some(x("-3334"))
    );
    assert_eq!(
        x("-3333.3").round(Rounding::Up { scale: 0 }),
        Some(x("-3333"))
    );
    // Already whole: unchanged both ways.
    assert_eq!(
        x("-3333").round(Rounding::Down { scale: 0 }),
        Some(x("-3333"))
    );
    assert_eq!(
        x("-3333").round(Rounding::Up { scale: 0 }),
        Some(x("-3333"))
    );
}

fn spec(key: &str, data_type: ColumnType, group_value: bool) -> ColumnSpec {
    ColumnSpec {
        key: key.into(),
        label: Some(key.into()),
        letter: None,
        data_type,
        required: false,
        group_value,
    }
}

/// A daily report: received, debt, order total (money), quantity, staff,
/// two dates, and an order code to group by.
fn columns() -> Vec<ColumnSpec> {
    vec![
        spec("order", ColumnType::Code, false),
        spec("received", ColumnType::Money, false),
        spec("debt", ColumnType::Money, false),
        spec("total", ColumnType::Money, true),
        spec("qty", ColumnType::Quantity, false),
        spec("staff", ColumnType::Text, false),
        spec("sold_at", ColumnType::DateTime, false),
        spec("paid_at", ColumnType::DateTime, false),
    ]
}

fn record(row: u32, cells: &[(&str, CellValue)]) -> TableRecord {
    TableRecord {
        row,
        cells: cells
            .iter()
            .map(|(key, value)| {
                let cell = TableCell {
                    raw: match value {
                        CellValue::Text(t) => Some(t.clone()),
                        _ => None,
                    },
                    value: value.clone(),
                    column: "A".into(),
                    row: None,
                };
                ((*key).to_string(), cell)
            })
            .collect::<BTreeMap<_, _>>(),
        group_rows: Vec::new(),
    }
}

fn set(grain: &Value, criterion: &Value) -> CriteriaSet {
    serde_json::from_value(json!({
        "name": "So sánh",
        "grain": grain,
        "criteria": [criterion],
        "combination": { "kind": "EXPRESSION", "expr": { "op": "CRITERION", "id": "c1" } },
        "severity": { "FULL_MATCH": "WARNING" },
        "message": "Chênh lệch cần kiểm tra"
    }))
    .unwrap()
}

fn row_set(criterion: &Value) -> CriteriaSet {
    set(&json!({ "kind": "ROW" }), criterion)
}

fn truths(set: &CriteriaSet, records: &[TableRecord]) -> Vec<Truth> {
    evaluate(set, &columns(), &[], records)
        .unwrap()
        .iter()
        .map(|r| r.criteria[0].1)
        .collect()
}

fn errors(set: &CriteriaSet) -> Vec<&'static str> {
    if let Err(e) = set.validate() {
        return e.iter().map(|e| e.code).collect();
    }
    set.check_columns(&columns(), &[])
        .err()
        .unwrap_or_default()
        .iter()
        .map(|e| e.code)
        .collect()
}

fn money(v: i64) -> CellValue {
    CellValue::Money(v)
}

#[test]
fn received_plus_debt_equals_the_order_total() {
    let c = json!({
        "id": "c1", "column": "",
        "test": { "op": "COMPARE", "cmp": "EQ",
                  "left": { "op": "ADD", "left": { "column": "received" }, "right": { "column": "debt" } },
                  "right": { "column": "total" } }
    });
    let s = row_set(&c);
    let records = [
        record(
            1,
            &[
                ("received", money(300)),
                ("debt", money(700)),
                ("total", money(1000)),
            ],
        ),
        record(
            2,
            &[
                ("received", money(300)),
                ("debt", money(600)),
                ("total", money(1000)),
            ],
        ),
        record(3, &[("received", money(300)), ("total", money(1000))]),
        record(
            4,
            &[
                ("received", CellValue::Invalid("BAD")),
                ("debt", money(700)),
                ("total", money(1000)),
            ],
        ),
    ];
    assert_eq!(
        truths(&s, &records),
        [T, F, U, U],
        "a blank or invalid cell is not zero"
    );

    // The author may say what a blank means; an invalid cell stays unknown.
    let mut blank_false = c.clone();
    blank_false["on_missing"] = json!("FALSE");
    assert_eq!(truths(&row_set(&blank_false), &records), [T, F, F, U]);
}

#[test]
fn a_column_compared_with_a_constant_or_another_column() {
    let records = [
        record(1, &[("received", money(0)), ("debt", money(500))]),
        record(2, &[("received", money(500)), ("debt", money(0))]),
    ];
    let gte = row_set(
        &json!({ "id": "c1", "column": "received", "test": { "op": "COMPARE", "cmp": "GTE", "right": { "const": "500" } } }),
    );
    assert_eq!(truths(&gte, &records), [F, T]);
    let ne = row_set(
        &json!({ "id": "c1", "column": "debt", "test": { "op": "COMPARE", "cmp": "NE", "right": { "const": "0" } } }),
    );
    assert_eq!(truths(&ne, &records), [T, F]);
    let lt = row_set(
        &json!({ "id": "c1", "column": "received", "test": { "op": "COMPARE", "cmp": "LT", "right": { "column": "debt" } } }),
    );
    assert_eq!(truths(&lt, &records), [T, F]);
    let between = row_set(
        &json!({ "id": "c1", "column": "debt", "test": { "op": "COMPARE", "cmp": "BETWEEN", "right": { "const": "0" }, "high": { "column": "received" } } }),
    );
    assert_eq!(truths(&between, &records), [F, T]);
}

#[test]
fn division_in_a_comparison() {
    // received ÷ 3 rounded down to whole đồng ≥ 3 333.
    let c = |mode: Value| {
        row_set(&json!({ "id": "c1", "column": "",
            "test": { "op": "COMPARE", "cmp": "EQ",
                      "left": { "op": "DIV", "left": { "column": "received" }, "right": { "const": "3" }, "rounding": mode },
                      "right": { "const": "3333" } } }))
    };
    let records = [
        record(1, &[("received", money(10_000))]),
        record(2, &[("received", money(0))]),
    ];
    assert_eq!(
        truths(&c(json!({ "mode": "DOWN", "scale": 0 })), &records),
        [T, F]
    );
    assert_eq!(
        truths(&c(json!({ "mode": "UP", "scale": 0 })), &records),
        [F, F]
    );
    assert_eq!(
        truths(&c(json!({ "mode": "NONE" })), &records),
        [F, F],
        "exact 3333.33… is not 3333"
    );

    let by_zero = row_set(&json!({ "id": "c1", "column": "",
        "test": { "op": "COMPARE", "cmp": "GT",
                  "left": { "op": "DIV", "left": { "column": "received" }, "right": { "column": "debt" }, "rounding": { "mode": "NONE" } },
                  "right": { "const": "1" } } }));
    let records = [record(1, &[("received", money(10)), ("debt", money(0))])];
    assert_eq!(truths(&by_zero, &records), [U]);
}

#[test]
fn dates_compare_with_dates() {
    let at = |d: u32| {
        CellValue::DateTime(
            NaiveDate::from_ymd_opt(2026, 12, d)
                .unwrap()
                .and_hms_opt(9, 0, 0)
                .unwrap(),
        )
    };
    let s = row_set(
        &json!({ "id": "c1", "column": "paid_at", "test": { "op": "COMPARE", "cmp": "GT", "right": { "column": "sold_at" } } }),
    );
    let records = [
        record(1, &[("sold_at", at(3)), ("paid_at", at(5))]),
        record(2, &[("sold_at", at(3)), ("paid_at", at(3))]),
    ];
    assert_eq!(truths(&s, &records), [T, F]);
}

#[test]
fn kinds_must_match() {
    let compare = |left: Value, right: Value| {
        row_set(
            &json!({ "id": "c1", "column": "", "test": { "op": "COMPARE", "cmp": "EQ", "left": left, "right": right } }),
        )
    };
    let col = |c: &str| json!({ "column": c });
    let cases = [
        (
            json!({ "op": "MUL", "left": col("received"), "right": col("debt") }),
            json!({ "const": "1" }),
        ),
        (
            json!({ "op": "ADD", "left": col("received"), "right": col("qty") }),
            json!({ "const": "1" }),
        ),
        (
            json!({ "op": "DIV", "left": col("qty"), "right": col("received"), "rounding": { "mode": "NONE" } }),
            json!({ "const": "1" }),
        ),
        (col("received"), col("qty")),
        (col("staff"), json!({ "const": "1" })),
        (col("sold_at"), json!({ "const": "1" })),
        (
            json!({ "op": "ADD", "left": col("sold_at"), "right": json!({ "const": "1" }) }),
            col("paid_at"),
        ),
        (json!({ "const": "1" }), json!({ "const": "1" })),
        (col("unknown"), json!({ "const": "1" })),
    ];
    for (left, right) in cases {
        assert_eq!(
            errors(&compare(left.clone(), right)),
            ["CRITERION_EXPR_TYPE"],
            "{left}"
        );
    }
    // Money × number is money; money ÷ money is a ratio (a number).
    let ok = [
        (
            json!({ "op": "MUL", "left": col("received"), "right": col("qty") }),
            col("total"),
        ),
        (
            json!({ "op": "DIV", "left": col("received"), "right": col("total"), "rounding": { "mode": "DOWN", "scale": 2 } }),
            json!({ "const": "0.5" }),
        ),
        (
            json!({ "op": "ABS", "left": json!({ "op": "SUB", "left": col("received"), "right": col("total") }) }),
            json!({ "const": "1000" }),
        ),
    ];
    for (left, right) in ok {
        assert_eq!(
            errors(&compare(left.clone(), right)),
            Vec::<&str>::new(),
            "{left}"
        );
    }
}

#[test]
fn structure_is_bounded_and_complete() {
    let col = |c: &str| json!({ "column": c });
    let test = |t: Value| row_set(&json!({ "id": "c1", "column": "received", "test": t }));
    let cases = [
        json!({ "op": "COMPARE", "cmp": "EQ", "right": { "op": "DIV", "left": col("debt"), "right": { "const": "2" } } }),
        json!({ "op": "COMPARE", "cmp": "EQ", "right": { "op": "ADD", "left": col("debt"), "right": col("total"), "rounding": { "mode": "NONE" } } }),
        json!({ "op": "COMPARE", "cmp": "EQ", "right": { "op": "ABS", "left": col("debt"), "right": col("total") } }),
        json!({ "op": "COMPARE", "cmp": "EQ", "right": { "op": "SUB", "left": col("debt") } }),
        json!({ "op": "COMPARE", "cmp": "EQ", "right": { "op": "DIV", "left": col("debt"), "right": col("total"), "rounding": { "mode": "UP", "scale": 7 } } }),
        json!({ "op": "COMPARE", "cmp": "BETWEEN", "right": { "const": "0" } }),
        json!({ "op": "COMPARE", "cmp": "GT", "right": { "const": "0" }, "high": { "const": "9" } }),
        json!({ "op": "COMPARE", "cmp": "GT", "right": { "const": "1,5" } }),
    ];
    for t in cases {
        assert_eq!(errors(&test(t.clone())), ["CRITERION_EXPR_INVALID"], "{t}");
    }
    // Four levels of arithmetic, and nine columns / numbers, are too many.
    let mut deep = col("debt");
    for _ in 0..4 {
        deep = json!({ "op": "ABS", "left": deep });
    }
    assert_eq!(
        errors(&test(
            json!({ "op": "COMPARE", "cmp": "GT", "right": deep })
        )),
        ["CRITERION_EXPR_INVALID"]
    );
    let mut wide = col("debt");
    for _ in 0..7 {
        wide = json!({ "op": "ADD", "left": wide, "right": col("debt") });
    }
    // 1 (the column) + 8 on the right.
    assert!(
        errors(&test(
            json!({ "op": "COMPARE", "cmp": "GT", "right": wide })
        ))
        .contains(&"CRITERION_EXPR_INVALID")
    );

    // A left expression replaces the column: not both.
    let both = row_set(&json!({ "id": "c1", "column": "received",
        "test": { "op": "COMPARE", "cmp": "GT", "left": col("debt"), "right": { "const": "0" } } }));
    assert_eq!(errors(&both), ["CRITERION_TARGET_INVALID"]);
}

#[test]
fn group_grain_needs_a_quantifier_for_line_columns() {
    let group = json!({ "kind": "GROUP", "key": ["order"] });
    let whole = json!({ "id": "c1", "column": "total", "test": { "op": "COMPARE", "cmp": "GT", "right": { "const": "0" } } });
    assert_eq!(errors(&set(&group, &whole)), Vec::<&str>::new());
    let mut wrong = whole.clone();
    wrong["quantifier"] = json!("ANY_LINE");
    assert_eq!(
        errors(&set(&group, &wrong)),
        ["CRITERION_QUANTIFIER_UNEXPECTED"]
    );

    let line = json!({ "id": "c1", "column": "received", "test": { "op": "COMPARE", "cmp": "GT", "right": { "column": "total" } } });
    assert_eq!(
        errors(&set(&group, &line)),
        ["CRITERION_QUANTIFIER_MISSING"]
    );
    let mut any = line.clone();
    any["quantifier"] = json!("ANY_LINE");
    let s = set(&group, &any);
    let order = |o: &str| ("order", CellValue::Text(o.into()));
    let records = [
        record(
            1,
            &[
                order("HD1"),
                ("received", money(100)),
                ("total", money(150)),
            ],
        ),
        record(
            2,
            &[
                order("HD1"),
                ("received", money(200)),
                ("total", money(150)),
            ],
        ),
        record(
            3,
            &[
                order("HD2"),
                ("received", money(100)),
                ("total", money(150)),
            ],
        ),
    ];
    assert_eq!(
        truths(&s, &records),
        [T, F],
        "HD1 has a line above the total; HD2 has none"
    );
}

#[test]
fn json_round_trips_unchanged() {
    let c = json!({
        "op": "COMPARE", "cmp": "EQ",
        "left": { "op": "DIV", "left": { "column": "received" }, "right": { "const": "3" }, "rounding": { "mode": "DOWN", "scale": 0 } },
        "right": { "column": "total" }
    });
    let test: audit_core::criteria::Test = serde_json::from_value(c.clone()).unwrap();
    assert_eq!(serde_json::to_value(test).unwrap(), c);
    // An unknown field in an operand is refused, not ignored.
    let typo = json!({ "op": "COMPARE", "cmp": "EQ", "right": { "colum": "total" } });
    assert!(serde_json::from_value::<audit_core::criteria::Test>(typo).is_err());
}
