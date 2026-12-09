//! WF-091 (CR-004 §4.5, D-6, P-4): criteria sets with several rules, and the
//! SALE rules R1–R3 built by configuration only
//! (`tests/fixtures/sale_rules_r1_r3.json`). Synthetic cells; the real 3.12
//! sample test is `#[ignore]`d and prints counts only. Expected results
//! follow the D-6 table (user configuration), not accounting rules.

use std::collections::{BTreeMap, BTreeSet};

use audit_core::criteria::{CriteriaSet, MAX_RULES, Outcome, RecordResult, Truth, evaluate};
use audit_core::definition_store::{self, DefinitionKind};
use audit_core::finding::Severity;
use audit_core::user_steps::{DefRef, FileRef, UserTable, check_file};
use audit_infrastructure::{apply_migrations, open_in_memory};
use import_engine::source_schema::{
    ColumnGroup, ColumnSpec, ColumnType, Layout, SheetSelector, SourceSchema,
};
use import_engine::source_table::{CellValue, SourceTable, TableCell, TableRecord};
use serde_json::{Value, json};
use sha2::{Digest, Sha256};

const FIXTURE: &str = include_str!("fixtures/sale_rules_r1_r3.json");

fn fixture() -> Value {
    serde_json::from_str(FIXTURE).unwrap()
}

fn fixture_set(key: &str) -> CriteriaSet {
    serde_json::from_value(fixture()["criteria_sets"][key].clone()).unwrap()
}

fn fixture_groups() -> Vec<ColumnGroup> {
    serde_json::from_value(fixture()["column_groups"].clone()).unwrap()
}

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

/// The columns of the `hdct_theo_don` schema the rules read.
fn columns() -> Vec<ColumnSpec> {
    vec![
        column("ma_hoa_don", "Mã hóa đơn", ColumnType::Code, false),
        column("ten_hang", "Tên hàng", ColumnType::Text, false),
        column("giam_gia_pct", "Giảm giá %", ColumnType::Percent, false),
        column("giam_gia", "Giảm giá", ColumnType::Money, false),
        column(
            "giam_gia_hoa_don",
            "Giảm giá hóa đơn",
            ColumnType::Money,
            true,
        ),
    ]
}

fn schema(columns: Vec<ColumnSpec>) -> SourceSchema {
    SourceSchema {
        name: "Hóa đơn chi tiết".into(),
        code: "HDCT".into(),
        sheet: SheetSelector::First,
        layout: Layout::Header { header_row: None },
        row_filter: None,
        columns,
        group_key: vec!["ma_hoa_don".into()],
        computed_columns: Vec::new(),
        column_groups: fixture_groups(),
    }
}

fn text(value: &str) -> CellValue {
    CellValue::Text(value.into())
}

fn money(amount: i64) -> CellValue {
    CellValue::Money(amount)
}

fn invalid() -> CellValue {
    CellValue::Invalid("MONEY_NOT_A_NUMBER")
}

/// One line; `None` leaves a cell blank.
fn line(
    row: u32,
    code: &str,
    product: Option<&str>,
    pct: Option<CellValue>,
    discount: Option<CellValue>,
    invoice_discount: Option<CellValue>,
) -> TableRecord {
    let mut cells = vec![("ma_hoa_don", Some(text(code)))];
    cells.push(("ten_hang", product.map(text)));
    cells.push(("giam_gia_pct", pct));
    cells.push(("giam_gia", discount));
    cells.push(("giam_gia_hoa_don", invoice_discount));
    let cells: BTreeMap<String, TableCell> = cells
        .into_iter()
        .filter_map(|(key, value)| {
            value.map(|value| {
                let raw = match &value {
                    CellValue::Text(t) | CellValue::Decimal(t) => Some(t.clone()),
                    CellValue::Money(m) => Some(m.to_string()),
                    _ => Some("x".into()),
                };
                (
                    key.to_string(),
                    TableCell {
                        raw,
                        value,
                        column: "A".into(),
                        row: None,
                    },
                )
            })
        })
        .collect();
    TableRecord {
        row,
        cells,
        group_rows: Vec::new(),
    }
}

