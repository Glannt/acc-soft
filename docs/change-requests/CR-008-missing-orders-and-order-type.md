# CR-008 — Báo đơn chỉ có ở một tệp; phân loại đơn nhanh / đơn chậm theo người bán + thực thu / ghi nợ

| Thuộc tính | Giá trị |
|---|---|
| Mã | CR-008 |
| Ngày | 2026-12-07 |
| Người yêu cầu | Chủ dự án (góp ý review 07/12/2026) |
| Trạng thái | Phần A `APPROVED` 07/12/2026 (yêu cầu trực tiếp: "báo các đơn không có, cấu hình trong đối soát bằng checkbox") → WF-104. Phần B `APPROVED` 07/12/2026 theo §4.4 (bảng mẫu mã nhân viên, không cần migration) → WF-105 |
| Hiện trạng 08/12/2026 | Phần A đúng hướng. Phần B (bảng mẫu mã nhân viên, WF-105): giao diện bị thay bởi CR-010 rồi CR-014; bộ đã lưu vẫn chạy, mở ra chỉ xem. Muốn sửa thì viết lại theo "Nếu – thì" (CR-014 Q-2). |
| Không thay đổi | `spec.md`, `business-rules.md`, `plan.md`, ADR, golden fixtures. Phần B là cấu hình của người dùng, không phải quy tắc kế toán |

## 1. Góp ý (tóm tắt)

1. Đơn có trong **báo cáo cuối ngày** nhưng **không thấy trong hóa đơn chi tiết** (và ngược lại) phải được báo khi chạy. Cho cấu hình trong Đối soát bằng checkbox.
2. **Người bán** cùng **Thực thu** và **Ghi nợ** dùng để xác định **đơn nhanh / đơn chậm**. Cần đề xuất cách làm dynamic theo kiến trúc hiện tại và cách thiết kế CSDL.

## 2. Hiện trạng

- Bước Đối soát đã biết mỗi mã có ở đâu: cột "Có ở" (`presence` = `BOTH` / `LEFT_ONLY` / `RIGHT_ONLY`) trong bảng đối soát. Nhưng bước Đối soát **không tạo kết quả (finding)**; chỉ bước Kiểm tra tạo. Muốn báo đơn thiếu, người dùng phải tự thêm bước Kiểm tra với tiêu chí "Có ở = RIGHT_ONLY" — khó biết, nên coi như không được báo.
- "Loại đơn" (nhanh / chậm / một phần) đang ghi ở CR-004 §7 "Còn mở". Trên mẫu 3.12: Ghi nợ = 0: 241 chứng từ; Thực thu = 0: 61; cả hai khác 0: 1 (CR-004 §2). Chưa có quy tắc người bán nào được cung cấp.

## 3. Phần A — Báo đơn chỉ có ở một tệp (WF-104)

**Cấu hình** (trong bộ đối soát, modal Đối soát, mục mới "Đơn chỉ có ở một tệp"):

| Checkbox | Ý nghĩa | Mức độ |
|---|---|---|
| ☐ Báo đơn có ở {tệp trái} nhưng không có ở {tệp phải} | mỗi mã `LEFT_ONLY` → một kết quả | người dùng chọn: Lỗi / Cảnh báo / Thông tin (mặc định Cảnh báo, sửa được) |
| ☐ Báo đơn có ở {tệp phải} nhưng không có ở {tệp trái} | mỗi mã `RIGHT_ONLY` → một kết quả | như trên |

- Trường tùy chọn `missing` trong định nghĩa bộ đối soát; bộ cũ không có trường → không báo gì, kết quả và SHA-256 như cũ.
- Câu thông báo trung tính (`AGENTS.md` §8), ví dụ: "Đơn HD300382 có ở Báo cáo cuối ngày nhưng không thấy ở Hóa đơn chi tiết — cần xác minh với chứng từ nguồn". Không kết luận là "mất đơn" (`AGENTS.md` §7: dòng thiếu không tự là bằng chứng thiếu hóa đơn).
- Kết quả kèm nguồn: tệp, sheet, các dòng của mã ở tệp có mã.
- Dòng không có mã (ô khóa trống / không hợp lệ) **không** tính là đơn thiếu; vẫn liệt kê riêng như hiện tại.
- Bước Đối soát có thêm cổng ra "Kết quả" (tùy chọn). Bật checkbox mà cổng chưa nối tới "Lưu lần đối soát" → trình sửa báo vấn đề, không lưu thầm.

