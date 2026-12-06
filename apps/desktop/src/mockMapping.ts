// Built-in mapping and catalog for the browser preview, generated from the
// Rust defaults (`profile.rs`, `reconcile_profile.rs`). The desktop app always
// reads the real ones from SQLite.

import type {
  DailyProfile,
  InvoiceProfile,
  MappingCatalog,
  ReconcileProfile,
  ReturnProfile,
} from "./types";

export const defaultDaily: DailyProfile = {
  "code_column": "B",
  "columns": [
    {
      "column": "M",
      "field": "gross",
      "header": {
        "column": "L",
        "label": "Tổng tiền hàng"
      }
    },
    {
      "column": "N",
      "field": "discount",
      "header": {
        "column": "N",
        "label": "Giảm giá"
      }
    },
    {
      "column": "P",
      "field": "net_revenue",
      "header": {
        "column": "P",
        "label": "Doanh thu"
      }
    },
    {
      "column": "Q",
      "field": "other_income",
      "header": {
        "column": "Q",
        "label": "Thu khác"
      }
    },
    {
      "column": "R",
      "field": "vat",
      "header": {
        "column": "R",
        "label": "VAT"
      }
    },
    {
      "column": "S",
      "field": "rounding",
      "header": {
        "column": "S",
        "label": "Làm tròn"
      }
    },
    {
      "column": "T",
      "field": "return_fee",
      "header": {
        "column": "T",
        "label": "Phí trả hàng"
      }
    },
    {
      "column": "U",
      "field": "paid",
      "header": {
        "column": "U",
        "label": "Thực thu"
      }
    },
    {
      "column": "V",
      "field": "debt",
      "header": {
        "column": "W",
        "label": "Ghi nợ"
      }
    },
    {
      "column": "K",
      "field": "quantity_detail",
      "header": {
        "column": "J",
        "label": "SL"
      }
    },
    {
      "column": "H",
      "field": "quantity_aggregate"
    },
    {
      "column": "I",
      "field": "quantity_aggregate"
    },
    {
      "column": "C",
      "field": "customer",
      "header": {
        "column": "C",
        "label": "Khách hàng"
      }
    },
    {
      "column": "D",
      "field": "staff",
      "header": {
        "column": "D",
        "label": "Nhân viên"
      }
    },
    {
      "column": "H",
      "field": "document_time",
      "header": {
        "column": "G",
        "label": "Thời gian"
      }
    }
  ],
  "header_label": "Mã chứng từ"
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
      "detail": "gross",
      "enabled": true,
      "label": "Tổng tiền hàng",
      "report": [
        {
          "field": "gross",
          "negate": false
        }
      ]
    },
    {
      "code": "BC03",
      "detail": "discount",
      "enabled": true,
      "label": "Giảm giá hóa đơn",
      "report": [
        {
          "field": "discount",
          "negate": true
        }
      ]
    },
    {
      "code": "BC04",
      "detail": "payable",
      "enabled": true,
      "label": "Khách cần trả (Doanh thu + Thu khác)",
      "report": [
        {
          "field": "net_revenue",
          "negate": false
        },
        {
          "field": "other_income",
          "negate": false
        }
      ]
    },
    {
      "code": "BC05",
      "detail": "paid",
      "enabled": true,
      "label": "Thực thu / Khách đã trả",
      "report": [
        {
          "field": "paid",
          "negate": false
        }
      ]
    }
  ],
  "return_pairing": {
    "enabled": true,
    "match_customer": true,
    "match_staff": true,
    "return": [
      {
        "field": "gross",
        "negate": false
      }
    ],
    "sale": [
      {
        "field": "gross",
        "negate": false
      }
    ]
  }
};

export const defaultReturns: ReturnProfile = {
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
};

