# ADR-015 — Vé ký số, Worker trên Cloudflare D1, danh mục và manifest của cổng nhiều sản phẩm

- **Status:** Accepted (project owner, 12/12/2026, bản sửa đổi 2 theo CR-020 bản 3); sửa đổi 3 theo CR-039 (owner duyệt 17/12/2026), xem mục "Sửa đổi 3"
- **Date:** 2026-12-12
- **Deciders:** Project owner
- **Change request:** [`CR-020`](../change-requests/CR-020-offline-license-and-permissions.md) bản 3 (§3, §6; task LIC-001); bản 4 và [`CR-039`](../change-requests/CR-039-launcher-sso-admin-keys.md) (task LIC-024)
- **Related:** ADR-001…005 (Tauri/Rust, SQLite, tiền số nguyên), `AGENTS.md` §2 (thêm dependency), §6.3 (dữ liệu cá nhân), §10, §12

> **Owner cần đọc kỹ / cần quyết**
> - Chặn một tài khoản tới máy **tối đa 7 ngày sau**: máy online biết ở lần làm mới kế; máy offline giữ vé cũ đến khi vé hết hạn.
> - **Đăng nhập lần đầu cần mạng.** Cloudflare gián đoạn thì người dùng vẫn làm việc cho tới khi vé hết hạn.
> - Vé hết hạn đúng thời điểm ghi trong vé. Ví dụ vé hạn 01/01/2027 00:00 UTC thôi dùng lúc 07:00 giờ Việt Nam ngày 01/01/2027.
> - Khóa ký của Worker nằm trên Cloudflare (Worker secret). Lộ khóa này thì kẻ giữ nó tạo được vé cho đến khi owner đổi chứng chỉ; **khóa gốc không nằm trên Worker**. Đổi khóa Worker = owner ký chứng chỉ mới, không build lại app.
> - Vé không chứa số điện thoại, địa chỉ, mã số thuế; chỉ có mã tài khoản, tên hiển thị, quyền.
> - Đây là kiểm soát truy cập thông thường, không chống được người cố tình bẻ khóa.
> - Còn "chưa quyết": thuật toán băm mật khẩu (đo ở PK-W2); chu kỳ làm mới vé; chi tiết chống lùi đồng hồ; thu hồi chứng chỉ Worker trước khi hết hạn; có kiểm `expiresAt - issuedAt` đúng 7 ngày khi xác minh hay không; quy tắc admin ngoài "chỉ cấp quyền mình có"; chống quay lui bản phát hành của app; chọn phiên bản thư viện ký số.
> - Phần dưới đây là phụ lục kỹ thuật cho người code; owner không cần đọc hết.

## Context

CR-020 bản 3 cho acc-soft và các app sau này một cổng chung: một tài khoản, nhiều sản phẩm. Tài khoản và quyền nằm trên Cloudflare D1; một Worker (Rust, `portal-worker`) cấp **vé** ký số hạn 7 ngày; app tự kiểm vé bằng chữ ký nên chạy offline trong hạn. PortableSoftwareHub (PSH) là launcher. Ba loại tài liệu ký số dùng chung một định dạng cho Worker, PSH và các app: vé, danh mục sản phẩm, manifest phát hành. ADR ghi định dạng, chữ ký, ai ký gì, mã lỗi, dependency. Không thêm hành vi nghiệp vụ ngoài CR-020; chỗ CR im lặng ghi là "chưa quyết".

ADR cũng sửa CR-020 cũ ở chỗ ghi `ed25519-dalek` "đã audit": chưa kiểm được, ghi "chưa kiểm". `ed25519-dalek` có giấy phép **BSD-3-Clause**, cho phép dùng thương mại, chỉ yêu cầu giữ thông báo bản quyền; không cản trở `portal-kit` (MIT/Apache-2.0) phụ thuộc vào nó.

## Options considered

1. **Chỉ máy chủ trực tuyến, mỗi lần mở app hỏi máy chủ.** Loại: app phải chạy được khi mất mạng.
2. **Tệp tĩnh ký số do owner/admin ký bằng nhiều khóa.** Phương án bản 2; owner bỏ vì quản trị khóa phức tạp (xem "Thay đổi so với bản 2").
3. **D1 + Worker cấp vé ký số hạn 7 ngày, Worker có chứng chỉ do khóa gốc ký offline (chọn).** App chỉ nhúng khóa công khai gốc; chặn tài khoản có hiệu lực qua câu trả lời làm mới và hết hạn vé.
4. **Định dạng token có sẵn (JWT/PASETO).** Chưa đánh giá; không chọn vì cần chuỗi chứng chỉ và JSON chuẩn hóa riêng. Chưa quyết gì thêm.

## Decision

Phương án 3.

