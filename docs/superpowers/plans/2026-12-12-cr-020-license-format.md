# CR-020 kế hoạch 1 — ADR-015 và crate `license-format` (LIC-001, PK-001, PK-002)

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:subagent-driven-development (recommended) or superpowers:executing-plans to implement this plan task-by-task. Steps use checkbox (`- [ ]`) syntax for tracking.

**Goal:** Ghi ADR-015 cho owner duyệt, rồi dựng repo `portal-kit` với crate `license-format`: ký và kiểm key `portal.license/1`, chứng chỉ người cấp, `registry.json`, `catalog.json`, `manifest.json`.

**Architecture:** Crate Rust thuần, không I/O, không mạng, không đồng hồ: mọi hàm nhận `now` và dữ liệu đã đọc. Tài liệu ký = đối tượng JSON + trường `signature`; dữ liệu đem ký = JSON chuẩn hóa (khóa sắp xếp, gọn, UTF-8) của đối tượng sau khi bỏ `signature`. Kiểm key trả `Grant` có trạng thái (`Active` / `Expired` / `Blocked` / `Superseded`); chỉ lỗi định dạng, chữ ký, chuỗi cấp, phạm vi mới là `Err`.

**Tech Stack:** Rust edition 2024, `rust-version = "1.85"`; `ed25519-dalek` 2, `serde`/`serde_json`, `base64`, `chrono` (serde), `uuid` (serde); dev: `proptest`.

**Spec:** `docs/change-requests/CR-020-offline-license-and-permissions.md` (bản 2, `APPROVED` 12/12/2026), đọc §3.1–§3.3, §3.8, §3.9.

Kế hoạch sau (không nằm ở đây): acc-soft LIC-002…LIC-008; PSH PSH-100…PSH-106. Mỗi phần một kế hoạch riêng, lập khi phần này xong.

## Global Constraints

- Thứ tự cứng: **Task 1 (ADR-015) phải `Accepted` bởi owner trước khi bắt đầu Task 2** (CR-020 §4: PK-001 phụ thuộc LIC-001).
- Repo `D:\WorkSpace\project\portal-kit` (đã `git init`, object format **sha1** — giữ nguyên để cargo git dependency đọc được; acc-soft dùng sha256).
- Lint giống acc-soft: `unsafe_code = "forbid"`, `clippy::pedantic = warn`; CI chạy `cargo fmt --check`, `cargo clippy --all-targets -- -D warnings`, `cargo test`.
- Mã lỗi: chuỗi `SCREAMING_SNAKE` ổn định qua `fn code(&self) -> &'static str`, theo mẫu `DefinitionError::code` (`crates/audit-core/src/definition_store.rs:168`).
- Định dạng: `"portal.license/1"`, `"portal.registry/1"`, `"portal.catalog/1"`, `"portal.manifest/1"`. Định dạng lạ → từ chối, không đoán.
- Quyền: `<product.id>:<code>`; `product.id` khớp `^[a-z0-9]+(-[a-z0-9]+)*$`, dài 2–32; `code` khớp `^[a-z0-9]+(\.[a-z0-9]+)*$` hoặc `*` (chỉ trong phạm vi chứng chỉ).
- Thời điểm: RFC 3339; khi ký luôn ghi UTC `Z`; khi kiểm chấp nhận mọi offset rồi đổi sang UTC. `expires_at` là **loại trừ** (`now >= expires_at` → hết hạn).
- Khóa công khai, chữ ký trong JSON: base64url không padding. Key dán vào app = base64url(JSON chuẩn hóa của cả tài liệu license đã ký).
- Không ghi SĐT, địa chỉ, MST vào bất kỳ tài liệu nào (AGENTS.md §6.3) — `Account` chỉ có `id`, `display_name`.
- URL trong catalog/manifest phải `https://`.
- Giới hạn đầu vào (dữ liệu không tin cậy): key ≤ 64 KiB; registry/catalog/manifest ≤ 4 MiB.
- Không dependency ngoài danh sách ở Tech Stack nếu ADR-015 chưa ghi.

## Review Focus

