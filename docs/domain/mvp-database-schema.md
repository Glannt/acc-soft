# MVP database schema — KiotViet invoice audit

| Thuộc tính | Giá trị |
|---|---|
| Phiên bản | 0.2.0 |
| Ngày | 2026-12-04 |
| Migration | `crates/audit-infrastructure/migrations/0001_init.sql` |
| Trạng thái | Đã chuẩn hóa lại theo file mẫu thật (end-of-day + invoice detail) |

Mục tiêu: chốt schema vật lý SQLite cho 8 bảng nghiệp vụ MVP, cộng bảng `currency`, trước khi xây import engine và audit core.

> **Đã gỡ (CR-011, migration `0013_drop_legacy_import`, 08/12/2026):** `import_batch`, `source_file`, `daily_summary`, `invoice`, `invoice_line`, `payment` và `sale_keyword_set` không còn trong CSDL; `audit_run` bỏ các cột `import_batch_id`, `daily_batch_id`, `keyword_set_version`, `reconcile_profile_version`. Quy trình đọc tệp Excel trực tiếp, không nhập vào CSDL. Các mục dưới đây về các bảng đó chỉ còn giá trị lịch sử.

---

## 1. Quy ước chung

| Quy ước | Giá trị |
|---|---|
| ID | `TEXT` UUID do application sinh |
| Thời gian | `TEXT` ISO-8601 UTC+7 (`...+07:00`) |
| Tiền | `INTEGER` theo minor unit của currency |
| Tiền tệ | `TEXT` FK → `currency.code` |
| Số lượng thập phân | `TEXT`, parse lossless trong Rust |
| Phần trăm từ nguồn | `TEXT`, không ép sang float |
| Thiếu dữ liệu | `NULL` (không dùng `0` thay thế) |
| Bảng | `STRICT` để SQLite kiểm tra kiểu |
| FK | `PRAGMA foreign_keys = ON` trên mỗi connection |
| Provenance | `source_sheet` + `source_row` trên mọi bảng nhập liệu |

Mỗi trường tiền `X` có đúng một trường `X_currency`. CHECK constraint bắt buộc hai trường cùng NULL hoặc cùng có giá trị. Quy ước này thay thế hậu tố `_vnd` cũ.

---

## 2. ER diagram

```mermaid
erDiagram
    CURRENCY ||--o{ DAILY_SUMMARY : "denominates amounts"
    CURRENCY ||--o{ INVOICE : "denominates amounts"
    CURRENCY ||--o{ INVOICE_LINE : "denominates amounts"
    CURRENCY ||--o{ PAYMENT : "denominates amount"
    CURRENCY ||--o{ AUDIT_FINDING : "denominates amounts"

    IMPORT_BATCH ||--|{ SOURCE_FILE : contains
    IMPORT_BATCH ||--o{ DAILY_SUMMARY : imports
    IMPORT_BATCH ||--o{ INVOICE : imports
    IMPORT_BATCH ||--o{ AUDIT_RUN : audited_by

    SOURCE_FILE ||--o{ DAILY_SUMMARY : source
    SOURCE_FILE ||--o{ INVOICE : source

    INVOICE ||--o{ INVOICE_LINE : contains
    INVOICE ||--o{ PAYMENT : has

    AUDIT_RUN ||--o{ AUDIT_FINDING : produces
```

---

## 3. Bảng và mục đích

| Bảng | Mục đích | Grain / ghi chú |
|---|---|---|
| `currency` | Danh mục tiền tệ | Seed `VND`, `minor_unit = 0` |
| `import_batch` | Một lần import | `PROCESSING / COMPLETED / FAILED` |
| `source_file` | Metadata workbook nguồn | Hash SHA-256, storage status |
| `daily_summary` | Báo cáo cuối ngày | Một dòng báo cáo (subtotal, payment-method, `Khác`, hoặc detail) |
| `invoice` | Header hóa đơn | Một hóa đơn (header lặp lại trên mọi dòng export) |
| `invoice_line` | Dòng sản phẩm | Một dòng hàng của hóa đơn |
| `payment` | Thanh toán | Chỉ tạo khi nguồn thật sự có dữ liệu |
| `audit_run` | Một lần rà soát | `RUNNING / COMPLETED / FAILED` |
| `audit_finding` | Kết quả phát hiện | Evidence nằm trong `evidence_json` |

Không có bảng `finding_evidence` riêng trong MVP.

