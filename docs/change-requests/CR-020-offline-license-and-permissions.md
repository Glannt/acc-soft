# CR-020 — Tài khoản và phân quyền trên Cloudflare D1, vé ký số chạy offline 7 ngày, PortableSoftwareHub là launcher

| Thuộc tính      | Giá trị                                                                                                                                                                                                                                                                                  |
| --------------- | ---------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------- |
| Mã              | CR-020                                                                                                                                                                                                                                                                                   |
| Ngày            | 2026-12-09 (bản 3: 2026-12-12; bản 4: 2026-12-17)                                                                                                                                                                                                                                        |
| Người yêu cầu   | Chủ dự án                                                                                                                                                                                                                                                                                |
| Người phê duyệt | Chủ dự án — **đã duyệt 12/12/2026** (bản 3); bản 4 theo CR-039 duyệt 17/12/2026                                                                                                                                                                                                          |
| Trạng thái      | `APPROVED` 12/12/2026 bản 3 — owner đã trả lời Q-20.1…Q-20.18; kế hoạch 3 (LIC-002…007) đã code, `IN_REVIEW` chờ owner thử tay (14/12/2026); kế hoạch 4 (LIC-008, PSH-100, PSH-101) đã code, `IN_REVIEW` (15/12/2026); **bản 4** (17/12/2026): §3.5, §3.6, §3.7 sửa theo CR-039 (đăng nhập ở launcher, quản trị trong PSH), xem §7                                                                                                                                                                                                 |
| Sửa đổi         | `spec.md` §11.4 "phân quyền theo permission; vai trò chỉ là mẫu gán sẵn" và Q-017 (đã sửa khi duyệt bản 2); ADR-015 sửa đổi 2; repo `Glannt/portal-kit` (crate `license-format` + crate `portal-worker`); repo PortableSoftwareHub (PSH) thành launcher có mô-đun "Quản lý tài khoản"       |
| Không thay đổi  | Ngữ nghĩa đối soát, tiền, tiêu chí, golden fixtures; dữ liệu workbook không rời máy                                                                                                                                                                                                      |

## 1. Yêu cầu (tóm tắt)

1. Tải và cài acc-soft **từ PSH**; PSH là **launcher** chung cho acc-soft và các app sau này: một lần đăng nhập, một tài khoản, quyền ghi theo từng app (Q-20.13).
2. **Tài khoản và quyền nằm trên Cloudflare D1**, owner/admin quản lý qua Worker.
3. Worker cấp **vé** ký số (Ed25519); app tự kiểm vé và **chạy offline tối đa 7 ngày** (Q-20.17); có mạng thì làm mới vé.
4. Người dùng: owner, admin, account, sale, online_sale. **Phân quyền theo permission, không theo role** (vai trò chỉ là mẫu tick sẵn).
5. Dữ liệu workbook không rời máy; Worker chỉ giữ tài khoản, quyền, nhật ký quản trị.

## 2. Hiện trạng (đọc 09/12/2026, cập nhật 12/12/2026)

- acc-soft: không đăng nhập; menu ghi "Người dùng cục bộ" (CR-006).
- PSH (`Glannt/PortableSoftwareHub`, Tauri 2 + Vue 3 + Rust + SQLx): danh mục phần mềm, provider, kiểm SHA-256 và Authenticode, nhật ký `audit_events`. Chưa có giấy phép, tài khoản, giao tiếp với app khác. README ghi multi-user ngoài phạm vi; ADR-0005 ghi local-first (xem PSH-100).
- `portal-kit`: PK-001 và PK-002a đã xong (workspace, CI, JSON chuẩn hóa, ký, quyền, chứng chỉ, kiểm key).

## 3. Thiết kế (bản 3)

### 3.1. Khóa và chuỗi tin cậy

