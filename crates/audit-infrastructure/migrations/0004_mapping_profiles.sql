-- 0004 — versioned source profiles and comparison pairs (WF-003,
-- DATA-001/006).
--
-- mapping_profile keeps every version of:
--   DAILY_SUMMARY   where each field of the end-of-day report is read
--                   (column letters + header labels that must sit at a cell),
--   INVOICE_DETAIL  which header label of the invoice-detail export holds
--                   each field,
--   RECONCILE       which end-of-day field is compared with which
--                   invoice-detail field (built-in: CR-001 BC02–BC05).
-- Rows are append-only like sale_keyword_set: the newest version is active,
-- an old version is restored by saving it again.
--
-- Version 1 of each kind is the built-in mapping verified on the 3.12.26
-- exports. Tests assert it is identical to the Rust defaults.

CREATE TABLE mapping_profile (
    kind            TEXT NOT NULL
                         CHECK (kind IN ('DAILY_SUMMARY', 'INVOICE_DETAIL', 'RECONCILE')),
    version         INTEGER NOT NULL CHECK (version >= 1),
    definition_json TEXT NOT NULL
                         CHECK (json_valid(definition_json)
                                AND json_type(definition_json) = 'object'),
    note            TEXT,
    created_at      TEXT NOT NULL,
    PRIMARY KEY (kind, version)
) STRICT;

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
VALUES
    ('DAILY_SUMMARY', 1, '{
  "header_label": "Mã chứng từ",
  "code_column": "B",
  "columns": [
    {
      "field": "gross",
      "column": "M",
      "header": {
        "label": "Tổng tiền hàng",
        "column": "L"
      }
    },
    {
      "field": "discount",
      "column": "N",
      "header": {
        "label": "Giảm giá",
        "column": "N"
      }
    },
    {
      "field": "net_revenue",
      "column": "P",
      "header": {
        "label": "Doanh thu",
        "column": "P"
      }
    },
    {
      "field": "other_income",
      "column": "Q",
      "header": {
        "label": "Thu khác",
        "column": "Q"
      }
    },
    {
      "field": "vat",
      "column": "R",
      "header": {
        "label": "VAT",
        "column": "R"
      }
    },
    {
      "field": "rounding",
      "column": "S",
      "header": {
        "label": "Làm tròn",
        "column": "S"
      }
    },
    {
      "field": "return_fee",
      "column": "T",
      "header": {
        "label": "Phí trả hàng",
        "column": "T"
      }
    },
    {
      "field": "paid",
      "column": "U",
      "header": {
        "label": "Thực thu",
        "column": "U"
      }
    },
    {
      "field": "debt",
      "column": "V",
      "header": {
        "label": "Ghi nợ",
        "column": "W"
      }
    },
    {
      "field": "quantity_detail",
      "column": "K",
      "header": {
        "label": "SL",
        "column": "J"
      }
    },
    {
      "field": "quantity_aggregate",
      "column": "H"
    },
    {
      "field": "quantity_aggregate",
      "column": "I"
    }
  ]
}',
     'Mặc định: bố cục đã kiểm chứng trên tệp 3.12.26',
     strftime('%Y-%m-%dT%H:%M:%f+07:00', 'now', '+7 hours')),
    ('INVOICE_DETAIL', 1, '{
  "fields": {
    "brand_name": "Thương hiệu",
    "card": "Thẻ",
    "cash": "Tiền mặt",
    "category_name": "Nhóm hàng",
    "created_at": "Thời gian tạo",
    "creator_name": "Người tạo",
    "customer_code": "Mã khách hàng",
    "customer_name": "Tên khách hàng",
    "discount_amount": "Giảm giá hóa đơn",
    "discount_percent": "Giảm giá %",
    "gross_amount": "Tổng tiền hàng",
    "invoice_code": "Mã hóa đơn",
    "invoice_time": "Thời gian",
    "line_note": "Ghi chú hàng hóa",
    "line_total": "Thành tiền",
    "net_unit_price": "Giá bán",
    "note": "Ghi chú",
    "other_income_amount": "Thu khác",
    "paid_amount": "Khách đã trả",
    "payable_amount": "Khách cần trả",
    "price_list": "Bảng giá",
    "product_barcode": "Mã vạch",
    "product_code": "Mã hàng",
    "product_name": "Tên hàng",
    "quantity": "Số lượng",
    "return_code": "Mã trả hàng",
    "seller_name": "Người bán",
    "status": "Trạng thái",
    "transfer": "Chuyển khoản",
    "unit_discount": "Giảm giá",
    "unit_name": "ĐVT",
    "unit_price": "Đơn giá",
    "updated_at": "Ngày cập nhật",
    "wallet": "Ví"
  }
}',
     'Mặc định: tiêu đề cột chuẩn của KiotViet',
     strftime('%Y-%m-%dT%H:%M:%f+07:00', 'now', '+7 hours')),
    ('RECONCILE', 1, '{
  "pairs": [
    {
      "code": "BC02",
      "label": "Tổng tiền hàng",
      "enabled": true,
      "report": [
        {
          "field": "gross",
          "negate": false
        }
      ],
      "detail": "gross"
    },
    {
      "code": "BC03",
      "label": "Giảm giá hóa đơn",
      "enabled": true,
      "report": [
        {
          "field": "discount",
          "negate": true
        }
      ],
      "detail": "discount"
    },
    {
      "code": "BC04",
      "label": "Khách cần trả (Doanh thu + Thu khác)",
      "enabled": true,
      "report": [
        {
          "field": "net_revenue",
          "negate": false
        },
        {
          "field": "other_income",
          "negate": false
        }
      ],
      "detail": "payable"
    },
    {
      "code": "BC05",
      "label": "Thực thu / Khách đã trả",
      "enabled": true,
      "report": [
        {
          "field": "paid",
          "negate": false
        }
      ],
      "detail": "paid"
    }
  ]
}',
     'Mặc định: CR-001 BC02–BC05',
     strftime('%Y-%m-%dT%H:%M:%f+07:00', 'now', '+7 hours'));

-- Which profile version read each source file (NULL: imported before 0004,
-- i.e. with the built-in mapping).
ALTER TABLE source_file ADD COLUMN profile_version INTEGER;

-- Which comparison pairs an audit run used.
ALTER TABLE audit_run ADD COLUMN reconcile_profile_version INTEGER;
