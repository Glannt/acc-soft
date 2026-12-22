# CR-040 — Gửi bản sao quy trình cho tài khoản khác

| Thuộc tính | Giá trị |
|---|---|
| Trạng thái | `APPROVED` rev 4, 22/12/2026 — chủ dự án duyệt, thêm công tắc §4.3. Chưa duyệt: chạy migration trên D1 thật, deploy Worker, phát hành |
| Yêu cầu | Chủ dự án, 22/12/2026 |
| Sửa đổi nếu duyệt | `spec.md` §2.2, §3, §5.1; `plan.md`; `tasks.md`; ADR-015 (Worker giữ tạm quy trình đang gửi); repo `Glannt/portal-kit` (`portal-worker`, migration `0003`) |
| Quan hệ CR-031 | Không làm sao lưu / đồng bộ cấu hình; phần đó vẫn `PROPOSED` ở CR-031 |
| Người duyệt | Chủ dự án |
| Pháp lý / kế toán | Không có: không thêm hay đổi công thức, quy tắc |
| Tương thích | Không đổi dữ liệu sẵn có ở app; Worker chỉ thêm bảng; app cũ không bị ảnh hưởng |
| Không thay đổi | Dòng dữ liệu, tệp và kết quả không rời máy (chỉ cấu hình được gửi: tên cột, tên sheet và chữ người dùng đã gõ hoặc chọn); ngữ nghĩa đối soát, tiền, golden fixtures; định dạng vé; danh mục quyền |

## 1. Yêu cầu và quyết định của chủ dự án (22/12/2026)

- "ở sổ cái cần làm thêm tính năng chia sẽ workflow để cho nhiều người cùng nghiệp vụ cần và ít cần thực làm lại từ đầu"
- "chia sẻ qua account thông qua D1"
- Chia sẻ là **tạo một quy trình mới giống quy trình này rồi gửi cho người đó**, không phải dùng chung một quy trình. Vì vậy không có theo dõi bản gốc, "Có bản mới", cập nhật hay thu hồi (rev 1 hiểu sai).
- Gửi trong hệ thống. Phải tránh gửi nhầm khi hai người trùng tên: kiểm trùng tên, **hoặc** mỗi người một mã riêng, dán mã vào là gửi được.

Chọn cách mã riêng: mỗi tài khoản có một **mã nhận** ngẫu nhiên 8 ký tự, ví dụ `K7M2-9QXP`, do máy chủ cấp một lần và không trùng.

Không dùng mã tài khoản (`accounts.id`) vì đó là tên đăng nhập: đoán được, gõ nhầm có thể trúng người thật khác, và ai biết nó có thể làm khóa đăng nhập 15 phút. Tên hiển thị trùng được, nên chỉ để người gửi xác nhận.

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

1. Menu của quy trình → **Gửi cho người khác…** (cần `workflow.edit`). Đang xem phiên bản nào thì gửi phiên bản đó; mở từ danh sách thì gửi bản mới nhất.
2. Hộp hiện phiên bản sẽ gửi (không gồm nháp) và **mọi chữ có trong gói** để soát, lấy bằng cách duyệt toàn bộ gói nên không sót trường nào, kèm câu "Đừng gửi nếu có tên khách, số điện thoại hoặc số tài khoản".
3. Dán mã nhận → **Tìm** → hiện "‹Tên› · ‹mã nhận›". Không thấy: "Không có mã nhận này". Không gửi cho chính mình. Sửa ô mã thì phải Tìm lại mới gửi được.
4. **Gửi** → toast "Đã gửi cho ‹Tên›". Gửi cho người khác thì lặp lại bước 3; hộp vẫn mở.

### 4.2 Nhận

1. Nút **Được gửi** ở danh sách quy trình, có số đang chờ. App hỏi máy chủ khi mở danh sách và khi bấm nút, không hỏi định kỳ.
2. Mỗi dòng: tên quy trình, tên người gửi, ngày gửi, **Nhận** / **Bỏ qua**.
3. **Nhận** → tạo quy trình mới trên máy và mở nó. Trùng tên thì thêm " (2)", " (3)"…, cắt bớt tên để vừa 80 ký tự.
4. **Bỏ qua** → hỏi lại, rồi xóa khỏi hộp nhận.
5. Mất mạng: báo rõ và có **Thử lại**; quy trình đã nhận chạy offline.

Quyền nhận: `workflow.run`. Đây là ngoại lệ có chủ ý: nhận tạo quy trình và cấu hình mới mà không cần `workflow.edit` hay `config.*.edit`, vì không đổi gì đã có. Kế toán nhận và chạy được; sửa, đổi tên, lưu trữ vẫn cần quyền sửa.

### 4.3 Công tắc (chủ dự án, 22/12/2026)

Đầu màn **Được gửi** có công tắc **Cho phép chia sẻ quy trình**, mô tả "Cho phép nhận và gửi quy trình từ người khác".