### 1. Thuật toán và chuỗi tin cậy

- Chữ ký **Ed25519**. Khóa công khai và chữ ký mã hóa **base64url không padding**.
- Chuỗi: khóa gốc (owner, offline) ký **IssuerCert** của Worker → khóa Worker ký **vé**. Phạm vi `scope` của chứng chỉ là danh sách quyền có tiền tố hoặc `<product.id>:*` (ví dụ `acc-soft:*`, `portal:*`).
- Khóa bí mật gốc không nằm trên máy người dùng, trong repo, hay trên Worker. Khóa Worker là Worker secret; đổi khóa = chứng chỉ mới, không build lại app.
- Mỗi app chỉ nhúng khóa công khai gốc; chứng chỉ đi kèm trong vé.
- Mỗi app có **khóa phát hành riêng** (`release_key` trong bảng `products`), tách khỏi khóa gốc và khóa Worker, dùng để ký manifest của app đó.

### 2. JSON chuẩn hóa và vé dán/ghi vào app

- JSON chuẩn hóa: khóa sắp xếp **đệ quy ở mọi cấp**, gọn, UTF-8; thoát chuỗi theo đầu ra mặc định của `serde_json`; số **chỉ là số nguyên**.
- Dữ liệu đem ký = đối tượng JSON sau khi **bỏ trường `signature` ở cấp cao nhất**, rồi chuẩn hóa. Chứng chỉ lồng bên trong giữ `signature` của nó.
- Vé dạng chuỗi = base64url (không padding) của JSON chuẩn hóa của cả tài liệu đã ký; khi kiểm, bỏ ký tự trắng trước khi giải mã.
- Giới hạn kích thước: **vé ≤ 64 KiB**; **danh mục, manifest ≤ 4 MiB**. Quá giới hạn → `LICENSE_INPUT_TOO_LARGE`.
- Định dạng lạ → từ chối, không đoán.

### 3. Thời điểm

- RFC 3339. Khi **ký** ghi UTC hậu tố `Z`; khi **kiểm** chấp nhận mọi offset rồi đổi sang UTC. Hiển thị theo múi giờ nghiệp vụ ở lớp giao diện.
- `expiresAt` **loại trừ**: `now >= expiresAt` là hết hạn. Vé bắt buộc có `expiresAt` = `issuedAt` + 7 ngày; thiếu → `LICENSE_MALFORMED`. Có kiểm khoảng 7 ngày khi xác minh hay không: chưa quyết.

### 4. Quyền

- Dạng `<product.id>:<code>`. `product.id` khớp `^[a-z0-9]+(-[a-z0-9]+)*$`, dài 2–32. `code` khớp `^[a-z0-9]+(\.[a-z0-9]+)*$`.
- Ký tự `*` (`<product.id>:*`) chỉ hợp lệ trong `scope` của chứng chỉ, không hợp lệ trong vé.
- Mỗi app chỉ đọc quyền có tiền tố của nó. Quyền lạ trong tiền tố của nó → `LICENSE_UNKNOWN_PERMISSION`. Quyền trùng → gộp. Vé không còn quyền nào của app → `LICENSE_NO_PRODUCT_ACCESS`.
- Tiền tố `portal` dành riêng cho quyền quản trị cổng (`portal:admin`, `portal:owner`, `portal:products` từ sửa đổi 3), không phải app trong danh mục.

### 5. Ba định dạng

`format`: `portal.license/1`, `portal.catalog/1`, `portal.manifest/1`. Giá trị khác → `LICENSE_FORMAT_UNSUPPORTED`. Tên trường JSON camelCase, struct dùng `rename_all = "camelCase"` và `deny_unknown_fields`. Giá trị `[u8; 32]` / `[u8; 64]` mã hóa base64url.

**5.1. `portal.license/1` (vé)**

| Trường                  | Nội dung                                                      |
| ----------------------- | ------------------------------------------------------------- |
| `format`                | `"portal.license/1"`                                          |
| `licenseId`             | UUID của vé                                                   |
| `account`               | `{ id, displayName }`; không SĐT, địa chỉ, MST (`AGENTS.md` §6.3) |
| `permissions`           | danh sách quyền có tiền tố                                    |
| `issuedAt`, `expiresAt` | `expiresAt` bắt buộc                                          |
| `issuer`                | IssuerCert của Worker                                         |
| `signature`             | chữ ký của khóa Worker                                        |

`IssuerCert`: `issuerId`, `publicKey`, `scope`, `issuedAt`, `expiresAt` (tùy chọn), `signature` (của khóa gốc).

