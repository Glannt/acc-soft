-- 0021 — classifications (CR-044 §8, LNK-005).
--
-- The classes of a "Phân loại" step are stored as one more kind of
-- definition, `CLASSIFICATION`. SQLite cannot change a CHECK in place, so the
-- table is rebuilt with the same rows, columns and triggers (as in 0018).
CREATE TABLE config_definition_0021 (
    kind            TEXT NOT NULL
                         CHECK (kind IN ('SOURCE_SCHEMA', 'RECONCILE_SET', 'CRITERIA_SET', 'CRITERION',
                                         'CLASSIFICATION')),
    def_key         TEXT NOT NULL CHECK (length(def_key) BETWEEN 1 AND 64),
    version         INTEGER NOT NULL CHECK (version >= 1),
    definition_json TEXT NOT NULL
                         CHECK (json_valid(definition_json)
                                AND json_type(definition_json) = 'object'),
    sha256          TEXT NOT NULL CHECK (length(sha256) = 64),
    author          TEXT NOT NULL,
    change_reason   TEXT,
    created_at      TEXT NOT NULL,
    PRIMARY KEY (kind, def_key, version)
) STRICT;

INSERT INTO config_definition_0021
    (kind, def_key, version, definition_json, sha256, author, change_reason, created_at)
SELECT kind, def_key, version, definition_json, sha256, author, change_reason, created_at
FROM config_definition;

DROP TABLE config_definition;
ALTER TABLE config_definition_0021 RENAME TO config_definition;

CREATE TRIGGER config_definition_no_update BEFORE UPDATE ON config_definition
WHEN NEW.kind IS NOT OLD.kind
  OR NEW.def_key IS NOT OLD.def_key
  OR NEW.version IS NOT OLD.version
  OR NEW.author IS NOT OLD.author
  OR NEW.created_at IS NOT OLD.created_at
BEGIN
    SELECT RAISE(ABORT, 'config_definition is append-only except its content');
END;

CREATE TRIGGER config_definition_no_delete
BEFORE DELETE ON config_definition
BEGIN
    SELECT RAISE(ABORT, 'config_definition is append-only');
END;