- Mặc định **tắt**; lưu trên máy chủ theo tài khoản, nên như nhau trên mọi máy.
- **Bật**: hiện "Mã nhận của bạn", nút **Sao chép** và hộp nhận. Lần bật đầu máy chủ cấp mã; tắt rồi bật lại vẫn mã cũ.
- **Tắt**: ẩn mã và hộp nhận; người khác tìm mã này thấy "Không có mã nhận này"; máy chủ từ chối cả gửi lẫn nhận. Mục đang chờ không bị xóa, hiện lại khi bật nếu còn hạn.
- Mở **Gửi cho người khác…** khi đang tắt: hộp hiện công tắc này trước, bật xong mới gửi được.

## 5. Thiết kế

### 5.1 Gói

JSON `acc-soft.workflow-copy/1`: `format`, `workflow`, `definitions[] {kind, key, version, definition}`.

- Khi tạo: ghim phiên bản của mọi bước, chỉ lấy định nghĩa bước dùng tới, bỏ `lib`, chuẩn hóa JSON. `workflow.name` là tên đang hiện, không phải tên cũ trước khi đổi. Thiếu hoặc không chạy được định nghĩa nào thì không cho gửi, nêu tên bước.
- Không đưa vào: người tạo, lý do sửa, sự kiện, nháp, lần chạy, phát hiện, tên / hash tệp nguồn, vé.
- `package` là đối tượng JSON, tối đa 128 KiB; quá thì `COPY_TOO_LARGE`.

### 5.2 Kiểm tra trước khi lưu (app, trong lõi Rust)

Gói từ máy chủ là dữ liệu không tin cậy. Từ chối cả gói, không lưu gì, khi:

| Tình huống | Mã |
|---|---|
| Định dạng lạ, bước lạ, phép thử lạ, hoặc đọc rồi ghi lại bị **mất hay đổi** một khóa đã có. Khóa mặc định được thêm vào thì chấp nhận | `COPY_FORMAT_UNSUPPORTED` — "Cần cập nhật Sổ Cái" |
| Quá cỡ, JSON hỏng | `COPY_CORRUPT` |
| Bước nêu định nghĩa không có trong gói | `COPY_INCOMPLETE`, nêu tên bước |
| Định nghĩa thừa, trùng (loại, mã, phiên bản), hoặc loại `CRITERION` | `COPY_CORRUPT` |
| Sơ đồ hoặc định nghĩa không qua bộ kiểm hiện có | mã lỗi hiện có |

Bị từ chối thì mục vẫn ở hộp nhận, để nhận lại sau khi cập nhật app.

Lưu trong **một transaction**: mỗi (loại, mã cũ, phiên bản) có một mã mới, phiên bản 1; sơ đồ trỏ sang mã mới. Hàm lưu hiện có tự mở transaction, nên tách phần ghi để dùng chung. Không ghi đè và không dùng chung cấu hình sẵn có, kể cả khi giống hệt, vì "Lưu" ghi đè tại chỗ sẽ làm đổi quy trình khác. Tên cấu hình có thể trùng trong danh sách cấu hình; chấp nhận ở bản đầu. Sự kiện `CREATED` ghi `source_key` = mã lượt gửi.

Lưu xong mới báo máy chủ xóa. Nếu bước xóa lỗi, lần sau thấy `source_key` đã có thì chỉ xóa lại, không tạo quy trình thứ hai. Kiểm `source_key` nằm trong cùng transaction với ghi, nên bấm đúp cũng chỉ ra một bản. Một lượt Nhận dùng một vé từ đầu tới cuối.

### 5.3 Worker

Migration `0003`:

- `workflow_sharing(account_id PRIMARY KEY, code UNIQUE, enabled)`
- `workflow_transfers(id, sender_id, recipient_id, name, package, created_at, expires_at)`

Mọi endpoint là `POST`, vé nằm trong thân như `/v1/refresh`:

| Endpoint | Quyền | Việc |
|---|---|---|
| `/v1/transfers/settings` `{enabled?}` | `workflow.run` hoặc `workflow.edit` | Có `enabled` thì đổi công tắc; trả `{enabled, code}`, `code` là `null` khi tắt |
| `/v1/transfers/find` `{code}` | `workflow.edit` | Trả tên hiển thị |
| `/v1/transfers/send` `{id, code, name, package}` | `workflow.edit` | Gửi; `id` do app sinh, gửi lại cùng `id` không tạo lượt thứ hai |
| `/v1/transfers/inbox` | `workflow.run` | Hộp nhận của mình, không kèm gói |
| `/v1/transfers/get` `{id}` | `workflow.run`, đúng người nhận | Lấy gói |
| `/v1/transfers/done` `{id}` | `workflow.run`, đúng người nhận | Đã nhận hoặc bỏ qua: xóa; đã xóa rồi cũng coi là xong |