/// The D-6 cases, one order each (row = source row).
fn lines() -> Vec<TableRecord> {
    let pct = |p: &str| Some(CellValue::Decimal(p.into()));
    vec![
        // HD1: SALE, no line discount, invoice discount → R2 only.
        line(2, "HD1", Some("Áo SALE"), None, None, Some(money(20_000))),
        // HD2: not SALE + line discount + invoice discount → R3.
        line(
            3,
            "HD2",
            Some("Áo thun"),
            None,
            Some(money(5_000)),
            Some(money(10_000)),
        ),
        // HD3: SALE without any discount → passes.
        line(4, "HD3", Some("Quần SALE"), None, None, None),
        // HD4: SALE + line discount % → R1.
        line(
            5,
            "HD4",
            Some("Mũ (Sale)"),
            pct("10"),
            Some(money(3_000)),
            None,
        ),
        // HD5: blank product name and blank discounts → passes; blank name with
        // a line discount → cannot conclude R1.
        line(6, "HD5", None, None, None, None),
        line(7, "HD5", None, None, Some(money(1_000)), None),
        // HD6: SALE with an invalid line discount → insufficient data, not a pass.
        line(8, "HD6", Some("Áo SALE"), None, Some(invalid()), None),
        // HD7: SALE line + a discounted non-SALE line + invoice discount → R3 on
        // line 10, R2 on the order.
        line(9, "HD7", Some("Áo SALE"), None, None, Some(money(10_000))),
        line(
            10,
            "HD7",
            Some("Quần"),
            None,
            Some(money(5_000)),
            Some(money(10_000)),
        ),
        // HD8: SALE, invoice discount written as 0 → no discount, passes.
        line(
            11,
            "HD8",
            Some("Áo SALE"),
            pct("0"),
            Some(money(0)),
            Some(money(0)),
        ),
        // HD9: SALE with an invalid invoice discount → R2 cannot conclude.
        line(12, "HD9", Some("Áo SALE"), None, None, Some(invalid())),
        // HD10: WHOLESALE is not the word SALE; line + invoice discount → R3.
        line(
            13,
            "HD10",
            Some("Áo WHOLESALE"),
            pct("5"),
            None,
            Some(money(1_000)),
        ),
    ]
}

const T: Truth = Truth::True;
const F: Truth = Truth::False;
const U: Truth = Truth::Unknown;

fn rule_truths(result: &RecordResult) -> Vec<Truth> {
    result.rules.iter().map(|(_, truth)| *truth).collect()
}

#[test]
fn r1_and_r3_by_line() {
    let set = fixture_set("sale_theo_dong");
    let results = evaluate(&set, &columns(), &fixture_groups(), &lines()).unwrap();
    let got: Vec<(u32, Vec<Truth>, Outcome, Option<Severity>)> = results
        .iter()
        .map(|r| (r.rows[0], rule_truths(r), r.outcome, r.severity))
        .collect();
    let warn = Some(Severity::Warning);
    let info = Some(Severity::Info);
    assert_eq!(
        got,
        vec![
            (2, vec![F, F], Outcome::NoMatch, None),
            (3, vec![F, T], Outcome::FullMatch, warn),
            (4, vec![F, F], Outcome::NoMatch, None),
            (5, vec![T, F], Outcome::FullMatch, warn),
            (6, vec![F, F], Outcome::NoMatch, None),
            (7, vec![U, F], Outcome::InsufficientData, info),
            (8, vec![U, F], Outcome::InsufficientData, info),
            (9, vec![F, F], Outcome::NoMatch, None),
            (10, vec![F, T], Outcome::FullMatch, warn),
            (11, vec![F, F], Outcome::NoMatch, None),
            (12, vec![F, F], Outcome::NoMatch, None),
            (13, vec![F, T], Outcome::FullMatch, warn),
        ]
    );
    assert!(
        results
            .iter()
            .all(|r| r.rules.iter().map(|(id, _)| id.as_str()).eq(["r1", "r3"]))
    );
}

#[test]
fn r2_by_order() {
    let set = fixture_set("sale_theo_don");
    let results = evaluate(&set, &columns(), &fixture_groups(), &lines()).unwrap();
    let got: Vec<(String, Vec<u32>, Truth, Outcome)> = results
        .iter()
        .map(|r| {
            (
                r.group.as_ref().unwrap().join(""),
                r.rows.clone(),
                r.rules[0].1,
                r.outcome,
            )
        })
        .collect();
    let row = |code: &str, rows: &[u32], truth, outcome| {
        (code.to_string(), rows.to_vec(), truth, outcome)
    };
    assert_eq!(
        got,
        vec![
            row("HD1", &[2], T, Outcome::FullMatch),
            row("HD2", &[3], F, Outcome::NoMatch),
            row("HD3", &[4], F, Outcome::NoMatch),
            row("HD4", &[5], F, Outcome::NoMatch),
            // Blank names: "any line SALE" is unknown, but no invoice discount.
            row("HD5", &[6, 7], F, Outcome::NoMatch),
            row("HD6", &[8], F, Outcome::NoMatch),
            row("HD7", &[9, 10], T, Outcome::FullMatch),
            row("HD8", &[11], F, Outcome::NoMatch),
            row("HD9", &[12], U, Outcome::InsufficientData),
            row("HD10", &[13], F, Outcome::NoMatch),
        ]
    );
}

#[test]
fn failing_orders_across_both_sets() {
    let groups = fixture_groups();
    let lines = lines();
    let code_of = |row: u32| {
        lines.iter().find(|l| l.row == row).unwrap().cells["ma_hoa_don"]
            .raw
            .clone()
            .unwrap()
    };
    let mut failing = BTreeSet::new();
    for r in evaluate(&fixture_set("sale_theo_dong"), &columns(), &groups, &lines).unwrap() {
        if r.outcome == Outcome::FullMatch {
            failing.insert(code_of(r.rows[0]));
        }
    }
    for r in evaluate(&fixture_set("sale_theo_don"), &columns(), &groups, &lines).unwrap() {
        if r.outcome == Outcome::FullMatch {
            failing.insert(r.group.unwrap().join(""));
        }
    }
    assert_eq!(
        failing.into_iter().collect::<Vec<_>>(),
        ["HD1", "HD10", "HD2", "HD4", "HD7"]
    );
}

