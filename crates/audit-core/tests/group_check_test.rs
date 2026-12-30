//! CR-044 §5.2 (LNK-008): a "Kiểm tra" step that judges groups of lines, and
//! the "cùng ngày / khác ngày" comparison. A group passes when every line, or
//! when at least one line, passes; what is not known is never a pass and
//! never a failure.

mod common;

use std::collections::BTreeMap;
use std::path::PathBuf;

use audit_core::criteria::{CriteriaSet, Outcome};
use audit_core::definition_store::{self, DefinitionKind, LOCAL_USER};
use audit_core::user_steps::{
    Checks, DefRef, GroupPass, RowGroups, UserTable, check_file, check_groups, rows_text,
};
use audit_core::workflow_store::{
    RunOptions, create_workflow, rerun, run_detail, run_draft, run_from_editor, run_with,
};
use calamine::{Reader, open_workbook_auto};
use import_engine::source_schema::ColumnType;
use import_engine::source_table::{CellValue, SourceRow};
use rust_xlsxwriter::Workbook;
use serde_json::{Value, json};
use workflow_engine::execute::RunStatus;

use common::tables::{at, table, text};

const LINES: [(&str, ColumnType); 5] = [
    ("code", ColumnType::Code),
    ("a", ColumnType::Money),
    ("b", ColumnType::Money),
    ("t1", ColumnType::DateTime),
    ("t2", ColumnType::DateTime),
];

fn line(code: &str, a: Option<i64>) -> Vec<CellValue> {
    vec![
        text(code),
        a.map_or(CellValue::Missing, CellValue::Money),
        CellValue::Money(100),
        at("10:00:00"),
        at("10:00:00"),
    ]
}

fn lines(rows: &[(&str, Option<i64>)]) -> UserTable {
    let rows: Vec<_> = rows.iter().map(|(code, a)| line(code, *a)).collect();
    table("don", &LINES, &rows)
}

fn criterion(id: &str, column: &str, cmp: &str, right: &str) -> Value {
    json!({ "id": id, "label": id, "column": column,
            "test": { "op": "COMPARE", "cmp": cmp, "right": { "column": right } } })
}

/// "a must be at least b".
fn at_least() -> Value {
    json!({
        "name": "Đủ tiền", "message": "Cần kiểm tra", "severity": {},
        "criteria": [criterion("du", "a", "GTE", "b")],
        "combination": { "kind": "CONDITIONAL", "rules": [
            { "id": "r1", "name": "Đủ", "when": [], "severity": "ERROR",
              "then": [{ "criterion": "du", "action": "REQUIRE", "message": "Chưa đủ tiền" }] }
        ] }
    })
}

fn set(value: &Value) -> CriteriaSet {
    serde_json::from_value(value.clone()).unwrap()
}

fn def() -> DefRef {
    DefRef {
        key: "kt".into(),
        version: 1,
        sha256: "c".repeat(64),
    }
}

fn by(pass: GroupPass) -> RowGroups {
    RowGroups {
        column: "code".into(),
        pass,
    }
}

fn check(input: &UserTable, pass: GroupPass) -> Checks {
    check_groups("n", &def(), &set(&at_least()), input, &by(pass)).unwrap()
}

const YES: Option<i64> = Some(100);
const NO: Option<i64> = Some(1);

#[test]
fn a_group_is_judged_by_all_or_any_of_its_lines() {
    use Outcome::{FullMatch as Fails, InsufficientData as Unknown, NoMatch as Passes};
    for (values, all, any) in [
        (vec![YES, YES], Passes, Passes),
        (vec![YES, NO], Fails, Passes),
        (vec![NO, NO], Fails, Fails),
        (vec![YES, None], Unknown, Passes),
        (vec![NO, None], Fails, Unknown),
        (vec![None, None], Unknown, Unknown),
        (vec![YES, NO, None], Fails, Passes),
        (vec![YES], Passes, Passes),
        (vec![NO], Fails, Fails),
    ] {
        let rows: Vec<_> = values.iter().map(|v| ("P1", *v)).collect();
        let input = lines(&rows);
        for (pass, wanted) in [(GroupPass::All, all), (GroupPass::Any, any)] {
            let (findings, outcomes) = check(&input, pass);
            assert_eq!(outcomes.len(), 1, "{values:?} {pass:?}");
            assert_eq!(outcomes[0].outcome, wanted, "{values:?} {pass:?}");
            assert_eq!(findings.len(), usize::from(wanted == Fails));
        }
    }
}

