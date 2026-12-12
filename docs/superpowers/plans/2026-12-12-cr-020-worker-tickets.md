# CR-020 kế hoạch 2 — Vé 7 ngày, Worker + D1 (PK-002b, PK-W1…W3)

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:subagent-driven-development (recommended) or superpowers:executing-plans to implement this plan task-by-task. Steps use checkbox (`- [ ]`) syntax for tracking.

**Goal:** Crate `license-format` phát và kiểm vé 7 ngày, danh mục và manifest; Worker Rust trên Cloudflare đọc D1 để đăng nhập, làm mới vé, trả danh mục và cho admin quản lý tài khoản.

**Architecture:** Logic Worker là Rust thuần (`api.rs`) gọi qua trait `Store`; bản D1 (`d1_store.rs`) chỉ build cho `wasm32`, bản `MemStore` chỉ để test. Vé ký bằng khóa Worker (secret), chứng chỉ của khóa Worker do khóa gốc ký offline bằng `keytool`. Mật khẩu: PBKDF2-HMAC-SHA256 có pepper (secret Worker), số vòng chốt bằng đo đạc cho vừa 10 ms CPU.

**Tech Stack:** Rust 2024 / 1.85; `license-format` (có sẵn); `worker` 0.9 (workers-rs), `pbkdf2` + `sha2` + `hmac`, `getrandom` (wasm: feature `wasm_js`), `uuid` v4; `wrangler` (npm, devDependency) + `worker-build`; target `wasm32-unknown-unknown`.

**Spec:** `docs/change-requests/CR-020-offline-license-and-permissions.md` (bản 3), `docs/adr/ADR-015-portal-licensing.md` (sửa đổi 2). Repo làm việc: `D:\WorkSpace\project\portal-kit` (nhánh `main`, chưa push).

## Global Constraints

- Mọi quy tắc của ADR-015 §1–§5, §8 (mã lỗi), §10 giữ nguyên: JSON chuẩn hóa, base64url không padding, UTC `Z` khi ký, `expiresAt` loại trừ, key ≤ 64 KiB, tài liệu ≤ 4 MiB, URL `https://`, không SĐT/địa chỉ/MST.
- Hạn vé: `TICKET_TTL = 7 ngày` tính từ `issuedAt` (Q-20.17).
- Tiền tố `portal` dành cho `portal:admin`, `portal:owner`; không phải app trong danh mục.
- Khóa gốc **không bao giờ** nằm trong Worker, repo hay log. Secret Worker: `WORKER_SIGNING_KEY` (seed 32 byte base64url), `WORKER_CERT` (JSON IssuerCert), `PASSWORD_PEPPER` (32 byte base64url).
- Gói miễn phí: 10 ms CPU mỗi request; D1 ghi 100.000 dòng/ngày — không ghi D1 ở `/v1/refresh` trừ `audit` khi bị chặn.
- Lỗi HTTP trả JSON `{"code": "<MÃ>"}`, không kèm dữ liệu đầu vào. Mã: `ACCOUNT_BLOCKED` (403), `LOGIN_FAILED` (401, không phân biệt sai tài khoản hay sai mật khẩu), `LOGIN_LOCKED` (429), `FORBIDDEN` (403), `BAD_REQUEST` (400), `INTERNAL` (500).
- Lint như repo: unsafe forbid, clippy pedantic `-D warnings`, `--locked`.
- Shortcut được chấp nhận (ghi bằng comment `shortcut:`): tệp khóa gốc của `keytool` không mã hóa — owner giữ trên USB offline; nâng cấp ở PSH-105.

## Review Focus

1. Đăng nhập dò mật khẩu: 5 lần sai liên tiếp → khóa 15 phút (`LOGIN_LOCKED`), kể cả khi lần thứ 6 đúng. Test ở Task 4.
2. Vé hợp lệ của tài khoản đã bị chặn gửi lên `/v1/refresh` → 403 `ACCOUNT_BLOCKED`, không trả vé mới. Test ở Task 4.
3. Admin tự nâng quyền: admin (không phải owner) cấp `portal:owner` hoặc quyền mình không có, hoặc sửa tài khoản owner → `FORBIDDEN`. Test ở Task 5.
4. Vé hết hạn hoặc chữ ký sai gửi lên `/v1/refresh` hoặc admin API → 401 `LOGIN_FAILED`. Test ở Task 4, Task 5.
5. Thân request quá lớn / JSON rác → 400 `BAD_REQUEST`, không panic (Worker panic = 500 không rõ). Test ở Task 4.

---

### Task 1: Vé 7 ngày, danh mục, manifest trong `license-format` (PK-002b)

