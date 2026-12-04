-- 0002 — an audit run covers one business day and two source batches.
--
-- `audit_run.import_batch_id` stays the invoice-detail batch. The end-of-day
-- report batch, the Vietnam-local business day (YYYY-MM-DD) and the version of
-- the rule definitions used (CR-001) are recorded alongside it.

ALTER TABLE audit_run ADD COLUMN business_date TEXT;
ALTER TABLE audit_run ADD COLUMN daily_batch_id TEXT REFERENCES import_batch (id);
ALTER TABLE audit_run ADD COLUMN rule_policy_version TEXT;

CREATE INDEX idx_audit_run_business_date ON audit_run (business_date);
