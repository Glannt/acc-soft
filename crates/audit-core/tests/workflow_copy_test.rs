//! CR-040: a workflow sent to another account is an independent copy.

mod common;

use audit_core::Finding;
use audit_core::definition_store::{self, DefinitionKind};
use audit_core::workflow_copy::{self, CopyError, MAX_PACKAGE_BYTES, SameName, pack, texts};
use audit_core::workflow_store::{
    WorkflowEventKind, archive_workflow, create_workflow, is_owner, list_runs, list_workflows,
    overwrite_version, rename_workflow, run_detail, run_from_editor, save_version_draft,
    version_draft, versions, workflow_events,
};
use common::{database, user_files, user_workbooks, user_workflow, user_workflow_definition};
use rusqlite::Connection;
use serde_json::{Value, json};

const DAY: &str = "2026-12-03";
const NAME: &str = "Kiểm tra tệp Excel";

fn sent() -> (Connection, String, Value) {
    let mut conn = database();
    let key = user_workflow(&mut conn);
    let package = pack(&conn, &key, 1).unwrap();
    (conn, key, package)
}

/// Receives as a new workflow, whatever names are taken.
fn receive(
    conn: &mut Connection,
    actor: &str,
    transfer: &str,
    package: &Value,
) -> Result<String, CopyError> {
    workflow_copy::receive(conn, actor, transfer, package, SameName::New)
}

/// Every row of every table a copy may touch.
fn rows(conn: &Connection) -> Vec<(String, i64)> {
    [
        "workflow",
        "workflow_version",
        "workflow_event",
        "workflow_version_event",
        "config_definition",
        "config_status_event",
    ]
    .iter()
    .map(|table| {
        let sql = format!("SELECT COUNT(*) FROM {table}");
        let n = conn.query_row(&sql, [], |row| row.get(0)).unwrap();
        ((*table).to_string(), n)
    })
    .collect()
}

fn hashes(conn: &Connection) -> Vec<String> {
    let mut statement = conn
        .prepare("SELECT kind || def_key || version || sha256 FROM config_definition ORDER BY 1")
        .unwrap();
    statement
        .query_map([], |row| row.get(0))
        .unwrap()
        .collect::<Result<_, _>>()
        .unwrap()
}

/// What a finding tells the user; the configuration keys differ by design.
fn said(findings: &[Finding]) -> Vec<String> {
    let mut all: Vec<String> = findings
        .iter()
        .map(|f| {
            format!(
                "{:?}|{}|{:?}|{:?}",
                f.severity, f.message, f.expected, f.actual
            )
        })
        .collect();
    all.sort();
    all
}

fn name_of(conn: &Connection, key: &str) -> String {
    list_workflows(conn)
        .unwrap()
        .into_iter()
        .find(|w| w.key == key)
        .unwrap()
        .name
}

fn refused(package: &Value) -> CopyError {
    let mut conn = database();
    let before = rows(&conn);
    let error = receive(&mut conn, "b", "t1", package).unwrap_err();
    assert_eq!(rows(&conn), before, "{error:?}");
    error
}

fn definition<'a>(package: &'a mut Value, kind: &str) -> &'a mut Value {
    package["definitions"]
        .as_array_mut()
        .unwrap()
        .iter_mut()
        .find(|d| d["kind"] == kind)
        .unwrap()
}

#[test]
fn a_copy_runs_on_an_empty_database_with_the_same_findings() {
    let dir = tempfile::tempdir().unwrap();
    let (left, right) = user_workbooks(dir.path());
    let files = user_files(&left, &right);
    let (mut a, key, package) = sent();
    let mut b = database();
    let copy = receive(&mut b, "b", "t1", &package).unwrap();
    let original = run_from_editor(&mut a, &key, 1, DAY, &files, false).unwrap();
    let received = run_from_editor(&mut b, &copy, 1, DAY, &files, false).unwrap();
    assert_ne!(original.findings.len(), 0);
    assert_eq!(said(&received.findings), said(&original.findings));
    assert_eq!(received.status, original.status);
}