**Files:**
- Modify: `crates/license-format/src/license.rs`, `src/lib.rs`, `tests/license.rs`
- Create: `src/catalog.rs`, `src/manifest.rs`, `tests/catalog_manifest.rs`

**Interfaces:**
- Produces:
  - `pub const TICKET_TTL: chrono::TimeDelta` = 7 ngày.
  - `LicenseDraft`: bỏ `key_version`; `expires_at: DateTime<Utc>` (bắt buộc). JSON bỏ `keyVersion`; vé thiếu `expiresAt` → `LICENSE_MALFORMED`.
  - `pub fn issue_ticket(license_id: Uuid, account: Account, permissions: Vec<Permission>, now: DateTime<Utc>, cert: &IssuerCert, worker_key: &SigningKey) -> Result<String, LicenseError>` — `issued_at = now`, `expires_at = now + TICKET_TTL`, gọi `sign_license`.
  - `GrantStatus { Active, Expired }`; `Grant` bỏ `key_version`.
  - `pub fn verify_ticket_any_product(key: &str, root: &VerifyingKey, now: DateTime<Utc>) -> Result<Ticket, LicenseError>` — kiểm như `verify_license` nhưng **không** lọc sản phẩm, trả `pub struct Ticket { pub license_id: Uuid, pub account: Account, pub permissions: BTreeSet<Permission>, pub expired: bool }` (Worker dùng để làm mới vé và kiểm quyền admin).
  - Catalog: `pub struct PermissionInfo { pub code: String, pub label: String }`; `pub struct Product { pub id: ProductId, pub app_data_id: String, pub display_name: String, pub manifest_url: String, pub release_key: [u8; 32], pub permissions: Vec<PermissionInfo>, pub role_templates: BTreeMap<String, Vec<String>> }`; `pub struct Catalog { pub issued_at: DateTime<Utc>, pub products: Vec<Product> }`; `pub fn sign_catalog(c: &Catalog, cert: &IssuerCert, worker_key: &SigningKey) -> Result<String, LicenseError>`; `pub fn verify_catalog(json: &[u8], root: &VerifyingKey) -> Result<Catalog, LicenseError>` — chứng chỉ phải có scope `portal:*` (không có → `LICENSE_SCOPE_EXCEEDED`).
  - Manifest: `pub struct Asset { pub name: String, pub url: String, pub sha256: String, pub size: u64 }`; `pub struct Manifest { pub product: ProductId, pub version: String, pub channel: String, pub assets: Vec<Asset> }`; `pub fn sign_manifest(m: &Manifest, release: &SigningKey) -> Result<String, LicenseError>`; `pub fn verify_manifest(json: &[u8], product: &Product) -> Result<Manifest, LicenseError>`.

- [ ] **Step 1: Sửa test hiện có** trong `tests/license.rs` cho khớp (bỏ `key_version`, `expires_at` bắt buộc; `no_expiry_means_never_expires` → `missing_expiry_rejected` mong `LICENSE_MALFORMED`). Thêm: `issue_ticket_expires_after_seven_days` (`issuedAt = t("2026-12-12T00:00:00Z")` → `expiresAt == t("2026-12-19T00:00:00Z")`; `now = 2026-12-18T23:59:59Z` → `Active`; `now = 2026-12-19T00:00:00Z` → `Expired`), `verify_any_product_returns_all_permissions` (`acc-soft:run.view` + `app-b:report.view` → cả hai, `expired == false`), `cross_product_cert_cannot_sign_acc_soft` (cert `["app-b:*"]` ký `acc-soft:run.view` → `LICENSE_SCOPE_EXCEEDED` ở cả ký lẫn kiểm), `swapped_issuer_cert_rejected` (thay `issuer` bằng cert gốc ký khác khóa → `LICENSE_SIGNATURE_INVALID`).
- [ ] **Step 2: Viết `tests/catalog_manifest.rs`:** `catalog_roundtrip`; `catalog_cert_without_portal_scope_rejected` (`LICENSE_SCOPE_EXCEEDED`); `catalog_signed_by_stranger_rejected` (`LICENSE_SIGNATURE_INVALID`); `duplicate_product_id_rejected` (`LICENSE_MALFORMED`); `http_manifest_url_rejected` (`DOCUMENT_URL_NOT_HTTPS`); `role_template_with_unknown_code_rejected` (`LICENSE_UNKNOWN_PERMISSION`); `product_id_portal_rejected_in_catalog` (`LICENSE_MALFORMED`); `manifest_roundtrip`; `manifest_signed_by_other_key_rejected`; `manifest_for_other_product_rejected`; `manifest_bad_sha256_rejected` (`"ABC"`, 63 ký tự, chữ hoa).
- [ ] **Step 3: Chạy** `cargo test --locked -p license-format` → FAIL.
- [ ] **Step 4: Cài đặt.** Bỏ code không còn dùng (biến thể `Blocked`, `Superseded`, `SeqRollback` trong `LicenseError` và mã `DOCUMENT_SEQ_ROLLBACK`).
- [ ] **Step 5: Chạy** fmt/clippy/test → PASS.
- [ ] **Step 6: Commit** `feat(license-format): 7-day tickets, catalog and release manifests (PK-002b)`

