# CR-020 kế hoạch 3 — acc-soft dùng vé: kiểm offline, phân quyền lệnh, đăng nhập (LIC-002…LIC-007)

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:subagent-driven-development (recommended) or superpowers:executing-plans to implement this plan task-by-task. Steps use checkbox (`- [ ]`) syntax for tracking.

**Goal:** acc-soft đăng nhập vào Worker (hoặc nhận vé từ hộp thư PSH), kiểm vé offline bằng `license-format`, chặn mọi lệnh Tauri theo permission, chuyển sang chế độ chỉ xem khi vé hết hạn hoặc tài khoản bị chặn, ghi tài khoản vào nhật ký.

**Architecture:** Crate mới `crates/licensing` (thuần Rust, không I/O mạng) giữ khóa công khai gốc, enum permission, mẫu vai trò, trạng thái phiên và hàm `require`. Lưu vé và mốc đồng hồ trong SQLite qua migration `0016` ở `audit-infrastructure`. Gọi Worker (HTTPS) và đọc hộp thư nằm ở `apps/desktop/src-tauri` (module `license_client.rs`). Mỗi lệnh Tauri gọi `require(permission)` trước khi làm việc; UI chỉ ẩn/khóa nút, không phải lớp quyết định.

**Tech Stack:** Rust 2024 / 1.85, Tauri 2, rusqlite (có sẵn); `license-format` (git `https://github.com/Glannt/portal-kit.git`, `tag = "license-format-v0.1.0"`); `reqwest` (đã có trong `Cargo.lock` qua phụ thuộc gián tiếp; dùng `rustls`, `json`, không `native-tls`); React + TypeScript (UI).

**Spec:** `docs/change-requests/CR-020-offline-license-and-permissions.md` (bản 3, §3.4–§3.6), `docs/adr/ADR-015-portal-licensing.md` (sửa đổi 2 + mục "Quyết định khi làm PK-002b…").

## Global Constraints

- Khóa công khai gốc nhúng: `TiT12bqbjQfKLVF86fw7qrHnpTOT1i90CPjtHK8UUQg`. URL Worker: `https://portal-worker.tongnguyenthanhdo.workers.dev`. Mã sản phẩm `acc-soft`; `appDataId` = `com.accsoft.kiotviet-audit`; hộp thư `%APPDATA%\com.accsoft.kiotviet-audit\licenses\inbox\`.
- 9 permission (CR-020 §3.4), mã ngắn: `workflow.view`, `workflow.edit`, `workflow.run`, `run.view`, `run.export`, `config.reconcile.edit`, `config.criteria.edit`, `settings.edit`, `license.view`. Chế độ chỉ xem: chỉ còn `run.view` + `license.view` (Q-20.15).
- Vé hợp lệ khi `now < expiresAt` (loại trừ). Kiểm bằng `license_format::verify_license(key, root, "acc-soft", now)`; không tự viết lại logic kiểm.
- Không đăng nhập được (chưa có vé) → chỉ màn đăng nhập; không lệnh nghiệp vụ nào chạy.
- Mật khẩu không bao giờ lưu, không ghi log, không gửi đi đâu ngoài `POST /v1/login` qua HTTPS. Vé không ghi vào log thường.
- Lỗi lệnh mới có mã ổn định: `LICENSE_REQUIRED` (chưa có vé hợp lệ), `PERMISSION_DENIED` (vé không có quyền), `LOGIN_FAILED`, `LOGIN_LOCKED`, `ACCOUNT_BLOCKED`, `NETWORK_UNAVAILABLE`. Thông điệp tiếng Việt trung tính.
- Không đổi ngữ nghĩa đối soát, tiền, tiêu chí, golden fixtures. Không xóa lịch sử. Migration mới, không sửa migration cũ.
- Dữ liệu workbook không rời máy.

## Review Focus

1. Lệnh Tauri mới thêm sau này quên gọi `require`: test liệt kê mọi lệnh trong `generate_handler!` và so với bảng ánh xạ quyền — thiếu là test hỏng (Task 3).
2. Lùi đồng hồ máy để kéo dài vé hết hạn: `now` dùng `max(đồng hồ máy, mốc lớn nhất từng thấy)`; test ở Task 2.
3. Vé của sản phẩm khác hoặc vé giả bỏ vào hộp thư: bị từ chối, file chuyển sang `inbox\rejected\`, không làm mất vé đang dùng (Task 4).
4. Worker trả `ACCOUNT_BLOCKED` khi làm mới: chuyển ngay sang chỉ xem dù vé cũ còn hạn, và giữ trạng thái đó qua khởi động lại cho tới lần làm mới thành công (Task 4).
5. Mất mạng khi khởi động với vé còn hạn: app chạy bình thường, không chặn chờ mạng (Task 4).

---

### Task 1: Crate `licensing` (LIC-002, LIC-003)

**Files:** Create `crates/licensing/{Cargo.toml, src/lib.rs, tests/licensing.rs}`; Modify root `Cargo.toml` (members, `license-format` workspace dependency git+tag).

**Interfaces — Produces:**
- `pub const ROOT_PUBLIC_KEY: &str`; `pub const PRODUCT: &str = "acc-soft"`.
- `pub enum Perm { WorkflowView, WorkflowEdit, WorkflowRun, RunView, RunExport, ConfigReconcileEdit, ConfigCriteriaEdit, SettingsEdit, LicenseView }` với `code(&self) -> &'static str` (mã ngắn) và `ALL: [Perm; 9]`.
- `pub fn role_template(role: &str) -> Option<&'static [Perm]>` cho `owner`, `admin`, `account`, `sale`, `online_sale` (bảng CR-020 §3.4; `license.view` có ở mọi vai trò).
- `pub enum Mode { Full, ReadOnly(ReadOnlyReason) }`, `pub enum ReadOnlyReason { Expired, Blocked, ClockRollback }`.
- `pub struct Session { pub account_id: String, pub display_name: String, pub perms: BTreeSet<Perm>, pub expires_at: DateTime<Utc>, pub mode: Mode }`.
- `pub fn session_from_ticket(key: &str, now: DateTime<Utc>, blocked: bool) -> Result<Session, LicensingError>` — gọi `verify_license`; hết hạn → `Mode::ReadOnly(Expired)`; `blocked` → `ReadOnly(Blocked)`; perms ở chỉ xem = giao của perms vé với `{RunView, LicenseView}`.
- `pub fn require(session: Option<&Session>, perm: Perm) -> Result<(), LicensingError>` → `LICENSE_REQUIRED` khi `None`; `PERMISSION_DENIED` khi thiếu.
- `pub enum LicensingError` có `code() -> &'static str`; bọc lỗi `license_format` bằng mã của nó.