#[test]
fn a_failing_group_is_one_finding_with_every_line() {
    // The lines of a group need not be next to each other; case and spaces
    // around the code do not matter, as in "Gom nhóm".
    let input = lines(&[("P1", NO), ("P2", YES), (" p1 ", YES), ("P1", None)]);
    let (findings, outcomes) = check(&input, GroupPass::All);
    assert_eq!(outcomes.len(), 2);
    assert_eq!(findings.len(), 1);
    let finding = &findings[0];
    assert_eq!(finding.severity.as_str(), "ERROR");
    assert_eq!(finding.evidence["record"], "P1");
    assert_eq!(finding.evidence["sources"][0]["rows"], json!([2, 4, 5]));
    assert_eq!(finding.evidence["failed_rules"][0]["id"], "r1.du");
    assert_eq!(
        finding.evidence["row_group"],
        json!({ "column": "code", "pass": "all", "lines": [
            { "rows": [2], "outcome": "FULL_MATCH", "rules": ["r1.du"] },
            { "rows": [4], "outcome": "NO_MATCH", "rules": [] },
            { "rows": [5], "outcome": "INSUFFICIENT_DATA", "rules": [] },
        ], "failing_sources": finding.evidence["row_group"]["failing_sources"] })
    );
    // Only the line that does not pass is marked in an Excel export.
    assert_eq!(
        finding.evidence["row_group"]["failing_sources"][0]["rows"],
        json!([2])
    );
    assert_eq!(
        finding.message,
        "Chưa đủ tiền · nhóm theo “code”: 1/3 dòng đạt, 1 dòng chưa đủ dữ liệu"
    );
    let seen: Vec<_> = outcomes[0].lines.iter().map(|l| l.index).collect();
    assert_eq!(seen, [0, 2, 3]);
    // Owner 30/12/2026: only the failing rows, or "Tất cả" when every one fails.
    assert_eq!(rows_text(&finding.evidence), "2");
    let (all, _) = check(&lines(&[("P1", NO), ("P1", NO)]), GroupPass::All);
    assert_eq!(rows_text(&all[0].evidence), "Tất cả");
}

#[test]
fn a_group_over_two_files_names_the_rows_of_each() {
    let mut input = lines(&[("P1", NO), ("P1", YES), ("P1", NO)]);
    let mut second = input.files[0].clone();
    second.file_name = "ngay2.xlsx".into();
    second.sha256 = "2".repeat(64);
    input.files.push(second);
    for (record, row) in input.table.records[1..].iter_mut().zip([2, 3]) {
        record.row = SourceRow { file: 1, row };
    }
    let (findings, _) = check(&input, GroupPass::All);
    let at = |value: &Value| -> Vec<(String, Value)> {
        let sources = value.as_array().unwrap().iter();
        sources
            .map(|s| (s["file_name"].as_str().unwrap().into(), s["rows"].clone()))
            .collect()
    };
    let evidence = &findings[0].evidence;
    let (one, two) = ("don.xlsx".to_string(), "ngay2.xlsx".to_string());
    assert_eq!(
        at(&evidence["sources"]),
        [(one.clone(), json!([2])), (two.clone(), json!([2, 3]))]
    );
    assert_eq!(
        at(&evidence["row_group"]["failing_sources"]),
        [(one, json!([2])), (two, json!([3]))]
    );
    assert_eq!(rows_text(evidence), "2, 3");
}

