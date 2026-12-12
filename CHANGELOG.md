# Nhật ký thay đổi

Ghi theo phiên bản ứng dụng (plan.md §16.2). Phiên bản cấu hình, schema và quy tắc được đánh số riêng.

## 0.2.0 — bản thử (candidate), 12/12/2026

Chưa phải bản production (AGENTS.md §13): CR-028, CR-029, CR-030 còn chờ duyệt, chưa có golden test được kế toán duyệt và chưa có nghiệm thu của kế toán. Chỉ dùng với dữ liệu thử hoặc dữ liệu đã được phép dùng.

### Quy trình đối soát

- Trang quy trình: danh sách quy trình, các tab Tổng quan, Sơ đồ, Lịch sử, Phiên bản; khôi phục phiên bản cũ (CR-015).
- Trình sửa sơ đồ: kéo bước từ danh sách vào sơ đồ, phóng to bằng Ctrl + lăn chuột, đường nối thả vào cả khung bước, chạy thử bản nháp mà không lưu kết quả (CR-019).
- Kết quả chạy hiện ngay trên sơ đồ, khung kết quả kéo được độ cao và mở toàn màn hình (CR-022).
- Bước “Gom nhóm” thay cho gom nhóm trong khai báo tệp; dữ liệu cũ tự chuyển sang khi mở lần đầu (CR-023…CR-027).
- Không nối được hai bước khi kiểu dữ liệu không khớp; đường nối sai trong bản nháp cũ được tự chuyển sang cổng phù hợp khi mở.

### Đối soát hai tệp

- Hộp cấu hình đối soát dùng lời thường; phép so có thể tự báo chỗ lệch (CR-022).
- Nhóm phép so: gom các phép so theo mục đích, mỗi nhóm có cột kết quả riêng và báo thẳng ra cổng Kết quả, không cần bước Kiểm tra; phép so đặt được tên (CR-029).
- Kết quả và mã hiện bằng tiếng Việt: “Khớp hết”, “Khớp một phần”, “Chỉ có ở HDCT”… Tiêu chí trên bảng đối soát chọn giá trị từ danh sách thay vì gõ mã.

### Bộ tiêu chí

- Quy tắc “Nếu – thì” và “Ngược lại thì”, bảng tình huống, dừng khi dữ liệu không đủ để kết luận (CR-014, CR-024).
- Soạn theo luật hoặc theo bảng quyết định (CR-010).
- Điều kiện “Nếu” nối bằng VÀ hoặc HOẶC; VÀ được xét trước (CR-030).
- Khi chạy thử, bước Kiểm tra cho xem dữ liệu đã đọc và kết quả từng dòng.

### Nhập tệp

- Báo cáo cuối ngày: phương thức thanh toán lấy theo dòng tiêu đề (Khác, TM, CK, Ví, Thẻ) thay vì “ALL”, kèm số dòng Excel của tiêu đề (CR-028).

### Bảng

- Mọi bảng có ô tìm kiếm và nút lọc trên cùng một hàng; bảng kết quả chia trang, chọn được số dòng mỗi trang.

### Hiệu năng

- Ghi kết quả một lần chạy nhanh hơn; dữ liệu tạm của SQLite để trong bộ nhớ (CR-018).

### Lưu ý khi cài lên máy đang dùng bản cũ

- Sao lưu `%APPDATA%\com.accsoft.kiotviet-audit\audit.sqlite` trước khi cài. Lần mở đầu tiên sẽ chuyển dữ liệu gom nhóm cũ sang bước “Gom nhóm”.
- Bộ cài chưa được ký số nên Windows SmartScreen sẽ cảnh báo.