- [ ] Test hỏng trước: vé hợp lệ (ký bằng khóa thử trong test, không dùng khóa gốc thật — cho `session_from_ticket_with_root(key, root, now, blocked)` nội bộ nhận root để test), vé hết hạn → ReadOnly chỉ còn 2 quyền, blocked → ReadOnly, vé sản phẩm khác → lỗi `LICENSE_NO_PRODUCT_ACCESS`, `require` cả 3 nhánh, `role_template` đúng bảng, `ROOT_PUBLIC_KEY` giải được 32 byte.
- [ ] Cài đặt; `cargo test -p licensing`; fmt/clippy workspace.
- [ ] Commit `feat(licensing): ticket session and permissions (LIC-002, LIC-003)`.

### Task 2: Kho vé và mốc đồng hồ (LIC-004)

**Files:** Create `crates/audit-infrastructure/migrations/0016_license.sql`; Modify store code trong `audit-infrastructure` (theo pattern repo hiện có); tests.

**Interfaces — Produces:**
- Bảng `license_ticket(id INTEGER PRIMARY KEY CHECK(id = 1), ticket TEXT NOT NULL, account_id TEXT NOT NULL, received_at TEXT NOT NULL, source TEXT NOT NULL CHECK(source IN ('LOGIN','REFRESH','INBOX')), blocked INTEGER NOT NULL DEFAULT 0)` — một vé đang dùng cho máy.
- Bảng `license_clock(id INTEGER PRIMARY KEY CHECK(id = 1), max_seen TEXT NOT NULL)`.
- Hàm store: `load_ticket()`, `save_ticket(ticket, account_id, source, now)` (đặt `blocked = 0`), `mark_blocked()`, `clear_ticket()` (đăng xuất), `observe_clock(now) -> DateTime<Utc>` trả `max(now, max_seen)` và cập nhật `max_seen`.
- Quy tắc lùi đồng hồ (tự chốt, ghi vào ADR khi xong): nếu `now < max_seen - 5 phút` → phiên `ReadOnly(ClockRollback)` cho tới lần làm mới thành công với Worker.
- Nhật ký: các bảng audit hiện có cột `actor` (0009, 0014) — ghi `account_id` của phiên thay vì giá trị cục bộ cũ; giá trị cũ giữ nguyên trong lịch sử.

