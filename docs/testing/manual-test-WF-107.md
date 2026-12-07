# Kiểm thử tay — WF-107 (CR-009 phần B: màn xem lần chạy)

Ngày soạn: 07/12/2026 · Task: WF-107 · Đặc tả: `docs/change-requests/CR-009-plain-save-and-run-view.md` §3

## Phần đã tự động (không cần làm tay)

Playwright, chạy trên **bản xem trước trình duyệt** (lần chạy mẫu ngày 03/12/2026). Lệnh: `npm --prefix apps/desktop run test:e2e`. Tệp: `apps/desktop/e2e/run-view.e2e.ts`.

| # | Đã kiểm tra tự động |
|---|---|
| A1 | Mở lần chạy → đầu trang có "← Quay lại sơ đồ", tên quy trình, "vN · Ngày bán …"; có sơ đồ và "Bảng kết quả theo đơn"; không còn tiêu đề "Quy trình", ô chọn Quy trình / Phiên bản, Sửa, Tạo phiên bản mới, Quy trình mới ▾, Chạy vN… |
| A2 | "← Quay lại sơ đồ" → về màn Quy trình, đúng quy trình và đúng phiên bản của lần chạy |
| A3 | Esc khi danh sách Lần chạy đang mở → chỉ đóng danh sách; Esc lần nữa → rời trang lần chạy |

## Phần cần làm tay (trên app desktop, dữ liệu thật)

Chuẩn bị: mở app desktop (`npm --prefix apps/desktop run tauri dev`), có một quy trình chạy được và tệp Excel mẫu (ví dụ HDCT + BC 3.12).

| # | Việc làm (todo) | Đầu vào | Mong đợi | Kết quả |
|---|---|---|---|---|
| M1 | Chạy xong mở lần chạy | **Chạy vN…** → chọn tệp, ngày → chạy → bấm mở lần chạy vừa xong | Mở trang lần chạy: nút **← Quay lại sơ đồ** ở góc trái trên; tên quy trình; "vN · Ngày bán … · chạy lúc …" và nhãn trạng thái; sơ đồ; các bảng kết quả dưới sơ đồ. Không có hàng nút Sửa / Tạo phiên bản mới / Quy trình mới ▾ / Chạy | ☐ Đạt ☐ Không |
| M2 | Quay lại bằng nút | Bấm **← Quay lại sơ đồ** | Về màn "Quy trình", đúng quy trình và phiên bản vừa chạy; hàng công cụ hiện lại | ☐ Đạt ☐ Không |
| M3 | Quay lại bằng Esc | Mở lại lần chạy → bấm một bước trên sơ đồ (mở ngăn chi tiết) → Esc → Esc | Esc thứ nhất chỉ đóng ngăn chi tiết; Esc thứ hai về màn "Quy trình" | ☐ Đạt ☐ Không |
| M4 | Đổi lần chạy ngay trong trang | Trong trang lần chạy bấm "Lần chạy" → chọn lần khác | Vẫn ở trang lần chạy, tiêu đề đổi theo ngày / phiên bản của lần mới chọn | ☐ Đạt ☐ Không |
| M5 | Chạy lại | Trong trang lần chạy → "Lần chạy" → **Chạy lại** | Vẫn ở trang lần chạy, đang xem lần chạy lại mới; có thông báo "Đã chạy lại…"; quay lại sơ đồ được | ☐ Đạt ☐ Không |
| M6 | Bố cục (đánh giá) | Nhìn trang lần chạy ở cửa sổ ~1024 × 700 | Đầu trang không vỡ dòng xấu; nút quay lại luôn thấy khi ở đầu trang. Ghi lại chỗ còn khó dùng | ☐ Đạt ☐ Không · Ghi chú: |

Ghi chú khi báo lỗi: chụp màn hình, ghi số bước (M1…), phiên bản, thao tác cuối; che tên khách hàng / nhân viên.
