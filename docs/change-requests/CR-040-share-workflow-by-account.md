# CR-040 — Chia sẻ quy trình qua tài khoản

| Thuộc tính | Giá trị |
|---|---|
| Trạng thái | `DRAFT` 22/12/2026 — chờ chủ dự án trả lời Q-40.1…3 và duyệt |
| Yêu cầu | Chủ dự án, 22/12/2026 |
| Sửa đổi nếu duyệt | `spec.md` §2.2, §3, §5.1; `plan.md`; `tasks.md`; ADR-015 (Worker giữ thêm gói quy trình được chia sẻ); repo `Glannt/portal-kit` (`portal-worker`, migration `0003`) |
| Quan hệ CR-031 | Dùng lại hướng D1. Không làm sao lưu / đồng bộ toàn bộ cấu hình; phần đó vẫn `PROPOSED` ở CR-031 |
| Không thay đổi | Dữ liệu workbook không rời máy; ngữ nghĩa đối soát, tiền, golden fixtures; định dạng vé; danh mục quyền |

## 1. Yêu cầu

- "ở sổ cái cần làm thêm tính năng chia sẽ workflow để cho nhiều người cùng nghiệp vụ cần và ít cần thực làm lại từ đầu"
- "chia sẻ qua account thông qua D1"

Mục tiêu: người thứ hai lấy quy trình về, chọn tệp Excel của mình và chạy, không khai báo lại.

## 2. Hiện trạng

- Một quy trình = sơ đồ + các định nghĩa mà bước nêu tên: khai báo cột (`schema`), cấu hình đối soát (`set`), bộ tiêu chí (`criteria`). Bước không ghim phiên bản thì dùng bản mới nhất.
- Bộ tiêu chí giữ bản sao của tiêu chí thư viện; `lib` chỉ để hiện và cập nhật, không dùng khi chạy. Gói không cần kèm thư viện.
- Sơ đồ không chứa đường dẫn tệp; tệp được chọn khi chạy.
- Chữ người dùng tự gõ (từ khóa, giá trị lọc, tên phương thức thanh toán, tên, mô tả) có thể chứa tên người hoặc số tài khoản. Máy không nhận ra hết được.
- `portal-worker` có `accounts`, `grants`, `products`, `audit`, `activation_keys`. Không có nhóm hay cửa hàng, nên không biết tài khoản nào thuộc cùng một nơi. Thân yêu cầu tối đa 16 KiB.
- Vé có mã quyền `acc-soft:*` mà app không biết thì app từ chối cả vé (`LICENSE_UNKNOWN_PERMISSION`, ADR-015 §5). **Không được thêm mã quyền mới**: bản 0.2.0 đang dùng sẽ không đăng nhập được.
- Cỡ đo trên máy phát triển, 22/12/2026: sơ đồ lớn nhất 4,6 KB, định nghĩa lớn nhất 3,1 KB.

## 3. Cách làm đã cân nhắc

| Cách | Được / mất | Kết quả |
|---|---|---|
| Gửi tệp | Không cần máy chủ; phải tự gửi, gửi lại khi sửa | Chủ dự án không chọn |
| Chia sẻ cho mã tài khoản cụ thể, qua D1 | Dùng tài khoản sẵn có; phải nhập mã người nhận | Chủ dự án chọn hướng tài khoản + D1; phạm vi chờ Q-40.1 |
| Thư viện chung cho mọi tài khoản hoặc theo nhóm | Tiện hơn; cần khái niệm nhóm, nếu không quy trình lộ sang khách khác | Để sau |

## 4. Câu hỏi chờ chủ dự án

| Mã | Câu hỏi | Mặc định đề xuất |
|---|---|---|
| Q-40.1 | Chia sẻ cho ai? | Từng mã tài khoản do người gửi nhập, tối đa 20 |
| Q-40.2 | Kế toán (chỉ xem và chạy) có tự lấy quy trình về được không? | Có: ai có `workflow.run` đều lấy được. Lấy về chỉ thêm mới, không sửa cấu hình có sẵn. Sửa bản đã lấy vẫn cần quyền sửa |
| Q-40.3 | Bản gốc đổi thì sao? | Người nhận giữ bản riêng, thấy nhãn "Có bản mới", tự bấm lấy; bản cũ còn nguyên |

