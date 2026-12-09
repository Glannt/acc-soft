//! WF-109 (CR-010 §5): text-match tests of a criteria set.

use std::collections::BTreeMap;
use std::time::Instant;

use audit_core::criteria::{CriteriaSet, OnMissing, Test, Truth, evaluate, test_value};
use audit_core::operators::{TextOp, text_matches};
use import_engine::source_schema::{ColumnSpec, ColumnType};
use import_engine::source_table::{CellValue, TableCell, TableRecord};
use serde_json::{Value, json};

const T: Truth = Truth::True;
const F: Truth = Truth::False;
const U: Truth = Truth::Unknown;

fn test(op: &str, values: &[&str]) -> Test {
    serde_json::from_value(json!({ "op": op, "values": values })).unwrap()
}

fn on(test: &Test, cell: &str) -> Truth {
    test_value(test, &CellValue::Text(cell.into()), OnMissing::Unknown)
}

#[test]
fn each_text_operator() {
    let starts = test("STARTS_WITH", &["DT-"]);
    assert_eq!(on(&starts, "DT-01"), T);
    assert_eq!(on(&starts, "  dt-01 "), T, "trimmed, any case");
    assert_eq!(on(&starts, "DN-01"), F);

    let ends = test("ENDS_WITH", &["-HN"]);
    assert_eq!(on(&ends, "DT-01-HN"), T);
    assert_eq!(on(&ends, "DT-01-HCM"), F);

    let contains = test("CONTAINS", &["chuyển khoản"]);
    assert_eq!(on(&contains, "Thanh toán Chuyển khoản"), T);
    assert_eq!(on(&test("NOT_CONTAINS", &["test"]), "Đơn TEST"), F);
    assert_eq!(on(&test("NOT_CONTAINS", &["test"]), "Đơn thật"), T);

    assert_eq!(on(&test("TEXT_EQ", &["DT-01"]), "dt-01"), T);
    assert_eq!(on(&test("TEXT_EQ", &["DT-01"]), "DT-012"), F);
    assert_eq!(on(&test("TEXT_NE", &["DT-01"]), "DT-02"), T);
    assert_eq!(on(&test("TEXT_NE", &["DT-01"]), "dt-01"), F);
}

#[test]
fn several_values_any_one_for_positive_none_for_negative() {
    let starts = test("STARTS_WITH", &["DT-", "DN-"]);
    assert_eq!(on(&starts, "DN-07"), T);
    assert_eq!(on(&starts, "NV-07"), F);
    let ne = test("TEXT_NE", &["TM", "Tiền mặt"]);
    assert_eq!(on(&ne, "tiền mặt"), F);
    assert_eq!(on(&ne, "CK"), T);
}

#[test]
fn case_sensitive_when_asked() {
    let exact: Test = serde_json::from_value(
        json!({ "op": "STARTS_WITH", "values": ["DT-"], "case_sensitive": true }),
    )
    .unwrap();
    assert_eq!(on(&exact, "DT-01"), T);
    assert_eq!(on(&exact, "dt-01"), F);
}

#[test]
fn patterns_with_star_question_mark_and_escapes() {
    let m = |pattern: &str, cell: &str| on(&test("MATCHES", &[pattern]), cell);
    assert_eq!(m("DT-*", "DT-01"), T);
    assert_eq!(m("DT-*", "DT-"), T, "* may be empty");
    assert_eq!(m("*-HN", "DT-01-HN"), T);
    assert_eq!(m("*-HN", "DT-01-HN2"), F);
    assert_eq!(m("*abc*", "xxABCyy"), T);
    assert_eq!(m("DT-??-*", "DT-01-HN"), T);
    assert_eq!(m("DT-??-*", "DT-1-HN"), F, "? is exactly one character");
    assert_eq!(m("DT", "DT"), T);
    assert_eq!(m("DT", "DT-01"), F, "no * = whole value");
    assert_eq!(m("a\\*b", "a*b"), T);
    assert_eq!(m("a\\*b", "axb"), F);
    assert_eq!(m("a\\?", "a?"), T);
    assert_eq!(m("a\\\\b", "a\\b"), T);
    assert_eq!(m("Đ*N", "đơn"), T, "Vietnamese letters fold case too");
}

#[test]
fn a_hard_pattern_finishes_quickly() {
    // Backtracking matchers take exponential time on this; ours is bounded.
    let pattern = "*a*a*a*a*a*a*a*a*a*a*a*a*b";
    let cell = "a".repeat(5_000);
    let start = Instant::now();
    assert!(!text_matches(TextOp::Matches, &[pattern.into()], false, &cell).unwrap());
    assert!(start.elapsed().as_secs() < 2);
}

#[test]
fn blank_invalid_and_numbers() {
    let starts = test("STARTS_WITH", &["DT-"]);
    assert_eq!(
        test_value(&starts, &CellValue::Missing, OnMissing::Unknown),
        U
    );
    assert_eq!(
        test_value(&starts, &CellValue::Missing, OnMissing::False),
        F,
        "author's choice"
    );
    assert_eq!(
        test_value(&starts, &CellValue::Invalid("BAD"), OnMissing::False),
        U,
        "invalid is always unknown"
    );
    assert_eq!(
        test_value(&starts, &CellValue::Money(5), OnMissing::Unknown),
        U
    );
}

