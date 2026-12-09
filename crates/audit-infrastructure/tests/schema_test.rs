use audit_infrastructure::{apply_migrations, open_at, open_in_memory};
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

fn column_type(conn: &Connection, table: &str, column: &str) -> String {
    columns(conn, table)
        .into_iter()
        .find(|(name, _)| name == column)
        .map_or_else(
            || panic!("missing column {table}.{column}"),
            |(_, sql_type)| sql_type,
        )
}

fn assert_columns(conn: &Connection, table: &str, expected: &[&str]) {
    let names = column_names(conn, table);
    for column in expected {
        assert!(
            names.iter().any(|name| name == column),
            "missing {table}.{column}; got {names:?}"
        );
    }
}

fn seed_batch(conn: &Connection) -> (String, String) {
    let batch_id = "batch-1".to_string();
    let file_id = "file-1".to_string();

    conn.execute(
        "INSERT INTO import_batch (id, status, created_at) VALUES (?1, 'PROCESSING', ?2)",
        params![batch_id, TS],
    )
    .expect("insert import batch");

    conn.execute(
        "INSERT INTO source_file (
            id, import_batch_id, file_name, file_type, file_hash,
            file_size, storage_status, imported_at
         ) VALUES (?1, ?2, 'invoice-detail.xlsx', 'INVOICE_DETAIL', ?3, 1024, 'NOT_STORED', ?4)",
        params![file_id, batch_id, "sha256:abc", TS],
    )
    .expect("insert source file");

    (batch_id, file_id)
}

fn seed_invoice(conn: &Connection) -> String {
    let (batch_id, file_id) = seed_batch(conn);
    let invoice_id = "invoice-1".to_string();

    conn.execute(
        "INSERT INTO invoice (
            id, import_batch_id, source_file_id, invoice_code, invoice_date,
            gross_amount, gross_amount_currency, created_at
         ) VALUES (?1, ?2, ?3, 'HD-0001', ?4, 100000, 'VND', ?5)",
        params![invoice_id, batch_id, file_id, TS, TS],
    )
    .expect("insert invoice");

    invoice_id
}

