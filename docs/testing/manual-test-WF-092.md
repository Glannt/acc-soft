# Kiểm thử tay — WF-092 (đối soát: cột khóa mọi kiểu, phép so chữ)

Ngày soạn: 07/12/2026 · Task: WF-092 · CR-004 §4.4 (D-1)

## Phần đã tự động (không cần làm tay)

Playwright, chạy trên **bản xem trước trình duyệt** (dữ liệu mẫu trong bộ nhớ, bảng đối soát là số giả lập). Lệnh: `npm --prefix apps/desktop run test:e2e`. Tệp: `apps/desktop/e2e/reconcile-keys.e2e.ts`.

| # | Đã kiểm tra tự động |
|---|---|
| A1 | Cài đặt → Cấu hình đối soát, HDCT (theo đơn) ↔ BC: danh sách cột khóa có **Tiền mặt**; chọn Tiền mặt ↔ Thực thu làm khóa được, không còn báo thiếu khóa |
| A2 | Nút **Thêm phép so chữ**: một cột mỗi bên, chỉ cột Chữ / Mã (không có Tiền mặt), không có dấu ± và không có "Ô trống tính là 0"; có hai lựa chọn "Bỏ khoảng trắng hai đầu" (mặc định bật) và "Không phân biệt hoa thường" |
| A3 | Đổi lựa chọn hoa thường làm đổi kết quả xem trước; lưu được; mở lại cấu hình vẫn là phép so chữ với đúng lựa chọn |

Lõi (Rust): `crates/audit-core/tests/reconcile_keys_test.rs` (khóa tiền `125000` / `125000.0` ghép được, khóa chữ như cũ, phép so chữ đúng / sai / chưa biết theo từng lựa chọn, định nghĩa cũ cho kết quả như trước WF-092). Vitest: `apps/desktop/src/lib/reconcileSet.test.ts`.

## Phần cần làm tay (trên app desktop, dữ liệu thật)

Chuẩn bị: mở app desktop (`npm --prefix apps/desktop run tauri dev`). Hai tệp mẫu: `HOA DON NGAY 3.12.26.xlsx` (HDCT) và `BAO CAO CUOI NGAY 3.12.26.xls` (BC). HDCT đã khai báo cột, nhóm theo Mã hóa đơn, có cột tính **Nhãn phương thức** từ Tiền mặt / Thẻ / Ví / Chuyển khoản (WF-089). BC dùng mẫu "Báo cáo cuối ngày KiotViet" (có cột Nhóm thanh toán).

Số đã kiểm tra trên mẫu 3.12 (CR-004 §2): 301 hóa đơn; 170 / 301 hóa đơn có Tiền mặt khác 0; báo cáo có các nhóm thanh toán Khác, TM, CK, Ví; 303 dòng chứng từ HD cho 301 mã.

| # | Việc làm (todo) | Đầu vào | Mong đợi | Kết quả |
|---|---|---|---|---|
| M1 | Tiền mặt có trong danh sách khóa | Mở Cấu hình đối soát của bước Đối soát (HDCT ↔ BC) → mở ô "Cột khóa HDCT" | Thấy mọi cột của bảng HDCT, có **Tiền mặt**, Thẻ, Ví, Chuyển khoản, cột tính | ☐ Đạt ☐ Không |
| M2 | Cấu hình cũ không đổi kết quả | Trước khi sửa gì: chọn cấu hình đối soát đã lưu trước WF-092 → chọn hai tệp mẫu → **Xem bảng đối soát**. So với số đã ghi ở lần chạy / xem trước cũ (nếu có) | Số Full / Partial / No Match / Không đủ dữ liệu và số dòng trống khóa giống hệt lần trước. Nếu chưa có số cũ: ghi lại số | ☐ Đạt ☐ Không · Số: |
| M3 | Phép so chữ: nhóm thanh toán ↔ nhãn phương thức | Cấu hình mới: khóa Mã hóa đơn ↔ Mã chứng từ; HDCT "So từng dòng" (bảng theo đơn), BC "Cộng các dòng theo mã"; **Thêm phép so chữ**: Nhãn phương thức = Nhóm thanh toán; bật cả hai lựa chọn → Xem bảng đối soát | Ghi lại số mã có ở cả hai bên (CR-004 §2: HDCT có 301 hóa đơn, BC có 301 mã HD). Cột phép so chữ hiện chữ hai bên, cột Chênh lệch để "—". Ghi lại số đúng / sai / chưa biết | ☐ Đạt ☐ Không · Số: |
| M4 | Không bao giờ đoán | Trong bảng ở M3, tìm các dòng "chưa biết" | Mỗi dòng chưa biết có một bên trống, "không hợp lệ", hoặc mã chỉ có ở một bên — không có dòng nào bị coi là bằng nhau khi thiếu dữ liệu. Nhãn hai bên viết khác nhau (vd. tên cột Tiền mặt so với chữ "TM" của báo cáo) cho kết quả **Khác**: đó là đúng theo cấu hình "Trái = Phải", không phải lỗi app | ☐ Đạt ☐ Không |
| M5 | Lựa chọn hoa thường / khoảng trắng | Ở M3: tắt "Không phân biệt hoa thường" → Xem lại; rồi tắt thêm "Bỏ khoảng trắng hai đầu" → Xem lại | Số "đúng" không tăng khi tắt bớt lựa chọn. Ghi lại ba bộ số | ☐ Đạt ☐ Không · Số: |
| M6 | Tiền mặt làm khóa | Cấu hình mới: khóa Tiền mặt (HDCT, bảng theo đơn) ↔ Thực thu (BC); hai bên "Cộng các dòng theo mã"; một phép so tiền bất kỳ → Xem bảng đối soát | Lưu và xem được, không còn lỗi "Cột khóa cần kiểu chữ hoặc mã". Cột Mã hiện số (vd. 125000), không hiện dạng "125000.0". Ghi lại số mã và số dòng trống / không hợp lệ ở cột khóa | ☐ Đạt ☐ Không · Số: |
| M7 | Lưu và mở lại | Lưu cấu hình ở M3 → đóng → mở lại cấu hình đó | Vẫn là "Phép so chữ", đúng hai cột, đúng hai lựa chọn; phiên bản mới v+1 | ☐ Đạt ☐ Không |
| M8 | Bước Kiểm tra đọc bảng đối soát | Một bước Kiểm tra đọc bảng đối soát ở M3 → mở danh sách cột | Có “{mã} · trái”, “{mã} · phải”, “{mã} · kết quả” của phép so chữ, **không** có “{mã} · chênh lệch” | ☐ Đạt ☐ Không |

Ghi chú khi báo lỗi: chụp màn hình, ghi số bước (M1…), tên và phiên bản cấu hình, thao tác cuối; **không** gửi tệp Excel thật hay tên / số điện thoại khách hàng.