1. Key dán từ Zalo/email có khoảng trắng, xuống dòng ở đầu/cuối hoặc giữa chuỗi → vẫn nhận (bỏ mọi ký tự trắng trước khi giải base64). Test ở Task 4.
2. Đầu vào rác (không phải base64, không phải UTF-8, JSON lồng sâu, chuỗi rất dài) → `Err` có mã, không panic. Test ở Task 2 và property test Task 7.
3. Hết hạn đúng biên: `now == expires_at` → `Expired`; `expires_at` ghi `+07:00` so đúng theo UTC. Test ở Task 4.
4. Quyền trùng trong key hoặc sổ → gộp, không lỗi; quyền lạ trong tiền tố của app (key **hoặc** sổ đè quyền) → `LICENSE_UNKNOWN_PERMISSION`. Test ở Task 4, Task 5.
5. Sổ đăng ký cũ hơn (`seq` nhỏ hơn) hoặc do admin ký nhưng thu hồi admin khác / đè quyền vượt phạm vi → từ chối. Test ở Task 5.

---

### Task 1: ADR-015 (LIC-001) — trong acc-soft

**Files:**
- Create: `docs/adr/ADR-015-portal-licensing.md` (repo acc-soft, branch `feat/cr-020-portal`)
- Modify: `docs/decisions-index.md` (thêm dòng ADR-015 `Proposed`)

**Interfaces:**
- Produces: các quyết định mà Task 2–7 dùng (định dạng, mã lỗi, dependency).

- [ ] **Step 1: Kiểm giấy phép và tình trạng bảo trì từng crate trên crates.io/kho mã** — `ed25519-dalek`, `serde`, `serde_json`, `base64`, `chrono`, `uuid`, `proptest` (dev); và cho kế hoạch sau: `argon2`, `chacha20poly1305`, `keyring`. Ghi: tên, phiên bản, giấy phép (lưu ý: `ed25519-dalek` là **BSD-3-Clause**, không phải MIT/Apache như CR-020 §3.1 ghi — sửa lại trong ADR), lần phát hành gần nhất, đã audit chưa, tác động bảo mật.
- [ ] **Step 2: Viết ADR theo mẫu ADR-012** (Status `Proposed`, Date 2026-12-12, Deciders: Project owner, Change request CR-020). Mục Decision ghi: Ed25519; chuỗi gốc → chứng chỉ người cấp → key; bốn định dạng và trường của chúng (lấy từ Task 4–6 Interfaces); JSON chuẩn hóa; quy tắc ai ký gì (§3.9 mục 3); khóa phát hành riêng mỗi app; thời điểm UTC; giới hạn kích thước; repo `portal-kit` ghim tag; bảng dependency Step 1; giới hạn (§3.3 cuối: không chống bẻ khóa).
- [ ] **Step 3: Commit** `docs(adr): ADR-015 portal licensing (CR-020, LIC-001) — proposed`
- [ ] **Step 4: Dừng, đưa owner duyệt.** Owner đồng ý → đổi Status `Accepted (project owner, <ngày>)`, commit. Chưa đồng ý → không làm Task 2.

### Task 2: Workspace `portal-kit`, CI, chuẩn hóa JSON và ký/kiểm (PK-001)

**Files:**
- Create: `Cargo.toml` (workspace, `members = ["crates/license-format"]`, `[workspace.package]` edition 2024, rust-version 1.85, `license = "MIT OR Apache-2.0"`, lints như acc-soft), `LICENSE-MIT`, `LICENSE-APACHE`, `.gitignore` (`/target`), `.github/workflows/ci.yml` (push + PR mọi nhánh: fmt, clippy `-D warnings`, test)
- Create: `crates/license-format/Cargo.toml`, `src/lib.rs`, `src/error.rs`, `src/canonical.rs`
- Test: `crates/license-format/tests/canonical.rs`, `tests/common/mod.rs`

