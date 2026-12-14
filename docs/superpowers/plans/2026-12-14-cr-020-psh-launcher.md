# CR-020 kế hoạch 4 — PSH là launcher: đăng nhập một lần, giao vé, cài và mở app từ manifest ký (LIC-008, PSH-100, PSH-101)

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:subagent-driven-development (recommended) or superpowers:executing-plans to implement this plan task-by-task. Steps use checkbox (`- [ ]`) syntax for tracking.

**Goal:** Owner phát hành acc-soft kèm `manifest.json` ký bằng khóa phát hành; PortableSoftwareHub (PSH) đăng nhập Worker một lần, ghi vé vào hộp thư của từng app đã cài, hiện danh mục ký, cài/cập nhật app từ manifest và mở app.

**Architecture:** Ba repo. `portal-kit`: thêm lệnh `keytool sign-manifest` (dùng `license_format::sign_manifest` có sẵn). `acc-soft`: script phát hành build bộ cài NSIS rồi ký manifest; đổi `productName` để khóa gỡ cài đặt trùng tên hiển thị trong danh mục. PSH (worktree `D:\WorkSpace\project\PortableSoftwareHub-portal`, nhánh `feature/portal-first-party`): module Rust `portal` (client Worker, lưu phiên SQLite, giao vé vào hộp thư, tải/kiểm manifest, cài qua pipeline tải-kiểm-cài có sẵn, tìm bản đã cài và đường dẫn chạy từ khóa Uninstall của Windows) và một màn Vue "Ứng dụng".

**Tech Stack:** portal-kit: Rust, `license-format` (cùng workspace). acc-soft: Tauri 2 bundle NSIS, PowerShell. PSH: Rust 2021 / 1.92, Tauri 2, SQLx 0.8 SQLite, `reqwest` 0.12 (đã có, `rustls-tls`), `license-format` (git `https://github.com/Glannt/portal-kit.git`, `tag = "license-format-v0.1.0"`), Vue 3 + Pinia + vitest.

**Spec:** `docs/change-requests/CR-020-offline-license-and-permissions.md` (bản 3, §3.6, §4 task PSH-100/101, LIC-008), `docs/adr/ADR-015-portal-licensing.md` (§5.3 manifest, §6, §7, các mục "Quyết định khi làm …").

## Global Constraints

- URL Worker: `https://portal-worker.tongnguyenthanhdo.workers.dev`. Khóa công khai gốc: `TiT12bqbjQfKLVF86fw7qrHnpTOT1i90CPjtHK8UUQg`. Endpoint: `POST /v1/login` `{accountId,password}` → `{ticket}`; `POST /v1/refresh` `{ticket}` → `{ticket}`; `GET /v1/catalog` → danh mục `portal.catalog/1`. Lỗi `{"code"}`: `LOGIN_FAILED` 401, `LOGIN_LOCKED` 429, `ACCOUNT_BLOCKED` 403, `BAD_REQUEST` 400, `INTERNAL` 500.
- Dòng sản phẩm hiện có trong D1: `id = acc-soft`, `appDataId = com.accsoft.kiotviet-audit`, `displayName = "Sổ Cái"`, `manifestUrl = https://github.com/Glannt/acc-soft/releases/latest/download/manifest.json`, `releaseKey = Dl26dnRNw1KIs4wIVRS3yF7qth9rDaNo6hvZAntLkkU`. Khóa bí mật phát hành ở `G:\auth_codes\portal-kit\acc-soft-release.key` (ổ ngoài của owner).
- Kiểm tài liệu chỉ qua `license-format`: `verify_catalog(json, root)`, `verify_manifest(json, product)`, `verify_ticket_any_product(key, root, now)`. Không tự viết lại logic kiểm. Danh mục, manifest ≤ 4 MiB; vé ≤ 64 KiB (ADR-015 §4).
- Hộp thư mỗi app: `%APPDATA%\<appDataId>\licenses\inbox\`. acc-soft chỉ đọc tệp `.key`/`.txt` ≤ 64 KiB, bỏ symlink.
- Mật khẩu không lưu, không log, chỉ gửi trong `POST /v1/login` qua HTTPS. Vé và khóa bí mật không vào log, không vào repo, không in ra màn hình.
- Không đọc, in hay chép nội dung khóa bí mật; script chỉ nhận đường dẫn tới tệp khóa.
- Không tự push, không tự tạo GitHub release, không ghi D1 từ xa: các bước đó owner chạy (lệnh in sẵn).
- PSH: chỉ gọi mạng tới URL Worker cố định và tới các URL `https://` có trong danh mục/manifest đã ký; không telemetry (ADR-0005 giữ nguyên cho mọi thứ khác).
- PSH: migration mới số `0010`, ADR mới số `0010` (nhánh `feature/software-intelligence-engine` đã dùng `0009` cho cả hai). Không sửa migration cũ.
- Không chạm thay đổi chưa commit trong `D:\WorkSpace\project\PortableSoftwareHub` (worktree khác của owner); chỉ làm trong `PortableSoftwareHub-portal`. Không chạm `.claude/`, `.prettierrc.json`, `.zed/` chưa track ở acc-soft.

