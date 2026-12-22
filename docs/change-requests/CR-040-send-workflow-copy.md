# CR-040 — Gửi bản sao quy trình cho tài khoản khác

| Thuộc tính | Giá trị |
|---|---|
| Trạng thái | `DRAFT` rev 2, 22/12/2026 — chờ chủ dự án duyệt |
| Yêu cầu | Chủ dự án, 22/12/2026 |
| Sửa đổi nếu duyệt | `spec.md` §2.2, §3, §5.1; `plan.md`; `tasks.md`; ADR-015 (Worker giữ tạm quy trình đang gửi); repo `Glannt/portal-kit` (`portal-worker`, migration `0003`) |
| Quan hệ CR-031 | Không làm sao lưu / đồng bộ cấu hình; phần đó vẫn `PROPOSED` ở CR-031 |
| Không thay đổi | Dữ liệu workbook không rời máy; ngữ nghĩa đối soát, tiền, golden fixtures; định dạng vé; danh mục quyền |

## 1. Yêu cầu và quyết định của chủ dự án (22/12/2026)

- "ở sổ cái cần làm thêm tính năng chia sẽ workflow để cho nhiều người cùng nghiệp vụ cần và ít cần thực làm lại từ đầu"
- "chia sẻ qua account thông qua D1"
- Chia sẻ là **tạo một quy trình mới giống quy trình này rồi gửi cho người đó**, không phải dùng chung một quy trình. Vì vậy không có theo dõi bản gốc, "Có bản mới", cập nhật hay thu hồi (rev 1 hiểu sai).
- Gửi trong hệ thống. Phải tránh gửi nhầm khi hai người trùng tên: kiểm trùng tên, **hoặc** mỗi người một mã riêng, dán mã vào là gửi được.

Chọn cách mã riêng: **mã tài khoản** hiện có (`accounts.id`) đã là khóa chính nên không thể trùng, không đổi được, và app đã hiện ở hộp Giấy phép. Tên hiển thị thì trùng được, nên chỉ dùng để người gửi xác nhận, không dùng để tìm người. Không cần sinh thêm loại mã mới.

## 2. Hiện trạng

- Một quy trình = sơ đồ + các định nghĩa mà bước nêu tên: khai báo cột (`schema`), cấu hình đối soát (`set`), bộ tiêu chí (`criteria`). Bước không ghim phiên bản thì dùng bản mới nhất.
- Bộ tiêu chí giữ bản sao của tiêu chí thư viện; `lib` chỉ để hiện và cập nhật, không dùng khi chạy. Gói không cần kèm thư viện.
- Sơ đồ không chứa đường dẫn tệp; tệp được chọn khi chạy.
- Chữ người dùng tự gõ (từ khóa, giá trị lọc, tên phương thức thanh toán, tên, mô tả) có thể chứa tên người hoặc số tài khoản. Máy không nhận ra hết được.
- Thân yêu cầu Worker tối đa 16 KiB.
- Vé có mã quyền `acc-soft:*` mà app không biết thì app từ chối cả vé (`LICENSE_UNKNOWN_PERMISSION`, ADR-015 §5). **Không thêm mã quyền mới**: tài khoản được cấp mã đó sẽ không đăng nhập được ở bản 0.2.0.
- Cỡ đo trên máy phát triển, 22/12/2026: sơ đồ lớn nhất 4,6 KB, định nghĩa lớn nhất 3,1 KB.

## 3. Cách làm đã cân nhắc

| Cách | Được / mất | Kết quả |
|---|---|---|
| Gửi tệp | Không cần máy chủ; phải tự chuyển tệp | Chủ dự án không chọn |
| Dùng chung một quy trình trên máy chủ | Nhận cập nhật; phức tạp, sai yêu cầu | Chủ dự án bác |
| Gửi bản sao vào hộp nhận của một mã tài khoản, qua D1 | Dùng tài khoản sẵn có; máy chủ chỉ giữ tạm | **Chọn** |

## 4. Màn hình

### 4.1 Gửi