Thứ tự kiểm: kích thước → bỏ ký tự trắng → base64url → JSON → `format` → chữ ký gốc trên chứng chỉ → `cert.issuedAt <= ticket.issuedAt` và chứng chỉ còn hạn tại `ticket.issuedAt` → chữ ký Worker trên vé → mọi quyền nằm trong `cert.scope` → lọc quyền của sản phẩm → quyền lạ → rỗng thì `LICENSE_NO_PRODUCT_ACCESS` → `now >= expiresAt` thì hết hạn.

Hết hạn và "bị chặn" là **trạng thái của quyền** trong app, không phải lỗi phân tích tài liệu. "Bị chặn" do Worker trả HTTP 403 mã `ACCOUNT_BLOCKED` ở `/v1/refresh`, không nằm trong vé. Mã hiển thị trong giao diện cho hai trạng thái này: chưa quyết.

**5.2. `portal.catalog/1`**

| Trường                | Nội dung                                                                                                                                   |
| --------------------- | ------------------------------------------------------------------------------------------------------------------------------------------ |
| `format`              | `"portal.catalog/1"`                                                                                                                       |
| `issuedAt`            | thời điểm ký (không có `seq`)                                                                                                              |
| `products[]`          | `id`, `appDataId`, `displayName`, `manifestUrl`, `releaseKey`, `permissions[] = { code, label }`, `roleTemplates` (vai trò → danh sách mã quyền) |
| `issuer`, `signature` | IssuerCert của Worker; chữ ký của khóa Worker                                                                                              |

Kiểm: `id` trùng → `LICENSE_MALFORMED`; `manifestUrl` không `https://` → `DOCUMENT_URL_NOT_HTTPS`; mã quyền trong `roleTemplates` không có trong `permissions` → `LICENSE_UNKNOWN_PERMISSION`. Chuỗi kiểm cert như §5.1.

**5.3. `portal.manifest/1`**

| Trường               | Nội dung                                                                                        |
| -------------------- | ----------------------------------------------------------------------------------------------- |
| `format`             | `"portal.manifest/1"`                                                                           |
| `product`            | `product.id`                                                                                    |
| `version`, `channel` | chuỗi                                                                                           |
| `assets[]`           | `{ name, url, sha256, size }`; `sha256` 64 ký tự hex thường; `url` bắt buộc `https://`           |
| `signature`          | chữ ký của **khóa phát hành** của app (`releaseKey` trong danh mục)                              |

Kiểm bằng `releaseKey` của sản phẩm (không phải khóa gốc); `product` khác → `LICENSE_MALFORMED`; URL không https → `DOCUMENT_URL_NOT_HTTPS`; `sha256` sai dạng → `LICENSE_MALFORMED`. Manifest không có `seq`; chống quay lui bản phát hành: **chưa quyết**.

### 6. Ai ký gì

| Tài liệu                      | Người ký                                  |
| ----------------------------- | ----------------------------------------- |
| IssuerCert của Worker         | khóa gốc (owner, offline)                 |
| Vé `portal.license/1`         | khóa Worker; quyền trong vé nằm trong `scope` |
| Danh mục `portal.catalog/1`   | khóa Worker                               |
| Manifest `portal.manifest/1`  | khóa phát hành của chính app đó           |

### 7. Worker, D1 và PSH (tóm tắt quyết định)

