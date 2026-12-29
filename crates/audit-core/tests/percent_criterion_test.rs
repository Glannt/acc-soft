//! ×, ÷ and % in a criterion, as the criterion dialog stores them (owner,
//! 29/12/2026). Synthetic numbers; the user's own configuration, no accounting rule.

use audit_core::criteria::{CriteriaSet, Truth, evaluate};
use import_engine::source_schema::{ColumnSpec, ColumnType};
use import_engine::source_table::{CellValue, TableCell, TableRecord};
use serde_json::{Value, json};

/// The truth of `column giam = right` for one line of (giam, tong).
fn judged(right: &Value, giam: i64, tong: i64) -> Result<Truth, &'static str> {
    let set: CriteriaSet = serde_json::from_value(json!({
        "name": "Bộ", "message": "Cần kiểm tra", "severity": {},
        "criteria": [{
            "id": "c", "label": "Giảm giá", "column": "giam", "on_missing": "UNKNOWN",
            "test": { "op": "COMPARE", "cmp": "EQ", "right": right }
        }],
        "combination": { "kind": "CONDITIONAL", "rules": [{
            "id": "r", "name": "Luật", "severity": "WARNING", "when": [],
            "then": [{ "criterion": "c", "action": "REQUIRE", "message": "Chênh lệch cần kiểm tra" }]
        }] }
    }))
    .unwrap();
    let columns = ["giam", "tong"].map(|key| ColumnSpec {
        key: key.into(),
        label: None,
        letter: None,
        data_type: ColumnType::Money,
        required: false,
    });
    let cell = |amount: i64| TableCell {
        raw: Some(amount.to_string()),
        value: CellValue::Money(amount),
        column: "A".into(),
        row: None,
    };
    let record = TableRecord {
        row: 2.into(),
        cells: [("giam".into(), cell(giam)), ("tong".into(), cell(tong))].into(),
        group_rows: Vec::new(),
        parts: Vec::new(),
    };
    evaluate(&set, &columns, &[record])
        .map(|result| result[0].criteria[0].1)
        .map_err(|errors| errors[0].code)
}

#[test]
fn a_column_is_compared_with_a_percentage_of_another() {
    let five = json!({ "op": "MUL", "left": { "column": "tong" }, "right": { "const": "0.05" } });
    assert_eq!(judged(&five, 165_750, 3_315_000), Ok(Truth::True));
    assert_eq!(judged(&five, 165_749, 3_315_000), Ok(Truth::False));
    // Exact, nothing is rounded: 5 % of 3.315.001 is no whole đồng.
    assert_eq!(judged(&five, 165_750, 3_315_001), Ok(Truth::False));
}

#[test]
fn a_column_is_compared_with_a_quotient() {
    let by = |divisor: &str| json!({ "op": "DIV", "left": { "column": "tong" }, "right": { "const": divisor }, "rounding": { "mode": "NONE" } });
    assert_eq!(judged(&by("1.1"), 100_000, 110_000), Ok(Truth::True));
    // Nothing divides by zero: the check stops and names the cell, no guess.
    assert_eq!(
        judged(&by("0"), 0, 110_000),
        Err("CONDITIONAL_CELL_NOT_FOR_TEST")
    );
}
