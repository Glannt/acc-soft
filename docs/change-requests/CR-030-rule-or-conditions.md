# CR-030 — Điều kiện “Nếu” nối bằng VÀ hoặc HOẶC

| Mục        | Nội dung                                                                                               |
| ---------- | ------------------------------------------------------------------------------------------------------ |
| Trạng thái | `IN_REVIEW` — chủ dự án yêu cầu 11/12/2026; đã code, chờ duyệt                                         |
| Liên quan  | CR-014 §3 (quy tắc Nếu – thì), CR-024 (Ngược lại thì), `crates/audit-core/src/criteria/conditional.rs` |

## 1. Lý do

Chủ dự án (11/12/2026): một quy tắc cần nhiều điều kiện cho cùng một “Thì”, nối bằng VÀ hoặc HOẶC. Trước đây các điều kiện chỉ nối bằng VÀ.

## 2. Thay đổi

- Mỗi điều kiện từ thứ hai trở đi có ô chọn “VÀ / HOẶC” với điều kiện trước nó.
- VÀ được xét trước HOẶC: `A VÀ B HOẶC C` nghĩa là `(A và B) hoặc C`. Hộp sửa quy tắc ghi câu này khi một quy tắc dùng cả hai.
- Lưu: điều kiện có thêm `"or": true` khi nối bằng HOẶC; không có trường này là VÀ. Bộ tiêu chí lưu trước CR-030 đọc và chạy như cũ, JSON không đổi.
- Tính: các đoạn VÀ liền nhau thành một nhóm `AND`, các nhóm nối bằng `OR` (logic ba giá trị như mọi bộ khác: một nhánh đúng là đúng; không nhánh nào đúng mà có nhánh chưa xác định thì chưa xác định).
- Giới hạn số điều kiện của một quy tắc giữ 50 (AGENTS.md §5 yêu cầu có giới hạn kích thước biểu thức).

## 3. Tác động

- Không đổi nghĩa kế toán của tiêu chí; chỉ thêm cách kết hợp điều kiện do người dùng cấu hình.
- Tương thích ngược: có. Không cần migration.

## 4. Test

- `criteria_rules_test::conditions_join_by_or_with_and_first`: (A và B) hoặc C; bộ cũ không có `or` vẫn là VÀ và lưu lại không sinh `or`.
- `criteriaCards.test.ts` “CR-030”: câu tóm tắt quy tắc và lưu / đọc lại `or`.

## 5. Duyệt

| Vai trò   | Người | Ngày |
| --------- | ----- | ---- |
| Chủ dự án |       |      |
