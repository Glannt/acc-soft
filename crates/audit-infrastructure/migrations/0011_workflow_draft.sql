-- CR-007 / WF-101: one working draft per workflow version. A draft is work in
-- progress, not audit history: it is overwritten by "Lưu nháp" and removed
-- when saved as a new version. No run ever reads it; workflow_version stays
-- append-only.
CREATE TABLE workflow_draft (
    workflow_id     TEXT    NOT NULL,
    base_version    INTEGER NOT NULL,
    definition_json TEXT    NOT NULL,
    updated_at      TEXT    NOT NULL,
    PRIMARY KEY (workflow_id, base_version),
    FOREIGN KEY (workflow_id, base_version) REFERENCES workflow_version (workflow_id, version)
);
