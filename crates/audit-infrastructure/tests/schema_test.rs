use audit_infrastructure::{
    MIGRATIONS, apply_migrations, open_at, open_in_memory, schema_drift, upgrade,
};
use rusqlite::{Connection, params};

const TS: &str = "2026-12-04T00:00:00Z";

fn migrated() -> Connection {
    let mut conn = open_in_memory().expect("open in-memory database");
    apply_migrations(&mut conn).expect("apply migrations");
    conn
}

fn table_names(conn: &Connection) -> Vec<String> {
    let mut stmt = conn
        .prepare(
            "SELECT name FROM sqlite_master \
             WHERE type = 'table' AND name NOT LIKE 'sqlite_%' \
             ORDER BY name",
        )
        .expect("prepare table query");
    let rows = stmt
        .query_map([], |row| row.get::<_, String>(0))
        .expect("query tables");
    rows.map(|row| row.expect("read table name")).collect()
}

fn columns(conn: &Connection, table: &str) -> Vec<(String, String)> {
    let sql = format!("SELECT name, type FROM pragma_table_info('{table}') ORDER BY cid");
    let mut stmt = conn.prepare(&sql).expect("prepare column query");
    let rows = stmt
        .query_map([], |row| Ok((row.get(0)?, row.get(1)?)))
        .expect("query columns");
    rows.map(|row| row.expect("read column")).collect()
}

fn column_names(conn: &Connection, table: &str) -> Vec<String> {
    columns(conn, table)
        .into_iter()
        .map(|(name, _)| name)
        .collect()
}

/// The seven tables of the import ledger and built-in audit (CR-011).
const LEGACY_TABLES: [&str; 7] = [
    "import_batch",
    "source_file",
    "daily_summary",
    "invoice",
    "invoice_line",
    "payment",
    "sale_keyword_set",
];

#[test]
fn creates_every_table_and_none_of_the_legacy_ones() {
    let conn = migrated();
    let names = table_names(&conn);

    for expected in ["audit_run", "audit_finding", "currency", "mapping_profile"] {
        assert!(
            names.iter().any(|name| name == expected),
            "missing table {expected}; got {names:?}"
        );
    }
    for legacy in LEGACY_TABLES {
        assert!(!names.iter().any(|name| name == legacy), "{legacy} dropped");
    }
}

#[test]
fn seeds_vnd_as_the_base_currency() {
    let conn = migrated();
    let (code, name, minor_unit): (String, String, i64) = conn
        .query_row(
            "SELECT code, name, minor_unit FROM currency WHERE code = 'VND'",
            [],
            |row| Ok((row.get(0)?, row.get(1)?, row.get(2)?)),
        )
        .expect("VND must be seeded");

    assert_eq!(code, "VND");
    assert_eq!(minor_unit, 0, "VND has no minor unit in ISO 4217");
    assert!(
        name.to_lowercase().contains("vietnam") || name.to_lowercase().contains("dong"),
        "unexpected currency name: {name}"
    );
}

#[test]
fn enforces_foreign_keys() {
    let conn = migrated();

    let error = conn
        .execute(
            "INSERT INTO audit_finding (id, audit_run_id, rule_code, severity, status, title, message, created_at)
             VALUES ('f-orphan', 'missing-run', 'X', 'ERROR', 'OPEN', 't', 'm', ?1)",
            params![TS],
        )
        .expect_err("orphan finding must be rejected");

    assert!(
        error.to_string().to_lowercase().contains("foreign key"),
        "expected foreign key failure, got: {error}"
    );
}

#[test]
fn applying_migrations_twice_is_safe() {
    let mut conn = migrated();
    apply_migrations(&mut conn).expect("second migration run must be a no-op");

    let currency_rows: i64 = conn
        .query_row(
            "SELECT COUNT(*) FROM currency WHERE code = 'VND'",
            [],
            |row| row.get(0),
        )
        .expect("count currency rows");

    assert_eq!(currency_rows, 1);
}

#[test]
fn opens_a_file_database_with_safety_pragmas_and_keeps_migrations() {
    let dir = tempfile::tempdir().expect("create temp dir");
    let path = dir.path().join("audit.sqlite");

    let mut conn = open_at(&path).expect("open file database");
    apply_migrations(&mut conn).expect("apply migrations");

    let foreign_keys: i64 = conn
        .query_row("PRAGMA foreign_keys", [], |row| row.get(0))
        .expect("read foreign_keys pragma");
    assert_eq!(foreign_keys, 1);
    // WF-146: 2 = MEMORY.
    let temp_store: i64 = conn
        .query_row("PRAGMA temp_store", [], |row| row.get(0))
        .expect("read temp_store pragma");
    assert_eq!(temp_store, 2);

    drop(conn);

    let mut conn = open_at(&path).expect("reopen file database");
    apply_migrations(&mut conn).expect("second migration run must be a no-op");

    let version: i64 = conn
        .query_row("SELECT MAX(version) FROM schema_migrations", [], |row| {
            row.get(0)
        })
        .expect("read applied schema version");
    assert_eq!(
        version,
        audit_infrastructure::MIGRATIONS.last().unwrap().version
    );
}