### Task 2: Băm mật khẩu và `keytool` (PK-W2)

**Files:**
- Create: `crates/license-format/src/password.rs`, `tests/password.rs`, `crates/keytool/Cargo.toml`, `crates/keytool/src/main.rs`
- Modify: workspace `Cargo.toml` (members), `crates/license-format/Cargo.toml`

**Interfaces:**
- Produces:
  - `pub const PBKDF2_ITERATIONS: u32` — chốt ở Step 3.
  - `pub fn hash_password(password: &str, pepper: &[u8; 32], salt: &[u8; 16], iterations: u32) -> String` → `"pbkdf2-sha256$<iterations>$<salt b64url>$<hash b64url>"`; khóa PBKDF2 = `HMAC-SHA256(pepper, password)`, độ dài hash 32 byte.
  - `pub fn verify_password(password: &str, pepper: &[u8; 32], stored: &str) -> bool` — so sánh thời gian hằng (`subtle` có sẵn qua `ed25519-dalek`; nếu không, so từng byte không dừng sớm); chuỗi hỏng → `false`.
  - `keytool` (bin): `gen-key --out <file>` (seed 32 byte base64url, không in ra màn hình); `public-key --key <file>`; `issue-cert --root <file> --subject-key <file> --issuer-id <id> --scope <s>... [--expires <rfc3339>]` (in JSON cert); `hash-password --pepper <file>` (đọc mật khẩu từ stdin, in chuỗi băm, salt ngẫu nhiên).

- [ ] **Step 1: Viết test hỏng:** `hash_verify_roundtrip`; `wrong_password_fails`; `wrong_pepper_fails`; `format_is_stable` (pepper `[7;32]`, salt `[1;16]`, 1000 vòng, mật khẩu `"mật khẩu"` → chuỗi cố định, ghi giá trị vào test sau lần chạy đầu và đối chiếu bằng một bản tính độc lập, ví dụ Python `hashlib.pbkdf2_hmac` hoặc Node `crypto.pbkdf2Sync`, ghi lệnh vào report); `garbage_stored_hash_is_false` (`""`, `"pbkdf2-sha256$x$y$z"`, số vòng 0).
- [ ] **Step 2: Chạy** → FAIL; **cài đặt**; chạy → PASS.
- [ ] **Step 3: Đo:** `cargo run --release -p keytool -- bench-password` (lệnh phụ ẩn) in thời gian một lần băm natively cho 10k, 20k, 50k, 100k vòng. Chốt `PBKDF2_ITERATIONS` lớn nhất có thời gian native ≤ 3 ms (dự phòng wasm chậm hơn ~2–3 lần). Ghi số đo vào report.
- [ ] **Step 4: keytool + test** `keytool_issue_cert_verifies` (sinh 2 khóa vào thư mục tạm, cấp cert, `IssuerCert` parse lại và kiểm được bằng khóa gốc).
- [ ] **Step 5: Commit** `feat(license-format): peppered PBKDF2 password hashing and keytool (PK-W2)`

### Task 3: `portal-worker` — D1 schema, `Store`, build wasm (PK-W1 phần 1)

**Files:**
- Create: `crates/portal-worker/{Cargo.toml, wrangler.toml, package.json, migrations/0001_init.sql, src/lib.rs, src/store.rs, src/d1_store.rs, src/mem_store.rs}`