fn user_table(records: Vec<TableRecord>) -> UserTable {
    let def = DefRef {
        key: "hdct_theo_don".into(),
        version: 1,
        sha256: "s".repeat(64),
    };
    UserTable {
        file: FileRef {
            file_name: "hdct.xlsx".into(),
            sha256: "f".repeat(64),
            sheet: "Sheet1".into(),
            schema: def,
        },
        schema: schema(columns()),
        columns: columns(),
        table: SourceTable {
            sheet: "Sheet1".into(),
            header_row: Some(1),
            records,
            blank_rows: 0,
            filtered_rows: 0,
            issues: Vec::new(),
        },
    }
}

fn criteria_ref(key: &str) -> DefRef {
    DefRef {
        key: key.into(),
        version: 1,
        sha256: "c".repeat(64),
    }
}

#[test]
fn one_finding_per_failing_record_with_its_rules_and_source_rows() {
    let input = user_table(lines());
    let set = fixture_set("sale_theo_don");
    let (findings, outcomes) =
        check_file("r2", &criteria_ref("sale_theo_don"), &set, &input).unwrap();
    // HD1, HD7 fail R2; HD9 is insufficient data (INFO, the set's message).
    assert_eq!(findings.len(), 3);
    assert_eq!(outcomes.len(), 10);
    let hd7 = findings
        .iter()
        .find(|f| f.evidence["record"] == "HD7")
        .unwrap();
    assert_eq!(hd7.severity, Severity::Warning);
    assert_eq!(
        hd7.message,
        "Đơn có sản phẩm SALE nhưng có giảm giá hóa đơn"
    );
    assert_eq!(hd7.evidence["rules"], json!({ "r2": "TRUE" }));
    assert_eq!(
        hd7.evidence["failed_rules"],
        json!([{
            "id": "r2",
            "name": "R2 · Đơn có SALE và giảm giá hóa đơn",
            "message": "Đơn có sản phẩm SALE nhưng có giảm giá hóa đơn",
            "severity": "WARNING"
        }])
    );
    assert_eq!(hd7.evidence["sources"][0]["rows"], json!([9, 10]));
    assert_eq!(hd7.evidence["record_ref"]["rows"], json!([9, 10]));
    let hd9 = findings
        .iter()
        .find(|f| f.evidence["record"] == "HD9")
        .unwrap();
    assert_eq!(hd9.severity, Severity::Info);
    assert_eq!(hd9.message, "Dữ liệu chưa đủ để kết luận");
    assert_eq!(hd9.evidence["failed_rules"], json!([]));
    // The stored outcome keeps the criteria results (criterion_result) and
    // points at the same record as its finding.
    let outcome = outcomes
        .iter()
        .find(|o| o.record_ref == hd7.evidence["record_ref"])
        .unwrap();
    assert!(outcome.has_finding);
    assert_eq!(
        outcome.criteria,
        vec![("co_sale".into(), T), ("giam_hd".into(), T)]
    );
}

/// Two rules failing on one record: one finding, both rules listed, the most
/// severe severity.
#[test]
fn several_failing_rules_make_one_finding_at_the_most_severe_level() {
    let mut definition = fixture()["criteria_sets"]["sale_theo_dong"].clone();
    definition["combination"]["rules"] = json!([
        { "id": "a", "name": "Có giảm giá sản phẩm", "expr": { "op": "CRITERION", "id": "giam_sp" },
          "message": "Có giảm giá trên sản phẩm", "severity": "INFO" },
        { "id": "b", "name": "Có giảm giá hóa đơn", "expr": { "op": "CRITERION", "id": "giam_hd" },
          "message": "Có giảm giá hóa đơn", "severity": "ERROR" },
        { "id": "c", "name": "Hàng SALE", "expr": { "op": "CRITERION", "id": "sale" },
          "message": "Hàng SALE", "severity": "WARNING" }
    ]);
    let set: CriteriaSet = serde_json::from_value(definition).unwrap();
    let input = user_table(vec![line(
        3,
        "HD2",
        Some("Áo thun"),
        None,
        Some(money(5_000)),
        Some(money(10_000)),
    )]);
    let (findings, outcomes) = check_file("x", &criteria_ref("x"), &set, &input).unwrap();
    assert_eq!(findings.len(), 1);
    assert_eq!(findings[0].severity, Severity::Error);
    assert_eq!(
        findings[0].message,
        "Có giảm giá trên sản phẩm; Có giảm giá hóa đơn"
    );
    assert_eq!(
        findings[0].evidence["rules"],
        json!({ "a": "TRUE", "b": "TRUE", "c": "FALSE" })
    );
    let failed: Vec<&str> = findings[0].evidence["failed_rules"]
        .as_array()
        .unwrap()
        .iter()
        .map(|r| r["id"].as_str().unwrap())
        .collect();
    assert_eq!(failed, ["a", "b"]);
    assert_eq!(outcomes[0].severity, Some(Severity::Error));
    assert_eq!(outcomes[0].outcome, Outcome::FullMatch);
}