#[test]
fn records_migration_time_in_vietnam_time_not_utc() {
    let conn = migrated();
    let (applied_at, offset_minutes): (String, f64) = conn
        .query_row(
            // Difference between the stored wall-clock time and UTC now, in minutes.
            "SELECT applied_at,
                    (julianday(substr(applied_at, 1, 23)) - julianday('now')) * 24 * 60
             FROM schema_migrations WHERE version = 1",
            [],
            |row| Ok((row.get(0)?, row.get(1)?)),
        )
        .expect("read applied_at");

    assert!(
        applied_at.ends_with("+07:00"),
        "unexpected format: {applied_at}"
    );
    assert_eq!(
        applied_at.len(),
        "2026-12-04T16:40:12.345+07:00".len(),
        "{applied_at}"
    );
    assert!(
        (offset_minutes - 420.0).abs() < 2.0,
        "wall clock must be UTC+7, got offset {offset_minutes} min ({applied_at})"
    );
}

#[test]
fn migration_errors_have_a_stable_code() {
    let error = audit_infrastructure::MigrationError::Sqlite(rusqlite::Error::InvalidQuery);
    assert_eq!(error.code(), "DATABASE_MIGRATION_FAILED");
}

#[test]
fn audit_run_records_the_business_day_and_rule_version_only() {
    let conn = migrated();
    assert_eq!(
        column_names(&conn, "audit_run"),
        [
            "id",
            "status",
            "started_at",
            "completed_at",
            "error_message",
            "business_date",
            "rule_policy_version"
        ]
    );
}

/// A run and finding as the built-in audit stored them before 0010 / 0013.
fn seed_legacy_finding(conn: &Connection) -> String {
    conn.execute_batch(&format!(
        "INSERT INTO import_batch (id, status, created_at) VALUES ('b1', 'COMPLETED', '{TS}');
         INSERT INTO audit_run (id, import_batch_id, status, started_at) VALUES ('r1', 'b1', 'COMPLETED', '{TS}');
         INSERT INTO audit_finding (id, audit_run_id, rule_code, severity, status, title, message, created_at)
         VALUES ('f1', 'r1', 'DG06', 'ERROR', 'OPEN', 't', 'm', '{TS}');"
    ))
    .unwrap();
    "f1".to_string()
}

#[test]
fn review_history_is_append_only() {
    let conn = migrated();
    conn.execute_batch(&format!(
        "INSERT INTO audit_run (id, status, started_at) VALUES ('r1', 'COMPLETED', '{TS}');
         INSERT INTO audit_finding (id, audit_run_id, rule_code, severity, status, title, message, created_at)
         VALUES ('f1', 'r1', 'DG06', 'ERROR', 'OPEN', 't', 'm', '{TS}');"
    ))
    .unwrap();
    let finding = "f1";
    conn.execute(
        "INSERT INTO audit_finding_event (id, audit_finding_id, from_status, to_status, note, created_at)
         VALUES ('e1', ?1, 'OPEN', 'RESOLVED', 'Đã sửa trên KiotViet', ?2)",
        params![finding, TS],
    )
    .unwrap();

    assert!(
        conn.execute("UPDATE audit_finding_event SET note = 'khác'", [])
            .is_err()
    );
    assert!(conn.execute("DELETE FROM audit_finding_event", []).is_err());
    assert!(
        conn.execute(
            "INSERT INTO audit_finding_event (id, audit_finding_id, from_status, to_status, created_at)
             VALUES ('e2', ?1, 'OPEN', 'DONE', ?2)",
            params![finding, TS],
        )
        .is_err(),
        "unknown status must be rejected"
    );
}

