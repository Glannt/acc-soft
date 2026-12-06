-- 0008 — standard returns export and short codes of the source files
-- (owner, 05/12/2026).
--
-- 1. mapping_profile gets a fifth kind, SOURCE_CODES: the short code the app
--    writes for each kind of source file (BC = báo cáo cuối ngày, HDCT = hóa
--    đơn chi tiết, HDTH = hóa đơn trả hàng). The user may change them; every
--    save is a new version like the other profiles. Presentation only.
--    SQLite cannot change a CHECK constraint in place, so the table is rebuilt
--    with every row copied unchanged, then its append-only triggers again.
-- 2. RETURN_DETAIL version 2: the columns of the owner's standard export
--    "DanhSachChiTietTraHang" (40 columns, one row per returned product).
--    Added only when the ledger still has the built-in version 1, so a mapping
--    the user saved is never replaced.

CREATE TABLE mapping_profile_0008 (
    kind            TEXT NOT NULL
                         CHECK (kind IN (
                             'DAILY_SUMMARY', 'INVOICE_DETAIL', 'RECONCILE', 'RETURN_DETAIL',
                             'SOURCE_CODES'
                         )),
    version         INTEGER NOT NULL CHECK (version >= 1),
    definition_json TEXT NOT NULL
                         CHECK (json_valid(definition_json)
                                AND json_type(definition_json) = 'object'),
    note            TEXT,
    created_at      TEXT NOT NULL,
    PRIMARY KEY (kind, version)
) STRICT;

INSERT INTO mapping_profile_0008 (kind, version, definition_json, note, created_at)
SELECT kind, version, definition_json, note, created_at FROM mapping_profile;

DROP TABLE mapping_profile;
ALTER TABLE mapping_profile_0008 RENAME TO mapping_profile;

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

INSERT INTO mapping_profile (kind, version, definition_json, note, created_at)
VALUES (
    'SOURCE_CODES', 1, '{
  "codes": {
    "DAILY_SUMMARY": "BC",
    "INVOICE_DETAIL": "HDCT",
    "RETURN_DETAIL": "HDTH"
  }
}',
    'Mặc định: BC báo cáo cuối ngày, HDCT hóa đơn chi tiết, HDTH hóa đơn trả hàng',
    strftime('%Y-%m-%dT%H:%M:%f+07:00', 'now', '+7 hours')
);

INSERT INTO mapping_profile (kind, version, definition_json, note, created_at)
SELECT
    'RETURN_DETAIL', 2, '{
  "fields": {
    "adjustment_number": "Mã số HĐDC",
    "adjustment_status": "Trạng thái HĐDC",
    "branch_name": "Chi nhánh",
    "brand_name": "Thương hiệu",
    "card": "Thẻ",
    "cash": "Tiền mặt",
    "created_at": "Thời gian tạo",
    "creator_name": "Người tạo",
    "customer_code": "Mã khách hàng",
    "customer_name": "Tên khách hàng",
    "discount_amount": "Giảm giá phiếu trả",
    "discount_percent": "Giảm giá %",
    "gross_amount": "Tổng tiền hàng trả",
    "invoice_code": "Mã hóa đơn",
    "line_note": "Ghi chú hàng hóa",
    "net_amount": "Tổng sau giảm giá",
    "note": "Ghi chú",
    "other_income_refund": "Thu khác hoàn lại",
    "paid_to_customer": "Đã trả khách",
    "payable_to_customer": "Cần trả khách",
    "points": "Điểm",
    "product_barcode": "Mã vạch",
    "product_code": "Mã hàng",
    "product_name": "Tên hàng",
    "quantity": "Số lượng",
    "receiver_name": "Người nhận trả",
    "restock_price": "Giá nhập lại",
    "return_code": "Mã trả hàng",
    "return_fee": "Phí trả hàng",
    "return_time": "Thời gian",
    "return_waybill": "Mã vận đơn trả",
    "sale_price": "Giá bán",
    "sale_waybill": "Mã vận đơn bán",
    "sales_channel": "Kênh bán",
    "seller_name": "Người bán",
    "status": "Trạng thái",
    "transfer": "Chuyển khoản",
    "unit_discount": "Giảm giá",
    "unit_name": "ĐVT",
    "wallet": "Ví"
  }
}',
    'Theo tệp trả hàng chuẩn của chủ dự án (05/12/2026): 40 cột, mỗi dòng một sản phẩm',
    strftime('%Y-%m-%dT%H:%M:%f+07:00', 'now', '+7 hours')
WHERE (SELECT MAX(version) FROM mapping_profile WHERE kind = 'RETURN_DETAIL') = 1;
