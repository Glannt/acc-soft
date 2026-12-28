# CR-047: Vẽ lại giao diện quy trình cho người dùng kế toán

| | |
|---|---|
| Trạng thái | `PROPOSED`, 28/12/2026. Bắt đầu sau khi CR-046 được duyệt |
| Yêu cầu | Chủ dự án, 28/12/2026: UI/UX designer, BA, Dev và UI/UX reviewer (đóng vai khách hàng sử dụng) thảo luận và vẽ lại giao diện cho phù hợp |
| Pháp lý / kế toán | Không đổi công thức, quy tắc, dữ liệu |
| Người duyệt | Chủ dự án duyệt bản vẽ trước khi viết code |

## 1. Phạm vi

1. Danh mục bước và sơ đồ: tên mới, dòng "Giống trong Excel", nút Hướng dẫn.
2. Lấy cả thư mục và Gộp các tệp: danh sách tệp, ngày đầu – cuối, cột thêm, cách xử lý đơn trùng.
3. Hộp chọn tệp khi đơn trùng khác nội dung.
4. Hộp chạy: khoảng ngày, từng ngày hoặc cả kỳ.
5. Kết quả: đơn trùng, đơn đang tách riêng, hai tệp lệch hoàn toàn.

Ngoài phạm vi: màn khác của app, màu và font chung.

## 2. Cách làm

Các vai chạy lần lượt, mỗi vai đọc kết quả của vai trước.

| Thứ tự | Vai | Kết quả |
|---|---|---|
| 1 | BA | Từng việc của người dùng: mở gì, bấm gì, thấy gì; tiêu chí nghiệm thu mỗi bước |
| 2 | UI/UX designer | Bản vẽ từng màn, dùng component có sẵn; đủ trạng thái trống, đang chạy, lỗi |
| 3 | UI/UX reviewer (vai kế toán dùng Excel, không rành kỹ thuật) | Làm thử hai quy trình trên bản vẽ; ghi chỗ không hiểu, chỗ bấm nhầm, mức ưu tiên |
| 4 | Dev | Làm được hay không, ảnh hưởng, chỗ cần đổi |
| 5 | Designer sửa, reviewer xem lại | Lặp tới khi không còn lỗi P0, P1 |
| 6 | Chủ dự án | Duyệt bản vẽ |

Bất đồng giữa các vai được ghi lại: hai ý kiến và lý do chọn.

## 3. Tiêu chí nghiệm thu

| Mã | Tiêu chí |
|---|---|
| AC-1 | Reviewer dựng được cả hai quy trình trên bản vẽ mà không cần giải thích thêm |
| AC-2 | Nhìn bước Gộp biết ngay đọc bao nhiêu tệp, bỏ bao nhiêu đơn trùng, còn bao nhiêu đơn cần kiểm tra |
| AC-3 | Không có mã kỹ thuật hay từ tiếng Anh trên màn người dùng thường, trừ tên lệnh và tên hàm Excel ở dòng "Giống trong Excel" |
| AC-4 | Dùng được bằng bàn phím; trạng thái không chỉ thể hiện bằng màu |