#[test]
fn mapping_profiles_are_versioned_append_only_and_seeded() {
    let conn = migrated();
    let kinds: Vec<(String, i64)> = conn
        .prepare("SELECT kind, version FROM mapping_profile WHERE version = 1 ORDER BY kind")
        .unwrap()
        .query_map([], |row| Ok((row.get(0)?, row.get(1)?)))
        .unwrap()
        .collect::<Result<_, _>>()
        .unwrap();
    assert_eq!(
        kinds,
        [
            ("DAILY_SUMMARY".to_string(), 1),
            ("INVOICE_DETAIL".to_string(), 1),
            ("RECONCILE".to_string(), 1),
            ("RETURN_DETAIL".to_string(), 1),
            ("SOURCE_CODES".to_string(), 1),
        ]
    );

    let update = conn.execute("UPDATE mapping_profile SET note = 'x'", []);
    assert!(update.unwrap_err().to_string().contains("append-only"));
    let delete = conn.execute("DELETE FROM mapping_profile", []);
    assert!(delete.unwrap_err().to_string().contains("append-only"));

    let bad_kind = conn.execute(
        "INSERT INTO mapping_profile VALUES ('RETURNS', 1, '{}', NULL, 'x')",
        [],
    );
    assert!(bad_kind.is_err(), "unknown kind refused");
    let not_object = conn.execute(
        "INSERT INTO mapping_profile VALUES ('RECONCILE', 2, '[]', NULL, 'x')",
        [],
    );
    assert!(not_object.is_err(), "definition must be a JSON object");
}

#[test]
fn migration_0005_appends_customer_staff_and_time_to_the_users_daily_profile() {
    let conn = Connection::open_in_memory().unwrap();
    let up_to = |last: i64| {
        for migration in audit_infrastructure::MIGRATIONS
            .iter()
            .filter(|m| m.version <= last)
        {
            conn.execute_batch(migration.sql).unwrap();
        }
    };
    up_to(4);
    // A user mapping saved before 0005: gross moved to column N.
    conn.execute(
        "INSERT INTO mapping_profile VALUES ('DAILY_SUMMARY', 2,
         '{\"header_label\":\"Mã chứng từ\",\"code_column\":\"B\",\"columns\":[{\"field\":\"gross\",\"column\":\"N\"}]}',
         'tùy chỉnh', 'x')",
        [],
    )
    .unwrap();
    conn.execute_batch(audit_infrastructure::MIGRATIONS[4].sql)
        .unwrap();

    let (version, fields): (i64, String) = conn
        .query_row(
            "SELECT version, (SELECT group_concat(json_extract(value, '$.field') || '@' ||
                                 json_extract(value, '$.column'), ',')
                              FROM json_each(definition_json, '$.columns'))
             FROM mapping_profile WHERE kind = 'DAILY_SUMMARY' ORDER BY version DESC LIMIT 1",
            [],
            |row| Ok((row.get(0)?, row.get(1)?)),
        )
        .unwrap();
    assert_eq!(version, 3);
    assert_eq!(fields, "gross@N,customer@C,staff@D,document_time@H");

    for column in ["customer_name", "staff_name", "document_time"] {
        assert!(column_names(&conn, "daily_summary").contains(&column.to_string()));
    }
}

#[test]
fn workflow_runs_are_logged_append_only_and_linked_to_the_audit_run() {
    let conn = migrated();
    for table in [
        "workflow",
        "workflow_version",
        "workflow_run",
        "workflow_node_run",
    ] {
        assert!(table_names(&conn).contains(&table.to_string()), "{table}");
    }
    conn.execute_batch(
        "INSERT INTO workflow VALUES ('w1', 'daily-audit-ledger', 'Đối soát', 'now');
         INSERT INTO workflow_version (workflow_id, version, status, schema_version,
                                       definition_json, sha256, note, created_at)
         VALUES ('w1', 1, 'ACTIVE', 1, '{}', 'abc', NULL, 'now');
         INSERT INTO workflow_run (id, workflow_key, version, business_date, trigger, status,
                                   started_at, completed_at, audit_run_id, snapshot_json)
         VALUES ('r1', 'k', 1, '2026-12-03', 'manual', 'PARTIAL', 'a', 'b', NULL, '{}');
         INSERT INTO workflow_node_run (run_id, seq, node_id, node_kind, status, skip_json,
                                        error_code, records_in, records_out, duration_ms,
                                        missing_inputs_json)
         VALUES ('r1', 0, 'start', 'trigger.manual', 'SUCCEEDED', NULL, NULL, 0, 0, 1, '[]');",
    )
    .unwrap();

    for table in [
        "workflow",
        "workflow_version",
        "workflow_run",
        "workflow_node_run",
    ] {
        // CR-023 §3.5: a version's content may be rewritten, its identity never.
        let update = conn.execute(
            &format!(
                "UPDATE {table} SET {}",
                if table == "workflow_version" {
                    "created_at = 'x'"
                } else {
                    "rowid = rowid"
                }
            ),
            [],
        );
        assert!(
            update.unwrap_err().to_string().contains("append-only"),
            "{table} update"
        );
        let delete = conn.execute(&format!("DELETE FROM {table}"), []);
        assert!(
            delete.unwrap_err().to_string().contains("append-only"),
            "{table} delete"
        );
    }

    let bad_status = conn.execute(
        "INSERT INTO workflow_run (id, workflow_key, version, business_date, trigger, status,
                                   started_at, completed_at, snapshot_json)
         VALUES ('r2', 'k', 1, '2026-12-03', 'manual', 'DONE', 'a', 'b', '{}')",
        [],
    );
    assert!(bad_status.is_err(), "status is checked");
    let unknown_run = conn.execute(
        "INSERT INTO workflow_run (id, workflow_key, version, business_date, trigger, status,
                                   started_at, completed_at, audit_run_id, snapshot_json)
         VALUES ('r3', 'k', 1, '2026-12-03', 'manual', 'COMPLETED', 'a', 'b', 'no-such-run', '{}')",
        [],
    );
    assert!(unknown_run.is_err(), "audit_run_id must exist");
    // CR-041: the history does not depend on the workflow.
    let references: i64 = conn
        .query_row(
            "SELECT COUNT(*) FROM pragma_foreign_key_list('workflow_run')
             WHERE \"table\" LIKE 'workflow%' AND \"table\" <> 'workflow_run'",
            [],
            |row| row.get(0),
        )
        .unwrap();
    assert_eq!(references, 0);
}