#[test]
fn a_line_no_rule_applies_to_counts_as_passed() {
    let mut value = at_least();
    value["criteria"]
        .as_array_mut()
        .unwrap()
        .push(json!({ "id": "la_p2", "label": "la_p2", "column": "code",
                      "test": { "op": "TEXT_EQ", "values": ["P2"] } }));
    value["combination"]["rules"][0]["when"] = json!([{ "criterion": "la_p2", "holds": true }]);
    let input = lines(&[("P1", NO), ("P2", NO)]);
    let (_, outcomes) =
        check_groups("n", &def(), &set(&value), &input, &by(GroupPass::All)).unwrap();
    let got: Vec<_> = outcomes.iter().map(|o| o.outcome).collect();
    assert_eq!(got, [Outcome::NoMatch, Outcome::FullMatch]);
}

#[test]
fn lines_without_a_group_are_listed_and_undecided() {
    let input = lines(&[("", NO), ("P1", YES), ("", YES)]);
    let (findings, outcomes) = check(&input, GroupPass::Any);
    assert_eq!(findings.len(), 0);
    assert_eq!(outcomes.len(), 2);
    let blank = &outcomes[1];
    assert_eq!(blank.outcome, Outcome::InsufficientData);
    assert_eq!(blank.record_ref["rows"], json!([2, 4]));
    assert_eq!(blank.record_ref["group"], Value::Null);
}

#[test]
fn what_groups_cannot_be_judged_by_is_refused() {
    let input = lines(&[("P1", YES)]);
    let code = |value: &Value, column: &str| {
        let by = RowGroups {
            column: column.into(),
            pass: GroupPass::All,
        };
        check_groups("n", &def(), &set(value), &input, &by).unwrap_err()[0].code
    };
    assert_eq!(code(&at_least(), "gone"), "CHECK_GROUP_COLUMN_UNKNOWN");
    let old = json!({
        "name": "Cũ", "message": "Cần kiểm tra", "severity": { "FULL_MATCH": "WARNING" },
        "criteria": [criterion("du", "a", "GTE", "b")],
        "combination": { "kind": "EXPRESSION", "expr": { "op": "CRITERION", "id": "du" } }
    });
    assert_eq!(code(&old, "code"), "CHECK_GROUP_SET_UNSUPPORTED");
}

// --- Cùng ngày / khác ngày ---------------------------------------------------

/// The outcome of one line whose times are `t1` and `t2`, when they must be
/// `cmp`: `true` = holds, `None` = the run stops (not known).
fn days(cmp: &str, t1: CellValue, t2: CellValue) -> Option<bool> {
    let mut value = at_least();
    value["criteria"][0] = criterion("du", "t1", cmp, "t2");
    let mut row = line("P1", YES);
    row[3] = t1;
    row[4] = t2;
    let input = table("don", &LINES, &[row]);
    let (findings, _) = check_file("n", &def(), &set(&value), &input).ok()?;
    Some(findings.is_empty())
}

#[test]
fn same_day_compares_the_calendar_day_and_not_the_hours() {
    for (t1, t2, same) in [
        ("3 00:00:00", "3 23:59:59", true),
        ("3 23:59:59", "4 00:00:00", false),
        ("4 00:00:00", "3 23:59:59", false),
        ("3 10:00:00", "3 10:00:00", true),
    ] {
        assert_eq!(days("SAME_DAY", at(t1), at(t2)), Some(same), "{t1} {t2}");
        assert_eq!(days("OTHER_DAY", at(t1), at(t2)), Some(!same), "{t1} {t2}");
    }
    // A blank or unreadable date is not "another day" (AC-10).
    for bad in [CellValue::Missing, CellValue::Invalid("x")] {
        assert_eq!(days("SAME_DAY", at("10:00:00"), bad.clone()), None);
        assert_eq!(days("OTHER_DAY", bad, at("10:00:00")), None);
    }
}

#[test]
fn same_day_needs_two_dates() {
    let mut value = at_least();
    value["criteria"][0] = criterion("du", "a", "SAME_DAY", "b");
    let input = lines(&[("P1", YES)]);
    let errors = check_file("n", &def(), &set(&value), &input).unwrap_err();
    assert_eq!(errors[0].code, "CRITERION_EXPR_TYPE");
}

// --- In a workflow -----------------------------------------------------------