Mặc định không cần hỏi riêng, chủ dự án duyệt cùng CR:

- Người chia sẻ cần `workflow.edit`. Chỉ người đã chia sẻ được cập nhật hoặc thu hồi.
- Thu hồi: người nhận không lấy được nữa; bản đã lấy về máy vẫn còn và vẫn chạy.
- Gói giữ trên máy chủ tới khi thu hồi. Thu hồi thì xóa nội dung gói; nhật ký chỉ giữ ai, lúc nào, mã chia sẻ.
- Tài khoản người gửi bị chặn: người nhận không lấy được cho tới khi mở chặn.
- Người quản trị cơ sở dữ liệu đọc được nội dung gói (không mã hóa đầu cuối). Không có màn hình quản trị để xem gói của người khác.

## 5. Màn hình

### 5.1 Chia sẻ (người gửi)

1. Menu của quy trình → **Chia sẻ…**. Chỉ hiện khi có `workflow.edit`.
2. Hộp hiện: phiên bản sẽ gửi (mặc định bản mới nhất đã lưu, không gồm nháp), các thành phần kèm theo, và **các chữ bạn đã gõ** để soát, kèm câu "Đừng chia sẻ nếu có tên khách, số điện thoại hoặc số tài khoản".
3. Nhập mã tài khoản người nhận → tích "Tôi đã xem lại" → **Chia sẻ**.
4. Mã không có: báo đúng mã đó và không gửi gì.
5. Mở lại hộp này: thấy người đang nhận; thêm / bớt người, **Cập nhật bản mới**, **Thu hồi**.

### 5.2 Lấy về (người nhận)

1. Danh sách quy trình → **Được chia sẻ**: tên, người gửi, ngày cập nhật, nhãn Chưa lấy / Đã lấy / Có bản mới.
2. Bấm một dòng: xem trước các bước và thành phần, ô tên (gợi ý "‹tên› (2)" khi trùng).
3. **Lấy về** → mở quy trình vừa tạo; người nhận bấm Chạy và chọn tệp.
4. Mất mạng: báo rõ và có **Thử lại**; quy trình đã lấy vẫn chạy offline.

## 6. Thiết kế

### 6.1 Gói

JSON `acc-soft.workflow-share/1`: `format`, `appVersion`, `workflow`, `definitions[] {kind, key, version, sha256, definition}`.

- Khi tạo: ghim phiên bản của mọi bước, chỉ lấy định nghĩa bước dùng tới, bỏ `lib`, chuẩn hóa JSON. Thiếu hoặc không chạy được định nghĩa nào thì không cho chia sẻ.
- Không đưa vào: người tạo, lý do sửa, sự kiện, nháp, lần chạy, phát hiện, tên / hash tệp nguồn, vé.
- Tối đa 128 KiB, 100 định nghĩa.

### 6.2 Kiểm tra trước khi lưu (app, trong lõi Rust)

Gói từ máy chủ là dữ liệu không tin cậy. Từ chối cả gói, không lưu gì, khi:

| Tình huống | Mã |
|---|---|
| Định dạng lạ, bước lạ hoặc trường mà bản app này không biết (đọc rồi ghi lại không ra đúng nội dung cũ) | `SHARE_FORMAT_UNSUPPORTED` — "Cần cập nhật Sổ Cái" |
| Quá cỡ, JSON hỏng, SHA-256 không khớp | `SHARE_CORRUPT` |
| Bước nêu định nghĩa không có trong gói | `SHARE_INCOMPLETE`, nêu tên bước |
| Sơ đồ hoặc định nghĩa không qua bộ kiểm hiện có | mã lỗi hiện có |

Lưu trong **một transaction**: mỗi định nghĩa có mã mới, phiên bản 1; sơ đồ trỏ sang mã mới. Không ghi đè, không dùng chung với cấu hình sẵn có, kể cả khi giống hệt, vì "Lưu" ghi đè tại chỗ sẽ làm đổi quy trình khác. Sự kiện `CREATED` ghi `source_key` = mã chia sẻ, `source_version` = số bản; nhãn "Có bản mới" tính từ đó, không cần migration ở app.