1. Menu của quy trình → **Gửi cho người khác…** (cần `workflow.edit`).
2. Hộp hiện phiên bản sẽ gửi (bản đã lưu mới nhất, không gồm nháp) và **các chữ bạn đã gõ** để soát, kèm câu "Đừng gửi nếu có tên khách, số điện thoại hoặc số tài khoản".
3. Dán mã người nhận → **Tìm** → hiện "‹Tên› · ‹mã›". Không thấy mã: "Không có tài khoản này". Không gửi cho chính mình.
4. **Gửi** → toast "Đã gửi cho ‹Tên›". Gửi cho người khác thì lặp lại bước 3; hộp vẫn mở.

### 4.2 Nhận

1. Nút **Được gửi** ở danh sách quy trình, có số đang chờ. App hỏi máy chủ khi mở danh sách và khi bấm nút, không hỏi định kỳ.
2. Mỗi dòng: tên quy trình, tên và mã người gửi, ngày gửi, **Nhận** / **Bỏ qua**.
3. **Nhận** → tạo quy trình mới trên máy và mở nó. Trùng tên thì thêm " (2)", " (3)"…; đổi tên như mọi quy trình.
4. **Bỏ qua** → hỏi lại, rồi xóa khỏi hộp nhận.
5. Mất mạng: báo rõ và có **Thử lại**; quy trình đã nhận chạy offline.

Mã của mình: hộp Giấy phép có thêm nút **Sao chép mã** cạnh mã tài khoản.

Quyền nhận: `workflow.run`, vì nhận chỉ thêm quy trình mới, không đổi cấu hình có sẵn. Kế toán nhận và chạy được; sửa thì theo quyền sửa sẵn có của tài khoản đó.

## 5. Thiết kế

### 5.1 Gói

JSON `acc-soft.workflow-copy/1`: `format`, `workflow`, `definitions[] {kind, key, version, definition}`.

- Khi tạo: ghim phiên bản của mọi bước, chỉ lấy định nghĩa bước dùng tới, bỏ `lib`, chuẩn hóa JSON. Thiếu hoặc không chạy được định nghĩa nào thì không cho gửi.
- Không đưa vào: người tạo, lý do sửa, sự kiện, nháp, lần chạy, phát hiện, tên / hash tệp nguồn, vé.
- Tối đa 128 KiB, 100 định nghĩa.

### 5.2 Kiểm tra trước khi lưu (app, trong lõi Rust)

Gói từ máy chủ là dữ liệu không tin cậy. Từ chối cả gói, không lưu gì, khi:

| Tình huống | Mã |
|---|---|
| Định dạng lạ, bước lạ hoặc trường bản app này không biết (đọc rồi ghi lại không ra đúng nội dung cũ) | `COPY_FORMAT_UNSUPPORTED` — "Cần cập nhật Sổ Cái" |
| Quá cỡ, JSON hỏng | `COPY_CORRUPT` |
| Bước nêu định nghĩa không có trong gói | `COPY_INCOMPLETE`, nêu tên bước |
| Sơ đồ hoặc định nghĩa không qua bộ kiểm hiện có | mã lỗi hiện có |

Bị từ chối thì mục vẫn ở hộp nhận, để nhận lại sau khi cập nhật app.

Lưu trong **một transaction**: mỗi định nghĩa có mã mới, phiên bản 1; sơ đồ trỏ sang mã mới. Không ghi đè và không dùng chung cấu hình sẵn có, kể cả khi giống hệt, vì "Lưu" ghi đè tại chỗ sẽ làm đổi quy trình khác. Sự kiện `CREATED` ghi `source_key` = mã lượt gửi.

Lưu xong mới báo máy chủ xóa. Nếu bước xóa lỗi, lần sau thấy `source_key` đã có thì chỉ xóa lại, không tạo quy trình thứ hai.

### 5.3 Worker

Migration `0003`: `workflow_transfers(id, sender_id, recipient_id, name, package, created_at, expires_at)`.