- D1 giữ `accounts`, `grants`, `products`, `audit` (cột ghi ở CR-020 §3.3). Worker `portal-worker` (workers-rs) nằm ở repo `portal-kit`, **dùng lại `license-format`** để vé không lệch định dạng.
- Endpoint: `POST /v1/login`, `POST /v1/refresh` (tài khoản không `ACTIVE` → 403 `ACCOUNT_BLOCKED`), `GET /v1/catalog`, `/v1/admin/accounts` (cần vé có `portal:admin` hoặc `portal:owner`). Admin chỉ cấp quyền mình có; owner cấp bất kỳ; quy tắc khác: chưa quyết. `audit` không chứa dữ liệu cá nhân.
- Mật khẩu băm trong D1, admin đặt lại. Thuật toán: **chưa quyết**, phải vừa 10 ms CPU/yêu cầu của Workers Free; ứng viên PBKDF2-SHA256 qua WebCrypto, argon2 tham số thấp; đo ở PK-W2.
- App: vé còn hạn → chạy offline; làm mới khi có mạng (chu kỳ chưa quyết); vé hết hạn không mạng hoặc Worker báo bị chặn → chỉ xem (`run.view`, `license.view`); lưu thời điểm lớn nhất từng thấy để chống lùi đồng hồ (chi tiết chưa quyết).
- PSH là launcher: ghi vé vào `%APPDATA%\<appDataId>\licenses\inbox\` của từng app đã cài; mô-đun quản trị chỉ hiện với `portal:admin`/`portal:owner`. PSH gọi Worker qua HTTPS cần ADR riêng ở PSH (PSH-100). Đăng nhập chỉ ở launcher, quản trị và khóa phát hành trong PSH: xem "Sửa đổi 3".
- Hạn mức miễn phí (developers.cloudflare.com, đọc 12/12/2026): Workers Free 100.000 yêu cầu/ngày, 10 ms CPU/yêu cầu; D1 Free 5 triệu dòng đọc/ngày, 100.000 dòng ghi/ngày, 5 GB lưu trữ (500 MB/cơ sở dữ liệu); giới hạn áp dụng từ 01/09/2026.

### 8. Mã lỗi ổn định

Thông điệp không chứa khóa hay nội dung vé.

| Mã                           | Khi nào                                                                                              |
| ---------------------------- | ---------------------------------------------------------------------------------------------------- |
| `LICENSE_INPUT_TOO_LARGE`    | quá giới hạn kích thước (§2)                                                                         |
| `LICENSE_MALFORMED`          | không đọc được base64url/JSON, thiếu trường (kể cả `expiresAt` của vé), dạng quyền/mã sản phẩm sai, `id` trùng, `sha256` sai dạng, manifest của sản phẩm khác |
| `LICENSE_FORMAT_UNSUPPORTED` | `format` lạ                                                                                          |
| `LICENSE_SIGNATURE_INVALID`  | chữ ký sai, hoặc sai người ký                                                                        |
| `LICENSE_ISSUER_INVALID`     | chứng chỉ không hợp lệ tại thời điểm cấp, hoặc khóa ký không khớp chứng chỉ                           |
| `LICENSE_SCOPE_EXCEEDED`     | quyền ngoài `scope` của chứng chỉ                                                                    |
| `LICENSE_UNKNOWN_PERMISSION` | quyền lạ trong tiền tố của app, hoặc trong `roleTemplates`                                           |
| `LICENSE_NO_PRODUCT_ACCESS`  | không còn quyền nào của sản phẩm                                                                     |
| `DOCUMENT_URL_NOT_HTTPS`     | URL không phải `https://`                                                                            |
| `ACCOUNT_BLOCKED`            | Worker trả 403 ở `/v1/refresh`: tài khoản không `ACTIVE` (mã của Worker, không phải của thư viện kiểm vé) |

### 9. Dependency

Kiểm trên crates.io ngày 12/12/2026 (API công khai). "Đã audit" chỉ ghi khi tìm thấy bằng chứng; chưa tìm thì ghi "chưa kiểm". Task chọn dải phiên bản cụ thể trong `Cargo.toml` và cập nhật bảng nếu khác.

| Crate            | Dùng trong                                   | Phiên bản (12/12/2026) | Giấy phép            | Phát hành gần nhất | Đã audit     | Tác động bảo mật / lý do                                                                                  |
| ---------------- | -------------------------------------------- | ---------------------- | -------------------- | ------------------ | ------------ | --------------------------------------------------------------------------------------------------------- |
| `ed25519-dalek`  | `license-format`                             | 3.0.0                  | **BSD-3-Clause**     | 2026-07-06         | chưa kiểm    | Ký/kiểm Ed25519; quyết định độ tin cậy cả chuỗi. Chạy được trong Worker (wasm) hay không: chưa kiểm       |
| `serde`          | `license-format`                             | 1.0.230                | MIT OR Apache-2.0    | 2026-12-08         | không áp dụng | Tuần tự hóa                                                                                              |
| `serde_json`     | `license-format`                             | 1.0.157                | MIT OR Apache-2.0    | 2026-12-07         | không áp dụng | Đọc JSON không tin cậy; DoS bị chặn bằng giới hạn kích thước (§2)                                         |
| `base64`         | `license-format`                             | 0.23.1                 | MIT OR Apache-2.0    | 2026-08-04         | chưa kiểm    | base64url không padding                                                                                   |
| `chrono`         | `license-format`                             | 0.4.46                 | MIT OR Apache-2.0    | 2026-12-10         | không áp dụng | Thời điểm RFC 3339, đổi sang UTC                                                                         |
| `uuid`           | `license-format`                             | 1.29.3                 | Apache-2.0 OR MIT    | 2026-11-17         | không áp dụng | `licenseId`                                                                                              |
| `proptest` (dev) | kiểm thử                                     | 1.12.0                 | MIT OR Apache-2.0    | 2026-10-10         | không áp dụng | Chỉ dev-dependency                                                                                       |
| `worker`         | `portal-worker` (workers-rs)                 | 0.9.0 (bản ổn định cao nhất, crates.io 12/12/2026) | Apache-2.0 | chưa kiểm | chưa kiểm | Chạy Worker bằng Rust/wasm, kho `cloudflare/workers-rs`. Ngày phát hành, tình trạng bảo trì, audit: chưa kiểm; cần xác nhận khi làm PK-W1 |

