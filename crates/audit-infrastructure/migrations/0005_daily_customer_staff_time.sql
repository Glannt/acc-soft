-- 0005 — customer, staff and document time of end-of-day document rows;
-- mapping of the returns export.
--
-- RT01 (the end-of-day report checks itself: a return must have a sale of
-- the same customer and staff whose goods total cancels it) needs columns
-- C (Khách hàng), D (Nhân viên) and H (Thời gian) of document rows.
-- Customer and staff names are customer data: stored, never logged.

ALTER TABLE daily_summary ADD COLUMN customer_name TEXT;
ALTER TABLE daily_summary ADD COLUMN staff_name TEXT;
-- YYYY-MM-DDTHH:MM:SS+07:00
ALTER TABLE daily_summary ADD COLUMN document_time TEXT;

-- New version of the active end-of-day profile with the three columns
-- appended. Appending to the newest version (not replacing it with the
-- built-in one) keeps any mapping the user already saved.
INSERT INTO mapping_profile (kind, version, definition_json, note, created_at)
SELECT 'DAILY_SUMMARY',
       version + 1,
       json_insert(
           definition_json,
           '$.columns[#]', json('{"field":"customer","column":"C","header":{"label":"Khách hàng","column":"C"}}'),
           '$.columns[#]', json('{"field":"staff","column":"D","header":{"label":"Nhân viên","column":"D"}}'),
           '$.columns[#]', json('{"field":"document_time","column":"H","header":{"label":"Thời gian","column":"G"}}')
       ),
       'Thêm cột Khách hàng, Nhân viên, Thời gian chứng từ (đối chiếu đơn bán – đơn trả)',
       strftime('%Y-%m-%dT%H:%M:%f+07:00', 'now', '+7 hours')
FROM mapping_profile
WHERE kind = 'DAILY_SUMMARY'
  AND NOT EXISTS (
      SELECT 1 FROM json_each(definition_json, '$.columns')
      WHERE json_extract(value, '$.field') = 'customer'
  )
ORDER BY version DESC
LIMIT 1;

-- Returns export (WF-060): a fourth profile kind. SQLite cannot change a
-- CHECK constraint in place, so mapping_profile is rebuilt with every row
-- copied unchanged (versions, notes and times kept), then its append-only
-- triggers are created again.
CREATE TABLE mapping_profile_0005 (
    kind            TEXT NOT NULL
                         CHECK (kind IN (
                             'DAILY_SUMMARY', 'INVOICE_DETAIL', 'RECONCILE', 'RETURN_DETAIL'
                         )),
    version         INTEGER NOT NULL CHECK (version >= 1),
    definition_json TEXT NOT NULL
                         CHECK (json_valid(definition_json)
                                AND json_type(definition_json) = 'object'),
    note            TEXT,
    created_at      TEXT NOT NULL,
    PRIMARY KEY (kind, version)
) STRICT;

INSERT INTO mapping_profile_0005 (kind, version, definition_json, note, created_at)
SELECT kind, version, definition_json, note, created_at FROM mapping_profile;

DROP TABLE mapping_profile;
ALTER TABLE mapping_profile_0005 RENAME TO mapping_profile;

CREATE TRIGGER mapping_profile_no_update
BEFORE UPDATE ON mapping_profile
BEGIN
    SELECT RAISE(ABORT, 'mapping_profile is append-only');
END;

CREATE TRIGGER mapping_profile_no_delete
BEFORE DELETE ON mapping_profile
BEGIN
    SELECT RAISE(ABORT, 'mapping_profile is append-only');
END;

-- Every column the owner exports from KiotViet (04/12/2026), to be trimmed
-- later. Only the header check uses it until a real sample arrives (WF-Q1).
INSERT INTO mapping_profile (kind, version, definition_json, note, created_at)
VALUES (
    'RETURN_DETAIL', 1, '{
  "fields": {
    "branch_name": "Chi nhánh",
    "created_at": "Thời gian tạo",
    "creator_name": "Người tạo",
    "customer_code": "Mã KH",
    "customer_name": "Khách hàng",
    "delivery_status": "Trạng thái giao hàng",
    "discount_amount": "Giảm giá",
    "gross_amount": "Tổng tiền hàng",
    "invoice_code": "Mã hóa đơn",
    "net_amount": "Tổng sau giảm giá",
    "note": "Ghi chú",
    "other_income_refund": "Thu khác hoàn lại",
    "paid_to_customer": "Đã trả khách",
    "payable_to_customer": "Cần trả khách",
    "receiver_name": "Người nhận trả",
    "return_code": "Mã trả hàng",
    "return_fee": "Phí trả hàng",
    "return_time": "Thời gian",
    "return_waybill": "Mã vận đơn trả",
    "sale_waybill": "Mã vận đơn bán",
    "sales_channel": "Kênh bán",
    "seller_name": "Người bán",
    "status": "Trạng thái",
    "tax_refund": "Giảm thuế hoàn lại"
  }
}',
    'Mặc định: mọi cột của danh sách trả hàng KiotViet',
    strftime('%Y-%m-%dT%H:%M:%f+07:00', 'now', '+7 hours')
);