**Interfaces:**
- Produces:
  - `pub enum LicenseError` + `fn code(&self) -> &'static str`. Biến thể và mã: `TooLarge`→`LICENSE_INPUT_TOO_LARGE`, `Malformed(String)`→`LICENSE_MALFORMED`, `UnsupportedFormat(String)`→`LICENSE_FORMAT_UNSUPPORTED`, `BadSignature`→`LICENSE_SIGNATURE_INVALID`, `IssuerInvalid(String)`→`LICENSE_ISSUER_INVALID`, `ScopeExceeded(String)`→`LICENSE_SCOPE_EXCEEDED`, `UnknownPermission(String)`→`LICENSE_UNKNOWN_PERMISSION`, `NoProductAccess`→`LICENSE_NO_PRODUCT_ACCESS`, `SeqRollback { seen: u64, got: u64 }`→`DOCUMENT_SEQ_ROLLBACK`, `NotHttps(String)`→`DOCUMENT_URL_NOT_HTTPS`. `impl Display + std::error::Error`; thông điệp không chứa khóa hay nội dung key.
  - `pub(crate) fn canonical_bytes(value: &serde_json::Value) -> Vec<u8>` — khóa object sắp xếp, không khoảng trắng.
  - `pub(crate) fn sign_value(value: serde_json::Value, key: &SigningKey) -> serde_json::Value` — bỏ `signature` cũ nếu có, ký `canonical_bytes`, gắn `signature`.
  - `pub(crate) fn verify_value(value: &serde_json::Value, key: &VerifyingKey) -> Result<(), LicenseError>`.
  - `pub(crate) fn parse_limited(bytes: &[u8], max: usize) -> Result<serde_json::Value, LicenseError>`; `pub const MAX_KEY_BYTES: usize = 65_536; pub const MAX_DOC_BYTES: usize = 4 * 1024 * 1024;`
  - `pub(crate) mod b64` (serde helpers base64url no-pad cho `[u8; 32]`, `[u8; 64]`).
  - `tests/common/mod.rs`: `root() / admin() / release() / stranger() -> SigningKey` từ seed `[1;32] / [2;32] / [3;32] / [9;32]`; `t(s: &str) -> DateTime<Utc>`.

- [ ] **Step 1: Viết test hỏng** trong `tests/canonical.rs` (gọi qua `#[doc(hidden)] pub mod __test` re-export các hàm `pub(crate)` ở trên):
  - `canonical_sorts_keys_and_is_compact`: `{"b":1,"a":{"d":2,"c":3}}` → `br#"{"a":{"c":3,"d":2},"b":1}"#`.
  - `sign_then_verify_roundtrip`: ký bằng `root()`, kiểm bằng `root().verifying_key()` → `Ok`.
  - `verify_fails_after_any_field_change`: đổi một giá trị → `Err(BadSignature)`.
  - `verify_fails_with_other_key`: kiểm bằng `stranger()` → `BadSignature`.
  - `signature_field_ignored_in_signed_bytes`: ký lại tài liệu đã ký cho ra cùng chữ ký.
  - `parse_limited_rejects_oversize`: `MAX_KEY_BYTES + 1` byte → code `LICENSE_INPUT_TOO_LARGE`.
  - `parse_limited_rejects_garbage`: `b"\xff\xfe"`, `b"not json"`, `"[".repeat(10_000)` → code `LICENSE_MALFORMED`, không panic.
- [ ] **Step 2: Chạy** `cargo test -p license-format` → FAIL (chưa có hàm).
- [ ] **Step 3: Cài đặt** `error.rs`, `canonical.rs`, `lib.rs`. `serde_json` không bật `preserve_order` (Map = BTreeMap nên đã sắp xếp); `canonical_bytes = serde_json::to_vec`.
- [ ] **Step 4: Chạy** `cargo fmt --check && cargo clippy --all-targets -- -D warnings && cargo test` → tất cả PASS.
- [ ] **Step 5: Commit** `feat(license-format): workspace, CI, canonical JSON and Ed25519 signing (PK-001)`

### Task 3: Sản phẩm và quyền

**Files:**
- Create: `crates/license-format/src/permission.rs`
- Test: `crates/license-format/tests/permission.rs`

**Interfaces:**
- Produces:
  - `pub struct ProductId(String)`; `impl FromStr` (lỗi `Malformed`), `as_str()`, serde dạng chuỗi có kiểm.
  - `pub struct Permission { pub product: ProductId, pub code: String }`; `FromStr` từ `"acc-soft:workflow.run"`; `Display` ngược lại; serde dạng chuỗi; `Ord`.
  - `pub enum PermissionScope { Exact(Permission), Product(ProductId) }`; chuỗi `"acc-soft:*"` → `Product`; `fn covers(&self, p: &Permission) -> bool`.

