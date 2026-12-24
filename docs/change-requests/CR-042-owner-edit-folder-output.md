# CR-042 — Người nhận sửa được quy trình của mình; chạy tới đâu hay tới đó; cả tháng; xuất Excel tô màu

| Thuộc tính | Giá trị |
|---|---|
| Trạng thái | `IN_REVIEW`, 23/12/2026 — yêu cầu và ba lựa chọn (§1) do chủ dự án đưa; §6 đã quyết định cùng ngày |
| Yêu cầu | Chủ dự án, 23/12/2026 |
| Thay đổi so với CR-040 | §4.2: người nhận không còn chỉ được chạy |
| Pháp lý / kế toán | Không thêm hay đổi công thức, quy tắc |
| Tương thích | Không có migration. Bước mới `output.excel`, `source.folder`: bản 0.3.1 trở về trước không mở được quy trình có các bước này; nhận qua chia sẻ thì báo "Cần cập nhật Sổ Cái" |
| Người duyệt | Chủ dự án |

## 1. Yêu cầu và lựa chọn của chủ dự án

1. Tab Lịch sử của người nhận trống. Người nhận đang dùng 0.3.0, bản đó mặc định không lưu lần chạy; 0.3.1 (CR-041) lưu sẵn. Lần chạy của người gửi không đi kèm.
2. Quy trình được gửi là quy trình mới của người nhận nên phải đủ chức năng.
3. Bước lưu kết quả sau Kiểm tra: tên tùy ý, chọn màu dòng lỗi, cảnh báo; hai kiểu: trên tệp đã nạp, hoặc xuất Excel có thêm cột ghi chú lỗi.
4. Chọn cả thư mục cho từng mục tệp, ghép theo ngày trong tên tệp. Mỗi ngày một lần chạy.
5. Quy trình chạy tới đâu hay tới đó: bước lỗi đỏ, bước xong xanh.

## 2. Quyền của người tạo

- Tài khoản có `workflow.run` sửa, lưu nháp, đổi tên, lưu trữ, nhân bản được **quy trình do chính mình tạo** (kể cả nhận qua chia sẻ), và sửa cấu hình do mình tạo, thêm cấu hình mới.
- Sửa quy trình hoặc cấu hình của người khác vẫn cần `workflow.edit`, `config.*.edit`. Tạo quy trình từ đầu và sửa thư viện tiêu chí chung cũng vậy.
- Người tạo lấy từ sự kiện đầu tiên trong nhật ký chỉ-thêm. Chế độ chỉ xem vẫn chặn mọi thao tác ghi. Lõi Rust quyết định, giao diện chỉ hiện theo.
- **Gửi tiếp** vẫn cần `workflow.edit`, vì máy chủ kiểm quyền này (CR-040 §5.3).

## 3. Chạy tới đâu hay tới đó

- "Chạy thử" nhận cả bản còn lỗi. Bước cấu hình sai báo Lỗi (đỏ), bước phụ thuộc nó là Bỏ qua, nhánh khác vẫn chạy.
- Được chạy khi chưa chọn đủ tệp (cần ít nhất một). Bước thiếu tệp báo Lỗi.
- "Lưu" vẫn đòi quy trình hợp lệ. Lần chạy thiếu bước không bao giờ hiện là hoàn tất.

## 4. Bước "Thư mục Excel"