#[test]
fn editing_the_copy_or_the_original_leaves_the_other_as_it_was() {
    // Same database on purpose: two accounts may share one machine.
    let (mut conn, key, package) = sent();
    let before = hashes(&conn);
    let copy = receive(&mut conn, "b", "t1", &package).unwrap();
    assert_ne!(copy, key);
    let after = hashes(&conn);
    assert!(before.iter().all(|h| after.contains(h)));
    assert_eq!(after.len(), before.len() * 2);

    let mine = pack(&conn, &copy, 1).unwrap();
    let old = pack(&conn, &key, 1).unwrap();
    let set = mine["definitions"]
        .as_array()
        .unwrap()
        .iter()
        .find(|d| d["kind"] == "CRITERIA_SET")
        .unwrap();
    let mut changed = set["definition"].clone();
    changed["name"] = json!("Đã sửa");
    definition_store::save_overwrite(
        &mut conn,
        "b",
        DefinitionKind::CriteriaSet,
        set["key"].as_str().unwrap(),
        &changed,
        None,
    )
    .unwrap();
    assert_eq!(pack(&conn, &key, 1).unwrap(), old);
    assert_ne!(pack(&conn, &copy, 1).unwrap(), mine);
}

#[test]
fn the_package_holds_only_the_workflow_and_what_its_steps_read() {
    let (mut conn, key, _) = sent();
    let extra = json!({
        "name": "Không dùng", "code": "X", "sheet": { "kind": "FIRST" },
        "layout": { "kind": "POSITION", "first_data_row": 1 },
        "columns": [{ "key": "a", "letter": "A", "type": "TEXT" }]
    });
    definition_store::save_draft(
        &mut conn,
        "secret-account",
        DefinitionKind::SourceSchema,
        "unused",
        &extra,
        Some("lý do riêng"),
    )
    .unwrap();
    save_version_draft(&conn, &key, 1, r#"{"name":"nháp riêng"}"#).unwrap();
    rename_workflow(&conn, "secret-account", &key, "Tên đang hiện").unwrap();

    let package = pack(&conn, &key, 1).unwrap();
    let keys = |v: &Value| {
        let mut keys: Vec<String> = v.as_object().unwrap().keys().cloned().collect();
        keys.sort();
        keys
    };
    assert_eq!(keys(&package), ["definitions", "format", "workflow"]);
    assert_eq!(
        keys(&package["workflow"]),
        ["edges", "name", "nodes", "schema_version"]
    );
    let definitions = package["definitions"].as_array().unwrap();
    assert_eq!(definitions.len(), 5);
    for definition in definitions {
        assert_eq!(keys(definition), ["definition", "key", "kind", "version"]);
    }
    assert_eq!(package["workflow"]["name"], "Tên đang hiện");
    let text = package.to_string();
    for private in [
        "secret-account",
        "LOCAL_USER",
        "lý do riêng",
        "nháp riêng",
        "Không dùng",
        NAME,
    ] {
        assert!(!text.contains(private), "{private}");
    }
}

#[test]
fn unpinned_steps_are_sent_with_the_newest_version_and_two_versions_stay_apart() {
    let (mut conn, _, _) = sent();
    let mut second = definition_store::load(&conn, DefinitionKind::CriteriaSet, "ao", 1)
        .unwrap()
        .definition;
    second["name"] = json!("Có áo bản 2");
    definition_store::save_draft(
        &mut conn,
        "a",
        DefinitionKind::CriteriaSet,
        "ao",
        &second,
        None,
    )
    .unwrap();
    let mut workflow = user_workflow_definition();
    let nodes = workflow["nodes"].as_array_mut().unwrap();
    let mut newest = nodes.iter().find(|n| n["id"] == "ao").unwrap().clone();
    newest["id"] = json!("ao2");
    newest["params"]
        .as_object_mut()
        .unwrap()
        .remove("criteria_version");
    nodes.push(newest);
    workflow["edges"].as_array_mut().unwrap().push(
        json!({ "from": { "node": "lines", "port": "table" }, "to": { "node": "ao2", "port": "table" } }),
    );
    let key = create_workflow(&conn, "a", "Hai bản", &workflow.to_string()).unwrap();
    let package = pack(&conn, &key, 1).unwrap();

    let mut b = database();
    let copy = receive(&mut b, "b", "t1", &package).unwrap();
    let got = pack(&b, &copy, 1).unwrap();
    let name = |step: &str| {
        let node = got["workflow"]["nodes"]
            .as_array()
            .unwrap()
            .iter()
            .find(|n| n["id"] == step)
            .unwrap();
        assert_eq!(node["params"]["criteria_version"], 1);
        got["definitions"]
            .as_array()
            .unwrap()
            .iter()
            .find(|d| d["key"] == node["params"]["criteria"])
            .unwrap()["definition"]["name"]
            .clone()
    };
    assert_eq!(name("ao"), "Có áo");
    assert_eq!(name("ao2"), "Có áo bản 2");
}

#[test]
fn library_links_are_not_sent() {
    let (mut conn, _, _) = sent();
    let mut set = definition_store::load(&conn, DefinitionKind::CriteriaSet, "ao", 1)
        .unwrap()
        .definition;
    set["criteria"][0]["lib"] = json!("lib-ao");
    definition_store::save_overwrite(
        &mut conn,
        "a",
        DefinitionKind::CriteriaSet,
        "ao",
        &set,
        None,
    )
    .unwrap();
    let key = list_workflows(&conn).unwrap()[0].key.clone();
    let mut package = pack(&conn, &key, 1).unwrap();
    assert!(!package.to_string().contains("lib-ao"));

    // A package made by hand does not reach the recipient's library either.
    definition(&mut package, "CRITERIA_SET")["definition"]["criteria"][0]["lib"] = json!("lib-ao");
    let mut b = database();
    receive(&mut b, "b", "t1", &package).unwrap();
    let linked: i64 = b
        .query_row(
            "SELECT COUNT(*) FROM config_definition WHERE definition_json LIKE '%lib-ao%'",
            [],
            |row| row.get(0),
        )
        .unwrap();
    assert_eq!(linked, 0);
}

#[test]
fn a_workflow_that_misses_a_configuration_is_not_sent() {
    let conn = database();
    let key = create_workflow(&conn, "a", NAME, &user_workflow_definition().to_string()).unwrap();
    let error = pack(&conn, &key, 1).unwrap_err();
    assert_eq!(error.code(), "COPY_INCOMPLETE");
    assert!(error.to_string().contains("lines"), "{error}");
}

#[test]
fn a_taken_name_gets_a_number_even_at_full_length() {
    let (mut conn, key, _) = sent();
    let long = "ă".repeat(80);
    rename_workflow(&conn, "a", &key, &long).unwrap();
    let package = pack(&conn, &key, 1).unwrap();
    let second = receive(&mut conn, "b", "t1", &package).unwrap();
    let third = receive(&mut conn, "b", "t2", &package).unwrap();
    assert_eq!(name_of(&conn, &second), format!("{} (2)", "ă".repeat(76)));
    assert_eq!(name_of(&conn, &third), format!("{} (3)", "ă".repeat(76)));
}

#[test]
fn receiving_the_same_transfer_again_makes_no_second_copy() {
    let (_, _, package) = sent();
    let mut b = database();
    let first = receive(&mut b, "b", "t1", &package).unwrap();
    let before = rows(&b);
    assert_eq!(receive(&mut b, "b", "t1", &package).unwrap(), first);
    archive_workflow(&b, "b", &first).unwrap();
    assert_eq!(receive(&mut b, "b", "t1", &package).unwrap(), first);
    assert_eq!(rows(&b)[0], before[0]);
    assert_eq!(versions(&b, &first).unwrap().len(), 1);
}

#[test]
fn a_package_from_an_older_app_without_defaulted_fields_is_accepted() {
    let (_, _, mut package) = sent();
    let set = definition(&mut package, "CRITERIA_SET");
    set["definition"]["criteria"][0]
        .as_object_mut()
        .unwrap()
        .remove("on_missing")
        .unwrap();
    receive(&mut database(), "b", "t1", &package).unwrap();
}

#[test]
fn a_package_this_app_does_not_know_asks_for_an_update() {
    let (_, _, good) = sent();
    let mut cases: Vec<(&str, Value)> = Vec::new();
    let mut change = |name, edit: &dyn Fn(&mut Value)| {
        let mut package = good.clone();
        edit(&mut package);
        cases.push((name, package));
    };
    change("format", &|p| {
        p["format"] = json!("acc-soft.workflow-copy/2");
    });
    change("step type", &|p| {
        p["workflow"]["nodes"][4]["type"] = json!("check.future");
    });
    change("step parameter", &|p| {
        p["workflow"]["nodes"][4]["params"]["future"] = json!("x");
    });
    change("workflow field", &|p| p["workflow"]["future"] = json!(true));
    change("definition kind", &|p| {
        p["definitions"][0]["kind"] = json!("FUTURE");
    });
    change("definition field", &|p| {
        definition(p, "CRITERIA_SET")["definition"]["future"] = json!(true);
    });
    change("test operator", &|p| {
        definition(p, "CRITERIA_SET")["definition"]["criteria"][0]["test"]["op"] = json!("FUTURE");
    });
    for (name, package) in cases {
        assert_eq!(
            refused(&package).code(),
            "COPY_FORMAT_UNSUPPORTED",
            "{name}"
        );
    }
}

#[test]
fn a_damaged_or_incomplete_package_is_refused_whole() {
    let (_, _, good) = sent();
    for package in [json!(null), json!([]), json!({}), json!({ "format": 1 })] {
        assert_eq!(refused(&package).code(), "COPY_CORRUPT");
    }

    let mut package = good.clone();
    package["definitions"].as_array_mut().unwrap().pop();
    assert_eq!(refused(&package).code(), "COPY_INCOMPLETE");

    let mut package = good.clone();
    package["workflow"]["nodes"][1]["params"]
        .as_object_mut()
        .unwrap()
        .remove("schema_version");
    assert_eq!(refused(&package).code(), "COPY_INCOMPLETE");

    let mut package = good.clone();
    let twice = package["definitions"][0].clone();
    package["definitions"].as_array_mut().unwrap().push(twice);
    assert_eq!(refused(&package).code(), "COPY_CORRUPT", "duplicate");

    let mut package = good.clone();
    let mut extra = package["definitions"][0].clone();
    extra["key"] = json!("not-used");
    package["definitions"].as_array_mut().unwrap().push(extra);
    assert_eq!(
        refused(&package).code(),
        "COPY_CORRUPT",
        "not used by a step"
    );

    let mut package = good.clone();
    package["definitions"][0]["kind"] = json!("CRITERION");
    assert_eq!(
        refused(&package).code(),
        "COPY_CORRUPT",
        "library criterion"
    );

    let mut package = good.clone();
    package["workflow"]["description"] = json!("x".repeat(MAX_PACKAGE_BYTES));
    assert_eq!(refused(&package).code(), "COPY_CORRUPT", "too large");

    let mut package = good.clone();
    definition(&mut package, "CRITERIA_SET")["definition"]["criteria"] = json!([]);
    assert!(matches!(refused(&package), CopyError::Definition(_)));

    let mut package = good;
    package["workflow"]["edges"] = json!([]);
    assert_eq!(refused(&package).code(), "WORKFLOW_INVALID");
}

#[test]
fn a_failure_half_way_leaves_nothing_behind() {
    let (_, _, package) = sent();
    let mut conn = database();
    conn.execute_batch(
        "CREATE TRIGGER stop BEFORE INSERT ON workflow_event
         BEGIN SELECT RAISE(ABORT, 'disk full'); END;",
    )
    .unwrap();
    let before = rows(&conn);
    receive(&mut conn, "b", "t1", &package).unwrap_err();
    assert_eq!(rows(&conn), before);
}

#[test]
fn a_workflow_too_large_to_send_says_so() {
    let (conn, _, _) = sent();
    let mut workflow = user_workflow_definition();
    workflow["description"] = json!("x".repeat(MAX_PACKAGE_BYTES));
    let key = create_workflow(&conn, "a", "Quá lớn", &workflow.to_string()).unwrap();
    assert_eq!(pack(&conn, &key, 1).unwrap_err().code(), "COPY_TOO_LARGE");
}

#[test]
fn the_review_list_shows_every_text_the_user_typed() {
    let (_, _, mut package) = sent();
    package["workflow"]["description"] = json!("0901234567");
    definition(&mut package, "SOURCE_SCHEMA")["definition"]["payment_methods"] =
        json!(["VCB 00112233"]);
    let shown = texts(&package);
    let all: Vec<&str> = shown
        .iter()
        .flat_map(|group| group.texts.iter().map(String::as_str))
        .collect();
    for typed in [
        NAME,
        "0901234567",
        "VCB 00112233",
        "áo",
        "Mã hóa đơn",
        "HDCT",
        "Chênh lệch cần kiểm tra",
        "Có áo",
        "HDCT ↔ BC",
    ] {
        assert!(all.contains(&typed), "{typed}: {all:?}");
    }
    for technical in ["CONTAINS_KEYWORD", "source.excel", "MONEY"] {
        assert!(!all.contains(&technical), "{technical}");
    }
}

/// CR-042 AC-1, AC-2: the received copy belongs to its receiver, who changes
/// it and finds their own runs in its history; the sender's stay the sender's.
#[test]
fn the_receiver_owns_the_copy_and_sees_their_own_runs() {
    let dir = tempfile::tempdir().unwrap();
    let (left, right) = user_workbooks(dir.path());
    let files = user_files(&left, &right);
    let (mut conn, key, package) = sent();
    run_from_editor(&mut conn, &key, 1, DAY, &files, true).unwrap();
    let copy = receive(&mut conn, "b", "t1", &package).unwrap();

    assert!(is_owner(&conn, &copy, "b").unwrap());
    assert!(!is_owner(&conn, &copy, "a").unwrap());
    assert!(!is_owner(&conn, &key, "b").unwrap());
    let theirs = pack(&conn, &copy, 1).unwrap();
    for definition in theirs["definitions"].as_array().unwrap() {
        let kind = DefinitionKind::parse(definition["kind"].as_str().unwrap()).unwrap();
        let owns = |key: &str| definition_store::is_owner_or_new(&conn, kind, key, "b").unwrap();
        assert!(owns(definition["key"].as_str().unwrap()));
        assert!(owns("not-made-yet"));
    }
    for definition in package["definitions"].as_array().unwrap() {
        let kind = DefinitionKind::parse(definition["kind"].as_str().unwrap()).unwrap();
        let key = definition["key"].as_str().unwrap();
        assert!(!definition_store::is_owner_or_new(&conn, kind, key, "b").unwrap());
    }

    assert_eq!(list_runs(&conn, &copy, 10).unwrap().len(), 0);
    run_from_editor(&mut conn, &copy, 1, DAY, &files, true).unwrap();
    assert_eq!(list_runs(&conn, &copy, 10).unwrap().len(), 1);

    // "Lưu nháp" leaves what runs as it is; "Lưu" writes over it, no new version.
    let current = |conn: &Connection| -> String {
        conn.query_row(
            "SELECT v.definition_json FROM workflow_version v
             JOIN workflow w ON w.id = v.workflow_id WHERE w.key = ?1",
            [&copy],
            |row| row.get(0),
        )
        .unwrap()
    };
    let before = current(&conn);
    let mut edited: Value = serde_json::from_str(&before).unwrap();
    edited["nodes"][0]["position"] = json!({ "x": 5, "y": 5 });
    save_version_draft(&conn, &copy, 1, &edited.to_string()).unwrap();
    assert_eq!(current(&conn), before);
    overwrite_version(&conn, &copy, 1, &edited.to_string()).unwrap();
    assert_ne!(current(&conn), before);
    assert_eq!(versions(&conn, &copy).unwrap().len(), 1);
    rename_workflow(&conn, "b", &copy, "Tên của tôi").unwrap();
    let names: Vec<String> = list_workflows(&conn)
        .unwrap()
        .into_iter()
        .map(|w| w.name)
        .collect();
    assert!(names.contains(&"Tên của tôi".to_string()), "{names:?}");
    // The run made before the edit is still there.
    assert_eq!(list_runs(&conn, &copy, 10).unwrap().len(), 1);
}

// CR-045: the receiver chooses what happens to a workflow of the same name.

const REPLACE: SameName = SameName::Replace { may_edit: true };

/// The package under the same name, but recognisably another workflow.
fn newer(package: &Value) -> Value {
    let mut next = package.clone();
    next["workflow"]["nodes"][0]["position"] = json!({ "x": 77.0, "y": 7.0 });
    next
}

fn position(conn: &Connection, key: &str) -> Value {
    pack(conn, key, 1).unwrap()["workflow"]["nodes"][0]["position"].clone()
}

#[test]
fn a_taken_name_stores_nothing_until_the_user_chooses() {
    let (mut conn, key, package) = sent();
    rename_workflow(&conn, "a", &key, &NAME.to_uppercase()).unwrap();
    let before = (rows(&conn), hashes(&conn));
    let error = workflow_copy::receive(&mut conn, "b", "t1", &package, SameName::Ask).unwrap_err();
    assert_eq!(error.code(), "WORKFLOW_NAME_TAKEN");
    assert_eq!((rows(&conn), hashes(&conn)), before);

    // An archived workflow does not hold its name.
    archive_workflow(&conn, "a", &key).unwrap();
    let copy = workflow_copy::receive(&mut conn, "b", "t1", &package, SameName::Ask).unwrap();
    assert_ne!(copy, key);
    assert_eq!(name_of(&conn, &copy), NAME);
}

#[test]
fn writing_over_keeps_the_workflow_its_runs_and_every_old_configuration() {
    let dir = tempfile::tempdir().unwrap();
    let (left, right) = user_workbooks(dir.path());
    let files = user_files(&left, &right);
    let (mut conn, key, package) = sent();
    let run = run_from_editor(&mut conn, &key, 1, DAY, &files, true).unwrap();
    let run_id = run.workflow_run_id.unwrap();
    let detail = |conn: &Connection| format!("{:?}", run_detail(conn, &run_id).unwrap());
    let old_run = detail(&conn);
    save_version_draft(&conn, &key, 1, r#"{"name":"nháp"}"#).unwrap();
    let configurations = hashes(&conn);
    let workflows = list_workflows(&conn).unwrap();

    let next = newer(&package);
    let got = workflow_copy::receive(&mut conn, "b", "t1", &next, REPLACE).unwrap();
    assert_eq!(got, key);
    assert_eq!(list_workflows(&conn).unwrap(), workflows);
    assert_eq!(versions(&conn, &key).unwrap().len(), 1);
    assert_eq!(position(&conn, &key), json!({ "x": 77.0, "y": 7.0 }));
    assert!(version_draft(&conn, &key, 1).unwrap().is_none());
    let after = hashes(&conn);
    assert!(configurations.iter().all(|h| after.contains(h)));
    assert_eq!(detail(&conn), old_run);

    let event = workflow_events(&conn, &key).unwrap().pop().unwrap();
    assert_eq!(event.kind, WorkflowEventKind::Replaced);
    assert_eq!(
        (event.actor.as_str(), event.source_key.as_deref()),
        ("b", Some("t1"))
    );

    // It runs, with the same findings as the workflow that was sent.
    let again = run_from_editor(&mut conn, &key, 1, DAY, &files, false).unwrap();
    assert_eq!(said(&again.findings), said(&run.findings));

    // The same transfer again changes nothing, whatever is chosen.
    let before = (rows(&conn), hashes(&conn));
    for choice in [SameName::Ask, SameName::New, REPLACE] {
        let same = workflow_copy::receive(&mut conn, "b", "t1", &next, choice).unwrap();
        assert_eq!(same, key);
    }
    assert_eq!((rows(&conn), hashes(&conn)), before);
}

#[test]
fn only_the_maker_or_an_editor_may_write_over_a_workflow() {
    let (mut conn, key, package) = sent();
    let next = newer(&package);
    let own = SameName::Replace { may_edit: false };
    let before = (rows(&conn), hashes(&conn), position(&conn, &key));
    let error = workflow_copy::receive(&mut conn, "b", "t1", &next, own).unwrap_err();
    assert_eq!(error.code(), "PERMISSION_DENIED");
    assert_eq!((rows(&conn), hashes(&conn), position(&conn, &key)), before);

    rename_workflow(&conn, "a", &key, "Khác").unwrap();
    let mine = receive(&mut conn, "b", "t1", &package).unwrap();
    let got = workflow_copy::receive(&mut conn, "b", "t2", &next, own).unwrap();
    assert_eq!(got, mine);
    assert_eq!(position(&conn, &mine), json!({ "x": 77.0, "y": 7.0 }));
}

#[test]
fn a_failure_while_writing_over_leaves_the_workflow_as_it_was() {
    let (mut conn, key, package) = sent();
    conn.execute_batch(
        "CREATE TRIGGER stop BEFORE INSERT ON workflow_event
         BEGIN SELECT RAISE(ABORT, 'disk full'); END;",
    )
    .unwrap();
    let before = (rows(&conn), hashes(&conn), position(&conn, &key));
    workflow_copy::receive(&mut conn, "b", "t1", &newer(&package), REPLACE).unwrap_err();
    assert_eq!((rows(&conn), hashes(&conn), position(&conn, &key)), before);
}
