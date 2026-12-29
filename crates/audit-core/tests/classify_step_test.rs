//! CR-044 §5 "Phân loại" (`table.classify`, LNK-005): every line goes to the
//! first class whose conditions hold, or to "Chưa phân loại", or to "Chưa đủ
//! dữ liệu"; never to two and never lost (AC-6). Class names and keywords here
//! are test data: the app has none of its own (AC-8).

mod common;

use std::collections::BTreeMap;
use std::path::PathBuf;

use audit_core::criteria::Classification;
use audit_core::definition_store::{self, DefinitionKind, LOCAL_USER};
use audit_core::workflow_copy::{SameName, pack, receive, texts};
use audit_core::workflow_store::{
    EditorRun, create_workflow, criterion_usage, rerun, run_detail, run_draft, run_from_editor,
};
use import_engine::source_table::CellValue;
use rusqlite::Connection;
use rust_xlsxwriter::Workbook;
use serde_json::{Value, json};
use workflow_engine::execute::RunStatus;

const DAY: &str = "2026-12-03";

fn keyword(id: &str, words: &[&str]) -> Value {
    json!({ "id": id, "label": id, "column": "item", "test": { "op": "CONTAINS", "values": words } })
}

/// "Áo" by two keywords, then everything over 100.000.
fn classification() -> Value {
    json!({
        "name": "Nhóm hàng",
        "criteria": [
            keyword("ao", &["áo", "sơ mi"]),
            { "id": "lon", "label": "Tiền lớn", "column": "total",
              "test": { "op": "GT", "value": "100000" } }
        ],
        "classes": [
            { "id": "k1", "when": [{ "criterion": "ao" }] },
            { "id": "k2", "when": [{ "criterion": "lon" }] }
        ]
    })
}

fn codes(definition: &Value) -> Vec<&'static str> {
    let parsed: Classification = serde_json::from_value(definition.clone()).unwrap();
    parsed
        .validate()
        .err()
        .unwrap_or_default()
        .iter()
        .map(|e| e.code)
        .collect()
}

#[test]
fn a_classification_is_checked_before_it_is_saved() {
    assert_eq!(codes(&classification()), Vec::<&str>::new());
    let with = |path: &str, value: Value| {
        let mut changed = classification();
        *changed.pointer_mut(path).unwrap() = value;
        codes(&changed)
    };
    assert_eq!(with("/name", json!(" ")), ["CLASSIFICATION_NAME_INVALID"]);
    assert_eq!(with("/classes", json!([])), ["CLASSES_COUNT_INVALID"]);
    let many: Vec<Value> = (0..13)
        .map(|i| json!({ "id": format!("k{i}"), "when": [{ "criterion": "ao" }] }))
        .collect();
    assert_eq!(with("/classes", json!(many)), ["CLASSES_COUNT_INVALID"]);
    assert_eq!(with("/classes/1/id", json!("k1")), ["CLASS_ID_INVALID"]);
    // A class without conditions would take every line that reaches it.
    assert_eq!(
        with("/classes/0/when", json!([])),
        ["CLASS_CONDITIONS_COUNT_INVALID"]
    );
    assert_eq!(
        with("/classes/0/when/0/criterion", json!("gone")),
        ["CLASS_CRITERION_UNKNOWN"]
    );
    assert_eq!(
        with("/criteria/0/test/values", json!([])),
        ["CRITERION_VALUES_INVALID"]
    );
}

/// (code, item, total); `None` leaves the cell blank.
type Line<'a> = (&'a str, Option<&'a str>, Option<f64>);

const LINES: [Line; 6] = [
    ("HD1", Some("Áo khoác"), Some(250_000.0)), // both hold: the first class
    ("HD2", Some("Quần"), Some(300_000.0)),     // second class
    ("HD3", Some("Quần"), Some(50_000.0)),      // no class
    ("HD4", None, Some(300_000.0)),             // blank: stops at the first class
    ("HD5", Some("Sơ mi"), None),               // first class; the blank is not read
    ("HD6", Some("Quần"), None),                // blank at the second class
];