export const mappingCatalog: MappingCatalog = {
  "dailyFields": [
    {
      "description": "Tiền hàng trước giảm giá.",
      "key": "gross",
      "label": "Tổng tiền hàng",
      "level": "",
      "required": true
    },
    {
      "description": "Giảm giá trên tổng hóa đơn (số âm).",
      "key": "discount",
      "label": "Giảm giá",
      "level": "",
      "required": true
    },
    {
      "description": "Tiền hàng sau giảm giá.",
      "key": "net_revenue",
      "label": "Doanh thu",
      "level": "",
      "required": true
    },
    {
      "description": "Phụ thu, thường là phí ship.",
      "key": "other_income",
      "label": "Thu khác",
      "level": "",
      "required": true
    },
    {
      "description": "Thuế VAT.",
      "key": "vat",
      "label": "VAT",
      "level": "",
      "required": false
    },
    {
      "description": "Số tiền làm tròn.",
      "key": "rounding",
      "label": "Làm tròn",
      "level": "",
      "required": false
    },
    {
      "description": "Phí trả hàng.",
      "key": "return_fee",
      "label": "Phí trả hàng",
      "level": "",
      "required": false
    },
    {
      "description": "Tiền khách đã thực trả.",
      "key": "paid",
      "label": "Thực thu",
      "level": "",
      "required": true
    },
    {
      "description": "Tiền còn nợ.",
      "key": "debt",
      "label": "Ghi nợ",
      "level": "",
      "required": false
    },
    {
      "description": "Số lượng trên dòng của từng hóa đơn / đơn trả.",
      "key": "quantity_detail",
      "label": "SL (dòng chứng từ)",
      "level": "",
      "required": false
    },
    {
      "description": "Số lượng trên dòng tổng (vd. “Hóa đơn: 301”). Có thể khai nhiều cột, ô có số đầu tiên được dùng.",
      "key": "quantity_aggregate",
      "label": "SL (dòng tổng)",
      "level": "",
      "required": false
    },
    {
      "description": "Tên khách hàng của hóa đơn / đơn trả (để ghép đơn bán với đơn trả).",
      "key": "customer",
      "label": "Khách hàng",
      "level": "",
      "required": false
    },
    {
      "description": "Nhân viên ra đơn (để ghép đơn bán với đơn trả).",
      "key": "staff",
      "label": "Nhân viên",
      "level": "",
      "required": false
    },
    {
      "description": "Giờ của hóa đơn / đơn trả. Cùng cột với số lượng dòng tổng: dòng hóa đơn chứa giờ, dòng tổng chứa số lượng.",
      "key": "document_time",
      "label": "Thời gian chứng từ",
      "level": "",
      "required": false
    }
  ],
  "detailFields": [
    {
      "description": "Cột “Tổng tiền hàng”: tiền hàng của hóa đơn trước giảm giá.",
      "key": "gross",
      "label": "Tổng tiền hàng",
      "level": "",
      "required": false
    },
    {
      "description": "Cột “Giảm giá hóa đơn”: giảm trên tổng hóa đơn, ghi số dương.",
      "key": "discount",
      "label": "Giảm giá hóa đơn",
      "level": "",
      "required": false
    },
    {
      "description": "Cột “Thu khác”: phụ thu, thường là phí ship.",
      "key": "other_income",
      "label": "Thu khác",
      "level": "",
      "required": false
    },
    {
      "description": "Cột “Khách cần trả”: tiền hàng − giảm giá + thu khác.",
      "key": "payable",
      "label": "Khách cần trả",
      "level": "",
      "required": false
    },
    {
      "description": "Cột “Khách đã trả”: tiền khách đã trả.",
      "key": "paid",
      "label": "Khách đã trả",
      "level": "",
      "required": false
    },
    {
      "description": "Khách cần trả − Khách đã trả: phần khách còn nợ.",
      "key": "debt",
      "label": "Còn nợ (cần trả − đã trả)",
      "level": "",
      "required": false
    }
  ],
  "invoiceFields": [
    {
      "description": "",
      "key": "invoice_code",
      "label": "Mã hóa đơn",
      "level": "invoice",
      "required": true
    },
    {
      "description": "",
      "key": "invoice_time",
      "label": "Thời gian",
      "level": "invoice",
      "required": true
    },
    {
      "description": "",
      "key": "created_at",
      "label": "Thời gian tạo",
      "level": "invoice",
      "required": false
    },
    {
      "description": "",
      "key": "updated_at",
      "label": "Ngày cập nhật",
      "level": "invoice",
      "required": false
    },
    {
      "description": "",
      "key": "return_code",
      "label": "Mã trả hàng",
      "level": "invoice",
      "required": false
    },
    {
      "description": "",
      "key": "customer_code",
      "label": "Mã khách hàng",
      "level": "invoice",
      "required": false
    },
    {
      "description": "",
      "key": "customer_name",
      "label": "Tên khách hàng",
      "level": "invoice",
      "required": false
    },
    {
      "description": "",
      "key": "price_list",
      "label": "Bảng giá",
      "level": "invoice",
      "required": false
    },
    {
      "description": "",
      "key": "seller_name",
      "label": "Người bán",
      "level": "invoice",
      "required": false
    },
    {
      "description": "",
      "key": "creator_name",
      "label": "Người tạo",
      "level": "invoice",
      "required": false
    },
    {
      "description": "",
      "key": "note",
      "label": "Ghi chú",
      "level": "invoice",
      "required": false
    },
    {
      "description": "",
      "key": "status",
      "label": "Trạng thái",
      "level": "invoice",
      "required": false
    },
    {
      "description": "",
      "key": "gross_amount",
      "label": "Tổng tiền hàng",
      "level": "invoice",
      "required": false
    },
    {
      "description": "",
      "key": "discount_amount",
      "label": "Giảm giá hóa đơn",
      "level": "invoice",
      "required": false
    },
    {
      "description": "",
      "key": "other_income_amount",
      "label": "Thu khác",
      "level": "invoice",
      "required": false
    },
    {
      "description": "",
      "key": "payable_amount",
      "label": "Khách cần trả",
      "level": "invoice",
      "required": false
    },
    {
      "description": "",
      "key": "paid_amount",
      "label": "Khách đã trả",
      "level": "invoice",
      "required": false
    },
    {
      "description": "",
      "key": "cash",
      "label": "Tiền mặt",
      "level": "invoice",
      "required": false
    },
    {
      "description": "",
      "key": "card",
      "label": "Thẻ",
      "level": "invoice",
      "required": false
    },
    {
      "description": "",
      "key": "wallet",
      "label": "Ví",
      "level": "invoice",
      "required": false
    },
    {
      "description": "",
      "key": "transfer",
      "label": "Chuyển khoản",
      "level": "invoice",
      "required": false
    },
    {
      "description": "",
      "key": "product_barcode",
      "label": "Mã vạch",
      "level": "line",
      "required": false
    },
    {
      "description": "",
      "key": "product_code",
      "label": "Mã hàng",
      "level": "line",
      "required": false
    },
    {
      "description": "",
      "key": "product_name",
      "label": "Tên hàng",
      "level": "line",
      "required": true
    },
    {
      "description": "",
      "key": "category_name",
      "label": "Nhóm hàng",
      "level": "line",
      "required": false
    },
    {
      "description": "",
      "key": "brand_name",
      "label": "Thương hiệu",
      "level": "line",
      "required": false
    },
    {
      "description": "",
      "key": "unit_name",
      "label": "ĐVT",
      "level": "line",
      "required": false
    },
    {
      "description": "",
      "key": "line_note",
      "label": "Ghi chú hàng hóa",
      "level": "line",
      "required": false
    },
    {
      "description": "",
      "key": "quantity",
      "label": "Số lượng",
      "level": "line",
      "required": true
    },
    {
      "description": "",
      "key": "unit_price",
      "label": "Đơn giá",
      "level": "line",
      "required": false
    },
    {
      "description": "",
      "key": "discount_percent",
      "label": "Giảm giá %",
      "level": "line",
      "required": false
    },
    {
      "description": "",
      "key": "unit_discount",
      "label": "Giảm giá",
      "level": "line",
      "required": false
    },
    {
      "description": "",
      "key": "net_unit_price",
      "label": "Giá bán",
      "level": "line",
      "required": false
    },
    {
      "description": "",
      "key": "line_total",
      "label": "Thành tiền",
      "level": "line",
      "required": false
    }
  ],
  "maxPairs": 20,
  "reportFields": [
    {
      "description": "Tiền hàng của chứng từ trước khi trừ giảm giá. Đơn bán là số dương, đơn trả là số âm.",
      "key": "gross",
      "label": "Tổng tiền hàng",
      "level": "",
      "required": false
    },
    {
      "description": "Giảm giá trên tổng hóa đơn. Báo cáo ghi số âm (vd. −30.600); muốn so với số dương thì chọn “đổi dấu”.",
      "key": "discount",
      "label": "Giảm giá",
      "level": "",
      "required": false
    },
    {
      "description": "Tiền hàng sau giảm giá (= Tổng tiền hàng + Giảm giá).",
      "key": "net_revenue",
      "label": "Doanh thu",
      "level": "",
      "required": false
    },
    {
      "description": "Phụ thu ngoài tiền hàng, thường là phí ship.",
      "key": "other_income",
      "label": "Thu khác",
      "level": "",
      "required": false
    },
    {
      "description": "Thuế VAT của chứng từ.",
      "key": "vat",
      "label": "VAT",
      "level": "",
      "required": false
    },
    {
      "description": "Số tiền làm tròn.",
      "key": "rounding",
      "label": "Làm tròn",
      "level": "",
      "required": false
    },
    {
      "description": "Phí khách chịu khi trả hàng.",
      "key": "return_fee",
      "label": "Phí trả hàng",
      "level": "",
      "required": false
    },
    {
      "description": "Tiền khách đã thực trả trong ngày (tiền mặt, chuyển khoản, ví…).",
      "key": "paid",
      "label": "Thực thu",
      "level": "",
      "required": false
    },
    {
      "description": "Phần khách còn nợ / cửa hàng còn nợ khách (số âm ở đơn trả).",
      "key": "debt",
      "label": "Ghi nợ",
      "level": "",
      "required": false
    }
  ],
  "sourceKinds": [
    { "kind": "DAILY_SUMMARY", "defaultCode": "BC", "name": "Báo cáo cuối ngày" },
    { "kind": "INVOICE_DETAIL", "defaultCode": "HDCT", "name": "Hóa đơn chi tiết" },
    { "kind": "RETURN_DETAIL", "defaultCode": "HDTH", "name": "Hóa đơn trả hàng" }
  ],
  "reservedCodes": [
    "BC01",
    "DG01",
    "DG06",
    "RT01"
  ],
  "returnFields": [
    {
      "description": "",
      "key": "branch_name",
      "label": "Chi nhánh",
      "level": "invoice",
      "required": false
    },
    {
      "description": "",
      "key": "return_code",
      "label": "Mã trả hàng",
      "level": "invoice",
      "required": true
    },
    {
      "description": "",
      "key": "return_time",
      "label": "Thời gian",
      "level": "invoice",
      "required": true
    },
    {
      "description": "",
      "key": "created_at",
      "label": "Thời gian tạo",
      "level": "invoice",
      "required": false
    },
    {
      "description": "",
      "key": "invoice_code",
      "label": "Mã hóa đơn",
      "level": "invoice",
      "required": false
    },
    {
      "description": "",
      "key": "sale_waybill",
      "label": "Mã vận đơn bán",
      "level": "invoice",
      "required": false
    },
    {
      "description": "",
      "key": "return_waybill",
      "label": "Mã vận đơn trả",
      "level": "invoice",
      "required": false
    },
    {
      "description": "",
      "key": "seller_name",
      "label": "Người bán",
      "level": "invoice",
      "required": false
    },
    {
      "description": "",
      "key": "customer_code",
      "label": "Mã khách hàng",
      "level": "invoice",
      "required": false
    },
    {
      "description": "",
      "key": "customer_name",
      "label": "Tên khách hàng",
      "level": "invoice",
      "required": false
    },
    {
      "description": "",
      "key": "receiver_name",
      "label": "Người nhận trả",
      "level": "invoice",
      "required": false
    },
    {
      "description": "",
      "key": "sales_channel",
      "label": "Kênh bán",
      "level": "invoice",
      "required": false
    },
    {
      "description": "",
      "key": "creator_name",
      "label": "Người tạo",
      "level": "invoice",
      "required": false
    },
    {
      "description": "",
      "key": "note",
      "label": "Ghi chú",
      "level": "invoice",
      "required": false
    },
    {
      "description": "",
      "key": "gross_amount",
      "label": "Tổng tiền hàng trả",
      "level": "invoice",
      "required": false
    },
    {
      "description": "",
      "key": "discount_amount",
      "label": "Giảm giá phiếu trả",
      "level": "invoice",
      "required": false
    },
    {
      "description": "",
      "key": "net_amount",
      "label": "Tổng sau giảm giá",
      "level": "invoice",
      "required": false
    },
    {
      "description": "",
      "key": "other_income_refund",
      "label": "Thu khác hoàn lại",
      "level": "invoice",
      "required": false
    },
    {
      "description": "",
      "key": "return_fee",
      "label": "Phí trả hàng",
      "level": "invoice",
      "required": false
    },
    {
      "description": "",
      "key": "payable_to_customer",
      "label": "Cần trả khách",
      "level": "invoice",
      "required": false
    },
    {
      "description": "",
      "key": "paid_to_customer",
      "label": "Đã trả khách",
      "level": "invoice",
      "required": false
    },
    {
      "description": "",
      "key": "cash",
      "label": "Tiền mặt",
      "level": "invoice",
      "required": false
    },
    {
      "description": "",
      "key": "card",
      "label": "Thẻ",
      "level": "invoice",
      "required": false
    },
    {
      "description": "",
      "key": "transfer",
      "label": "Chuyển khoản",
      "level": "invoice",
      "required": false
    },
    {
      "description": "",
      "key": "wallet",
      "label": "Ví",
      "level": "invoice",
      "required": false
    },
    {
      "description": "",
      "key": "points",
      "label": "Điểm",
      "level": "invoice",
      "required": false
    },
    {
      "description": "",
      "key": "status",
      "label": "Trạng thái",
      "level": "invoice",
      "required": false
    },
    {
      "description": "",
      "key": "product_code",
      "label": "Mã hàng",
      "level": "line",
      "required": false
    },
    {
      "description": "",
      "key": "product_barcode",
      "label": "Mã vạch",
      "level": "line",
      "required": false
    },
    {
      "description": "",
      "key": "product_name",
      "label": "Tên hàng",
      "level": "line",
      "required": false
    },
    {
      "description": "",
      "key": "brand_name",
      "label": "Thương hiệu",
      "level": "line",
      "required": false
    },
    {
      "description": "",
      "key": "unit_name",
      "label": "ĐVT",
      "level": "line",
      "required": false
    },
    {
      "description": "",
      "key": "line_note",
      "label": "Ghi chú hàng hóa",
      "level": "line",
      "required": false
    },
    {
      "description": "",
      "key": "quantity",
      "label": "Số lượng",
      "level": "line",
      "required": false
    },
    {
      "description": "",
      "key": "sale_price",
      "label": "Giá bán",
      "level": "line",
      "required": false
    },
    {
      "description": "",
      "key": "unit_discount",
      "label": "Giảm giá",
      "level": "line",
      "required": false
    },
    {
      "description": "",
      "key": "discount_percent",
      "label": "Giảm giá %",
      "level": "line",
      "required": false
    },
    {
      "description": "",
      "key": "restock_price",
      "label": "Giá nhập lại",
      "level": "line",
      "required": false
    },
    {
      "description": "",
      "key": "adjustment_status",
      "label": "Trạng thái HĐDC",
      "level": "invoice",
      "required": false
    },
    {
      "description": "",
      "key": "adjustment_number",
      "label": "Mã số HĐDC",
      "level": "invoice",
      "required": false
    },
    {
      "description": "",
      "key": "tax_refund",
      "label": "Giảm thuế hoàn lại",
      "level": "invoice",
      "required": false
    },
    {
      "description": "",
      "key": "delivery_status",
      "label": "Trạng thái giao hàng",
      "level": "invoice",
      "required": false
    }
  ]
};
