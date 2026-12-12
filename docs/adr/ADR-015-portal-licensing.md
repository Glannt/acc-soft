# ADR-015 — Giấy phép offline ký số, sổ đăng ký, danh mục và manifest của cổng nhiều sản phẩm

- **Status:** Accepted (project owner, 12/12/2026)
- **Date:** 2026-12-12
- **Deciders:** Project owner
- **Change request:** [`CR-020`](../change-requests/CR-020-offline-license-and-permissions.md) (§3.1–§3.3, §3.8, §3.9, §6; task LIC-001)
- **Related:** ADR-001…005 (Tauri/Rust, SQLite, tiền số nguyên), `AGENTS.md` §2 (thêm dependency), §6.3 (dữ liệu cá nhân), §10, §12

> **Owner cần đọc kỹ / cần quyết**
> - Admin bị thu hồi: mọi key admin đó đã cấp đều bị chặn. Nếu thu hồi nhầm, phải cấp lại key.
> - Admin không được thu hồi admin khác qua sổ đăng ký; chỉ owner làm việc đó.
> - Key hết hạn đúng thời điểm ghi trong key. Ví dụ key hạn 01/01/2027 00:00 UTC thôi dùng lúc 07:00 giờ Việt Nam ngày 01/01/2027.
> - Cấp key phiên bản mới cho tài khoản thì key cũ của tài khoản đó hết hiệu lực.
> - Key không chứa số điện thoại, địa chỉ, mã số thuế; chỉ có mã tài khoản và tên hiển thị.
> - Giấy phép này chỉ là kiểm soát truy cập thông thường, không chống được người cố tình bẻ khóa.
> - Còn "chưa quyết": mã hiển thị khi key hết hạn/bị chặn/bị thay; có dùng kho mật khẩu của Windows hay không; cách chống quay lui bản phát hành của app; chọn phiên bản thư viện ký số.
> - Phần dưới đây là phụ lục kỹ thuật cho người code; owner không cần đọc hết.

## Context

CR-020 cho acc-soft và các app sau này của cùng chủ dự án một cổng chung: một tài khoản, một key, nhiều sản phẩm. App chạy offline nên phải tự kiểm key bằng chữ ký số, không có máy chủ cấp phép. Bốn loại tài liệu ký số cần một định dạng dùng chung cho acc-soft, PortableSoftwareHub (PSH) và mọi app sau: giấy phép (key), sổ đăng ký, danh mục sản phẩm, manifest phát hành. ADR này ghi các quyết định của CR-020 về định dạng, chữ ký, ai ký gì, mã lỗi và dependency, để Task 2–7 của kế hoạch `2026-12-12-cr-020-license-format` làm theo. ADR không thêm hành vi nghiệp vụ nào ngoài CR-020; chỗ CR im lặng được ghi là "chưa quyết".

ADR cũng sửa CR-020 §3.1 ở chỗ ghi `ed25519-dalek` "đã audit": chưa kiểm được, ghi "chưa kiểm". Sửa một chỗ nữa trong CR-020 §3.1: `ed25519-dalek` có giấy phép **BSD-3-Clause**, không phải "MIT/Apache-2.0" như CR ghi. BSD-3-Clause là giấy phép cho phép dùng thương mại, chỉ yêu cầu giữ thông báo bản quyền; không cản trở repo `portal-kit` (MIT/Apache-2.0) phụ thuộc vào nó.

## Options considered

1. **Máy chủ cấp phép trực tuyến.** Mỗi lần mở app hỏi máy chủ. Loại: app phải chạy offline (Q-20.2), CR không dựng máy chủ (Q-20.8).
2. **Một khóa ký duy nhất (chỉ khóa gốc, không có chứng chỉ người cấp).** Đơn giản, nhưng admin phải cầm khóa gốc; mất máy admin là phải đổi khóa gốc. Loại.
3. **Chuỗi gốc → chứng chỉ người cấp → key, tài liệu tĩnh ký số (đề xuất).** App chỉ nhúng khóa công khai gốc; admin có chứng chỉ giới hạn phạm vi; thu hồi bằng sổ đăng ký.
4. **Định dạng token có sẵn (JWT/PASETO).** Chưa đánh giá trong CR-020; không chọn vì cần chuỗi chứng chỉ và JSON chuẩn hóa riêng. Chưa quyết gì thêm.

## Decision

Phương án 3.

### 1. Thuật toán và chuỗi tin cậy