fn workbook(dir: &std::path::Path, name: &str, lines: &[Line]) -> PathBuf {
    let mut book = Workbook::new();
    let sheet = book.add_worksheet();
    for (col, header) in ["Mã hóa đơn", "Tên hàng", "Tổng tiền hàng"]
        .iter()
        .enumerate()
    {
        sheet
            .write_string(0, u16::try_from(col).unwrap(), *header)
            .unwrap();
    }
    for (i, (code, item, total)) in lines.iter().enumerate() {
        let row = u32::try_from(i + 1).unwrap();
        sheet.write_string(row, 0, *code).unwrap();
        if let Some(item) = item {
            sheet.write_string(row, 1, *item).unwrap();
        }
        if let Some(total) = total {
            sheet.write_number(row, 2, *total).unwrap();
        }
    }
    let path = dir.join(name);
    book.save(&path).unwrap();
    path
}

fn params() -> Value {
    json!({
        "classification": "nhom", "classification_version": 1,
        "classes": [{ "id": "k1", "name": "Loại một" }, { "id": "k2", "name": "Loại hai" }],
        "column": "nhom_hang", "column_name": "Nhóm hàng"
    })
}

/// lines → split; each of `after` = (port of split, id, type, params).
fn workflow(split: &Value, after: &[(&str, &str, &str, Value)]) -> Value {
    let edge = |from: (&str, &str), to: (&str, &str)| json!({ "from": { "node": from.0, "port": from.1 }, "to": { "node": to.0, "port": to.1 } });
    let mut nodes = vec![
        json!({ "id": "start", "type": "trigger.manual", "params": {} }),
        json!({ "id": "lines", "type": "source.excel", "params": { "schema": "hdct", "schema_version": 1 } }),
        json!({ "id": "split", "type": "table.classify", "params": split }),
    ];
    let mut edges = vec![
        edge(("start", "start"), ("lines", "start")),
        edge(("lines", "table"), ("split", "table")),
    ];
    for (port, id, kind, params) in after {
        nodes.push(json!({ "id": id, "type": kind, "params": params }));
        edges.push(edge(("split", port), (id, "table")));
    }
    json!({ "schema_version": 1, "name": "Phân loại", "nodes": nodes, "edges": edges })
}

fn database() -> Connection {
    let mut conn = common::database();
    common::save_user_definitions(&mut conn);
    definition_store::save_draft(
        &mut conn,
        LOCAL_USER,
        DefinitionKind::Classification,
        "nhom",
        &classification(),
        None,
    )
    .unwrap();
    conn
}

fn draft(conn: &mut Connection, workflow: &Value, file: PathBuf) -> EditorRun {
    let files: BTreeMap<String, Vec<PathBuf>> = [("lines".to_string(), vec![file])].into();
    run_draft(conn, &workflow.to_string(), DAY, &files).unwrap()
}

fn counts(run: &EditorRun) -> Vec<(&str, usize)> {
    run.branches["split"]
        .iter()
        .map(|b| (b.label.as_str(), b.records))
        .collect()
}

fn error(run: &EditorRun, step: &str) -> Option<String> {
    run.nodes
        .iter()
        .find(|n| n.node_id == step)
        .unwrap()
        .error_code
        .clone()
}

/// A "Lọc bảng" step that keeps every line, to look at what a branch carries.
fn keep() -> Value {
    json!({ "columns": ["invoice", "nhom_hang"] })
}

#[test]
fn each_line_goes_to_the_first_class_that_holds_and_none_is_lost() {
    let dir = tempfile::tempdir().unwrap();
    let mut conn = database();
    let ports = [
        "class:k1",
        "class:k2",
        "unclassified",
        "insufficient",
        "all",
    ];
    let ids = ["b1", "b2", "b3", "b4", "b5"];
    let after: Vec<_> = ports
        .iter()
        .zip(ids)
        .map(|(port, id)| (*port, id, "table.filter", keep()))
        .collect();
    let run = draft(
        &mut conn,
        &workflow(&params(), &after),
        workbook(dir.path(), "a.xlsx", &LINES),
    );
    assert_eq!(run.status, RunStatus::Completed, "{:?}", run.nodes);

    let branch = |id: &str| -> Vec<(u32, String, String)> {
        let table = run.filters.iter().find(|t| t.node_id == id).unwrap();
        table
            .rows
            .iter()
            .map(|r| {
                let text = |key: &str| match &r.cells[key].value {
                    CellValue::Text(t) => t.clone(),
                    other => format!("{other:?}"),
                };
                (r.row.row, text("invoice"), text("nhom_hang"))
            })
            .collect()
    };
    let line = |row: u32, code: &str, class: &str| (row, code.to_string(), class.to_string());
    assert_eq!(
        branch("b1"),
        [line(2, "HD1", "Loại một"), line(6, "HD5", "Loại một")]
    );
    assert_eq!(branch("b2"), [line(3, "HD2", "Loại hai")]);
    assert_eq!(branch("b3"), [line(4, "HD3", "Chưa phân loại")]);
    assert_eq!(
        branch("b4"),
        [
            line(5, "HD4", "Chưa đủ dữ liệu"),
            line(7, "HD6", "Chưa đủ dữ liệu")
        ]
    );
    assert_eq!(
        branch("b5"),
        [
            line(2, "HD1", "Loại một"),
            line(3, "HD2", "Loại hai"),
            line(4, "HD3", "Chưa phân loại"),
            line(5, "HD4", "Chưa đủ dữ liệu"),
            line(6, "HD5", "Loại một"),
            line(7, "HD6", "Chưa đủ dữ liệu"),
        ]
    );
    assert_eq!(
        counts(&run),
        [
            ("Loại một", 2),
            ("Loại hai", 1),
            ("Chưa phân loại", 1),
            ("Chưa đủ dữ liệu", 2),
            ("Tất cả", 6),
        ]
    );
    // The step itself shows every line with its class.
    let shown = run.filters.iter().find(|t| t.node_id == "split").unwrap();
    assert_eq!(shown.total, 6);
    let added = shown.columns.last().unwrap();
    assert_eq!(
        (added.key.as_str(), added.label.as_deref(), &added.letter),
        ("nhom_hang", Some("Nhóm hàng"), &None)
    );
}