/// A set saved before WF-091 (the seed's R1, one expression) is read, stored
/// and evaluated as before, and gives the same results as the same check
/// written as one rule.
#[test]
fn a_set_saved_before_wf091_is_unchanged_and_reads_as_one_rule() {
    let old = json!({
        "name": "R1 · SALE không giảm giá sản phẩm",
        "grain": { "kind": "ROW" },
        "criteria": [
            { "id": "sale", "column": "ten_hang", "test": { "op": "CONTAINS_KEYWORD", "keywords": ["SALE"] }, "on_missing": "UNKNOWN" },
            { "id": "giam_pct", "column": "giam_gia_pct", "test": { "op": "HAS_VALUE" }, "on_missing": "FALSE" },
            { "id": "giam_tien", "column": "giam_gia", "test": { "op": "HAS_VALUE" }, "on_missing": "FALSE" }
        ],
        "combination": { "kind": "EXPRESSION", "expr": { "op": "AND", "items": [
            { "op": "CRITERION", "id": "sale" },
            { "op": "OR", "items": [{ "op": "CRITERION", "id": "giam_pct" }, { "op": "CRITERION", "id": "giam_tien" }] }
        ] } },
        "severity": { "FULL_MATCH": "WARNING", "INSUFFICIENT_DATA": "INFO" },
        "message": "Không khớp theo quy tắc đã cấu hình: sản phẩm SALE có giảm giá trên sản phẩm"
    });
    let parsed: CriteriaSet = serde_json::from_value(old.clone()).unwrap();
    assert_eq!(parsed.rules().len(), 0);
    assert_eq!(serde_json::to_value(&parsed).unwrap(), old);

    // Stored SHA-256 = SHA-256 of the same canonical text as before.
    let mut conn = open_in_memory().unwrap();
    apply_migrations(&mut conn).unwrap();
    definition_store::save_draft(
        &mut conn,
        DefinitionKind::CriteriaSet,
        "sale_r1",
        &old,
        None,
    )
    .unwrap();
    let stored = definition_store::load(&conn, DefinitionKind::CriteriaSet, "sale_r1", 1).unwrap();
    let expected: String = Sha256::digest(old.to_string().as_bytes())
        .iter()
        .fold(String::new(), |hex, b| hex + &format!("{b:02x}"));
    assert_eq!(stored.sha256, expected);
    assert_eq!(stored.definition, old);

    // Results: no rule column, same as before; the one-rule form agrees.
    let old_results = evaluate(&parsed, &columns(), &[], &lines()).unwrap();
    assert!(old_results.iter().all(|r| r.rules.is_empty()));
    assert!(
        serde_json::to_value(&old_results[0])
            .unwrap()
            .get("rules")
            .is_none()
    );
    let mut one_rule = old.clone();
    one_rule["combination"] = json!({ "kind": "RULES", "rules": [{
        "id": "r1", "name": "R1", "expr": old["combination"]["expr"],
        "message": old["message"], "severity": "WARNING"
    }] });
    one_rule["severity"] = json!({ "INSUFFICIENT_DATA": "INFO" });
    let one_rule: CriteriaSet = serde_json::from_value(one_rule).unwrap();
    let new_results = evaluate(&one_rule, &columns(), &[], &lines()).unwrap();
    for (a, b) in old_results.iter().zip(&new_results) {
        assert_eq!(
            (&a.rows, &a.criteria, a.outcome, a.severity),
            (&b.rows, &b.criteria, b.outcome, b.severity)
        );
    }
    // The old set's findings carry no rule fields.
    let (findings, _) = check_file(
        "r1",
        &criteria_ref("sale_r1"),
        &parsed,
        &user_table(lines()),
    )
    .unwrap();
    assert_ne!(findings.len(), 0);
    assert!(findings.iter().all(|f| f.evidence.get("rules").is_none()
        && f.evidence.get("failed_rules").is_none()
        && f.message == old["message"]));
}

fn codes(set: &Value) -> Vec<&'static str> {
    let set: CriteriaSet = serde_json::from_value(set.clone()).unwrap();
    let mut codes: Vec<&'static str> = set.validate().unwrap_err().iter().map(|e| e.code).collect();
    codes.sort_unstable();
    codes.dedup();
    codes
}