- Chữ ký **Ed25519**. Khóa công khai và chữ ký mã hóa **base64url không padding**.
- Chuỗi: khóa gốc (owner) ký **chứng chỉ người cấp** → khóa admin ký **key** (CR-020 §3.1). Khóa bí mật gốc không nằm trên máy người dùng hay trong repo.
- Mỗi app chỉ nhúng khóa công khai gốc; chuỗi gốc → admin → key đi kèm trong key (CR-020 §3.1).
- Mỗi app có **khóa phát hành riêng**, tách khỏi khóa gốc, sinh và giữ trong kho khóa mã hóa của owner trong PSH (CR-020 §3.9 mục 4).

### 2. JSON chuẩn hóa và key dán vào app

- JSON chuẩn hóa: khóa sắp xếp **đệ quy ở mọi cấp**, gọn (không khoảng trắng thừa), UTF-8; thoát chuỗi theo đầu ra mặc định của `serde_json`; số **chỉ là số nguyên** (không có số dấu phẩy động trong bất kỳ tài liệu nào).
- Dữ liệu đem ký = đối tượng JSON sau khi **bỏ trường `signature` ở cấp cao nhất** của tài liệu đang ký/kiểm, rồi chuẩn hóa. Chứng chỉ lồng bên trong giữ nguyên `signature` của nó vì đó là một phần dữ liệu được ký.
- Key dán vào app = base64url (không padding) của JSON chuẩn hóa của **cả tài liệu license đã ký**. Khi kiểm, bỏ ký tự trắng trước khi giải mã.
- Giới hạn kích thước: **key ≤ 64 KiB**; **registry, catalog, manifest ≤ 4 MiB**. Quá giới hạn → `LICENSE_INPUT_TOO_LARGE`.
- Định dạng lạ → từ chối, không đoán (CR-020 §6).

### 3. Thời điểm

- Mọi thời điểm theo RFC 3339. Khi **ký** luôn ghi UTC với hậu tố `Z`; khi **kiểm** chấp nhận mọi offset rồi đổi sang UTC (CR-020 §3.9 mục 9). Hiển thị theo múi giờ nghiệp vụ trong cài đặt, ngoài phạm vi crate.
- `expires_at` **loại trừ**: `now >= expires_at` thì hết hạn; ví dụ `now = expires_at` → hết hạn (người viết kế hoạch chốt, owner xem lại khi duyệt ADR). `expires_at` vắng = không hạn (CR-020 Q-20.2).

### 4. Quyền

- Dạng `<product.id>:<code>`. `product.id` khớp `^[a-z0-9]+(-[a-z0-9]+)*$`, dài 2–32. `code` khớp `^[a-z0-9]+(\.[a-z0-9]+)*$`.
- Ký tự `*` (`<product.id>:*`) chỉ hợp lệ **trong phạm vi chứng chỉ** (`scope`), không hợp lệ trong key hay sổ đăng ký.
- Mỗi app chỉ đọc quyền có tiền tố của nó, bỏ qua phần còn lại. Quyền lạ trong tiền tố của nó (không có trong danh sách mã app biết) → từ chối (`LICENSE_UNKNOWN_PERMISSION`). Quyền trùng → gộp, không lỗi. Key không còn quyền nào của app → `LICENSE_NO_PRODUCT_ACCESS`.

### 5. Bốn định dạng

Chuỗi `format` của mỗi tài liệu: `portal.license/1`, `portal.registry/1`, `portal.catalog/1`, `portal.manifest/1`. Giá trị khác → `LICENSE_FORMAT_UNSUPPORTED`. Tên trường JSON dùng camelCase như ghi dưới đây (các tên này lấy từ Interfaces của Task 4–6; CR-020 §3.2/§3.3 viết snake_case ở bảng mô tả, bản camelCase của Task 4–6 là hình thức cuối cùng của định dạng). Giá trị `[u8; 32]` / `[u8; 64]` được mã hóa base64url.

**5.1. `portal.license/1` (key)**

| Trường | Nội dung |
|---|---|
| `format` | `"portal.license/1"` |
| `licenseId` | UUID, dùng để thu hồi |
| `account` | `{ id, displayName }`; không SĐT, địa chỉ, MST (`AGENTS.md` §6.3) |
| `permissions` | danh sách quyền có tiền tố sản phẩm |
| `issuedAt`, `expiresAt` | `expiresAt` tùy chọn |
| `keyVersion` | `u32` (0…4294967295); để sổ đăng ký làm key cũ hết hiệu lực (xem §6) |
| `issuer` | chứng chỉ người cấp |
| `signature` | chữ ký của admin trên phần còn lại |

