# Kiểm thử tay — CR-007 (bản nháp theo phiên bản, sắp xếp màn Quy trình)

Ngày soạn: 07/12/2026 · Task: WF-101, WF-102, WF-103

## Phần đã tự động (không cần làm tay)

Playwright, chạy trên **bản xem trước trình duyệt** (dữ liệu mẫu trong bộ nhớ, không có SQLite). Lệnh: `npm --prefix apps/desktop run test:e2e`. Tệp: `apps/desktop/e2e/workflow-screen.e2e.ts`.

| #   | Đã kiểm tra tự động                                                                                                     |
| --- | ----------------------------------------------------------------------------------------------------------------------- |
| A1  | Tiêu đề màn là "Quy trình"; "Tạo phiên bản mới" và "Quy trình mới ▾" nằm cạnh "Sửa"; nút "Chạy vN…" nằm ngay trên sơ đồ |
| A2  | Phiên bản có bước đã gỡ (CR-005): Sửa / Tạo phiên bản mới / Chạy bị khóa, có dòng giải thích                            |
| A3  | Trình sửa: nút "Lưu thành phiên bản", "Hủy" và ô "Ghi chú cho phiên bản" vẫn thấy sau khi cuộn trang                    |
| A4  | Lưu nháp không tạo phiên bản; hiện nhãn "Có bản nháp"; Sửa lại mở đúng bản nháp; "Bỏ bản nháp" quay về phiên bản        |
| A5  | Lưu thành phiên bản tạo vN+1 kèm ghi chú, bản nháp biến mất                                                             |
| A6  | Tạo phiên bản mới: sao chép rồi mở trình sửa; từ bản mới nhất phải sửa mới lưu được; từ bản cũ lưu được ngay            |
| A7  | "So sánh với" chỉ hiện khi bật "Kỹ thuật"                                                                               |

Lõi (Rust) cũng có test: `crates/audit-core/tests/workflow_draft_test.rs` (3 test) và smoke IPC trong `apps/desktop/src-tauri/src/smoke_tests.rs`.

## Phần cần làm tay (trên app desktop, dữ liệu thật)

Chuẩn bị: mở app desktop (`npm --prefix apps/desktop run tauri dev`). Có ít nhất một quy trình của bạn (tạo bằng "Quy trình mới ▾ → Tạo quy trình mới…") với bước Tệp Excel + Kiểm tra + Lưu lần đối soát, và một tệp Excel mẫu (ví dụ HDCT 3.12).

| #   | Việc làm (todo)                              | Đầu vào                                                                                                                  | Mong đợi                                                                                                                     | Kết quả                  |
| --- | -------------------------------------------- | ------------------------------------------------------------------------------------------------------------------------ | ---------------------------------------------------------------------------------------------------------------------------- | ------------------------ |
| M1  | Bản nháp còn sau khi tắt app                 | Sửa quy trình → đổi Mô tả thành "nháp M1" → **Lưu nháp** → Hủy → đóng hẳn app → mở lại → chọn đúng quy trình + phiên bản | Có nhãn "Có bản nháp"; bấm Sửa thấy Mô tả "nháp M1"; danh sách phiên bản không thêm bản nào                                  | Đạt                      |
| M2  | Bản nháp còn lỗi vẫn lưu được                | Sửa → xóa đường nối vào bước "Lưu lần đối soát" (phần Kiểm tra báo vấn đề) → **Lưu nháp**                                | Lưu nháp được, có dòng "Bản nháp lưu lúc …"; nút **Lưu thành phiên bản** bị khóa, rê chuột thấy gợi ý "Còn vấn đề…"          | Đạt                      |
| M3  | Chạy không dùng bản nháp                     | Phiên bản vN có bản nháp đã bỏ bước Kiểm tra → Hủy → **Chạy vN…** với tệp Excel mẫu                                      | Kết quả vẫn có các dòng của bước Kiểm tra (chạy theo vN đã lưu, không theo nháp)                                             | Đạt                      |
| M4  | Lưu thành phiên bản xóa nháp                 | Sửa vN (đang có nháp) → nhập Ghi chú "M4" → **Lưu thành phiên bản**                                                      | Hiện vN+1 · M4 trong danh sách; chọn lại vN: không còn nhãn "Có bản nháp"                                                    | Đạt                      |
| M5  | Lần chạy cũ không đổi                        | Sau M4, mở danh sách Lần chạy → chọn lần chạy của vN ở M3 → **Chạy lại**                                                 | Lần chạy lại dùng vN (không phải vN+1), số kết quả bằng lần cũ                                                               | Đạt                      |
| M6  | Hai phiên bản, hai bản nháp riêng            | Sửa v1 → Mô tả "nháp của v1" → Lưu nháp → Hủy; chọn v2 → Sửa → Mô tả "nháp của v2" → Lưu nháp → Hủy                      | Chọn v1 → Sửa thấy "nháp của v1"; chọn v2 → Sửa thấy "nháp của v2"                                                           | Đạt                      |
| M7  | Hủy không mất nháp đã lưu, mất phần chưa lưu | Sửa (có nháp) → đổi Mô tả thành "chưa lưu" (không bấm Lưu nháp) → Hủy → Sửa lại                                          | Thấy nội dung nháp đã lưu trước đó, không thấy "chưa lưu"                                                                    | Đạt                      |
| M8  | Thanh Lưu trên màn hình nhỏ                  | Thu cửa sổ app còn khoảng 1024 × 700 → Sửa → cuộn xuống tận cuối trình sửa                                               | Thanh có Ghi chú / Lưu nháp / Lưu thành phiên bản / Hủy vẫn nằm trên cùng, không che mất nội dung khi cuộn lên               | Đạt                      |
| M9  | Bố cục dễ dùng (đánh giá)                    | Dùng màn Quy trình ~5 phút cho một việc thật: tạo phiên bản mới từ bản cũ, sửa, chạy                                     | Không phải tìm nút; Chạy ở cạnh sơ đồ; Sửa và Tạo phiên bản mới ở cạnh nhau. Ghi lại chỗ còn khó hiểu                        | ☐ Đạt ☐ Không · Ghi chú: |
| M10 | Nút / ô chọn đồng bộ                         | Nhìn màn Quy trình, trình sửa, modal Chạy, modal Cài đặt                                                                 | Cùng kiểu nút chính (đỏ) / phụ (viền), cùng kiểu ô chọn có mũi tên. Ghi lại chỗ lệch (chụp màn hình, che dữ liệu khách hàng) | ☐ Đạt ☐ Không · Ghi chú: |

Ghi chú khi báo lỗi: chụp màn hình, ghi số bước (M1…), phiên bản, thao tác cuối; **không** gửi tệp Excel thật hay tên / số điện thoại khách hàng.