// CR-041: an upgrade keeps every run, copies its workflow, and copies a
// configuration only when it still has the SHA-256 the run recorded.
#[test]
fn the_history_upgrade_keeps_every_run_with_a_copy_of_what_it_ran() {
    let mut conn = open_in_memory().unwrap();
    for migration in audit_infrastructure::MIGRATIONS
        .iter()
        .filter(|m| m.version < 19)
    {
        conn.execute_batch(migration.sql).unwrap();
    }
    conn.execute_batch(
        r#"CREATE TABLE schema_migrations (version INTEGER PRIMARY KEY, name TEXT NOT NULL,
                                          applied_at TEXT NOT NULL) STRICT;
         WITH RECURSIVE n(v) AS (SELECT 1 UNION ALL SELECT v + 1 FROM n WHERE v < 18)
         INSERT INTO schema_migrations SELECT v, 'x', 'now' FROM n;
         INSERT INTO workflow VALUES ('w1', 'k', 'n', 'now');
         INSERT INTO workflow_version (workflow_id, version, status, schema_version,
                                       definition_json, sha256, note, created_at, origin)
         VALUES ('w1', 1, 'DRAFT', 1, '{"name":"Quy trình"}', 'wsha', NULL, 'now', 'USER');
         INSERT INTO config_definition (kind, def_key, version, definition_json, sha256, author,
                                        created_at)
         VALUES ('SOURCE_SCHEMA', 'same', 1, '{"name":"A"}', printf('%064d', 1), 'u', 'now'),
                ('SOURCE_SCHEMA', 'edited', 1, '{"name":"B2"}', printf('%064d', 3), 'u', 'now');
         INSERT INTO workflow_run (id, workflow_id, version, business_date, trigger, status,
                                   started_at, completed_at, inputs_json, rerun_of)
         VALUES ('r1', 'w1', 1, '2026-12-03', 'manual', 'COMPLETED', 'a', 'b',
                 '{"definitions":[{"kind":"SOURCE_SCHEMA","key":"same","version":1,"sha256":"' || printf('%064d', 1) || '"},
                                  {"kind":"SOURCE_SCHEMA","key":"edited","version":1,"sha256":"' || printf('%064d', 2) || '"}]}',
                 NULL),
                ('r2', 'w1', 1, '2026-12-03', 'rerun', 'COMPLETED', 'c', 'd', NULL, 'r1');
         INSERT INTO workflow_node_run (run_id, seq, node_id, node_kind, status, records_in,
                                        records_out, duration_ms, missing_inputs_json)
         VALUES ('r1', 0, 'start', 'trigger.manual', 'SUCCEEDED', 0, 0, 1, '[]');"#,
    )
    .unwrap();
    audit_infrastructure::apply_migrations(&mut conn).unwrap();

    let read = |sql: &str| -> String { conn.query_row(sql, [], |row| row.get(0)).unwrap() };
    assert_eq!(read("SELECT group_concat(id) FROM workflow_run"), "r1,r2");
    assert_eq!(
        read("SELECT workflow_key FROM workflow_run WHERE id = 'r1'"),
        "k"
    );
    assert_eq!(
        read("SELECT rerun_of FROM workflow_run WHERE id = 'r2'"),
        "r1"
    );
    assert_eq!(read("SELECT run_id FROM workflow_node_run"), "r1");
    assert_eq!(
        read(
            "SELECT replace(snapshot_json, printf('%064d', 1), 'sha-a') FROM workflow_run WHERE id = 'r1'"
        ),
        r#"{"definition":{"name":"Quy trình"},"sha256":"wsha","definitions":[{"kind":"SOURCE_SCHEMA","key":"same","version":1,"sha256":"sha-a","definition":{"name":"A"}}],"copied_at_upgrade":true}"#
    );
    assert_eq!(
        read("SELECT snapshot_json ->> '$.definitions' FROM workflow_run WHERE id = 'r2'"),
        "[]"
    );
}

