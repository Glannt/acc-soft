-- 0010 — results of user-defined steps (CR-002, ADR-012 §5, WF-078).
--
-- 1. A run made only of "Tệp Excel" steps reads no imported invoice-detail
--    batch, so `audit_run.import_batch_id` becomes optional. SQLite cannot
--    drop NOT NULL in place: the table is rebuilt with the same columns,
--    rows and indexes (the migration runner turns foreign keys off around
--    every migration and checks them before commit). Old runs are copied
--    unchanged.
-- 2. One row per record per check / reconcile step (`record_outcome`) and
--    one per record × criterion (`criterion_result`), as ADR-012 §5. Both
--    are append-only; `record_ref` locates the record (file SHA-256, sheet,
--    rows, or the reconciliation key).

CREATE TABLE audit_run_new (
    id                        TEXT PRIMARY KEY,
    import_batch_id           TEXT REFERENCES import_batch (id) ON DELETE CASCADE,
    status                    TEXT NOT NULL
                                   CHECK (status IN ('RUNNING', 'COMPLETED', 'FAILED')),
    started_at                TEXT NOT NULL,
    completed_at              TEXT,
    error_message             TEXT,
    business_date             TEXT,
    daily_batch_id            TEXT REFERENCES import_batch (id),
    rule_policy_version       TEXT,
    keyword_set_version       INTEGER REFERENCES sale_keyword_set (version),
    reconcile_profile_version INTEGER
) STRICT;

INSERT INTO audit_run_new (
    id, import_batch_id, status, started_at, completed_at, error_message,
    business_date, daily_batch_id, rule_policy_version, keyword_set_version,
    reconcile_profile_version
)
SELECT id, import_batch_id, status, started_at, completed_at, error_message,
       business_date, daily_batch_id, rule_policy_version, keyword_set_version,
       reconcile_profile_version
FROM audit_run;

DROP TABLE audit_run;
ALTER TABLE audit_run_new RENAME TO audit_run;

CREATE INDEX idx_audit_run_batch         ON audit_run (import_batch_id);
CREATE INDEX idx_audit_run_started       ON audit_run (started_at);
CREATE INDEX idx_audit_run_business_date ON audit_run (business_date);

CREATE TABLE record_outcome (
    audit_run_id TEXT NOT NULL REFERENCES audit_run (id),
    node_id      TEXT NOT NULL,
    def_kind     TEXT NOT NULL CHECK (def_kind IN ('RECONCILE_SET', 'CRITERIA_SET')),
    def_key      TEXT NOT NULL,
    def_version  INTEGER NOT NULL,
    record_ref   TEXT NOT NULL CHECK (json_valid(record_ref)),
    outcome      TEXT NOT NULL
                      CHECK (outcome IN ('FULL_MATCH', 'PARTIAL_MATCH', 'NO_MATCH',
                                         'INSUFFICIENT_DATA')),
    severity     TEXT CHECK (severity IS NULL OR severity IN ('INFO', 'WARNING', 'ERROR')),
    finding_id   TEXT REFERENCES audit_finding (id)
) STRICT;

CREATE INDEX idx_record_outcome_run ON record_outcome (audit_run_id, node_id);

CREATE TABLE criterion_result (
    audit_run_id TEXT NOT NULL REFERENCES audit_run (id),
    node_id      TEXT NOT NULL,
    def_key      TEXT NOT NULL,
    def_version  INTEGER NOT NULL,
    record_ref   TEXT NOT NULL CHECK (json_valid(record_ref)),
    criterion_id TEXT NOT NULL,
    outcome      TEXT NOT NULL CHECK (outcome IN ('TRUE', 'FALSE', 'UNKNOWN'))
) STRICT;

CREATE INDEX idx_criterion_result_run ON criterion_result (audit_run_id, node_id);

CREATE TRIGGER record_outcome_no_update BEFORE UPDATE ON record_outcome
BEGIN SELECT RAISE(ABORT, 'record_outcome is append-only'); END;
CREATE TRIGGER record_outcome_no_delete BEFORE DELETE ON record_outcome
BEGIN SELECT RAISE(ABORT, 'record_outcome is append-only'); END;
CREATE TRIGGER criterion_result_no_update BEFORE UPDATE ON criterion_result
BEGIN SELECT RAISE(ABORT, 'criterion_result is append-only'); END;
CREATE TRIGGER criterion_result_no_delete BEFORE DELETE ON criterion_result
BEGIN SELECT RAISE(ABORT, 'criterion_result is append-only'); END;