fn set(test: &Value) -> CriteriaSet {
    serde_json::from_value(json!({
        "name": "Mã nhân viên",
        "grain": { "kind": "ROW" },
        "criteria": [{ "id": "c1", "column": "staff", "test": test }],
        "combination": { "kind": "EXPRESSION", "expr": { "op": "CRITERION", "id": "c1" } },
        "severity": { "FULL_MATCH": "WARNING" },
        "message": "Mã nhân viên cần kiểm tra"
    }))
    .unwrap()
}

fn codes(set: &CriteriaSet) -> Vec<&'static str> {
    set.validate()
        .err()
        .unwrap_or_default()
        .iter()
        .map(|e| e.code)
        .collect()
}

#[test]
fn saving_checks_the_values_and_patterns() {
    assert_eq!(
        codes(&set(
            &json!({ "op": "MATCHES", "values": ["DT-*", "*-HN"] })
        )),
        Vec::<&str>::new()
    );
    let many: Vec<String> = (0..21).map(|i| format!("V{i}")).collect();
    for bad in [
        json!({ "op": "STARTS_WITH", "values": [] }),
        json!({ "op": "STARTS_WITH", "values": ["  "] }),
        json!({ "op": "STARTS_WITH", "values": ["DT-", "dt-"] }),
        json!({ "op": "STARTS_WITH", "values": ["x".repeat(41)] }),
        json!({ "op": "STARTS_WITH", "values": many }),
    ] {
        assert_eq!(codes(&set(&bad)), ["CRITERION_VALUES_INVALID"], "{bad}");
    }
    // Different case is a different value when case matters.
    assert_eq!(
        codes(&set(
            &json!({ "op": "TEXT_EQ", "values": ["DT-", "dt-"], "case_sensitive": true })
        )),
        Vec::<&str>::new()
    );
    for bad in ["a\\b", "abc\\"] {
        assert_eq!(
            codes(&set(&json!({ "op": "MATCHES", "values": [bad] }))),
            ["CRITERION_PATTERN_INVALID"],
            "{bad}"
        );
    }
}

fn spec(key: &str, data_type: ColumnType) -> ColumnSpec {
    ColumnSpec {
        key: key.into(),
        label: Some(key.into()),
        letter: None,
        data_type,
        required: false,
        group_value: false,
    }
}

#[test]
fn text_tests_are_for_text_and_code_columns() {
    let starts = set(&json!({ "op": "STARTS_WITH", "values": ["DT-"] }));
    assert!(
        starts
            .check_columns(&[spec("staff", ColumnType::Text)], &[])
            .is_ok()
    );
    assert!(
        starts
            .check_columns(&[spec("staff", ColumnType::Code)], &[])
            .is_ok()
    );
    let errors = starts
        .check_columns(&[spec("staff", ColumnType::Money)], &[])
        .unwrap_err();
    assert_eq!(errors[0].code, "CRITERION_TEST_NOT_FOR_TYPE");
    assert!(
        errors[0].message.contains("STARTS_WITH"),
        "{}",
        errors[0].message
    );
}

fn record(row: u32, staff: CellValue) -> TableRecord {
    let cell = TableCell {
        raw: None,
        value: staff,
        column: "A".into(),
        row: None,
    };
    TableRecord {
        row,
        cells: BTreeMap::from([("staff".to_string(), cell)]),
        group_rows: Vec::new(),
    }
}

#[test]
fn a_set_flags_the_matching_rows() {
    let set = set(&json!({ "op": "MATCHES", "values": ["DT-*"] }));
    let records = [
        record(1, CellValue::Text("DT-01".into())),
        record(2, CellValue::Text("DN-01".into())),
        record(3, CellValue::Missing),
    ];
    let results = evaluate(&set, &[spec("staff", ColumnType::Text)], &[], &records).unwrap();
    let truths: Vec<Truth> = results.iter().map(|r| r.criteria[0].1).collect();
    assert_eq!(truths, [T, F, U]);
}

#[test]
fn json_stays_short_and_old_tests_are_unchanged() {
    // `case_sensitive: false` is not written, so the default needs no field.
    let written = serde_json::to_value(test("STARTS_WITH", &["DT-"])).unwrap();
    assert_eq!(written, json!({ "op": "STARTS_WITH", "values": ["DT-"] }));
    // Tests saved before WF-109 read and write back the same.
    for old in [
        json!({ "op": "EQUALS", "value": "x" }),
        json!({ "op": "IN_LIST", "values": ["a", "b"] }),
        json!({ "op": "PREFIX_IN", "prefixes": ["DT-"] }),
        json!({ "op": "CONTAINS_KEYWORD", "keywords": ["SALE"] }),
    ] {
        let read: Test = serde_json::from_value(old.clone()).unwrap();
        assert_eq!(serde_json::to_value(read).unwrap(), old);
    }
}