Thuật toán băm mật khẩu: chưa quyết nên chưa thêm crate nào (PBKDF2 qua WebCrypto không cần crate; nếu chọn argon2 thì bổ sung dòng vào bảng này ở PK-W2). Việc `cargo audit`/`cargo deny` và duyệt từng dependency vẫn phải làm trước khi phát hành bản đầu (`AGENTS.md` §2, §13).

### 10. Giới hạn

Kiểm soát truy cập thông thường, không chống bẻ khóa:

- Chặn tài khoản tới máy tối đa 7 ngày sau; đăng nhập lần đầu cần mạng.
- Người có quyền quản trị Windows và sửa được bản cài vẫn vượt được kiểm tra cục bộ.
- Một tài khoản dùng được nhiều máy (CR-020 Q-20.3).
- Danh mục và manifest không chứa bí mật; không ai sửa được nội dung đã ký.

## Consequences

- Task PK-002b, PK-W1…W3 và LIC-002…LIC-008 có đủ định dạng, mã lỗi, dependency để làm. Đổi định dạng sau này là việc của CR mới vì mọi app phải đổi cùng lúc; `format` có số phiên bản để app từ chối định dạng lạ.
- Thêm app mới chỉ là thêm một dòng ở `products`; không build lại PSH, không đổi định dạng vé.
- Chưa quyết (theo dõi): các mục trong khung "Owner cần đọc kỹ / cần quyết".
- ADR được chủ dự án duyệt trước khi làm PK-002b (`AGENTS.md` §12).

## Quyết định khi làm PK-002b, PK-W1…W3 (12/12/2026) — chờ owner xác nhận

Do agent chốt trong lúc làm kế hoạch 2 (kế hoạch đã làm xong, gộp vào `docs/history.md` §7). Chưa phải quyết định của owner; owner duyệt hoặc yêu cầu đổi.

- **Mật khẩu:** PBKDF2-HMAC-SHA256, khóa = HMAC-SHA256(pepper, mật khẩu), 10.000 vòng (đo native 1,2–2 ms; trên Worker thật chưa đo), pepper là secret Worker. Thấp hơn nhiều khuyến nghị OWASP (600.000); bù bằng pepper và khóa đăng nhập. Chuỗi băm ghi số vòng; số vòng > 100.000 bị từ chối (chống tốn CPU).
- **Khóa đăng nhập:** 5 lần sai liên tiếp → khóa 15 phút (`LOGIN_LOCKED`), kể cả khi lần sau đúng; hết khóa thì đếm lại từ 0. Rủi ro chấp nhận: mã 429 cho biết tài khoản có tồn tại; người biết id có thể cố tình làm khóa tài khoản.
- **Làm mới vé:** chỉ nhận vé do khóa Worker **hiện tại** ký (đổi khóa Worker → mọi người đăng nhập lại); vé hết hạn vẫn làm mới được nếu tài khoản `ACTIVE` và vé cấp chưa quá **30 ngày** (giới hạn khi không dùng: vé mới có `issuedAt` mới, nên máy làm mới đều đặn thì không phải nhập lại mật khẩu; giới hạn cứng tính từ lần đăng nhập: chưa quyết). Quyền trong vé mới = quyền hiện có trong D1, bỏ mã không còn trong danh mục hoặc ngoài `scope` của chứng chỉ Worker. Đổi mật khẩu không thu hồi vé đang có; muốn cắt ngay thì chặn tài khoản.
- **Admin:** admin (không phải owner) chỉ cấp/bỏ quyền mình đang có; không cấp `portal:*`; không sửa tài khoản có `portal:owner`/`portal:admin`, kể cả chính mình; chỉ sửa tài khoản mà mọi quyền của nó admin cũng có (chống đặt lại mật khẩu để mượn quyền). Quyền admin xét theo D1 lúc gọi, không theo vé. Owner không tự chặn mình; không thao tác nào được làm portal mất owner `ACTIVE` cuối cùng. Không có xóa tài khoản. Mỗi thay đổi ghi `audit` trong cùng một batch D1; `audit` không chứa mật khẩu hay tên hiển thị.
- **Giới hạn đầu vào:** thân request ≤ 16 KiB; id 1–64 ký tự `[a-z0-9._-]`; tên hiển thị 1–100 ký tự, không ký tự điều khiển/bidi; mật khẩu 8–256 ký tự.
- **Mã lỗi HTTP của Worker** (thân `{"code": "<MÃ>"}`, không kèm dữ liệu đầu vào): `BAD_REQUEST` 400, `LOGIN_FAILED` 401 (không phân biệt sai tài khoản hay sai mật khẩu), `ACCOUNT_BLOCKED` 403, `FORBIDDEN` 403, `NOT_FOUND` 404, `METHOD_NOT_ALLOWED` 405, `LOGIN_LOCKED` 429, `INTERNAL` 500.
- **Dependency thêm:** `pbkdf2` 0.13.0, `hmac` 0.13.0, `sha2` 0.11.0 (MIT OR Apache-2.0), `subtle` 2.6.1 (BSD-3-Clause), `getrandom` 0.3/0.4 (MIT OR Apache-2.0, feature `wasm_js` trên Worker), `worker` 0.9 + `worker-build` 0.9.0, `wrangler` 4.x (npm, chỉ dev). Audit: chưa kiểm. `uuid` thực dùng 1.26.1 (bảng §9 ghi 1.29.3).

