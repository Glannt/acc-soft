# CR-047: Vẽ lại giao diện quy trình cho người dùng kế toán

| | |
|---|---|
| Trạng thái | `APPROVED`, chủ dự án duyệt 28/12/2026, gồm bản vẽ và năm đề xuất ở §5. Chưa có code giao diện |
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

## 4. Kết quả, 28/12/2026

| Tài liệu | Nội dung |
|---|---|
| `docs/design/cr-047/01-luong-man-hinh.md` | Luồng hai quy trình, 14 tiêu chí UX, câu chữ |
| `docs/design/cr-047/02-ban-ve.html` | Bản vẽ bấm thử được, dữ liệu giả |
| `docs/design/cr-047/03-thao-luan.md` | Ý kiến từng vai, bất đồng và lý do |

| Vòng | Phát hiện | Kết quả |
|---|---|---|
| 1 | 2 P0, 8 P1, 7 P2, 1 P3 | 17 đã sửa, reviewer xem lại đạt; R-18 (P3) sửa một phần |
| 2 | 1 P1, 1 P3; thêm trường hợp tệp hỏng | Đã sửa, kiểm bằng kịch bản tự động; reviewer chưa bấm lại vòng này |

Chưa kiểm: trình đọc màn hình, dựng quy trình 2 từ sơ đồ trống. Reviewer là agent đóng vai; chưa có kế toán thật dùng thử.

## 5. Quyết định của chủ dự án, 28/12/2026

Duyệt cả năm đề xuất. CR-046 và spec (1.2.1) đã sửa theo.

| ID | Câu hỏi | Đã duyệt |
|---|---|---|
| Q-47.1 | Đơn trùng khác nội dung mà chưa biết bản nào đúng? | Thêm "Chưa biết, tách đơn này ra kiểm tra sau" cho từng đơn |
| Q-47.2 | Dùng ở bước sau một cột có trong tệp nhưng chưa khai báo? | App thêm cột đó vào mẫu cột, không bắt buộc. Mẫu cột dùng chung giữa các quy trình |
| Q-47.3 | Tên cột gom các giá trị lạ khi Tách thành cột? | "Ngoài danh sách", vì "Khác" đã là một phương thức thanh toán |
| Q-47.4 | Tệp không đọc (hỏng, bỏ chọn, loại theo tên)? | Luôn nêu tên ở kết quả và Lịch sử. Ngày nằm trong tệp đó, hoặc mọi ngày nếu tệp hỏng, là "Chưa đầy đủ"; mã một phía ra chưa đủ dữ liệu |
| Q-47.5 | Đơn đang tách ở Kiểm tra điều kiện, Xuất Excel (CR-046 §4 chưa nói)? | Kiểm tra ra một dòng chưa đủ dữ liệu cho mỗi đơn; Xuất Excel ghi số đơn đang tách |

## 6. Thứ tự làm (Dev đề xuất)

Mỗi lát có giao diện của nó, kiểm và phát hành riêng được, không cần migration. CMB-008 chia vào các lát.

1. CMB-006 tên bước, mô tả, nút Hướng dẫn (CMB-007 lên trước khi phát hành)
2. CMB-010 Đếm, Nhỏ nhất, Lớn nhất, gom theo ngày, tháng, 5 cột nhóm
3. CMB-011 Tách thành cột
4. Nền: chạy nền, không chép bảng qua mỗi đường nối, "Chưa đầy đủ" kèm lý do, tệp không đọc
5. CMB-002 đọc thư mục trước khi chạy, "Ngày bán"
6. CMB-003 Lấy cả thư mục, Gộp các tệp, cách Dừng
7. Lọc khoảng ngày (phần đầu CMB-005): **xong quy trình 2**
8. CMB-004 đơn đang tách, cách Tách, `NO_COMMON_KEYS`
9. Chạy từng ngày (phần sau CMB-005): **xong quy trình 1**