#[test]
fn a_branch_without_lines_still_runs_the_steps_after_it() {
    let dir = tempfile::tempdir().unwrap();
    let mut conn = database();
    let after = [
        (
            "class:k1",
            "ao",
            "check.criteria",
            json!({ "criteria": "ao", "criteria_version": 1 }),
        ),
        ("insufficient", "none", "table.filter", keep()),
    ];
    let only = [("HD2", Some("Quần"), Some(300_000.0))];
    let run = draft(
        &mut conn,
        &workflow(&params(), &after),
        workbook(dir.path(), "a.xlsx", &only),
    );
    assert_eq!(run.status, RunStatus::Completed, "{:?}", run.nodes);
    assert_eq!(run.findings.len(), 0);
    assert_eq!(counts(&run)[0], ("Loại một", 0));
}

#[test]
fn a_check_on_a_branch_points_at_the_lines_of_that_branch() {
    let dir = tempfile::tempdir().unwrap();
    let mut conn = database();
    let after = [(
        "class:k1",
        "ao",
        "check.criteria",
        json!({ "criteria": "ao", "criteria_version": 1 }),
    )];
    let run = draft(
        &mut conn,
        &workflow(&params(), &after),
        workbook(dir.path(), "a.xlsx", &LINES),
    );
    assert_eq!(run.findings.len(), 1);
    assert_eq!(run.findings[0].evidence["sources"][0]["rows"], json!([2]));
}

/// Two questions in a row: the second reads the column the first added.
#[test]
fn classify_steps_can_follow_one_another() {
    let dir = tempfile::tempdir().unwrap();
    let mut conn = database();
    let second = json!({
        "name": "Lại",
        "criteria": [{ "id": "c", "label": "c", "column": "nhom_hang",
                       "test": { "op": "TEXT_EQ", "values": ["Loại hai"] } }],
        "classes": [{ "id": "k1", "when": [{ "criterion": "c", "holds": false }] }]
    });
    definition_store::save_draft(
        &mut conn,
        LOCAL_USER,
        DefinitionKind::Classification,
        "lai",
        &second,
        None,
    )
    .unwrap();
    let mut next = json!({
        "classification": "lai", "classification_version": 1,
        "classes": [{ "id": "k1", "name": "Khác" }],
        "column": "lan_hai", "column_name": "Lần hai"
    });
    let file = workbook(dir.path(), "a.xlsx", &LINES);
    let run = draft(
        &mut conn,
        &workflow(
            &params(),
            &[("all", "again", "table.classify", next.clone())],
        ),
        file.clone(),
    );
    let of: Vec<_> = run.branches["again"].iter().map(|b| b.records).collect();
    assert_eq!(of, [5, 1, 0, 6]);

    // A second step may not overwrite the first one's answer.
    for (field, value) in [("column", "nhom_hang"), ("column_name", "nhóm HÀNG")] {
        let before = next[field].clone();
        next[field] = json!(value);
        let run = draft(
            &mut conn,
            &workflow(
                &params(),
                &[("all", "again", "table.classify", next.clone())],
            ),
            file.clone(),
        );
        assert_eq!(error(&run, "again").as_deref(), Some("CLASS_COLUMN_EXISTS"));
        next[field] = before;
    }
}

