# CR-011 — Gỡ các bảng của luồng nhập / đối soát cũ không còn dùng sau khi chuyển sang quy trình

| Thuộc tính | Giá trị |
|---|---|
| Mã | CR-011 |
| Ngày | 2026-12-08 |
| Người yêu cầu | Chủ dự án, nhờ rà các bảng không còn dùng sau CR-005 (08/12/2026) |
| Người phê duyệt | Chủ dự án, **đã chọn** 08/12/2026: bản dev, sao lưu rồi gỡ hết (§8) |
| Trạng thái | `APPROVED` 08/12/2026; triển khai theo W15 (WF-115) |
| Sửa đổi (nếu duyệt) | `docs/domain/mvp-database-schema.md`; migration mới `0013_*`; `audit_run` (cột cũ); lệnh `app_status`; `repository.rs`, `import-engine/persist.rs`, `duplicates.rs`, `profile_store.rs` và test liên quan |
| Không thay đổi | `spec.md`, `business-rules.md`, `plan.md`, ADR, golden fixtures; bộ máy quy trình (`source.excel → reconcile.tables → check.criteria → flow.merge_findings → output.store_run`); kết quả các lần chạy theo quy trình |

## 1. Bối cảnh

Sau CR-005, quy trình chỉ còn 6 loại bước. Bước "Tệp Excel" đọc tệp trực tiếp theo định nghĩa nguồn (`config_definition`), không nhập vào CSDL. App không còn lệnh nhập tệp nào (`lib.rs`, danh sách `generate_handler!`), và `repository::run_audit` không còn ai gọi ngoài test. `output.store_run` ghi `import_batch_id`, `daily_batch_id`, `keyword_set_version` = `NULL` (`workflow.rs:498–501`).

## 2. Kết quả rà soát (đọc code, 08/12/2026)

### 2.1 Bảng không còn đường ghi nào trong app

| Bảng | Ghi bởi | Đọc bởi | Ghi chú |
|---|---|---|---|
| `import_batch` | `persist::begin_import` (không ai gọi) | `run_audit`, `duplicates`, `latest_batch`, `app_status` | |
| `source_file` | `persist::begin_import` | `duplicates`, `latest_batch` | |
| `daily_summary` | `persist::insert_daily_summary` | `run_audit`, `finding_detail → load_report_rows`, `app_status` | |
| `invoice` | `persist::insert_invoice` | `run_audit`, `duplicates`, `finding_detail → load_bill`, `app_status` | |
| `invoice_line` | `persist::insert_lines` | `run_audit`, `load_bill` | |
| `payment` | `persist::insert_payments` | **không có** | chỉ ghi, kể cả ở luồng cũ |
| `sale_keyword_set` | `save_keywords` (không ai gọi) | `run_audit`, `save_keywords` | |

### 2.2 Dùng một phần

- `mapping_profile`: loại `SourceCodes` **còn dùng** (`active_source_codes`, `workflows.rs:261`). Loại `Reconcile` chỉ phục vụ `rule.bc_reconcile` (đã gỡ khỏi catalog ở CR-005, chỉ còn để hiển thị lần chạy cũ, `workflow.rs:223`). Loại `DailySummary`, `InvoiceDetail`, `ReturnDetail` chỉ phục vụ nhập cũ.
- `audit_run`: còn dùng; các cột `import_batch_id`, `daily_batch_id`, `keyword_set_version`, `reconcile_profile_version` luôn `NULL` với lần chạy theo quy trình.
- `app_status` đếm `daily_summary`, `invoice`, `import_batch` → luôn 0 với quy trình; `App.tsx` vẫn hiển thị.
- `finding_detail` vẫn đọc `invoice*` / `daily_summary` nhưng chỉ có dữ liệu với lần chạy **trước** CR-005.

### 2.3 Còn dùng, giữ nguyên