## Quyết định agent tạm chốt — chờ owner xác nhận (ghi vào ADR ở Task 6)

- **Authenticode:** bộ cài acc-soft chưa ký Authenticode (chưa có chứng thư số). Với tài sản lấy từ manifest đã kiểm chữ ký khóa phát hành, PSH chỉ bắt buộc SHA-256 khớp; trạng thái Authenticode vẫn đọc và ghi vào nhật ký nhưng `NOTSIGNED` không chặn cài. Chữ ký hỏng (`HashMismatch`, …) vẫn chặn. Pipeline cài phần mềm bên thứ ba giữ nguyên yêu cầu Authenticode hợp lệ.
- **Tìm bản đã cài và đường dẫn chạy:** PSH đọc `HKCU\Software\Microsoft\Windows\CurrentVersion\Uninstall\<displayName của sản phẩm>`: `DisplayVersion` là bản đã cài, `DisplayIcon` (bỏ hậu tố `,<số>` nếu có) là tệp chạy. Không có khóa → chưa cài. Vì vậy acc-soft đổi `productName` thành `"Sổ Cái"` (trùng `displayName` trong danh mục) và đặt `mainBinaryName` ASCII `"so-cai"`; Task 2 kiểm trong script NSIS sinh ra.
- **Chọn tài sản:** tài sản đầu tiên của manifest có tên kết thúc `-setup.exe` (NSIS, cài lặng `/S`). Không có → app hiện "Chưa có bộ cài cho Windows".
- **Giao vé:** sau đăng nhập/làm mới, PSH ghi vé vào hộp thư của mọi sản phẩm trong danh mục đã cài (có khóa Uninstall) và vé có ít nhất một permission của sản phẩm đó. Ghi tệp tạm `<uuid>.tmp` trong hộp thư rồi đổi tên thành `<uuid>.key` để app không đọc tệp dở.
- **Làm mới:** PSH làm mới vé lúc khởi động (nền, không chặn) và mỗi 6 giờ, như acc-soft.
- **Ngoài phạm vi kế hoạch này:** ghim app, mô-đun "Quản lý tài khoản" (PSH-104), hướng dẫn vận hành (PSH-105), chống quay lui bản phát hành (ADR-015 §5.3 "chưa quyết"), ký Authenticode.

## Review Focus

1. Manifest bị tráo (URL đúng nhưng nội dung khác, hoặc manifest của sản phẩm khác, hoặc tài sản có SHA-256 khác tệp tải về): không cài, báo lỗi trung tính, tệp tạm bị xóa (Task 4).
2. Mất mạng khi mở PSH: danh mục lần trước (đã kiểm chữ ký, lưu SQLite) vẫn hiện; app đã cài vẫn mở được; không chặn chờ mạng (Task 3, Task 4).
3. Đăng xuất PSH: xóa phiên PSH; không xóa vé đã giao cho app (app tự đăng xuất riêng) — ghi rõ trong UI (Task 3, Task 5).
4. Hộp thư chưa tồn tại hoặc app chưa từng chạy (`%APPDATA%\<appDataId>` chưa có): PSH tạo thư mục hộp thư; không lỗi (Task 3).
5. Tên hiển thị có dấu ("Sổ Cái") trong đường dẫn registry và thư mục cài: đọc/ghi đúng Unicode (Task 2 kiểm trong `.nsi`, Task 4 test với tên có dấu).

---

### Task 1: `keytool sign-manifest` (portal-kit, LIC-008 phần ký)