- [ ] **Step 1: Viết test hỏng:**
  - `parses_and_prints_permission`: `"acc-soft:workflow.run"` ↔ `Permission { product: "acc-soft", code: "workflow.run" }`.
  - `rejects_bad_product_ids`: `"Acc-Soft"`, `"a"`, `"acc_soft"`, `"-acc"`, `""` (33 ký tự cũng sai) → `LICENSE_MALFORMED`.
  - `rejects_bad_codes`: `"acc-soft:"`, `"acc-soft:Workflow"`, `"acc-soft:*"` khi parse `Permission`, `"acc-soft"` (thiếu `:`) → `LICENSE_MALFORMED`.
  - `product_scope_covers_all_codes_of_that_product_only`: `"acc-soft:*"` covers `acc-soft:run.view`, không covers `app-b:run.view`.
  - `exact_scope_covers_only_itself`.
- [ ] **Step 2: Chạy** → FAIL.
- [ ] **Step 3: Cài đặt** `permission.rs` (kiểm bằng so ký tự, không thêm crate regex).
- [ ] **Step 4: Chạy** fmt/clippy/test → PASS.
- [ ] **Step 5: Commit** `feat(license-format): product ids, prefixed permissions and issuer scopes`

### Task 4: Chứng chỉ người cấp, key và kiểm key (PK-002 phần 1)

**Files:**
- Create: `crates/license-format/src/license.rs`
- Test: `crates/license-format/tests/license.rs`

**Interfaces:**
- Consumes: Task 2 (`sign_value`, `verify_value`, `parse_limited`, `LicenseError`), Task 3 (`ProductId`, `Permission`, `PermissionScope`).
- Produces:
  - `pub struct IssuerCert { pub issuer_id: String, pub public_key: [u8; 32], pub scope: Vec<PermissionScope>, pub issued_at: DateTime<Utc>, pub expires_at: Option<DateTime<Utc>>, pub signature: [u8; 64] }` (JSON: `issuerId`, `publicKey`, `scope`, `issuedAt`, `expiresAt`, `signature`).
  - `pub fn issue_cert(issuer_id: &str, public_key: &VerifyingKey, scope: Vec<PermissionScope>, issued_at: DateTime<Utc>, expires_at: Option<DateTime<Utc>>, root: &SigningKey) -> IssuerCert`.
  - `pub struct Account { pub id: String, pub display_name: String }`.
  - `pub struct LicenseDraft { pub license_id: Uuid, pub account: Account, pub permissions: Vec<Permission>, pub issued_at: DateTime<Utc>, pub expires_at: Option<DateTime<Utc>>, pub key_version: u32 }`.
  - `pub fn sign_license(draft: LicenseDraft, cert: &IssuerCert, issuer_key: &SigningKey) -> Result<String, LicenseError>` — trả key (base64url); `ScopeExceeded` nếu quyền nào ngoài `cert.scope`; `IssuerInvalid` nếu `issuer_key` không khớp `cert.public_key`.
  - `pub enum GrantStatus { Active, Expired, Blocked, Superseded }`.
  - `pub struct Grant { pub license_id: Uuid, pub account: Account, pub issuer_id: String, pub key_version: u32, pub permissions: BTreeSet<String> /* code của product này, không tiền tố */, pub status: GrantStatus }`.
  - `pub fn verify_license(key: &str, root: &VerifyingKey, product: &ProductId, known_codes: &[&str], now: DateTime<Utc>) -> Result<Grant, LicenseError>` — chưa có sổ đăng ký; Task 5 thêm `apply_registry`.
  - Thứ tự kiểm: kích thước → bỏ ký tự trắng → base64url → JSON → `format` → chữ ký gốc trên cert → `cert.issued_at <= license.issued_at` và cert còn hạn tại `license.issued_at` → chữ ký admin trên key → mọi quyền nằm trong `cert.scope` → lọc quyền của `product` → quyền lạ trong `known_codes` → rỗng thì `NoProductAccess` → `now >= expires_at` thì `Expired`.