#[test]
fn creates_every_mvp_table() {
    let conn = migrated();
    let names = table_names(&conn);

    for expected in [
        "import_batch",
        "source_file",
        "daily_summary",
        "invoice",
        "invoice_line",
        "payment",
        "audit_run",
        "audit_finding",
        "currency",
    ] {
        assert!(
            names.iter().any(|name| name == expected),
            "missing table {expected}; got {names:?}"
        );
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
fn replaces_vnd_suffix_with_amount_and_currency_pairs() {
    let conn = migrated();

    let money_pairs = [
        ("invoice", "gross_amount"),
        ("invoice", "discount_amount"),
        ("invoice", "other_income_amount"),
        ("invoice", "payable_amount"),
        ("invoice", "paid_amount"),
        ("invoice", "debt_amount"),
        ("daily_summary", "gross_amount"),
        ("daily_summary", "discount_amount"),
        ("daily_summary", "net_revenue_amount"),
        ("daily_summary", "other_income_amount"),
        ("daily_summary", "vat_amount"),
        ("daily_summary", "rounding_amount"),
        ("daily_summary", "return_fee_amount"),
        ("daily_summary", "paid_amount"),
        ("daily_summary", "debt_amount"),
        ("invoice_line", "unit_price"),
        ("invoice_line", "unit_discount"),
        ("invoice_line", "net_unit_price"),
        ("invoice_line", "line_total"),
        ("payment", "amount"),
        ("audit_finding", "expected_amount"),
        ("audit_finding", "actual_amount"),
        ("audit_finding", "difference"),
    ];

    for (table, amount) in money_pairs {
        let names = column_names(&conn, table);
        assert!(
            names.iter().any(|name| name == amount),
            "missing {table}.{amount}"
        );
        assert!(
            names
                .iter()
                .any(|name| name == &format!("{amount}_currency")),
            "missing {table}.{amount}_currency"
        );
        assert!(
            !names.iter().any(|name| name.ends_with("_vnd")),
            "{table} still exposes a *_vnd column: {names:?}"
        );
    }
}

#[test]
fn stores_money_as_integer_minor_units() {
    let conn = migrated();

    assert_eq!(column_type(&conn, "invoice", "gross_amount"), "INTEGER");
    assert_eq!(column_type(&conn, "payment", "amount"), "INTEGER");
    assert_eq!(column_type(&conn, "audit_finding", "difference"), "INTEGER");
    assert_eq!(
        column_type(&conn, "invoice_line", "quantity"),
        "TEXT",
        "decimal quantities must stay lossless"
    );
    assert_eq!(
        column_type(&conn, "invoice_line", "discount_percent"),
        "TEXT",
        "source percentages must not be coerced to floating point"
    );
    assert_eq!(
        column_type(&conn, "daily_summary", "quantity"),
        "TEXT",
        "report quantities must stay lossless"
    );
}

#[test]
fn daily_summary_matches_the_end_of_day_report_shape() {
    let conn = migrated();
    assert_columns(
        &conn,
        "daily_summary",
        &[
            "report_date",
            "payment_date",
            "generated_at",
            "branch_name",
            "record_type",
            "payment_method",
            "document_count",
            "quantity",
            "gross_amount",
            "discount_amount",
            "net_revenue_amount",
            "other_income_amount",
            "vat_amount",
            "rounding_amount",
            "return_fee_amount",
            "paid_amount",
            "debt_amount",
            "source_sheet",
            "source_row",
        ],
    );
}

#[test]
fn invoice_matches_the_invoice_detail_export_shape() {
    let conn = migrated();
    assert_columns(
        &conn,
        "invoice",
        &[
            "invoice_code",
            "invoice_date",
            "source_created_at",
            "source_updated_at",
            "return_code",
            "customer_code",
            "customer_name",
            "price_list",
            "seller_name",
            "creator_name",
            "note",
            "status",
            "gross_amount",
            "discount_amount",
            "other_income_amount",
            "payable_amount",
            "paid_amount",
            "debt_amount",
            "source_sheet",
            "source_row",
        ],
    );
    assert!(
        !column_names(&conn, "invoice")
            .iter()
            .any(|name| name == "customer_phone"),
        "phone numbers must not be stored by default"
    );
}

#[test]
fn invoice_line_matches_the_invoice_detail_export_shape() {
    let conn = migrated();
    assert_columns(
        &conn,
        "invoice_line",
        &[
            "product_barcode",
            "product_code",
            "product_name",
            "category_name",
            "brand_name",
            "unit_name",
            "line_note",
            "quantity",
            "unit_price",
            "discount_percent",
            "unit_discount",
            "net_unit_price",
            "line_total",
            "source_sheet",
            "source_row",
        ],
    );
    assert!(
        !column_names(&conn, "invoice_line")
            .iter()
            .any(|name| name == "discount"),
        "ambiguous 'discount' must become unit_discount"
    );
}

#[test]
fn requires_currency_whenever_a_money_amount_is_present() {
    let conn = migrated();
    let (batch_id, file_id) = seed_batch(&conn);

    let error = conn
        .execute(
            "INSERT INTO invoice (
                id, import_batch_id, source_file_id, invoice_code, invoice_date,
                gross_amount, created_at
             ) VALUES ('invoice-bad', ?1, ?2, 'HD-BAD', ?3, 50000, ?3)",
            params![batch_id, file_id, TS],
        )
        .expect_err("amount without currency must be rejected");

    assert!(
        error.to_string().to_lowercase().contains("check"),
        "expected CHECK constraint failure, got: {error}"
    );
}

#[test]
fn rejects_unknown_daily_summary_record_type_or_payment_method() {
    let conn = migrated();
    let (batch_id, file_id) = seed_batch(&conn);

    let record_type_error = conn
        .execute(
            "INSERT INTO daily_summary (
                id, import_batch_id, source_file_id, report_date,
                record_type, payment_method, created_at
             ) VALUES ('ds-bad-1', ?1, ?2, '2026-12-03', 'UNKNOWN', 'ALL', ?3)",
            params![batch_id, file_id, TS],
        )
        .expect_err("unknown record_type must be rejected");
    assert!(
        record_type_error
            .to_string()
            .to_lowercase()
            .contains("check")
    );

    let payment_error = conn
        .execute(
            "INSERT INTO daily_summary (
                id, import_batch_id, source_file_id, report_date,
                record_type, payment_method, created_at
             ) VALUES ('ds-bad-2', ?1, ?2, '2026-12-03', 'INVOICE', 'BITCOIN', ?3)",
            params![batch_id, file_id, TS],
        )
        .expect_err("unknown payment_method must be rejected");
    assert!(payment_error.to_string().to_lowercase().contains("check"));
}

#[test]
fn preserves_decimal_quantity_as_text() {
    let conn = migrated();
    let invoice_id = seed_invoice(&conn);

    conn.execute(
        "INSERT INTO invoice_line (
            id, invoice_id, product_name, quantity
         ) VALUES ('line-1', ?1, 'Cà phê', '1.250')",
        params![invoice_id],
    )
    .expect("insert invoice line");

    let quantity: String = conn
        .query_row(
            "SELECT quantity FROM invoice_line WHERE id = 'line-1'",
            [],
            |row| row.get(0),
        )
        .expect("read quantity");

    assert_eq!(quantity, "1.250");
}