| Endpoint | Quyền | Việc |
|---|---|---|
| `POST /v1/transfers/recipient` `{accountId}` | `workflow.edit` | Trả tên hiển thị của mã đó |
| `POST /v1/transfers` `{recipientId, name, package}` | `workflow.edit` | Gửi |
| `GET /v1/transfers` | `workflow.run` | Hộp nhận của mình, không kèm gói |
| `GET /v1/transfers/{id}` | `workflow.run`, đúng người nhận | Lấy gói |
| `DELETE /v1/transfers/{id}` | `workflow.run`, đúng người nhận | Đã nhận hoặc bỏ qua: xóa |

- Xác thực bằng vé còn hạn như API quản trị; trạng thái và quyền đọc lại từ D1, không tin danh sách quyền trong vé.
- Không phải người nhận: `404`, giống như mã không tồn tại.
- Người nhận bị chặn hoặc không có `workflow.run`: `RECIPIENT_UNAVAILABLE`, không gửi.
- Giới hạn: gói 128 KiB (chỉ endpoint gửi; endpoint khác giữ 16 KiB); mỗi hộp nhận tối đa 50 mục, mỗi người gửi tối đa 50 mục đang chờ.
- Chưa nhận sau 30 ngày thì hết hạn; dòng hết hạn không hiện nữa và bị xóa ở lần gửi kế tiếp. Nhận xong thì nội dung bị xóa ngay.
- `audit`: gửi, xóa; ghi mã hai tài khoản và mã lượt gửi, không ghi tên quy trình hay nội dung. Vé và gói không vào log ở cả hai phía.

Giới hạn chấp nhận: người có `workflow.edit` đoán đúng một mã thì thấy tên hiển thị của tài khoản đó; người quản trị D1 đọc được gói trong lúc chờ nhận.

## 6. Tiêu chí nghiệm thu

| Mã | Tiêu chí |
|---|---|
| AC-CPY-001 | A gửi; B có cơ sở dữ liệu trống nhận, chọn tệp và chạy ra cùng kết quả, không khai báo gì |
| AC-CPY-002 | B sửa bản nhận: quy trình của A không đổi, và ngược lại |
| AC-CPY-003 | Gói không có khóa nào ngoài §5.1; test liệt kê đủ khóa |
| AC-CPY-004 | Trùng tên quy trình: thêm số; cấu hình sẵn có không đổi SHA-256 |
| AC-CPY-005 | Mỗi tình huống ở §5.2 bị từ chối và số dòng trong cơ sở dữ liệu không đổi |
| AC-CPY-006 | Hai tài khoản trùng tên hiển thị: gói tới đúng mã đã dán; màn hình luôn hiện cả tên và mã |
| AC-CPY-007 | Người khác, tài khoản bị chặn, vé hết hạn, thiếu quyền: máy chủ từ chối dù gọi thẳng API |
| AC-CPY-008 | Xóa trên máy chủ lỗi sau khi lưu: nhận lại không tạo bản thứ hai |
| AC-CPY-009 | Mất mạng hoặc máy chủ lỗi: báo tiếng Việt, không treo giao diện, không lưu dở |
| AC-CPY-010 | App 0.2.0 vẫn đăng nhập được sau khi Worker mới chạy |

## 7. Task

| Mã | Repo | Việc | Phụ thuộc |
|---|---|---|---|
| PK-20 | portal-kit | Migration `0003`, `Store`, 5 endpoint, test trên `MemStore` và D1 local | duyệt CR |
| CPY-001 | acc-soft | Tạo, kiểm và lưu gói trong `audit-core`; test AC-CPY-001…005 | duyệt CR |
| CPY-002 | acc-soft | Lệnh Tauri và gọi Worker (dùng lại `Http`, thời gian chờ 10 giây) | PK-20, CPY-001 |
| CPY-003 | acc-soft | Hộp gửi, hộp nhận, nút Sao chép mã | CPY-002 |
| CPY-004 | cả hai | Chạy đủ quy trình với Worker và D1 local, hai cơ sở dữ liệu app | CPY-003 |

Migration trên D1 thật và deploy Worker: **chỉ khi chủ dự án đồng ý riêng**. Thứ tự: migration `0003` → Worker → bản app mới. Quay lui: deploy lại Worker cũ; bảng mới không ảnh hưởng bảng cũ.
