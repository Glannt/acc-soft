-- 0001_init.sql — MVP physical schema for the KiotViet invoice audit.
--
-- Rules:
--   * All money is stored as INTEGER minor units.
--   * Every money amount has an explicit currency reference; no *_vnd suffix.
--   * Missing data stays NULL; it is never coerced to 0.
--   * Decimal quantities and source percentages stay TEXT so they are parsed
--     losslessly in Rust.
--   * No separate finding_evidence table in the MVP; evidence lives in
--     audit_finding.evidence_json.
--
-- The daily_summary and invoice shapes below were refined against real
-- KiotViet exports:
--   * "BAO CAO CUOI NGAY"  (sheet EndOfDayDocumentLC)
--   * "HOA DON NGAY"       (invoice detail workbook)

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
-- daily_summary — one row of the end-of-day sales report.
--
-- The report is not one row per date. It contains subtotal rows by document
-- type (Hóa đơn / Trả hàng), rows by payment method (TM / CK / bank), "Khác"
-- rows, and invoice/return detail rows. `record_type` plus `document_code`
-- keeps those grains distinguishable. Source columns:
--   B Mã chứng từ        -> document_code
--   H Thời gian          -> (source time folded into report_date)
--   K SL                 -> quantity
--   M Tổng tiền hàng     -> gross_amount
--   N Giảm giá           -> discount_amount
--   P Doanh thu          -> net_revenue_amount
--   Q Thu khác           -> other_income_amount
--   R VAT                -> vat_amount
--   S Làm tròn           -> rounding_amount
--   T Phí trả hàng       -> return_fee_amount
--   U Thực thu           -> paid_amount
--   V/W Ghi nợ           -> debt_amount
-- ---------------------------------------------------------------------------
CREATE TABLE daily_summary (
    id                           TEXT PRIMARY KEY,
    import_batch_id              TEXT NOT NULL
                                      REFERENCES import_batch (id) ON DELETE CASCADE,
    source_file_id               TEXT NOT NULL
                                      REFERENCES source_file (id) ON DELETE CASCADE,
    report_date                  TEXT NOT NULL,   -- Ngày bán
    payment_date                 TEXT,            -- Ngày thanh toán
    generated_at                 TEXT,            -- Ngày lập
    branch_name                  TEXT,            -- Chi nhánh
    record_type                  TEXT NOT NULL
                                      CHECK (record_type IN (
                                          'INVOICE', 'RETURN', 'OTHER', 'PAYMENT_METHOD'
                                      )),
    payment_method               TEXT NOT NULL DEFAULT 'ALL'
                                      CHECK (payment_method IN (
                                          'ALL', 'CASH', 'CARD', 'WALLET', 'TRANSFER', 'OTHER'
                                      )),
    document_code                TEXT,            -- raw B-column label
    document_count               INTEGER CHECK (document_count IS NULL OR document_count >= 0),
    quantity                     TEXT CHECK (quantity IS NULL OR length(trim(quantity)) > 0),
    gross_amount                 INTEGER,
    gross_amount_currency        TEXT REFERENCES currency (code),
    discount_amount              INTEGER,
    discount_amount_currency     TEXT REFERENCES currency (code),
    net_revenue_amount           INTEGER,
    net_revenue_amount_currency  TEXT REFERENCES currency (code),
    other_income_amount          INTEGER,
    other_income_amount_currency TEXT REFERENCES currency (code),
    vat_amount                   INTEGER,
    vat_amount_currency          TEXT REFERENCES currency (code),
    rounding_amount              INTEGER,
    rounding_amount_currency     TEXT REFERENCES currency (code),
    return_fee_amount            INTEGER,
    return_fee_amount_currency   TEXT REFERENCES currency (code),
    paid_amount                  INTEGER,
    paid_amount_currency         TEXT REFERENCES currency (code),
    debt_amount                  INTEGER,
    debt_amount_currency         TEXT REFERENCES currency (code),
    source_sheet                 TEXT,
    source_row                   INTEGER,
    created_at                   TEXT NOT NULL,

    CHECK ((gross_amount IS NULL) = (gross_amount_currency IS NULL)),
    CHECK ((discount_amount IS NULL) = (discount_amount_currency IS NULL)),
    CHECK ((net_revenue_amount IS NULL) = (net_revenue_amount_currency IS NULL)),
    CHECK ((other_income_amount IS NULL) = (other_income_amount_currency IS NULL)),
    CHECK ((vat_amount IS NULL) = (vat_amount_currency IS NULL)),
    CHECK ((rounding_amount IS NULL) = (rounding_amount_currency IS NULL)),
    CHECK ((return_fee_amount IS NULL) = (return_fee_amount_currency IS NULL)),
    CHECK ((paid_amount IS NULL) = (paid_amount_currency IS NULL)),
    CHECK ((debt_amount IS NULL) = (debt_amount_currency IS NULL))
) STRICT;

CREATE INDEX idx_daily_summary_batch       ON daily_summary (import_batch_id);
CREATE INDEX idx_daily_summary_source_file ON daily_summary (source_file_id);
CREATE INDEX idx_daily_summary_date        ON daily_summary (report_date);
CREATE INDEX idx_daily_summary_record_type ON daily_summary (record_type);

