//! WF-105 (CR-008 §4.4, phần B): a criteria set stored as a table of staff
//! code prefixes (`PREFIX_TABLE`), checked on the end-of-day report. For a
//! record whose staff value starts with a row's prefix, the row's ≠ 0 column
//! must be non-zero and its = 0 column zero. Synthetic cells and a synthetic
//! end-of-day workbook; the expected results follow the approved CR (user
//! configuration), not an accounting rule. The real 3.12 test is ignored and
//! prints counts only.

mod common;

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

use audit_core::criteria::{CriteriaSet, Outcome, RecordResult, Truth, UNMATCHED_RULE, evaluate};
use audit_core::definition_store::{self, DefinitionKind};
use audit_core::finding::Severity;
use audit_core::repository::load_run;
use audit_core::user_steps::{DefRef, FileRef, UserTable, check_file};
use audit_core::workflow_store::{create_workflow, run_from_editor};
use import_engine::source_schema::{ColumnSpec, ColumnType, Layout, SheetSelector, SourceSchema};
use import_engine::source_table::{CellValue, SourceTable, TableCell, TableRecord};
use rust_xlsxwriter::Workbook;
use serde_json::{Value, json};
use workflow_engine::execute::RunStatus;

fn column(key: &str, label: &str, data_type: ColumnType) -> ColumnSpec {
    ColumnSpec {
        key: key.into(),
        label: Some(label.into()),
        letter: None,
        data_type,
        required: false,
        group_value: false,
    }
}

/// The end-of-day columns the table reads (keys of the preset).
fn columns() -> Vec<ColumnSpec> {
    vec![
        column("document_code", "Mã chứng từ", ColumnType::Code),
        column("staff_name", "Nhân viên", ColumnType::Text),
        column("paid_amount", "Thực thu", ColumnType::Money),
        column("debt_amount", "Ghi nợ", ColumnType::Money),
    ]
}

fn cell(value: CellValue) -> TableCell {
    TableCell {
        raw: None,
        value,
        column: "A".into(),
        row: None,
    }
}

fn money(amount: Option<i64>) -> CellValue {
    amount.map_or(CellValue::Missing, CellValue::Money)
}

fn record(row: u32, staff: Option<&str>, paid: CellValue, debt: CellValue) -> TableRecord {
    let staff = staff.map_or(CellValue::Missing, |s| CellValue::Text(s.into()));
    TableRecord {
        row,
        cells: BTreeMap::from([
            (
                "document_code".to_string(),
                cell(CellValue::Text(format!("HD{row}"))),
            ),
            ("staff_name".to_string(), cell(staff)),
            ("paid_amount".to_string(), cell(paid)),
            ("debt_amount".to_string(), cell(debt)),
        ]),
        group_rows: Vec::new(),
    }
}

/// DT- (Ghi nợ ≠ 0, Thực thu = 0) and DN- (Thực thu ≠ 0, Ghi nợ = 0).
fn table_set(report_unmatched: bool) -> Value {
    json!({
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
            "unmatched": { "report": report_unmatched, "severity": "INFO" }
        },
        "severity": { "INSUFFICIENT_DATA": "INFO" },
        "message": "Dữ liệu chưa đủ để kết luận — cần xác minh với chứng từ nguồn"
    })
}

fn parse(value: &Value) -> CriteriaSet {
    serde_json::from_value(value.clone()).unwrap()
}

/// Rows 2–14 of a synthetic report. (paid, debt): `None` = blank cell.
fn records() -> Vec<TableRecord> {
    let m = |v: Option<i64>| money(v);
    vec![
        record(2, Some("DT-01 An"), m(Some(0)), m(Some(150_000))),
        record(3, Some("DT-02"), m(Some(0)), m(Some(0))),
        record(4, Some("DT-03"), m(Some(50_000)), m(Some(100_000))),
        record(5, Some("DN-01"), m(Some(120_000)), m(Some(0))),
        record(6, Some("DN-02"), m(Some(100_000)), m(Some(20_000))),
        record(7, Some("  dt-04"), m(Some(0)), m(Some(5_000))),
        record(8, Some("dn-05"), m(Some(0)), m(Some(0))),
        record(9, Some("NV-A"), m(Some(10_000)), m(Some(0))),
        record(10, None, m(Some(10_000)), m(Some(0))),
        record(
            11,
            Some("DT-05"),
            m(Some(0)),
            CellValue::Invalid("MONEY_INVALID"),
        ),
        record(12, Some("DT-06"), m(None), m(Some(100_000))),
        record(13, Some("DN-03"), m(None), m(Some(0))),
        record(
            14,
            Some("DT-07"),
            m(Some(50_000)),
            CellValue::Invalid("MONEY_INVALID"),
        ),
    ]
}