## 4. Phần B — Đơn nhanh / đơn chậm (đề xuất, chưa làm)

### 4.1. Cách làm dynamic theo kiến trúc hiện tại

Không viết cứng "người bán X là đơn chậm". Người dùng khai báo hai thứ, đều là **định nghĩa có phiên bản** như lược đồ tệp / bộ đối soát / bộ tiêu chí hiện có:

1. **Danh mục giá trị** (kind mới `VALUE_LIST`) — ví dụ "Người bán đơn tỉnh" = [danh sách tên người bán]. Sửa danh mục = phiên bản mới; lần chạy cũ giữ phiên bản đã dùng.
2. **Cột phân loại** — loại cột tính thứ 3 trong "Cột tính theo đơn" (WF-089), `CLASSIFY`: danh sách luật có thứ tự, **luật đầu tiên đúng thì gán nhãn**, không luật nào đúng → "Chưa phân loại"; có ô không hợp lệ làm luật không xác định được → "Không đủ dữ liệu". Mỗi luật là biểu thức VÀ / HOẶC / KHÔNG dùng lại bộ máy tiêu chí (ba giá trị) — có thêm phép thử "thuộc danh mục".

Ví dụ cấu hình (chỉ minh họa, **chủ dự án quyết định luật thật**):

| Thứ tự | Nhãn | Điều kiện (ví dụ) |
|---|---|---|
| 1 | Đơn chậm | Người bán **thuộc** "Người bán đơn tỉnh" VÀ Ghi nợ > 0 |
| 2 | Đơn một phần | Thực thu > 0 VÀ Ghi nợ > 0 |
| 3 | Đơn nhanh | Ghi nợ = 0 |
| — | Chưa phân loại | (không luật nào đúng) |

Sau đó cột "Loại đơn" dùng như mọi cột: chọn làm điều kiện trong bộ tiêu chí (ví dụ "Đơn nhanh mà Thực thu ≠ Tổng tiền đơn"), lọc trong bảng kết quả, hoặc so chữ với cột khác (WF-092).

### 4.2. Thiết kế CSDL (để hiểu)

Không cần bảng nghiệp vụ mới; mọi cấu hình nằm trong bảng có sẵn:

```
config_definition  (đã có, migration 0009, chỉ thêm — không sửa / xóa)
  kind            'SOURCE_SCHEMA' | 'RECONCILE_SET' | 'CRITERIA_SET' | 'VALUE_LIST' ← thêm (migration mới, chỉ mở CHECK)
  def_key         ví dụ 'nguoi-ban-don-tinh'
  version         1, 2, 3 … (mỗi lần sửa danh mục là một dòng mới)
  definition_json { "name": "Người bán đơn tỉnh", "values": ["…", "…"], "match": {"trim": true, "ignore_case": true} }
  sha256, author, change_reason, created_at

  kind 'SOURCE_SCHEMA' → definition_json.computed_columns[] thêm loại:
  { "key": "loai_don", "name": "Loại đơn", "kind": "CLASSIFY",
    "rules": [ { "label": "Đơn chậm",
                 "when": { "all": [ { "column": "nguoi_ban", "test": "IN_LIST", "list": "nguoi-ban-don-tinh" },
                                    { "column": "ghi_no", "test": "GT", "value": "0" } ] } },
               … ],
    "otherwise": "Chưa phân loại" }
```

Kết quả mỗi lần chạy nằm trong bảng có sẵn, chỉ thêm, truy vết được:

```
workflow_run / audit_run            lần chạy; ghi phiên bản quy trình + từng định nghĩa đã dùng
  (phiên bản danh mục ghi vào inputs_json của lần chạy, như bản ghim của bước)
record_outcome  (migration 0010)    mỗi đơn × mỗi bước: kết quả, mức độ, finding_id
criterion_result (migration 0010)   mỗi đơn × mỗi luật: TRUE / FALSE / UNKNOWN → biết vì sao đơn được gán nhãn
audit_finding                       kết quả cần kiểm tra, kèm nguồn (tệp, sheet, dòng)
```

Quan hệ: `VALUE_LIST` (phiên bản) ← được tham chiếu bởi `SOURCE_SCHEMA.computed_columns[CLASSIFY]` (phiên bản) ← được ghim trong bước Tệp Excel của `workflow_version` ← `workflow_run` ghi lại đúng các phiên bản đã dùng → chạy lại cho cùng kết quả.

