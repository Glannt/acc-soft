//! WF-071: user-defined definitions, versions and lifecycle (ADR-012 §5).

use audit_core::definition_store::{
    DefinitionKind, DefinitionStatus, LOCAL_USER, RunMode, history, load, resolve_for_run,
    save_draft, transition, versions,
};
use audit_infrastructure::{apply_migrations, open_in_memory};
use rusqlite::Connection;
use serde_json::{Value, json};

const KIND: DefinitionKind = DefinitionKind::SourceSchema;

fn db() -> Connection {
    let mut conn = open_in_memory().unwrap();
    apply_migrations(&mut conn).unwrap();
    conn
}

fn schema(name: &str) -> Value {
    json!({
        "name": name,
        "code": "HDCT",
        "sheet": { "kind": "FIRST" },
        "layout": { "kind": "HEADER", "header_row": null },
        "columns": [
            { "key": "invoice_code", "label": "Mã hóa đơn", "type": "CODE", "required": true },
            { "key": "invoice_discount", "label": "Giảm giá hóa đơn", "type": "MONEY" }
        ]
    })
}

fn status(conn: &Connection, key: &str, version: i64) -> DefinitionStatus {
    load(conn, KIND, key, version).unwrap().status
}

/// Draft → Validated → Approved → Active.
fn activate(conn: &mut Connection, key: &str, version: i64) {
    for to in [
        DefinitionStatus::Validated,
        DefinitionStatus::Approved,
        DefinitionStatus::Active,
    ] {
        transition(conn, "LOCAL_USER", KIND, key, version, to, None).unwrap();
    }
}

#[test]
fn drafts_get_increasing_versions_and_keep_provenance() {
    let mut conn = db();
    let v1 = save_draft(
        &mut conn,
        "LOCAL_USER",
        KIND,
        "hdct",
        &schema("Hóa đơn chi tiết"),
        Some("Tạo mới"),
    )
    .unwrap();
    let v2 = save_draft(
        &mut conn,
        "LOCAL_USER",
        KIND,
        "hdct",
        &schema("Hóa đơn chi tiết (sửa)"),
        None,
    )
    .unwrap();
    assert_eq!((v1, v2), (1, 2));

    let stored = load(&conn, KIND, "hdct", 1).unwrap();
    assert_eq!(stored.status, DefinitionStatus::Draft);
    assert_eq!(stored.author, LOCAL_USER);
    assert_eq!(stored.change_reason.as_deref(), Some("Tạo mới"));
    assert_eq!(stored.sha256.len(), 64);
    assert_eq!(stored.definition["code"], "HDCT");

    let all = versions(&conn, KIND, "hdct").unwrap();
    assert_eq!(
        all.iter().map(|d| d.version).collect::<Vec<_>>(),
        vec![2, 1]
    );
}

#[test]
fn same_content_is_not_saved_twice() {
    let mut conn = db();
    save_draft(&mut conn, "LOCAL_USER", KIND, "hdct", &schema("A"), None).unwrap();
    let error = save_draft(&mut conn, "LOCAL_USER", KIND, "hdct", &schema("A"), None).unwrap_err();
    assert_eq!(error.code(), "DEFINITION_UNCHANGED");
    assert_eq!(versions(&conn, KIND, "hdct").unwrap().len(), 1);
}

#[test]
fn invalid_key_or_definition_is_refused_with_codes() {
    let mut conn = db();
    let error =
        save_draft(&mut conn, "LOCAL_USER", KIND, "Bad Key", &schema("A"), None).unwrap_err();
    assert_eq!(error.code(), "DEFINITION_INVALID");
    assert_eq!(error.details()[0].code, "DEFINITION_KEY_INVALID");

    let mut broken = schema("A");
    broken["code"] = json!("hd ct");
    let error = save_draft(&mut conn, "LOCAL_USER", KIND, "hdct", &broken, None).unwrap_err();
    let codes: Vec<&str> = error.details().iter().map(|d| d.code).collect();
    assert!(codes.contains(&"SCHEMA_CODE_INVALID"), "{codes:?}");

    let error = save_draft(
        &mut conn,
        "LOCAL_USER",
        KIND,
        "hdct",
        &json!({ "name": 1 }),
        None,
    )
    .unwrap_err();
    assert_eq!(error.details()[0].code, "DEFINITION_SHAPE_INVALID");
    assert_eq!(versions(&conn, KIND, "hdct").unwrap().len(), 0);
}