/// (row, outcome, severity, rules that are true).
fn summary(results: &[RecordResult]) -> Vec<(u32, Outcome, Option<Severity>, Vec<String>)> {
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

#[test]
fn each_prefix_row_passes_fails_or_lacks_data() {
    use Outcome::{FullMatch as Fail, InsufficientData as Unknown, NoMatch as Pass};
    use Severity::{Error, Info, Warning};
    let set = parse(&table_set(true));
    let results = evaluate(&set, &columns(), &[], &records()).unwrap();
    let ids = |ids: &[&str]| ids.iter().map(ToString::to_string).collect::<Vec<_>>();
    assert_eq!(
        summary(&results),
        vec![
            (2, Pass, None, ids(&[])),                      // DT- pass
            (3, Fail, Some(Warning), ids(&["m1"])),         // DT-: Ghi nợ = 0
            (4, Fail, Some(Warning), ids(&["m1"])),         // DT-: Thực thu ≠ 0
            (5, Pass, None, ids(&[])),                      // DN- pass
            (6, Fail, Some(Error), ids(&["m2"])),           // DN-: Ghi nợ ≠ 0
            (7, Pass, None, ids(&[])),                      // lower case, leading spaces
            (8, Fail, Some(Error), ids(&["m2"])),           // dn-: Thực thu = 0
            (9, Fail, Some(Info), ids(&[UNMATCHED_RULE])),  // no prefix
            (10, Fail, Some(Info), ids(&[UNMATCHED_RULE])), // blank staff
            (11, Unknown, Some(Info), ids(&[])),            // invalid Ghi nợ
            (12, Unknown, Some(Info), ids(&[])),            // blank Thực thu (= 0 unknown)
            (13, Fail, Some(Error), ids(&["m2"])),          // blank Thực thu is not ≠ 0
            (14, Fail, Some(Warning), ids(&["m1"])),        // invalid Ghi nợ, Thực thu ≠ 0
        ]
    );
    // The criteria a record is judged on are the compiled tests.
    assert_eq!(
        results[1]
            .criteria
            .iter()
            .map(|(id, _)| id.as_str())
            .collect::<Vec<_>>(),
        [
            "m1",
            "m1_khac_0",
            "m1_bang_0",
            "m2",
            "m2_khac_0",
            "m2_bang_0"
        ]
    );

    // Reporting off: unmatched records make no finding, the rest is unchanged.
    let quiet = parse(&table_set(false));
    let quiet = summary(&evaluate(&quiet, &columns(), &[], &records()).unwrap());
    let mut expected = summary(&results);
    for row in &mut expected[7..9] {
        *row = (row.0, Pass, None, Vec::new());
    }
    assert_eq!(quiet, expected);
}

#[test]
fn findings_name_the_prefix_and_columns_and_never_the_staff_value() {
    let set = parse(&table_set(true));
    let input = UserTable {
        file: FileRef {
            file_name: "bc.xls".into(),
            sha256: "f".repeat(64),
            sheet: "Sheet1".into(),
            schema: DefRef {
                key: "bc".into(),
                version: 1,
                sha256: "s".repeat(64),
            },
        },
        schema: daily_schema(),
        columns: columns(),
        table: SourceTable {
            sheet: "Sheet1".into(),
            header_row: Some(1),
            records: records(),
            blank_rows: 0,
            filtered_rows: 0,
            issues: Vec::new(),
        },
    };
    let criteria = DefRef {
        key: "loai-don".into(),
        version: 1,
        sha256: "c".repeat(64),
    };
    let (findings, outcomes) = check_file("kiem-tra", &criteria, &set, &input).unwrap();
    assert_eq!(outcomes.len(), 13);
    assert_eq!(findings.len(), 10);
    let of_row = |row: u32| {
        findings
            .iter()
            .find(|f| f.evidence["sources"][0]["rows"] == json!([row]))
            .unwrap()
    };
    assert_eq!(
        of_row(3).message,
        "Nhân viên mã DT-: Ghi nợ cần khác 0 và Thực thu cần bằng 0 — cần kiểm tra"
    );
    assert_eq!(of_row(3).evidence["failed_rules"][0]["name"], "Mẫu DT-");
    assert_eq!(
        of_row(6).message,
        "Nhân viên mã DN-: Thực thu cần khác 0 và Ghi nợ cần bằng 0 — cần kiểm tra"
    );
    assert_eq!(of_row(9).severity, Severity::Info);
    assert_eq!(
        of_row(9).evidence["failed_rules"][0]["name"],
        "Chưa xác định loại"
    );
    assert_eq!(of_row(11).message, set.message);
    assert_eq!(of_row(11).evidence["outcome"], "INSUFFICIENT_DATA");
    let text = format!("{findings:?}");
    for staff in ["DT-01", "DT-02", "DN-02", "NV-A", " An"] {
        assert!(!text.contains(staff), "{staff}");
    }
}

fn codes(set: &Value) -> Vec<&'static str> {
    let set = parse(set);
    let mut codes: Vec<&'static str> = set.validate().unwrap_err().iter().map(|e| e.code).collect();
    codes.sort_unstable();
    codes.dedup();
    codes
}