`audit_run`, `audit_finding`, `audit_finding_event`, `criterion_result`, `record_outcome`, `reconcile_result`, `config_definition`, `config_status_event`, `workflow`, `workflow_version`, `workflow_version_event`, `workflow_draft`, `workflow_run`, `workflow_node_run`, `currency`, `schema_migrations`.

## 3. Rủi ro phải biết trước khi chọn

1. **Xóa dây chuyền:** `audit_run.import_batch_id` là `REFERENCES import_batch (id) ON DELETE CASCADE` (0010). Xóa dòng `import_batch` sẽ **xóa luôn lần đối soát cũ** và (theo cascade tiếp) phát hiện của chúng. Trái `AGENTS.md` §10 ("không xóa phiên / phát hiện lịch sử"). Mọi phương án gỡ phải dựng lại `audit_run` bỏ các khóa ngoại này trước (như 0010 đã làm).
2. **Bằng chứng lần chạy cũ:** lần chạy trước CR-005 dùng `invoice`, `invoice_line`, `daily_summary` làm bằng chứng cho màn "chi tiết phát hiện" (`AGENTS.md` §6.1, §8: tham chiếu nguồn). Xóa bảng = mất phần bằng chứng này; phát hiện vẫn còn nhưng không mở được hóa đơn.
3. **Chưa kiểm tra CSDL thật:** chưa biết máy người dùng có dữ liệu trong các bảng cũ hay không. Cần đếm dòng trước khi chọn (bước WF đầu tiên ở §5).
4. `sale_keyword_set.version` được `audit_run.keyword_set_version` tham chiếu: lần chạy cũ ghi phiên bản từ khóa nào sẽ mất nội dung từ khóa nếu xóa bảng.

## 4. Câu hỏi cho chủ dự án

| # | Câu hỏi | Phương án | Đề xuất của agent |
|---|---|---|---|
| Q-1 | Gỡ đến mức nào? | **A.** Chỉ gỡ **code** chết (`run_audit`, nhập cũ, `save_keywords`, `duplicates`, loại profile cũ), **giữ bảng và dữ liệu** chỉ để đọc. **B.** A + **xóa bảng rỗng** (`payment` luôn; các bảng khác chỉ khi CSDL không có dòng). **C.** Xóa hết các bảng §2.1 kể cả dữ liệu cũ. | **A** — không mất lịch sử, không cần dựng lại `audit_run`; B làm sau khi có số liệu §3.3 |
| Q-2 | Lần chạy cũ (trước CR-005) có cần mở được chi tiết hóa đơn không? | Có (giữ `invoice*`, `daily_summary`, `load_bill`) / Không (chỉ hiện phát hiện, ghi "Dữ liệu nguồn của lần chạy cũ không còn lưu") | Có, cho đến khi chủ dự án quyết định thời hạn lưu |
| Q-3 | `app_status` (đếm dòng đã nhập) | Bỏ ba số đếm / đổi sang đếm `workflow_run`, `audit_run` | Đổi sang đếm lần chạy |
| Q-4 | `mapping_profile` loại `DailySummary` / `InvoiceDetail` / `ReturnDetail` / `Reconcile` | Giữ dòng cũ, bỏ code ghi / Xóa dòng cũ, chỉ giữ `SourceCodes` | Giữ dòng, bỏ code ghi |

## 5. Phạm vi triển khai dự kiến (nếu chọn Q-1 = A)

1. Đếm dòng các bảng §2.1 trên CSDL thật, ghi vào CR này (chỉ số đếm, không chép dữ liệu).
2. Gỡ code không còn gọi: `repository::run_audit`, `business_days`, `list_runs`, `save_keywords`, `keyword_history`, `active_reconcile`/`save_reconcile` (nếu Q-4 cho phép); `persist::import_*`, `preflight_*`, `persist_*`, `insert_*`; `duplicates.rs`; các hàm `profile_store` cho loại cũ. Test chỉ phục vụ các hàm này gỡ cùng.
3. Giữ `finding_detail` / `load_bill` / `load_report_rows` (Q-2 = Có).
4. `app_status` theo Q-3; sửa `types.ts`, `mock.ts`, `App.tsx`.
5. Cập nhật `docs/domain/mvp-database-schema.md`: đánh dấu các bảng §2.1 là "chỉ đọc lịch sử, không còn ghi".
6. **Không** thêm migration xóa bảng ở phương án A.