- [ ] Test hỏng trước (SQLite in-memory): lưu/đọc vé, `blocked` giữ qua mở lại, `observe_clock` đơn điệu, lùi 10 phút → cờ rollback, đăng xuất xóa vé nhưng không xóa `max_seen`.
- [ ] Cài đặt; chạy test `audit-infrastructure`; commit `feat(infra): license ticket store and clock watermark (LIC-004)`.

### Task 3: Kiểm permission trong mọi lệnh Tauri (LIC-005)

**Files:** Modify `apps/desktop/src-tauri/src/{lib.rs, commands.rs, workflows.rs, definitions.rs}`; Create `src/license_gate.rs`; tests.

**Interfaces:**
- `AppState` thêm `session: Mutex<Option<Session>>`. `license_gate::require(state, Perm) -> Result<(), CommandError>` ánh xạ lỗi sang `CommandError` có mã ổn định.
- **Bảng ánh xạ** (`pub const COMMAND_PERMS: &[(&str, Option<Perm>)]`) — đề xuất, implementer đối chiếu thân từng lệnh rồi chốt, reviewer kiểm:
  - `None` (luôn chạy): `app_status` và các lệnh phiên ở Task 4.
  - `RunView`: `load_audit_run`, `get_finding_detail`, `list_workflow_runs`, `get_workflow_run`, `get_workflow_stats`, `load_run_results`.
  - `WorkflowRun`: `rerun_workflow_run`, `run_workflow_from_editor`, `run_workflow_draft`, `save_workflow_run`, `set_finding_status` (đổi trạng thái phát hiện là thao tác sau khi chạy — **chờ owner xác nhận**).
  - `WorkflowView`: `list_workflows`, `get_workflow_graph`, `list_workflow_versions`, `get_workflow_catalog`, `check_workflow`, `get_version_draft`, `list_source_schemas`, `list_reconcile_sets`, `list_criteria_sets`, `list_operators`, `inspect_workbook_columns`, `read_source_rows`, `preview_source_table`, `preview_reconcile`, `preview_criteria`, `reconcile_table_columns`.
  - `WorkflowEdit`: `save_workflow_draft`, `overwrite_workflow_version`, `create_workflow_version`, `save_version_draft`, `discard_version_draft`, `create_workflow`, `rename_workflow`, `archive_workflow`, `restore_workflow`, `save_source_schema`.
  - `ConfigReconcileEdit`: `save_reconcile_set`. `ConfigCriteriaEdit`: `save_criteria_set`.
  - `RunExport`, `SettingsEdit`: chưa có lệnh Rust; áp dụng khi lệnh xuất/cài đặt xuất hiện.
- [ ] Test hỏng trước: (a) test đọc danh sách lệnh trong `generate_handler!` (macro list trong `lib.rs`) và đòi mỗi lệnh có đúng một dòng trong `COMMAND_PERMS`; (b) mỗi nhóm: không phiên → `LICENSE_REQUIRED`, phiên thiếu quyền → `PERMISSION_DENIED`, đủ quyền → chạy như cũ; (c) chỉ xem: `load_audit_run` chạy, `run_workflow_draft` bị chặn. Smoke test hiện có (`smoke_tests.rs`) dựng phiên đủ quyền bằng helper test.
- [ ] Cài đặt; `cargo test -p` crate desktop; commit `feat(desktop): permission check on every command (LIC-005)`.

### Task 4: Đăng nhập, làm mới vé, hộp thư (LIC-007)

**Files:** Create `apps/desktop/src-tauri/src/license_client.rs`; Modify `lib.rs` (lệnh mới, khởi động), `Cargo.toml` (`reqwest` rustls+json, `license-format`).

