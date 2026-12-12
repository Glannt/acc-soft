# CR-027 — Bước “Gom nhóm” trên sơ đồ (kiểu GROUP BY)

| Mục        | Nội dung |
| ---------- | -------- |
| Ngày       | 11/12/2026 |
| Trạng thái | `IN_REVIEW` — chủ dự án chọn cách B, rồi duyệt làm (11/12/2026): “sửa lại toàn bộ logic, không ẩn gì cả, chỉ cần migrate database qua data mới”. Đã code; chờ chủ dự án xem lại |
| Liên quan  | CR-023 (Lọc bảng), CR-025, CR-026, WF-089 (bảng theo đơn, đã bỏ ở giao diện) |

## 1. Yêu cầu (chủ dự án, 11/12/2026)

- “Giá trị của nhóm” không thuộc về tệp Excel: bỏ khỏi tệp.
- Bỏ hẳn cách nhóm cũ (không ẩn), chuyển dữ liệu đã lưu sang cách mới (§2.5).
- Gom nhóm giống GROUP BY: chọn nhóm theo cột nào và lấy những cột nào.
- Làm thành **một bước trên sơ đồ** sau Lọc bảng (cách B). Kiểm tra không phải chọn “theo dòng / theo đơn”: cứ quét bảng đã gom, tiêu chí viết thẳng, ví dụ “Tổng tiền hàng = Thành tiền (cộng các dòng của đơn) + …”.
- Với mỗi cột lấy vào, **người dùng chọn “lấy 1 lần” hay “cộng dồn”**.

## 2. Thiết kế

### 2.1 Bước `table.group` “Gom nhóm”

Một cổng vào và một cổng ra, đều là bảng (như Lọc bảng). Sơ đồ ví dụ:

```
Tệp Excel → Lọc bảng → Gom nhóm → Kiểm tra
                              ↘ Đối soát
```

Tham số (danh sách chữ, không cần loại tham số mới):

| Tham số    | Nghĩa | Giới hạn |
| ---------- | ----- | -------- |
| `group_by` | Nhóm theo cột nào (ví dụ Mã hóa đơn). Các dòng cùng giá trị là một nhóm. | 1–3 cột |
| `once`     | Cột **lấy 1 lần**: số / chữ của cả nhóm, lặp lại trên mọi dòng (Tổng tiền hàng, Khách đã trả, Người bán…). | ≤ 200 |
| `sum`      | Cột **cộng dồn**: cộng các dòng của nhóm (Thành tiền, Số lượng, Giảm giá dòng…). Chỉ cột Tiền / Số lượng. | ≤ 200 |
| `join`     | Cột **gộp chữ**: các chữ khác nhau của nhóm, nối bằng “, ” (Tên hàng). Chỉ cột Chữ / Mã; cột ra là Chữ. Thay cho “ít nhất một dòng có SALE”: tiêu chí “Tên hàng chứa SALE” trên cột đã gộp. | ≤ 200 |

Bảng ra: **mỗi nhóm một dòng**, chỉ có các cột `group_by`, `once`, `sum`, `join` (theo thứ tự cột vào). Mỗi dòng giữ danh sách dòng Excel gốc của nhóm (`group_rows`), nên kết quả và phát hiện vẫn chỉ ngược về dòng nguồn.

Quy tắc tính (dùng lại phần lõi đã có của bảng theo đơn):

- **Lấy 1 lần**: giá trị đầu tiên không trống. Các dòng ghi khác nhau → ô `GROUP_VALUE_MISMATCH` (“chưa đủ dữ liệu”), không đoán.
- **Cộng dồn**: tiền cộng nguyên đồng, số lượng là số thập phân chính xác (không dùng số thực). Ô trống hoặc không hợp lệ → ô của nhóm là “chưa đủ dữ liệu”, không coi là 0.
- Dòng trống ở cột nhóm: không vào nhóm nào và được liệt kê (`GROUP_KEY_MISSING`), không bỏ im lặng.
- Một cột không thể vừa “lấy 1 lần” vừa “cộng dồn”. Cột nhóm không nằm trong `once` / `sum`.

Giao diện bước: một bảng các cột của bảng vào, mỗi cột một ô chọn **Bỏ / Nhóm theo / Lấy 1 lần / Cộng dồn / Gộp chữ** (chỉ hiện cách hợp với kiểu cột). Có câu giải thích kèm ví dụ HD300381. Chi tiết bước của lần chạy thử hiện **bảng đã gom** (mỗi nhóm một dòng, cột “Dòng nguồn”, các dòng không vào nhóm), không chỉ số bản ghi vào / ra.

### 2.2 Tệp Excel

- Bỏ hẳn `group_key`, `group_value`, cột tính (`computed_columns`) và nhóm cột (`column_groups`) khỏi khai báo tệp, ở lõi và giao diện. Lúc đọc tệp không còn báo `GROUP_KEY_MISSING` / `GROUP_VALUE_MISMATCH`; việc đó thuộc bước Gom nhóm.

