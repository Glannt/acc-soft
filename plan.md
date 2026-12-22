# PLAN — PHẦN MỀM RÀ SOÁT HÓA ĐƠN KIOTVIET

| Thuộc tính | Giá trị |
|---|---|
| Phiên bản | 1.0.0 — viết lại theo code đang có |
| Ngày | 15/12/2026 |
| Thay thế | `plan.md` 0.1.0 (04/12/2026). Quyết định chi tiết: `docs/adr/`, `docs/history.md` |
| Đầu vào | `spec.md` 1.0.0, `business-rules.md`, `AGENTS.md` |

Mô tả kiến trúc **đang chạy**. Đổi kiến trúc → ADR mới trong `docs/adr/` và ghi vào `docs/history.md`.

---

## 1. Nguyên tắc kiến trúc

- Lõi Rust làm mọi việc với dữ liệu, tiền, quy tắc, lưu trữ. Webview React chỉ hiển thị và gửi lệnh (ADR-001, ADR-002, ADR-003).
- Quy trình là **dữ liệu** (JSON DAG), không phải code; danh mục bước đóng trong Rust; không `eval`, không HTTP, không plugin trong quy trình (ADR-011).
- Mọi cấu hình người dùng là định nghĩa JSON có phiên bản và SHA-256 (ADR-012).
- Tiền là số nguyên theo đơn vị nhỏ nhất, không số thực (ADR-005).
- Offline. Mạng chỉ dùng cho đăng nhập / làm mới vé (ADR-015).

## 2. Thành phần

```
apps/desktop/src          React 19 + TS (UI, chế độ mock trong trình duyệt)
apps/desktop/src-tauri    Tauri 2: lệnh IPC, cổng giấy phép, cửa sổ, log
crates/workflow-engine    Mô hình quy trình, danh mục bước, validator, executor
crates/audit-core         Xử lý từng bước, tiêu chí, đối soát, phát hiện, lưu định nghĩa / quy trình / lần chạy
crates/import-engine      Đọc xlsx theo khai báo cột thành bảng có kiểu; SHA-256 tệp
crates/audit-infrastructure  Mở SQLite, chạy migration, kho vé giấy phép
crates/licensing          Kiểm vé Ed25519 → phiên, permission, mẫu vai trò
```

Phụ thuộc lúc chạy (Cargo.toml):

| Crate | Phụ thuộc nội bộ |
|---|---|
| workflow-engine, import-engine, audit-infrastructure, licensing | không |
| audit-core | import-engine, workflow-engine (audit-infrastructure chỉ cho test) |
| src-tauri | tất cả |

Không thêm cạnh phụ thuộc mới khi chưa có ADR. Phần đánh giá quy tắc trong audit-core không gọi DB / IO.

## 3. Stack

| Lớp | Dùng |
|---|---|
| Vỏ desktop | Tauri 2, `tauri-plugin-dialog`, `tauri-plugin-log`, `tauri-plugin-window-state` |
| Lõi | Rust edition 2024, `unsafe_code = forbid`, clippy pedantic |
| Excel | `calamine` (chỉ đọc) |
| CSDL | SQLite qua `rusqlite` (bundled) |
| Giấy phép | `ed25519-dalek`, `license-format` (repo portal-kit), `reqwest` (rustls) tới Cloudflare Worker |
| UI | React 19, TypeScript, Tailwind CSS 4, shadcn/ui (`components/ui/`), Radix, Lucide, sonner (toast), React Hook Form + Zod (chỉ kiểm hình thức form), TanStack Virtual (bảng lớn), font Be Vietnam Pro đóng gói |
| Test | `cargo test`, vitest, Playwright (Chrome, chế độ mock) |

## 4. Quy trình

### 4.1 Mô hình và kiểm tra (workflow-engine)

- `Workflow { schema_version = 1, name, description?, nodes, edges }`, `Node { id, type, params, position? }`, `Edge { from {node, port}, to {node, port} }`. Schema: `docs/workflow/workflow.schema.json`.
- Kiểu dữ liệu cổng đang dùng: `SIGNAL`, `SOURCE_TABLE`, `RECONCILE_TABLE`, `FINDINGS`.
- Kiểu tham số: `Choice`, `Version`, `Text`, `List`, `Totals`.
- Validator trả mã ổn định: `PARAM_*`, `NODE_*`, `EDGE_*`, `INPUT_*`, `TRIGGER_*`, `NODE_UNREACHABLE`, `WORKFLOW_*` (chu trình, quá lớn, tên…). Giới hạn 100 bước, 400 dây, id 40 ký tự `[a-z0-9_-]`.
- Executor chạy theo thứ tự topo (hòa thì theo thứ tự khai báo). Trạng thái bước `SUCCEEDED | FAILED | SKIPPED | INSUFFICIENT_DATA`; lần chạy `COMPLETED | PARTIAL | FAILED`. Lỗi là mã, không có giá trị ô.

