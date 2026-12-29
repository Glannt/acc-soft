# CR-048: Khóa hộp chạy khi đang chạy, giữ hộp chạy khi xem kết quả

| | |
|---|---|
| Ngày | 28/12/2026 |
| Trạng thái | `APPROVED` về yêu cầu: chủ dự án giao BA, designer và dev bàn và đưa ra phương án chuẩn. Chi tiết ở đây do các vai chốt |
| Sửa đổi | CR-047 §2.5 của `01-luong-man-hinh.md`: M-21 chỉ hỏi khi chạy nhiều ngày |
| Thảo luận | `docs/design/cr-048/thao-luan.md` |
| Kế toán, dữ liệu | Không đổi công thức, dữ liệu đã lưu hay lõi Rust |

## 1. Vấn đề

1. Đóng hộp khi đang chạy rồi mở lại thì chọn được thư mục khác trong lúc lần cũ còn chạy.
2. **Xem và xác minh kết quả** đóng luôn hộp chạy: quay lại sơ đồ thì mất thư mục đã chọn, kết quả các ngày khác, và các ngày chưa chạy bị dừng.

## 2. Phương án

- **BR-48.1 Đang chạy thì khóa:** chọn thư mục, tệp, ngày bán, khoảng ngày, tên tệp, ô chọn tệp, ô chọn ngày, thư mục lưu, **Lưu khi chạy**, nút chạy, và mọi cách đóng hộp (X, **Đóng**, Esc). Chân hộp ghi lý do và tiến độ.
- **BR-48.2** Vẫn dùng được: **Xem** từng ngày, chọn bước xem kết quả, **Xem và xác minh kết quả**, **Dừng sau ngày này**.
- **BR-48.3 Mở khóa** khi ngày cuối xong, hoặc khi ngày đang chạy xong nếu đã bấm dừng. Ngày lỗi không dừng đợt.
- **BR-48.4** Đang đọc thư mục: chỉ nút chạy bị khóa; đổi thư mục được, lần đọc mới thay lần cũ. Đang mở hộp chọn của Windows: nút chạy và các nút chọn bị khóa tới khi chọn xong.
- **BR-48.5 Xem và xác minh kết quả** ẩn hộp chứ không đóng. Các ngày còn lại vẫn chạy. Nút về ghi **← Kết quả chạy**; nút này và Esc đưa về đúng hộp, đúng ngày đang mở; bước đang chọn ở "Xem kết quả của" trở về Kết quả cuối. Mở lần chạy từ Lịch sử thì vẫn là **← Sơ đồ**.
- **BR-48.6** Ở trang lần chạy, khi đợt còn chạy: hiện tiến độ, **Chạy lại** bị tắt. Đang chạy lại thì chưa quay về được.
- **BR-48.7** Đổi thư mục, tệp, khoảng ngày hoặc ngày bán sau khi chạy: bỏ kết quả cũ, không hỏi. Lần đã lưu vẫn ở Lịch sử.
- **BR-48.8** Đóng hộp là kết thúc phiên; mở lại thì hộp trống. Chạy nhiều ngày mà còn ngày xong chưa lưu thì hỏi "Kết quả của N ngày chưa lưu sẽ mất."
- **Chạy thử** khóa như chạy thật, xong thì đóng không hỏi.

## 3. Tiêu chí nghiệm thu

| Mã | Tiêu chí |
|---|---|
| AC-1 | Đang chạy: các ô ở BR-48.1 bị tắt; Esc, X, **Đóng** không đóng hộp |
| AC-2 | Chạy nhiều ngày, mở xác minh một ngày khi ngày khác còn chạy, quay về: hộp còn nguyên, đúng ngày đang mở, các ngày còn lại chạy xong |
| AC-3 | Ở trang lần chạy khi còn chạy: thấy tiến độ, **Chạy lại** bị tắt; xong thì bật lại |
| AC-4 | **Dừng sau ngày này**: ngày đang chạy có kết quả, ngày sau ghi "—", hộp mở khóa |
| AC-5 | Xong thì đổi được thư mục; kết quả cũ mất |
| AC-6 | Nhiều ngày chưa lưu: đóng thì hỏi, **Ở lại** giữ nguyên kết quả |
| AC-7 | Đóng rồi mở lại: hộp trống |
| AC-8 | Mở lần chạy từ Lịch sử: nút vẫn là **← Sơ đồ**, không hiện hộp chạy |
| AC-9 | Đổi ngày bán sau khi chạy: kết quả cũ mất |

## 4. Không làm

Dừng giữa một lần chạy đơn; chạy nền khi đóng hộp; thông báo khi cả đợt xong; bỏ qua ngày đã xong khi chạy lại đợt.

## 5. Không báo sạch khi có mã không so được

Tìm ra khi thử trên app thật, 28/12/2026: 3.000/3.000 mã "Không đủ dữ liệu" mà app vẫn ghi "✓ Không phát hiện sai sót". Chủ dự án duyệt sửa cùng ngày: bỏ dấu xanh khi có mã chưa đủ dữ liệu, nêu số mã.

- Bước Đối soát đếm mã **không so được**: có ở cả hai phía mà thiếu giá trị, mã lặp, hoặc chỉ thấy ở một phía khi phía kia còn tệp chưa đọc.
- **Không** đếm mã đã biết chỉ có ở một phía. Lần chạy có phiếu trả luôn có loại này (301 mã ở mỗi lần chạy thử đã lưu), đếm vào thì không lần chạy nào còn dấu xanh. Báo hay không vẫn theo cấu hình Đối soát và Kiểm tra.
- Số này hiện ở hộp chạy, bảng các ngày, trang lần chạy và dòng "Chưa đầy đủ" của tệp Excel, và lưu cùng lần chạy. Trạng thái lần chạy không đổi. Lần chạy cũ không có số này.
- AC-10: mọi mã thiếu giá trị thì không có dấu xanh, có số mã. AC-11: chỉ có mã ở một phía thì vẫn có dấu xanh.