- [ ] **Step 1: Viết test hỏng** (dựng cert bằng `issue_cert(.., root())`, key bằng `sign_license(.., admin())`; `known = ["workflow.view","workflow.run","run.view","license.view"]`):
  - `valid_key_is_active_with_codes_of_product`: quyền `acc-soft:workflow.run`, `acc-soft:run.view`, `app-b:report.view` → `Active`, `permissions == {"run.view","workflow.run"}`.
  - `key_with_whitespace_and_newlines_is_accepted`: chèn `"\n  "` ở đầu, giữa, cuối → như trên.
  - `other_products_permissions_ignored_even_if_unknown`: `app-b:anything.at.all` không gây lỗi.
  - `unknown_code_in_own_product_rejected`: `acc-soft:workflow.delete` → `LICENSE_UNKNOWN_PERMISSION`.
  - `no_permission_for_product_rejected`: chỉ `app-b:*`-quyền → `LICENSE_NO_PRODUCT_ACCESS`.
  - `duplicate_permissions_merge`.
  - `cert_signed_by_stranger_rejected`: cert ký bằng `stranger()` → `LICENSE_SIGNATURE_INVALID`.
  - `key_signed_by_other_admin_rejected`: key ký bằng `stranger()` với cert của `admin()` → `sign_license` trả `LICENSE_ISSUER_INVALID`; key ghép tay (thay chữ ký) → `verify_license` trả `LICENSE_SIGNATURE_INVALID`.
  - `scope_exceeded_rejected_at_sign_and_verify`: cert scope `["acc-soft:run.view"]`, draft có `acc-soft:workflow.run` → `sign_license` `LICENSE_SCOPE_EXCEEDED`; key ghép tay ký đúng chữ ký admin nhưng vượt scope → `verify_license` cũng `LICENSE_SCOPE_EXCEEDED`.
  - `cert_expired_before_issue_rejected`: cert `expires_at = 2026-12-01T00:00:00Z`, key `issued_at = 2026-12-02T00:00:00Z` → `LICENSE_ISSUER_INVALID`.
  - `expiry_boundary`: `expires_at = 2027-01-01T00:00:00Z`; `now = 2026-12-31T23:59:59Z` → `Active`; `now = 2027-01-01T00:00:00Z` → `Expired`.
  - `expiry_offset_compared_in_utc`: key JSON ghép tay có `expiresAt = "2027-01-01T07:00:00+07:00"` (ký lại) → hết hạn đúng lúc `2027-01-01T00:00:00Z`.
  - `no_expiry_means_never_expires`: `expires_at = None`, `now = 2100-01-01` → `Active`.
  - `unsupported_format_rejected`: `format = "portal.license/2"` (ký lại) → `LICENSE_FORMAT_UNSUPPORTED`.
  - `signing_writes_utc_z`: giải key, `issuedAt` kết thúc bằng `Z`.
- [ ] **Step 2: Chạy** → FAIL.
- [ ] **Step 3: Cài đặt** `license.rs` (serde `rename_all = "camelCase"`, `deny_unknown_fields`).
- [ ] **Step 4: Chạy** fmt/clippy/test → PASS.
- [ ] **Step 5: Commit** `feat(license-format): issuer certificates, signed keys and key verification (PK-002)`

### Task 5: Sổ đăng ký `registry.json` (PK-002 phần 2)

**Files:**
- Create: `crates/license-format/src/registry.rs`
- Test: `crates/license-format/tests/registry.rs`

