# Kế hoạch — Trang hướng dẫn sử dụng (web riêng)

Ngày 10/12/2026 · Yêu cầu của chủ dự án · Trạng thái: **kế hoạch, chờ duyệt** (WF-196, CR-022)

## 1. Mục tiêu

Một trang web tĩnh, tách khỏi app, để người dùng (kế toán, chủ cửa hàng, nhân viên) đọc cách dùng:
- tạo quy trình;
- khai báo cột tệp Excel;
- cấu hình đối soát;
- viết bộ tiêu chí;
- chạy và xác minh kết quả.

Đọc được cả khi không mở app.

## 2. Người đọc và giọng văn

- **Người đọc:** người làm kế toán hoặc bán hàng, không phải lập trình viên.
- **Giọng văn:** tiếng Việt, câu ngắn, dùng đúng chữ trên giao diện (ví dụ "Lưu thành phiên bản", "Bắt buộc có").
- **Không dùng:** thuật ngữ kỹ thuật (JSON, node, port); lời kết luận pháp lý hay gian lận (AGENTS.md §8).

## 3. Nội dung (mục lục đề xuất)

1. **Bắt đầu**: app làm gì và không làm gì (AGENTS.md §3.1); cài đặt; mở lần đầu.
2. **Khái niệm**: quy trình, bước, dây nối, phiên bản, bản nháp, lần chạy, phát hiện.
3. **Tệp Excel**: khai báo cột, kiểu cột, cột khóa, "Nhóm theo" và "Giá trị của nhóm" (kèm ví dụ hóa đơn nhiều dòng hàng), cột tính.
4. **Đối soát hai tệp**: cột khóa, "Mỗi tệp đem ra so thế nào", phép so, hai cổng ra "Bảng đối soát" và "Kết quả đối soát", đọc bảng đối soát.
5. **Bộ tiêu chí**: tiêu chí; quy tắc Nếu – Thì; Bắt buộc có / Cấm có / Tùy chọn; Ngược lại; dữ liệu chưa đủ; bảng tình huống. Có ví dụ đúng và ví dụ sai thường gặp, như "Nếu A đúng thì A Tùy chọn" không bao giờ báo gì.
6. **Sơ đồ**: thêm và kéo bước, nối dây, thu phóng (Ctrl + lăn chuột), kiểm tra sơ đồ, đọc thông báo "Có lỗi".
7. **Chạy**: chạy thử và chạy thật; xem kết quả trên sơ đồ; khung kết quả; toàn màn hình; xác minh từng phát hiện.
8. **Phiên bản và bản nháp**: lưu nháp, tạo phiên bản, Hủy, sao lưu (theo CR-021 khi đã duyệt).
9. **Câu hỏi thường gặp**: vì sao 0 phát hiện, vì sao "chưa đủ dữ liệu", vì sao mã không ghép được.
10. **Bảng thuật ngữ.**

Mỗi trang có:
- ảnh chụp màn hình đã che dữ liệu cá nhân (AGENTS.md §6.3), lấy từ bản xem trước dùng dữ liệu mẫu;
- các bước làm theo thứ tự;
- phần "Kết quả mong đợi".

## 4. Công nghệ và nơi đặt

- **Mã nguồn:** thư mục `docs-site/` trong repo này, viết bằng Markdown để tài liệu đi cùng thay đổi của app.
- **Công cụ dựng:** trình dựng trang tĩnh **VitePress** (MIT, đang bảo trì). Có tìm kiếm tại chỗ, không cần máy chủ, hợp với Vite đang dùng. Đây là dependency mới, cần chủ dự án đồng ý (AGENTS.md §2).
- **Nơi đăng:** Cloudflare Pages (gói miễn phí, như CR-020 đã chọn cho registry), một dự án Pages riêng.
- **Bản kèm app:** đóng gói vào bộ cài và mở từ menu "Hướng dẫn" khi không có mạng (Q-UG.2).
- **Ảnh chụp:** một bộ test Playwright riêng chụp từ bản xem trước, để ảnh luôn khớp giao diện mới.

## 5. Các bước

| Mã | Việc | Phụ thuộc |
| -- | ---- | --------- |
| UG-01 | Duyệt mục lục và công cụ (VitePress, Cloudflare Pages) | Chủ dự án |
| UG-02 | Dựng khung `docs-site/` + script build; CI kiểm tra liên kết hỏng | UG-01 |
| UG-03 | Viết mục 1–2 và 6 (khái niệm, sơ đồ) | UG-02 |
| UG-04 | Viết mục 3–5 (tệp, đối soát, bộ tiêu chí) với ví dụ từ dữ liệu mẫu đã che | UG-02 |
| UG-05 | Viết mục 7–10 (chạy, phiên bản, câu hỏi, thuật ngữ) | UG-03, CR-021, CR-022 |
| UG-06 | Bộ Playwright chụp ảnh tự động | UG-02 |
| UG-07 | Đăng lên Cloudflare Pages; liên kết "Hướng dẫn" trong app | UG-03…UG-06 |
| UG-08 | Chủ dự án và một kế toán đọc thử, sửa theo góp ý | UG-07 |

## 6. Câu hỏi

- **Q-UG.1** Dùng VitePress hay chỉ vài trang HTML tự viết (không thêm dependency, nhưng không có tìm kiếm)?
- **Q-UG.2** Có cần bản hướng dẫn đọc được khi không có mạng, đóng gói kèm app không?
- **Q-UG.3** Trang hướng dẫn công khai hay chỉ người có giấy phép mới xem được?