Riêng tư: tên người bán là dữ liệu cá nhân của nhân viên → chỉ lưu trong định nghĩa danh mục, không ghi log, che khi chụp màn hình báo lỗi (`AGENTS.md` §6.3).

### 4.3. Cần chủ dự án quyết định trước khi làm

1. Quy tắc thật: người bán nào / điều kiện thực thu, ghi nợ nào là đơn nhanh, đơn chậm, đơn một phần (ví dụ ở 4.1 chỉ là minh họa).
2. Cột Người bán lấy từ tệp nào (báo cáo cuối ngày có cột người bán / nhân viên; hóa đơn chi tiết cũng có — đọc từ mẫu khi làm, không đoán).
3. Duyệt thiết kế 4.1–4.2 (danh mục giá trị + cột phân loại) hay muốn cách khác.

### 4.4. Quyết định của chủ dự án (07/12/2026) — thay ví dụ ở 4.1

Kiểm tra trên tệp **báo cáo cuối ngày**, theo **mẫu mã người bán** do người dùng nhập:

| Mẫu (bắt đầu bằng, không phân biệt hoa thường) | Cột phải khác 0 | Cột phải bằng 0 |
|---|---|---|
| `DT-` | Ghi nợ | Thực thu |
| `DN-` | Thực thu | Ghi nợ |

- Người dùng tự nhập mẫu và chọn cột (không viết cứng DT / DN).
- Đơn có người bán không khớp mẫu nào → kết quả riêng "Chưa xác định loại" (mức Thông tin).
- Có xét trả hàng hay không do bộ lọc "Chỉ giữ dòng" của tệp quyết định (WF-088).
- Nhóm thanh toán (Khác / TM / CK / Ví) đọc từ mục của báo cáo cuối ngày — đã có (WF-087, cột `payment_group`).

Đã đếm trên mẫu 3.12 (chỉ đếm, không in tên): dòng HD có Thực thu / Ghi nợ luôn là số (0 hoặc dương), không ô trống. Cột Người bán (`staff_name`) **không có giá trị nào bắt đầu bằng DT- hay DN-**. Chủ dự án (07/12/2026): mã nằm ở cột **Nhân viên** của báo cáo cuối ngày, dữ liệu hiện chưa đồng bộ mã; người dùng tự chọn cột và tự nhập mẫu trong modal Kiểm tra. Vì vậy test dùng fixture tổng hợp; trên mẫu 3.12 mọi đơn sẽ là "Chưa xác định loại" cho tới khi dữ liệu có mã.

Chủ dự án duyệt cách xử lý mặc định của WF-105 (07/12/2026, "Accept all 5"):

1. Hai mẫu chồng nhau (mẫu này là phần đầu của mẫu kia, ví dụ `DT` và `DT-1`) → không cho lưu.
2. Ô trống ở cột "phải khác 0" → không đạt; ô trống ở cột "phải bằng 0" → "Dữ liệu chưa đủ để kết luận".
3. Ô không hợp lệ → chưa đủ dữ liệu, trừ khi cột còn lại đã không đạt.
4. Chưa đủ dữ liệu → mặc định mức Thông tin, câu "Dữ liệu chưa đủ để kết luận — cần xác minh với chứng từ nguồn".
5. Mức độ của từng dòng mẫu không có mặc định (người dùng chọn); "Chưa xác định loại" mặc định mức Thông tin.

## 5. Task

| Task | Nội dung | Tiêu chí xong |
|---|---|---|
| WF-104 | Phần A: checkbox báo đơn chỉ có ở một tệp + mức độ; cổng ra Kết quả của bước Đối soát | Test lõi: LEFT_ONLY / RIGHT_ONLY → đúng số kết quả, kèm dòng nguồn; dòng không mã không bị báo; bộ cũ không đổi. Playwright: bật checkbox trong modal Đối soát. Kiểm thử tay với mẫu 3.12 (HDCT 301 đơn; ghi lại số mã chỉ có ở BC và chỉ có ở HDCT) |
| WF-105 | Phần B theo §4.4: bộ tiêu chí kiểu bảng mẫu mã (`PREFIX_TABLE`) trong modal Kiểm tra; không migration (JSON trong `config_definition`) | Test lõi: DT- / DN- đạt / không đạt / chưa đủ dữ liệu, không khớp mẫu → "Chưa xác định loại", không phân biệt hoa thường, ô không hợp lệ; bộ cũ không đổi. Playwright: thêm / sửa / bỏ dòng mẫu. Kiểm thử tay |