Mọi struct JSON dùng `rename_all = "camelCase"` và `deny_unknown_fields` (kế hoạch Task 4–5). Chứng chỉ người cấp `IssuerCert`: `issuerId`, `publicKey`, `scope` (danh sách quyền có tiền tố hoặc `<product.id>:*`), `issuedAt`, `expiresAt` (tùy chọn), `signature` (của khóa gốc).

Thứ tự kiểm key: kích thước → bỏ ký tự trắng → base64url → JSON → `format` → chữ ký gốc trên chứng chỉ → `cert.issuedAt <= license.issuedAt` và chứng chỉ còn hạn tại `license.issuedAt` → chữ ký admin trên key → mọi quyền nằm trong `cert.scope` → lọc quyền của sản phẩm → quyền lạ → rỗng thì `NoProductAccess` → `now >= expiresAt` thì `Expired`.

**5.2. `portal.registry/1`**

| Trường | Nội dung |
|---|---|
| `format` | `"portal.registry/1"` |
| `seq` | số tăng dần |
| `issuedAt` | thời điểm ký |
| `accounts[]` | `{ accountId, status: "ACTIVE" \| "BLOCKED", permissions (tùy chọn), keyVersion }`; `permissions` vắng = giữ quyền trong key |
| `revokedIssuers[]` | `issuerId` của chứng chỉ bị thu hồi |
| `signer` | `{"kind":"root"}` hoặc `{"kind":"issuer","cert":{…}}` |
| `signature` | chữ ký của người ký |

Ghi chú: CR-020 §3.3 đặt tên `issuers[]`, Task 5 dùng `revoked_issuers`/`revokedIssuers`. ADR theo Task 5 và ghi sai khác này để owner thấy khi duyệt.

Quy tắc áp dụng sổ lên key (`apply_registry`): trạng thái nặng nhất thắng theo thứ tự `Blocked > Superseded > Expired > Active`. Chứng chỉ của key bị thu hồi → `Blocked`; entry `BLOCKED` → `Blocked`; `entry.keyVersion > key.keyVersion` → `Superseded`; `permissions` có giá trị → thay quyền của sản phẩm (kiểm quyền lạ như §4); không có entry → giữ nguyên.

**5.3. `portal.catalog/1`**

| Trường | Nội dung |
|---|---|
| `format` | `"portal.catalog/1"` |
| `seq`, `issuedAt` | như sổ đăng ký |
| `products[]` | `id`, `appDataId`, `displayName`, `manifestUrl`, `releaseKey`, `permissions[] = { code, label }`, `roleTemplates` (vai trò → danh sách mã quyền) |
| `signature` | chữ ký của khóa gốc |

Kiểm: `id` trùng → `LICENSE_MALFORMED`; `manifestUrl` không `https://` → `DOCUMENT_URL_NOT_HTTPS`; mã quyền trong `roleTemplates` không có trong `permissions` → `LICENSE_UNKNOWN_PERMISSION`.

**5.4. `portal.manifest/1`**

| Trường | Nội dung |
|---|---|
| `format` | `"portal.manifest/1"` |
| `product` | `product.id` |
| `version`, `channel` | chuỗi |
| `assets[]` | `{ name, url, sha256, size }`; `sha256` là 64 ký tự hex thường; `url` bắt buộc `https://` |
| `signature` | chữ ký của **khóa phát hành** của app (`releaseKey` trong catalog) |

Kiểm: bằng `releaseKey` của sản phẩm (không phải khóa gốc); `product` khác sản phẩm đang kiểm → `LICENSE_MALFORMED`; URL không https → `DOCUMENT_URL_NOT_HTTPS`; `sha256` sai dạng → `LICENSE_MALFORMED`.

Manifest **không có `seq`**; chống quay lui bản phát hành: **chưa quyết**.

### 6. Ai ký gì (CR-020 §3.9 mục 3, 4)

| Tài liệu | Người ký |
|---|---|
| Chứng chỉ người cấp | khóa gốc |
| Key (`portal.license/1`) | khóa admin có chứng chỉ, quyền trong key nằm trong `scope` |
| `registry.json` | khóa gốc **hoặc** khóa admin có chứng chỉ hợp lệ |
| `catalog.json` | **chỉ** khóa gốc |
| `manifest.json` | khóa phát hành của chính app đó |

Ba điểm người viết kế hoạch chốt (owner xem lại khi duyệt), vì CR-020 chưa ghi:

