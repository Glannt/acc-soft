//! WF-110 (CR-010 §4.1, §4.5, §5.3, §5.4, §7): criteria sets written as a
//! decision table. Synthetic cells; expected results follow the approved CR
//! (user configuration), not an accounting rule.

use std::collections::BTreeMap;

use audit_core::criteria::{CriteriaSet, Outcome, RecordResult, Truth, UNMATCHED_RULE, evaluate};
use audit_core::finding::Severity;
use import_engine::source_schema::{ColumnSpec, ColumnType};
use import_engine::source_table::{CellValue, TableCell, TableRecord};
use serde_json::{Value, json};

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

fn columns() -> Vec<ColumnSpec> {
    vec![
        spec("order", ColumnType::Code, false),
        spec("staff_name", ColumnType::Text, false),
        spec("paid_amount", ColumnType::Money, false),
        spec("debt_amount", ColumnType::Money, false),
        spec("total", ColumnType::Money, true),
    ]
}

fn money(amount: Option<i64>) -> CellValue {
    amount.map_or(CellValue::Missing, CellValue::Money)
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

fn staff_record(row: u32, staff: Option<&str>, paid: CellValue, debt: CellValue) -> TableRecord {
    let staff = staff.map_or(CellValue::Missing, |s| CellValue::Text(s.into()));
    record(
        row,
        &[
            ("staff_name", staff),
            ("paid_amount", paid),
            ("debt_amount", debt),
        ],
    )
}

/// The WF-105 report rows (`staff_prefix_test`): (paid, debt), `None` = blank.
fn staff_records() -> Vec<TableRecord> {
    let m = |v: Option<i64>| money(v);
    let bad = || CellValue::Invalid("MONEY_INVALID");
    vec![
        staff_record(2, Some("DT-01 An"), m(Some(0)), m(Some(150_000))),
        staff_record(3, Some("DT-02"), m(Some(0)), m(Some(0))),
        staff_record(4, Some("DT-03"), m(Some(50_000)), m(Some(100_000))),
        staff_record(5, Some("DN-01"), m(Some(120_000)), m(Some(0))),
        staff_record(6, Some("DN-02"), m(Some(100_000)), m(Some(20_000))),
        staff_record(7, Some("  dt-04"), m(Some(0)), m(Some(5_000))),
        staff_record(8, Some("dn-05"), m(Some(0)), m(Some(0))),
        staff_record(9, Some("NV-A"), m(Some(10_000)), m(Some(0))),
        staff_record(10, None, m(Some(10_000)), m(Some(0))),
        staff_record(11, Some("DT-05"), m(Some(0)), bad()),
        staff_record(12, Some("DT-06"), m(None), m(Some(100_000))),
        staff_record(13, Some("DN-03"), m(None), m(Some(0))),
        staff_record(14, Some("DT-07"), m(Some(50_000)), bad()),
    ]
}

fn parse(value: &Value) -> CriteriaSet {
    serde_json::from_value(value.clone()).unwrap()
}

type Summary = Vec<(u32, Outcome, Option<Severity>, Vec<String>)>;

/// (row, outcome, severity, rules that are true).
fn summary(results: &[RecordResult]) -> Summary {
    results
        .iter()
        .map(|r| {
            let failed = r
                .rules
                .iter()
                .filter(|(_, t)| *t == Truth::True)
                .map(|(id, _)| id.clone())
                .collect();
            (r.rows[0], r.outcome, r.severity, failed)
        })
        .collect()
}

fn run(set: &CriteriaSet, records: &[TableRecord]) -> Vec<RecordResult> {
    evaluate(set, &columns(), &[], records).unwrap()
}

fn errors(set: &Value) -> Vec<&'static str> {
    let set = parse(set);
    match set.validate() {
        Err(e) => e.iter().map(|e| e.code).collect(),
        Ok(()) => set
            .check_columns(&columns(), &[])
            .err()
            .map(|e| e.iter().map(|e| e.code).collect())
            .unwrap_or_default(),
    }
}