#[test]
fn reconcile_and_criteria_sets_are_validated_before_saving() {
    let mut conn = db();
    let reconcile = DefinitionKind::ReconcileSet;
    let error = save_draft(&mut conn, "LOCAL_USER", reconcile, "x", &json!({}), None).unwrap_err();
    assert_eq!(error.details()[0].code, "DEFINITION_SHAPE_INVALID");
    let set = json!({
        "name": "HDCT ↔ BC",
        "keys": [{ "left": "invoice", "right": "document_code", "trim": true, "ignore_case": true }],
        "left_aggregation": "SUM_BY_KEY",
        "right_aggregation": "SUM_BY_KEY",
        "comparisons": []
    });
    assert_eq!(
        save_draft(&mut conn, "LOCAL_USER", reconcile, "hdct_bc", &set, None).unwrap(),
        1
    );

    let criteria = DefinitionKind::CriteriaSet;
    let error = save_draft(&mut conn, "LOCAL_USER", criteria, "x", &json!({}), None).unwrap_err();
    assert_eq!(error.details()[0].code, "DEFINITION_SHAPE_INVALID");
    let set = json!({
        "name": "Giảm giá SALE",
        "grain": { "kind": "ROW" },
        "criteria": [{ "id": "c1", "column": "product", "test": { "op": "HAS_VALUE" } }],
        "combination": { "kind": "CLASSIFY" },
        "message": "Chênh lệch cần kiểm tra"
    });
    assert_eq!(
        save_draft(&mut conn, "LOCAL_USER", criteria, "sale", &set, None).unwrap(),
        1
    );
}

#[test]
fn lifecycle_allows_only_listed_transitions() {
    let mut conn = db();
    save_draft(&mut conn, "LOCAL_USER", KIND, "hdct", &schema("A"), None).unwrap();
    for to in [
        DefinitionStatus::Approved,
        DefinitionStatus::Active,
        DefinitionStatus::Deprecated,
        DefinitionStatus::Draft,
    ] {
        let error = transition(&mut conn, "LOCAL_USER", KIND, "hdct", 1, to, None).unwrap_err();
        assert_eq!(
            error.code(),
            "DEFINITION_TRANSITION_INVALID",
            "DRAFT → {to:?}"
        );
    }
    assert_eq!(status(&conn, "hdct", 1), DefinitionStatus::Draft);

    transition(
        &mut conn,
        "LOCAL_USER",
        KIND,
        "hdct",
        1,
        DefinitionStatus::Rejected,
        Some("Sai cột"),
    )
    .unwrap();
    let error = transition(
        &mut conn,
        "LOCAL_USER",
        KIND,
        "hdct",
        1,
        DefinitionStatus::Validated,
        None,
    )
    .unwrap_err();
    assert_eq!(error.code(), "DEFINITION_TRANSITION_INVALID");
    transition(
        &mut conn,
        "LOCAL_USER",
        KIND,
        "hdct",
        1,
        DefinitionStatus::Archived,
        None,
    )
    .unwrap();
    assert_eq!(DefinitionStatus::Archived.next(), &[]);

    let error = transition(
        &mut conn,
        "LOCAL_USER",
        KIND,
        "hdct",
        9,
        DefinitionStatus::Validated,
        None,
    )
    .unwrap_err();
    assert_eq!(error.code(), "DEFINITION_NOT_FOUND");
}

