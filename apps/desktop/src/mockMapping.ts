// Built-in mapping (version 1) and catalog for the browser preview. Mirrors
// the Rust defaults (`profile.rs`, `reconcile_profile.rs`); the desktop app
// always reads the real ones from SQLite.

import type { DailyProfile, InvoiceProfile, MappingCatalog, ReconcileProfile } from "./types";

export const defaultDaily: DailyProfile = {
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
};

export const defaultInvoice: InvoiceProfile = {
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
};

export const defaultReconcile: ReconcileProfile = {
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
};

export const mappingCatalog: MappingCatalog = {
  "dailyFields": [
    {
      "key": "gross",
      "label": "Tổng tiền hàng",
      "required": true,
      "level": ""
    },
    {
      "key": "discount",
      "label": "Giảm giá",
      "required": true,
      "level": ""
    },
    {
      "key": "net_revenue",
      "label": "Doanh thu",
      "required": true,
      "level": ""
    },
    {
      "key": "other_income",
      "label": "Thu khác",
      "required": true,
      "level": ""
    },
    {
      "key": "vat",
      "label": "VAT",
      "required": false,
      "level": ""
    },
    {
      "key": "rounding",
      "label": "Làm tròn",
      "required": false,
      "level": ""
    },
    {
      "key": "return_fee",
      "label": "Phí trả hàng",
      "required": false,
      "level": ""
    },
    {
      "key": "paid",
      "label": "Thực thu",
      "required": true,
      "level": ""
    },
    {
      "key": "debt",
      "label": "Ghi nợ",
      "required": false,
      "level": ""
    },
    {
      "key": "quantity_detail",
      "label": "SL (dòng chứng từ)",
      "required": false,
      "level": ""
    },
    {
      "key": "quantity_aggregate",
      "label": "SL (dòng tổng)",
      "required": false,
      "level": ""
    }
  ],
  "invoiceFields": [
    {
      "key": "invoice_code",
      "label": "Mã hóa đơn",
      "required": true,
      "level": "invoice"
    },
    {
      "key": "invoice_time",
      "label": "Thời gian",
      "required": true,
      "level": "invoice"
    },
    {
      "key": "created_at",
      "label": "Thời gian tạo",
      "required": false,
      "level": "invoice"
    },
    {
      "key": "updated_at",
      "label": "Ngày cập nhật",
      "required": false,
      "level": "invoice"
    },
    {
      "key": "return_code",
      "label": "Mã trả hàng",
      "required": false,
      "level": "invoice"
    },
    {
      "key": "customer_code",
      "label": "Mã khách hàng",
      "required": false,
      "level": "invoice"
    },
    {
      "key": "customer_name",
      "label": "Tên khách hàng",
      "required": false,
      "level": "invoice"
    },
    {
      "key": "price_list",
      "label": "Bảng giá",
      "required": false,
      "level": "invoice"
    },
    {
      "key": "seller_name",
      "label": "Người bán",
      "required": false,
      "level": "invoice"
    },
    {
      "key": "creator_name",
      "label": "Người tạo",
      "required": false,
      "level": "invoice"
    },
    {
      "key": "note",
      "label": "Ghi chú",
      "required": false,
      "level": "invoice"
    },
    {
      "key": "status",
      "label": "Trạng thái",
      "required": false,
      "level": "invoice"
    },
    {
      "key": "gross_amount",
      "label": "Tổng tiền hàng",
      "required": false,
      "level": "invoice"
    },
    {
      "key": "discount_amount",
      "label": "Giảm giá hóa đơn",
      "required": false,
      "level": "invoice"
    },
    {
      "key": "other_income_amount",
      "label": "Thu khác",
      "required": false,
      "level": "invoice"
    },
    {
      "key": "payable_amount",
      "label": "Khách cần trả",
      "required": false,
      "level": "invoice"
    },
    {
      "key": "paid_amount",
      "label": "Khách đã trả",
      "required": false,
      "level": "invoice"
    },
    {
      "key": "cash",
      "label": "Tiền mặt",
      "required": false,
      "level": "invoice"
    },
    {
      "key": "card",
      "label": "Thẻ",
      "required": false,
      "level": "invoice"
    },
    {
      "key": "wallet",
      "label": "Ví",
      "required": false,
      "level": "invoice"
    },
    {
      "key": "transfer",
      "label": "Chuyển khoản",
      "required": false,
      "level": "invoice"
    },
    {
      "key": "product_barcode",
      "label": "Mã vạch",
      "required": false,
      "level": "line"
    },
    {
      "key": "product_code",
      "label": "Mã hàng",
      "required": false,
      "level": "line"
    },
    {
      "key": "product_name",
      "label": "Tên hàng",
      "required": true,
      "level": "line"
    },
    {
      "key": "category_name",
      "label": "Nhóm hàng",
      "required": false,
      "level": "line"
    },
    {
      "key": "brand_name",
      "label": "Thương hiệu",
      "required": false,
      "level": "line"
    },
    {
      "key": "unit_name",
      "label": "ĐVT",
      "required": false,
      "level": "line"
    },
    {
      "key": "line_note",
      "label": "Ghi chú hàng hóa",
      "required": false,
      "level": "line"
    },
    {
      "key": "quantity",
      "label": "Số lượng",
      "required": true,
      "level": "line"
    },
    {
      "key": "unit_price",
      "label": "Đơn giá",
      "required": false,
      "level": "line"
    },
    {
      "key": "discount_percent",
      "label": "Giảm giá %",
      "required": false,
      "level": "line"
    },
    {
      "key": "unit_discount",
      "label": "Giảm giá",
      "required": false,
      "level": "line"
    },
    {
      "key": "net_unit_price",
      "label": "Giá bán",
      "required": false,
      "level": "line"
    },
    {
      "key": "line_total",
      "label": "Thành tiền",
      "required": false,
      "level": "line"
    }
  ],
  "reportFields": [
    {
      "key": "gross",
      "label": "Tổng tiền hàng",
      "required": false,
      "level": ""
    },
    {
      "key": "discount",
      "label": "Giảm giá",
      "required": false,
      "level": ""
    },
    {
      "key": "net_revenue",
      "label": "Doanh thu",
      "required": false,
      "level": ""
    },
    {
      "key": "other_income",
      "label": "Thu khác",
      "required": false,
      "level": ""
    },
    {
      "key": "vat",
      "label": "VAT",
      "required": false,
      "level": ""
    },
    {
      "key": "rounding",
      "label": "Làm tròn",
      "required": false,
      "level": ""
    },
    {
      "key": "return_fee",
      "label": "Phí trả hàng",
      "required": false,
      "level": ""
    },
    {
      "key": "paid",
      "label": "Thực thu",
      "required": false,
      "level": ""
    },
    {
      "key": "debt",
      "label": "Ghi nợ",
      "required": false,
      "level": ""
    }
  ],
  "detailFields": [
    {
      "key": "gross",
      "label": "Tổng tiền hàng",
      "required": false,
      "level": ""
    },
    {
      "key": "discount",
      "label": "Giảm giá hóa đơn",
      "required": false,
      "level": ""
    },
    {
      "key": "other_income",
      "label": "Thu khác",
      "required": false,
      "level": ""
    },
    {
      "key": "payable",
      "label": "Khách cần trả",
      "required": false,
      "level": ""
    },
    {
      "key": "paid",
      "label": "Khách đã trả",
      "required": false,
      "level": ""
    },
    {
      "key": "debt",
      "label": "Còn nợ (cần trả − đã trả)",
      "required": false,
      "level": ""
    }
  ],
  "reservedCodes": [
    "BC01",
    "DG01",
    "DG06"
  ],
  "maxPairs": 20
};