fn compare(cmp: &str, value: &str) -> Value {
    json!({ "op": "COMPARE", "cmp": cmp, "right": { "const": value } })
}

fn starts_with(prefix: &str) -> Value {
    json!({ "op": "STARTS_WITH", "values": [prefix] })
}

fn table(grain: &Value, key_column: &str, table_columns: &Value, rows: &Value) -> Value {
    json!({
        "name": "Loại đơn theo mã nhân viên",
        "grain": grain,
        "criteria": [],
        "combination": {
            "kind": "DECISION_TABLE",
            "key_column": key_column,
            "columns": table_columns,
            "rows": rows,
            "unmatched": { "report": true, "severity": "INFO" }
        },
        "severity": { "INSUFFICIENT_DATA": "INFO" },
        "message": "Dữ liệu chưa đủ để kết luận — cần xác minh với chứng từ nguồn"
    })
}

fn staff_columns() -> Value {
    json!([
        { "id": "debt", "column": "debt_amount" },
        { "id": "paid", "column": "paid_amount" }
    ])
}

/// DT-: Ghi nợ ≠ 0, Thực thu = 0. DN-: Thực thu ≠ 0, Ghi nợ = 0.
fn staff_rows() -> Value {
    json!([
        { "id": "dt", "priority": 10, "name": "Đơn ghi nợ", "key": starts_with("DT-"),
          "cells": { "debt": compare("NE", "0"), "paid": compare("EQ", "0") },
          "message": "Đơn ghi nợ: Ghi nợ cần khác 0 và Thực thu cần bằng 0 — cần kiểm tra",
          "severity": "WARNING" },
        { "id": "dn", "priority": 20, "name": "Đơn thu ngay", "key": starts_with("DN-"),
          "cells": { "paid": compare("NE", "0"), "debt": compare("EQ", "0") },
          "message": "Đơn thu ngay: Thực thu cần khác 0 và Ghi nợ cần bằng 0 — cần kiểm tra",
          "severity": "ERROR" }
    ])
}

fn staff_table() -> Value {
    table(
        &json!({ "kind": "ROW" }),
        "staff_name",
        &staff_columns(),
        &staff_rows(),
    )
}

fn ids(ids: &[&str]) -> Vec<String> {
    ids.iter().map(ToString::to_string).collect()
}

#[test]
fn a_prefix_table_opens_as_a_table_with_the_same_results() {
    let old = parse(&json!({
        "name": "Loại đơn theo mã nhân viên",
        "grain": { "kind": "ROW" },
        "criteria": [],
        "combination": {
            "kind": "PREFIX_TABLE",
            "staff_column": "staff_name",
            "rows": [
                { "prefix": "DT-", "non_zero": "debt_amount", "zero": "paid_amount", "severity": "WARNING" },
                { "prefix": "DN-", "non_zero": "paid_amount", "zero": "debt_amount", "severity": "ERROR" }
            ],
            "unmatched": { "report": true, "severity": "INFO" }
        },
        "severity": { "INSUFFICIENT_DATA": "INFO" },
        "message": "Dữ liệu chưa đủ để kết luận — cần xác minh với chứng từ nguồn"
    }));
    let new = old.prefix_as_table(&columns()).unwrap();
    assert!(matches!(
        serde_json::to_value(&new).unwrap()["combination"]["kind"].as_str(),
        Some("DECISION_TABLE")
    ));
    new.validate().unwrap();
    let old_results = run(&old, &staff_records());
    let new_results = run(&new, &staff_records());
    assert_eq!(summary(&new_results), summary(&old_results));
    // The finding text is the one the old table wrote.
    assert_eq!(
        new.compiled(&columns()).rules()[0].message,
        old.compiled(&columns()).rules()[0].message
    );
    // Any other set is not converted.
    assert!(parse(&staff_table()).prefix_as_table(&columns()).is_none());
}