#[test]
fn activating_retires_the_previous_active_version_and_rollback_works() {
    let mut conn = db();
    save_draft(&mut conn, "LOCAL_USER", KIND, "hdct", &schema("A"), None).unwrap();
    save_draft(&mut conn, "LOCAL_USER", KIND, "hdct", &schema("B"), None).unwrap();
    activate(&mut conn, "hdct", 1);
    assert_eq!(status(&conn, "hdct", 1), DefinitionStatus::Active);

    activate(&mut conn, "hdct", 2);
    assert_eq!(status(&conn, "hdct", 1), DefinitionStatus::Deprecated);
    assert_eq!(status(&conn, "hdct", 2), DefinitionStatus::Active);

    // Rollback to the earlier approved version.
    transition(
        &mut conn,
        "LOCAL_USER",
        KIND,
        "hdct",
        1,
        DefinitionStatus::Active,
        Some("Quay lại"),
    )
    .unwrap();
    assert_eq!(status(&conn, "hdct", 1), DefinitionStatus::Active);
    assert_eq!(status(&conn, "hdct", 2), DefinitionStatus::Deprecated);

    let events = history(&conn, KIND, "hdct").unwrap();
    let last = events.last().unwrap();
    assert_eq!((last.version, last.status), (1, DefinitionStatus::Active));
    assert_eq!(last.reason.as_deref(), Some("Quay lại"));
    assert!(events.iter().all(|e| e.actor == LOCAL_USER));
}

#[test]
fn production_runs_only_the_active_version_trial_may_run_drafts() {
    let mut conn = db();
    save_draft(&mut conn, "LOCAL_USER", KIND, "hdct", &schema("A"), None).unwrap();

    let error = resolve_for_run(&conn, KIND, "hdct", None, RunMode::Production).unwrap_err();
    assert_eq!(error.code(), "DEFINITION_NOT_RUNNABLE");
    let trial = resolve_for_run(&conn, KIND, "hdct", None, RunMode::Trial).unwrap();
    assert_eq!((trial.version, trial.status), (1, DefinitionStatus::Draft));

    activate(&mut conn, "hdct", 1);
    save_draft(&mut conn, "LOCAL_USER", KIND, "hdct", &schema("B"), None).unwrap();
    let production = resolve_for_run(&conn, KIND, "hdct", None, RunMode::Production).unwrap();
    assert_eq!(production.version, 1);
    let trial = resolve_for_run(&conn, KIND, "hdct", None, RunMode::Trial).unwrap();
    assert_eq!(trial.version, 2, "trial takes the newest version");

    let error = resolve_for_run(&conn, KIND, "hdct", Some(2), RunMode::Production).unwrap_err();
    assert_eq!(
        error.code(),
        "DEFINITION_NOT_RUNNABLE",
        "a pinned draft never runs in production"
    );

    transition(
        &mut conn,
        "LOCAL_USER",
        KIND,
        "hdct",
        2,
        DefinitionStatus::Rejected,
        None,
    )
    .unwrap();
    let error = resolve_for_run(&conn, KIND, "hdct", Some(2), RunMode::Trial).unwrap_err();
    assert_eq!(error.code(), "DEFINITION_NOT_RUNNABLE");

    let error = resolve_for_run(&conn, KIND, "other", None, RunMode::Trial).unwrap_err();
    assert_eq!(error.code(), "DEFINITION_NOT_FOUND");
}

#[test]
fn definitions_and_events_are_append_only() {
    let mut conn = db();
    save_draft(&mut conn, "LOCAL_USER", KIND, "hdct", &schema("A"), None).unwrap();
    for sql in [
        "UPDATE config_definition SET author = 'x'",
        "DELETE FROM config_definition",
        "UPDATE config_status_event SET status = 'ACTIVE'",
        "DELETE FROM config_status_event",
    ] {
        assert!(conn.execute(sql, []).is_err(), "{sql}");
    }
    let bad_status = conn.execute(
        "INSERT INTO config_status_event (kind, def_key, version, status, actor, at)
         VALUES ('SOURCE_SCHEMA', 'hdct', 1, 'LIVE', 'x', 't')",
        [],
    );
    assert!(bad_status.is_err(), "status is constrained");
    let orphan = conn.execute(
        "INSERT INTO config_status_event (kind, def_key, version, status, actor, at)
         VALUES ('SOURCE_SCHEMA', 'none', 1, 'DRAFT', 'x', 't')",
        [],
    );
    assert!(orphan.is_err(), "events need a stored version");
}