fn workbook(dir: &std::path::Path, rows: &[(&str, Option<f64>)]) -> PathBuf {
    let mut book = Workbook::new();
    let sheet = book.add_worksheet();
    for (col, header) in ["Mã", "A", "B"].iter().enumerate() {
        sheet
            .write_string(0, u16::try_from(col).unwrap(), *header)
            .unwrap();
    }
    for (i, (code, a)) in rows.iter().enumerate() {
        let row = u32::try_from(i + 1).unwrap();
        sheet.write_string(row, 0, *code).unwrap();
        if let Some(a) = a {
            sheet.write_number(row, 1, *a).unwrap();
        }
        sheet.write_number(row, 2, 100.0).unwrap();
    }
    let path = dir.join("don.xlsx");
    book.save(&path).unwrap();
    path
}

fn definition(params: &Value) -> Value {
    json!({
        "schema_version": 1, "name": "Theo nhóm",
        "nodes": [
            { "id": "start", "type": "trigger.manual", "position": { "x": 0, "y": 0 }, "params": {} },
            { "id": "f", "type": "source.excel", "position": { "x": 1, "y": 0 }, "params": { "schema": "don" } },
            { "id": "k", "type": "check.criteria", "position": { "x": 2, "y": 0 }, "params": params }
        ],
        "edges": [
            { "from": { "node": "start", "port": "start" }, "to": { "node": "f", "port": "start" } },
            { "from": { "node": "f", "port": "table" }, "to": { "node": "k", "port": "table" } }
        ]
    })
}

fn ready(
    rows: &[(&str, Option<f64>)],
) -> (
    rusqlite::Connection,
    tempfile::TempDir,
    BTreeMap<String, Vec<PathBuf>>,
) {
    let mut conn = common::database();
    let schema = json!({
        "name": "don", "code": "DON",
        "sheet": { "kind": "FIRST" }, "layout": { "kind": "HEADER", "header_row": null },
        "columns": [
            { "key": "code", "label": "Mã", "type": "CODE", "required": true },
            { "key": "a", "label": "A", "type": "MONEY", "required": false },
            { "key": "b", "label": "B", "type": "MONEY", "required": false }
        ]
    });
    for (kind, key, value) in [
        (DefinitionKind::SourceSchema, "don", &schema),
        (DefinitionKind::CriteriaSet, "du", &at_least()),
    ] {
        definition_store::save_draft(&mut conn, LOCAL_USER, kind, key, value, None).unwrap();
    }
    let dir = tempfile::tempdir().unwrap();
    let files = BTreeMap::from([("f".to_string(), vec![workbook(dir.path(), rows)])]);
    (conn, dir, files)
}

fn grouped(pass: &str) -> Value {
    json!({ "criteria": "du", "group_column": "code", "group_pass": pass })
}