fn column_codes(set: &Value) -> Vec<&'static str> {
    let set = parse(set);
    set.validate().unwrap();
    let mut codes: Vec<&'static str> = set
        .check_columns(&columns(), &[])
        .unwrap_err()
        .iter()
        .map(|e| e.code)
        .collect();
    codes.sort_unstable();
    codes.dedup();
    codes
}

#[test]
#[allow(clippy::too_many_lines)]
fn table_problems_have_stable_codes() {
    let with = |path: &[&str], value: Value| {
        let mut set = table_set(true);
        let mut at = &mut set;
        for key in path {
            at = if let Ok(i) = key.parse::<usize>() {
                &mut at[i]
            } else {
                &mut at[*key]
            };
        }
        *at = value;
        set
    };
    let rows = ["combination", "rows"];
    let first_row = |field: &'static str| ["combination", "rows", "0", field];
    let line = |prefix: &str| json!({ "prefix": prefix, "non_zero": "debt_amount", "zero": "paid_amount", "severity": "INFO" });

    assert!(parse(&table_set(true)).validate().is_ok());
    assert_eq!(
        codes(&with(&rows, json!([]))),
        ["PREFIX_TABLE_ROWS_INVALID"]
    );
    let many: Vec<Value> = (0..51).map(|i| line(&format!("P{i:02}-"))).collect();
    assert_eq!(
        codes(&with(&rows, json!(many))),
        ["PREFIX_TABLE_ROWS_INVALID"]
    );
    let fifty: Vec<Value> = (0..50).map(|i| line(&format!("P{i:02}-"))).collect();
    assert!(parse(&with(&rows, json!(fifty))).validate().is_ok());
    assert_eq!(
        codes(&with(&first_row("prefix"), json!("  "))),
        ["PREFIX_TABLE_PREFIX_INVALID"]
    );
    assert_eq!(
        codes(&with(&first_row("prefix"), json!("X".repeat(41)))),
        ["PREFIX_TABLE_PREFIX_INVALID"]
    );
    assert_eq!(
        codes(&with(&first_row("prefix"), json!("dn-"))),
        ["PREFIX_TABLE_PREFIX_DUPLICATE"]
    );
    assert_eq!(
        codes(&with(&first_row("prefix"), json!("DN-HN"))),
        ["PREFIX_TABLE_PREFIX_OVERLAP"]
    );
    assert_eq!(
        codes(&with(&first_row("prefix"), json!("D"))),
        ["PREFIX_TABLE_PREFIX_OVERLAP"]
    );
    assert_eq!(
        codes(&with(&first_row("zero"), json!("debt_amount"))),
        ["PREFIX_TABLE_SAME_COLUMN"]
    );
    assert_eq!(
        codes(&with(&first_row("zero"), json!(""))),
        ["PREFIX_TABLE_COLUMN_MISSING"]
    );
    assert_eq!(
        codes(&with(&["combination", "staff_column"], json!(" "))),
        ["PREFIX_TABLE_COLUMN_MISSING"]
    );
    assert_eq!(
        codes(&with(
            &["grain"],
            json!({ "kind": "GROUP", "key": ["document_code"] })
        )),
        ["PREFIX_TABLE_GRAIN_INVALID"]
    );
    assert_eq!(
        codes(&with(&["severity"], json!({ "FULL_MATCH": "ERROR" }))),
        ["PREFIX_TABLE_SEVERITY_UNEXPECTED"]
    );
    assert_eq!(
        codes(&with(
            &["criteria"],
            json!([{ "id": "c1", "column": "staff_name", "test": { "op": "HAS_VALUE" } }])
        )),
        ["PREFIX_TABLE_CRITERIA_UNEXPECTED"]
    );
    assert_eq!(
        codes(&with(&["message"], json!("Nghi gian lận"))),
        ["CRITERIA_MESSAGE_NOT_NEUTRAL"]
    );
    // Severities outside the allowlist do not parse; the store says DEFINITION_SHAPE_INVALID.
    for path in [
        first_row("severity").as_slice(),
        &["combination", "unmatched", "severity"],
    ] {
        let odd = with(path, json!("FATAL"));
        assert!(serde_json::from_value::<CriteriaSet>(odd.clone()).is_err());
        let mut conn = common::database();
        let error =
            definition_store::save_draft(&mut conn, DefinitionKind::CriteriaSet, "x", &odd, None)
                .unwrap_err();
        assert!(
            format!("{error:?}").contains("DEFINITION_SHAPE_INVALID"),
            "{error:?}"
        );
    }

    // Columns: present, staff text / code, the two others money / number.
    assert_eq!(
        column_codes(&with(&first_row("non_zero"), json!("nope"))),
        ["PREFIX_TABLE_COLUMN_UNKNOWN"]
    );
    assert_eq!(
        column_codes(&with(
            &["combination", "staff_column"],
            json!("paid_amount")
        )),
        ["PREFIX_TABLE_COLUMN_TYPE"]
    );
    assert_eq!(
        column_codes(&with(&first_row("zero"), json!("staff_name"))),
        ["PREFIX_TABLE_COLUMN_TYPE"]
    );
    assert!(
        evaluate(
            &parse(&with(&first_row("zero"), json!("staff_name"))),
            &columns(),
            &[],
            &records()
        )
        .is_err()
    );
}