**Repo:** `D:\WorkSpace\project\portal-kit` (nhánh `main`). **Files:** Modify `crates/keytool/src/main.rs`; Test: `crates/keytool/tests/` (theo cách test hiện có của keytool; nếu chưa có thư mục test thì thêm `tests/sign_manifest.rs` gọi binary qua `env!("CARGO_BIN_EXE_keytool")`).

**Interfaces — Produces:** lệnh `keytool sign-manifest --key <release.key> --product <id> --version <v> --channel <c> --asset <path>=<https-url> [--asset …]` in manifest JSON chuẩn (canonical, đã ký) ra stdout. SHA-256 (hex thường) và `size` tính từ tệp ở `<path>`; `name` = tên tệp. Dùng `license_format::sign_manifest`.

- [ ] Viết test: ký với khóa sinh ngẫu nhiên trong thư mục tạm, một tài sản; stdout `verify_manifest` được với `Product` có `release_key` = khóa công khai tương ứng; `sha256`/`size`/`name` đúng tệp. Test lỗi: URL `http://` → mã thoát khác 0, stderr chứa `NotHttps` hoặc thông điệp tương ứng; thiếu `--asset` → lỗi; `--asset` không có `=` → lỗi.
- [ ] Chạy test, thấy FAIL. Cài lệnh (thêm vào `allowed` flags và `match`; cập nhật dòng `usage`).
- [ ] `cargo fmt --all --check`, `cargo clippy --workspace --all-targets --locked -- -D warnings`, `cargo test --workspace --locked`.
- [ ] Cập nhật README mục keytool một dòng ví dụ. Commit `feat(keytool): sign-manifest command (LIC-008)`.

### Task 2: Phát hành acc-soft kèm manifest ký (acc-soft, LIC-008)

**Repo:** acc-soft, nhánh `feat/cr-020-portal`. **Files:** Modify `apps/desktop/src-tauri/tauri.conf.json` (`productName: "Sổ Cái"`, `mainBinaryName: "so-cai"`, `bundle.targets` giữ nguyên); Create `scripts/release.ps1`, `docs/operations/release.md` (theo thư mục docs vận hành hiện có nếu đã có tên khác).

**Interfaces — Produces:** `scripts/release.ps1 -ReleaseKey <path> -Keytool <path-to-keytool.exe>`:
1. đọc `version` từ `tauri.conf.json`;
2. `npm run tauri build -- --bundles nsis` trong `apps/desktop`;
3. tìm `target/release/bundle/nsis/*-setup.exe` của đúng bản đó (đúng một tệp, không thì dừng);
4. gọi `keytool sign-manifest --product acc-soft --channel stable --version <v> --asset <exe>=https://github.com/Glannt/acc-soft/releases/download/v<v>/<tên tệp mã hóa URL>` → ghi `manifest.json` cạnh bộ cài;
5. in (không chạy) lệnh `gh release create v<v> <exe> manifest.json --repo Glannt/acc-soft --title ... --notes ...` cho owner.

- [ ] Đổi `productName`/`mainBinaryName`. Kiểm không vỡ gì đang dùng `productName` (grep trong repo: e2e, tài liệu, title cửa sổ). Chạy `cargo test --workspace --locked`, `npx tsc --noEmit`, `npx vitest run` trong `apps/desktop`.
- [ ] Build NSIS một lần (`npm run tauri build -- --bundles nsis`). Mở script NSIS Tauri sinh ra (`target/release/nsis/x64/installer.nsi`) và ghi vào báo cáo: khóa Uninstall (`UNINSTKEY`), giá trị `DisplayName`, `DisplayVersion`, `DisplayIcon`, thư mục cài mặc định, chế độ cài (currentUser/perMachine), tên tệp bộ cài. Nếu khóa Uninstall **không** là `Software\Microsoft\Windows\CurrentVersion\Uninstall\Sổ Cái` dưới HKCU hoặc `DisplayIcon` không trỏ tới tệp chạy: dừng, báo `NEEDS_CONTEXT` kèm giá trị thật (quy tắc tìm bản đã cài ở PSH phụ thuộc vào nó).
- [ ] Viết `scripts/release.ps1` (dừng ngay khi lỗi: `$ErrorActionPreference = 'Stop'`; không in nội dung khóa). Chạy thử script với khóa **tạm** sinh bằng `keytool gen-key --out <scratch>\test-release.key` (không dùng khóa thật trên ổ G:) để chứng minh luồng chạy hết; kiểm `manifest.json` sinh ra bằng `keytool`/test nhỏ hoặc bằng `verify_manifest` với khóa công khai tạm.
- [ ] Viết `docs/operations/release.md`: các bước owner chạy (build bằng khóa thật, `gh release create`, kiểm `manifestUrl` tải được), cách xoay khóa phát hành (cập nhật `products.release_key` trong D1 — owner tự chạy). Tiếng Việt.
- [ ] Commit `feat(release): signed manifest release script (LIC-008)`.

