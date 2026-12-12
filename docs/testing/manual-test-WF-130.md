# Kiểm thử tay — CR-015 (bảng màu Navy, trang Quy trình, màn lần chạy, hộp thoại)

Ngày soạn: 09/12/2026 · Task: WF-137 (tài liệu cho WF-130…136, WF-160…167) · Đặc tả: [`CR-015`](../change-requests/CR-015-design-system-navy.md)

Test tự động tương ứng: `apps/desktop/e2e/workflow-list.e2e.ts`, `workflow-detail.e2e.ts`, `workflow-screen.e2e.ts`, `run-view.e2e.ts`, `workflow-manage.e2e.ts`. Phần dưới là những gì e2e không thấy được: màu, chữ, cảm giác khi dùng, cửa sổ thật.

## Chuẩn bị

- App desktop (`npm run tauri dev` trong `apps/desktop`) với cơ sở dữ liệu có ít nhất một quy trình đã chạy; hoặc bản xem trước trình duyệt (dữ liệu mẫu).
- Thử ở cửa sổ 1280 × 720 và ở cửa sổ toàn màn hình. Che dữ liệu cá nhân nếu chụp màn hình.

## M1 — Bảng màu (WF-130)

1. Mở app, đi qua danh sách, trang chi tiết, trình sửa, một hộp thoại.

**Mong đợi:** nền xám rất nhạt, mặt thẻ trắng, chữ Navy, nút chính Blue. Không còn tông giấy vàng ở đâu. Xanh lá chỉ cho Thu / Có / đạt, đỏ cho Chi / Nợ / lỗi, cam cho cảnh báo.

## M2 — Thanh bên và danh sách (WF-166)

1. Bấm nút thu gọn thanh bên; tải lại app.
2. Gõ một phần tên quy trình (bỏ dấu) vào ô tìm.
3. Bấm vào một thẻ.

**Mong đợi:** thanh bên chỉ còn biểu tượng và vẫn thu gọn sau khi tải lại; rê chuột vào biểu tượng thấy tên. Tìm không dấu vẫn ra. Bấm thẻ vào thẳng trang chi tiết, mở ở tab Sơ đồ.

## M3 — Trang chi tiết (WF-161, WF-162, WF-164)

1. Xem đầu trang ở cửa sổ 1280 px.
2. Tab **Tổng quan**: so số lần chạy, tỷ lệ, thời gian trung bình với tab Lịch sử.
3. Tab **Phiên bản**: bấm **Khôi phục** ở một phiên bản cũ, xác nhận.

**Mong đợi:** đầu trang một dòng (←, tên, mã, trạng thái, 4 tab, Kỹ thuật, Chạy, ⋯). Số ở Tổng quan khớp Lịch sử. Khôi phục tạo phiên bản mới nhất với ghi chú "Khôi phục từ vN", sơ đồ giống hệt bản cũ; các phiên bản cũ và lần chạy cũ không đổi.

## M4 — Sơ đồ và trình sửa (WF-163, WF-133, WF-167)

1. Tab **Sơ đồ**: phóng to, thu nhỏ, **Vừa khung**.
2. Bấm **Sửa**: kéo một bước từ danh mục trái vào sơ đồ; chọn bước, đổi thuộc tính ở khung phải; bỏ chọn.
3. Bật "giảm chuyển động" trong cài đặt Windows (Hiệu ứng hình ảnh → Hiệu ứng hoạt ảnh: tắt), quay lại app.

**Mong đợi:** thu phóng mượt, chữ không mờ. Thẻ bước có dải màu theo loại (Tệp Navy, Đối soát Blue, Kiểm tra cam, Kết quả xám); bước có lỗi có chấm đỏ và chữ "Có lỗi". Không chọn gì thì khung phải hiện tên và mô tả quy trình. Dây nối có nét Blue chạy từ đầu tới cuối; tắt hoạt ảnh thì nét đứng yên (không hiện).

## M5 — Màn lần chạy và Lịch sử (WF-165, WF-134)

1. Trên Sơ đồ, nút **Lần chạy** ở góc trên phải khung; mở một lần chạy.
2. Bấm từng bước ở cột trái; Esc; Esc lần nữa.
3. Tab **Lịch sử**: lọc theo Hoàn tất / Một phần / Không lưu được.

**Mong đợi:** màn lần chạy: ← Sơ đồ, tên, thời điểm chạy, phiên bản, ngày bán, tệp nguồn, Chạy lại. Cột trái liệt kê các bước theo thứ tự chạy với số dòng vào / ra và thời gian. Bấm bước hiện chi tiết bước ở đầu cột phải; Esc thứ nhất bỏ chọn bước, Esc thứ hai về Sơ đồ. Bộ lọc Lịch sử có số đếm khớp danh sách.

## M6 — Hộp thoại (WF-135)

1. Mở **Cấu hình đối soát…** và **Bộ tiêu chí** từ một bước; chọn hai tệp mẫu, bấm xem trước.
2. Làm cho cấu hình sai (bỏ cột khóa).

**Mong đợi:** cấu hình bên trái, xem trước bên phải luôn hiện khi cuộn phần cấu hình. Đầu hộp "Hợp lệ" (xanh, có biểu tượng) đổi thành "n lỗi" (đỏ). Chân hộp: Hủy bên trái, nút Lưu Blue bên phải. Lỗi chặn có biểu tượng đỏ; ghi chú không chặn có biểu tượng cam.

## M7 — Trình sửa sơ đồ (CR-019)

1. Bấm **Sửa**. Kéo chỗ trống trên sơ đồ bằng chuột, rồi bằng bàn di hai ngón.
2. Bấm **Thêm** cạnh Kiểm tra, Đối soát, Tệp Excel; cuộn sơ đồ sang chỗ khác rồi bấm Thêm lần nữa.
3. Bấm hai nút thu gọn ở hai đầu thanh; chọn một bước.
4. Bấm nút bút cạnh tên quy trình, đổi tên; bấm nhãn **Hợp lệ** / **n lỗi**.
5. Không đổi gì, rê chuột lên **Lưu thành phiên bản**; đổi một cấu hình bước trong hộp thoại rồi xem lại.
6. Bấm **Chạy thử**, chọn tệp thật, chạy; mở tab Lịch sử.
7. Ở màn xem sơ đồ, bấm từng loại bước.

**Mong đợi:** (1) sơ đồ đi theo chuột, có chỗ trống quanh các bước để kéo, không giật. (2) bước mới hiện giữa phần đang nhìn, hộp cấu hình mở ngay. (3) canvas rộng ra; chọn bước thì khung thuộc tính mở lại. (4) tên đổi trên thanh; danh sách lỗi bấm được tới bước. (5) lý do khóa nút hiện bằng lời; sau khi lưu cấu hình bước, thông báo "dùng ngay cho lần chạy sau". (6) kết quả hiện trong hộp, ghi "Chạy thử — không lưu kết quả"; Lịch sử không có lần chạy mới. (7) khung bước nói rõ bước làm gì, nhận từ / gửi tới; nút **Lần chạy** nằm bên trái khung, nút đóng của khung bấm được.

## Ghi kết quả

| Mục | Đạt / Không đạt | Ghi chú | Người thử | Ngày |
| --- | --- | --- | --- | --- |
| M1 | | | | |
| M2 | | | | |
| M3 | | | | |
| M4 | | | | |
| M5 | | | | |
| M6 | | | | |
| M7 | | | | |