#[test]
fn rule_limits_and_problems_have_stable_codes() {
    let base = fixture()["criteria_sets"]["sale_theo_dong"].clone();
    let rule = |id: &str, expr: Value| json!({ "id": id, "name": "Luật", "expr": expr, "message": "Chênh lệch cần kiểm tra", "severity": "WARNING" });
    let leaf = json!({ "op": "CRITERION", "id": "sale" });
    let with_rules = |rules: Vec<Value>| {
        let mut set = base.clone();
        set["combination"]["rules"] = Value::Array(rules);
        set
    };

    assert_eq!(codes(&with_rules(Vec::new())), ["RULES_COUNT_INVALID"]);
    let many: Vec<Value> = (0..=MAX_RULES)
        .map(|i| rule(&format!("r{i}"), leaf.clone()))
        .collect();
    assert_eq!(codes(&with_rules(many)), ["RULES_COUNT_INVALID"]);
    let max: Vec<Value> = (0..MAX_RULES)
        .map(|i| rule(&format!("r{i}"), leaf.clone()))
        .collect();
    let set: CriteriaSet = serde_json::from_value(with_rules(max)).unwrap();
    assert!(set.validate().is_ok());

    // Six levels: NOT NOT NOT NOT NOT leaf.
    let mut deep = leaf.clone();
    for _ in 0..5 {
        deep = json!({ "op": "NOT", "item": deep });
    }
    assert_eq!(
        codes(&with_rules(vec![rule("r1", deep)])),
        ["EXPRESSION_TOO_DEEP"]
    );
    assert_eq!(
        codes(&with_rules(vec![rule(
            "r1",
            json!({ "op": "CRITERION", "id": "nope" })
        )])),
        ["EXPRESSION_CRITERION_UNKNOWN"]
    );
    assert_eq!(
        codes(&with_rules(vec![
            rule("r1", leaf.clone()),
            rule("r1", leaf.clone())
        ])),
        ["RULE_ID_DUPLICATE"]
    );
    assert_eq!(
        codes(&with_rules(vec![rule("R 1", leaf.clone())])),
        ["RULE_ID_INVALID"]
    );
    let mut nameless = rule("r1", leaf.clone());
    nameless["name"] = json!("  ");
    assert_eq!(codes(&with_rules(vec![nameless])), ["RULE_NAME_INVALID"]);
    let mut silent = rule("r1", leaf.clone());
    silent["message"] = json!("");
    assert_eq!(codes(&with_rules(vec![silent])), ["RULE_MESSAGE_INVALID"]);
    let mut loaded = rule("r1", leaf.clone());
    loaded["message"] = json!("Nghi gian lận");
    assert_eq!(
        codes(&with_rules(vec![loaded])),
        ["RULE_MESSAGE_NOT_NEUTRAL"]
    );
    let mut full = base.clone();
    full["severity"] = json!({ "FULL_MATCH": "ERROR" });
    assert_eq!(codes(&full), ["RULES_FULL_MATCH_SEVERITY_UNEXPECTED"]);
    // A rule with a severity outside the allowlist does not parse.
    let mut odd = with_rules(vec![rule("r1", leaf)]);
    odd["combination"]["rules"][0]["severity"] = json!("FATAL");
    assert!(serde_json::from_value::<CriteriaSet>(odd).is_err());
}

#[test]
fn the_fixture_round_trips_and_evaluates_deterministically() {
    for key in ["sale_theo_dong", "sale_theo_don"] {
        let raw = fixture()["criteria_sets"][key].clone();
        let set = fixture_set(key);
        assert_eq!(serde_json::to_value(&set).unwrap(), raw);
        let first = evaluate(&set, &columns(), &fixture_groups(), &lines()).unwrap();
        assert_eq!(
            first,
            evaluate(&set, &columns(), &fixture_groups(), &lines()).unwrap()
        );
    }
}

/// Real export (gitignored). Applies R1–R3 from the fixture; prints counts
/// only. CR-004 §2: 43 lines with a line discount, 103 SALE lines with no
/// discount, no order with both line and invoice discount → 0 failing orders.
#[test]
#[ignore = "needs samples/local/HOA DON NGAY 3.12.26.xlsx"]
fn r1_to_r3_on_the_real_3_12_invoice_detail() {
    let path = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../samples/local/HOA DON NGAY 3.12.26.xlsx");
    assert!(path.exists(), "real sample not present");
    let real = schema(columns());
    real.validate().unwrap();
    let (sheet, range) = import_engine::workbook::read_sheet(&path, &real.sheet).unwrap();
    let table = import_engine::source_table::read_table(&range, &sheet, &real);
    assert!(table.is_usable());
    let groups = fixture_groups();
    let by_line = evaluate(
        &fixture_set("sale_theo_dong"),
        &columns(),
        &groups,
        &table.records,
    )
    .unwrap();
    let by_order = evaluate(
        &fixture_set("sale_theo_don"),
        &columns(),
        &groups,
        &table.records,
    )
    .unwrap();
    let truth = |r: &RecordResult, id: &str| {
        r.criteria
            .iter()
            .find(|(c, _)| c == id)
            .map(|(_, t)| *t)
            .unwrap()
    };
    let count = |f: &dyn Fn(&RecordResult) -> bool| by_line.iter().filter(|r| f(r)).count();
    let sale_lines = count(&|r| truth(r, "sale") == T);
    let line_discount = count(&|r| truth(r, "giam_sp") == T);
    let sale_with_discount = count(&|r| truth(r, "sale") == T && truth(r, "giam_sp") == T);
    let both_discounts = count(&|r| truth(r, "giam_sp") == T && truth(r, "giam_hd") == T);
    let rule_fails = |results: &[RecordResult], id: &str| {
        results
            .iter()
            .filter(|r| r.rules.iter().any(|(rule, t)| rule == id && *t == T))
            .count()
    };
    let code_of = |row: u32| {
        table
            .records
            .iter()
            .find(|l| l.row == row)
            .and_then(|l| l.cells.get("ma_hoa_don"))
            .and_then(|c| c.raw.clone())
            .unwrap_or_default()
    };
    let mut failing: BTreeSet<String> = by_line
        .iter()
        .filter(|r| r.outcome == Outcome::FullMatch)
        .map(|r| code_of(r.rows[0]))
        .collect();
    failing.extend(
        by_order
            .iter()
            .filter(|r| r.outcome == Outcome::FullMatch)
            .filter_map(|r| r.group.as_ref().map(|g| g.join(" · "))),
    );
    let insufficient = |results: &[RecordResult]| {
        results
            .iter()
            .filter(|r| r.outcome == Outcome::InsufficientData)
            .count()
    };
    eprintln!(
        "lines={} orders={} sale_lines={sale_lines} line_discount_lines={line_discount} sale_with_line_discount={sale_with_discount} lines_with_both_discounts={both_discounts} r1_lines={} r3_lines={} r2_orders={} insufficient_lines={} insufficient_orders={} failing_orders={}",
        table.records.len(),
        by_order.len(),
        rule_fails(&by_line, "r1"),
        rule_fails(&by_line, "r3"),
        rule_fails(&by_order, "r2"),
        insufficient(&by_line),
        insufficient(&by_order),
        failing.len(),
    );
    assert_eq!(by_order.len(), 301);
    assert_eq!(sale_lines, 103);
    assert_eq!(line_discount, 43);
    assert_eq!(sale_with_discount, 0);
    assert_eq!(both_discounts, 0);
    assert_eq!(failing.len(), 0);
}

