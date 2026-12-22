# CR-039 — Đăng nhập một lần qua launcher; quản trị tài khoản, key kích hoạt và khóa phát hành trong PortableSoftwareHub

| Thuộc tính        | Giá trị |
| ----------------- | ------- |
| Trạng thái        | `APPROVED` 17/12/2026 — chủ dự án duyệt theo thiết kế §4 (bản nháp 16/12/2026); đã sửa CR-020 lên bản 4, ADR-015 sửa đổi 3, `tasks.md` (LIC-024) |
| Yêu cầu           | Chủ dự án, 16/12/2026 |
| Sửa đổi nếu duyệt | CR-020 (bản 3 → bản 4: §3.5 đăng nhập trong app, §3.6 PSH, §3.7 thêm app); ADR-015; `tasks.md`; repo `Glannt/portal-kit` (Worker, keytool); repo `Glannt/PortableSoftwareHub` (launcher); hướng dẫn trong `Glannt/glannt-docs` |
| Không thay đổi    | Định dạng vé và chứng chỉ (`license-format`), ngữ nghĩa đối soát, dữ liệu workbook không rời máy |

## 1. Yêu cầu

- Bỏ việc tạo tài khoản, sản phẩm và khóa bằng lệnh (`wrangler d1 execute`, `keytool`).
- Owner và admin được cấp quyền tạo tài khoản, key kích hoạt và khóa phát hành ngay trong PortableSoftwareHub.
- Khách tải launcher về, **đăng nhập ở launcher trước**; sau đó mở acc-soft hay app nào khác cũng không phải đăng nhập lại.

## 2. Hiện trạng (16/12/2026)

