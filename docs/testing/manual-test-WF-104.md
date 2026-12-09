# Kiểm thử tay — WF-104 (CR-008 phần A: báo đơn chỉ có ở một tệp)

Ngày soạn: 07/12/2026 · Task: WF-104 · Đặc tả: `docs/change-requests/CR-008-missing-orders-and-order-type.md` §3

## Phần đã tự động (không cần làm tay)

Playwright, chạy trên **bản xem trước trình duyệt** (dữ liệu mẫu trong bộ nhớ, bảng đối soát là bảng giả). Lệnh: `npm --prefix apps/desktop run test:e2e`. Tệp: `apps/desktop/e2e/missing-orders.e2e.ts`.

| # | Đã kiểm tra tự động |
|---|---|
| A1 | Modal Đối soát có mục "Đơn chỉ có ở một tệp", hai checkbox ghi đúng tên hai tệp; mặc định tắt, chưa có ô mức độ |
| A2 | Bật một bên: ô mức độ hiện, mặc định Cảnh báo; đổi được sang Lỗi (ô chọn của app, không phải ô chọn gốc) |
| A3 | Xem bảng đối soát trên tệp mẫu: có dòng "Mã chỉ có ở HDCT: … · chỉ có ở BC: …" |
| A4 | Lưu phiên bản mới rồi mở lại cấu hình: checkbox và mức độ đã chọn còn nguyên |
| A5 | Tắt checkbox thì ô mức độ biến mất |

Lõi (Rust) có test: `crates/audit-core/tests/missing_orders_test.rs` (đúng số kết quả và dòng nguồn, mã theo đơn nhiều dòng, dòng không mã không báo, bên tắt không báo, bộ cũ giữ SHA-256, cổng chưa nối bị báo, chạy → Gộp → Lưu rồi đọc lại, bộ bật báo sau khi lưu quy trình làm bước Đối soát lỗi `FINDINGS_NOT_STORED`) và `crates/workflow-engine/tests/validate_test.rs`. Test bỏ qua chỉ in số trên mẫu 3.12: `cargo test -p audit-core --test reconcile_keys_test the_real_3_12_files_count -- --ignored --nocapture`.

## Phần cần làm tay (trên app desktop, dữ liệu thật)

Chuẩn bị: mở app desktop (`npm --prefix apps/desktop run tauri dev`). Có hai tệp mẫu 3.12: **HOA DON NGAY 3.12.26.xlsx** (HDCT, đọc theo đơn — 301 đơn) và **BAO CAO CUOI NGAY 3.12.26.xls** (BC). Có một quy trình gồm Bấm chạy → hai bước Tệp Excel (HDCT, BC) → Đối soát (HDCT theo đơn ↔ BC, khóa Mã hóa đơn ↔ Mã chứng từ) → Gộp kết quả → Lưu lần đối soát.

Chưa có con số nào được duyệt cho mẫu 3.12: các ô "ghi lại số" là để ghi, không phải để so với một số đúng.