- Chỉ nhận vé còn hạn. Trạng thái tài khoản và quyền đọc lại từ D1 bằng một hàm dùng chung với API quản trị, không tin danh sách quyền trong vé.
- Công tắc của người gọi đang tắt: mọi endpoint trừ `settings` trả `SHARING_OFF`. Công tắc của người nhận đang tắt: `find` và `send` trả `RECIPIENT_NOT_FOUND` như mã không tồn tại.
- Không phải người nhận: `404`, giống như mã không tồn tại.
- Người nhận bị chặn hoặc không có `workflow.run`: `RECIPIENT_UNAVAILABLE`. Gửi cho mình: `RECIPIENT_SELF`.
- Người gửi bị chặn sau khi gửi: mục đã gửi vẫn nhận được, vì đó là bản sao đã giao.
- Giới hạn: thân yêu cầu `send` 160 KiB, endpoint khác giữ 16 KiB; hộp nhận tối đa 50 mục, từ một người gửi tối đa 10. Vượt: `INBOX_FULL`. Kiểm và ghi trong cùng một câu `INSERT … SELECT … WHERE`, chỉ đếm mục còn hạn.
- Hết hạn sau 30 ngày: không hiện, không lấy được; bị xóa khi có người gửi hoặc mở hộp nhận.
- `audit`: gửi, xóa (tự hết hạn thì không ghi); ghi mã hai tài khoản và mã lượt gửi, không ghi tên quy trình hay nội dung. Vé và gói không vào log ở cả hai phía.
- App gọi mạng ngoài luồng giao diện, không giữ khóa cơ sở dữ liệu khi chờ, và giới hạn cỡ phản hồi.

Giới hạn chấp nhận: người quản trị D1 đọc được gói trong lúc chờ nhận; đã gửi thì không rút lại được.

## 6. Tiêu chí nghiệm thu

| Mã | Tiêu chí |
|---|---|
| AC-CPY-001 | A gửi; B có cơ sở dữ liệu trống nhận, chọn cùng tệp và chạy ra cùng số phát hiện, mức độ, câu báo và giá trị (mã cấu hình khác nhau), không khai báo gì |
| AC-CPY-002 | B sửa bản nhận: quy trình của A không đổi, và ngược lại |
| AC-CPY-003 | Gói không có khóa nào ngoài §5.1; quy trình đã đổi tên không lộ tên cũ |
| AC-CPY-004 | Hộp soát hiện đủ mọi chữ có trong gói |
| AC-CPY-005 | Trùng tên, kể cả tên đủ 80 ký tự: vẫn nhận được; cấu hình sẵn có không đổi SHA-256 |
| AC-CPY-006 | Mỗi tình huống ở §5.2, và lỗi giữa chừng khi ghi: số dòng trong cơ sở dữ liệu không đổi |
| AC-CPY-007 | Gói thiếu trường có giá trị mặc định vẫn nhận được; hai bước dùng hai phiên bản của cùng cấu hình vẫn chạy đúng |
| AC-CPY-008 | Hai tài khoản trùng tên hiển thị có mã nhận khác nhau; gói tới đúng mã đã dán; đổi ô mã thì nút Gửi tắt |
| AC-CPY-009 | Người khác, tài khoản bị chặn, vé hết hạn, thiếu quyền, gửi cho mình: máy chủ từ chối dù gọi thẳng API |
| AC-CPY-010 | Gửi lại cùng lượt, bấm Nhận hai lần, hoặc xóa trên máy chủ lỗi: chỉ có một quy trình mới |
| AC-CPY-011 | Hộp đầy và mục hết hạn xử lý đúng §5.3 |
| AC-CPY-012 | Mất mạng hoặc máy chủ lỗi: báo tiếng Việt, không treo giao diện, không lưu dở |
| AC-CPY-014 | Công tắc mặc định tắt; khi tắt, gửi, tìm và nhận đều bị máy chủ từ chối; bật lại vẫn mã cũ và mục đang chờ còn đó |
| AC-CPY-013 | Vé Worker mới cấp không có mã quyền mới |

## 7. Task

| Mã | Repo | Việc | Phụ thuộc |
|---|---|---|---|
| PK-20 | portal-kit | Migration `0003`, `Store`, 6 endpoint, test trên `MemStore` và D1 local | duyệt CR |
| CPY-001 | acc-soft | Tạo, kiểm và lưu gói trong `audit-core`; test AC-CPY-001…007 | duyệt CR |
| CPY-002 | acc-soft | Lệnh Tauri và gọi Worker (dùng lại `Http.post`, thời gian chờ 10 giây); thêm tệp lệnh mới vào test quét quyền của `license_gate.rs` | PK-20, CPY-001 |
| CPY-003 | acc-soft | Hộp gửi, màn Được gửi (có công tắc và mã nhận) | CPY-002 |
| CPY-004 | cả hai | Chạy đủ quy trình với Worker và D1 local, hai cơ sở dữ liệu app | CPY-003 |

Migration trên D1 thật và deploy Worker: **chỉ khi chủ dự án đồng ý riêng**. Thứ tự: migration `0003` → Worker → bản app mới. Quay lui: deploy lại Worker cũ; bảng mới không ảnh hưởng bảng cũ.
