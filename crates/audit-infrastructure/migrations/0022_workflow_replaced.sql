-- 0022 — a workflow overwritten by a received one (CR-045).
--
-- The event says who did it, when, and from which transfer (`source_key`).
-- SQLite cannot change a CHECK in place, so the table is rebuilt with the
-- same rows, ids, columns, index and triggers (as in 0021).
CREATE TABLE workflow_event_0022 (
    id             INTEGER PRIMARY KEY,
    workflow_id    TEXT NOT NULL REFERENCES workflow (id),
    kind           TEXT NOT NULL
                       CHECK (kind IN ('CREATED', 'CLONED_FROM', 'RENAMED', 'ARCHIVED', 'RESTORED',
                                       'REPLACED')),
    old_name       TEXT,
    new_name       TEXT,
    source_key     TEXT,
    source_version INTEGER,
    actor          TEXT NOT NULL,
    at             TEXT NOT NULL
) STRICT;

INSERT INTO workflow_event_0022
    (id, workflow_id, kind, old_name, new_name, source_key, source_version, actor, at)
SELECT id, workflow_id, kind, old_name, new_name, source_key, source_version, actor, at
FROM workflow_event;

DROP TABLE workflow_event;
ALTER TABLE workflow_event_0022 RENAME TO workflow_event;

CREATE INDEX idx_workflow_event ON workflow_event (workflow_id, id);

CREATE TRIGGER workflow_event_no_update BEFORE UPDATE ON workflow_event
BEGIN SELECT RAISE(ABORT, 'workflow_event is append-only'); END;
CREATE TRIGGER workflow_event_no_delete BEFORE DELETE ON workflow_event
BEGIN SELECT RAISE(ABORT, 'workflow_event is append-only'); END;