> `daily_summary` **không phải** một dòng/ngày. File "Báo cáo cuối ngày" chứa
> subtotal theo loại chứng từ (`Hóa đơn`, `Trả hàng`), subtotal theo phương thức
> thanh toán (`TM`, `CK`, tên ngân hàng), các dòng `Khác`, và cả dòng chi tiết
> hóa đơn/trả hàng. Vì vậy có `record_type`, `payment_method`, `document_code`.

---

## 4. Ánh xạ từ file mẫu thật

### 4.1 `daily_summary` ← `BAO CAO CUOI NGAY` (sheet `EndOfDayDocumentLC`)

| Cột nguồn (báo cáo) | Cột đích |
|---|---|
| `Ngày lập` | `generated_at` |
| `Ngày bán` | `report_date` |
| `Ngày thanh toán` | `payment_date` |
| `Chi nhánh` | `branch_name` |
| `Mã chứng từ` (B) | `document_code` |
| Loại dòng | `record_type` (`INVOICE` / `RETURN` / `OTHER` / `PAYMENT_METHOD`) |
| Nhóm thanh toán (`TM`, `CK`, bank) | `payment_method` (`CASH` / `TRANSFER` / …) |
| Số chứng từ trong subtotal | `document_count` |
| `SL` | `quantity` (TEXT) |
| `Tổng tiền hàng` | `gross_amount` |
| `Giảm giá` | `discount_amount` |
| `Doanh thu` | `net_revenue_amount` |
| `Thu khác` | `other_income_amount` |
| `VAT` | `vat_amount` |
| `Làm tròn` | `rounding_amount` |
| `Phí trả hàng` | `return_fee_amount` |
| `Thực thu` | `paid_amount` |
| `Ghi nợ` | `debt_amount` |

### 4.2 `invoice` ← `HOA DON NGAY` (invoice detail)

| Cột nguồn | Cột đích |
|---|---|
| `Mã hóa đơn` | `invoice_code` |
| `Thời gian` | `invoice_date` |
| `Ngày tạo` (nếu có) | `source_created_at` |
| `Ngày cập nhật` (nếu có) | `source_updated_at` |
| `Mã trả hàng` | `return_code` |
| `Mã khách hàng` | `customer_code` |
| `Tên khách hàng` | `customer_name` |
| `Bảng giá` | `price_list` |
| `Người bán` | `seller_name` |
| `Người tạo` | `creator_name` |
| `Ghi chú` | `note` |
| `Trạng thái` | `status` |
| `Tổng tiền hàng` | `gross_amount` |
| `Giảm giá hóa đơn` | `discount_amount` |
| `Thu khác` | `other_income_amount` |
| `Khách cần trả` | `payable_amount` |
| `Khách đã trả` | `paid_amount` |
| `Khách cần trả − Khách đã trả` | `debt_amount` |
| `Tiền mặt / Thẻ / Ví / Chuyển khoản` | bảng `payment` (mỗi phương thức một dòng) |

`Số điện thoại` **không** được lưu mặc định (`customer_phone` không tồn tại).

### 4.3 `invoice_line` ← `HOA DON NGAY`

| Cột nguồn | Cột đích |
|---|---|
| `Mã vạch` | `product_barcode` |
| `Mã hàng` | `product_code` |
| `Tên hàng` | `product_name` |
| `Nhóm hàng` | `category_name` |
| `Thương hiệu` | `brand_name` |
| `Đơn vị tính` | `unit_name` |
| `Ghi chú hàng hóa` | `line_note` |
| `Số lượng` | `quantity` (TEXT) |
| `Đơn giá` | `unit_price` |
| `Giảm giá %` | `discount_percent` (TEXT) |
| `Giảm giá` (trên mỗi đơn vị) | `unit_discount` |
| `Giá sau giảm` (nếu có) | `net_unit_price` |
| `Thành tiền` | `line_total` |

---

## 5. Ánh xạ trường tiền (`_vnd` → amount + currency)