#[test]
fn version_status_changes_are_append_only_events() {
    let conn = migrated();
    conn.execute_batch(
        "INSERT INTO workflow VALUES ('w1', 'k', 'n', 'now');
         INSERT INTO workflow_version (workflow_id, version, status, schema_version,
                                       definition_json, sha256, note, created_at, origin)
         VALUES ('w1', 1, 'DRAFT', 1, '{}', 'a', NULL, 'now', 'USER');
         INSERT INTO workflow_version_event (workflow_id, version, status, note, created_at)
         VALUES ('w1', 1, 'ACTIVE', NULL, 'now');",
    )
    .unwrap();
    for sql in [
        "UPDATE workflow_version_event SET status = 'RETIRED'",
        "DELETE FROM workflow_version_event",
    ] {
        assert!(
            conn.execute(sql, [])
                .unwrap_err()
                .to_string()
                .contains("append-only")
        );
    }
    let unknown = conn.execute(
        "INSERT INTO workflow_version_event (workflow_id, version, status, note, created_at)
         VALUES ('w1', 9, 'ACTIVE', NULL, 'now')",
        [],
    );
    assert!(unknown.is_err(), "event of an unknown version");
    let bad_origin = conn.execute(
        "INSERT INTO workflow_version (workflow_id, version, status, schema_version,
                                       definition_json, sha256, note, created_at, origin)
         VALUES ('w1', 2, 'DRAFT', 1, '{}', 'b', NULL, 'now', 'PLUGIN')",
        [],
    );
    assert!(bad_origin.is_err());
    for column in ["inputs_json", "rerun_of"] {
        assert!(column_names(&conn, "workflow_run").contains(&column.to_string()));
    }
}

#[test]
fn the_standard_returns_mapping_never_replaces_one_the_user_saved() {
    let conn = open_in_memory().unwrap();
    for migration in audit_infrastructure::MIGRATIONS
        .iter()
        .filter(|m| m.version < 8)
    {
        conn.execute_batch(migration.sql).unwrap();
    }
    conn.execute(
        "INSERT INTO mapping_profile (kind, version, definition_json, note, created_at)
         VALUES ('RETURN_DETAIL', 2, '{\"fields\":{\"return_code\":\"Mã phiếu\"}}', 'user',
                 '2026-12-05T08:00:00.000+07:00')",
        [],
    )
    .unwrap();
    let last = audit_infrastructure::MIGRATIONS
        .iter()
        .find(|m| m.version == 8)
        .unwrap();
    conn.execute_batch(last.sql).unwrap();
    let rows: Vec<(i64, Option<String>)> = conn
        .prepare("SELECT version, note FROM mapping_profile WHERE kind = 'RETURN_DETAIL' ORDER BY version")
        .unwrap()
        .query_map([], |row| Ok((row.get(0)?, row.get(1)?)))
        .unwrap()
        .collect::<Result<_, _>>()
        .unwrap();
    assert_eq!(rows.len(), 2);
    assert_eq!(rows[1], (2, Some("user".to_string())));
    let codes: i64 = conn
        .query_row(
            "SELECT COUNT(*) FROM mapping_profile WHERE kind = 'SOURCE_CODES'",
            [],
            |r| r.get(0),
        )
        .unwrap();
    assert_eq!(codes, 1);
    let blocked = conn.execute(
        "DELETE FROM mapping_profile WHERE kind = 'SOURCE_CODES'",
        [],
    );
    assert!(blocked.is_err(), "still append-only");
}

