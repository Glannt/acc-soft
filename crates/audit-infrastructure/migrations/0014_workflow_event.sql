-- 0014 — what happened to a workflow (WF-086, WF-FR-015, CR-003).
--
-- Append-only, like `workflow` itself: the current name is the newest
-- RENAMED event (else `workflow.name`); "archived" is the newest
-- ARCHIVED / RESTORED event. Nothing is ever deleted (AGENTS.md §10).
-- Workflows stored before this migration have no CREATED event.
CREATE TABLE workflow_event (
    id             INTEGER PRIMARY KEY,
    workflow_id    TEXT NOT NULL REFERENCES workflow (id),
    kind           TEXT NOT NULL
                       CHECK (kind IN ('CREATED', 'CLONED_FROM', 'RENAMED', 'ARCHIVED', 'RESTORED')),
    old_name       TEXT,
    new_name       TEXT,
    source_key     TEXT,
    source_version INTEGER,
    actor          TEXT NOT NULL,
    at             TEXT NOT NULL
) STRICT;

CREATE INDEX idx_workflow_event ON workflow_event (workflow_id, id);

CREATE TRIGGER workflow_event_no_update BEFORE UPDATE ON workflow_event
BEGIN SELECT RAISE(ABORT, 'workflow_event is append-only'); END;
CREATE TRIGGER workflow_event_no_delete BEFORE DELETE ON workflow_event
BEGIN SELECT RAISE(ABORT, 'workflow_event is append-only'); END;
