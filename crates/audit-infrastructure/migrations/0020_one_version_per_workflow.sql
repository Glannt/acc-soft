-- 0020 — one version per workflow (CR-043 §4, owner decision 23/12/2026).
--
-- "Lưu" rewrites a workflow in place since CR-041, so the versions made
-- before it are only leftovers. The newest one is kept, with its number (the
-- logged runs name versions by number); the older ones go, with their status
-- events and the unsaved drafts based on them. The run history is untouched:
-- each run has its own copy of what it ran (0019).

-- Before "Đổi tên", a workflow was shown by the name inside its version in
-- use. Where that version goes, its name is kept as a rename.
INSERT INTO workflow_event (workflow_id, kind, old_name, new_name, actor, at)
SELECT workflow.id, 'RENAMED', workflow.name, json_extract(used.definition_json, '$.name'),
       'UPGRADE', strftime('%Y-%m-%dT%H:%M:%f+07:00', 'now', '+7 hours')
FROM workflow
JOIN workflow_version AS used
  ON used.workflow_id = workflow.id
 AND used.version = (
     SELECT MAX(v.version) FROM workflow_version AS v
     WHERE v.workflow_id = workflow.id
       AND 'ACTIVE' = COALESCE(
           (SELECT e.status FROM workflow_version_event AS e
            WHERE e.workflow_id = v.workflow_id AND e.version = v.version
            ORDER BY e.id DESC LIMIT 1), v.status))
WHERE used.version < (SELECT MAX(v.version) FROM workflow_version AS v
                      WHERE v.workflow_id = workflow.id)
  AND json_extract(used.definition_json, '$.name') <> workflow.name
  AND NOT EXISTS (SELECT 1 FROM workflow_event AS e
                  WHERE e.workflow_id = workflow.id AND e.kind = 'RENAMED');

DROP TRIGGER workflow_version_no_delete;
DROP TRIGGER workflow_version_event_no_delete;

DELETE FROM workflow_draft
WHERE base_version < (SELECT MAX(v.version) FROM workflow_version AS v
                      WHERE v.workflow_id = workflow_draft.workflow_id);
DELETE FROM workflow_version_event
WHERE version < (SELECT MAX(v.version) FROM workflow_version AS v
                 WHERE v.workflow_id = workflow_version_event.workflow_id);
DELETE FROM workflow_version
WHERE EXISTS (SELECT 1 FROM workflow_version AS newer
              WHERE newer.workflow_id = workflow_version.workflow_id
                AND newer.version > workflow_version.version);

CREATE TRIGGER workflow_version_no_delete BEFORE DELETE ON workflow_version
BEGIN SELECT RAISE(ABORT, 'workflow_version is append-only'); END;
CREATE TRIGGER workflow_version_event_no_delete BEFORE DELETE ON workflow_version_event
BEGIN SELECT RAISE(ABORT, 'workflow_version_event is append-only'); END;