#[test]
fn the_table_is_stored_as_a_table_and_older_sets_are_untouched() {
    let raw = table_set(true);
    let set = parse(&raw);
    assert_eq!(serde_json::to_value(&set).unwrap(), raw);
    assert!(
        set.rules().is_empty(),
        "the stored form keeps no compiled rules"
    );
    let mut conn = common::database();
    definition_store::save_draft(
        &mut conn,
        DefinitionKind::CriteriaSet,
        "loai-don",
        &raw,
        None,
    )
    .unwrap();
    let stored = definition_store::load(&conn, DefinitionKind::CriteriaSet, "loai-don", 1).unwrap();
    assert_eq!(stored.definition, raw);
    // Deterministic.
    assert_eq!(
        evaluate(&set, &columns(), &[], &records()).unwrap(),
        evaluate(&set, &columns(), &[], &records()).unwrap()
    );

    // Any other set evaluates as itself (no copy, no change).
    let old = parse(&common::criteria_check(
        "Thực thu khác 0",
        &json!([{ "id": "c1", "column": "paid_amount", "test": { "op": "HAS_VALUE" } }]),
    ));
    assert!(matches!(
        old.compiled(&columns()),
        std::borrow::Cow::Borrowed(_)
    ));
}

// --- End to end: Tệp Excel (end-of-day preset) → Kiểm tra → Lưu ------------