```
Khóa gốc (owner)  ── chỉ ở máy owner, mã hóa, có bản sao lưu ngoại tuyến; KHÔNG nằm trên Worker
   │ ký offline
   ▼
IssuerCert của Worker  ── khóa công khai của Worker + phạm vi sản phẩm được ký (vd. acc-soft:*, portal:*)
   │ ký
   ▼
Vé (portal.license/1)  ── tài khoản + permission + hạn 7 ngày
   │ kiểm bằng
   ▼
App  ── chỉ chứa KHÓA CÔNG KHAI GỐC, nhúng lúc build
```

- Thuật toán **Ed25519** (crate `ed25519-dalek`; giấy phép và bảo trì ghi ở ADR-015).
- Khóa của Worker lưu là **Worker secret**. Đổi khóa Worker = owner ký IssuerCert mới, **không build lại app**.
- Chứng chỉ đi kèm trong vé nên không phải phân phát khóa công khai riêng.

### 3.2. Vé

JSON chuẩn hóa + chữ ký base64url, định dạng `portal.license/1` (code Task 4 có sẵn). Trường:

| Trường                  | Ý nghĩa                                                                                  |
| ----------------------- | ---------------------------------------------------------------------------------------- |
| `format`                | `"portal.license/1"`                                                                     |
| `licenseId`             | UUID của vé                                                                              |
| `account`               | `{ id, displayName }`; không SĐT, địa chỉ, MST (`AGENTS.md` §6.3)                        |
| `permissions`           | Danh sách quyền có tiền tố sản phẩm (`acc-soft:workflow.run`, `portal:admin`)            |
| `issuedAt`, `expiresAt` | `expiresAt` **bắt buộc** = `issuedAt` + 7 ngày (loại trừ: `now >= expiresAt` là hết hạn) |
| `issuer`                | IssuerCert của Worker (khóa công khai, `scope`, hạn, chữ ký của khóa gốc)                |
| `signature`             | Chữ ký của khóa Worker                                                                   |

Vé không mang số phiên bản key và không mang trạng thái bị chặn/bị thay. App biết "bị chặn" từ **câu trả lời của Worker khi làm mới**, không từ vé.

### 3.3. Cloudflare D1 và Worker

**D1 (SQLite):**

| Bảng       | Cột                                                                                                                               |
| ---------- | --------------------------------------------------------------------------------------------------------------------------------- |
| `accounts` | `id`, `display_name`, `password_hash`, `status` (`ACTIVE` \| `BLOCKED`), `created_at`, `updated_at`                                 |
| `grants`   | `account_id`, `permission` (`<product>:<code>`)                                                                                   |
| `products` | `id`, `app_data_id`, `display_name`, `manifest_url`, `release_key`, `permissions` (JSON `[{code,label}]`), `role_templates` (JSON) |
| `audit`    | `at`, `actor_account_id`, `action`, `target`, `detail` (không chứa dữ liệu cá nhân)                                               |

**Worker** viết bằng Rust (workers-rs), repo `portal-kit`, crate `portal-worker`, dùng lại crate `license-format` để định dạng vé không lệch. Endpoint:

| Endpoint                                 | Hành vi                                                                                                                              |
| ---------------------------------------- | ------------------------------------------------------------------------------------------------------------------------------------ |
| `POST /v1/login` `{accountId, password}` | Đúng mật khẩu và tài khoản `ACTIVE` → trả vé                                                                                         |
| `POST /v1/refresh` `{ticket}`            | Tài khoản `ACTIVE` → vé mới; ngược lại HTTP 403 mã `ACCOUNT_BLOCKED`                                                                  |
| `GET /v1/catalog`                        | Danh mục `portal.catalog/1` ký bằng khóa Worker (kiểm qua cert do khóa gốc ký), **không có `seq`**                                    |
| `/v1/admin/accounts`                     | Liệt kê, tạo, sửa, chặn, mở chặn, đặt lại mật khẩu, đặt quyền. Cần vé hợp lệ mang `portal:admin` hoặc `portal:owner`                  |
| `POST /v1/admin/accounts/{id}/activation-key` | Bản 4 (CR-039 §4.2): cấp key kích hoạt mới cho tài khoản; key cũ chưa dùng bị hủy                                                 |
| `POST /v1/activate` `{accountId, key, password}` | Bản 4 (CR-039 §4.2): key đúng, còn hạn, chưa dùng → đặt mật khẩu, đánh dấu key đã dùng, trả vé; ngược lại `ACTIVATION_FAILED` |
| `GET/POST/PATCH /v1/admin/products`      | Bản 4 (CR-039 §4.3): thêm, sửa sản phẩm; đăng ký, đổi khóa phát hành. Cần `portal:products` hoặc `portal:owner`                      |

