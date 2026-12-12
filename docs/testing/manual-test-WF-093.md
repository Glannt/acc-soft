# Kiểm thử tay — WF-093 (bảng kết quả: mỗi đơn một dòng, ✓ / ✗ / ?, bộ lọc, dòng nguồn)

Ngày soạn: 07/12/2026 · Task: WF-093 · Đặc tả: `docs/change-requests/CR-004-order-grain-reconcile-and-discount-rules.md` §4.6, D-4, P-5

## Phần đã tự động (không cần làm tay)

Playwright, chạy trên **bản xem trước trình duyệt** (dữ liệu mẫu trong bộ nhớ, bảng đối soát và lần chạy là bảng giả). Lệnh: `npm --prefix apps/desktop run test:e2e`. Tệp: `apps/desktop/e2e/result-table.e2e.ts`.

| # | Đã kiểm tra tự động |
|---|---|
| A1 | Xem bảng đối soát trong modal Đối soát: mỗi mã một dòng; ô Chênh lệch có ✓ (khớp), ✗ (lệch), ? (chưa đủ dữ liệu); chênh lệch hiện đúng số lõi trả (20.000) |
| A2 | Dòng "Đơn lệch (có ít nhất một ✗): … / … mã" |
| A3 | Lọc "Chỉ đơn lệch", "Chỉ có ở một tệp", "Mã trùng" (mã trùng có nhãn "mã lặp") |
| A4 | Bấm một dòng: hiện tệp, trang, dòng nguồn hai bên |
| A5 | Màn Quy trình → chọn lần chạy: có mục "Bảng kết quả theo đơn" (bảng đối soát đã lưu + bảng Kiểm tra theo đơn); hai bước Kiểm tra cùng báo một đơn thì gộp thành một dòng có cả hai lý do; bấm dòng thấy dòng nguồn |
| A6 | Modal Kiểm tra: cột "Luật r1", "Luật r2" vẫn hiện (test WF-091 cũ) |

Vitest (`apps/desktop/src/lib/resultTable.test.ts`): màu + ký hiệu theo kết quả (đúng / sai / chưa biết), từng bộ lọc, gộp kết quả Kiểm tra theo đơn, tiền hiện đúng số nguyên lõi trả. Lõi (Rust): `crates/audit-core/tests/missing_orders_test.rs` (bảng đối soát lưu một lần cùng lần chạy, giữ giá trị từng phép so và dòng nguồn), `crates/audit-infrastructure/tests/schema_test.rs` (bảng `reconcile_result` chỉ thêm, không sửa / xóa), smoke IPC `a_stored_run_gives_its_result_tables_through_ipc` trong `apps/desktop/src-tauri/src/smoke_tests.rs`.

## Phần cần làm tay (trên app desktop, dữ liệu thật)

Chuẩn bị: mở app desktop (`npm --prefix apps/desktop run tauri dev`). Hai tệp mẫu 3.12: **HOA DON NGAY 3.12.26.xlsx** (HDCT, đọc theo đơn) và **BAO CAO CUOI NGAY 3.12.26.xls** (BC). Quy trình mẫu "Đối soát theo đơn (HDCT ↔ BC)" đã cài.

Chưa có con số nào được duyệt cho mẫu 3.12. Các số "so với số đã ghi" là số **quan sát** ở task trước (WF-104: 8 mã chỉ có ở BC; WF-092: phép so chữ khớp 69 / lệch 230 / chưa đủ dữ liệu 10 khi bật cả hai tùy chọn) — dùng để đối chiếu, không phải số đúng đã duyệt. Ô "ghi lại số" là để ghi.