/// The step's outputs and the stored conditions must name the same classes,
/// in the same order: a class without conditions would silently be empty.
#[test]
fn a_step_whose_classes_are_not_those_of_its_classification_stops() {
    let dir = tempfile::tempdir().unwrap();
    let mut conn = database();
    let file = workbook(dir.path(), "a.xlsx", &LINES);
    for classes in [
        json!([{ "id": "k1", "name": "Loại một" }]),
        json!([{ "id": "k2", "name": "Loại hai" }, { "id": "k1", "name": "Loại một" }]),
    ] {
        let mut changed = params();
        changed["classes"] = classes;
        let run = draft(&mut conn, &workflow(&changed, &[]), file.clone());
        assert_eq!(error(&run, "split").as_deref(), Some("CLASSES_CHANGED"));
    }
}

#[test]
fn a_column_the_table_does_not_have_stops_the_step() {
    let dir = tempfile::tempdir().unwrap();
    let mut conn = database();
    let mut other = classification();
    other["criteria"][0]["column"] = json!("ghi_chu");
    definition_store::save_overwrite(
        &mut conn,
        LOCAL_USER,
        DefinitionKind::Classification,
        "nhom",
        &other,
        None,
    )
    .unwrap();
    let run = draft(
        &mut conn,
        &workflow(&params(), &[]),
        workbook(dir.path(), "a.xlsx", &LINES),
    );
    assert_eq!(
        error(&run, "split").as_deref(),
        Some("DEFINITION_COLUMNS_MISMATCH")
    );
}

/// A line left out for lack of data must stay visible in the history, wired
/// or not.
#[test]
fn a_stored_run_keeps_how_many_lines_each_branch_had() {
    let dir = tempfile::tempdir().unwrap();
    let mut conn = database();
    let after = [(
        "class:k1",
        "ao",
        "check.criteria",
        json!({ "criteria": "ao", "criteria_version": 1 }),
    )];
    let key = create_workflow(
        &conn,
        LOCAL_USER,
        "Phân loại",
        &workflow(&params(), &after).to_string(),
    )
    .unwrap();
    let files = [(
        "lines".to_string(),
        vec![workbook(dir.path(), "a.xlsx", &LINES)],
    )]
    .into();
    let run = run_from_editor(&mut conn, &key, 1, DAY, &files, true).unwrap();
    let id = run.workflow_run_id.unwrap();
    let branches = |conn: &Connection, id: &str| {
        let detail = run_detail(conn, id).unwrap();
        assert!(
            detail
                .definitions
                .iter()
                .any(|d| d.kind == DefinitionKind::Classification)
        );
        let step = detail.nodes.into_iter().find(|n| n.node_id == "split");
        step.unwrap()
            .branches
            .into_iter()
            .map(|b| (b.label, b.records))
            .collect::<Vec<_>>()
    };
    let first = branches(&conn, &id);
    assert_eq!(first[3], ("Chưa đủ dữ liệu".to_string(), 2));

    rerun(&mut conn, &id).unwrap();
    let again: String = conn
        .query_row(
            "SELECT id FROM workflow_run WHERE rerun_of = ?1",
            [&id],
            |row| row.get(0),
        )
        .unwrap();
    assert_eq!(branches(&conn, &again), first);
}

/// Each save makes a classification of its own, so a workflow never points
/// at classes someone changed elsewhere; the same content makes none.
#[test]
fn saving_never_changes_the_classification_another_workflow_reads() {
    let mut conn = database();
    let same = definition_store::save_classification(
        &mut conn,
        LOCAL_USER,
        Some("nhom"),
        &classification(),
    )
    .unwrap();
    assert_eq!(same, ("nhom".to_string(), 1));
    let mut changed = classification();
    changed["classes"].as_array_mut().unwrap().pop();
    let (key, version) =
        definition_store::save_classification(&mut conn, LOCAL_USER, Some("nhom"), &changed)
            .unwrap();
    assert!(key != "nhom" && version == 1);
    let kept = definition_store::load(&conn, DefinitionKind::Classification, "nhom", 1).unwrap();
    assert_eq!(kept.definition["classes"].as_array().unwrap().len(), 2);
}