#[test]
fn migrations_0010_and_0013_keep_old_runs_and_drop_the_import_ledger() {
    let mut conn = open_in_memory().unwrap();
    let bookkeeping: String = migrated()
        .query_row(
            "SELECT sql FROM sqlite_master WHERE name = 'schema_migrations'",
            [],
            |row| row.get(0),
        )
        .unwrap();
    conn.execute_batch(&bookkeeping).unwrap();
    for migration in audit_infrastructure::MIGRATIONS
        .iter()
        .filter(|m| m.version <= 9)
    {
        conn.execute_batch(migration.sql).unwrap();
        conn.execute(
            "INSERT INTO schema_migrations VALUES (?1, ?2, ?3)",
            params![migration.version, migration.name, TS],
        )
        .unwrap();
    }
    let finding = seed_legacy_finding(&conn);
    conn.execute(
        "INSERT INTO audit_finding_event (id, audit_finding_id, from_status, to_status, note, created_at)
         VALUES ('e1', ?1, 'OPEN', 'REVIEWED', NULL, ?2)",
        params![finding, TS],
    )
    .unwrap();

    apply_migrations(&mut conn).unwrap();

    let kept: (String, String, String, i64) = conn
        .query_row(
            "SELECT run.id, run.started_at, f.id,
                    (SELECT COUNT(*) FROM audit_finding_event WHERE audit_finding_id = f.id)
             FROM audit_run run JOIN audit_finding f ON f.audit_run_id = run.id",
            [],
            |row| Ok((row.get(0)?, row.get(1)?, row.get(2)?, row.get(3)?)),
        )
        .unwrap();
    assert_eq!(kept, ("r1".to_string(), TS.to_string(), finding, 1));
    let names = table_names(&conn);
    for legacy in LEGACY_TABLES {
        assert!(!names.contains(&legacy.to_string()), "{legacy} dropped");
    }
    let foreign_keys: i64 = conn
        .query_row("PRAGMA foreign_keys", [], |row| row.get(0))
        .unwrap();
    assert_eq!(
        foreign_keys, 1,
        "foreign keys are enforced again after migrating"
    );

    conn.execute(
        "INSERT INTO audit_run (id, status, started_at, business_date) VALUES ('r2', 'COMPLETED', ?1, '2026-12-04')",
        [TS],
    )
    .expect("a run of Excel file steps has no invoice batch");
    assert!(
        conn.execute(
            "INSERT INTO audit_finding (id, audit_run_id, rule_code, severity, status, title, message, created_at)
             VALUES ('f9', 'nope', 'X', 'ERROR', 'OPEN', 't', 'm', ?1)",
            [TS],
        )
        .is_err(),
        "audit_finding still references audit_run"
    );

    conn.execute(
        "INSERT INTO record_outcome VALUES ('r2', 'check', 'CRITERIA_SET', 'sale', 1,
                                            '{\"rows\":[5]}', 'FULL_MATCH', 'ERROR', NULL)",
        [],
    )
    .unwrap();
    conn.execute(
        "INSERT INTO criterion_result VALUES ('r2', 'check', 'sale', 1, '{\"rows\":[5]}', 'c1', 'TRUE')",
        [],
    )
    .unwrap();
    for table in ["record_outcome", "criterion_result"] {
        assert!(conn.execute(&format!("DELETE FROM {table}"), []).is_err());
        assert!(
            conn.execute(&format!("UPDATE {table} SET node_id = 'x'"), [])
                .is_err()
        );
    }
}

#[test]
fn migration_0012_stores_reconcile_tables_append_only() {
    let conn = migrated();
    conn.execute(
        "INSERT INTO audit_run (id, status, started_at, business_date) VALUES ('r1', 'COMPLETED', ?1, '2026-12-04')",
        [TS],
    )
    .unwrap();
    let insert = |table: &str| {
        conn.execute(
            "INSERT INTO reconcile_result VALUES ('r1', 'doi_soat', 'hdct_bc', 1, 'abc',
                                                  '{\"file_name\":\"a.xlsx\"}', '{\"file_name\":\"b.xlsx\"}', ?1)",
            [table],
        )
    };
    assert!(insert("not json").is_err(), "table_json must be JSON");
    insert("{\"rows\":[]}").unwrap();
    assert!(
        insert("{\"rows\":[]}").is_err(),
        "one table per step per run"
    );
    assert!(conn.execute("DELETE FROM reconcile_result", []).is_err());
    assert!(
        conn.execute("UPDATE reconcile_result SET node_id = 'x'", [])
            .is_err()
    );
}

/// A database as an older build left it, with one of its rows.
fn older_database(path: &std::path::Path, version: i64) -> Connection {
    let conn = open_at(path).unwrap();
    let bookkeeping: String = migrated()
        .query_row(
            "SELECT sql FROM sqlite_master WHERE name = 'schema_migrations'",
            [],
            |row| row.get(0),
        )
        .unwrap();
    conn.execute_batch(&bookkeeping).unwrap();
    for migration in MIGRATIONS.iter().filter(|m| m.version <= version) {
        conn.pragma_update(None, "foreign_keys", "OFF").unwrap();
        conn.execute_batch(migration.sql).unwrap();
        conn.execute(
            "INSERT INTO schema_migrations VALUES (?1, ?2, 'then')",
            rusqlite::params![migration.version, migration.name],
        )
        .unwrap();
    }
    conn
}

fn files(dir: &std::path::Path) -> Vec<String> {
    let mut names: Vec<String> = std::fs::read_dir(dir)
        .into_iter()
        .flatten()
        .map(|entry| entry.unwrap().file_name().into_string().unwrap())
        .collect();
    names.sort();
    names
}