| # | Việc làm (todo) | Đầu vào | Mong đợi | Kết quả |
|---|---|---|---|---|
| M1 | Xem trước trong modal Đối soát | Mở cấu hình bước Đối soát của quy trình mẫu → chọn hai tệp 3.12 → **Xem bảng đối soát** | Mỗi mã một dòng; mỗi phép so có ba cột HDCT / BC / Chênh lệch; ô xanh có ✓, đỏ có ✗, xám có ?. Có dòng "Đơn lệch (có ít nhất một ✗): … / … mã". Ghi lại số | ☐ Đạt ☐ Không · Đơn lệch: ___ / ___ |
| M2 | Lọc chỉ đơn lệch | Bấm **Chỉ đơn lệch** | Số dòng còn lại bằng số đơn lệch ở M1; dòng nào cũng có ít nhất một ✗ | ☐ Đạt ☐ Không |
| M3 | Lọc theo phép so | Chọn ô **Phép so** → một phép so (ví dụ `tong_don`), vẫn bật Chỉ đơn lệch | Chỉ còn cột của phép so đó; mọi dòng có ✗ ở phép so đó. Ghi lại số cho từng phép so | ☐ Đạt ☐ Không · ___: ___ · ___: ___ |
| M4 | Lọc chỉ có ở một tệp | Tắt hai lọc trên → bấm **Chỉ có ở một tệp** | Cột "Có ở" là "Chỉ HDCT" hoặc "Chỉ BC"; số "Chỉ BC" so với số đã ghi (8) | ☐ Đạt ☐ Không · Chỉ HDCT: ___ · Chỉ BC: ___ |
| M5 | Lọc mã trùng | Tắt lọc trên → bấm **Mã trùng** | Chỉ còn dòng có nhãn "mã lặp" (nếu bộ đối soát so từng dòng). Ghi lại số; nếu 0 thì ghi "không có trường hợp" | ☐ Đạt ☐ Không · ___ |
| M6 | Bấm dòng → dòng nguồn | Bấm một dòng có ✗ | Hiện hai dòng: "HDCT: HOA DON NGAY 3.12.26.xlsx · trang … · dòng …" và "BC: … · dòng …". Mở tệp Excel, đối chiếu: đúng mã ở đúng dòng | ☐ Đạt ☐ Không |
| M7 | Phép so chữ (nếu bộ có) | Bộ có phép so chữ, bật cả hai tùy chọn → Xem bảng | Ô Chênh lệch của phép so chữ chỉ có ký hiệu, không có số. Đếm ✓ / ✗ / ? của phép so chữ so với số đã ghi (69 / 230 / 10) | ☐ Đạt ☐ Không · ✓ ___ · ✗ ___ · ? ___ |
| M8 | Xem trước Kiểm tra | Mở cấu hình bước Kiểm tra (ví dụ "Đơn lệch giữa HDCT và BC") → chọn tệp → **Xem kết quả** | Mỗi đơn một dòng; cột Kết quả có ✓ / ✗ / ?; cột "Luật không đạt" có câu thông báo trung tính; bấm dòng thấy tệp, trang, dòng nguồn hai bên. Ghi lại số đơn cần kiểm tra | ☐ Đạt ☐ Không · ___ |
| M9 | Chạy quy trình mẫu và xem kết quả lần chạy | **Chạy v1…** với hai tệp 3.12, ngày 03/12/2026 → chọn lần chạy vừa xong | Có mục "Bảng kết quả theo đơn": dòng "Đơn lệch …" bằng số ở M1 (cùng tệp, cùng cấu hình); bộ lọc và bấm dòng làm được như M2–M6 | ☐ Đạt ☐ Không · Đơn lệch: ___ |
| M10 | Kiểm tra theo đơn trong lần chạy | Cùng lần chạy ở M9 → bảng "Kiểm tra: đơn cần kiểm tra" | Một đơn bị nhiều bước Kiểm tra báo chỉ là **một** dòng, liệt kê mọi lý do; số dòng ≤ tổng số kết quả của các bước Kiểm tra trong danh sách bên dưới. Ghi lại số | ☐ Đạt ☐ Không · ___ |
| M11 | Mở lại app | Đóng hẳn app → mở lại → chọn lại lần chạy ở M9 | Bảng kết quả vẫn y như trước (đọc từ cơ sở dữ liệu, không đọc lại tệp Excel); đổi tên / xóa tệp Excel trước khi mở lại vẫn thấy | ☐ Đạt ☐ Không |
| M12 | Lần chạy cũ | Chọn một lần chạy làm **trước** bản cập nhật này | Không có bảng đối soát (lần chạy cũ không lưu); danh sách kết quả bên dưới vẫn như cũ, không báo lỗi | ☐ Đạt ☐ Không |
| M13 | Không chỉ dựa vào màu | Xem bảng ở chế độ xám (Windows: Cài đặt → Trợ năng → Bộ lọc màu → Thang độ xám) | Vẫn phân biệt được khớp / lệch / chưa đủ dữ liệu nhờ ✓ / ✗ / ? | ☐ Đạt ☐ Không |

Ghi chú khi báo lỗi: chụp màn hình, ghi số bước (M1…), phiên bản quy trình và phiên bản bộ đối soát / bộ tiêu chí, thao tác cuối; **không** gửi tệp Excel thật hay tên / số điện thoại khách hàng, che mã đơn nếu cần.
