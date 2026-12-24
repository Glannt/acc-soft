//! LNK-007, AC-DYN-004: a job that has nothing to do with returns, on files
//! with other columns, built with "Ghép bảng" and "Phân loại". Delivery notes
//! against the gate log of a warehouse: which notes left, how late, and
//! which never did. All names are test data.

mod common;

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

use audit_core::definition_store::{self, DefinitionKind, LOCAL_USER};
use audit_core::workflow_store::run_draft;
use rust_xlsxwriter::Workbook;
use serde_json::{Value, json};
use workflow_engine::execute::RunStatus;

fn book(dir: &Path, name: &str, rows: &[&[&str]]) -> PathBuf {
    let mut book = Workbook::new();
    let sheet = book.add_worksheet();
    for (row, cells) in (0..).zip(rows) {
        for (col, text) in (0..).zip(*cells) {
            if !text.is_empty() {
                sheet.write_string(row, col, *text).unwrap();
            }
        }
    }
    let path = dir.join(name);
    book.save(&path).unwrap();
    path
}

fn schema(name: &str, columns: &[(&str, &str, &str)]) -> Value {
    let columns: Vec<Value> = columns
        .iter()
        .map(|(key, label, kind)| json!({ "key": key, "label": label, "type": kind, "required": false }))
        .collect();
    json!({ "name": name, "code": name, "sheet": { "kind": "FIRST" },
            "layout": { "kind": "HEADER", "header_row": null }, "columns": columns })
}

fn edge(from: &str, port: &str, to: &str, input: &str) -> Value {
    json!({ "from": { "node": from, "port": port }, "to": { "node": to, "port": input } })
}

fn workflow() -> Value {
    let take = |side: &str, column: &str, key: &str, name: &str| json!({ "side": side, "column": column, "key": key, "name": name });
    json!({
        "schema_version": 1, "name": "Phiếu giao và cổng kho",
        "nodes": [
            { "id": "start", "type": "trigger.manual", "params": {} },
            { "id": "phieu", "type": "source.excel", "params": { "schema": "phieu" } },
            { "id": "cong", "type": "source.excel", "params": { "schema": "cong" } },
            { "id": "ghep", "type": "table.link", "params": { "link": {
                "id": "ra", "name": "Lượt ra cổng",
                "keys": [{ "left": "xe", "right": "bien_so" }],
                "time": { "left": "hen", "right": "luc", "before_minutes": 60, "after_minutes": 60 },
                "columns": [
                    take("left", "so", "so", "Số phiếu"), take("left", "hen", "hen", "Giờ hẹn"),
                    take("left", "ghi_chu", "ghi_chu", "Dặn dò"), take("right", "luc", "luc", "Giờ ra cổng")
                ]
            } } },
            { "id": "loai", "type": "table.classify", "params": {
                "classification": "loai", "column": "loai", "column_name": "Tình trạng",
                "classes": [{ "id": "gap", "name": "Giao gấp" }, { "id": "chua_ra", "name": "Chưa ra cổng" }, { "id": "tre", "name": "Ra trễ" }]
            } }
        ],
        "edges": [
            edge("start", "start", "phieu", "start"), edge("start", "start", "cong", "start"),
            edge("phieu", "table", "ghep", "left"), edge("cong", "table", "ghep", "right"),
            edge("ghep", "table", "loai", "table")
        ]
    })
}

#[test]
fn delivery_notes_are_linked_to_the_gate_log_and_sorted() {
    let mut conn = common::database();
    let notes = schema(
        "PHIEU",
        &[
            ("so", "Số phiếu", "CODE"),
            ("xe", "Xe", "CODE"),
            ("hen", "Giờ hẹn", "DATE_TIME"),
            ("ghi_chu", "Dặn dò", "TEXT"),
        ],
    );
    let gate = schema(
        "CONG",
        &[("bien_so", "Biển số", "CODE"), ("luc", "Lúc", "DATE_TIME")],
    );
    let states = json!({
        "name": "Tình trạng giao",
        "criteria": [
            { "id": "gap", "label": "Dặn giao gấp", "column": "ghi_chu", "on_missing": "FALSE",
              "test": { "op": "CONTAINS", "values": ["gấp", "hỏa tốc"] } },
            { "id": "ra", "label": "Có lượt ra", "column": "ra_result",
              "test": { "op": "TEXT_EQ", "values": ["Có khớp"] } },
            { "id": "tre", "label": "Ra sau giờ hẹn", "column": "luc",
              "test": { "op": "COMPARE", "cmp": "GT", "right": { "column": "hen" } } }
        ],
        "classes": [
            { "id": "gap", "when": [{ "criterion": "gap" }] },
            { "id": "chua_ra", "when": [{ "criterion": "ra", "holds": false }] },
            { "id": "tre", "when": [{ "criterion": "tre" }] }
        ]
    });
    for (kind, key, value) in [
        (DefinitionKind::SourceSchema, "phieu", &notes),
        (DefinitionKind::SourceSchema, "cong", &gate),
        (DefinitionKind::Classification, "loai", &states),
    ] {
        definition_store::save_draft(&mut conn, LOCAL_USER, kind, key, value, None).unwrap();
    }
    let dir = tempfile::tempdir().unwrap();
    let files = BTreeMap::from([
        (
            "phieu".to_string(),
            vec![book(
                dir.path(),
                "phieu.xlsx",
                &[
                    &["Số phiếu", "Xe", "Giờ hẹn", "Dặn dò"],
                    &["G1", "51C-1", "03/12/2026 08:00", "Hỏa tốc"],
                    &["G2", "51C-2", "03/12/2026 08:00", ""],
                    &["G3", "51C-3", "03/12/2026 08:00", ""],
                    &["G4", "51C-4", "03/12/2026 08:00", ""],
                ],
            )],
        ),
        (
            "cong".to_string(),
            vec![book(
                dir.path(),
                "cong.xlsx",
                &[
                    &["Biển số", "Lúc"],
                    &["51C-1", "03/12/2026 08:10"],
                    &["51C-2", "03/12/2026 08:20"],
                    &["51C-3", "03/12/2026 07:50"],
                    &["51C-4", "03/12/2026 09:01"],
                ],
            )],
        ),
    ]);
    let run = run_draft(&mut conn, &workflow().to_string(), "2026-12-03", &files).unwrap();
    assert_eq!(run.status, RunStatus::Completed, "{:?}", run.nodes);
    let counts: Vec<_> = run.branches["loai"]
        .iter()
        .map(|b| (b.label.as_str(), b.records))
        .collect();
    assert_eq!(
        counts,
        [
            ("Giao gấp", 1),
            // 51C-4 left 61 minutes after its time, outside the 60 allowed.
            ("Chưa ra cổng", 1),
            ("Ra trễ", 1),
            ("Chưa phân loại", 1),
            ("Chưa đủ dữ liệu", 0),
            ("Tất cả", 4),
        ]
    );
}