**Interfaces:**
- Consumes: Task 4 (`IssuerCert`, `Grant`, `GrantStatus`, `Permission`).
- Produces:
  - `pub enum AccountStatus { Active, Blocked }` (JSON `"ACTIVE"`, `"BLOCKED"`).
  - `pub struct AccountEntry { pub account_id: String, pub status: AccountStatus, pub permissions: Option<Vec<Permission>> /* None = giữ quyền trong key */, pub key_version: u32 }`.
  - `pub enum Signer { Root, Issuer(IssuerCert) }` (JSON `{"kind":"root"}` / `{"kind":"issuer","cert":{…}}`).
  - `pub struct Registry { pub seq: u64, pub issued_at: DateTime<Utc>, pub accounts: Vec<AccountEntry>, pub revoked_issuers: Vec<String>, pub signer: Signer }`.
  - `pub fn sign_registry(reg: &Registry, key: &SigningKey) -> Result<String, LicenseError>` (JSON, `format = "portal.registry/1"`).
  - `pub fn verify_registry(json: &[u8], root: &VerifyingKey, last_seen_seq: Option<u64>) -> Result<Registry, LicenseError>` — `seq < last_seen_seq` → `SeqRollback` (bằng thì nhận); ký bởi issuer: cert phải hợp lệ dưới gốc và không tự có tên trong `revoked_issuers`; issuer **không** được có `revoked_issuers` khác rỗng (`ScopeExceeded`); mọi quyền đè của issuer phải trong scope (`ScopeExceeded`).
  - `pub fn apply_registry(grant: Grant, reg: &Registry, product: &ProductId, known_codes: &[&str]) -> Result<Grant, LicenseError>` — `issuer_id` bị thu hồi → `Blocked` (§3.9 người viết chốt: an toàn hơn); entry `Blocked` → `Blocked`; `entry.key_version > grant.key_version` → `Superseded`; `permissions = Some` → thay quyền của product bằng quyền đè (lọc, kiểm `known_codes` như Task 4; rỗng → `NoProductAccess`); không có entry → giữ nguyên. Trạng thái nặng nhất thắng theo thứ tự `Blocked > Superseded > Expired > Active`.

- [ ] **Step 1: Viết test hỏng:**
  - `root_signed_registry_verifies`, `tampered_registry_rejected` (`LICENSE_SIGNATURE_INVALID`).
  - `older_seq_rejected_equal_accepted`: `last_seen = 5`; `seq 4` → `DOCUMENT_SEQ_ROLLBACK`; `seq 5` → `Ok`.
  - `blocked_account_blocks_grant`, `blocked_wins_over_expired`.
  - `higher_key_version_supersedes`, `equal_key_version_keeps_active`.
  - `override_permissions_replace_key_permissions`: key có `workflow.run`, sổ đè `["acc-soft:run.view"]` → `{"run.view"}`.
  - `override_with_unknown_code_rejected` → `LICENSE_UNKNOWN_PERMISSION`.
  - `revoked_issuer_blocks_its_keys`.
  - `issuer_signed_registry_within_scope_accepted`; `issuer_signed_registry_revoking_issuers_rejected` và `issuer_signed_override_outside_scope_rejected` → `LICENSE_SCOPE_EXCEEDED`.
  - `oversize_registry_rejected` (`MAX_DOC_BYTES + 1`) → `LICENSE_INPUT_TOO_LARGE`.
- [ ] **Step 2: Chạy** → FAIL.
- [ ] **Step 3: Cài đặt** `registry.rs`.
- [ ] **Step 4: Chạy** fmt/clippy/test → PASS.
- [ ] **Step 5: Commit** `feat(license-format): signed account registry with rollback protection (PK-002)`

### Task 6: `catalog.json` và `manifest.json` (PK-002 phần 3)

**Files:**
- Create: `crates/license-format/src/catalog.rs`, `src/manifest.rs`
- Test: `crates/license-format/tests/catalog_manifest.rs`

**Interfaces:**
- Produces:
  - `pub struct PermissionInfo { pub code: String, pub label: String }`.
  - `pub struct Product { pub id: ProductId, pub app_data_id: String, pub display_name: String, pub manifest_url: String, pub release_key: [u8; 32], pub permissions: Vec<PermissionInfo>, pub role_templates: BTreeMap<String, Vec<String>> }` (JSON camelCase: `appDataId`, `manifestUrl`, `releaseKey`, `roleTemplates`).
  - `pub struct Catalog { pub seq: u64, pub issued_at: DateTime<Utc>, pub products: Vec<Product> }`; `sign_catalog(&Catalog, root: &SigningKey) -> Result<String, LicenseError>`; `verify_catalog(json: &[u8], root: &VerifyingKey, last_seen_seq: Option<u64>) -> Result<Catalog, LicenseError>` — chỉ khóa gốc; `id` trùng → `Malformed`; `manifestUrl` không `https://` → `NotHttps`; mã quyền trong `roleTemplates` không có trong `permissions` → `UnknownPermission`.
  - `pub struct Asset { pub name: String, pub url: String, pub sha256: String /* 64 hex thường */, pub size: u64 }`; `pub struct Manifest { pub product: ProductId, pub version: String, pub channel: String, pub assets: Vec<Asset> }`; `sign_manifest(&Manifest, release: &SigningKey)`; `verify_manifest(json: &[u8], product: &Product) -> Result<Manifest, LicenseError>` — kiểm bằng `product.release_key`; `manifest.product != product.id` → `Malformed`; URL không https → `NotHttps`; `sha256` sai dạng → `Malformed`.