// ---------------------------------------------------------------------------
// WF-124 (CR-014): the same R1–R3 written as Nếu – thì rules (CONDITIONAL).

const CONDITIONAL: &str = include_str!("fixtures/sale_rules_conditional.json");

fn conditional_set() -> CriteriaSet {
    let fixture: Value = serde_json::from_str(CONDITIONAL).unwrap();
    serde_json::from_value(fixture["criteria_set"].clone()).unwrap()
}

type Summary = (
    Vec<u32>,
    Option<Vec<String>>,
    Vec<Truth>,
    Outcome,
    Option<Severity>,
);

/// CR-014 §3.7: `lines()` without the three records a CONDITIONAL set cannot
/// conclude (row 7: blank name; row 8, row 12: invalid amount).
fn determined_lines() -> Vec<TableRecord> {
    lines()
        .into_iter()
        .filter(|l| ![7, 8, 12].contains(&l.row))
        .collect()
}

fn summary(results: &[RecordResult]) -> Vec<Summary> {
    results
        .iter()
        .map(|r| {
            (
                r.rows.clone(),
                r.group.clone(),
                rule_truths(r),
                r.outcome,
                r.severity,
            )
        })
        .collect()
}

/// One CONDITIONAL set gives, record by record, what the two RULES sets give:
/// the line records of R1/R3, then each order of R2 at its first row.
#[test]
fn conditional_sale_set_matches_the_two_rules_sets() {
    let groups = fixture_groups();
    let lines = determined_lines();
    let mut old = evaluate(&fixture_set("sale_theo_dong"), &columns(), &groups, &lines).unwrap();
    old.extend(evaluate(&fixture_set("sale_theo_don"), &columns(), &groups, &lines).unwrap());
    old.sort_by_key(|r| r.rows[0]);

    let new = evaluate(&conditional_set(), &columns(), &groups, &lines).unwrap();
    assert_eq!(summary(&new), summary(&old));
    // R2's OPTIONAL target makes no rule: an order record has R2's one rule.
    let ids = |r: &RecordResult| r.rules.iter().map(|(id, _)| id.clone()).collect::<Vec<_>>();
    assert_eq!(ids(&new[0]), ["r1.giam_sp", "r3.giam_hd"]);
    assert_eq!(ids(&new[1]), ["r2.giam_hd"]);
}

#[test]
fn conditional_findings_carry_each_rule_message() {
    let input = user_table(determined_lines());
    let (findings, _) =
        check_file("sale", &criteria_ref("sale"), &conditional_set(), &input).unwrap();
    let order = findings
        .iter()
        .find(|f| f.evidence["record"] == "HD7")
        .unwrap();
    assert_eq!(
        order.evidence["failed_rules"],
        json!([{
            "id": "r2.giam_hd",
            "name": "R2 · Đơn có SALE và giảm giá hóa đơn",
            "message": "Đơn có sản phẩm SALE nhưng có giảm giá hóa đơn",
            "severity": "WARNING"
        }])
    );
    let line10 = findings
        .iter()
        .find(|f| {
            f.evidence["record_ref"]["rows"] == json!([10])
                && f.evidence["record_ref"]["group"].is_null()
        })
        .unwrap();
    assert_eq!(line10.message, "Giảm giá hai lần (sản phẩm và hóa đơn)");
}

