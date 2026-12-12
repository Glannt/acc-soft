//! CR-027: old grouping (file declaration, per-group criteria) moves into
//! "Gom nhóm" steps; the migration is idempotent and refuses what it cannot
//! carry over with the same meaning.

mod common;

use audit_core::grouping_migration::{Migrated, MigrationError, migrate};
use rusqlite::{Connection, params};
use serde_json::{Value, json};

fn put(conn: &Connection, kind: &str, key: &str, definition: &Value) {
    conn.execute(
        "INSERT INTO config_definition
         (kind, def_key, version, definition_json, sha256, author, created_at)
         VALUES (?1, ?2, 1, ?3, ?4, 'test', '2026-12-11T00:00:00+07:00')",
        params![kind, key, definition.to_string(), "0".repeat(64)],
    )
    .unwrap();
}

fn get(conn: &Connection, kind: &str, key: &str) -> Value {
    let text: String = conn
        .query_row(
            "SELECT definition_json FROM config_definition WHERE kind = ?1 AND def_key = ?2",
            params![kind, key],
            |row| row.get(0),
        )
        .unwrap();
    serde_json::from_str(&text).unwrap()
}

fn workflow_of(conn: &Connection) -> Value {
    let text: String = conn
        .query_row("SELECT definition_json FROM workflow_version", [], |row| {
            row.get(0)
        })
        .unwrap();
    serde_json::from_str(&text).unwrap()
}

#[allow(clippy::needless_pass_by_value)] // test helper: built with json! at the call
fn node(id: &str, kind: &str, params: Value) -> Value {
    json!({ "id": id, "type": kind, "params": params, "position": { "x": 100, "y": 100 } })
}

fn edge(from: (&str, &str), to: (&str, &str)) -> Value {
    json!({ "from": { "node": from.0, "port": from.1 }, "to": { "node": to.0, "port": to.1 } })
}

fn conditional(scope: &str, quantifier: Option<&str>) -> Value {
    let mut when = json!({ "criterion": "sale", "holds": true });
    if let Some(q) = quantifier {
        when["quantifier"] = json!(q);
    }
    json!({
        "name": "Sale",
        "grain": { "kind": "GROUP", "key": ["ma_hoa_don"] },
        "criteria": [
            { "id": "sale", "column": "ten_hang", "label": "Sale",
              "test": { "op": "CONTAINS_KEYWORD", "keywords": ["sale"] } },
            { "id": "pct", "column": "giam_gia_pct", "label": "Giảm %", "test": { "op": "HAS_VALUE" } },
            { "id": "giam_hd", "column": "giam_gia_hoa_don", "label": "Giảm HĐ", "test": { "op": "HAS_VALUE" } }
        ],
        "combination": { "kind": "CONDITIONAL", "rules": [{
            "id": "r", "name": "Đơn sale", "scope": scope, "when": [when],
            "then": [
                { "criterion": "pct", "action": "OPTIONAL" },
                { "criterion": "giam_hd", "action": "FORBID", "message": "Cần kiểm tra" }
            ],
            "severity": "WARNING"
        }] },
        "message": "Cần kiểm tra"
    })
}

/// The HDCT ↔ BC data of the user's database, reduced.
fn seed(conn: &Connection, group_set: &Value) {
    put(
        conn,
        "SOURCE_SCHEMA",
        "hdct",
        &json!({
            "name": "HDCT", "code": "HDCT", "sheet": { "kind": "FIRST" },
            "layout": { "kind": "HEADER", "header_row": null },
            "group_key": ["ma_hoa_don"],
            "columns": [
                { "key": "ma_hoa_don", "label": "Mã hóa đơn", "type": "CODE" },
                { "key": "ten_hang", "label": "Tên hàng", "type": "TEXT" },
                { "key": "thanh_tien", "label": "Thành tiền", "type": "MONEY" },
                { "key": "giam_gia_pct", "label": "Giảm %", "type": "PERCENT" },
                { "key": "tong_tien_hang", "label": "Tổng tiền hàng", "type": "MONEY", "group_value": true },
                { "key": "giam_gia_hoa_don", "label": "Giảm HĐ", "type": "MONEY", "group_value": true }
            ],
            "column_groups": [{ "name": "Nhóm cột 1", "columns": ["thanh_tien"] }]
        }),
    );
    put(
        conn,
        "SOURCE_SCHEMA",
        "bc",
        &json!({
            "name": "BC", "code": "BC", "sheet": { "kind": "FIRST" },
            "layout": { "kind": "KIOTVIET_DAILY_REPORT" }, "group_key": []
        }),
    );
    put(
        conn,
        "RECONCILE_SET",
        "hdct_bc",
        &json!({
            "name": "HDCT ↔ BC",
            "keys": [{ "left": "ma_hoa_don", "right": "document_code", "trim": true, "ignore_case": false }],
            "left_aggregation": "SUM_BY_KEY", "right_aggregation": "SUM_BY_KEY",
            "comparisons": [{ "id": "tong", "blank_as": "UNKNOWN",
                "left": [{ "column": "tong_tien_hang", "negate": false }],
                "right": [{ "column": "paid_amount", "negate": false }] }],
            "right_table": "LINE"
        }),
    );
    put(conn, "CRITERIA_SET", "sale_group", group_set);
    put(conn, "CRITERIA_SET", "sale_row", &conditional("ROW", None));
    conn.execute(
        "INSERT INTO workflow (id, key, name, created_at) VALUES ('w', 'w', 'W', 'now')",
        [],
    )
    .unwrap();
    let workflow = json!({
        "name": "W", "schema_version": 1,
        "nodes": [
            node("start", "trigger.manual", json!({})),
            node("hdct", "source.excel", json!({ "schema": "hdct", "schema_version": 1 })),
            node("bc", "source.excel", json!({ "schema": "bc" })),
            node("doi_soat", "reconcile.tables", json!({ "set": "hdct_bc", "set_version": 1 })),
            node("r_group", "check.criteria", json!({ "criteria": "sale_group", "criteria_version": 1 })),
            node("r_row", "check.criteria", json!({ "criteria": "sale_row", "criteria_version": 1 }))
        ],
        "edges": [
            edge(("start", "start"), ("hdct", "start")),
            edge(("start", "start"), ("bc", "start")),
            edge(("hdct", "table"), ("doi_soat", "left")),
            edge(("bc", "table"), ("doi_soat", "right")),
            edge(("hdct", "table"), ("r_group", "table")),
            edge(("hdct", "table"), ("r_row", "table"))
        ]
    });
    conn.execute(
        "INSERT INTO workflow_version (workflow_id, version, status, schema_version, definition_json, sha256, created_at)
         VALUES ('w', 1, 'DRAFT', 1, ?1, ?2, 'now')",
        params![workflow.to_string(), "0".repeat(64)],
    )
    .unwrap();
}

