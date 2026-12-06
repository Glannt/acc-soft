-- 0007 — workflow version lifecycle (WF-020) and what each run used (WF-021).
--
-- workflow_version stays append-only. Its status column is the status the
-- version was created with; later changes (DRAFT → ACTIVE → RETIRED) are
-- events, the newest event wins. At most one version of a workflow is
-- ACTIVE (enforced by the application in one transaction).

-- BUILTIN: shipped with the app. USER: saved by the user. A new built-in
-- definition never replaces a user's active version on its own.
ALTER TABLE workflow_version ADD COLUMN origin TEXT NOT NULL DEFAULT 'BUILTIN'
    CHECK (origin IN ('BUILTIN', 'USER'));

CREATE TABLE workflow_version_event (
    id          INTEGER PRIMARY KEY,
    workflow_id TEXT NOT NULL,
    version     INTEGER NOT NULL,
    status      TEXT NOT NULL CHECK (status IN ('DRAFT', 'ACTIVE', 'RETIRED')),
    note        TEXT,
    created_at  TEXT NOT NULL,
    FOREIGN KEY (workflow_id, version) REFERENCES workflow_version (workflow_id, version)
) STRICT;

CREATE INDEX idx_workflow_version_event ON workflow_version_event (workflow_id, version, id);

CREATE TRIGGER workflow_version_event_no_update BEFORE UPDATE ON workflow_version_event
BEGIN SELECT RAISE(ABORT, 'workflow_version_event is append-only'); END;
CREATE TRIGGER workflow_version_event_no_delete BEFORE DELETE ON workflow_version_event
BEGIN SELECT RAISE(ABORT, 'workflow_version_event is append-only'); END;

-- What a run used, so it can be run again with the same result:
-- {"keyword_version", "reconcile_profile_version", "daily_batch_id",
--  "invoice_batch_id", "sources": [{"file_type", "file_name", "sha256",
--  "profile_version", "batch_id"}]}.
ALTER TABLE workflow_run ADD COLUMN inputs_json TEXT
    CHECK (inputs_json IS NULL OR json_valid(inputs_json));
ALTER TABLE workflow_run ADD COLUMN rerun_of TEXT REFERENCES workflow_run (id);