/// Three groups: one passes, one fails, one is not known. The undetermined
/// line does not stop the run, and the step says how many groups are open.
#[test]
fn a_group_check_runs_is_stored_and_runs_again() {
    let (mut conn, _dir, files) = ready(&[
        ("P1", Some(1.0)),
        ("P1", Some(100.0)),
        ("P2", Some(1.0)),
        ("P2", Some(2.0)),
        ("P3", Some(1.0)),
        ("P3", None),
    ]);
    let key = create_workflow(
        &conn,
        LOCAL_USER,
        "Theo nhóm",
        &definition(&grouped("any")).to_string(),
    )
    .unwrap();
    let run = run_from_editor(&mut conn, &key, 1, "2026-12-03", &files, true).unwrap();
    let again = files.clone();
    assert_eq!(run.status, RunStatus::Completed);
    assert_eq!(run.findings.len(), 1);
    let counts: Vec<_> = run.branches["k"]
        .iter()
        .map(|b| (b.port.as_str(), b.records))
        .collect();
    assert_eq!(counts, [("pass", 1), ("fail", 1), ("insufficient", 1)]);
    let shown = &run.check_tables[0];
    assert_eq!((shown.total, shown.input.as_ref().unwrap().total), (3, 6));
    let stored: Vec<(String, String, bool)> = conn
        .prepare(
            "SELECT json_extract(record_ref, '$.group[0]'), outcome, finding_id IS NOT NULL
             FROM record_outcome ORDER BY 1",
        )
        .unwrap()
        .query_map([], |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?)))
        .unwrap()
        .collect::<Result<_, _>>()
        .unwrap();
    let stored: Vec<_> = stored
        .iter()
        .map(|(g, o, f)| (g.as_str(), o.as_str(), *f))
        .collect();
    assert_eq!(
        stored,
        [
            ("P1", "NO_MATCH", false),
            ("P2", "FULL_MATCH", true),
            ("P3", "INSUFFICIENT_DATA", false)
        ]
    );
    let id: String = conn
        .query_row("SELECT id FROM workflow_run", [], |r| r.get(0))
        .unwrap();
    // The exported list would look complete without the group not known.
    let mut exported = definition(&grouped("any"));
    exported["nodes"].as_array_mut().unwrap().push(
        json!({ "id": "x", "type": "output.excel", "position": { "x": 3, "y": 0 }, "params": {} }),
    );
    exported["edges"].as_array_mut().unwrap().push(
        json!({ "from": { "node": "k", "port": "findings" }, "to": { "node": "x", "port": "findings" } }),
    );
    let key = create_workflow(&conn, LOCAL_USER, "Xuất", &exported.to_string()).unwrap();
    let out = tempfile::tempdir().unwrap();
    let options = RunOptions {
        output_dir: Some(out.path().to_path_buf()),
        ..RunOptions::default()
    };
    let run = run_with(&mut conn, &key, 1, "2026-12-03", &again, options).unwrap();
    let mut book = open_workbook_auto(&run.exported[0]).unwrap();
    let first = book.worksheet_range_at(0).unwrap().unwrap();
    let said = first
        .used_cells()
        .any(|(_, _, cell)| cell == "Chưa đầy đủ: 1 dòng hoặc nhóm chưa đủ dữ liệu để kết luận.");
    assert!(said);
    let kept = run_detail(&conn, &id).unwrap();
    let step = kept.nodes.iter().find(|n| n.node_id == "k").unwrap();
    assert_eq!(step.branches.len(), 3, "history keeps the counts");
    rerun(&mut conn, &id).unwrap();
}

/// The screen gets the first 500 groups: one to look at must be among them.
#[test]
fn a_failing_group_past_the_shown_ones_is_still_shown() {
    let codes: Vec<String> = (0..600).map(|i| format!("P{i:03}")).collect();
    let rows: Vec<_> = codes
        .iter()
        .map(|c| (c.as_str(), Some(if c == "P599" { 1.0 } else { 100.0 })))
        .collect();
    let (mut conn, _dir, files) = ready(&rows);
    let made = definition(&grouped("all")).to_string();
    let key = create_workflow(&conn, LOCAL_USER, "Nhiều nhóm", &made).unwrap();
    let run = run_from_editor(&mut conn, &key, 1, "2026-12-03", &files, true).unwrap();
    let shown = &run.check_tables[0];
    assert_eq!((shown.total, shown.results.len()), (600, 500));
    assert_eq!(shown.results[0].record_ref["group"][0], "P599");
    assert_eq!(shown.results[0].lines[0].index, 599);
}

#[test]
fn a_step_without_groups_still_stops_on_an_undetermined_line() {
    let (mut conn, _dir, files) = ready(&[("P1", Some(100.0)), ("P1", None)]);
    let mut node = |params: &Value| {
        let text = definition(params).to_string();
        let run = run_draft(&mut conn, &text, "2026-12-03", &files).unwrap();
        run.nodes
            .iter()
            .find(|n| n.node_id == "k")
            .unwrap()
            .error_code
            .clone()
    };
    assert_eq!(
        node(&json!({ "criteria": "du" })).as_deref(),
        Some("CRITERIA_UNDETERMINED")
    );
    assert_eq!(node(&grouped("any")), None);
    let mut gone = grouped("any");
    gone["group_column"] = json!("gone");
    assert_eq!(node(&gone).as_deref(), Some("CHECK_GROUP_COLUMN_UNKNOWN"));
}