#[test]
fn an_upgrade_keeps_one_checked_copy_and_only_deletes_its_own_older_ones() {
    let dir = tempfile::tempdir().unwrap();
    let backups = dir.path().join("backup");
    std::fs::create_dir(&backups).unwrap();
    std::fs::write(backups.join("audit-truoc-nang-cap-v1-old.sqlite"), "old").unwrap();
    std::fs::write(backups.join("cua-toi.sqlite"), "mine").unwrap();
    let mut conn = older_database(&dir.path().join("audit.sqlite"), 18);

    let copy = upgrade(&mut conn, &backups).unwrap().expect("a copy");
    let version = |conn: &Connection| -> i64 {
        conn.query_row("SELECT MAX(version) FROM schema_migrations", [], |r| {
            r.get(0)
        })
        .unwrap()
    };
    assert_eq!(version(&open_at(&copy).unwrap()), 18);
    assert_eq!(version(&conn), MIGRATIONS.last().unwrap().version);
    assert_eq!(schema_drift(&conn).unwrap(), Vec::<String>::new());
    let kept: Vec<String> = files(&backups)
        .into_iter()
        .filter(|name| name.ends_with(".sqlite"))
        .collect();
    assert_eq!(
        kept,
        [
            copy.file_name().unwrap().to_str().unwrap().to_string(),
            "cua-toi.sqlite".to_string()
        ]
    );

    // Nothing pending: no new copy.
    assert!(upgrade(&mut conn, &backups).unwrap().is_none());
}

#[test]
fn the_upgrade_keeps_only_the_newest_version_of_each_workflow() {
    let dir = tempfile::tempdir().unwrap();
    let mut conn = older_database(&dir.path().join("audit.sqlite"), 19);
    conn.execute_batch(
        "INSERT INTO workflow (id, key, name, created_at)
         VALUES ('a', 'ka', 'Tên đầu', 't'), ('b', 'kb', 'Một bản', 't');
         INSERT INTO workflow_version (workflow_id, version, status, schema_version,
                                       definition_json, sha256, created_at)
         VALUES ('a', 1, 'DRAFT', 1, '{\"name\":\"Cũ\"}', 'x1', 't'),
                ('a', 2, 'DRAFT', 1, '{\"name\":\"Đang dùng\"}', 'x2', 't'),
                ('a', 3, 'DRAFT', 1, '{\"name\":\"Mới\"}', 'x3', 't'),
                ('b', 1, 'DRAFT', 1, '{\"name\":\"Một bản\"}', 'y1', 't');
         INSERT INTO workflow_version_event (workflow_id, version, status, created_at)
         VALUES ('a', 2, 'ACTIVE', 't'), ('a', 3, 'DRAFT', 't'), ('b', 1, 'ACTIVE', 't');
         INSERT INTO workflow_draft (workflow_id, base_version, definition_json, updated_at)
         VALUES ('a', 2, '{}', 't'), ('a', 3, '{}', 't'), ('b', 1, '{}', 't');
         INSERT INTO workflow_run (id, workflow_key, version, business_date, trigger, status,
                                   started_at, completed_at, snapshot_json)
         VALUES ('r', 'ka', 1, '2026-12-03', 'manual', 'COMPLETED', 't', 't', '{}');",
    )
    .unwrap();
    apply_migrations(&mut conn).unwrap();

    let rows = |sql: &str| -> Vec<String> {
        conn.prepare(sql)
            .unwrap()
            .query_map([], |row| row.get(0))
            .unwrap()
            .collect::<rusqlite::Result<_>>()
            .unwrap()
    };
    let kept = ["a3", "b1"];
    assert_eq!(
        rows("SELECT workflow_id || version FROM workflow_version ORDER BY 1"),
        kept
    );
    assert_eq!(
        rows("SELECT workflow_id || version FROM workflow_version_event ORDER BY 1"),
        kept
    );
    assert_eq!(
        rows("SELECT workflow_id || base_version FROM workflow_draft ORDER BY 1"),
        kept
    );
    // The history stays, and so does the name the workflow was shown by.
    assert_eq!(rows("SELECT id || version FROM workflow_run"), ["r1"]);
    assert_eq!(
        rows("SELECT workflow_id || new_name FROM workflow_event"),
        ["aĐang dùng"]
    );
    // Still protected afterwards.
    assert!(conn.execute("DELETE FROM workflow_version", []).is_err());
    assert!(
        conn.execute("DELETE FROM workflow_version_event", [])
            .is_err()
    );
}

#[test]
fn a_new_database_is_not_copied() {
    let dir = tempfile::tempdir().unwrap();
    let mut conn = open_at(&dir.path().join("audit.sqlite")).unwrap();
    assert!(
        upgrade(&mut conn, &dir.path().join("backup"))
            .unwrap()
            .is_none()
    );
    assert!(!dir.path().join("backup").exists());
}