Phương án B/C cần thêm: migration dựng lại `audit_run` bỏ khóa ngoại tới `import_batch` / `sale_keyword_set` (chép nguyên dòng cũ, như 0010), rồi `DROP TABLE` theo thứ tự `payment → invoice_line → invoice → daily_summary → source_file → import_batch → sale_keyword_set`; test schema + test sao lưu / khôi phục trước khi phát hành (`AGENTS.md` §13).

## 6. Kiểm thử dự kiến

- `cargo test --workspace`, `cargo clippy`, `npm test`, e2e hiện có: không hỏng sau khi gỡ code.
- Test hồi quy: mở chi tiết phát hiện của một lần chạy cũ (có `import_batch_id`) vẫn hiện hóa đơn (Q-2 = Có).
- Test schema (`schema_test.rs`): cập nhật theo phương án được chọn.
- B/C: test migration chép đủ dòng `audit_run`, `audit_finding`, không mất lần chạy nào.

## 7. Ảnh hưởng

- Kế toán / thuế: không đổi công thức, quy tắc, ngưỡng.
- Tương thích ngược: A — đầy đủ; B/C — lần chạy cũ mất liên kết tới lô nhập.
- Di chuyển dữ liệu: A — không; B/C — có (dựng lại `audit_run`).

## 8. Quyết định của chủ dự án (08/12/2026)

Nguyên ý: đây là bản dev, làm lại được; sao lưu CSDL, xóa các bảng liên quan, gỡ code liên quan, rồi đưa bản sao lưu qua migration để được CSDL không còn các bảng không dùng.

| # | Chọn | Hệ quả |
|---|---|---|
| Q-1 | **C** — xóa hết bảng §2.1 kể cả dữ liệu | Migration `0013` dựng lại `audit_run` **bỏ 4 cột** `import_batch_id`, `daily_batch_id`, `keyword_set_version`, `reconcile_profile_version` (chép nguyên mọi dòng, không mất lần chạy / phát hiện nào), rồi `DROP` 7 bảng. |
| Q-2 | **Không** | Chi tiết phát hiện không còn phần hóa đơn / dòng báo cáo cuối ngày; lần chạy cũ vẫn xem được phát hiện và lịch sử xử lý. |
| Q-3 | **Bỏ ba số đếm** | `app_status` chỉ còn đường dẫn CSDL (giao diện chỉ dùng trường này). |
| Q-4 | **Giữ nguyên** `mapping_profile` | Loại `SOURCE_CODES` còn dùng; các loại cũ để nguyên, ngoài phạm vi CR này. |

Ngoài phạm vi (ghi nhận, không làm ở đây): `rules.rs` (`check_discounts`, `reconcile_with`, `check_returns`) và các bộ đọc tệp cũ (`daily_summary.rs`, `invoice_detail.rs`, `profile.rs`) không đụng CSDL; gỡ sau nếu cần.

Sao lưu trước khi chạy migration: `%APPDATA%\com.accsoft.kiotviet-audit\backup\audit-before-CR-011-2026-12-08.sqlite` (SQLite `.backup`, `integrity_check` = ok, `schema_migrations` = 12). Số dòng lúc sao lưu: `import_batch` 4, `source_file` 4, `daily_summary` 650, `invoice` 602, `invoice_line` 1316, `payment` 484, `sale_keyword_set` 1; `audit_run` 10 (3 lần chạy cũ có tham chiếu lô nhập), `audit_finding` 36.