### 2.3 Kiểm tra

- Bộ tiêu chí luôn xét **từng dòng của bảng vào**. Bỏ `grain`, `table`, `Criterion.group` / `quantifier`, `scope` của quy tắc Nếu – thì, `quantifier` của bảng quyết định. Muốn xét theo đơn thì đặt bước Gom nhóm trước.
- Ô chọn cột của tiêu chí lấy cột của bảng sau các bước Lọc bảng / Gom nhóm. Xem thử áp bước Gom nhóm lên tệp mẫu.

### 2.4 Đối soát

- Bỏ `left_table` / `right_table` (bảng theo đơn). “Cộng các dòng cùng mã” cộng mọi cột như nhau; cột “lấy 1 lần” phải gom trước bằng bước Gom nhóm.

### 2.5 Chuyển dữ liệu đã lưu (`grouping_migration.rs`)

Chạy mỗi lần mở cơ sở dữ liệu, sau các migration SQL, trong một giao dịch; chạy lại không đổi gì. Định nghĩa được ghi lại nội dung mới và SHA-256 mới (trigger cho phép đổi nội dung định nghĩa, không đổi phiên bản).

- Khai báo tệp: bỏ các trường cũ. Bộ đối soát: bỏ `left_table` / `right_table`. Bộ tiêu chí: bỏ `grain`, `table`, `scope`, `quantifier`.
- Sơ đồ (phiên bản và bản nháp): mỗi chỗ một tệp đi vào Đối soát / Kiểm tra mà trước đây được đọc theo đơn thì chèn một bước Gom nhóm (`gom_<tệp>`) giữa hai bước, nhóm theo `group_key` cũ, chỉ lấy các cột bước sau đọc: cột giá trị của nhóm → lấy 1 lần; tiền / số lượng → cộng dồn; chữ → gộp chữ (bên Kiểm tra) hoặc lấy 1 lần (bên Đối soát).
- Bộ tiêu chí xét theo đơn: mục tiêu `OPTIONAL` và tiêu chí không dùng bị bỏ; “ít nhất một dòng” chỉ chuyển được với “chứa từ khóa / chứa” (đọc cột đã gộp chữ).
- **Không chuyển, báo lỗi và không đổi gì**: “mọi dòng” (`ALL_LINES`), tiêu chí theo nhóm cột, lượng từ của bảng quyết định, một bộ trộn quy tắc từng dòng và theo đơn, nhóm theo quá 3 cột. Dữ liệu thật hiện có không gặp trường hợp nào.
- Chạy thử trên bản sao cơ sở dữ liệu thật (11/12/2026): 29 định nghĩa và 7 sơ đồ được chuyển; mọi định nghĩa đọc và kiểm hợp lệ theo kiểu mới; quy trình “Đối soát theo đơn (HDCT ↔ BC)” có thêm `gom_hdct`, `gom_hdct_2` (và `gom_excel` ở bản nháp). Bước mới đặt ở giữa hai bước nên có thể đè lên bước khác trên sơ đồ; kéo ra chỗ khác nếu cần.

## 3. Phạm vi code

- `crates/workflow-engine/src/catalog.rs`, `docs/workflow/workflow.schema.json`: thêm `table.group`.
- `crates/import-engine`: bỏ các trường nhóm của khai báo tệp và kiểm tra nhóm lúc đọc.
- `crates/audit-core`: `user_steps::group_table`, bước trong `workflow.rs`, bảng đã gom trong chạy thử (`workflow_store.rs`, có kèm vấn đề khi gom); bỏ `order_table.rs`, `grain` / quantifier / scope; `grouping_migration.rs`.
- `apps/desktop/src-tauri`: xem thử nhận bước Gom nhóm (`PreviewSource.group`, `reconcile_table_columns(leftGroup)`); chạy chuyển dữ liệu khi mở cơ sở dữ liệu.
- `apps/desktop/src`: khung sửa bước Gom nhóm, đường đi xuyên Lọc bảng / Gom nhóm, bỏ giao diện nhóm cũ, bảng đã gom và bố cục lưới ở chi tiết bước, mẫu `hdct-bc-theo-don.json` theo kiểu mới.

## 4. Không làm trong CR này

- Đếm dòng thỏa điều kiện, “mọi dòng”, lớn nhất / nhỏ nhất, trung bình.
- Xem thử chạy cả chuỗi bước: xem thử chỉ áp một bước Gom nhóm (bỏ qua Lọc bảng); hai bước Gom nhóm nối nhau thì xem thử không gom.

## 5. Câu hỏi mở

- Q-27.1: có cần “đếm dòng thỏa điều kiện” ngay để thay hẳn cách xét theo đơn cũ không.