#[test]
fn a_hand_written_table_checks_each_kind_of_order() {
    use Outcome::{FullMatch as Fail, InsufficientData as Unknown, NoMatch as Pass};
    use Severity::{Error, Info, Warning};
    let set = parse(&staff_table());
    let results = run(&set, &staff_records());
    assert_eq!(
        summary(&results),
        vec![
            (2, Pass, None, ids(&[])),
            (3, Fail, Some(Warning), ids(&["dt"])), // Ghi nợ = 0
            (4, Fail, Some(Warning), ids(&["dt"])), // Thực thu ≠ 0
            (5, Pass, None, ids(&[])),
            (6, Fail, Some(Error), ids(&["dn"])),
            (7, Pass, None, ids(&[])), // lower case, leading spaces
            (8, Fail, Some(Error), ids(&["dn"])),
            (9, Fail, Some(Info), ids(&[UNMATCHED_RULE])),
            (10, Fail, Some(Info), ids(&[UNMATCHED_RULE])), // blank key
            (11, Unknown, Some(Info), ids(&[])),            // invalid Ghi nợ
            (12, Unknown, Some(Info), ids(&[])),            // blank under "= 0"
            (13, Fail, Some(Error), ids(&["dn"])),          // blank under "≠ 0" fails
            (14, Fail, Some(Warning), ids(&["dt"])),
        ]
    );
    let applied: Vec<_> = results
        .iter()
        .map(|r| set.applied_row(r).map(|row| row.id.as_str()))
        .collect();
    assert_eq!(
        applied,
        [
            Some("dt"),
            Some("dt"),
            Some("dt"),
            Some("dn"),
            Some("dn"),
            Some("dt"),
            Some("dn"),
            None,
            None,
            Some("dt"),
            Some("dt"),
            Some("dn"),
            Some("dt")
        ]
    );
    // Compiled ids: `{row}_khoa`, `{row}_{column}`.
    assert_eq!(
        results[0]
            .criteria
            .iter()
            .map(|(id, _)| id.as_str())
            .collect::<Vec<_>>(),
        [
            "dt_khoa", "dt_debt", "dt_paid", "dn_khoa", "dn_debt", "dn_paid"
        ]
    );
}

#[test]
fn the_lowest_priority_number_is_looked_at_first() {
    // Listed out of order: DT-HN (10) before DT- (20).
    let rows = json!([
        { "id": "dt", "priority": 20, "name": "Đơn ghi nợ", "key": starts_with("DT-"),
          "cells": { "debt": compare("NE", "0") },
          "message": "Ghi nợ cần khác 0 — cần kiểm tra", "severity": "WARNING" },
        { "id": "hn", "priority": 10, "name": "Đơn ghi nợ Hà Nội", "key": starts_with("DT-HN"),
          "cells": { "paid": compare("NE", "0") },
          "message": "Thực thu cần khác 0 — cần kiểm tra", "severity": "ERROR" }
    ]);
    let set = parse(&table(
        &json!({ "kind": "ROW" }),
        "staff_name",
        &staff_columns(),
        &rows,
    ));
    let m = |v: i64| money(Some(v));
    let records = [
        // DT-HN: only its own row applies, so Ghi nợ = 0 is fine.
        staff_record(2, Some("DT-HN01"), m(100), m(0)),
        staff_record(3, Some("DT-HN02"), m(0), m(100)),
        staff_record(4, Some("DT-01"), m(100), m(0)),
    ];
    let results = run(&set, &records);
    assert_eq!(
        summary(&results),
        vec![
            (2, Outcome::NoMatch, None, ids(&[])),
            (3, Outcome::FullMatch, Some(Severity::Error), ids(&["hn"])),
            (4, Outcome::FullMatch, Some(Severity::Warning), ids(&["dt"])),
        ]
    );
    let applied = |i: usize| set.applied_row(&results[i]).map(|r| r.name.as_str());
    assert_eq!(applied(0), Some("Đơn ghi nợ Hà Nội"));
    assert_eq!(applied(2), Some("Đơn ghi nợ"));
    // No row is shadowed in this order.
    assert_eq!(set.warnings().len(), 0);
}

