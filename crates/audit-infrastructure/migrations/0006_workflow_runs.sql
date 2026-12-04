-- 0006 — workflows and their run logs (WF-013, WF-SPEC-001 §7).
--
-- Everything here is append-only: a workflow version is never edited (a
-- change is a new version), and run logs are written once when the run
-- ends. A run links to the audit run it stored, if any. Node logs hold
-- codes and counts only, never cell values (AGENTS.md §6.3).
-- Lifecycle events (DRAFT → ACTIVE → RETIRED) come with WF-020; until then
-- the newest version of a workflow is the one that runs.

CREATE TABLE workflow (
    id         TEXT PRIMARY KEY,
    -- Stable key of a built-in workflow ("daily-audit-ledger") or a user one.
    key        TEXT NOT NULL UNIQUE,
    name       TEXT NOT NULL,
    created_at TEXT NOT NULL
) STRICT;

CREATE TABLE workflow_version (
    workflow_id     TEXT NOT NULL REFERENCES workflow (id),
    version         INTEGER NOT NULL CHECK (version >= 1),
    status          TEXT NOT NULL CHECK (status IN ('DRAFT', 'ACTIVE', 'RETIRED')),
    schema_version  INTEGER NOT NULL,
    definition_json TEXT NOT NULL
                         CHECK (json_valid(definition_json)
                                AND json_type(definition_json) = 'object'),
    -- SHA-256 of definition_json: the exact definition a run used.
    sha256          TEXT NOT NULL,
    note            TEXT,
    created_at      TEXT NOT NULL,
    PRIMARY KEY (workflow_id, version)
) STRICT;

CREATE TABLE workflow_run (
    id            TEXT PRIMARY KEY,
    workflow_id   TEXT NOT NULL,
    version       INTEGER NOT NULL,
    business_date TEXT NOT NULL,
    trigger       TEXT NOT NULL,
    status        TEXT NOT NULL CHECK (status IN ('COMPLETED', 'PARTIAL', 'FAILED')),
    started_at    TEXT NOT NULL,
    completed_at  TEXT NOT NULL,
    audit_run_id  TEXT REFERENCES audit_run (id),
    FOREIGN KEY (workflow_id, version) REFERENCES workflow_version (workflow_id, version)
) STRICT;

CREATE INDEX idx_workflow_run_day ON workflow_run (business_date, started_at);

CREATE TABLE workflow_node_run (
    run_id              TEXT NOT NULL REFERENCES workflow_run (id),
    -- Execution order within the run.
    seq                 INTEGER NOT NULL CHECK (seq >= 0),
    node_id             TEXT NOT NULL,
    node_kind           TEXT NOT NULL,
    status              TEXT NOT NULL
                             CHECK (status IN (
                                 'SUCCEEDED', 'FAILED', 'SKIPPED', 'INSUFFICIENT_DATA'
                             )),
    -- {"kind": "UPSTREAM_FAILED" | "BLOCKED" | "BRANCH_NOT_TAKEN", "node": …, "port": …}
    skip_json           TEXT CHECK (skip_json IS NULL OR json_valid(skip_json)),
    error_code          TEXT,
    records_in          INTEGER NOT NULL CHECK (records_in >= 0),
    records_out         INTEGER NOT NULL CHECK (records_out >= 0),
    duration_ms         INTEGER NOT NULL CHECK (duration_ms >= 0),
    -- Upstream nodes whose findings did not reach a collecting input.
    missing_inputs_json TEXT NOT NULL CHECK (json_valid(missing_inputs_json)),
    PRIMARY KEY (run_id, seq)
) STRICT;

CREATE TRIGGER workflow_no_update BEFORE UPDATE ON workflow
BEGIN SELECT RAISE(ABORT, 'workflow is append-only'); END;
CREATE TRIGGER workflow_no_delete BEFORE DELETE ON workflow
BEGIN SELECT RAISE(ABORT, 'workflow is append-only'); END;

CREATE TRIGGER workflow_version_no_update BEFORE UPDATE ON workflow_version
BEGIN SELECT RAISE(ABORT, 'workflow_version is append-only'); END;
CREATE TRIGGER workflow_version_no_delete BEFORE DELETE ON workflow_version
BEGIN SELECT RAISE(ABORT, 'workflow_version is append-only'); END;

CREATE TRIGGER workflow_run_no_update BEFORE UPDATE ON workflow_run
BEGIN SELECT RAISE(ABORT, 'workflow_run is append-only'); END;
CREATE TRIGGER workflow_run_no_delete BEFORE DELETE ON workflow_run
BEGIN SELECT RAISE(ABORT, 'workflow_run is append-only'); END;

CREATE TRIGGER workflow_node_run_no_update BEFORE UPDATE ON workflow_node_run
BEGIN SELECT RAISE(ABORT, 'workflow_node_run is append-only'); END;
CREATE TRIGGER workflow_node_run_no_delete BEFORE DELETE ON workflow_node_run
BEGIN SELECT RAISE(ABORT, 'workflow_node_run is append-only'); END;
