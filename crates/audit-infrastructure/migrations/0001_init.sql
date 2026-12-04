-- 0001_init.sql — MVP physical schema for the KiotViet invoice audit.
--
-- Rules:
--   * All money is stored as INTEGER minor units.
--   * Every money amount has an explicit currency reference; no *_vnd suffix.
--   * Missing data stays NULL; it is never coerced to 0.
--   * Decimal quantities stay TEXT so they are parsed losslessly in Rust.
--   * No separate finding_evidence table in the MVP; evidence lives in
--     audit_finding.evidence_json.

PRAGMA foreign_keys = ON;

-- ---------------------------------------------------------------------------
-- currency
-- ---------------------------------------------------------------------------
CREATE TABLE currency (
    code       TEXT    PRIMARY KEY
                       CHECK (length(code) = 3 AND code = upper(code)),
    name       TEXT    NOT NULL,
    minor_unit INTEGER NOT NULL DEFAULT 0
                       CHECK (minor_unit BETWEEN 0 AND 6),
    symbol     TEXT,
    created_at TEXT    NOT NULL
) STRICT;

INSERT INTO currency (code, name, minor_unit, symbol, created_at)
VALUES ('VND', 'Vietnamese dong', 0, '₫', strftime('%Y-%m-%dT%H:%M:%fZ', 'now'));

-- ---------------------------------------------------------------------------
-- import_batch — one import attempt
-- ---------------------------------------------------------------------------
CREATE TABLE import_batch (
    id            TEXT PRIMARY KEY,
    status        TEXT NOT NULL
                       CHECK (status IN ('PROCESSING', 'COMPLETED', 'FAILED')),
    period_from   TEXT,
    period_to     TEXT,
    created_at    TEXT NOT NULL,
    completed_at  TEXT,
    error_message TEXT
) STRICT;

-- ---------------------------------------------------------------------------
-- source_file — metadata of one source workbook
-- ---------------------------------------------------------------------------
CREATE TABLE source_file (
    id              TEXT PRIMARY KEY,
    import_batch_id TEXT NOT NULL
                         REFERENCES import_batch (id) ON DELETE CASCADE,
    file_name       TEXT NOT NULL,
    file_type       TEXT NOT NULL
                         CHECK (file_type IN ('DAILY_SUMMARY', 'INVOICE_DETAIL')),
    file_hash       TEXT NOT NULL,
    file_size       INTEGER NOT NULL CHECK (file_size >= 0),
    storage_path    TEXT,
    storage_status  TEXT NOT NULL
                         CHECK (storage_status IN (
                             'NOT_STORED', 'AVAILABLE', 'DELETED', 'ARCHIVE_FAILED'
                         )),
    imported_at     TEXT NOT NULL
) STRICT;

CREATE INDEX idx_source_file_batch ON source_file (import_batch_id);
CREATE INDEX idx_source_file_hash  ON source_file (file_hash);

-- ---------------------------------------------------------------------------
-- daily_summary — end-of-day report rows, one report date per row
-- ---------------------------------------------------------------------------
CREATE TABLE daily_summary (
    id                        TEXT PRIMARY KEY,
    import_batch_id           TEXT NOT NULL
                                   REFERENCES import_batch (id) ON DELETE CASCADE,
    source_file_id            TEXT NOT NULL
                                   REFERENCES source_file (id) ON DELETE CASCADE,
    report_date               TEXT NOT NULL,
    invoice_count             INTEGER CHECK (invoice_count IS NULL OR invoice_count >= 0),
    gross_amount              INTEGER,
    gross_amount_currency     TEXT REFERENCES currency (code),
    discount_amount           INTEGER,
    discount_amount_currency  TEXT REFERENCES currency (code),
    payable_amount            INTEGER,
    payable_amount_currency   TEXT REFERENCES currency (code),
    paid_amount               INTEGER,
    paid_amount_currency      TEXT REFERENCES currency (code),
    debt_amount               INTEGER,
    debt_amount_currency      TEXT REFERENCES currency (code),
    created_at                TEXT NOT NULL,

    CHECK ((gross_amount IS NULL) = (gross_amount_currency IS NULL)),
    CHECK ((discount_amount IS NULL) = (discount_amount_currency IS NULL)),
    CHECK ((payable_amount IS NULL) = (payable_amount_currency IS NULL)),
    CHECK ((paid_amount IS NULL) = (paid_amount_currency IS NULL)),
    CHECK ((debt_amount IS NULL) = (debt_amount_currency IS NULL))
) STRICT;

CREATE INDEX idx_daily_summary_batch       ON daily_summary (import_batch_id);
CREATE INDEX idx_daily_summary_source_file ON daily_summary (source_file_id);
CREATE INDEX idx_daily_summary_date        ON daily_summary (report_date);

