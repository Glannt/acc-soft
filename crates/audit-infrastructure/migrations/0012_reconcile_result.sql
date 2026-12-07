-- 0012 — the reconciliation table of each "Đối soát" step of a run
-- (CR-004 §4.6, D-4, P-5, WF-093).
--
-- `record_outcome` keeps only the key and the outcome of each row, which is
-- not enough to show a run's result table: Trái, Phải and Chênh lệch of
-- every comparison and the source rows on both sides. This table keeps the
-- table exactly as the step built it, one row per step per run, so a stored
-- run is shown without reading the files again.
--
-- `left_file` / `right_file`: file name, SHA-256, sheet, schema key /
-- version and schema name of each side. `table_json`: the rows (key,
-- presence, source rows, duplicates, each comparison's left / right /
-- difference / truth, outcome) and the keyless rows. Money is whole VND
-- integers, decimals are text. Append-only, like `record_outcome`.

CREATE TABLE reconcile_result (
    audit_run_id TEXT NOT NULL REFERENCES audit_run (id),
    node_id      TEXT NOT NULL,
    def_key      TEXT NOT NULL,
    def_version  INTEGER NOT NULL,
    def_sha256   TEXT NOT NULL,
    left_file    TEXT NOT NULL CHECK (json_valid(left_file)),
    right_file   TEXT NOT NULL CHECK (json_valid(right_file)),
    table_json   TEXT NOT NULL CHECK (json_valid(table_json)),
    PRIMARY KEY (audit_run_id, node_id)
) STRICT;

CREATE TRIGGER reconcile_result_no_update BEFORE UPDATE ON reconcile_result
BEGIN SELECT RAISE(ABORT, 'reconcile_result is append-only'); END;
CREATE TRIGGER reconcile_result_no_delete BEFORE DELETE ON reconcile_result
BEGIN SELECT RAISE(ABORT, 'reconcile_result is append-only'); END;