### 4.2 Danh mục bước

| kind | Xử lý (audit-core) |
|---|---|
| `trigger.manual` | tín hiệu |
| `source.excel` | `workflow.rs` đọc khai báo cột (phiên bản: chạy lại > ghim > mới nhất), SHA-256, `read_tables`; preset cuối ngày ra `Data::Tables` (CR-038) |
| `table.filter` | `user_steps::filter_table` |
| `table.group` | `user_steps::group_table` |
| `table.totals` | `user_steps::totals_table` |
| `reconcile.tables` | `reconcile_tables::reconcile`, phát hiện tự báo |
| `check.criteria` | `check_file` / `check_totals` / `check_reconciled` |
| `flow.merge_findings`, `output.store_run` | LEGACY, chỉ chạy sơ đồ cũ |

Thêm bước mới: catalog + validator + schema JSON + handler + test (xem CR-034 làm mẫu).

Bảng của một tệp nhiều bảng (CR-038): tham số chữ `table` (bước một đầu vào) hoặc `left_table` / `right_table` (Tính tổng, Đối soát), chỉ có nghĩa ở bước nhận trực tiếp từ `source.excel`; `workflow::table_input` chọn bảng, trống = `documents` (hoặc `main`), không có trong các bảng đang dùng → `TABLE_UNKNOWN`; bảng do bước trước tạo thì bỏ qua tham số.

### 4.3 Chạy

- `run_workflow(conn, workflow, DayRequest { date, excel: bước → {path, sha256?}, mode: Production | Trial, replay })`.
- Kết quả gom sau khi chạy từ mọi bước Kiểm tra / Đối soát thành công. Chế độ Production ghi một `audit_run`.
- Chạy thử (`run_draft`) không lưu. "Lưu lần đối soát" (`save_editor_run`) chạy lại với cùng phiên bản, tệp, định nghĩa rồi lưu.
- Định nghĩa dùng khi chạy: mọi phiên bản trừ `REJECTED` / `ARCHIVED`, không có cổng "Đang dùng" (CR-005, `AGENTS.md` §5.1).

## 5. Dữ liệu

### 5.1 Giá trị ô

`CellValue = MISSING | TEXT | MONEY(i64) | DECIMAL(String) | DATE_TIME | INVALID(code)`. Mỗi ô giữ giá trị thô, cột, dòng. Bản ghi giữ `group_rows` sau Gom nhóm.

- Tiền: `i64` đồng, scale 0, không có cột tiền tệ trong bảng nguồn (chỉ VND).
- Số học trong tiêu chí: phân số chính xác `i128`; + − × không làm tròn; ÷ làm tròn theo lựa chọn `NONE | DOWN | UP` tới 0–6 chữ số; tràn / chia 0 → không xác định.
- Giờ Việt Nam, lưu ISO kèm `+07:00`.

### 5.2 Tiêu chí

- `CriteriaSet { criteria ≤ 200, combination, severity, message }`; combination `CONDITIONAL` (giao diện duy nhất) và 5 dạng cũ chỉ chạy. Dạng `PREFIX_TABLE` / `DECISION_TABLE` / `CONDITIONAL` biên dịch về `RULES` trước khi chạy.
- `ConditionalRule { when [{criterion, holds, or}], then / else_then [{criterion, action, message}], severity, then_rules, else_rules }`. Lồng không vòng, ≤ 200 quy tắc.
- Phép thử là enum đóng (`operators.rs`), danh sách cho UI qua `list_operators`.

### 5.3 SQLite

- Tệp: `<app_data_dir>/audit.sqlite`. Migration chỉ thêm, không sửa migration đã phát hành: `0001`…`0018` (`crates/audit-infrastructure/migrations/`).
- Bảng chính: `config_definition` + `config_status_event` (định nghĩa có phiên bản); `workflow`, `workflow_version`, `workflow_version_event`, `workflow_draft`, `workflow_event`; `workflow_run`, `workflow_node_run`; `audit_run`, `audit_finding`, `audit_finding_event`, `record_outcome`, `criterion_result`, `reconcile_result`; `license_ticket`, `license_clock`, `license_blocked`; `currency`, `mapping_profile`.
- "Lưu" ghi đè nội dung phiên bản (migration 0015), mỗi lần ghi sự kiện; khóa, phiên bản, tác giả, ngày tạo giữ nguyên. Phiên bản mới chỉ do "Tạo phiên bản mới".
- `grouping_migration.rs` chuyển cấu hình gom nhóm cũ mỗi lần mở CSDL (CR-027).
- Không xóa lần chạy / phát hiện.

