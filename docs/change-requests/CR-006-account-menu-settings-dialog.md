# CR-006 — Menu tài khoản và hộp Cài đặt cho cấu hình đối soát, bộ tiêu chí

| Thuộc tính | Giá trị |
|---|---|
| Mã | CR-006 |
| Ngày | 2026-12-07 |
| Người yêu cầu | Chủ dự án, góp ý sau khi xem bản CR-005 (07/12/2026) |
| Người phê duyệt | Chủ dự án (yêu cầu trực tiếp 07/12/2026) |
| Trạng thái | `APPROVED` 07/12/2026; triển khai WF-100 |
| Sửa đổi | Bỏ tab 05 "Cấu hình đối soát" khỏi thanh tab (cùng WF-099); chỉ là giao diện |
| Không thay đổi | `spec.md`, `business-rules.md`, `plan.md`, ADR, golden fixtures; định dạng và phiên bản của cấu hình đối soát / bộ tiêu chí; cách bước quy trình ghim phiên bản |

## 1. Góp ý (tóm tắt)

1. Header có nút tài khoản; bấm mở menu, trong menu có **Cài đặt** (biểu tượng bánh răng).
2. Cài đặt mở modal: sidebar trái gồm **Cấu hình đối soát** và **Bộ tiêu chí kiểm tra**; bên phải là nội dung mục đang chọn.
3. Trong modal đó dùng được **nhiều bộ khác nhau**: chọn một bộ đã lưu để xem / sửa, hoặc tạo bộ mới ngay trong modal.

## 2. Cách làm

- Ứng dụng chưa có đăng nhập; nút tài khoản ghi "Người dùng cục bộ" (không bịa tên người dùng).
- Mục bên phải dùng lại đúng trình sửa của bước Đối soát / Kiểm tra (không có công thức thứ hai). Vì cấu hình không lưu cột của tệp nào, người dùng chọn **khai báo cột** của tệp (hoặc cấu hình đối soát + hai tệp cho bộ tiêu chí đọc bảng đối soát) để có danh sách cột.
- Lưu = phiên bản mới như cũ; bước quy trình chọn bộ theo tên trong modal của bước.

## 3. Task

| Task | Nội dung | Tiêu chí xong |
|---|---|---|
| WF-100 | Menu tài khoản + modal Cài đặt (sidebar Cấu hình đối soát / Bộ tiêu chí kiểm tra, chọn bộ đã lưu hoặc tạo mới) | Kiểm tra trên bản xem trước trình duyệt; tsc + vitest qua |