### Task 3: PSH — ADR-0010, client Worker, phiên, giao vé (PSH-100, PSH-101 phần đăng nhập)

**Repo:** `D:\WorkSpace\project\PortableSoftwareHub-portal`, nhánh `feature/portal-first-party`. **Files:** Create `docs/architecture/adr/0010-portal-worker-https.md`, `src-tauri/migrations/0010_portal.sql`, `src-tauri/src/application/portal.rs` (hoặc thư mục `portal/` nếu dài), `src-tauri/src/infrastructure/portal_http.rs`, `src-tauri/.cargo/config.toml` hoặc `.cargo/config.toml` ở gốc workspace PSH (`[net] git-fetch-with-cli = true`); Modify `src-tauri/Cargo.toml` (`license-format` git+tag), `src-tauri/src/commands/mod.rs`, `src-tauri/src/state.rs`, `src-tauri/src/lib.rs`, `docs/architecture/adr/README.md`, `docs/engineering/ERROR-CATALOG.md`, `docs/engineering/API-CONTRACTS.md`.

**Interfaces — Produces:**
- Migration `0010_portal.sql`: `portal_session` (một dòng `id = 1` CHECK; `ticket TEXT NOT NULL`, `account_id TEXT NOT NULL`, `received_at TEXT NOT NULL`), `portal_catalog` (một dòng `id = 1`; `json TEXT NOT NULL` — danh mục đã kiểm chữ ký, `fetched_at TEXT NOT NULL`).
- `trait PortalHttp { async fn post_json(&self, path: &str, body: serde_json::Value) -> Result<(u16, serde_json::Value), PortalError>; async fn get_bytes(&self, url: &str, max: usize) -> Result<Vec<u8>, PortalError>; }`, bản thật dùng `reqwest` 0.12 sẵn có: timeout 10 s (tài liệu) và giữ `DOWNLOAD_TIMEOUT` cho bộ cài, `https_only(true)`, không theo redirect với Worker; với `get_bytes` của tài sản GitHub cho phép redirect **chỉ** sang `https://` (GitHub release trả 302 tới `objects.githubusercontent.com`).
- `pub struct PortalView { account_id: Option<String>, display_name: Option<String>, expires_at: Option<String>, products: Vec<ProductView> }` (`serde(rename_all = "camelCase")`); `ProductView { id, display_name, installed_version: Option<String>, latest_version: Option<String>, can_install: bool, can_update: bool, can_open: bool }` — Task 4 điền các trường cài đặt; Task 3 để `None`/`false`.
- Lệnh Tauri: `portal_status() -> PortalView`, `portal_login(account_id, password) -> PortalView`, `portal_logout() -> PortalView`, `portal_refresh() -> PortalView`.
- Hàm `deliver_tickets(ticket: &str, catalog: &Catalog, appdata: &Path, installed: impl Fn(&Product) -> bool) -> DeliveryReport { delivered: Vec<ProductId>, skipped: Vec<ProductId> }`.
- Mã lỗi ổn định (ghi `ERROR-CATALOG.md`): `PORTAL_LOGIN_FAILED`, `PORTAL_LOGIN_LOCKED`, `PORTAL_ACCOUNT_BLOCKED`, `PORTAL_NETWORK_UNAVAILABLE`, `PORTAL_DOCUMENT_INVALID` (danh mục/manifest/vé không qua kiểm), `PORTAL_SIGNED_OUT`. Theo kiểu `AppError` hiện có.