## Quyết định khi làm LIC-002…007 (14/12/2026) — chờ owner xác nhận

Do agent chốt khi làm kế hoạch 3 (acc-soft dùng vé). Chưa phải quyết định của owner; owner duyệt hoặc yêu cầu đổi.

- **Lùi đồng hồ máy:** mốc đồng hồ lớn nhất từng thấy lưu bền (`license_clock`, SQLite) cộng mốc trong bộ nhớ của tiến trình đang chạy. `now` hiệu lực = max(đồng hồ máy, mốc). Máy sớm hơn mốc quá **5 phút** (đúng 5 phút vẫn chấp nhận) → chỉ xem, lý do "đồng hồ máy bị lùi". Mốc chỉ giảm khi đặt lại theo vé server (mục sau). Mốc trong bộ nhớ được ghi xuống `license_clock` ít nhất mỗi **60 giây** khi có lệnh chạy (không bao giờ hạ giá trị đã lưu), khi đăng nhập/làm mới/đăng xuất, mỗi nhịp làm mới nền và khi app thoát; nhờ vậy lùi đồng hồ giữa hai lần mở app vẫn bị phát hiện (mất tối đa ~60 giây nếu app bị tắt đột ngột). Migration 0017 thay thế ghi chú "chỉ tăng" trong migration 0016 (`license_clock.max_seen` nay có thể bị đặt lại, và có thêm `max_issued_at`, `license_blocked`).
- **Đặt lại mốc:** chỉ khi nhận vé từ server **mới hơn hẳn** (`issuedAt` > `max_issued_at` đã lưu) và `issuedAt` lệch không quá ±5 phút so với header `Date` của phản hồi; mốc đặt về `Date` của server nhưng không thấp hơn `max_issued_at`. Hệ quả: hai lần đăng nhập trong cùng một giây thì lần sau nhận `LOGIN_FAILED`, thử lại được. Vé server cũ hơn, hoặc lệch quá ±5 phút, bị từ chối.
- **Tài khoản bị chặn:** `ACCOUNT_BLOCKED` khi làm mới → chỉ xem ngay dù vé còn hạn. Id bị chặn lưu bền (bảng `license_blocked`), **giữ qua đăng xuất**; chỉ gỡ khi server trả 200 (đăng nhập hoặc làm mới thành công) cho chính tài khoản đó. Cài vé từ hộp thư không gỡ chặn.
- **Hộp thư `inbox`:** chỉ đọc **khi khởi động**; vé thả vào lúc app đang chạy được áp dụng ở lần mở app sau. tệp ≤ **64 KiB**, đuôi `.key`/`.txt`, bỏ qua symlink; vé phải có `issuedAt` ≥ mốc `max_issued_at`, **mới hơn** vé đang dùng, chưa hết hạn, thuộc `acc-soft`; vé sai chuyển `inbox\rejected\`, vé đã dùng chuyển `processed\`. Đổi sang tài khoản khác bằng hộp thư được ghi log theo **id** (không ghi tên hiển thị, không ghi vé).
- **Hết hạn khi đang chạy:** phiên hạ xuống chỉ xem ngay khi `now` ≥ hạn (kiểm ở mỗi lệnh, không cần khởi động lại); trạng thái hết hạn / lùi đồng hồ giữ cho tới khi có vé mới.
- **Làm mới vé:** luồng nền chạy khi mở app rồi mỗi **6 giờ**; mất mạng khi khởi động với vé còn hạn → chạy bình thường, không chờ mạng.
- **HTTP client:** `reqwest` 0.13.5, `default-features = false`, `rustls` + `json` + `blocking`, mã hóa **ring** (không dùng aws-lc); timeout 10 giây, không theo redirect, chỉ HTTPS; **giữ hỗ trợ proxy** hệ thống (không `.no_proxy()`) để mạng công ty còn dùng được. Dependency mới: `reqwest` (MIT OR Apache-2.0), `ed25519-dalek`, `base64` (cùng bản chính với `license-format`). Audit dependency: chưa kiểm. `portal-kit` là repo private: `net.git-fetch-with-cli = true` trong `.cargo/config.toml`.
- **Chặn lệnh:** bảng `COMMAND_PERMS` (lệnh → permission) ở `apps/desktop/src-tauri/src/license_gate.rs`. Test đọc `generate_handler!` (xuất hiện đúng một lần) và quét thân từng `#[tauri::command]`: lệnh thiếu dòng trong bảng, hoặc thân không gọi `require` đúng permission của dòng, làm test hỏng.
- **Tài khoản trong nhật ký:** cột actor/author nay ghi **id tài khoản** của phiên (thay `LOCAL_USER`); dòng lịch sử cũ giữ nguyên, không sửa.
- **Ánh xạ và điểm còn mở (CR-020 §5):** `set_finding_status` → `workflow.run` (Q-20.20); chế độ chỉ xem không có `workflow.view` nên không mở được danh sách quy trình (Q-20.19); `audit_finding_event`, `workflow_version_event` chưa có cột actor (Q-20.21); `settings.edit`, `run.export` chưa có lệnh dùng (Q-20.22); chưa có giới hạn cứng chuỗi làm mới (Q-20.23); `Grant` của `license-format` v0.1.0 không có `expires_at`, app tính `issuedAt + 7 ngày` chỉ để hiển thị, quyết định chế độ dùng `Grant.status` (Q-20.24, theo dõi: `license-format` v0.1.1).