1. **Chứng chỉ bị thu hồi → khóa của admin đó là `Blocked`.** Mọi key do admin ấy ký bị chặn khi sổ liệt kê chứng chỉ trong `revokedIssuers`. An toàn hơn là cho key cũ tiếp tục chạy; đổi lại, owner phải cấp lại key nếu thu hồi nhầm.
2. **Sổ đăng ký do admin ký không được thu hồi admin khác** (`revokedIssuers` phải rỗng, nếu không `LICENSE_SCOPE_EXCEEDED`), và quyền đè trong sổ phải nằm trong `scope` của admin ký (`LICENSE_SCOPE_EXCEEDED`). Admin cũng không được tự có tên trong `revokedIssuers` của chính sổ mình ký.
3. **Key mang `keyVersion`.** Sổ đăng ký có `keyVersion` lớn hơn thì key cũ hết hiệu lực (`Superseded`). CR-020 §3.3 đã nêu `key_version` trong sổ; ADR chốt thêm rằng key có trường này.

Sổ đăng ký do admin ký: chứng chỉ của admin được kiểm tại `issuedAt` của sổ, loại trừ (`issuedAt >= cert.expiresAt` → không hợp lệ), cùng quy tắc với key kiểm tại `issuedAt` của key (người điều phối chốt).

Chống quay lui: `seq` nhỏ hơn `seq` đã thấy → `DOCUMENT_SEQ_ROLLBACK`; bằng thì nhận (áp dụng cho registry và catalog).

### 7. Mã lỗi ổn định

Mã dùng để ghi log và hiển thị; thông điệp không chứa khóa hay nội dung key.

| Mã | Khi nào |
|---|---|
| `LICENSE_INPUT_TOO_LARGE` | quá giới hạn kích thước (§2) |
| `LICENSE_MALFORMED` | không đọc được base64url/JSON, thiếu trường, dạng quyền/mã sản phẩm sai, `id` trùng, `sha256` sai dạng, manifest của sản phẩm khác |
| `LICENSE_FORMAT_UNSUPPORTED` | `format` lạ |
| `LICENSE_SIGNATURE_INVALID` | chữ ký sai, hoặc sai người ký (ví dụ catalog ký bằng khóa admin) |
| `LICENSE_ISSUER_INVALID` | chứng chỉ không hợp lệ tại thời điểm cấp, hoặc khóa ký không khớp chứng chỉ |
| `LICENSE_SCOPE_EXCEEDED` | quyền ngoài `scope`; admin ký sổ vượt quyền |
| `LICENSE_UNKNOWN_PERMISSION` | quyền lạ trong tiền tố của app, hoặc trong `roleTemplates` |
| `LICENSE_NO_PRODUCT_ACCESS` | không còn quyền nào của sản phẩm |
| `DOCUMENT_SEQ_ROLLBACK` | `seq` cũ hơn bản đã thấy |
| `DOCUMENT_URL_NOT_HTTPS` | URL không phải `https://` |

Trạng thái `Expired`, `Blocked`, `Superseded` là **trạng thái của quyền (`GrantStatus`)**, không phải lỗi phân tích tài liệu; mã hiển thị cho các trạng thái này **chưa quyết** (thuộc phần giao diện, CR-020 §3.5).

### 8. Repo `portal-kit` và cách app dùng

- Crate `license-format` nằm trong repo `Glannt/portal-kit` (MIT/Apache-2.0, CR-020 §3.8). acc-soft và PSH dùng qua **git dependency ghim tag** `license-format-vX.Y.Z`; không dùng nhánh.
- `portal-kit` giữ object format `sha1` (mặc định của git); chưa thử cargo git dependency với repo `sha256`.
- Chỉ một crate lúc đầu; không tách thêm khi chưa có app thứ hai cần (CR-020 §3.8).

### 9. Dependency mới

Kiểm trên crates.io ngày 12/12/2026 (API công khai, trường giấy phép, phiên bản ổn định cao nhất, ngày phát hành của phiên bản đó, kho mã). Cột "đã audit" chỉ ghi khi tìm thấy bằng chứng trong lần kiểm này; chưa tìm thì ghi "chưa kiểm", không đoán. Phiên bản ghi là phiên bản mới nhất lúc kiểm; Task 2 chọn dải phiên bản cụ thể và ghi lại trong `Cargo.toml`, và nếu khác bảng thì cập nhật bảng.