#[test]
fn an_unknown_key_leaves_later_rows_without_enough_data() {
    let set = parse(&staff_table());
    let results = run(
        &set,
        &[staff_record(
            2,
            Some("DN-01"),
            money(Some(5)),
            money(Some(0)),
        )],
    );
    assert_eq!(results[0].outcome, Outcome::NoMatch);
    // A key cell that cannot be read (a number in a text column is still
    // text, so use an invalid cell).
    let results = run(
        &set,
        &[record(
            2,
            &[
                ("staff_name", CellValue::Invalid("TEXT_INVALID")),
                ("paid_amount", money(Some(5))),
                ("debt_amount", money(Some(0))),
            ],
        )],
    );
    assert_eq!(results[0].outcome, Outcome::InsufficientData);
    assert!(set.applied_row(&results[0]).is_none());
}

#[test]
fn a_row_without_cells_only_classifies() {
    let rows = json!([
        { "id": "nb", "priority": 10, "name": "Nội bộ", "key": starts_with("NB-"),
          "message": "Đơn nội bộ — cần kiểm tra", "severity": "INFO" },
        { "id": "dt", "priority": 20, "name": "Đơn ghi nợ", "key": starts_with("DT-"),
          "cells": { "debt": compare("NE", "0") },
          "message": "Ghi nợ cần khác 0 — cần kiểm tra", "severity": "WARNING" }
    ]);
    let set = parse(&table(
        &json!({ "kind": "ROW" }),
        "staff_name",
        &staff_columns(),
        &rows,
    ));
    let records = [
        staff_record(2, Some("NB-01"), money(Some(0)), money(Some(0))),
        staff_record(3, Some("NV-01"), money(Some(0)), money(Some(0))),
    ];
    let results = run(&set, &records);
    assert_eq!(
        summary(&results),
        vec![
            (2, Outcome::NoMatch, None, ids(&[])),
            (
                3,
                Outcome::FullMatch,
                Some(Severity::Info),
                ids(&[UNMATCHED_RULE])
            ),
        ]
    );
    assert_eq!(
        set.applied_row(&results[0]).map(|r| r.id.as_str()),
        Some("nb")
    );
    // No rule for "nb": only "dt" and the unmatched rule.
    let rules: Vec<_> = set
        .compiled(&columns())
        .rules()
        .iter()
        .map(|r| r.id.clone())
        .collect();
    assert_eq!(rules, ids(&["dt", UNMATCHED_RULE]));
}

#[test]
fn an_expression_column_compares_a_computed_number() {
    let table_columns = json!([
        { "id": "sum", "expr": { "op": "ADD",
            "left": { "column": "paid_amount" }, "right": { "column": "debt_amount" } } }
    ]);
    let rows = json!([
        { "id": "all", "priority": 10, "name": "Mọi đơn", "key": { "op": "MATCHES", "values": ["*"] },
          "cells": { "sum": { "op": "COMPARE", "cmp": "EQ", "right": { "column": "total" } } },
          "message": "Thực thu + Ghi nợ cần bằng tổng đơn — cần kiểm tra", "severity": "WARNING" }
    ]);
    let set = parse(&table(
        &json!({ "kind": "ROW" }),
        "staff_name",
        &table_columns,
        &rows,
    ));
    let r = |row: u32, paid: Option<i64>, total: i64| {
        record(
            row,
            &[
                ("staff_name", CellValue::Text("NV".into())),
                ("paid_amount", money(paid)),
                ("debt_amount", money(Some(300))),
                ("total", money(Some(total))),
            ],
        )
    };
    let results = run(
        &set,
        &[
            r(2, Some(700), 1000),
            r(3, Some(600), 1000),
            r(4, None, 1000),
        ],
    );
    let outcomes: Vec<_> = results.iter().map(|r| r.outcome).collect();
    assert_eq!(
        outcomes,
        [
            Outcome::NoMatch,
            Outcome::FullMatch,
            // A blank in arithmetic is not 0 (CR-010 §6.2).
            Outcome::InsufficientData
        ]
    );
    // An expression column only takes comparisons.
    let mut bad = rows.clone();
    bad[0]["cells"]["sum"] = json!({ "op": "HAS_VALUE" });
    assert_eq!(
        errors(&table(
            &json!({ "kind": "ROW" }),
            "staff_name",
            &table_columns,
            &bad
        )),
        ["DECISION_TABLE_CELL_INVALID"]
    );
}