- Admin chỉ cấp được quyền **chính mình đang có**; owner cấp bất kỳ. Quy tắc ngoài các điểm này: **chưa quyết**.
- Mọi thao tác quản trị ghi vào `audit`.
- **Mật khẩu:** lưu dạng băm trong D1, admin đặt lại. Thuật toán **chưa quyết**: phải vừa **10 ms CPU/yêu cầu** của Workers Free; ứng viên PBKDF2-SHA256 qua WebCrypto, argon2 tham số thấp; chọn bằng đo ở PK-W2.
- **Hạn mức miễn phí** (developers.cloudflare.com, đọc 12/12/2026): Workers Free 100.000 yêu cầu/ngày, 10 ms CPU/yêu cầu; D1 Free 5 triệu dòng đọc/ngày, 100.000 dòng ghi/ngày, 5 GB lưu trữ (500 MB/cơ sở dữ liệu); giới hạn áp dụng từ 01/09/2026.

### 3.4. Permission, không phải role

- Mỗi app định nghĩa **danh mục permission đóng** (mã ổn định, tiếng Anh), lưu trong `products.permissions`. Mỗi lệnh Tauri kiểm permission ở **Rust** (UI chỉ ẩn/khóa nút).
- Quyền trong vé có dạng `<product.id>:<code>`. App chỉ đọc quyền có tiền tố của nó; quyền lạ trong tiền tố của nó → từ chối vé.
- Quyền quản trị cổng: `portal:admin`, `portal:owner`, `portal:products` (bản 4, CR-039 §4.1: thêm, sửa sản phẩm, khóa phát hành; owner cấp) (tiền tố `portal` dành riêng cho PSH/Worker, không phải app trong danh mục). Mẫu vai trò cho `portal:*`: chưa quyết.

Danh mục permission của acc-soft (mã ngắn; trong vé mang tiền tố `acc-soft:`):

| Permission              | Mở                                                        |
| ----------------------- | --------------------------------------------------------- |
| `workflow.view`         | Xem danh sách, sơ đồ quy trình                            |
| `workflow.edit`         | Tạo, sửa, lưu nháp, lưu phiên bản quy trình; khai báo cột |
| `workflow.run`          | Chạy quy trình (kể cả chạy thử)                           |
| `run.view`              | Xem lịch sử và kết quả lần chạy                           |
| `run.export`            | Xuất Excel kết quả                                        |
| `config.reconcile.edit` | Sửa cấu hình đối soát                                     |
| `config.criteria.edit`  | Sửa bộ tiêu chí kiểm tra                                  |
| `settings.edit`         | Sửa cài đặt chung (múi giờ, …)                            |
| `license.view`          | Xem vé/giấy phép đang dùng                                |

Mẫu vai trò → permission (owner chốt 10/12/2026, Q-20.1; admin vẫn tick thêm/bỏ từng quyền cho từng người):

| Permission      | owner | admin | account | sale | online_sale |
| --------------- | ----- | ----- | ------- | ---- | ----------- |
| `workflow.view` | ✓     | ✓     | ✓       | ✓    | ✓           |
| `workflow.edit` | ✓     | ✓     | —       | —    | —           |
| `workflow.run`  | ✓     | ✓     | ✓       | —    | —           |
| `run.view`      | ✓     | ✓     | ✓       | ✓    | ✓           |
| `run.export`    | ✓     | ✓     | ✓       | —    | —           |
| `config.*.edit` | ✓     | ✓     | —       | —    | —           |
| `settings.edit` | ✓     | ✓     | —       | —    | —           |