## 6. Desktop (src-tauri)

- 54 lệnh IPC, mỗi lệnh qua `license_gate::require` với permission trong `COMMAND_PERMS`.
- Lỗi trả `CommandError { code, message }`; không gửi giá trị ô qua log.
- Giấy phép: vé lưu ở SQLite; làm mới mỗi 6 giờ tới Worker; đọc hộp thư `<app_data>/licenses/inbox` do PSH ghi; đồng hồ lùi > 5 phút → chỉ xem.
- Log: `tauri-plugin-log`, thư mục log `acc-soft`, mức Info, 5 MB × 5 tệp.
- Cửa sổ: `window.rs` đặt cỡ theo màn hình, căn giữa, rồi khôi phục cỡ / vị trí / phóng to đã lưu khi đóng (`tauri-plugin-window-state`, `%APPDATA%\<identifier>\.window-state.json`). Vị trí cũ không nằm trên màn hình nào → giữ vị trí giữa; cỡ cũ lớn hơn màn hình → dùng cỡ tính lại.

## 7. Giao diện (apps/desktop/src)

- `App`: cổng đăng nhập, thanh bên (cột biểu tượng + `Sheet`), trang danh sách quy trình hoặc trang một quy trình.
- `WorkflowTab`: 4 tab; `WorkflowEditor` + `WorkflowCanvas` sửa sơ đồ; mỗi bước có hộp cấu hình riêng (`SourceSchemaModal`, `TableFilterPanel`, `TableGroupPanel`, `TableTotalsPanel`, `TableReconcileModal`, `CriteriaModal` + `CriteriaBuilder`).
- `RunWorkflowModal`: chọn tệp, chạy, xem kết quả trên sơ đồ, lưu lần chạy.
- Thông báo: `useToast` (`lib/toast.ts`) trên sonner.
- **Chế độ mock**: ngoài Tauri, `api.ts` dùng `mock*.ts` để UI chạy trong trình duyệt và Playwright. Một số mock chép lại logic Rust (đánh dấu `shortcut:`); kết quả thật luôn từ lõi.
- `WorkflowSharing`: hộp Gửi cho người khác và màn Được gửi (CR-040); gọi Worker qua `transfers.rs`, không giữ khóa cơ sở dữ liệu khi chờ mạng.
- UI không tính lại công thức tiền.

## 8. Kiểm thử

| Lớp | Ở đâu |
|---|---|
| Unit / integration Rust | `crates/*/tests`, `#[cfg(test)]` trong src-tauri |
| Hostile workbook, giới hạn | `import-engine/tests/hostile_workbook_test.rs` |
| Golden / fixture | `tests/fixtures/`, quy ước ở `docs/testing.md`; kỳ vọng phải có người duyệt |
| Frontend | vitest `src/**/*.test.ts` |
| E2e | Playwright `apps/desktop/e2e/*.e2e.ts` trên chế độ mock (chưa có e2e trên app thật + SQLite) |

Cổng trước khi báo xong: `cargo fmt --all --check`, `cargo clippy --workspace --all-targets --locked -- -D warnings`, `cargo test --workspace`, `npm run build`, `npm test`, e2e liên quan.

## 9. Phát hành

- Hướng dẫn: `docs/operations/release.md` (`scripts/release.ps1`, `manifest.json` ký bằng khóa phát hành, tên sản phẩm "Sổ Cái").
- Phân phối qua PortableSoftwareHub (PSH): PSH đăng nhập một lần và ghi vé vào hộp thư của app.
- Quay lui: phát hành lại bản trước. Bản cũ không chắc mở được CSDL đã chạy migration mới, nên sao lưu `audit.sqlite` trước khi nâng cấp.

## 10. Rủi ro đang biết

- Luật mẫu (BC, DG, SALE) chưa có golden data kế toán duyệt → không production-ready.
- Mock trong trình duyệt có thể lệch lõi Rust; e2e không chạy trên SQLite thật.
- Code cũ chỉ còn test dùng: `audit-core/src/rules.rs`, `reconcile_profile.rs`, `input.rs`, các parser KiotViet cũ trong import-engine, `workflow::rule_codes`.