#[test]
fn group_grain_reads_the_key_once_per_group() {
    let grain = json!({ "kind": "GROUP", "key": ["order", "staff_name"] });
    let table_columns = json!([
        { "id": "debt", "column": "debt_amount", "quantifier": "ANY_LINE" }
    ]);
    let rows = json!([
        { "id": "dt", "priority": 10, "name": "Đơn ghi nợ", "key": starts_with("DT-"),
          "cells": { "debt": compare("NE", "0") },
          "message": "Có dòng Ghi nợ khác 0 — cần kiểm tra", "severity": "WARNING" }
    ]);
    let value = table(&grain, "staff_name", &table_columns, &rows);
    assert_eq!(errors(&value), Vec::<&str>::new());
    let set = parse(&value);
    let line = |row: u32, order: &str, staff: &str, debt: i64| {
        record(
            row,
            &[
                ("order", CellValue::Text(order.into())),
                ("staff_name", CellValue::Text(staff.into())),
                ("debt_amount", money(Some(debt))),
            ],
        )
    };
    let results = run(
        &set,
        &[
            line(2, "HD1", "DT-01", 0),
            line(3, "HD1", "DT-01", 50),
            line(4, "HD2", "DT-01", 0),
            line(5, "HD2", "DT-01", 0),
        ],
    );
    let outcomes: Vec<_> = results.iter().map(|r| r.outcome).collect();
    assert_eq!(outcomes, [Outcome::NoMatch, Outcome::FullMatch]);

    // A key that is neither a group column nor a whole-group value.
    let other = json!({ "kind": "GROUP", "key": ["order"] });
    assert_eq!(
        errors(&table(&other, "staff_name", &table_columns, &rows)),
        ["DECISION_TABLE_KEY_NOT_FOR_GROUP"]
    );
}

