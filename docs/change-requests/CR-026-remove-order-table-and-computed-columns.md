# CR-026 — Bỏ “Bảng theo đơn” và “Cột tính theo đơn”; font Be Vietnam Pro

| Mục        | Nội dung |
| ---------- | -------- |
| Ngày       | 11/12/2026 |
| Trạng thái | `IN_REVIEW` — chủ dự án yêu cầu (11/12/2026), đã code, chờ chủ dự án test tay |
| Liên quan  | WF-089 (bảng theo đơn, cột tính), CR-025 |

## 1. Yêu cầu (chủ dự án)

- Đổi font sang Be Vietnam Pro.
- Đã chọn “Nhóm theo” mà không đánh dấu “Giá trị của nhóm” thì các cột khác biến mất khỏi đối soát / tiêu chí. Cần giải quyết.
- “Bỏ cái theo đơn là đúng vì không cần thiết”; bỏ các tính năng ít dùng, phức tạp với người không rành kỹ thuật.

## 2. Nguyên nhân cột “biến mất”

Bảng theo đơn chỉ có cột “Nhóm theo”, các cột “Giá trị của nhóm” và cột tính. Bảng theo dòng luôn có mọi cột. Lõi đã xử lý “Giá trị của nhóm” ngay trên bảng theo dòng:

- Đối soát “Cộng các dòng cùng mã”: cột thường cộng các dòng; cột “Giá trị của nhóm” lấy **một lần** cho mỗi mã; các dòng ghi khác nhau → `GROUP_VALUE_MISMATCH` (`reconcile_tables::side_value`). Phép so chữ: các dòng phải giống nhau (`text_side_value`).
- Bộ tiêu chí, quy tắc “Theo đơn”: cột “Giá trị của nhóm” đọc một lần cho đơn; cột theo dòng chọn “ít nhất một dòng / mọi dòng”.

Bảng theo đơn vì vậy là thừa. Bỏ nó thì không còn mất cột.

## 3. Thay đổi (giao diện; lõi không đổi, vẫn đọc cấu hình cũ)

- Đối soát: bỏ lựa chọn “Đem ra so: Mỗi đơn một dòng / Từng dòng hàng”, luôn đọc bảng theo dòng. Một bộ đối soát cũ có bên `ORDER` (ví dụ `bcth` bên HDTH) khi mở ra thành bảng theo dòng + “Cộng các dòng cùng mã”. Kết quả giống nhau vì cột “Giá trị của nhóm” chỉ lấy một lần cho mỗi mã. Bộ đã lưu vẫn chạy như cũ cho tới khi được Lưu lại.
- Bộ tiêu chí: bỏ “Bảng của tệp”; chỉ bộ cũ đã chọn bảng theo đơn mới còn thấy lựa chọn này (hiện không có bộ nào).
- Khai báo tệp: bỏ “Cột tính theo đơn” (Tổng theo đơn, Nhãn phương thức). Khai báo cũ có cột tính chỉ hiện danh sách để bỏ (hiện không có).
- Giải thích “Nhóm theo” / “Giá trị của nhóm” bằng lời thường ngay dưới bảng cột và trong lựa chọn “Cộng các dòng cùng mã”.
- Font: gói `@fontsource/be-vietnam-pro` 5.3.1 (OFL-1.1, chỉ tệp font, đóng gói kèm app nên chạy không cần mạng), cỡ chữ 400/500/600/700.

## 4. Kiểm thử

- `tsc`, vitest 190/190 (bỏ test gợi ý “bảng theo đơn thiếu cột tiền”; test mới: bên `ORDER` cũ mở thành dòng + cộng theo mã).
- e2e 54/54; bỏ `source-computed-columns.e2e.ts` vì không còn tạo cột tính.
- Dữ liệu mẫu `HOA DON NGAY 3.12.26.xlsx` theo khai báo `hdct_theo_don`: 658 dòng, 301 đơn (161 đơn nhiều dòng), 0 đơn có “Giá trị của nhóm” lệch giữa các dòng.

## 5. Còn mở

- Q-26.1: lõi vẫn giữ mã bảng theo đơn / cột tính để đọc cấu hình cũ; bỏ hẳn khỏi lõi cần một CR khác sau khi mọi cấu hình đã được lưu lại.