/// A synthetic end-of-day report with the real column layout and a
/// `Nhân viên` value per document: (code, staff, paid, debt).
fn daily_workbook(dir: &Path, rows: &[(&str, &str, f64, f64)]) -> PathBuf {
    let mut workbook = Workbook::new();
    let sheet = workbook.add_worksheet();
    sheet
        .write_string(1, 1, "Ngày lập: 04/12/2026 10:13")
        .unwrap();
    sheet.write_string(4, 1, "Ngày bán:  03/12/2026").unwrap();
    sheet
        .write_string(5, 1, "Ngày thanh toán:  03/12/2026")
        .unwrap();
    sheet.write_string(9, 1, "Mã chứng từ").unwrap();
    for anchor in &import_engine::profile::DailyLayout::builtin().anchors {
        sheet
            .write_string(
                9,
                u16::try_from(anchor.header_column).unwrap(),
                &anchor.label,
            )
            .unwrap();
    }
    sheet.write_string(11, 1, "TM").unwrap();
    for (index, (code, staff, paid, debt)) in rows.iter().enumerate() {
        let row = u32::try_from(index).unwrap() + 12;
        sheet.write_string(row, 1, *code).unwrap();
        sheet.write_string(row, 3, *staff).unwrap();
        sheet.write_number(row, 10, 1.0).unwrap();
        sheet.write_number(row, 12, paid + debt).unwrap();
        sheet.write_number(row, 13, 0.0).unwrap();
        sheet.write_number(row, 15, paid + debt).unwrap();
        sheet.write_number(row, 16, 0.0).unwrap();
        sheet.write_number(row, 20, *paid).unwrap();
        sheet.write_number(row, 21, *debt).unwrap();
    }
    let path = dir.join("bc-ngay.xlsx");
    workbook.save(&path).unwrap();
    path
}

fn daily_schema() -> SourceSchema {
    SourceSchema {
        name: "Báo cáo cuối ngày".into(),
        code: "BC".into(),
        sheet: SheetSelector::First,
        layout: Layout::KiotvietDailyReport,
        row_filter: None,
        columns: Vec::new(),
        group_key: Vec::new(),
        computed_columns: Vec::new(),
        column_groups: Vec::new(),
    }
}