#[test]
fn a_failed_copy_migrates_and_deletes_nothing() {
    let dir = tempfile::tempdir().unwrap();
    let mut conn = older_database(&dir.path().join("audit.sqlite"), 18);
    // A file where the directory should be.
    let backups = dir.path().join("backup");
    std::fs::write(&backups, "x").unwrap();
    let error = upgrade(&mut conn, &backups).unwrap_err();
    assert_eq!(error.code(), "DATABASE_BACKUP_FAILED");
    let version: i64 = conn
        .query_row("SELECT MAX(version) FROM schema_migrations", [], |r| {
            r.get(0)
        })
        .unwrap();
    assert_eq!(version, 18);
}

#[test]
fn a_failed_migration_leaves_the_database_as_it_was() {
    let dir = tempfile::tempdir().unwrap();
    let mut conn = older_database(&dir.path().join("audit.sqlite"), 16);
    // 0019 cannot create its table; 0017 and 0018 before it must go back too.
    conn.execute_batch("CREATE TABLE workflow_run_new (x INTEGER)")
        .unwrap();
    assert!(upgrade(&mut conn, &dir.path().join("backup")).is_err());
    let version: i64 = conn
        .query_row("SELECT MAX(version) FROM schema_migrations", [], |r| {
            r.get(0)
        })
        .unwrap();
    assert_eq!(version, 16);
}

#[test]
fn migration_0021_adds_the_classification_kind_and_keeps_every_definition() {
    let dir = tempfile::tempdir().unwrap();
    let mut conn = older_database(&dir.path().join("audit.sqlite"), 20);
    let add = |conn: &Connection, kind: &str| {
        conn.execute(
            "INSERT INTO config_definition
                 (kind, def_key, version, definition_json, sha256, author, change_reason, created_at)
             VALUES (?1, 'k', 1, '{\"name\":\"x\"}', ?2, 'me', 'why', ?3)",
            params![kind, "a".repeat(64), TS],
        )
    };
    let kinds = [
        "SOURCE_SCHEMA",
        "RECONCILE_SET",
        "CRITERIA_SET",
        "CRITERION",
    ];
    for kind in kinds {
        add(&conn, kind).unwrap();
    }
    assert!(add(&conn, "CLASSIFICATION").is_err(), "refused before 0021");
    let rows = |conn: &Connection| -> Vec<String> {
        conn.prepare(
            "SELECT kind || def_key || version || definition_json || sha256 || author
                    || change_reason || created_at
             FROM config_definition ORDER BY kind",
        )
        .unwrap()
        .query_map([], |row| row.get(0))
        .unwrap()
        .collect::<Result<_, _>>()
        .unwrap()
    };
    let before = rows(&conn);

    apply_migrations(&mut conn).unwrap();

    assert_eq!(rows(&conn), before);
    add(&conn, "CLASSIFICATION").unwrap();
    assert!(add(&conn, "OTHER").is_err());
    assert!(conn.execute("DELETE FROM config_definition", []).is_err());
    assert!(
        conn.execute("UPDATE config_definition SET author = 'you'", [])
            .is_err()
    );
}

#[test]
fn migration_0022_adds_the_replaced_event_and_keeps_every_event() {
    let dir = tempfile::tempdir().unwrap();
    let mut conn = older_database(&dir.path().join("audit.sqlite"), 21);
    conn.execute(
        "INSERT INTO workflow (id, key, name, created_at) VALUES ('w', 'k', 'x', ?1)",
        [TS],
    )
    .unwrap();
    let add = |conn: &Connection, kind: &str| {
        conn.execute(
            "INSERT INTO workflow_event
                 (workflow_id, kind, old_name, new_name, source_key, source_version, actor, at)
             VALUES ('w', ?1, 'cũ', 'mới', 't', 1, 'me', ?2)",
            params![kind, TS],
        )
    };
    for kind in ["CREATED", "CLONED_FROM", "RENAMED", "ARCHIVED", "RESTORED"] {
        add(&conn, kind).unwrap();
    }
    assert!(add(&conn, "REPLACED").is_err(), "refused before 0022");
    let rows = |conn: &Connection| -> Vec<String> {
        conn.prepare(
            "SELECT id || workflow_id || kind || old_name || new_name || source_key
                    || source_version || actor || at
             FROM workflow_event ORDER BY id",
        )
        .unwrap()
        .query_map([], |row| row.get(0))
        .unwrap()
        .collect::<Result<_, _>>()
        .unwrap()
    };
    let before = rows(&conn);

    apply_migrations(&mut conn).unwrap();

    assert_eq!(rows(&conn), before);
    add(&conn, "REPLACED").unwrap();
    assert!(add(&conn, "OTHER").is_err());
    assert!(conn.execute("DELETE FROM workflow_event", []).is_err());
    assert!(
        conn.execute("UPDATE workflow_event SET actor = 'you'", [])
            .is_err()
    );
}