**Interfaces:**
- Produces:
  - SQL `0001_init.sql`: `accounts(id TEXT PRIMARY KEY, display_name TEXT NOT NULL, password_hash TEXT NOT NULL, status TEXT NOT NULL CHECK(status IN ('ACTIVE','BLOCKED')), failed_logins INTEGER NOT NULL DEFAULT 0, locked_until TEXT, created_at TEXT NOT NULL, updated_at TEXT NOT NULL)`; `grants(account_id TEXT NOT NULL REFERENCES accounts(id), permission TEXT NOT NULL, PRIMARY KEY(account_id, permission))`; `products(id TEXT PRIMARY KEY, app_data_id TEXT NOT NULL, display_name TEXT NOT NULL, manifest_url TEXT NOT NULL, release_key TEXT NOT NULL, permissions TEXT NOT NULL, role_templates TEXT NOT NULL)`; `audit(id INTEGER PRIMARY KEY AUTOINCREMENT, at TEXT NOT NULL, actor_account_id TEXT, action TEXT NOT NULL, target TEXT, detail TEXT)`.
  - `pub struct AccountRow { pub id: String, pub display_name: String, pub password_hash: String, pub status: String, pub failed_logins: u32, pub locked_until: Option<DateTime<Utc>> }`
  - `pub trait Store` dùng `async fn` gốc của Rust (không thêm crate `async-trait`): `account(&self, id: &str) -> Result<Option<AccountRow>, StoreError>`; `grants(&self, id: &str) -> Result<Vec<String>, StoreError>`; `record_login(&self, id: &str, ok: bool, locked_until: Option<DateTime<Utc>>) -> Result<(), StoreError>`; `products(&self) -> Result<Vec<Product>, StoreError>`; `list_accounts(&self) -> Result<Vec<AccountRow>, StoreError>`; `upsert_account(&self, row: &AccountRow) -> Result<(), StoreError>`; `set_grants(&self, id: &str, perms: &[String]) -> Result<(), StoreError>`; `audit(&self, actor: Option<&str>, action: &str, target: Option<&str>, detail: Option<&str>) -> Result<(), StoreError>`.
  - `D1Store` chỉ `#[cfg(target_arch = "wasm32")]`; `MemStore` chỉ `#[cfg(test)]` hoặc feature `test-support`.
- [ ] **Step 1:** `rustup target add wasm32-unknown-unknown`; `npm i -D wrangler` trong `crates/portal-worker`; `cargo install worker-build` nếu cần (ghi phiên bản vào report).
- [ ] **Step 2:** Viết schema, trait, `MemStore`, `D1Store`, `lib.rs` với `#[event(fetch)]` chỉ trả 404 `{"code":"NOT_FOUND"}`.
- [ ] **Step 3: Kiểm:** `cargo clippy --all-targets --locked -- -D warnings` (native) và `npx wrangler build` (wasm) đều sạch; `npx wrangler d1 migrations apply portal --local` chạy được.
- [ ] **Step 4: Commit** `feat(portal-worker): D1 schema, store and wasm build (PK-W1)`

### Task 4: `/v1/login`, `/v1/refresh`, `/v1/catalog` (PK-W1 phần 2)

**Files:**
- Create: `crates/portal-worker/src/api.rs` (thuần Rust, test được natively), `smoke.mjs`
- Modify: `src/lib.rs` (định tuyến, đọc secret, gọi `api`)

**Interfaces:**
- Consumes: Task 1 `issue_ticket`, `verify_ticket_any_product`, `sign_catalog`; Task 2 `verify_password`; Task 3 `Store`.
- Produces: `pub struct Keys { pub signing: SigningKey, pub cert: IssuerCert, pub root: VerifyingKey, pub pepper: [u8; 32] }`; `pub struct ApiResponse { pub status: u16, pub body: String }`; `pub async fn login(store: &impl Store, keys: &Keys, body: &[u8], now: DateTime<Utc>) -> ApiResponse` (body `{accountId, password}` → 200 `{"ticket": "<key>"}`); `pub async fn refresh(store, keys, body, now)` (body `{ticket}`); `pub async fn catalog(store, keys, now)` → 200 JSON catalog đã ký. Thân request > 16 KiB → 400.
- Quy tắc: sai tài khoản hoặc mật khẩu → 401 `LOGIN_FAILED`, tăng `failed_logins`; đủ 5 → `locked_until = now + 15 phút`; đang khóa → 429 `LOGIN_LOCKED` (không kiểm mật khẩu); đúng → `failed_logins = 0`; `BLOCKED` → 403 `ACCOUNT_BLOCKED` (sau khi mật khẩu đúng). Refresh: vé sai chữ ký → 401 `LOGIN_FAILED`; vé hết hạn **vẫn** làm mới được nếu tài khoản `ACTIVE` (mục đích của refresh); tài khoản không còn → 401; `BLOCKED` → 403. Quyền trong vé = `grants` hiện tại (bỏ quyền không còn trong `products.permissions`, trừ `portal:*`).

