# Kiểm thử tay — WF-088 (bộ lọc "Chỉ giữ dòng" cho tệp tự khai báo)

Ngày soạn: 07/12/2026 · Task: WF-088 · CR-004 §4.2, P-2

## Phần đã tự động (không cần làm tay)

Playwright, chạy trên **bản xem trước trình duyệt** (dữ liệu mẫu trong bộ nhớ, không đọc được tệp Excel thật). Lệnh: `npm --prefix apps/desktop run test:e2e`. Tệp: `apps/desktop/e2e/row-filter.e2e.ts`.

| # | Đã kiểm tra tự động |
|---|---|
| A1 | Modal Tệp Excel có phần "Chỉ giữ dòng", mặc định tắt |
| A2 | Bật bộ lọc: chưa chọn cột hoặc chưa nhập tiền tố thì không lưu được, có dòng giải thích |
| A3 | Chọn cột, chọn "bắt đầu bằng" / "có giá trị"; đổi qua lại vẫn giữ tiền tố đã nhập |
| A4 | Lưu → mở lại thấy đúng bộ lọc; tắt → lưu phiên bản mới → mở lại thấy đang tắt |
| A5 | Báo cáo cuối ngày: đọc thử tệp liệt kê số dòng bị lọc kèm vị trí (số liệu mẫu); tắt lọc thì không còn dòng này |

Vitest: `apps/desktop/src/lib/rowFilter.test.ts` (bật / tắt, nháp ↔ định nghĩa, giữ bộ lọc của khai báo mẫu khi sửa).
Lõi (Rust): `crates/import-engine/tests/source_table_test.rs` (vị trí dòng bị lọc khớp số đếm, khai báo không có bộ lọc không đổi) và `crates/import-engine/tests/daily_preset_test.rs`.

## Phần cần làm tay (trên app desktop, dữ liệu thật)

Chuẩn bị: mở app desktop (`npm --prefix apps/desktop run tauri dev`). Một tệp Excel tự khai báo có dòng tổng hoặc dòng không phải chứng từ (ví dụ HDCT 3.12), và một báo cáo cuối ngày KiotViet. Chưa có số liệu được duyệt cho các tệp này: ở cột Kết quả, **ghi lại số** thấy được.

| # | Việc làm (todo) | Đầu vào | Mong đợi | Kết quả |
|---|---|---|---|---|
| M1 | Khai báo cũ không đổi | Mở một khai báo Tệp Excel đã lưu trước WF-088, không có bộ lọc → không sửa gì → bấm Lưu phiên bản mới | "Chỉ giữ dòng" đang tắt; app báo nội dung giống phiên bản cũ, không tạo phiên bản mới | ☐ Đạt ☐ Không |
| M2 | Bật lọc theo tiền tố | Tệp tự khai báo → bật "Chỉ giữ dòng" → cột Mã hóa đơn · "bắt đầu bằng" · `HD, CHHD` → Lưu phiên bản mới | Lưu được, có phiên bản mới; mở lại thấy đúng cột, điều kiện, tiền tố | ☐ Đạt ☐ Không |
| M3 | Số và vị trí dòng bị lọc khi chạy | Chạy quy trình dùng khai báo ở M2 với tệp thật → ở tệp đó bấm **Xem chi tiết** | Dòng đầu ghi "… dòng bị lọc"; có ghi chú "N dòng không thỏa điều kiện “Chỉ giữ dòng” … (dòng …)". Mở tệp trong Excel, kiểm vài vị trí đúng là dòng không bắt đầu bằng HD / CHHD | ☐ Đạt ☐ Không · Ghi lại số dòng bị lọc: |
| M4 | Số đếm khớp danh sách | Từ M3, so số "dòng bị lọc" ở dòng đầu với N trong ghi chú | Hai số bằng nhau; ghi chú không chứa giá trị ô (chỉ số dòng) | ☐ Đạt ☐ Không |
| M5 | Lọc "có giá trị" | Đổi điều kiện ở M2 thành "có giá trị" → lưu → chạy lại với cùng tệp | Dòng có ô cột lọc trống bị liệt kê; dòng có giá trị được giữ | ☐ Đạt ☐ Không · Ghi lại số: |
| M6 | Tắt lọc | Mở khai báo → bỏ tick "Chỉ giữ dòng" → lưu → chạy lại | Không còn ghi chú dòng bị lọc; số dòng đưa vào tăng đúng bằng số dòng bị lọc ở M3 (trừ dòng trống) | ☐ Đạt ☐ Không · Ghi lại số: |
| M7 | Báo cáo cuối ngày mẫu giữ bộ lọc | Mở khai báo "Báo cáo cuối ngày (hóa đơn)" có sẵn | "Chỉ giữ dòng" đang bật: Mã chứng từ · bắt đầu bằng · HD. Bấm Chọn tệp Excel… với báo cáo thật: có ghi chú dòng bị lọc kèm vị trí, bên cạnh các dòng tổng không đưa vào đối soát | ☐ Đạt ☐ Không · Ghi lại số: |
| M8 | Lần chạy cũ không đổi | Mở một lần chạy đã lưu trước WF-088 → xem kết quả | Kết quả như trước, không thêm ghi chú mới | ☐ Đạt ☐ Không |

Ghi chú khi báo lỗi: chụp màn hình, ghi số bước (M1…), phiên bản khai báo, thao tác cuối; **không** gửi tệp Excel thật hay tên / số điện thoại khách hàng.