#[test]
fn tampered_content_is_reported_corrupt() {
    let mut conn = db();
    save_draft(&mut conn, "LOCAL_USER", KIND, "hdct", &schema("A"), None).unwrap();
    // Bypass the append-only trigger only to simulate on-disk damage.
    conn.execute_batch(
        "DROP TRIGGER config_definition_no_update;
         UPDATE config_definition SET definition_json = '{\"name\":\"B\"}';",
    )
    .unwrap();
    let error = load(&conn, KIND, "hdct", 1).unwrap_err();
    assert_eq!(error.code(), "DEFINITION_CORRUPT");
}

#[test]
fn the_actor_comes_from_the_caller() {
    let mut conn = db();
    save_draft(&mut conn, "acct-7", KIND, "hdct", &schema("A"), None).unwrap();
    transition(
        &mut conn,
        "acct-8",
        KIND,
        "hdct",
        1,
        DefinitionStatus::Validated,
        None,
    )
    .unwrap();
    assert_eq!(load(&conn, KIND, "hdct", 1).unwrap().author, "acct-7");
    let actors: Vec<String> = history(&conn, KIND, "hdct")
        .unwrap()
        .into_iter()
        .map(|e| e.actor)
        .collect();
    assert_eq!(actors, ["acct-7", "acct-8"]);
}

/// CR-033: a library criterion is its own kind; saving it rewrites the copy
/// in each set whose criterion points to it, and leaves other sets alone.
#[test]
fn library_criterion_updates_the_sets_that_copy_it() {
    use audit_core::definition_store::save_library_criterion;
    let mut conn = db();
    let library = |value: &str| {
        json!({ "id": "sale", "label": "Tên có SALE", "column": "name",
                "test": { "op": "EQUALS", "value": value } })
    };
    let set = |lib: Option<&str>| {
        let mut criterion = json!({ "id": "c1", "label": "Tên có SALE", "column": "name",
                                    "test": { "op": "EQUALS", "value": "old" } });
        if let Some(lib) = lib {
            criterion["lib"] = json!(lib);
        }
        json!({
            "name": "Bộ",
            "criteria": [criterion],
            "combination": { "kind": "CONDITIONAL", "rules": [{
                "id": "r1", "name": "R",
                "then": [{ "criterion": "c1", "action": "REQUIRE", "message": "Cần kiểm tra" }],
                "severity": "WARNING"
            }]},
            "severity": { "INSUFFICIENT_DATA": "INFO" },
            "message": "Dữ liệu chưa đủ để kết luận"
        })
    };
    let sets = DefinitionKind::CriteriaSet;
    save_draft(
        &mut conn,
        LOCAL_USER,
        sets,
        "uses",
        &set(Some("sale")),
        None,
    )
    .unwrap();
    save_draft(&mut conn, LOCAL_USER, sets, "local", &set(None), None).unwrap();

    let done =
        save_library_criterion(&mut conn, LOCAL_USER, "sale", &library("new"), None).unwrap();
    assert_eq!(done.updated, vec!["uses".to_string()]);
    assert_eq!(done.refused, vec![]);
    let value = |key: &str| load(&conn, sets, key, 1).unwrap().definition["criteria"][0].clone();
    assert_eq!(value("uses")["test"]["value"], "new");
    assert_eq!(value("uses")["id"], "c1");
    assert_eq!(value("uses")["lib"], "sale");
    assert_eq!(value("local")["test"]["value"], "old");
    assert_eq!(
        load(&conn, DefinitionKind::Criterion, "sale", 1)
            .unwrap()
            .definition["label"],
        "Tên có SALE"
    );

    // A library criterion pointing to another one is refused.
    let mut bad = library("x");
    bad["lib"] = json!("other");
    assert!(save_library_criterion(&mut conn, LOCAL_USER, "bad", &bad, None).is_err());
}