-- ---------------------------------------------------------------------------
-- invoice — invoice header
-- ---------------------------------------------------------------------------
CREATE TABLE invoice (
    id                        TEXT PRIMARY KEY,
    import_batch_id           TEXT NOT NULL
                                   REFERENCES import_batch (id) ON DELETE CASCADE,
    source_file_id            TEXT NOT NULL
                                   REFERENCES source_file (id) ON DELETE CASCADE,
    invoice_code              TEXT NOT NULL,
    invoice_date              TEXT NOT NULL,
    customer_name             TEXT,
    status                    TEXT,
    gross_amount              INTEGER,
    gross_amount_currency     TEXT REFERENCES currency (code),
    discount_amount           INTEGER,
    discount_amount_currency  TEXT REFERENCES currency (code),
    payable_amount            INTEGER,
    payable_amount_currency   TEXT REFERENCES currency (code),
    paid_amount               INTEGER,
    paid_amount_currency      TEXT REFERENCES currency (code),
    debt_amount               INTEGER,
    debt_amount_currency      TEXT REFERENCES currency (code),
    created_at                TEXT NOT NULL,

    CHECK ((gross_amount IS NULL) = (gross_amount_currency IS NULL)),
    CHECK ((discount_amount IS NULL) = (discount_amount_currency IS NULL)),
    CHECK ((payable_amount IS NULL) = (payable_amount_currency IS NULL)),
    CHECK ((paid_amount IS NULL) = (paid_amount_currency IS NULL)),
    CHECK ((debt_amount IS NULL) = (debt_amount_currency IS NULL))
) STRICT;

-- Non-unique on purpose: UNIQUE (import_batch_id, invoice_code) is not enabled
-- until source samples confirm the invoice code is unique inside one import.
CREATE INDEX idx_invoice_batch_code ON invoice (import_batch_id, invoice_code);
CREATE INDEX idx_invoice_source_file ON invoice (source_file_id);
CREATE INDEX idx_invoice_date       ON invoice (invoice_date);

-- ---------------------------------------------------------------------------
-- invoice_line — one product/service line of an invoice
-- ---------------------------------------------------------------------------
CREATE TABLE invoice_line (
    id                  TEXT PRIMARY KEY,
    invoice_id          TEXT NOT NULL
                             REFERENCES invoice (id) ON DELETE CASCADE,
    product_code        TEXT,
    product_name        TEXT NOT NULL,
    quantity            TEXT NOT NULL CHECK (length(trim(quantity)) > 0),
    unit_price          INTEGER,
    unit_price_currency TEXT REFERENCES currency (code),
    discount            INTEGER,
    discount_currency   TEXT REFERENCES currency (code),
    line_total          INTEGER,
    line_total_currency TEXT REFERENCES currency (code),

    CHECK ((unit_price IS NULL) = (unit_price_currency IS NULL)),
    CHECK ((discount IS NULL) = (discount_currency IS NULL)),
    CHECK ((line_total IS NULL) = (line_total_currency IS NULL))
) STRICT;

CREATE INDEX idx_invoice_line_invoice ON invoice_line (invoice_id);

-- ---------------------------------------------------------------------------
-- payment — only rows the source actually provides
-- ---------------------------------------------------------------------------
CREATE TABLE payment (
    id              TEXT PRIMARY KEY,
    invoice_id      TEXT NOT NULL
                         REFERENCES invoice (id) ON DELETE CASCADE,
    payment_method  TEXT NOT NULL,
    amount          INTEGER NOT NULL,
    amount_currency TEXT NOT NULL REFERENCES currency (code),
    paid_at         TEXT
) STRICT;

CREATE INDEX idx_payment_invoice ON payment (invoice_id);
CREATE INDEX idx_payment_paid_at ON payment (paid_at);

-- ---------------------------------------------------------------------------
-- audit_run — one audit execution over an import batch
-- ---------------------------------------------------------------------------
CREATE TABLE audit_run (
    id              TEXT PRIMARY KEY,
    import_batch_id TEXT NOT NULL
                         REFERENCES import_batch (id) ON DELETE CASCADE,
    status          TEXT NOT NULL
                         CHECK (status IN ('RUNNING', 'COMPLETED', 'FAILED')),
    started_at      TEXT NOT NULL,
    completed_at    TEXT,
    error_message   TEXT
) STRICT;

CREATE INDEX idx_audit_run_batch   ON audit_run (import_batch_id);
CREATE INDEX idx_audit_run_started ON audit_run (started_at);

-- ---------------------------------------------------------------------------
-- audit_finding — one finding produced by an audit run
-- ---------------------------------------------------------------------------
CREATE TABLE audit_finding (
    id                       TEXT PRIMARY KEY,
    audit_run_id             TEXT NOT NULL
                                  REFERENCES audit_run (id) ON DELETE CASCADE,
    rule_code                TEXT NOT NULL,
    severity                 TEXT NOT NULL
                                  CHECK (severity IN ('INFO', 'WARNING', 'ERROR')),
    status                   TEXT NOT NULL
                                  CHECK (status IN ('OPEN', 'REVIEWED', 'RESOLVED', 'IGNORED')),
    title                    TEXT NOT NULL,
    message                  TEXT NOT NULL,
    expected_amount          INTEGER,
    expected_amount_currency TEXT REFERENCES currency (code),
    actual_amount            INTEGER,
    actual_amount_currency   TEXT REFERENCES currency (code),
    difference               INTEGER,
    difference_currency      TEXT REFERENCES currency (code),
    evidence_json            TEXT CHECK (evidence_json IS NULL OR json_valid(evidence_json)),
    created_at               TEXT NOT NULL,

    CHECK ((expected_amount IS NULL) = (expected_amount_currency IS NULL)),
    CHECK ((actual_amount IS NULL) = (actual_amount_currency IS NULL)),
    CHECK ((difference IS NULL) = (difference_currency IS NULL))
) STRICT;

CREATE INDEX idx_audit_finding_run    ON audit_finding (audit_run_id);
CREATE INDEX idx_audit_finding_rule   ON audit_finding (rule_code);
CREATE INDEX idx_audit_finding_status ON audit_finding (status);