**Interfaces — Produces (lệnh Tauri, `COMMAND_PERMS` = `None`):**
- `license_status() -> LicenseView { signedIn, accountId, displayName, perms: string[], expiresAt, mode: "FULL"|"READ_ONLY", reason?: "EXPIRED"|"BLOCKED"|"CLOCK_ROLLBACK" }`.
- `license_login(accountId, password) -> LicenseView` → `POST /v1/login`; lỗi Worker ánh xạ `LOGIN_FAILED`/`LOGIN_LOCKED`/`ACCOUNT_BLOCKED`; mất mạng → `NETWORK_UNAVAILABLE`. Mật khẩu chỉ nằm trong biến của lệnh này.
- `license_logout() -> LicenseView` (xóa vé máy, giữ mốc đồng hồ).
- `license_refresh() -> LicenseView` → `POST /v1/refresh {ticket}`; 200 → lưu vé mới; 403 → `mark_blocked`; 401 → giữ vé (hết hạn tự thành chỉ xem); mạng lỗi → giữ nguyên.
- Khởi động: đọc hộp thư (file `*.key`/`*.txt`, ≤ 64 KiB), vé hợp lệ của `acc-soft` và mới hơn (`issuedAt`) vé đang dùng → lưu (`source = INBOX`), chuyển file sang `inbox\processed\`; vé lỗi → `inbox\rejected\`. Sau đó thử `license_refresh` ở nền (không chặn khởi động), lặp mỗi **6 giờ** khi app mở (tự chốt; ADR ghi "chu kỳ chưa quyết").
- HTTP: timeout 10 s, chỉ `https://`, không theo redirect sang host khác.
- [ ] Test hỏng trước: client HTTP qua trait để test không gọi mạng thật — đăng nhập thành công/sai/khóa/bị chặn, làm mới 200/403/401/mạng lỗi, hộp thư (hợp lệ, sản phẩm khác, rác, cũ hơn vé đang dùng), khởi động offline với vé còn hạn → Full.
- [ ] Cài đặt; test; thử thật một lần với Worker deploy bằng tài khoản thử do owner tạo (không dùng tài khoản owner trong test tự động); commit `feat(desktop): sign-in, ticket refresh and PSH inbox (LIC-007)`.

### Task 5: Giao diện đăng nhập, chỉ xem, giấy phép (LIC-006)

**Files:** Modify `apps/desktop/src/{api.ts, App.tsx, types.ts, mock.ts}`; Create `components/LoginScreen.tsx`, `components/LicensePanel.tsx`, `components/ReadOnlyBanner.tsx`; e2e.

**Interfaces:** `api.ts` thêm `licenseStatus`, `licenseLogin`, `licenseLogout`, `licenseRefresh`; hook `useLicense()` cho component kiểm `can(perm)` để ẩn/khóa nút (chỉ hiển thị; quyết định ở Rust).
- Chưa đăng nhập → `LoginScreen` (mã tài khoản, mật khẩu, thông báo lỗi trung tính theo mã). Chỉ xem → banner "Chế độ chỉ xem: vé hết hạn / tài khoản bị chặn / đồng hồ máy bị lùi — kết nối mạng để làm mới". Menu tài khoản hiện tên, hạn vé, nút làm mới, đăng xuất; `LicensePanel` liệt kê quyền (nhãn tiếng Việt từ bảng CR-020).
- Chế độ trình duyệt (mock, `isDesktop() === false`): phiên giả đủ quyền để e2e hiện có không đổi; thêm e2e cho màn đăng nhập (mock lỗi `LOGIN_FAILED`) và banner chỉ xem.
- [ ] `npm run lint`, `npm run typecheck`, unit + e2e; commit `feat(ui): sign-in, read-only mode and license panel (LIC-006)`.

### Task 6: Đóng CR, cập nhật tài liệu

- [ ] CR-020 §4: PK-002b, PK-W1…W3 → Xong (commit portal-kit), LIC-002…LIC-007 → Xong; LIC-008 (manifest phát hành) chuyển sang kế hoạch 4 cùng PSH (cần lệnh ký manifest trong `keytool`).
- [ ] ADR-015 mục "Quyết định khi làm…" thêm: chu kỳ làm mới 6 giờ, quy tắc lùi đồng hồ 5 phút, ánh xạ `set_finding_status` (chờ xác nhận).
- [ ] Commit `docs: CR-020 status after plan 3`.

## Self-review

- Phủ LIC-002 (Task 1), LIC-003 (Task 1), LIC-004 (Task 2), LIC-005 (Task 3), LIC-006 (Task 5), LIC-007 (Task 4). LIC-008 chuyển kế hoạch 4 (lý do: cần ký manifest và kênh phát hành PSH).
- Tự chốt cần owner xác nhận: chu kỳ làm mới 6 giờ; ngưỡng lùi đồng hồ 5 phút; `set_finding_status` cần `workflow.run`; khi chưa đăng nhập chỉ có màn đăng nhập.