-- ---------------------------------------------------------------------------
-- invoice — one invoice header, matching the invoice detail export.
--
-- Header fields follow the "HOA DON NGAY" workbook:
--   Mã hóa đơn    -> invoice_code
--   Thời gian     -> invoice_date
--   Mã trả hàng   -> return_code
--   Mã khách hàng -> customer_code
--   Tên khách hàng-> customer_name
--   Bảng giá      -> price_list
--   Người bán     -> seller_name
--   Người tạo     -> creator_name
--   Ghi chú       -> note
--   Trạng thái    -> status
-- Payment method totals from the export are imported as `payment` rows.
-- Phone numbers are deliberately not stored by default.
-- ---------------------------------------------------------------------------
CREATE TABLE invoice (
    id                           TEXT PRIMARY KEY,
    import_batch_id              TEXT NOT NULL
                                      REFERENCES import_batch (id) ON DELETE CASCADE,
    source_file_id               TEXT NOT NULL
                                      REFERENCES source_file (id) ON DELETE CASCADE,
    invoice_code                 TEXT NOT NULL,
    invoice_date                 TEXT NOT NULL,
    source_created_at            TEXT,
    source_updated_at            TEXT,
    return_code                  TEXT,
    customer_code                TEXT,
    customer_name                TEXT,
    price_list                   TEXT,
    seller_name                  TEXT,
    creator_name                 TEXT,
    note                         TEXT,
    status                       TEXT,
    gross_amount                 INTEGER,
    gross_amount_currency        TEXT REFERENCES currency (code),
    discount_amount              INTEGER,
    discount_amount_currency     TEXT REFERENCES currency (code),
    other_income_amount          INTEGER,
    other_income_amount_currency TEXT REFERENCES currency (code),
    payable_amount               INTEGER,
    payable_amount_currency      TEXT REFERENCES currency (code),
    paid_amount                  INTEGER,
    paid_amount_currency         TEXT REFERENCES currency (code),
    debt_amount                  INTEGER,
    debt_amount_currency         TEXT REFERENCES currency (code),
    source_sheet                 TEXT,
    source_row                   INTEGER,
    created_at                   TEXT NOT NULL,

    CHECK ((gross_amount IS NULL) = (gross_amount_currency IS NULL)),
    CHECK ((discount_amount IS NULL) = (discount_amount_currency IS NULL)),
    CHECK ((other_income_amount IS NULL) = (other_income_amount_currency IS NULL)),
    CHECK ((payable_amount IS NULL) = (payable_amount_currency IS NULL)),
    CHECK ((paid_amount IS NULL) = (paid_amount_currency IS NULL)),
    CHECK ((debt_amount IS NULL) = (debt_amount_currency IS NULL))
) STRICT;

-- Non-unique on purpose: UNIQUE (import_batch_id, invoice_code) is not enabled
-- until source samples confirm the invoice code is unique inside one import.
CREATE INDEX idx_invoice_batch_code  ON invoice (import_batch_id, invoice_code);
CREATE INDEX idx_invoice_source_file ON invoice (source_file_id);
CREATE INDEX idx_invoice_date        ON invoice (invoice_date);
CREATE INDEX idx_invoice_return_code ON invoice (return_code);

-- ---------------------------------------------------------------------------
-- invoice_line — one product/service line of an invoice.
--
-- `discount_percent` keeps the source string (e.g. "10") rather than a float.
-- The absolute per-unit discount lives in `unit_discount`; `net_unit_price`
-- is the post-discount unit price supplied by the export.
-- ---------------------------------------------------------------------------
CREATE TABLE invoice_line (
    id                        TEXT PRIMARY KEY,
    invoice_id                TEXT NOT NULL
                                   REFERENCES invoice (id) ON DELETE CASCADE,
    product_barcode           TEXT,
    product_code              TEXT,
    product_name              TEXT NOT NULL,
    category_name             TEXT,   -- Nhóm hàng
    brand_name                TEXT,   -- Thương hiệu
    unit_name                 TEXT,   -- Đơn vị tính
    line_note                 TEXT,   -- Ghi chú hàng hóa
    quantity                  TEXT NOT NULL CHECK (length(trim(quantity)) > 0),
    unit_price                INTEGER,
    unit_price_currency       TEXT REFERENCES currency (code),
    discount_percent          TEXT CHECK (discount_percent IS NULL
                                   OR length(trim(discount_percent)) > 0),
    unit_discount             INTEGER,
    unit_discount_currency    TEXT REFERENCES currency (code),
    net_unit_price            INTEGER,
    net_unit_price_currency   TEXT REFERENCES currency (code),
    line_total                INTEGER,
    line_total_currency       TEXT REFERENCES currency (code),
    source_sheet              TEXT,
    source_row                INTEGER,

    CHECK ((unit_price IS NULL) = (unit_price_currency IS NULL)),
    CHECK ((unit_discount IS NULL) = (unit_discount_currency IS NULL)),
    CHECK ((net_unit_price IS NULL) = (net_unit_price_currency IS NULL)),
    CHECK ((line_total IS NULL) = (line_total_currency IS NULL))
) STRICT;

CREATE INDEX idx_invoice_line_invoice ON invoice_line (invoice_id);
CREATE INDEX idx_invoice_line_product ON invoice_line (product_code);

-- ---------------------------------------------------------------------------
-- payment — only rows the source actually provides.
--
-- KiotViet's invoice export exposes per-invoice method totals
-- (Tiền mặt / Thẻ / Ví / Chuyển khoản); each becomes one payment row.
-- Never infer installments or split a total the source did not split.
-- ---------------------------------------------------------------------------
CREATE TABLE payment (
    id              TEXT PRIMARY KEY,
    invoice_id      TEXT NOT NULL
                         REFERENCES invoice (id) ON DELETE CASCADE,
    payment_method  TEXT NOT NULL
                         CHECK (payment_method IN (
                             'CASH', 'CARD', 'WALLET', 'TRANSFER', 'OTHER'
                         )),
    amount          INTEGER NOT NULL,
    amount_currency TEXT NOT NULL REFERENCES currency (code),
    paid_at         TEXT,
    source_sheet    TEXT,
    source_row      INTEGER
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