- [ ] Viết ADR-0010: PSH được gọi HTTPS tới URL Worker cố định (đăng nhập, làm mới, danh mục) và tải manifest/tài sản từ URL `https://` trong tài liệu đã ký; không gửi dữ liệu máy, không telemetry; mật khẩu/vé không log; ADR-0005 vẫn áp dụng cho mọi thứ khác. Ghi các quyết định ở mục "Quyết định agent tạm chốt" liên quan tới PSH, trạng thái `Proposed — chờ owner`.
- [ ] Test (giả `PortalHttp`): đăng nhập 200 → lưu phiên, vé kiểm được bằng `verify_ticket_any_product`; 401/429/403 → đúng mã; vé giả (ký bằng khóa khác) → `PORTAL_DOCUMENT_INVALID`, không lưu; làm mới 403 → xóa phiên PSH, mã `PORTAL_ACCOUNT_BLOCKED`; mất mạng → giữ phiên và danh mục lưu; danh mục ký sai → giữ bản lưu cũ; danh mục > 4 MiB → từ chối. `deliver_tickets`: chỉ sản phẩm đã cài và vé có permission của sản phẩm đó; tạo thư mục hộp thư nếu chưa có; tệp cuối là `.key`, không còn `.tmp`; tên `appDataId` chứa `..`, `/`, `\` hoặc ký tự cấm → bỏ qua (không ghi ra ngoài `%APPDATA%`).
- [ ] Chạy test thấy FAIL, cài, rồi chạy lại. Khởi động: đọc phiên + danh mục lưu; làm mới nền (không chặn) rồi mỗi 6 giờ; sau đăng nhập/làm mới thành công → tải lại danh mục → `deliver_tickets`. Ghi `audit_events` theo bảng hiện có: `portal.login`, `portal.refresh`, `portal.deliver` (chỉ id tài khoản, id sản phẩm, số tệp; không vé, không tên hiển thị).
- [ ] Kiểm tra của PSH (theo CI/`package.json`): `cargo fmt --check`, `cargo clippy --all-targets -- -D warnings`, `cargo test` trong `src-tauri`; `npm run typecheck`, `npm test`.
- [ ] Commit `feat(portal): Worker sign-in, session and ticket delivery (PSH-100, PSH-101)`.

### Task 4: PSH — danh mục, cài/cập nhật và mở app từ manifest (PSH-101)

**Files:** Modify `src-tauri/src/application/portal.rs` (hoặc `portal/install.rs`), `src-tauri/src/application/update.rs` (tách `download_and_verify` để dùng chung, thêm tham số chính sách Authenticode), `src-tauri/src/infrastructure/security.rs` nếu cần, `src-tauri/src/commands/mod.rs`; Create module đọc registry Uninstall (dùng API Windows có sẵn trong dependency hiện tại nếu có; nếu phải thêm crate — ví dụ `winreg` — ghi lý do, license, bảo trì vào báo cáo).

**Interfaces — Consumes:** Task 3 `PortalHttp`, `portal_catalog`, `PortalView/ProductView`. **Produces:**
- `fn installed_app(display_name: &str) -> Option<InstalledApp { version: String, exe: PathBuf }>` (đọc HKCU Uninstall như mục "Quyết định"; sau trait để test được).
- `async fn fetch_manifest(http, product: &Product) -> Result<Manifest, PortalError>` (`get_bytes(manifest_url, 4 MiB)` → `verify_manifest`).
- `fn pick_asset(m: &Manifest) -> Option<&Asset>` (tên kết thúc `-setup.exe`).
- Lệnh Tauri: `portal_install(product_id) -> PortalView` (cài mới hoặc cập nhật: tải tài sản → SHA-256 phải khớp manifest → Authenticode theo chính sách tài sản cổng → chạy `silent_argv(Nsis, …)` qua đường chạy tiến trình hiện có → kiểm lại `installed_app` có `version == manifest.version` → giao vé cho sản phẩm đó), `portal_open(product_id) -> ()` (chạy `exe` của `installed_app`, không đối số, không shell).
- `ProductView` điền: `installed_version`, `latest_version` (từ manifest, nếu tải được), `can_install` (chưa cài, có vé có permission sản phẩm, có tài sản), `can_update` (đã cài, phiên bản manifest khác phiên bản đã cài), `can_open` (có `exe` tồn tại).

- [ ] Test: manifest của sản phẩm khác → `PORTAL_DOCUMENT_INVALID`; manifest URL http → từ chối; SHA-256 tài sản lệch → không chạy bộ cài, xóa tệp tạm; `NOTSIGNED` + SHA khớp → được cài (tài sản cổng); `NOTSIGNED` vẫn chặn ở pipeline bên thứ ba (test cũ còn pass); không có `-setup.exe` → `can_install = false`; `installed_app` với tên có dấu "Sổ Cái" và `DisplayIcon` dạng `"C:\…\so-cai.exe",0` → đúng đường dẫn; không có khóa → `None`; cài xong mà `installed_app` không thấy đúng phiên bản → lỗi, báo trung tính. So sánh phiên bản: chuỗi khác nhau là "có bản khác" (không tự suy luận mới/cũ — chống quay lui là "chưa quyết").
- [ ] Chạy test thấy FAIL, cài, chạy lại. Ghi `audit_events`: `portal.install` (product, from/to version, sha256, signature status, kết quả), `portal.open`.
- [ ] Kiểm tra như Task 3. Commit `feat(portal): install, update and open apps from signed manifests (PSH-101)`.

### Task 5: PSH — màn "Ứng dụng" (Vue)

**Files:** Create `src/views/AppsView.vue`, store hoặc mở rộng `src/stores/app.ts` theo mẫu hiện có, test vitest; Modify `src/router/*` và điều hướng sidebar hiện có.

- [ ] Màn hình: chưa đăng nhập → form tài khoản + mật khẩu (`type=password`, xóa sau khi gửi, không lưu state, nút khóa khi đang gửi, Enter gửi); đã đăng nhập → tên tài khoản, hạn vé (định dạng ngày giờ theo cách PSH đang dùng), nút "Làm mới", "Đăng xuất" (ghi chú: "Đăng xuất PSH không đăng xuất các app đã mở"); danh sách sản phẩm: tên, bản đã cài, bản mới nhất, nút "Cài", "Cập nhật", "Mở" theo `can_*`; trạng thái đang cài; lỗi theo mã → câu tiếng Việt trung tính. Dùng component UI sẵn có của PSH (shadcn-vue theo `components.json`).
- [ ] Vitest: map mã lỗi → câu; form không giữ mật khẩu sau khi gửi; nút theo `can_*`. `npm run typecheck`, `npm test`.
- [ ] Commit `feat(ui): Apps view for portal sign-in, install and open (PSH-101)`.

### Task 6: Tài liệu và trạng thái

**Files:** acc-soft: `docs/change-requests/CR-020-offline-license-and-permissions.md` (LIC-008, PSH-100, PSH-101 → `IN_REVIEW`; thêm câu hỏi mở cho các quyết định ở mục "Quyết định agent tạm chốt"), `docs/adr/ADR-015-portal-licensing.md` (mục "Quyết định khi làm LIC-008, PSH-100/101 (… ) — chờ owner xác nhận"), `tasks.md` (LIC-008 `IN_REVIEW`). PSH: `docs/engineering/IMPLEMENTATION-STATUS.md`, `docs/architecture/adr/README.md`.

- [ ] Ghi đúng những gì code làm (không ghi điều code không làm); trạng thái không đổi thành `APPROVED`. Không sửa `spec.md`, `business-rules.md`, `plan.md`.
- [ ] Commit mỗi repo: `docs(cr-020): record LIC-008, PSH-100/101 decisions` / `docs(portal): status and ADR index`.

## Kiểm tra cuối (owner chạy tay sau khi merge từng nhánh)

1. Owner chạy `scripts/release.ps1` với khóa thật trên ổ G:, rồi lệnh `gh release create` in ra. Expected: `https://github.com/Glannt/acc-soft/releases/latest/download/manifest.json` tải được.
2. Mở PSH (`npm run tauri dev` trong `PortableSoftwareHub-portal`), đăng nhập owner. Expected: danh mục hiện "Sổ Cái", nút "Cài".
3. Bấm "Cài". Expected: cài lặng xong, nút đổi thành "Mở", hộp thư `%APPDATA%\com.accsoft.kiotviet-audit\licenses\inbox\processed\` có vé sau khi mở app; acc-soft vào thẳng, không hỏi mật khẩu.

## Self-review

- Phủ spec: §3.6 giao vé (Task 3), danh mục/cài/cập nhật/mở từ danh mục ký + manifest (Task 4), PSH-100 (Task 3), LIC-008 (Task 1–2). Ghim app, PSH-104, PSH-105: ngoài phạm vi, đã ghi.
- Tên dùng chéo task: `PortalHttp`, `PortalView`, `ProductView`, `deliver_tickets`, `installed_app`, `fetch_manifest`, `pick_asset`, `portal_*` — thống nhất giữa Task 3–5.
- Thứ tự: Task 1 trước Task 2 (script cần lệnh ký); Task 3 trước 4, 4 trước 5. Task 1–2 độc lập với Task 3–5 trừ kiểm tra cuối.