## Quyết định khi làm LIC-008, PSH-100/101 (14–15/12/2026)

Phía PSH: owner chấp nhận cùng ADR-0010 của PSH (15/12/2026). Phía acc-soft và `portal-kit`: do agent chốt, chờ owner xác nhận (CR-020 Q-20.25…Q-20.28).

- **Ký manifest:** `keytool sign-manifest --key <tệp khóa phát hành> --product --version --channel --asset <tệp>=<url>` (portal-kit, nhánh `feat/keytool-sign-manifest`); tính SHA-256 và cỡ từ tệp, URL tài sản phải `https://`. Khóa chỉ đọc từ đường dẫn, không in ra.
- **Phát hành acc-soft:** `scripts/release.ps1` build NSIS, chép bộ cài sang tên ASCII `so-cai_<version>_x64-setup.exe` (GitHub đổi tên tài sản có khoảng trắng/Unicode), ký `manifest.json`, in sẵn lệnh `gh release` cho owner chạy (script không tự tạo release). `productName` = "Sổ Cái" (trùng `displayName` trong danh mục), `mainBinaryName` = `so-cai`; NSIS cài theo người dùng: khóa `HKCU\Software\Microsoft\Windows\CurrentVersion\Uninstall\Sổ Cái`, `DisplayIcon` = `"$INSTDIR\so-cai.exe"`.
- **PSH tìm bản đã cài:** đọc khóa Uninstall trên theo `displayName`: `DisplayVersion` là bản đã cài, `DisplayIcon` (bỏ dấu nháy và hậu tố `,<số>`) là tệp chạy. Không có khóa → chưa cài.
- **PSH cài/cập nhật:** manifest tải từ `manifestUrl` của danh mục đã ký (chỉ `https://`, ≤ 4 MiB), kiểm bằng `verify_manifest` với `releaseKey` của sản phẩm; chọn tài sản đầu tiên tên kết thúc `-setup.exe`; SHA-256 phải khớp trước khi ghi đĩa; Authenticode `NOTSIGNED` được (tài sản cổng), chữ ký hỏng chặn; chạy `<tệp> /S`; sau đó `DisplayVersion` phải bằng bản manifest, nếu không → `PORTAL_INSTALL_FAILED`. Tệp tạm luôn bị xóa. Phiên bản: chuỗi khác là "có bản khác" (chống quay lui chưa quyết).
- **PSH giao vé:** sau đăng nhập/làm mới/cài, ghi vé vào `%APPDATA%\<appDataId>\licenses\inbox\psh-portal.key` (tệp tạm rồi đổi tên, ghi đè lần sau) cho sản phẩm đã cài mà vé có permission. acc-soft đọc hộp thư khi khởi động như LIC-007.
- **PSH mở app:** chạy tệp `DisplayIcon`, không đối số, không shell; không cần phiên PSH.

## Sửa đổi 3 theo CR-039 (owner duyệt 17/12/2026)

Owner duyệt [`CR-039`](../change-requests/CR-039-launcher-sso-admin-keys.md) (Q-39.1…Q-39.5). Không đổi định dạng vé, chứng chỉ, danh mục, manifest (§1–§6) và mã lỗi thư viện (§8). Thay các điểm sau:

- **Đăng nhập một lần ở launcher:** acc-soft bỏ màn hình đăng nhập riêng (Q-39.3); không có vé hợp lệ → màn hình chờ "Mở Sổ Cái từ PortableSoftwareHub". PSH mở lên là **Đăng nhập** / **Kích hoạt bằng key**; mất mạng vẫn vào được khi vé còn hạn (Q-39.5).
- **Giao vé và đăng xuất:** PSH giao `psh-portal.key` khi đăng nhập, làm mới và ngay trước khi **Mở** app. Đăng xuất PSH xóa vé chưa đọc và ghi `psh-portal.signout` (id tài khoản) vào hộp thư của mọi app đã từng chạy; app đúng tài khoản thì xóa vé đã lưu, về màn hình chờ (Q-39.4). Lần giao vé sau, PSH xóa `psh-portal.signout` trước khi ghi vé.
- **Hộp thư:** thay điểm "chỉ đọc khi khởi động" ở mục "Quyết định khi làm LIC-002…007": app theo dõi hộp thư khi đang chạy; vé của tài khoản khác → chuyển tài khoản; vé bị xóa → về màn hình chờ. App vẫn tự làm mới vé với Worker mỗi 6 giờ.
- **Quyền `portal:products`** (owner cấp): thêm, sửa sản phẩm; đăng ký, đổi khóa phát hành. Admin không tự cấp quyền mình không có.
- **Key kích hoạt:** admin tạo tài khoản bằng mật khẩu hoặc key. Key ngẫu nhiên, hiện một lần, Worker chỉ lưu băm (bảng `activation_keys`, migration 0002), dùng một lần, hạn mặc định 7 ngày. `POST /v1/activate {accountId, key, password}` → vé; `POST /v1/admin/accounts/{id}/activation-key` cấp key mới, hủy key cũ chưa dùng. Sai, hết hạn, đã dùng: cùng mã `ACTIVATION_FAILED`, tính vào khóa đăng nhập 5 lần / 15 phút.
- **Sản phẩm và khóa phát hành trong PSH** thay `wrangler d1 execute` và `keytool`: `GET/POST/PATCH /v1/admin/products` (kiểm `release_key` 32 byte, `manifest_url` https, JSON quyền/vai trò; ghi `audit`). PSH sinh cặp Ed25519 trên máy người làm; khóa riêng ghi ra tệp người đó chọn; chỉ khóa công khai gửi lên Worker. Đổi khóa: manifest ký bằng khóa cũ không còn được nhận. Ký manifest trong PSH: P2 (PSH-116); tới lúc đó vẫn dùng `keytool sign-manifest`.
- Owner đầu tiên vẫn tạo bằng lệnh một lần khi dựng Worker.

Rủi ro chấp nhận (CR-039 §6): người có `portal:products` quyết định được PSH cài gì lên máy khách, chỉ cấp cho người tin cậy; khóa riêng phát hành nằm trên máy người tạo, mất máy là phải đổi khóa; máy không có launcher thì không dùng được acc-soft.

## Sửa đổi 4 theo CR-040 (owner duyệt 22/12/2026)

Owner duyệt [`CR-040`](../change-requests/CR-040-send-workflow-copy.md). Không đổi định dạng vé và danh mục quyền: bản app cũ từ chối vé có mã quyền lạ, nên không thêm mã mới.

- **Worker giữ tạm quy trình đang gửi** (bảng `workflow_sharing`, `workflow_transfers`, migration `0003`): xóa khi người nhận nhận hoặc bỏ qua, hoặc sau 30 ngày. Không giữ dòng dữ liệu, tệp hay kết quả.
- Sáu endpoint `POST /v1/transfers/*` xác thực bằng vé trong body; trạng thái tài khoản, quyền và công tắc đọc từ D1 lúc gọi, không theo danh sách quyền trong vé.
- Gửi cần `acc-soft:workflow.edit`, nhận cần `acc-soft:workflow.run`; `portal:owner` không tự có hai quyền này.
- Thứ tự khi phát hành: migration `0003` → Worker → bản app mới.

## Thay đổi so với bản 2

Bỏ vì owner (12/12/2026) chọn D1 + Worker (CR-020 bản 3):

- Sổ đăng ký `registry.json`, `revokedIssuers`, `keyVersion`, trạng thái Superseded/Blocked trong key, `seq` và mã `DOCUMENT_SEQ_ROLLBACK`, chứng chỉ riêng từng admin, admin key vault, việc tải lên Cloudflare Pages.
- Các dependency `argon2`, `chacha20poly1305`, `keyring` (kho khóa) khỏi bảng dependency; chỉ quay lại nếu PK-W2 chọn argon2.