/// CR-014 §3.4, cell by cell: `w` is the "Nếu" criterion, `b` the next one.
/// "x" makes a criterion true, "y" false, a blank unknown.
#[test]
fn conditional_actions_follow_the_cr014_table() {
    let cols = vec![
        column("w", "Nếu", ColumnType::Text, false),
        column("b", "Tiếp theo", ColumnType::Text, false),
    ];
    let cell = |value: Truth| match value {
        Truth::True => Some("x"),
        Truth::False => Some("y"),
        Truth::Unknown => None,
    };
    let all = [T, F, U];
    let records: Vec<TableRecord> = all
        .iter()
        .flat_map(|w| all.iter().map(move |b| (*w, *b)))
        .enumerate()
        .map(|(i, (w, b))| {
            let mut record = line(u32::try_from(i).unwrap() + 2, "X", None, None, None, None);
            record.cells.clear();
            for (key, value) in [("w", cell(w)), ("b", cell(b))] {
                if let Some(value) = value {
                    record.cells.insert(
                        key.into(),
                        TableCell {
                            raw: Some(value.into()),
                            value: text(value),
                            column: "A".into(),
                            row: None,
                        },
                    );
                }
            }
            record
        })
        .collect();
    // Each record alone: `None` = the run stops (CR-014 §3.7).
    let outcomes = |action: &str, when: bool, otherwise: bool| -> Vec<Option<Outcome>> {
        let set: CriteriaSet = serde_json::from_value(json!({
            "name": "Bảng CR-014",
            "grain": { "kind": "ROW" },
            "criteria": [
                { "id": "w", "label": "W", "column": "w", "test": { "op": "EQUALS", "value": "x" } },
                { "id": "b", "label": "B", "column": "b", "test": { "op": "EQUALS", "value": "x" } }
            ],
            "combination": { "kind": "CONDITIONAL", "rules": [{
                "id": "r", "name": "R", "scope": "ROW",
                "when": if when { json!([{ "criterion": "w", "holds": true }]) } else { json!([]) },
                "then": [{ "criterion": "b", "action": action, "message": "Cần kiểm tra",
                           "otherwise_message": "Cần kiểm tra (ngược lại)" }],
                "otherwise": otherwise,
                "severity": "WARNING"
            }]},
            "severity": { "INSUFFICIENT_DATA": "INFO" },
            "message": "Dữ liệu chưa đủ để kết luận"
        }))
        .unwrap();
        set.validate().unwrap();
        records
            .iter()
            .map(|record| {
                evaluate(&set, &cols, &[], std::slice::from_ref(record))
                    .ok()
                    .map(|results| results[0].outcome)
            })
            .collect()
    };
    let (fail, pass, unk) = (Some(Outcome::FullMatch), Some(Outcome::NoMatch), None);
    // Order of the records: (w, b) = TT TF TU FT FF FU UT UF UU.
    assert_eq!(
        outcomes("FORBID", true, false),
        [fail, pass, unk, pass, pass, pass, unk, pass, unk]
    );
    assert_eq!(
        outcomes("REQUIRE", true, false),
        [pass, fail, unk, pass, pass, pass, pass, unk, unk]
    );
    assert_eq!(outcomes("OPTIONAL", true, false), [pass; 9]);
    // Ngược lại: "Nếu" false → the opposite action on the same criterion.
    assert_eq!(
        outcomes("FORBID", true, true),
        [fail, pass, unk, pass, fail, unk, unk, unk, unk]
    );
    assert_eq!(
        outcomes("REQUIRE", true, true),
        [pass, fail, unk, fail, pass, unk, unk, unk, unk]
    );
    assert_eq!(outcomes("OPTIONAL", true, true), [pass; 9]);
    // Luôn luôn (no condition): only the next criterion counts.
    assert_eq!(
        outcomes("FORBID", false, false),
        [fail, pass, unk, fail, pass, unk, fail, pass, unk]
    );
}

/// CR-014 §3.7: a record the rules cannot conclude stops the whole run; every
/// such place is listed (row, column, criterion, reason), never a cell value.
#[test]
fn conditional_undetermined_records_stop_the_run_with_each_place() {
    let groups = fixture_groups();
    let mut lines = lines();
    // A SALE line without an invoice code: R2 (by order) cannot place it.
    let mut keyless = line(14, "X", Some("Áo SALE"), None, None, Some(money(1_000)));
    keyless.cells.remove("ma_hoa_don");
    lines.push(keyless);
    let errors = evaluate(&conditional_set(), &columns(), &groups, &lines).unwrap_err();
    let got: Vec<(&str, &str)> = errors
        .iter()
        .map(|e| (e.code, e.message.as_str()))
        .collect();
    assert_eq!(
        got,
        [
            (
                "CONDITIONAL_CELL_BLANK",
                "Dòng 7, cột “Tên hàng” — tiêu chí “Sản phẩm SALE” (quy tắc R1 · SALE có giảm giá sản phẩm): ô trống, tiêu chí đặt ô trống là không xác định."
            ),
            (
                "CONDITIONAL_CELL_INVALID",
                "Dòng 8, cột A “Giảm giá” — tiêu chí “Có giảm giá sản phẩm” (quy tắc R1 · SALE có giảm giá sản phẩm): ô sai định dạng (MONEY_NOT_A_NUMBER)."
            ),
            (
                "CONDITIONAL_CELL_INVALID",
                "Dòng 12, cột A “Giảm giá hóa đơn” — tiêu chí “Có giảm giá hóa đơn” (quy tắc R2 · Đơn có SALE và giảm giá hóa đơn, nhóm HD9): ô sai định dạng (MONEY_NOT_A_NUMBER)."
            ),
            (
                "CONDITIONAL_GROUP_KEY_BLANK",
                "Dòng 14: cột nhóm “Mã hóa đơn” trống, không xét được quy tắc theo nhóm (quy tắc R2 · Đơn có SALE và giảm giá hóa đơn)."
            ),
        ]
    );
    // The same stop in a workflow step.
    let input = user_table(lines);
    assert!(check_file("sale", &criteria_ref("sale"), &conditional_set(), &input).is_err());
}