| Crate | Dùng trong | Phiên bản (12/12/2026) | Giấy phép | Phát hành gần nhất | Đã audit | Tác động bảo mật / lý do |
|---|---|---|---|---|---|---|
| `ed25519-dalek` | `license-format` | 3.0.0 | **BSD-3-Clause** | 2026-07-06 | chưa kiểm | Ký/kiểm Ed25519; thành phần quyết định độ tin cậy của cả chuỗi. Kho thuộc tổ chức dalek-cryptography; cần xác nhận audit trước khi phát hành |
| `serde` | `license-format` | 1.0.230 | MIT OR Apache-2.0 | 2026-12-08 | không áp dụng | Tuần tự hóa; không chạm mật mã |
| `serde_json` | `license-format` | 1.0.157 | MIT OR Apache-2.0 | 2026-12-07 | không áp dụng | Đọc JSON không tin cậy; tác động DoS bị chặn bằng giới hạn kích thước (§2) và `parse_limited` |
| `base64` | `license-format` | 0.23.1 | MIT OR Apache-2.0 | 2026-08-04 | chưa kiểm | base64url không padding cho key/chữ ký |
| `chrono` | `license-format` | 0.4.46 | MIT OR Apache-2.0 | 2026-12-10 | không áp dụng | Thời điểm RFC 3339, đổi sang UTC |
| `uuid` | `license-format` | 1.29.3 | Apache-2.0 OR MIT | 2026-11-17 | không áp dụng | `licenseId` |
| `proptest` (dev) | kiểm thử | 1.12.0 | MIT OR Apache-2.0 | 2026-10-10 | không áp dụng | Chỉ dev-dependency, không vào bản phát hành |
| `argon2` | PSH, kế hoạch sau (kho khóa) | 0.6.0 | MIT OR Apache-2.0 | 2026-08-27 | chưa kiểm | Mật khẩu → khóa mã hóa kho khóa (CR-020 §3.1). Chưa dùng ở Task 2–7 |
| `chacha20poly1305` | PSH, kế hoạch sau (kho khóa) | 0.11.0 | Apache-2.0 OR MIT | 2026-06-28 | chưa kiểm | XChaCha20-Poly1305 mã hóa kho khóa. Chưa dùng ở Task 2–7 |
| `keyring` | kế hoạch sau | 4.2.0 | MIT OR Apache-2.0 | 2026-08-29 | chưa kiểm | Lưu bí mật trong kho của hệ điều hành. CR-020 chưa nói rõ chỗ dùng; **chưa quyết** có dùng hay không |

Tất cả giấy phép trên là giấy phép mã nguồn mở cho phép dùng thương mại. Việc **kiểm audit**, `cargo audit`/`cargo deny` và duyệt từng dependency vẫn là việc phải làm trước khi phát hành bản đầu (`AGENTS.md` §2, §13). ADR mới này chỉ cho phép Task 2–7 dùng nhóm `license-format`; `argon2`, `chacha20poly1305`, `keyring` cần xác nhận lại khi tới task dùng chúng.

### 10. Giới hạn

Giấy phép này là **kiểm soát truy cập thông thường, không chống bẻ khóa** (CR-020 §3.3, §6):

- Máy không bao giờ có mạng thì không nhận lệnh chặn qua sổ đăng ký.
- Người có quyền quản trị Windows và sửa được bản cài vẫn vượt được kiểm tra cục bộ.
- Một tài khoản dùng được nhiều máy; không gắn máy (CR-020 Q-20.3).
- Sổ đăng ký, danh mục và manifest không chứa bí mật; ai cũng đọc được, không ai sửa được nội dung đã ký.

## Consequences

- Task 2–7 có đủ định dạng, mã lỗi và dependency để làm; thay đổi định dạng sau này là việc của CR mới, vì mọi app phải đổi cùng lúc (CR-020 §6). `format` có số phiên bản để app từ chối định dạng lạ.
- Thu hồi admin là cắt cả nhóm key admin đó ký (§6 điểm 1); owner cần cấp lại key khi thu hồi nhầm. Đây là điểm owner nên đọc kỹ khi duyệt.
- Thêm app mới không cần build lại PSH hay đổi định dạng key (CR-020 §3.8).
- Chưa quyết (ghi để theo dõi): mã hiển thị cho `Expired`/`Blocked`/`Superseded`; có dùng `keyring` hay không; chọn dải phiên bản `ed25519-dalek` (3.0.0 là bản mới nhất tại lúc kiểm, chưa thử với `cargo`).
- ADR phải được chủ dự án duyệt trước Task 2 (`AGENTS.md` §12: không tự duyệt diễn giải nghiệp vụ).