#[test]
fn moves_grouping_into_group_steps_once() {
    let conn = common::database();
    seed(&conn, &conditional("GROUP", Some("ANY_LINE")));

    let done = migrate(&conn).unwrap();
    assert_eq!(
        done,
        Migrated {
            definitions: 5,
            workflows: 1
        }
    );

    // The file declaration keeps only columns and types.
    let schema = get(&conn, "SOURCE_SCHEMA", "hdct");
    assert!(schema.get("group_key").is_none() && schema.get("column_groups").is_none());
    assert!(schema["columns"][4].get("group_value").is_none());
    // A per-group set reads the grouped table: no grain, no quantifier;
    // the optional target and its criterion are dropped (its column is not
    // grouped), the line set keeps all three.
    let set = get(&conn, "CRITERIA_SET", "sale_group");
    assert!(set.get("grain").is_none());
    let ids: Vec<&str> = set["criteria"]
        .as_array()
        .unwrap()
        .iter()
        .map(|c| c["id"].as_str().unwrap())
        .collect();
    assert_eq!(ids, ["sale", "giam_hd"]);
    assert_eq!(
        get(&conn, "CRITERIA_SET", "sale_row")["criteria"]
            .as_array()
            .unwrap()
            .len(),
        3
    );
    assert!(set["combination"]["rules"][0].get("scope").is_none());
    assert!(
        set["combination"]["rules"][0]["when"][0]
            .get("quantifier")
            .is_none()
    );

    let workflow = workflow_of(&conn);
    let nodes = workflow["nodes"].as_array().unwrap();
    let groups: Vec<&Value> = nodes
        .iter()
        .filter(|n| n["type"] == "table.group")
        .collect();
    // One step per reader, with the columns it reads (texts are joined for
    // the check); the line check still reads the file.
    assert_eq!(groups.len(), 2);
    assert_eq!(
        groups[0]["params"],
        json!({ "group_by": ["ma_hoa_don"], "once": ["tong_tien_hang"] })
    );
    assert_eq!(
        groups[1]["params"],
        json!({ "group_by": ["ma_hoa_don"], "once": ["giam_gia_hoa_don"], "join": ["ten_hang"] })
    );
    let into = |to: &str| -> String {
        workflow["edges"]
            .as_array()
            .unwrap()
            .iter()
            .find(|e| e["to"]["node"] == to && e["to"]["port"] != "start")
            .unwrap()["from"]["node"]
            .as_str()
            .unwrap()
            .to_string()
    };
    assert_eq!(into("doi_soat"), groups[0]["id"].as_str().unwrap());
    assert_eq!(into("r_group"), groups[1]["id"].as_str().unwrap());
    assert_eq!(into("r_row"), "hdct");
    workflow_engine::validate_json(&workflow.to_string()).unwrap();

    // Hashes match the new text, and a second run changes nothing.
    let (text, hash): (String, String) = conn
        .query_row(
            "SELECT definition_json, sha256 FROM config_definition WHERE def_key = 'hdct'",
            [],
            |row| Ok((row.get(0)?, row.get(1)?)),
        )
        .unwrap();
    assert_ne!(hash, "0".repeat(64));
    assert_eq!(text, schema.to_string());
    assert_eq!(migrate(&conn).unwrap(), Migrated::default());
}

#[test]
fn refuses_every_line_and_changes_nothing() {
    let conn = common::database();
    seed(&conn, &conditional("GROUP", Some("ALL_LINES")));

    let error = migrate(&conn).unwrap_err();
    assert!(matches!(error, MigrationError::Unsupported(_)), "{error}");
    let schema = get(&conn, "SOURCE_SCHEMA", "hdct");
    assert!(schema.get("group_key").is_some(), "rolled back");
}
