-- 0015 — "Lưu" overwrites (CR-023 §3.5, owner decision 10/12/2026).
--
-- A workflow version and a configuration version may have their content
-- rewritten in place by "Lưu"; a new version is made only by "Tạo phiên bản
-- mới". Identity, author and creation time stay fixed, and nothing is ever
-- deleted. Each overwrite is recorded as an event by the application.
DROP TRIGGER config_definition_no_update;
CREATE TRIGGER config_definition_no_update BEFORE UPDATE ON config_definition
WHEN NEW.kind IS NOT OLD.kind
  OR NEW.def_key IS NOT OLD.def_key
  OR NEW.version IS NOT OLD.version
  OR NEW.author IS NOT OLD.author
  OR NEW.created_at IS NOT OLD.created_at
BEGIN
    SELECT RAISE(ABORT, 'config_definition is append-only except its content');
END;

DROP TRIGGER workflow_version_no_update;
CREATE TRIGGER workflow_version_no_update BEFORE UPDATE ON workflow_version
WHEN NEW.workflow_id IS NOT OLD.workflow_id
  OR NEW.version IS NOT OLD.version
  OR NEW.status IS NOT OLD.status
  OR NEW.created_at IS NOT OLD.created_at
BEGIN
    SELECT RAISE(ABORT, 'workflow_version is append-only except its content');
END;