#[test]
fn a_library_criterion_updates_its_copy_in_a_classification_and_lists_it() {
    let mut conn = database();
    let mut copied = classification();
    copied["criteria"][0]["lib"] = json!("lib-ao");
    definition_store::save_overwrite(
        &mut conn,
        LOCAL_USER,
        DefinitionKind::Classification,
        "nhom",
        &copied,
        None,
    )
    .unwrap();
    // A copy no workflow reads (an older save) is not worth a warning.
    assert_eq!(criterion_usage(&conn, "lib-ao").unwrap(), vec![]);
    create_workflow(
        &conn,
        LOCAL_USER,
        "Dùng",
        &workflow(&params(), &[]).to_string(),
    )
    .unwrap();
    let used = criterion_usage(&conn, "lib-ao").unwrap();
    assert_eq!(used[0].set_name, "Nhóm hàng");
    assert_eq!(used[0].workflows[0].name, "Dùng");

    let done = definition_store::save_library_criterion(
        &mut conn,
        LOCAL_USER,
        "lib-ao",
        &json!({ "id": "x", "label": "Áo", "column": "item",
                 "test": { "op": "CONTAINS", "values": ["khoác"] } }),
        None,
    )
    .unwrap();
    assert_eq!(done.updated, ["nhom"]);
    let stored = definition_store::load(&conn, DefinitionKind::Classification, "nhom", 1).unwrap();
    let copy = &stored.definition["criteria"][0];
    assert_eq!(copy["test"]["values"], json!(["khoác"]));
    assert_eq!(
        (&copy["id"], &copy["lib"]),
        (&json!("ao"), &json!("lib-ao"))
    );
}

/// AC-6 for what "Gom nhóm" makes and for a folder read as one table: a
/// group, or a line of any file, is placed once and keeps its source.
#[test]
fn groups_and_lines_of_several_files_are_placed_once() {
    let dir = tempfile::tempdir().unwrap();
    let mut conn = database();
    let monday = [
        ("HD1", Some("Áo"), Some(10_000.0)),
        ("HD1", Some("Quần"), Some(10_000.0)),
        ("HD2", Some("Quần"), Some(500_000.0)),
    ];
    let tuesday = [("HD9", Some("Áo"), Some(1.0)), ("HD8", None, None)];
    let mut def = workflow(&params(), &[("class:k1", "kept", "table.filter", keep())]);
    def["nodes"][1] = json!({ "id": "lines", "type": "source.folder", "params": {
        "schema": "hdct", "schema_version": 1, "mode": "merged", "code_column": "invoice" } });
    let files: BTreeMap<String, Vec<PathBuf>> = [(
        "lines".to_string(),
        vec![
            workbook(dir.path(), "a.xlsx", &monday),
            workbook(dir.path(), "b.xlsx", &tuesday),
        ],
    )]
    .into();
    let run = run_draft(&mut conn, &def.to_string(), DAY, &files).unwrap();
    assert_eq!(run.status, RunStatus::Completed, "{:?}", run.nodes);
    let of: Vec<_> = run.branches["split"].iter().map(|b| b.records).collect();
    assert_eq!(of, [2, 1, 1, 1, 5]);
    let kept = run.filters.iter().find(|t| t.node_id == "kept").unwrap();
    let rows: Vec<_> = kept.rows.iter().map(|r| (r.row.file, r.row.row)).collect();
    assert_eq!(rows, [(0, 2), (1, 2)]);

    // Grouped first: HD1 is one record holding both of its lines.
    let nodes = def["nodes"].as_array_mut().unwrap();
    nodes.push(json!({ "id": "group", "type": "table.group", "params": {
        "group_by": ["invoice"], "join": ["item"], "sum": ["total"] } }));
    def["edges"][1]["to"]["node"] = json!("group");
    def["edges"].as_array_mut().unwrap().push(json!({
        "from": { "node": "group", "port": "table" }, "to": { "node": "split", "port": "table" } }));
    let run = run_draft(&mut conn, &def.to_string(), DAY, &files).unwrap();
    assert_eq!(run.status, RunStatus::Completed, "{:?}", run.nodes);
    let of: Vec<_> = run.branches["split"].iter().map(|b| b.records).collect();
    assert_eq!(of, [2, 1, 0, 1, 4]);
    let kept = run.filters.iter().find(|t| t.node_id == "kept").unwrap();
    assert_eq!(kept.rows[0].source_rows().len(), 2);
}