`config.*.edit` = cả `config.reconcile.edit` và `config.criteria.edit`. `license.view` bật cho mọi vai trò.

### 3.5. Hành vi của app

- App (acc-soft và app sau này) nhúng khóa công khai gốc; vé hợp lệ (`now < expiresAt`) → chạy **offline**.
- **Đăng nhập ở launcher (bản 4, CR-039 §4.4, Q-39.3):** app **không có màn hình đăng nhập riêng**; vé đến từ PSH qua hộp thư. Không có vé hợp lệ → màn hình chờ "Mở Sổ Cái từ PortableSoftwareHub". Máy không có launcher thì không dùng được acc-soft.
- App theo dõi hộp thư **khi đang chạy**: vé của tài khoản khác → chuyển tài khoản; vé bị xóa → về màn hình chờ.
- **Đăng xuất ở launcher là đăng xuất mọi app** (Q-39.4): PSH ghi `psh-portal.signout` (id tài khoản) vào hộp thư; đúng tài khoản đang dùng thì app xóa vé đã lưu và về màn hình chờ. Menu tài khoản trong app bỏ **Đăng xuất**, giữ **Giấy phép**.
- **Làm mới** khi có mạng: lúc khởi động và định kỳ (chu kỳ **chưa quyết**); app vẫn tự làm mới vé với Worker để chạy được khi launcher đóng. Đăng nhập lần đầu **cần mạng**.
- Vé hết hạn mà không có mạng, hoặc Worker trả `ACCOUNT_BLOCKED` → **chế độ chỉ xem** (Q-20.15): chỉ còn `run.view` và `license.view`.
- **Chống lùi đồng hồ:** app lưu thời điểm lớn nhất từng thấy; chi tiết **chưa quyết**.
- Mỗi lần chạy, sửa, xuất ghi tài khoản vào nhật ký (audit trail đã có). Nhiều tài khoản trên một máy dùng chung dữ liệu máy (Q-20.16).

### 3.6. PortableSoftwareHub là launcher

