-- 0019 — the run history stands on its own (CR-041, owner decision 23/12/2026).
--
-- "Lưu" rewrites a workflow and its configurations in place, so a logged run
-- can no longer read them to show what it ran. Each run now keeps its own
-- copy in `snapshot_json` and has no foreign key to the workflow:
--   {"definition": <the workflow>, "sha256": <of the workflow>,
--    "definitions": [{"kind", "key", "version", "sha256", "definition"}],
--    "copied_at_upgrade": true}   -- only on the runs copied below
--
-- Every existing run is kept. Its workflow is copied as it is now, which may
-- differ from the day it ran; a configuration is copied only when it still
-- has the SHA-256 the run recorded. The runner turns foreign keys off around
-- a migration and checks them before commit.

CREATE TABLE workflow_run_new (
    id            TEXT PRIMARY KEY,
    workflow_key  TEXT NOT NULL,
    version       INTEGER NOT NULL,
    business_date TEXT NOT NULL,
    trigger       TEXT NOT NULL,
    status        TEXT NOT NULL CHECK (status IN ('COMPLETED', 'PARTIAL', 'FAILED')),
    started_at    TEXT NOT NULL,
    completed_at  TEXT NOT NULL,
    audit_run_id  TEXT REFERENCES audit_run (id),
    inputs_json   TEXT CHECK (inputs_json IS NULL OR json_valid(inputs_json)),
    rerun_of      TEXT REFERENCES workflow_run (id),
    snapshot_json TEXT NOT NULL
                       CHECK (json_valid(snapshot_json)
                              AND json_type(snapshot_json) = 'object')
) STRICT;

INSERT INTO workflow_run_new (
    id, workflow_key, version, business_date, trigger, status, started_at, completed_at,
    audit_run_id, inputs_json, rerun_of, snapshot_json
)
SELECT run.id, workflow.key, run.version, run.business_date, run.trigger, run.status,
       run.started_at, run.completed_at, run.audit_run_id, run.inputs_json, run.rerun_of,
       json_object(
           'definition', json(saved.definition_json),
           'sha256', saved.sha256,
           'definitions', json((
               SELECT json_group_array(json_object(
                          'kind', config.kind, 'key', config.def_key, 'version', config.version,
                          'sha256', config.sha256, 'definition', json(config.definition_json)))
               FROM json_each(COALESCE(run.inputs_json, '{}'), '$.definitions') AS item
               JOIN config_definition AS config
                 ON config.kind = json_extract(item.value, '$.kind')
                AND config.def_key = json_extract(item.value, '$.key')
                AND config.version = json_extract(item.value, '$.version')
                AND config.sha256 = json_extract(item.value, '$.sha256'))),
           'copied_at_upgrade', json('true'))
FROM workflow_run AS run
JOIN workflow ON workflow.id = run.workflow_id
JOIN workflow_version AS saved
  ON saved.workflow_id = run.workflow_id AND saved.version = run.version
ORDER BY run.rowid;

DROP TABLE workflow_run;
ALTER TABLE workflow_run_new RENAME TO workflow_run;

CREATE INDEX idx_workflow_run_day ON workflow_run (business_date, started_at);
CREATE INDEX idx_workflow_run_key ON workflow_run (workflow_key, started_at);

CREATE TRIGGER workflow_run_no_update BEFORE UPDATE ON workflow_run
BEGIN SELECT RAISE(ABORT, 'workflow_run is append-only'); END;
CREATE TRIGGER workflow_run_no_delete BEFORE DELETE ON workflow_run
BEGIN SELECT RAISE(ABORT, 'workflow_run is append-only'); END;