| # | Việc làm (todo) | Đầu vào | Mong đợi | Kết quả |
|---|---|---|---|---|
| M1 | Bật báo và xem trước | Mở cấu hình của bước Đối soát → mục "Đơn chỉ có ở một tệp" → bật cả hai checkbox → chọn hai tệp mẫu 3.12 → **Xem bảng đối soát** | Hai checkbox ghi tên hai tệp; mức độ mặc định Cảnh báo; có dòng "Mã chỉ có ở HDCT: … · chỉ có ở BC: …". Ghi lại số | ☐ Đạt ☐ Không · HDCT: ___ · BC: ___ |
| M2 | Đổi mức độ và lưu | Đổi mức độ bên "có ở Báo cáo cuối ngày" sang Lỗi → **Lưu phiên bản mới** → đóng, mở lại cấu hình | Lưu được phiên bản mới; mở lại thấy hai checkbox vẫn bật, bên BC là Lỗi, bên HDCT là Cảnh báo | ☐ Đạt ☐ Không |
| M3 | Cổng Kết quả chưa nối thì bị báo | Sửa quy trình → ghim bước Đối soát vào phiên bản vừa lưu ở M2 → **không** nối cổng "Kết quả" của bước Đối soát | Phần Kiểm tra báo vấn đề ở bước Đối soát: "… đang bật báo đơn chỉ có ở một tệp, nhưng cổng “Kết quả” chưa nối tới “Lưu lần đối soát” …"; **Lưu thành phiên bản** bị khóa | ☐ Đạt ☐ Không |
| M4 | Nối cổng thì hết báo | Nối cổng "Kết quả" của bước Đối soát vào "Gộp kết quả" | Vấn đề ở M3 biến mất; lưu thành phiên bản được | ☐ Đạt ☐ Không |
| M5 | Chạy và xem kết quả | **Chạy vN…** với hai tệp mẫu 3.12, ngày 03/12/2026 | Chạy xong; trong kết quả lần chạy có các dòng "… · Chỉ có ở …"; số dòng bằng số ở M1 (cùng tệp, cùng cấu hình). Ghi lại số | ☐ Đạt ☐ Không · Lỗi: ___ · Cảnh báo: ___ |
| M6 | Câu thông báo trung tính, có nguồn | Mở một kết quả "Chỉ có ở Báo cáo cuối ngày" | Câu dạng "Đơn {mã} có ở Báo cáo cuối ngày nhưng không thấy ở Hóa đơn chi tiết — cần xác minh với chứng từ nguồn"; không có chữ "mất đơn", "gian lận"; nguồn ghi tên tệp BC, sheet, các dòng của mã. Đối chiếu một mã trên tệp Excel: đúng dòng | ☐ Đạt ☐ Không |
| M7 | Mã theo đơn nhiều dòng | Nếu có kết quả "Chỉ có ở Hóa đơn chi tiết": mở một kết quả của đơn có nhiều dòng hàng | Nguồn liệt kê mọi dòng hàng của đơn đó trong tệp HDCT. (Nếu M1 ghi HDCT = 0 thì ghi "không có trường hợp") | ☐ Đạt ☐ Không ☐ Không có trường hợp |
| M8 | Dòng không mã không bị báo | Nhìn dòng "Dòng trống hoặc không hợp lệ ở cột khóa" trong xem trước (nếu có) | Các dòng đó không thành kết quả "Chỉ có ở …" ở M5 | ☐ Đạt ☐ Không |
| M9 | Tắt báo thì như cũ | Mở cấu hình → tắt cả hai checkbox → Lưu phiên bản mới → ghim bước vào phiên bản này → chạy lại | Không còn kết quả "Chỉ có ở …"; các kết quả khác (nếu có bước Kiểm tra) không đổi | ☐ Đạt ☐ Không |
| M10 | Quy trình cũ không đổi | Mở một quy trình tạo trước WF-104 (bước Đối soát không nối cổng Kết quả, bộ đối soát chưa bật báo) → Chạy | Chạy và lưu như trước; không có vấn đề mới trong phần Kiểm tra | ☐ Đạt ☐ Không |
| M11 | Bộ bật báo sau khi lưu quy trình | Quy trình có bước Đối soát **không ghim** phiên bản bộ đối soát và **không nối** cổng "Kết quả" (lưu khi bộ chưa bật báo) → mở cấu hình đối soát (Cài đặt) → bật một checkbox → Lưu phiên bản mới → **không** sửa quy trình → Chạy | Bước Đối soát lỗi, lý do: "… chưa nối tới “Lưu lần đối soát” trong phiên bản quy trình này"; các bước sau nó báo bỏ qua; lần chạy không hiện là hoàn tất; không có kết quả "Chỉ có ở …" nào được lưu | ☐ Đạt ☐ Không |

Ghi chú khi báo lỗi: chụp màn hình, ghi số bước (M1…), phiên bản quy trình và phiên bản bộ đối soát, thao tác cuối; **không** gửi tệp Excel thật hay tên / số điện thoại khách hàng, che mã đơn nếu cần.
