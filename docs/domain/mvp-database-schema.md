# MVP database schema — KiotViet invoice audit

| Thuộc tính | Giá trị |
|---|---|
| Phiên bản | 0.1.0 |
| Ngày | 2026-12-04 |
| Migration | `crates/audit-infrastructure/migrations/0001_init.sql` |
| Trạng thái | Implemented cho MVP foundation |

Mục tiêu: chốt schema vật lý SQLite cho 8 bảng nghiệp vụ MVP, cộng bảng `currency`, trước khi xây import engine và audit core.

---

## 1. Quy ước chung

| Quy ước | Giá trị |
|---|---|
| ID | `TEXT` UUID do application sinh |
| Thời gian | `TEXT` ISO-8601 UTC |
| Tiền | `INTEGER` theo minor unit của currency |
| Tiền tệ | `TEXT` FK → `currency.code` |
| Số lượng thập phân | `TEXT`, parse lossless trong Rust |
| Thiếu dữ liệu | `NULL` (không dùng `0` thay thế) |
| Bảng | `STRICT` để SQLite kiểm tra kiểu |
| FK | `PRAGMA foreign_keys = ON` trên mỗi connection |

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

| Bảng | Mục đích | Ghi chú |
|---|---|---|
| `currency` | Danh mục tiền tệ | Seed `VND`, `minor_unit = 0` |
| `import_batch` | Một lần import | `PROCESSING / COMPLETED / FAILED` |
| `source_file` | Metadata workbook nguồn | Hash SHA-256, storage status |
| `daily_summary` | Báo cáo cuối ngày | Grain: một dòng báo cáo/ngày |
| `invoice` | Header hóa đơn | Grain: một hóa đơn |
| `invoice_line` | Dòng sản phẩm | Grain: một dòng hóa đơn |
| `payment` | Thanh toán | Chỉ tạo khi nguồn thật sự có dữ liệu |
| `audit_run` | Một lần rà soát | `RUNNING / COMPLETED / FAILED` |
| `audit_finding` | Kết quả phát hiện | Evidence nằm trong `evidence_json` |

Không có bảng `finding_evidence` riêng trong MVP.

---

## 4. Ánh xạ trường tiền

| Bảng | Trường cũ | Trường mới |
|---|---|---|
| `daily_summary` | `gross_amount_vnd` | `gross_amount` + `gross_amount_currency` |
| `daily_summary` | `discount_amount_vnd` | `discount_amount` + `discount_amount_currency` |
| `daily_summary` | `payable_amount_vnd` | `payable_amount` + `payable_amount_currency` |
| `daily_summary` | `paid_amount_vnd` | `paid_amount` + `paid_amount_currency` |
| `daily_summary` | `debt_amount_vnd` | `debt_amount` + `debt_amount_currency` |
| `invoice` | `gross_amount_vnd` | `gross_amount` + `gross_amount_currency` |
| `invoice` | `discount_amount_vnd` | `discount_amount` + `discount_amount_currency` |
| `invoice` | `payable_amount_vnd` | `payable_amount` + `payable_amount_currency` |
| `invoice` | `paid_amount_vnd` | `paid_amount` + `paid_amount_currency` |
| `invoice` | `debt_amount_vnd` | `debt_amount` + `debt_amount_currency` |
| `invoice_line` | `unit_price_vnd` | `unit_price` + `unit_price_currency` |
| `invoice_line` | `discount_vnd` | `discount` + `discount_currency` |
| `invoice_line` | `line_total_vnd` | `line_total` + `line_total_currency` |
| `payment` | `amount_vnd` | `amount` + `amount_currency` |
| `audit_finding` | `expected_amount_vnd` | `expected_amount` + `expected_amount_currency` |
| `audit_finding` | `actual_amount_vnd` | `actual_amount` + `actual_amount_currency` |
| `audit_finding` | `difference_vnd` | `difference` + `difference_currency` |

---

## 5. Quyết định thiết kế

1. **Per-amount currency.** Mỗi trường tiền có currency riêng theo yêu cầu nghiệp vụ. Application vẫn phải kiểm tra các khoản trong cùng một bản ghi dùng cùng currency trước khi cộng/trừ.
2. **Không unique `invoice_code` trong MVP.** `UNIQUE (import_batch_id, invoice_code)` chỉ bật sau khi file mẫu xác nhận mã hóa đơn không trùng trong một lần import. Hiện có index thường.
3. **NULL ≠ 0.** Mọi trường tiền nullable; CHECK đảm bảo currency đi kèm.
4. **`quantity` là TEXT.** Ví dụ `1.250` được giữ nguyên; Rust parse sang decimal khi tính.
5. **`evidence_json` có `json_valid`.** Evidence tối thiểu gồm invoice code, giá trị nguồn, giá trị so sánh và vị trí dòng Excel; schema không cố định cấu trúc để còn tiến hóa.
6. **Không có `_vnd`.** Tiền tệ là dữ liệu, không hard-code trong tên cột.
7. **Không lưu `storage_path` làm điều kiện audit.** Chỉ là tham chiếu tới bản Excel gốc.

---

## 6. Cách thêm migration

1. Tạo file mới `crates/audit-infrastructure/migrations/000N_<name>.sql`.
2. Thêm một `Migration` vào `MIGRATIONS` trong `src/lib.rs`, tăng `version`.
3. Viết test schema tương ứng trong `tests/`.
4. Không sửa migration đã phát hành; tạo migration mới.