- Bước nguồn mới **Thư mục Excel** (`source.folder`), cùng khai báo cột và cổng ra với Tệp Excel. **Tệp Excel giữ nguyên**, vẫn chọn từng tệp (chủ dự án, 23/12/2026). Trong khung Thuộc tính đổi qua lại hai loại mà giữ khai báo và đường nối.
- Quy trình có Thư mục Excel thì chạy từng ngày; bước Tệp Excel đứng cạnh dùng một tệp cho mọi ngày. Chỉ đọc tệp Excel ngay trong thư mục đó, không vào thư mục con, tối đa 1.000 tệp.
- Ngày lấy từ tên tệp dạng `ngày.tháng.năm` có dấu chấm (`1.12.2026`, `01.12.26`), cùng cách app đang kiểm ngày của tệp. Dãy 8 chữ số liền (`KV06122026`) là giờ xuất tệp, **không** dùng làm ngày.
- Không nhận ra ngày, ngày không có thật, hoặc tên có hai ngày khác nhau: liệt kê riêng, không đoán.
- Tên là một khoảng ngày (`1-5.12.2026`) cũng coi là không rõ.
- Một mục có hai tệp cùng ngày (ví dụ hóa đơn và báo cáo chung một thư mục): người dùng chọn; các ngày chưa chọn có tên cùng kiểu được chọn theo. Ngày thiếu tệp: mặc định không chạy, tự tick thì chạy theo §3.
- Mỗi ngày là một lần chạy riêng; ngày lỗi không chặn ngày khác.

## 5. Bước "Xuất Excel" (`output.excel`)

- Đọc cổng Kết quả của các bước Kiểm tra, Đối soát. Tham số: tên tệp, kiểu, ba màu.
- **Tệp mới có cột ghi chú**: một tệp gồm trang "Kết quả đối soát" và dữ liệu từng tệp nguồn, thêm hai cột đầu "Mức độ" và "Ghi chú".
- **Bản sao tệp đã nạp**: mỗi tệp nguồn một bản sao, giữ vị trí dòng và cột, chỉ tô màu; trang "Kết quả đối soát" thêm ở cuối. Chép giá trị, không giữ định dạng cũ, công thức, ảnh.
- Kết quả của bước Tính tổng nói về cả cột nên chỉ có trong trang danh sách, không tô dòng nào. Có bước không cho kết quả thì trang danh sách ghi rõ là chưa đầy đủ.
- Dòng có nhiều kết quả lấy màu của mức nặng nhất.
- Thư mục lưu chọn ở hộp chạy, không nằm trong quy trình (AGENTS.md §5). Tên kèm ngày bán, được lọc ký tự cấm; trùng tên thì thêm " (2)", không ghi đè. Tệp nguồn đổi sau khi đọc thì bước báo lỗi.
- Cần thêm quyền xuất kết quả (`run.export`); thiếu quyền thì quy trình vẫn chạy, bước không tạo tệp. Chạy lại và lưu lại lần chạy không ghi tệp lần nữa.
- Dùng `rust_xlsxwriter` (MIT OR Apache-2.0, còn bảo trì, không gọi mạng), trước chỉ dùng trong test.
- "Chạy thử" không tạo tệp. Chữ luôn ghi dạng chữ nên không thành công thức (AGENTS.md §6.3).

## 6. Quyết định của chủ dự án, 23/12/2026

- Tệp gốc giữ nguyên, làm trên bản sao (đúng AGENTS.md §6.1).
- Nút **Kỹ thuật** và mã lỗi thô chỉ hiện với owner, admin. Phiên không mang tên vai trò nên nhận biết qua quyền `settings.edit`, quyền chỉ hai vai trò này có.
- **Cài đặt** bỏ mục Bộ tiêu chí; bộ tiêu chí chỉ cấu hình trong bước Kiểm tra. Bộ đã lưu giữ nguyên. `spec.md` §5.9 còn ghi mục này, chờ chủ dự án duyệt sửa câu chữ.
- Lưu ghi đè, không tạo phiên bản; Lưu nháp để thử mà không đụng bản đang chạy (như CR-041), áp dụng cả với bản nhận.

## 7. Tiêu chí nghiệm thu

| Mã | Tiêu chí |
|---|---|
| AC-1 | Tài khoản chỉ có `workflow.run` nhận, sửa, lưu, đổi tên, nhân bản được bản nhận; bị từ chối với quy trình của người khác |
| AC-2 | Người nhận chạy thì lần chạy có trong Lịch sử |
| AC-3 | Bản nháp có một bước sai: nhánh kia vẫn ra kết quả, trạng thái "Có bước không chạy" |
| AC-4 | Ghép đúng ngày theo §4; tên mơ hồ không bị đoán |
| AC-5 | Tệp nguồn không đổi SHA-256 sau khi xuất; đúng dòng được tô |