/// CR-014 §3.7: at most 100 places, then one line with how many more.
#[test]
fn conditional_undetermined_places_are_capped() {
    let lines: Vec<TableRecord> = (0..150)
        .map(|i| {
            line(
                i + 2,
                &format!("HD{i}"),
                Some("Áo SALE"),
                None,
                Some(invalid()),
                None,
            )
        })
        .collect();
    let errors = evaluate(&conditional_set(), &columns(), &fixture_groups(), &lines).unwrap_err();
    assert_eq!(errors.len(), 101);
    assert!(
        errors[..100]
            .iter()
            .all(|e| e.code == "CONDITIONAL_CELL_INVALID")
    );
    assert_eq!(errors[100].code, "CONDITIONAL_UNDETERMINED_MORE");
    assert_eq!(errors[100].message, "Còn 50 chỗ không xác định khác.");
}

#[test]
fn conditional_problems_have_stable_codes() {
    let base: Value = serde_json::from_str::<Value>(CONDITIONAL).unwrap()["criteria_set"].clone();
    assert!(conditional_set().validate().is_ok());
    let with = |edit: &dyn Fn(&mut Value)| {
        let mut set = base.clone();
        edit(&mut set);
        codes(&set)
    };
    assert_eq!(
        with(&|s| s["combination"]["rules"] = json!([])),
        ["CONDITIONAL_RULES_COUNT_INVALID"]
    );
    assert_eq!(
        with(&|s| s["combination"]["rules"][0]["when"][0]["criterion"] = json!("nope")),
        ["RULE_CRITERION_UNKNOWN"]
    );
    assert_eq!(
        with(&|s| s["combination"]["rules"][0]["then"][0]["criterion"] = json!("nope")),
        ["RULE_CRITERION_UNKNOWN"]
    );
    assert_eq!(
        with(&|s| s["grain"] = json!({ "kind": "ROW" })),
        ["RULE_SCOPE_NEEDS_GROUP"]
    );
    assert_eq!(
        with(&|s| s["combination"]["rules"][0]["when"][0]["quantifier"] = json!("ANY_LINE")),
        ["RULE_QUANTIFIER_UNEXPECTED"]
    );
    let four = json!([
        { "criterion": "sale" }, { "criterion": "giam_sp" },
        { "criterion": "giam_hd" }, { "criterion": "sale", "holds": false }
    ]);
    assert_eq!(
        with(&|s| s["combination"]["rules"][0]["when"] = four.clone()),
        ["RULE_CONDITIONS_TOO_MANY"]
    );
    assert_eq!(
        with(&|s| s["combination"]["rules"][0]["then"] = json!([])),
        ["RULE_TARGETS_COUNT_INVALID"]
    );
    assert_eq!(
        with(&|s| {
            let target = s["combination"]["rules"][1]["then"][1].clone();
            s["combination"]["rules"][1]["then"][0] = target;
        }),
        ["RULE_TARGET_DUPLICATE"]
    );
    assert_eq!(
        with(&|s| {
            s["combination"]["rules"][0]["when"] = json!([]);
            s["combination"]["rules"][0]["otherwise"] = json!(true);
            s["combination"]["rules"][0]["then"][0]["otherwise_message"] = json!("Cần kiểm tra");
        }),
        ["RULE_OTHERWISE_NEEDS_CONDITION"]
    );
    assert_eq!(
        with(&|s| s["combination"]["rules"][0]["otherwise"] = json!(true)),
        ["RULE_MESSAGE_INVALID"]
    );
    assert_eq!(
        with(&|s| s["combination"]["rules"][0]["then"][0]["message"] = json!("")),
        ["RULE_MESSAGE_INVALID"]
    );
    assert_eq!(
        with(&|s| s["criteria"][0]["label"] = json!(" ")),
        ["CRITERION_LABEL_INVALID"]
    );
    assert_eq!(
        with(&|s| s["criteria"][0]["quantifier"] = json!("ANY_LINE")),
        ["CRITERION_QUANTIFIER_UNEXPECTED"]
    );
    // A line column in a GROUP rule needs "ít nhất 1 dòng / mọi dòng":
    // checked against the columns, with the existing code.
    let mut set = base.clone();
    set["combination"]["rules"][1]["when"][0]
        .as_object_mut()
        .unwrap()
        .remove("quantifier");
    let set: CriteriaSet = serde_json::from_value(set).unwrap();
    let errors = set
        .check_columns(&columns(), &fixture_groups())
        .unwrap_err();
    assert!(
        errors
            .iter()
            .any(|e| e.code == "CRITERION_QUANTIFIER_MISSING")
    );
}