- Một lần đăng nhập cho mọi app; PSH ghi vé vào hộp thư của **từng app first-party đã cài**: `%APPDATA%\<appDataId>\licenses\inbox\`. `appDataId` lấy từ danh mục.
- **Bản 4 (CR-039 §4.4):** mở PSH là màn hình **Đăng nhập** / **Kích hoạt bằng key**; chưa đăng nhập thì không vào trang nào. Mất mạng: có vé còn hạn (7 ngày, Q-39.5) thì vào được; cài, cập nhật, quản trị cần mạng. PSH giao vé khi đăng nhập, khi làm mới vé và ngay trước khi **Mở** một app. Đăng xuất: xóa vé chưa đọc (`psh-portal.key`) và ghi `psh-portal.signout` vào hộp thư của mọi app đã từng chạy; lần giao vé sau xóa `psh-portal.signout` trước khi ghi vé.
- **Kích hoạt bằng key (bản 4, CR-039 §4.2):** khách nhập mã tài khoản, key, mật khẩu mới. Key là chuỗi ngẫu nhiên, admin thấy **một lần**, Worker chỉ lưu bản băm; dùng một lần, hạn mặc định 7 ngày (admin chọn được). Quên mật khẩu: admin cấp key mới. Key sai, hết hạn, đã dùng: cùng mã `ACTIVATION_FAILED`, tính vào khóa đăng nhập 5 lần / 15 phút.
- Danh mục, cài, cập nhật, ghim, mở app: từ danh mục ký số + `manifest.json` của từng app (`portal.manifest/1`, ký bằng `release_key` của app). Kênh tải: Q-20.5, Q-20.10.
- Mục **Quản trị** (bản 4, thay việc dùng lệnh `wrangler d1 execute`, `keytool`; CR-039 §1, §4.1, §4.3):
  - **Tài khoản** (`portal:admin` hoặc `portal:owner`): tạo tài khoản bằng mật khẩu hoặc bằng **key kích hoạt**, tick quyền từ mẫu vai trò, chặn/mở, cấp key mới. Admin không tự cấp quyền mình không có. Nhập/xuất Excel (bản 3) chưa có trong CR-039.
  - **Sản phẩm** (`portal:products` hoặc `portal:owner`; không có quyền thì không thấy trang): thêm, sửa sản phẩm (mã, `app_data_id`, tên, `manifest_url`, quyền, vai trò mẫu).
  - **Khóa phát hành**: PSH sinh cặp Ed25519 trên máy người làm; khóa riêng lưu ra tệp người đó chọn (cảnh báo cất ngoài máy, mất là phải đổi khóa); chỉ khóa công khai gửi lên Worker (`release_key`). Đổi khóa: đăng ký khóa công khai mới, manifest ký bằng khóa cũ không còn được nhận. Ký manifest trong PSH (thay `keytool sign-manifest`): P2, làm sau (PSH-116).
  - Owner đầu tiên vẫn tạo bằng lệnh một lần khi dựng Worker (README `portal-kit` §2).
- PSH gọi Worker qua HTTPS: cần ADR ở PSH (PSH-100) thay thế phần local-only của ADR-0005 cho mục đích này.
- PSH là Vue, app là React: không chia sẻ UI; chỉ chia sẻ crate Rust `license-format` (git dependency ghim tag).

### 3.7. Thêm app mới vào cổng

Người có `portal:products` thêm sản phẩm ở trang **Sản phẩm** của PSH và tạo khóa phát hành ngay tại đó (bản 4, CR-039 §4.3; không còn chèn dòng `products` bằng lệnh). App mới nhúng khóa công khai gốc và dùng `license-format`. Không build lại PSH, không đổi định dạng vé. Quy trình đầy đủ ở PSH-105.

### 3.8. Đánh đổi (chấp nhận)

- Chặn tài khoản tới máy **tối đa 7 ngày sau** (máy offline giữ vé cũ); máy online biết ở lần làm mới kế.
- **Đăng nhập lần đầu cần mạng.**
- Cloudflare gián đoạn: người dùng vẫn làm việc cho tới khi vé hết hạn.
- Kiểm soát truy cập thông thường, không chống người sửa bản cài.
- Lộ khóa Worker = kẻ có khóa tạo được vé tới khi owner đổi IssuerCert; thu hồi chứng chỉ trước khi nó hết hạn: **chưa quyết**.
- Chạy trong hạn mức miễn phí ở §3.3; vượt thì cần quyết định riêng.

## 4. Task

### portal-kit

| Task    | Nội dung                                                                                                                  | Trạng thái |
| ------- | ------------------------------------------------------------------------------------------------------------------------- | ---------- |
| PK-001  | Workspace, CI, JSON chuẩn hóa, ký                                                                                         | Xong       |
| PK-002a | Quyền, chứng chỉ, kiểm key (commit 3cd3c76, 5624974)                                                                      | Xong       |
| PK-002b | Hồ sơ vé: hạn 7 ngày bắt buộc; bỏ số phiên bản key và các trạng thái chặn/thay trong vé; danh mục ký bằng khóa Worker (không `seq`); manifest | Xong (portal-kit) |
| PK-W1   | Crate `portal-worker`: khung, migration schema D1, `/v1/login`, `/v1/refresh`, `/v1/catalog`                              | Xong (portal-kit) |
| PK-W2   | Chọn thuật toán băm mật khẩu bằng đo, dưới 10 ms CPU                                                                      | Xong (portal-kit) |
| PK-W3   | Endpoint admin + `audit`                                                                                                  | Xong (portal-kit) |

### acc-soft

| Task    | Nội dung                                                      | Trạng thái |
| ------- | ------------------------------------------------------------- | ---------- |
| LIC-001 | ADR-015                                                       | Xong       |
| LIC-002 | Dùng `license-format`, nhúng khóa công khai gốc               | `IN_REVIEW` |
| LIC-003 | Enum permission + mẫu vai trò                                 | `IN_REVIEW` |
| LIC-004 | Migration: kho vé, mốc đồng hồ, tài khoản trong nhật ký       | `IN_REVIEW` |
| LIC-005 | Kiểm permission trong mọi lệnh Tauri                          | `IN_REVIEW` |
| LIC-006 | UI: đăng nhập, chế độ chỉ xem, màn giấy phép                  | `IN_REVIEW` |
| LIC-007 | Hộp thư `inbox` + làm mới vé                                  | `IN_REVIEW` |
| LIC-008 | Phát hành kèm manifest ký                                     | `IN_REVIEW` |

### PortableSoftwareHub (repo riêng)

| Task    | Nội dung                                                                        | Trạng thái |
| ------- | ------------------------------------------------------------------------------- | ---------- |
| PSH-100 | ADR: PSH gọi Worker qua HTTPS (thay thế ADR-0005 local-only cho mục đích này)    | `IN_REVIEW` (ADR-0010 của PSH, owner chấp nhận 15/12/2026) |
| PSH-101 | Launcher: danh mục/cài/cập nhật/ghim/mở từ danh mục ký + manifest               | `IN_REVIEW` trừ ghim app (chưa làm, Q-20.26) |
| PSH-104 | Mô-đun "Quản lý tài khoản" (phạm vi bản 4: CR-039)                             | `IN_REVIEW` (PortableSoftwareHub#7, 16/12/2026) |
| PSH-105 | Hướng dẫn vận hành: giữ khóa gốc, đổi khóa Worker, thêm app mới                  | Chưa làm |

Task của bản 4 (PK-10…13, PSH-110…116, LIC-020…024): CR-039 §5, trạng thái ở `tasks.md`.

## 5. Hỏi đáp với owner

| #       | Câu hỏi                                                                 | Trả lời                                                                                                                       |
| ------- | ----------------------------------------------------------------------- | ----------------------------------------------------------------------------------------------------------------------------- |
| Q-20.1  | Bảng vai trò → permission (§3.4). sale / online_sale dùng acc-soft để làm gì? | Làm cho đủ role cho công ty                                                                                             |
| Q-20.2  | Hạn giấy phép mặc định? Hết hạn thì còn xem kết quả cũ không?           | ~~Offline không giới hạn~~ **bị thay bởi bản 3**: vé 7 ngày (Q-20.17). Xem kết quả cũ: Q-20.15                                 |
| Q-20.3  | Gắn giấy phép với máy hay một tài khoản dùng nhiều máy?                 | Nhiều máy                                                                                                                     |
| Q-20.4  | Có cần mật khẩu khi chọn tài khoản?                                     | Có tài khoản + mật khẩu và ghi nhớ đăng nhập trên máy (cách ghi nhớ ở bản 3: chưa quyết)                                       |
| Q-20.5  | Kênh tải bản cài?                                                       | Repo private lúc đầu, sau sẽ public                                                                                           |
| Q-20.6  | Ai giữ khóa gốc, bao nhiêu admin?                                       | Owner kiêm chủ                                                                                                                |
| Q-20.7  | Cập nhật `spec.md` §11.4 và đóng Q-017?                                 | Ok                                                                                                                            |
| Q-20.8  | Không kết nối GitHub thì đưa thay đổi quyền tới app bằng cách nào?      | Cloudflare miễn phí (10/12/2026); ~~tệp tĩnh đã ký~~ **bị thay bởi bản 3**: D1 + Worker (§3.3)                                 |
| Q-20.9  | Mật khẩu: tự đặt trên máy hay đặt ở Excel?                              | Tự đặt trên máy; **bị thay bởi bản 3**: mật khẩu băm trong D1, admin đặt lại (§3.3)                                            |
| Q-20.10 | Lúc repo riêng tư: chỉ máy owner có token, owner tự cài từng máy?       | Ok                                                                                                                            |
| Q-20.11 | Chỉ owner cấp key, hay admin cũng chặn/mở được?                         | Admin chặn/mở được; ~~khóa admin ẩn, mã hóa~~ **bị thay bởi bản 3**: admin là một tài khoản có `portal:admin` (§3.3)           |
| Q-20.12 | sale / online_sale mặc định chỉ xem quy trình và kết quả?               | Ok                                                                                                                            |
| Q-20.13 | Phần mềm sau này dùng chung tài khoản với acc-soft hay mỗi app một key? | Một tài khoản chung (12/12/2026)                                                                                              |
| Q-20.14 | Crate dùng chung đặt ở đâu?                                             | Repo riêng `portal-kit` (12/12/2026)                                                                                          |
| Q-20.15 | Hết hạn hoặc bị chặn: còn xem kết quả cũ không?                         | Chỉ xem (12/12/2026): đăng nhập được, chỉ còn `run.view` + `license.view`; không chạy, sửa, xuất                               |
| Q-20.16 | Nhiều tài khoản trên một máy: dữ liệu chung hay riêng?                  | Chung cho cả máy (12/12/2026); quyền quyết định ai làm được gì; nhật ký ghi tài khoản                                          |
| Q-20.17 | Vé dùng offline bao lâu?                                                | Tối đa 7 ngày (12/12/2026)                                                                                                    |
| Q-20.18 | Kiểm giấy phép bằng gì?                                                 | Cloudflare D1 + Worker, PSH là launcher (12/12/2026)                                                                          |

### Câu hỏi mở phát sinh khi làm LIC-002…007 (14/12/2026) — chờ owner

| #       | Câu hỏi | Hiện trạng (agent tạm chọn) |
| ------- | ------- | --------------------------- |
| Q-20.19 | Chế độ chỉ xem (Q-20.15) chỉ giữ `run.view` + `license.view` nên người chỉ xem không mở được danh sách quy trình (cần `workflow.view`). Có thêm `workflow.view` vào chế độ chỉ xem không? | Giữ đúng văn bản CR-020; đổi một dòng ở mẫu vai trò nếu owner quyết khác |
| Q-20.20 | `set_finding_status` (lưu xác minh kết quả) cần permission nào? | Tạm ánh xạ `workflow.run` |
| Q-20.21 | `audit_finding_event` và `workflow_version_event` chưa có cột tài khoản thực hiện; có làm migration thêm cột để nhật ký ghi tài khoản cho cả hai bảng không? | Chưa; chỉ các bảng đã có cột actor ghi tài khoản (dòng cũ giữ nguyên) |
| Q-20.22 | `settings.edit` và `run.export` chưa có lệnh Tauri tương ứng (chưa có màn Cài đặt có hiệu lực, chưa có xuất Excel). Gắn vào lệnh nào khi làm? | Permission đã có trong enum, chưa có lệnh dùng |
| Q-20.23 | Chuỗi làm mới vé có cần giới hạn cứng từ lần đăng nhập (ví dụ 90 ngày phải nhập lại mật khẩu) không? | Chưa giới hạn; chỉ có giới hạn 30 ngày không dùng (ADR-015) |
| Q-20.24 | Thêm `expires_at` vào `Grant` của `license-format` (v0.1.1)? | acc-soft tạm tính `issuedAt + 7 ngày` chỉ để hiển thị; quyết định chế độ dựa `Grant.status` |

### Câu hỏi mở phát sinh khi làm LIC-008, PSH-100/101 (15/12/2026) — chờ owner

Các quyết định phía PSH (Authenticode `NOTSIGNED` cho tài sản cổng, đọc khóa Uninstall theo tên hiển thị, giao vé `psh-portal.key`, làm mới 6 giờ) owner đã chấp nhận cùng ADR-0010 của PSH (15/12/2026); chi tiết ở ADR-015 mục "Quyết định khi làm LIC-008, PSH-100/101".

| #       | Câu hỏi | Hiện trạng (agent tạm chọn) |
| ------- | ------- | --------------------------- |
| Q-20.25 | `productName` acc-soft đổi thành "Sổ Cái" (thư mục cài `%LOCALAPPDATA%\Sổ Cái`, khóa Uninstall `Sổ Cái`) và tệp chạy `so-cai.exe`; bản cài trước tên "So Cai" không tự gỡ. Giữ cách này? | Đã đổi; máy đã cài bản cũ cần gỡ tay "So Cai" |
| Q-20.26 | Ghim app (PSH-101) làm khi nào? | Chưa làm; PSH chỉ cài, cập nhật, mở |
| Q-20.27 | Chống quay lui bản phát hành (ADR-015 §5.3) | Chưa quyết; PSH coi chuỗi phiên bản khác là "có bản khác", không so mới/cũ |
| Q-20.28 | Ký Authenticode bộ cài acc-soft | Chưa có chứng thư; PSH chỉ bắt SHA-256 khớp manifest ký, chữ ký hỏng vẫn chặn |

## 6. Thay đổi so với bản 2

Bỏ vì owner (12/12/2026) chọn D1 + Worker: gọn hơn và bớt phần quản trị khóa; đổi lại chặn tài khoản có hiệu lực sau tối đa 7 ngày.

- Sổ đăng ký `registry.json` (có `seq`, `key_version`, danh sách thu hồi chứng chỉ `revokedIssuers`) và việc ký, tải lên **Cloudflare Pages**: thay bằng D1 + Worker.
- Chứng chỉ riêng cho từng admin và **admin key vault** (kho khóa mã hóa: mật khẩu → Argon2id → XChaCha20-Poly1305, kèm token tải lên Cloudflare Pages): admin nay là tài khoản có `portal:admin`; chỉ còn một IssuerCert của Worker.
- Key vô hạn, `keyVersion`, trạng thái Blocked/Superseded trong key: vé có hạn 7 ngày; "bị chặn" do Worker báo khi làm mới.
- Mật khẩu đặt trên máy (băm Argon2id trong SQLite, kích hoạt bằng key, Windows Credential Manager): mật khẩu băm ở D1.
- `catalog.json` có `seq`: danh mục ký bằng khóa Worker, không `seq`.
- Dependency `argon2`, `chacha20poly1305`, `keyring` (nay chỉ còn là ứng viên ở PK-W2) và các task PK-002 cũ, PSH-102, PSH-103, PSH-106, phần tải sổ của LIC-007: thay bằng danh sách task §4.
- Các điểm tự chốt cũ của §3.9 không còn áp dụng (thu hồi admin, sổ do admin ký, khóa phát hành sinh trong kho khóa owner, sao lưu không khôi phục `registry_state`); điểm còn đúng đã nằm ở §3.4 (`config.*.edit`, `license.view`), §3.6 (PSH-100) và ADR-015 (thời điểm UTC, RFC 3339).

## 7. Thay đổi so với bản 3 (bản 4, 17/12/2026, theo CR-039)

Owner duyệt CR-039 ngày 17/12/2026 (Q-39.1…Q-39.5):

- §3.5: bỏ "app tự đăng nhập được, không bắt buộc qua PSH". Đăng nhập chỉ ở launcher; acc-soft không có màn hình đăng nhập, theo dõi hộp thư khi đang chạy, đăng xuất ở launcher là đăng xuất mọi app (`psh-portal.signout`).
- §3.6: PSH bắt đăng nhập khi mở, vào offline bằng vé còn hạn; thêm **Kích hoạt bằng key**; mục **Quản trị** gồm Tài khoản, Sản phẩm, khóa phát hành sinh trên máy người làm.
- §3.3, §3.4: thêm `POST /v1/activate`, `POST /v1/admin/accounts/{id}/activation-key`, `/v1/admin/products`, quyền `portal:products`.
- §3.7: thêm app qua trang Sản phẩm thay cho lệnh `wrangler d1 execute`, `keytool`.
- Không đổi: định dạng vé và chứng chỉ (`license-format`), hạn vé 7 ngày, chế độ chỉ xem.