/// CR-044 §5: a blank cell is unknown unless the user says it means "no".
#[test]
fn a_blank_cell_goes_to_the_next_class_when_the_user_says_so() {
    let dir = tempfile::tempdir().unwrap();
    let mut conn = database();
    let mut lenient = classification();
    lenient["criteria"][0]["on_missing"] = json!("FALSE");
    definition_store::save_overwrite(
        &mut conn,
        LOCAL_USER,
        DefinitionKind::Classification,
        "nhom",
        &lenient,
        None,
    )
    .unwrap();
    let run = draft(
        &mut conn,
        &workflow(&params(), &[]),
        workbook(dir.path(), "a.xlsx", &LINES),
    );
    // HD4 (blank item, 300.000) now reaches the second class.
    let of: Vec<_> = run.branches["split"].iter().map(|b| b.records).collect();
    assert_eq!(of, [2, 2, 1, 1, 6]);
}

/// CR-044 §8: a sent workflow carries the conditions with it, under keys of
/// the receiver, and shows the sender the keywords before sending.
#[test]
fn a_sent_workflow_carries_its_classification() {
    let dir = tempfile::tempdir().unwrap();
    let mut conn = database();
    let mut linked = classification();
    linked["criteria"][0]["lib"] = json!("lib-ao");
    definition_store::save_overwrite(
        &mut conn,
        LOCAL_USER,
        DefinitionKind::Classification,
        "nhom",
        &linked,
        None,
    )
    .unwrap();
    let key = create_workflow(
        &conn,
        LOCAL_USER,
        "Phân loại",
        &workflow(&params(), &[]).to_string(),
    )
    .unwrap();
    let package = pack(&conn, &key, 1).unwrap();
    let shown = texts(&package);
    assert!(shown.iter().any(|g| g.texts.contains(&"sơ mi".to_string())));

    let mut other = common::database();
    let copy = receive(&mut other, "receiver", "t1", &package, SameName::Ask).unwrap();
    let files = [(
        "lines".to_string(),
        vec![workbook(dir.path(), "a.xlsx", &LINES)],
    )]
    .into();
    let run = run_from_editor(&mut other, &copy, 1, DAY, &files, false).unwrap();
    assert_eq!(run.status, RunStatus::Completed, "{:?}", run.nodes);
    let of: Vec<_> = run.branches["split"].iter().map(|b| b.records).collect();
    assert_eq!(of, [2, 1, 1, 2, 6]);
    let stored = definition_store::latest(&other, DefinitionKind::Classification).unwrap();
    assert!(stored[0].key != "nhom" && stored[0].definition["criteria"][0]["lib"].is_null());
}

/// CR-044 §5: several conditions of a class decide as soon as they can; a
/// blank cell only stops a line when the answer depends on it.
#[test]
fn a_blank_cell_stops_a_line_only_when_the_answer_depends_on_it() {
    let dir = tempfile::tempdir().unwrap();
    let mut conn = database();
    // (conditions of class 1, line, [class 1, class 2, no class, undecided])
    let both = json!([{ "criterion": "ao" }, { "criterion": "lon" }]);
    let either = json!([{ "criterion": "ao" }, { "criterion": "lon", "or": true }]);
    let not = json!([{ "criterion": "ao", "holds": false }]);
    let cases: [(&Value, Line, [usize; 4]); 6] = [
        (&either, ("HD1", None, Some(300_000.0)), [1, 0, 0, 0]),
        (&either, ("HD1", None, Some(50_000.0)), [0, 0, 0, 1]),
        (&both, ("HD1", None, Some(50_000.0)), [0, 0, 1, 0]),
        (&both, ("HD1", Some("Áo"), None), [0, 0, 0, 1]),
        (&not, ("HD1", Some("Quần"), None), [1, 0, 0, 0]),
        (&not, ("HD1", None, Some(300_000.0)), [0, 0, 0, 1]),
    ];
    for (index, (when, line, expected)) in cases.into_iter().enumerate() {
        let key = format!("nhom-{index}");
        let mut definition = classification();
        definition["classes"][0]["when"] = when.clone();
        definition_store::save_draft(
            &mut conn,
            LOCAL_USER,
            DefinitionKind::Classification,
            &key,
            &definition,
            None,
        )
        .unwrap();
        let mut split = params();
        split["classification"] = json!(key);
        let run = draft(
            &mut conn,
            &workflow(&split, &[]),
            workbook(dir.path(), &format!("{index}.xlsx"), &[line]),
        );
        let of: Vec<_> = counts(&run).iter().map(|(_, n)| *n).collect();
        assert_eq!(of[..4], expected, "case {index}");
    }
}
