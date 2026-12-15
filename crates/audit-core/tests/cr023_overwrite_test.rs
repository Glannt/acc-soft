//! CR-023 §3.5 (owner decision 10/12/2026): "Lưu" rewrites the current
//! version in place; only "Tạo phiên bản mới" makes a version, with its own
//! new version of every configuration its steps read.

mod common;

use audit_core::definition_store::{self, DefinitionKind};
use audit_core::workflow_store::{new_version, overwrite_version, versions};
use common::{user_workflow, user_workflow_definition};
use rusqlite::Connection;
use serde_json::{Value, json};

fn stored(conn: &Connection, version: i64) -> Value {
    let text: String = conn
        .query_row(
            "SELECT definition_json FROM workflow_version WHERE version = ?1",
            [version],
            |row| row.get(0),
        )
        .unwrap();
    serde_json::from_str(&text).unwrap()
}

fn pin(definition: &Value, node: &str, param: &str) -> i64 {
    let node = definition["nodes"]
        .as_array()
        .unwrap()
        .iter()
        .find(|n| n["id"] == node)
        .unwrap();
    node["params"][param].as_i64().unwrap()
}

#[test]
fn saving_rewrites_the_version_and_its_configuration_in_place() {
    let mut conn = common::database();
    let key = user_workflow(&mut conn);
    let mut edited = user_workflow_definition();
    edited["name"] = json!("Đã sửa");
    overwrite_version(&conn, &key, 1, &edited.to_string()).unwrap();
    assert_eq!(versions(&conn, &key).unwrap().len(), 1);
    assert_eq!(stored(&conn, 1)["name"], "Đã sửa");

    let mut schema = definition_store::load(&conn, DefinitionKind::SourceSchema, "hdct", 1)
        .unwrap()
        .definition;
    schema["name"] = json!("HDCT mới");
    let saved = definition_store::save_overwrite(
        &mut conn,
        "LOCAL_USER",
        DefinitionKind::SourceSchema,
        "hdct",
        &schema,
        None,
    )
    .unwrap();
    assert_eq!(saved, 1);
    let all = definition_store::versions(&conn, DefinitionKind::SourceSchema, "hdct").unwrap();
    assert_eq!(all.len(), 1);
    assert_eq!(all[0].definition["name"], "HDCT mới");
    // Saving the same content again is not an error.
    definition_store::save_overwrite(
        &mut conn,
        "LOCAL_USER",
        DefinitionKind::SourceSchema,
        "hdct",
        &schema,
        None,
    )
    .unwrap();
    // Identity stays fixed.
    assert!(
        conn.execute("UPDATE config_definition SET version = 9", [])
            .is_err()
    );
    assert!(
        conn.execute("UPDATE workflow_version SET status = 'ACTIVE'", [])
            .is_err()
    );
}

#[test]
fn a_new_version_gets_its_own_configuration_and_the_old_one_stays() {
    let mut conn = common::database();
    let key = user_workflow(&mut conn);
    let made = new_version(
        &mut conn,
        "LOCAL_USER",
        &key,
        1,
        &user_workflow_definition().to_string(),
        None,
    )
    .unwrap();
    assert_eq!(made, 2);

    let old = stored(&conn, 1);
    let new = stored(&conn, 2);
    // "lines" and "ao" read different configurations; "pair" its set.
    for (node, param) in [
        ("lines", "schema_version"),
        ("pair", "set_version"),
        ("ao", "criteria_version"),
    ] {
        assert_eq!(pin(&old, node, param), 1, "{node}");
        assert_eq!(pin(&new, node, param), 2, "{node}");
    }
    // One copy per configuration, however many steps read it.
    let hdct = definition_store::versions(&conn, DefinitionKind::SourceSchema, "hdct").unwrap();
    assert_eq!(hdct.len(), 2);

    // "Lưu" on the new version now rewrites v2 of the configuration, never v1.
    let mut schema = hdct[0].definition.clone();
    schema["name"] = json!("Chỉ ở v2");
    let saved = definition_store::save_overwrite(
        &mut conn,
        "LOCAL_USER",
        DefinitionKind::SourceSchema,
        "hdct",
        &schema,
        None,
    )
    .unwrap();
    assert_eq!(saved, 2);
    let v1 = definition_store::load(&conn, DefinitionKind::SourceSchema, "hdct", 1).unwrap();
    assert_eq!(v1.definition["name"], "Hóa đơn chi tiết");
}