#[test]
fn enforces_foreign_keys() {
    let conn = migrated();

    let error = conn
        .execute(
            "INSERT INTO invoice (
                id, import_batch_id, source_file_id, invoice_code, invoice_date, created_at
             ) VALUES ('invoice-orphan', 'missing-batch', 'missing-file', 'HD-ORPHAN', ?1, ?1)",
            params![TS],
        )
        .expect_err("orphan invoice must be rejected");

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
fn audit_run_records_the_business_day_both_batches_and_rule_version() {
    let conn = migrated();
    let names = column_names(&conn, "audit_run");
    for column in ["business_date", "daily_batch_id", "rule_policy_version"] {
        assert!(
            names.contains(&column.to_string()),
            "missing audit_run.{column}: {names:?}"
        );
    }
    let version: i64 = conn
        .query_row("SELECT MAX(version) FROM schema_migrations", [], |row| {
            row.get(0)
        })
        .unwrap();
    assert!(version >= 2);
}

fn seed_finding(conn: &Connection) -> String {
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
    let finding = seed_finding(&conn);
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
fn sale_keywords_are_versioned_append_only_and_seeded() {
    let conn = migrated();
    let (version, keywords): (i64, String) = conn
        .query_row(
            "SELECT version, keywords_json FROM sale_keyword_set ORDER BY version DESC LIMIT 1",
            [],
            |row| Ok((row.get(0)?, row.get(1)?)),
        )
        .unwrap();
    assert_eq!((version, keywords.as_str()), (1, r#"["SALE"]"#));

    assert!(
        conn.execute("UPDATE sale_keyword_set SET keywords_json = '[]'", [])
            .is_err()
    );
    assert!(conn.execute("DELETE FROM sale_keyword_set", []).is_err());
    assert!(
        conn.execute(
            "INSERT INTO sale_keyword_set (version, keywords_json, created_at) VALUES (2, '\"SALE\"', ?1)",
            [TS],
        )
        .is_err(),
        "keywords must be a JSON array"
    );
    assert!(column_names(&conn, "audit_run").contains(&"keyword_set_version".to_string()));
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

    assert!(column_names(&conn, "source_file").contains(&"profile_version".to_string()));
    assert!(column_names(&conn, "audit_run").contains(&"reconcile_profile_version".to_string()));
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
         INSERT INTO workflow_run (id, workflow_id, version, business_date, trigger, status,
                                   started_at, completed_at, audit_run_id)
         VALUES ('r1', 'w1', 1, '2026-12-03', 'manual', 'PARTIAL', 'a', 'b', NULL);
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
        let update = conn.execute(&format!("UPDATE {table} SET rowid = rowid"), []);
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
        "INSERT INTO workflow_run (id, workflow_id, version, business_date, trigger, status,
                                   started_at, completed_at)
         VALUES ('r2', 'w1', 1, '2026-12-03', 'manual', 'DONE', 'a', 'b')",
        [],
    );
    assert!(bad_status.is_err(), "status is checked");
    let unknown_run = conn.execute(
        "INSERT INTO workflow_run (id, workflow_id, version, business_date, trigger, status,
                                   started_at, completed_at, audit_run_id)
         VALUES ('r3', 'w1', 1, '2026-12-03', 'manual', 'COMPLETED', 'a', 'b', 'no-such-run')",
        [],
    );
    assert!(unknown_run.is_err(), "audit_run_id must exist");
    let unknown_version = conn.execute(
        "INSERT INTO workflow_run (id, workflow_id, version, business_date, trigger, status,
                                   started_at, completed_at)
         VALUES ('r4', 'w1', 9, '2026-12-03', 'manual', 'COMPLETED', 'a', 'b')",
        [],
    );
    assert!(unknown_version.is_err(), "the workflow version must exist");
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
fn migration_0010_keeps_old_runs_and_lets_a_run_have_no_invoice_batch() {
    let mut conn = open_in_memory().unwrap();
    conn.execute_batch(
        "CREATE TABLE schema_migrations (version INTEGER PRIMARY KEY, name TEXT NOT NULL,
                                         applied_at TEXT NOT NULL) STRICT;",
    )
    .unwrap();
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
    let finding = seed_finding(&conn);
    conn.execute(
        "INSERT INTO audit_finding_event (id, audit_finding_id, from_status, to_status, note, created_at)
         VALUES ('e1', ?1, 'OPEN', 'REVIEWED', NULL, ?2)",
        params![finding, TS],
    )
    .unwrap();

    apply_migrations(&mut conn).unwrap();

    let kept: (String, String, i64) = conn
        .query_row(
            "SELECT run.import_batch_id, f.id,
                    (SELECT COUNT(*) FROM audit_finding_event WHERE audit_finding_id = f.id)
             FROM audit_run run JOIN audit_finding f ON f.audit_run_id = run.id",
            [],
            |row| Ok((row.get(0)?, row.get(1)?, row.get(2)?)),
        )
        .unwrap();
    assert_eq!(kept, ("b1".to_string(), finding, 1));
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