#[test]
fn a_daily_report_step_then_the_table_check_stores_traceable_findings() {
    let dir = tempfile::tempdir().unwrap();
    let report = daily_workbook(
        dir.path(),
        &[
            ("HD100", "DT-01", 0.0, 200_000.0),      // pass
            ("HD101", "DT-02", 50_000.0, 150_000.0), // DT- fail
            ("HD102", "dn-01", 300_000.0, 0.0),      // pass
            ("HD103", "DN-02", 0.0, 80_000.0),       // DN- fail
            ("HD104", "Thu ngân", 90_000.0, 0.0),    // unmatched
        ],
    );
    let mut conn = common::database();
    definition_store::save_draft(
        &mut conn,
        DefinitionKind::SourceSchema,
        "bc-ngay",
        &serde_json::to_value(daily_schema()).unwrap(),
        None,
    )
    .unwrap();
    definition_store::save_draft(
        &mut conn,
        DefinitionKind::CriteriaSet,
        "loai-don",
        &table_set(true),
        None,
    )
    .unwrap();
    let workflow = json!({
        "schema_version": 1,
        "name": "Loại đơn theo mã nhân viên",
        "nodes": [
            { "id": "start", "type": "trigger.manual", "params": {}, "position": { "x": 0, "y": 0 } },
            { "id": "report", "type": "source.excel", "params": { "schema": "bc-ngay", "schema_version": 1 }, "position": { "x": 220, "y": 0 } },
            { "id": "check", "type": "check.criteria", "params": { "criteria": "loai-don", "criteria_version": 1 }, "position": { "x": 440, "y": 0 } },
            { "id": "merge", "type": "flow.merge_findings", "params": {}, "position": { "x": 660, "y": 0 } },
            { "id": "save", "type": "output.store_run", "params": {}, "position": { "x": 880, "y": 0 } }
        ],
        "edges": [
            { "from": { "node": "start", "port": "start" }, "to": { "node": "report", "port": "start" } },
            { "from": { "node": "report", "port": "table" }, "to": { "node": "check", "port": "table" } },
            { "from": { "node": "check", "port": "findings" }, "to": { "node": "merge", "port": "findings" } },
            { "from": { "node": "merge", "port": "findings" }, "to": { "node": "save", "port": "findings" } }
        ]
    });
    let key = create_workflow(&conn, "Loại đơn", &workflow.to_string()).unwrap();
    let files = BTreeMap::from([("report".to_string(), report)]);
    let run = run_from_editor(&mut conn, &key, 1, "2026-12-03", &files).unwrap();
    assert_eq!(run.status, RunStatus::Completed, "{:?}", run.nodes);
    let stored = load_run(&conn, run.audit_run_id.as_ref().unwrap()).unwrap();
    let mut found: Vec<(Severity, String, Value)> = stored
        .findings
        .iter()
        .map(|f| {
            (
                f.severity,
                f.message.clone(),
                f.evidence["sources"][0]["rows"].clone(),
            )
        })
        .collect();
    found.sort_by_key(|f| f.2.to_string());
    assert_eq!(
        found,
        vec![
            (
                Severity::Warning,
                "Nhân viên mã DT-: Ghi nợ cần khác 0 và Thực thu cần bằng 0 — cần kiểm tra"
                    .to_string(),
                json!([14])
            ),
            (
                Severity::Error,
                "Nhân viên mã DN-: Thực thu cần khác 0 và Ghi nợ cần bằng 0 — cần kiểm tra"
                    .to_string(),
                json!([16])
            ),
            (
                Severity::Info,
                "Chưa xác định loại: Nhân viên không khớp mẫu mã nào — cần kiểm tra".to_string(),
                json!([17])
            ),
        ]
    );
    let source = &stored.findings[0].evidence["sources"][0];
    assert_eq!(source["file_name"], "bc-ngay.xlsx");
    assert_eq!(source["schema"]["key"], "bc-ngay");
    let count = |sql: &str| -> i64 { conn.query_row(sql, [], |row| row.get(0)).unwrap() };
    assert_eq!(count("SELECT COUNT(*) FROM record_outcome"), 5);
    assert_eq!(
        count("SELECT COUNT(*) FROM record_outcome WHERE finding_id IS NOT NULL"),
        3
    );
    // Two rows of three compiled tests per record.
    assert_eq!(count("SELECT COUNT(*) FROM criterion_result"), 30);
}

/// Real export (gitignored). CR-008 §4.4: no `Nhân viên` value starts with
/// DT- or DN- yet, so every record is expected to be unmatched. Counts only.
#[test]
#[ignore = "needs samples/local/BAO CAO CUOI NGAY 3.12.26.xls"]
fn on_the_real_3_12_report_every_order_is_unmatched() {
    let path = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../samples/local/BAO CAO CUOI NGAY 3.12.26.xls");
    assert!(path.exists(), "real sample not present");
    let schema = daily_schema();
    let (sheet, range) = import_engine::workbook::read_sheet(&path, &schema.sheet).unwrap();
    let table = import_engine::source_table::read_table(&range, &sheet, &schema);
    let results = evaluate(
        &parse(&table_set(true)),
        &schema.effective_columns(),
        &[],
        &table.records,
    )
    .unwrap();
    let count = |f: &dyn Fn(&RecordResult) -> bool| results.iter().filter(|r| f(r)).count();
    let unmatched = count(&|r| {
        r.rules
            .iter()
            .any(|(id, t)| id == UNMATCHED_RULE && *t == Truth::True)
    });
    let prefix_fails = count(&|r| {
        r.rules
            .iter()
            .any(|(id, t)| id != UNMATCHED_RULE && *t == Truth::True)
    });
    let insufficient = count(&|r| r.outcome == Outcome::InsufficientData);
    eprintln!(
        "records={} unmatched={unmatched} prefix_fails={prefix_fails} insufficient={insufficient}",
        results.len()
    );
    assert_eq!(unmatched, results.len());
}
