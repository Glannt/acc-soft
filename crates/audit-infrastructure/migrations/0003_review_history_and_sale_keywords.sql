-- 0003 — review history for findings (APP-011/012, FR-REVIEW-002..004)
-- and versioned SALE keywords (AC-DG-001, spec §10.2).
--
-- Both tables are append-only: history and configuration versions are never
-- rewritten (AGENTS.md §3: a review action must not silently rewrite
-- historical audit results). audit_finding.status keeps the current state;
-- every change is recorded here first.

CREATE TABLE audit_finding_event (
    id               TEXT PRIMARY KEY,
    audit_finding_id TEXT NOT NULL REFERENCES audit_finding (id),
    from_status      TEXT NOT NULL
                          CHECK (from_status IN ('OPEN', 'REVIEWED', 'RESOLVED', 'IGNORED')),
    to_status        TEXT NOT NULL
                          CHECK (to_status IN ('OPEN', 'REVIEWED', 'RESOLVED', 'IGNORED')),
    note             TEXT,
    created_at       TEXT NOT NULL
) STRICT;

CREATE INDEX idx_audit_finding_event_finding
    ON audit_finding_event (audit_finding_id, created_at);

CREATE TRIGGER audit_finding_event_no_update
BEFORE UPDATE ON audit_finding_event
BEGIN
    SELECT RAISE(ABORT, 'audit_finding_event is append-only');
END;

CREATE TRIGGER audit_finding_event_no_delete
BEFORE DELETE ON audit_finding_event
BEGIN
    SELECT RAISE(ABORT, 'audit_finding_event is append-only');
END;

CREATE TABLE sale_keyword_set (
    version       INTEGER PRIMARY KEY CHECK (version >= 1),
    keywords_json TEXT NOT NULL
                       CHECK (json_valid(keywords_json) AND json_type(keywords_json) = 'array'),
    note          TEXT,
    created_at    TEXT NOT NULL
) STRICT;

CREATE TRIGGER sale_keyword_set_no_update
BEFORE UPDATE ON sale_keyword_set
BEGIN
    SELECT RAISE(ABORT, 'sale_keyword_set is append-only');
END;

CREATE TRIGGER sale_keyword_set_no_delete
BEFORE DELETE ON sale_keyword_set
BEGIN
    SELECT RAISE(ABORT, 'sale_keyword_set is append-only');
END;

INSERT INTO sale_keyword_set (version, keywords_json, note, created_at)
VALUES (
    1,
    '["SALE"]',
    'Mặc định theo CR-001',
    strftime('%Y-%m-%dT%H:%M:%f+07:00', 'now', '+7 hours')
);

ALTER TABLE audit_run ADD COLUMN keyword_set_version INTEGER
    REFERENCES sale_keyword_set (version);
