-- 0013 — drop the legacy import / built-in audit tables (CR-011, WF-115).
--
-- Since CR-005 the workflow reads Excel files directly ("Tệp Excel" step)
-- and nothing writes these tables any more. The owner chose (08/12/2026,
-- dev database, backed up first) to drop them with their data.
--
-- 1. `audit_run` is rebuilt without the four columns that pointed at them
--    (`import_batch_id` cascaded deletes from `import_batch`). Every run is
--    copied, so no run, finding or review event is lost (AGENTS.md §10).
--    The migration runner turns foreign keys off around every migration and
--    checks them before commit.
-- 2. The seven tables are dropped children first; their indexes and
--    triggers go with them.

CREATE TABLE audit_run_new (
    id                  TEXT PRIMARY KEY,
    status              TEXT NOT NULL
                             CHECK (status IN ('RUNNING', 'COMPLETED', 'FAILED')),
    started_at          TEXT NOT NULL,
    completed_at        TEXT,
    error_message       TEXT,
    business_date       TEXT,
    rule_policy_version TEXT
) STRICT;

INSERT INTO audit_run_new (
    id, status, started_at, completed_at, error_message, business_date, rule_policy_version
)
SELECT id, status, started_at, completed_at, error_message, business_date, rule_policy_version
FROM audit_run;

DROP TABLE audit_run;
ALTER TABLE audit_run_new RENAME TO audit_run;

CREATE INDEX idx_audit_run_started       ON audit_run (started_at);
CREATE INDEX idx_audit_run_business_date ON audit_run (business_date);

DROP TABLE payment;
DROP TABLE invoice_line;
DROP TABLE invoice;
DROP TABLE daily_summary;
DROP TABLE source_file;
DROP TABLE import_batch;
DROP TABLE sale_keyword_set;