- [ ] **Step 1: Test hỏng** (dùng `MemStore`, khóa từ `tests/common` tương đương): `login_ok_returns_ticket_with_current_grants`; `login_wrong_password_401`; `login_unknown_account_401_same_body` (thân giống hệt sai mật khẩu); `five_failures_lock_for_15_minutes` (lần 6 đúng mật khẩu vẫn 429; sau 15 phút → 200); `blocked_account_403`; `refresh_returns_new_ticket_with_updated_grants`; `refresh_expired_ticket_ok_if_active`; `refresh_blocked_403`; `refresh_forged_ticket_401`; `garbage_and_oversize_body_400`; `catalog_verifies_with_root`.
- [ ] **Step 2: Chạy** → FAIL; **cài đặt**; **chạy** → PASS.
- [ ] **Step 3: Smoke trên `wrangler dev --local`:** `smoke.mjs` tạo secret thử (khóa sinh bằng `keytool` vào thư mục tạm, không commit), seed một tài khoản bằng `wrangler d1 execute --local`, gọi login → refresh → catalog, kiểm mã HTTP. Ghi lệnh và kết quả vào report.
- [ ] **Step 4: Commit** `feat(portal-worker): login, refresh and catalog endpoints (PK-W1)`

### Task 5: Admin API và audit (PK-W3)

**Files:**
- Modify: `crates/portal-worker/src/api.rs`, `src/lib.rs`

**Interfaces:**
- Produces: `pub async fn admin(store, keys, method: &str, path: &str, auth: Option<&str>, body: &[u8], now) -> ApiResponse`; header `Authorization: Ticket <key>`. Đường dẫn: `GET /v1/admin/accounts`; `POST /v1/admin/accounts` (tạo: `{id, displayName, password, permissions}`); `PATCH /v1/admin/accounts/{id}` (`{displayName?, status?, password?, permissions?}`). Không có `DELETE` (chặn thay cho xóa; không xóa lịch sử).
- Quy tắc: vé phải hợp lệ, chưa hết hạn, có `portal:admin` hoặc `portal:owner` → nếu không 401/403. Admin (không owner): chỉ cấp quyền mình đang có; không cấp `portal:owner`/`portal:admin`; không sửa tài khoản có `portal:owner`. Owner: không giới hạn, trừ không tự chặn chính mình. Quyền phải có trong `products.permissions` hoặc là `portal:admin`/`portal:owner`, nếu không 400. Mỗi thay đổi ghi `audit` (action `account.create|account.update|account.block|account.unblock|account.password|account.grants`, `detail` không chứa mật khẩu). Danh sách tài khoản không trả `password_hash`.

- [ ] **Step 1: Test hỏng:** `admin_requires_ticket_401`; `non_admin_ticket_403`; `expired_admin_ticket_401`; `admin_creates_account_with_own_permissions`; `admin_cannot_grant_permission_it_lacks_403`; `admin_cannot_grant_portal_owner_403`; `admin_cannot_edit_owner_403`; `owner_can_grant_admin`; `owner_cannot_block_self_400`; `unknown_permission_400`; `every_change_writes_audit_without_password`; `list_hides_password_hash`.
- [ ] **Step 2: Chạy** → FAIL; **cài đặt**; **chạy** → PASS; mở rộng `smoke.mjs` một lượt tạo + chặn tài khoản.
- [ ] **Step 3: Commit** `feat(portal-worker): admin account API with audit (PK-W3)`

### Task 6: README vận hành tối thiểu, tag, dừng trước khi deploy/push

**Files:** Modify `README.md` (dựng khóa bằng `keytool`, `wrangler secret put`, `wrangler d1 migrations apply`, tài khoản owner đầu tiên, cách app ghim `license-format`).

- [ ] **Step 1:** Viết README; commit `docs: operate the portal worker`; tag `license-format-v0.1.0`.
- [ ] **Step 2: Dừng, xin owner:** tạo repo GitHub `Glannt/portal-kit`, push, tạo D1 + deploy Worker trên tài khoản Cloudflare của owner (việc ra ngoài máy, không tự làm).

## Self-review

- Phủ CR-020 bản 3 / ADR-015 sửa đổi 2: vé 7 ngày, catalog ký bằng khóa Worker, manifest → Task 1; băm mật khẩu đo theo 10 ms → Task 2; D1 schema → Task 3; login/refresh/catalog, `ACCOUNT_BLOCKED` → Task 4; admin, audit, "chỉ cấp quyền mình có" → Task 5. Ngoài kế hoạch: acc-soft LIC-002…008, PSH-100…105 (kế hoạch 3, 4).
- Tự chốt (ghi vào ADR khi xong): khóa đăng nhập 5 lần / 15 phút; vé hết hạn vẫn được làm mới nếu tài khoản `ACTIVE`; không có xóa tài khoản; thân request ≤ 16 KiB; catalog cần cert scope `portal:*`.
