-- 0009 — user-defined definitions (CR-002, ADR-012 §5, WF-071).
--
-- One append-only, versioned table holds every user-defined definition:
-- source schemas ("Tệp Excel"), reconcile sets and criteria sets, each as
-- validated JSON with its SHA-256. A second append-only table records the
-- lifecycle (DRAFT → VALIDATED → APPROVED → ACTIVE → DEPRECATED / ARCHIVED,
-- or REJECTED). The status of a version is its latest event. Nothing is
-- updated or deleted; a run keeps the exact versions it used.

CREATE TABLE config_definition (
    kind            TEXT NOT NULL
                         CHECK (kind IN ('SOURCE_SCHEMA', 'RECONCILE_SET', 'CRITERIA_SET')),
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

CREATE TRIGGER config_definition_no_update
BEFORE UPDATE ON config_definition
BEGIN
    SELECT RAISE(ABORT, 'config_definition is append-only');
END;

CREATE TRIGGER config_definition_no_delete
BEFORE DELETE ON config_definition
BEGIN
    SELECT RAISE(ABORT, 'config_definition is append-only');
END;

CREATE TABLE config_status_event (
    event_id INTEGER PRIMARY KEY AUTOINCREMENT,
    kind     TEXT NOT NULL,
    def_key  TEXT NOT NULL,
    version  INTEGER NOT NULL,
    status   TEXT NOT NULL
                  CHECK (status IN ('DRAFT', 'VALIDATED', 'APPROVED', 'ACTIVE',
                                    'DEPRECATED', 'ARCHIVED', 'REJECTED')),
    actor    TEXT NOT NULL,
    reason   TEXT,
    at       TEXT NOT NULL,
    FOREIGN KEY (kind, def_key, version)
        REFERENCES config_definition (kind, def_key, version)
) STRICT;

CREATE INDEX config_status_event_by_version
    ON config_status_event (kind, def_key, version, event_id);

CREATE TRIGGER config_status_event_no_update
BEFORE UPDATE ON config_status_event
BEGIN
    SELECT RAISE(ABORT, 'config_status_event is append-only');
END;

CREATE TRIGGER config_status_event_no_delete
BEFORE DELETE ON config_status_event
BEGIN
    SELECT RAISE(ABORT, 'config_status_event is append-only');
END;
