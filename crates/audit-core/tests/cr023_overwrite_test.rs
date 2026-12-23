//! CR-023 §3.5 (owner decision 10/12/2026): "Lưu" rewrites the current
//! version in place; only "Tạo phiên bản mới" makes a version, with its own
//! new version of every configuration its steps read.

mod common;

use audit_core::definition_store::{self, DefinitionKind};
use audit_core::workflow_store::{
    archive_workflow, overwrite_version, run_detail, run_from_editor, versions,
};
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

// CR-041: the history keeps its own copy of the workflow and its
// configurations, so "Lưu" never changes what an old run shows.
#[test]
fn an_old_run_still_shows_what_it_ran_after_everything_is_overwritten() {
    let dir = tempfile::tempdir().unwrap();
    let (lines, report) = common::user_workbooks(dir.path());
    let mut conn = common::database();
    let key = user_workflow(&mut conn);
    let files = common::user_files(&lines, &report);
    let run = run_from_editor(&mut conn, &key, 1, "2026-12-03", &files, true).unwrap();
    let run_id = run.workflow_run_id.unwrap();
    let before = run_detail(&conn, &run_id).unwrap();
    assert!(before.snapshot_exact);
    assert!(before.graph.nodes.iter().any(|n| n.id == "ao"));

    let mut edited = user_workflow_definition();
    for (list, keep) in [("nodes", "id"), ("edges", "from")] {
        edited[list].as_array_mut().unwrap().retain(|item| {
            item[keep] != "ao" && item[keep]["node"] != "ao" && item["to"]["node"] != "ao"
        });
    }
    overwrite_version(&conn, &key, 1, &edited.to_string()).unwrap();
    let kind = DefinitionKind::SourceSchema;
    let mut schema = definition_store::load(&conn, kind, "hdct", 1)
        .unwrap()
        .definition;
    schema["name"] = json!("Đã sửa");
    definition_store::save_overwrite(&mut conn, "LOCAL_USER", kind, "hdct", &schema, None).unwrap();
    archive_workflow(&conn, "LOCAL_USER", &key).unwrap();

    let after = run_detail(&conn, &run_id).unwrap();
    assert_eq!(after, before);
    let hdct = after
        .definitions
        .iter()
        .find(|d| d.kind == kind && d.key == "hdct")
        .unwrap();
    assert_eq!(hdct.definition["name"], "Hóa đơn chi tiết");
    assert_eq!(
        versions(&conn, &key).unwrap().len(),
        1,
        "no version was made"
    );
}