#[test]
fn table_shape_errors_have_stable_codes() {
    let check = |mutate: &dyn Fn(&mut Value), expected: &[&str]| {
        let mut value = staff_table();
        mutate(&mut value);
        assert_eq!(errors(&value), expected, "{value}");
    };
    check(&|_| {}, &[]);
    check(
        &|v| v["severity"]["FULL_MATCH"] = json!("ERROR"),
        &["DECISION_TABLE_SEVERITY_UNEXPECTED"],
    );
    check(
        &|v| v["combination"]["key_column"] = json!(" "),
        &["DECISION_TABLE_KEY_MISSING"],
    );
    check(
        &|v| v["combination"]["columns"] = json!([]),
        &[
            "DECISION_TABLE_COLUMNS_INVALID",
            "DECISION_TABLE_CELL_UNKNOWN",
            "DECISION_TABLE_CELL_UNKNOWN",
            "DECISION_TABLE_CELL_UNKNOWN",
            "DECISION_TABLE_CELL_UNKNOWN",
        ],
    );
    check(
        &|v| v["combination"]["columns"][0]["id"] = json!("khoa"),
        &[
            "DECISION_TABLE_COLUMN_ID_INVALID",
            "DECISION_TABLE_CELL_UNKNOWN",
            "DECISION_TABLE_CELL_UNKNOWN",
        ],
    );
    check(
        &|v| v["combination"]["columns"][1]["id"] = json!("debt"),
        &[
            "DECISION_TABLE_COLUMN_ID_DUPLICATE",
            "DECISION_TABLE_CELL_UNKNOWN",
            "DECISION_TABLE_CELL_UNKNOWN",
        ],
    );
    check(
        &|v| v["combination"]["columns"][0]["column"] = json!(""),
        &["DECISION_TABLE_COLUMN_TARGET_INVALID"],
    );
    check(
        &|v| v["combination"]["columns"][0]["quantifier"] = json!("ANY_LINE"),
        &["CRITERION_QUANTIFIER_UNEXPECTED"],
    );
    check(
        &|v| v["combination"]["rows"] = json!([]),
        &["DECISION_TABLE_ROWS_INVALID"],
    );
    check(
        &|v| v["combination"]["rows"][1]["id"] = json!("Dn"),
        &["DECISION_TABLE_ROW_ID_INVALID"],
    );
    check(
        &|v| v["combination"]["rows"][1]["id"] = json!("dt"),
        &["DECISION_TABLE_ROW_ID_DUPLICATE"],
    );
    check(
        &|v| v["combination"]["rows"][1]["priority"] = json!(1000),
        &["DECISION_TABLE_PRIORITY_INVALID"],
    );
    check(
        &|v| v["combination"]["rows"][1]["priority"] = json!(0),
        &["DECISION_TABLE_PRIORITY_INVALID"],
    );
    check(
        &|v| v["combination"]["rows"][1]["priority"] = json!(10),
        &["DECISION_TABLE_PRIORITY_DUPLICATE"],
    );
    check(
        &|v| v["combination"]["rows"][1]["name"] = json!("  "),
        &["DECISION_TABLE_ROW_NAME_INVALID"],
    );
    check(
        &|v| v["combination"]["rows"][1]["message"] = json!(""),
        &["DECISION_TABLE_MESSAGE_INVALID"],
    );
    check(
        &|v| v["combination"]["rows"][1]["message"] = json!("Nhân viên gian lận"),
        &["DECISION_TABLE_MESSAGE_NOT_NEUTRAL"],
    );
    check(
        &|v| v["combination"]["rows"][1]["cells"]["nope"] = compare("EQ", "0"),
        &["DECISION_TABLE_CELL_UNKNOWN"],
    );
    // A table carries its criteria in the rows.
    check(
        &|v| {
            v["criteria"] =
                json!([{ "id": "c1", "column": "paid_amount", "test": { "op": "HAS_VALUE" } }]);
        },
        &["PREFIX_TABLE_CRITERIA_UNEXPECTED"],
    );
    // Compiled criteria are checked like declared ones (a text test on money).
    check(
        &|v| v["combination"]["rows"][0]["cells"]["debt"] = starts_with("1"),
        &["CRITERION_TEST_NOT_FOR_TYPE"],
    );
}

#[test]
fn only_sure_shadowed_rows_are_warned() {
    let rows = |broad: &str, narrow: &str| {
        json!([
            { "id": "a", "priority": 10, "name": "Rộng", "key": starts_with(broad),
              "cells": { "debt": compare("NE", "0") }, "message": "Cần kiểm tra", "severity": "INFO" },
            { "id": "b", "priority": 20, "name": "Hẹp", "key": starts_with(narrow),
              "cells": { "debt": compare("NE", "0") }, "message": "Cần kiểm tra", "severity": "INFO" }
        ])
    };
    let warnings = |broad: &str, narrow: &str| {
        parse(&table(
            &json!({ "kind": "ROW" }),
            "staff_name",
            &staff_columns(),
            &rows(broad, narrow),
        ))
        .warnings()
        .iter()
        .map(|w| w.code)
        .collect::<Vec<_>>()
    };
    assert_eq!(warnings("DT-", "dt-hn"), ["DECISION_TABLE_ROW_SHADOWED"]);
    assert_eq!(warnings("DT-HN", "DT-"), Vec::<&str>::new());
    assert_eq!(warnings("DT-", "DN-"), Vec::<&str>::new());
    // A catch-all "*" first hides every later row.
    let mut all = rows("DT-", "DN-");
    all[0]["key"] = json!({ "op": "MATCHES", "values": ["*"] });
    let set = parse(&table(
        &json!({ "kind": "ROW" }),
        "staff_name",
        &staff_columns(),
        &all,
    ));
    assert_eq!(set.warnings().len(), 1);
    assert!(set.warnings()[0].message.contains("Hẹp"));
}

#[test]
fn a_table_survives_a_json_round_trip() {
    let value = staff_table();
    let set = parse(&value);
    let back: CriteriaSet = serde_json::from_value(serde_json::to_value(&set).unwrap()).unwrap();
    assert_eq!(back, set);
}