### 6.3 Worker

Migration `0003`:

- `workflow_shares(id, owner_id, name, revision, package, sha256, created_at, updated_at)`
- `workflow_share_recipients(share_id, account_id)`

| Endpoint | Ai | Việc |
|---|---|---|
| `POST /v1/shares` | `workflow.edit` | Tạo |
| `GET /v1/shares` | `workflow.edit` hoặc `workflow.run` | Danh sách đã gửi và được nhận, không kèm gói |
| `GET /v1/shares/{id}` | người gửi, người nhận | Lấy gói |
| `PUT /v1/shares/{id}` | người gửi | Bản mới và / hoặc danh sách người nhận |
| `DELETE /v1/shares/{id}` | người gửi | Thu hồi |

- Xác thực bằng vé còn hạn như API quản trị; trạng thái và quyền đọc lại từ D1, không tin danh sách quyền trong vé.
- Không phải người gửi hoặc người nhận: `404`, giống như mã không tồn tại.
- Giới hạn: gói 128 KiB (chỉ `POST` / `PUT` của shares; endpoint khác giữ 16 KiB), 50 chia sẻ mỗi người gửi, 20 người nhận mỗi chia sẻ.
- Chỉ người có `workflow.edit` biết được một mã tài khoản có tồn tại hay không. Không có danh bạ tài khoản.
- Ghi `audit`: tạo, cập nhật, thu hồi; không ghi tên quy trình hay nội dung.
- Vé, nội dung gói không vào log ở cả hai phía.

## 7. Tiêu chí nghiệm thu

| Mã | Tiêu chí |
|---|---|
| AC-SHR-001 | Máy A chia sẻ; máy B có cơ sở dữ liệu trống lấy về, chọn tệp và chạy ra cùng kết quả, không khai báo gì |
| AC-SHR-002 | Gói không có khóa nào ngoài §6.1; test liệt kê đủ khóa |
| AC-SHR-003 | Trùng tên: gợi ý tên mới; cấu hình sẵn có không đổi SHA-256 |
| AC-SHR-004 | Mỗi tình huống ở §6.2 bị từ chối và số dòng trong cơ sở dữ liệu không đổi |
| AC-SHR-005 | Tài khoản ngoài danh sách, bị chặn, vé hết hạn, thiếu quyền: máy chủ từ chối dù gọi thẳng API |
| AC-SHR-006 | Thu hồi: người nhận không lấy được; bản đã lấy vẫn chạy |
| AC-SHR-007 | Cập nhật: người nhận thấy "Có bản mới"; lấy về ra quy trình riêng, bản cũ không đổi |
| AC-SHR-008 | Mất mạng hoặc máy chủ lỗi: báo tiếng Việt, không treo giao diện, không lưu dở |
| AC-SHR-009 | App 0.2.0 vẫn đăng nhập được sau khi Worker mới chạy |

## 8. Task

| Mã | Repo | Việc | Phụ thuộc |
|---|---|---|---|
| PK-20 | portal-kit | Migration `0003`, `Store`, 5 endpoint, test trên `MemStore` và D1 local | duyệt CR |
| SHR-001 | acc-soft | Tạo, kiểm và lưu gói trong `audit-core`; test AC-SHR-001…004 | duyệt CR |
| SHR-002 | acc-soft | Lệnh Tauri và gọi Worker (dùng lại `Http`, thời gian chờ 10 giây) | PK-20, SHR-001 |
| SHR-003 | acc-soft | Hộp Chia sẻ, màn Được chia sẻ | SHR-002 |
| SHR-004 | cả hai | Chạy đủ quy trình với Worker và D1 local, hai cơ sở dữ liệu app | SHR-003 |

Migration trên D1 thật và deploy Worker: **chỉ khi chủ dự án đồng ý riêng**. Thứ tự: migration `0003` → Worker → bản app mới. Quay lui: deploy lại Worker cũ; hai bảng mới không ảnh hưởng bảng cũ.