- [ ] **Step 1: Viết test hỏng:** `catalog_roundtrip`; `catalog_signed_by_admin_rejected` (`LICENSE_SIGNATURE_INVALID`); `catalog_older_seq_rejected`; `duplicate_product_id_rejected`; `http_manifest_url_rejected` (`DOCUMENT_URL_NOT_HTTPS`); `role_template_with_unknown_code_rejected`; `manifest_roundtrip`; `manifest_signed_by_root_not_release_key_rejected`; `manifest_for_other_product_rejected`; `manifest_bad_sha256_rejected` (`"ABC"`, 63 ký tự, chữ hoa).
- [ ] **Step 2: Chạy** → FAIL.
- [ ] **Step 3: Cài đặt** hai tệp.
- [ ] **Step 4: Chạy** fmt/clippy/test → PASS.
- [ ] **Step 5: Commit** `feat(license-format): signed product catalog and release manifests (PK-002)`

### Task 7: Property test, tag `license-format-v0.1.0`, đưa lên GitHub

**Files:**
- Create: `crates/license-format/tests/property.rs`
- Modify: `README.md` (cách dùng: dependency ghim tag, ví dụ `verify_license`)

- [ ] **Step 1: Viết property test (proptest, 256 ca mỗi test):**
  - `any_bytes_never_panic`: mọi `Vec<u8>` ≤ 8 KiB qua `verify_license` (dạng lossy string), `verify_registry`, `verify_catalog` → trả `Ok`/`Err`, không panic.
  - `sign_verify_roundtrip_any_permissions`: tập quyền ngẫu nhiên hợp lệ của `acc-soft` trong `known` → `Active`, đúng tập.
  - `any_single_byte_flip_in_key_is_rejected_or_identical`: lật một byte của JSON đã ký → `Err` (trừ khi JSON sau khi parse không đổi).
  - `canonical_is_idempotent`: `canonical(parse(canonical(v))) == canonical(v)`.
- [ ] **Step 2: Chạy** `cargo test` → PASS (sửa code nếu property bắt lỗi; không nới property).
- [ ] **Step 3: Commit** `test(license-format): property tests` và tag `license-format-v0.1.0`.
- [ ] **Step 4: Dừng, xin owner** tạo repo GitHub riêng tư `Glannt/portal-kit` và push `main` + tag (việc công khai ra ngoài — không tự làm).

## Self-review (người lập kế hoạch)

- Phủ CR-020: §3.1 chuỗi khóa → Task 4; §3.2 trường key → Task 4; §3.3 sổ, `seq`, `key_version`, chặn → Task 5; §3.8 tiền tố, catalog, manifest, quyền lạ, quyền app khác → Task 3–6; §3.9 mục 3, 4, 9, 10 → Task 1, 5, 6, Global Constraints; PK-001, PK-002, LIC-001 → Task 1, 2, 4–7. Ngoài kế hoạch này: §3.4 danh mục quyền acc-soft (LIC-003), §3.5 mật khẩu, §3.6–§3.7 PSH, clock watermark (acc-soft giữ, crate nhận `now`).
- Người lập kế hoạch tự chốt (ghi vào ADR-015 ở Task 1): chứng chỉ admin bị thu hồi → key của admin đó `Blocked`; admin không thu hồi admin khác qua sổ; key ghi `keyVersion`; `expires_at` loại trừ.