- Worker có `GET/POST /v1/admin/accounts`, `PATCH /v1/admin/accounts/{id}` (cần `portal:admin` hoặc `portal:owner`); không có API sản phẩm.
- Owner đầu tiên, sản phẩm: chèn tay bằng `wrangler d1 execute`. Khóa phát hành, ký manifest: `keytool`.
- PSH (bản Slint): đăng nhập ở trang Ứng dụng, các trang khác không cần đăng nhập. Giao vé `psh-portal.key` vào `%APPDATA%\<appDataId>\licenses\inbox\` khi cài và khi làm mới; đăng xuất hub không đụng tới app. Chưa có trang quản trị (PSH-104 `TODO`).
- acc-soft: màn hình đăng nhập riêng (LoginScreen); đọc inbox chỉ lúc khởi động.

## 3. Quyết định của chủ dự án (16/12/2026)

| #       | Câu hỏi | Trả lời |
| ------- | ------- | ------- |
| Q-39.1 | Làm khóa phát hành hay key cấp tài khoản? | Cả hai |
| Q-39.2 | Ai tạo sản phẩm, khóa phát hành, key? | Owner, và admin **được cấp quyền** |
| Q-39.3 | acc-soft giữ đăng nhập riêng khi không có launcher? | Không |
| Q-39.4 | Đăng xuất launcher thì đăng xuất các app? | Có |
| Q-39.5 | Launcher mở được khi mất mạng? | Có, khi vé còn hạn (7 ngày) |

## 4. Thiết kế

### 4.1. Quyền

| Mã quyền | Cho phép | Ai cấp |
| -------- | -------- | ------ |
| `portal:owner` | Mọi việc | Owner khác |
| `portal:admin` | Tạo, sửa, chặn tài khoản; cấp key kích hoạt | Owner |
| `portal:products` (mới) | Thêm, sửa sản phẩm; đăng ký, đổi khóa phát hành | Owner |

Admin không tự cấp quyền mình không có (quy tắc `delegable` hiện có). Admin không có `portal:products` thì không thấy trang Sản phẩm.

### 4.2. Key kích hoạt tài khoản

- Admin tạo tài khoản theo một trong hai cách: đặt mật khẩu ngay (như hiện nay), hoặc **cấp key kích hoạt**.
- Key: chuỗi ngẫu nhiên, hiện **một lần** cho admin; Worker chỉ lưu bản băm. Dùng một lần, hạn mặc định 7 ngày (admin chọn được).
- Khách mở launcher → **Kích hoạt bằng key**: nhập mã tài khoản, key, mật khẩu mới → Worker đặt mật khẩu, đánh dấu key đã dùng, trả vé.
- Quên mật khẩu: admin cấp key mới cho tài khoản đó (key cũ chưa dùng bị hủy).
- Key sai, hết hạn, đã dùng: cùng mã lỗi `ACTIVATION_FAILED`; tính vào khóa đăng nhập 5 lần / 15 phút.

### 4.3. Khóa phát hành và sản phẩm

- Trang Sản phẩm trong launcher: thêm sản phẩm (mã, `app_data_id`, tên, `manifest_url`, quyền, vai trò mẫu).
- **Tạo khóa phát hành**: launcher sinh cặp Ed25519 trên máy người làm; **khóa riêng** lưu ra tệp do người đó chọn (cảnh báo: cất ngoài máy, mất là phải đổi khóa); chỉ **khóa công khai** gửi lên Worker (`release_key`).
- Đổi khóa: đăng ký khóa công khai mới; manifest cũ ký bằng khóa cũ không còn được nhận.
- Ký manifest trong launcher (thay `keytool sign-manifest`): P2, làm sau.
- Owner đầu tiên: vẫn tạo bằng lệnh một lần khi dựng Worker (README portal-kit §2).

### 4.4. Đăng nhập một lần

- Launcher: mở lên là màn hình **Đăng nhập** / **Kích hoạt bằng key**; chưa đăng nhập thì không vào trang nào.
- Mất mạng: có vé còn hạn thì vào được; cài, cập nhật, quản trị cần mạng.
- Launcher giao vé vào inbox của mọi app đã cài khi đăng nhập, khi làm mới vé và ngay trước khi **Mở** một app.
- Đăng xuất launcher: xóa vé chưa đọc (`psh-portal.key`) và ghi `psh-portal.signout` (nội dung: id tài khoản) vào inbox của mọi app đã từng chạy. App đọc tệp này: nếu đúng tài khoản đang dùng thì xóa vé đã lưu và về màn hình chờ. Lần giao vé sau, launcher xóa `psh-portal.signout` trước khi ghi vé. Cần tệp riêng vì app đọc xong vé thì chuyển vé khỏi inbox, xóa `psh-portal.key` không đủ báo đăng xuất.
- acc-soft: bỏ LoginScreen. Không có vé hợp lệ → màn hình "Mở Sổ Cái từ PortableSoftwareHub". Theo dõi inbox khi đang chạy; vé của tài khoản khác → chuyển tài khoản; vé bị xóa → về màn hình chờ. Menu tài khoản: bỏ **Đăng xuất** (đăng xuất ở launcher), giữ **Giấy phép**.
- acc-soft vẫn tự làm mới vé với Worker (6 giờ) để chạy được khi launcher đóng.

## 5. Task

### portal-kit

| Mã | Việc | Phụ thuộc |
| -- | ---- | --------- |
| PK-10 | Quyền `portal:products`; `GET/POST/PATCH /v1/admin/products` (kiểm `release_key` 32 byte, `manifest_url` https, JSON quyền/vai trò); audit | — |
| PK-11 | Bảng `activation_keys` (migration 0002); `POST /v1/admin/accounts/{id}/activation-key`; `POST /v1/activate {accountId,key,password}` → `{ticket}` | — |
| PK-12 | Tạo tài khoản kèm vai trò mẫu; phân trang liệt kê tài khoản | — |
| PK-13 | Test, README (bỏ bước chèn sản phẩm bằng lệnh), mã lỗi mới | PK-10…12 |

### PortableSoftwareHub

| Mã | Việc | Phụ thuộc |
| -- | ---- | --------- |
| PSH-110 | Màn hình đăng nhập bắt buộc khi mở; vào offline bằng vé còn hạn | — |
| PSH-111 | Màn hình **Kích hoạt bằng key** | PK-11 |
| PSH-112 | Giao vé khi đăng nhập, làm mới, trước khi Mở; đăng xuất xóa vé đã giao | — |
| PSH-104 | Trang **Quản lý tài khoản** (admin/owner): liệt kê, tạo (mật khẩu hoặc key), chặn/mở, cấp key mới, sửa quyền | PK-11, PK-12 |
| PSH-113 | Trang **Sản phẩm** (`portal:products`): thêm/sửa, tạo và đổi khóa phát hành | PK-10 |
| PSH-114 | Thông báo tiếng Việt cho mã lỗi admin, `ACTIVATION_FAILED` | PK-10, PK-11 |
| PSH-115 | Bộ cài và trang tải launcher (GitHub Release) | — |
| PSH-116 | Ký manifest trong launcher (P2) | PSH-113 |
| PSH-105 | Hướng dẫn vận hành (cập nhật theo CR này) | tất cả |

### acc-soft

| Mã | Việc | Phụ thuộc |
| -- | ---- | --------- |
| LIC-020 | Bỏ LoginScreen; màn hình chờ "Mở Sổ Cái từ PortableSoftwareHub" | PSH-112 |
| LIC-021 | Theo dõi inbox khi đang chạy; chuyển tài khoản; `psh-portal.signout` → màn hình chờ | PSH-112 |
| LIC-022 | Menu tài khoản: bỏ Đăng xuất | LIC-020 |
| LIC-023 | Sửa "Người tạo: Người dùng cục bộ" ở thẻ Tổng quan (`WorkflowTab.tsx:1651`) | — |
| LIC-024 | Cập nhật CR-020 lên bản 4, ADR-015, hướng dẫn người dùng (hướng dẫn người dùng ở `Glannt/glannt-docs`, làm riêng) | LIC-020…022 |

Thứ tự: PK-10…12 và PSH-110, PSH-112 song song → PSH-111, PSH-104, PSH-113, LIC-020…022 → PK-13, PSH-114 → PSH-115 → LIC-024, PSH-105.

## 6. Rủi ro

- Người có `portal:products` quyết định được hub cài gì lên máy khách: chỉ cấp cho người tin cậy; mọi thay đổi `release_key` ghi audit.
- Khóa riêng phát hành nằm trên máy người tạo: mất máy là phải đổi khóa.
- Bỏ đăng nhập trong acc-soft: máy không có launcher thì không dùng được acc-soft (chấp nhận theo Q-39.3).