| Bảng | Trường cũ | Trường mới |
|---|---|---|
| `daily_summary` | `gross_amount_vnd` | `gross_amount` + `gross_amount_currency` |
| `daily_summary` | `discount_amount_vnd` | `discount_amount` + `discount_amount_currency` |
| `daily_summary` | `net_revenue_amount_vnd` | `net_revenue_amount` + `net_revenue_amount_currency` |
| `daily_summary` | `other_income_amount_vnd` | `other_income_amount` + `other_income_amount_currency` |
| `daily_summary` | `vat_amount_vnd` | `vat_amount` + `vat_amount_currency` |
| `daily_summary` | `rounding_amount_vnd` | `rounding_amount` + `rounding_amount_currency` |
| `daily_summary` | `return_fee_amount_vnd` | `return_fee_amount` + `return_fee_amount_currency` |
| `daily_summary` | `paid_amount_vnd` | `paid_amount` + `paid_amount_currency` |
| `daily_summary` | `debt_amount_vnd` | `debt_amount` + `debt_amount_currency` |
| `invoice` | `gross_amount_vnd` | `gross_amount` + `gross_amount_currency` |
| `invoice` | `discount_amount_vnd` | `discount_amount` + `discount_amount_currency` |
| `invoice` | `other_income_amount_vnd` | `other_income_amount` + `other_income_amount_currency` |
| `invoice` | `payable_amount_vnd` | `payable_amount` + `payable_amount_currency` |
| `invoice` | `paid_amount_vnd` | `paid_amount` + `paid_amount_currency` |
| `invoice` | `debt_amount_vnd` | `debt_amount` + `debt_amount_currency` |
| `invoice_line` | `unit_price_vnd` | `unit_price` + `unit_price_currency` |
| `invoice_line` | `unit_discount_vnd` | `unit_discount` + `unit_discount_currency` |
| `invoice_line` | `net_unit_price_vnd` | `net_unit_price` + `net_unit_price_currency` |
| `invoice_line` | `line_total_vnd` | `line_total` + `line_total_currency` |
| `payment` | `amount_vnd` | `amount` + `amount_currency` |
| `audit_finding` | `expected_amount_vnd` | `expected_amount` + `expected_amount_currency` |
| `audit_finding` | `actual_amount_vnd` | `actual_amount` + `actual_amount_currency` |
| `audit_finding` | `difference_vnd` | `difference` + `difference_currency` |

---

## 6. Quyết định thiết kế

1. **Per-amount currency.** Mỗi trường tiền có currency riêng theo yêu cầu nghiệp vụ. Application vẫn phải kiểm tra các khoản trong cùng một bản ghi dùng cùng currency trước khi cộng/trừ.
2. **Không unique `invoice_code` trong MVP.** `UNIQUE (import_batch_id, invoice_code)` chỉ bật sau khi file mẫu xác nhận mã hóa đơn không trùng trong một lần import. Hiện có index thường.
3. **NULL ≠ 0.** Mọi trường tiền nullable; CHECK đảm bảo currency đi kèm.
4. **`quantity` và `discount_percent` là TEXT.** Giữ nguyên chuỗi nguồn (ví dụ `1.250`, `10`); Rust parse sang decimal khi tính.
5. **`evidence_json` có `json_valid`.** Evidence tối thiểu gồm invoice code, giá trị nguồn, giá trị so sánh và vị trí dòng Excel; schema không cố định cấu trúc để còn tiến hóa.
6. **Không có `_vnd`.** Tiền tệ là dữ liệu, không hard-code trong tên cột.
7. **Không lưu `storage_path` làm điều kiện audit.** Chỉ là tham chiếu tới bản Excel gốc.
8. **`payment` chỉ có khi nguồn có dữ liệu.** Export hóa đơn có cột phương thức (Tiền mặt/Thẻ/Ví/Chuyển khoản), nên import engine tạo `payment` tương ứng; không tự chia kỳ hay suy diễn.
9. **Không lưu số điện thoại khách hàng** trong MVP (`customer_phone` không tồn tại) để giảm dữ liệu cá nhân.
10. **`record_type` + `document_code`** giữ được nhiều loại dòng trong cùng báo cáo cuối ngày mà không cần bảng phụ.

---

## 7. File mẫu đã dùng để chuẩn hóa

| File | SHA-256 | Vai trò |
|---|---|---|
| `BAO CAO CUOI NGAY 3.12.26.xls` | `8E4048E4FB4C5C78B8EE9603605A9F50132BBDD1FBB9623286DE0B808A34420D` | End-of-day report (`daily_summary`) |
| `HOA DON NGAY 3.12.26.xlsx` | `CED1DE3B9144B2FA450ADA33C9405E3C59D89DB3F607D50CADF6287517F620A1` | Invoice detail (`invoice`, `invoice_line`, `payment`) |

File gốc chứa dữ liệu khách hàng thật, nằm ở `samples/local/` và **không được commit** (đã có trong `.gitignore`).

---

## 8. Cách thêm migration

1. Tạo file mới `crates/audit-infrastructure/migrations/000N_<name>.sql`.
2. Thêm một `Migration` vào `MIGRATIONS` trong `src/lib.rs`, tăng `version`.
3. Viết test schema tương ứng trong `tests/`.
4. Không sửa migration đã phát hành; tạo migration mới. (`0001_init.sql` vẫn đang ở trạng thái chưa release nên được chỉnh trực tiếp trong bước chuẩn hóa này.)
