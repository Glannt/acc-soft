# Kiểm thử tay — WF-089 (cột tính theo đơn, bảng theo đơn)

Ngày soạn: 07/12/2026 · Task: WF-089 · Thiết kế: CR-004 §4.3 (D-2, P-3)

## Phần đã tự động (không cần làm tay)

Lõi Rust (fixture tổng hợp, không dùng dữ liệu thật). Lệnh: `cargo test --workspace`. Tệp: `crates/audit-core/tests/order_table_test.rs`, `crates/audit-core/tests/user_steps_test.rs`.

| # | Đã kiểm tra tự động |
|---|---|
| A1 | Tổng theo đơn = Σ Thành tiền ± cột giá trị của nhóm (lấy một lần mỗi mã), đúng số nguyên VND; Số lượng cộng đúng số thập phân |
| A2 | Giá trị của nhóm khác nhau giữa các dòng cùng mã → cột tính "không đủ dữ liệu" (`GROUP_VALUE_MISMATCH`), bảng theo đơn có ghi chú `COMPUTED_VALUE_UNKNOWN` |
| A3 | Ô trống: tổng chưa biết, trừ khi chọn "Ô trống tính là 0" |
| A4 | Nhãn phương thức: một cột khác 0 → tên cột; nhiều cột → "Nhiều phương thức"; không cột nào → "Không có thanh toán"; ô không hợp lệ hoặc giá trị khác nhau giữa các dòng → không đủ dữ liệu |
| A5 | Cột tính khi chưa có cột nhóm bị từ chối (`SCHEMA_COMPUTED_WITHOUT_GROUP`); chọn sai cột bị từ chối (`SCHEMA_COMPUTED_SUM_COLUMN_INVALID`, `SCHEMA_COMPUTED_TERM_INVALID`, `SCHEMA_COMPUTED_LABEL_COLUMNS_INVALID`); bảng theo đơn của tệp không có cột nhóm → `TABLE_ORDER_UNAVAILABLE` |
| A6 | Khai báo cũ (không có `computed_columns`) đọc và lưu lại y như cũ; cấu hình đối soát cũ (không có `left_table` / `right_table`) vẫn đọc bảng theo dòng |
| A7 | Bảng theo đơn: mỗi mã một dòng, giữ mọi dòng nguồn của mã; đối soát và kiểm tra trên bảng theo đơn trỏ về đủ các dòng đó (cả khi chạy quy trình) |
| A8 | Chạy tay trên mẫu 3.12 (`--ignored`, chỉ in số đếm): 301 đơn, Σ Thành tiền = Tổng tiền hàng 301 / 301, 2 "Nhiều phương thức", 61 "Không có thanh toán", 0 đơn chưa đủ dữ liệu |

Giao diện: Vitest `apps/desktop/src/lib/computedColumns.test.ts`; Playwright trên **bản xem trước trình duyệt** (`npm --prefix apps/desktop run test:e2e`, tệp `apps/desktop/e2e/source-computed-columns.e2e.ts`):

| # | Đã kiểm tra tự động |
|---|---|
| A9 | Chưa chọn cột "Nhóm theo" thì nút thêm cột tính bị khóa, có dòng hướng dẫn |
| A10 | Thêm "Tổng theo đơn" (Σ Thành tiền − Giảm giá hóa đơn), thêm "Nhãn phương thức" (bỏ chọn một cột), thêm rồi bỏ một cột tính; bỏ chọn cột nhóm thì không lưu được; lưu → mở lại thấy đúng; bỏ hết cột tính rồi lưu được |

## Phần cần làm tay (trên app desktop, dữ liệu thật)

Chuẩn bị: mở app desktop (`npm --prefix apps/desktop run tauri dev`). Có tệp `HOA DON NGAY 3.12.26.xlsx` và `BAO CAO CUOI NGAY 3.12.26.xls`. Một quy trình có bước Tệp Excel (HDCT), Tệp Excel (báo cáo cuối ngày), Đối soát, Kiểm tra, Lưu lần đối soát.

| # | Việc làm (todo) | Đầu vào | Mong đợi | Kết quả |
|---|---|---|---|---|
| M1 | Khai báo cột tính | Modal Tệp Excel của HDCT → Chọn tệp HDCT 3.12 → dùng Mã hóa đơn (Nhóm theo), Thành tiền, Tổng tiền hàng, Tiền mặt, Thẻ, Ví, Chuyển khoản (4 cột tiền + Tổng tiền hàng đánh dấu "Giá trị của nhóm") → "Thêm tổng theo đơn" (Tổng của Thành tiền) → "Thêm nhãn phương thức" (4 cột tiền) → Lưu | Lưu được, thông báo "Đã lưu khai báo cột … vN" | ☐ Đạt ☐ Không |
| M2 | Lỗi khi không có cột nhóm | Mở lại khai báo M1 → bỏ "Nhóm theo" ở Mã hóa đơn | Nút Lưu bị khóa, cuối modal ghi "Cột tính theo đơn cần chọn cột nhóm." | ☐ Đạt ☐ Không |
| M3 | Đối soát mặc định dùng bảng theo đơn | Modal Đối soát, cấu hình **mới**, bên HDCT | Bên HDCT chọn sẵn "Bảng theo đơn"; danh sách cột có "Tổng tiền đơn", "Phương thức thanh toán", không có "Thành tiền" | ☐ Đạt ☐ Không |
| M4 | Xem trước đối soát theo đơn | M3: khóa Mã hóa đơn ↔ Mã chứng từ, bên HDCT "So từng dòng", phép so Tổng tiền đơn ↔ Tổng tiền hàng (báo cáo) → chọn 2 tệp mẫu → Xem trước | 301 mã của HDCT, bên HDCT không mã nào báo "lặp"; Tổng tiền đơn khớp Tổng tiền hàng ở các mã có ở cả hai bên (CR-004 §2: 301 / 301). Nếu bên báo cáo chọn "So từng dòng", 2 mã lặp trong báo cáo (CR-004 §2, §7) hiện "Không đủ dữ liệu" — đúng, không gộp ngầm | ☐ Đạt ☐ Không |
| M5 | Cấu hình đối soát cũ không đổi | Mở một cấu hình đối soát đã lưu trước WF-089 | Bên HDCT hiện "Bảng theo dòng hàng"; xem trước cho cùng kết quả như trước | ☐ Đạt ☐ Không |
| M6 | Kiểm tra trên bảng theo đơn | Modal Kiểm tra nối với Tệp Excel HDCT → chọn "Bảng theo đơn" → tiêu chí: Phương thức thanh toán thuộc danh sách "Nhiều phương thức" → Xem trước | 2 đơn đạt tiêu chí (CR-004 §2) | ☐ Đạt ☐ Không |
| M7 | Truy vết dòng nguồn | Chạy quy trình với 2 tệp mẫu → mở một kết quả của đơn nhiều dòng (vd. đơn có nhiều dòng hàng) | Phần nguồn liệt kê **mọi** dòng Excel của mã đó, đúng tệp và trang tính | ☐ Đạt ☐ Không |
| M8 | Không có giá trị ô trong log | Sau M4–M7, mở log của app | Log chỉ có số đếm / mã lỗi; không có mã hóa đơn, số tiền, tên khách | ☐ Đạt ☐ Không |

## Bổ sung 07/12/2026: nhãn tùy chỉnh theo cột (Nhãn phương thức)

Tự động: `order_table_test.rs` (nhãn tùy chỉnh được xuất ra, cột không đặt nhãn giữ tên cột, định nghĩa cũ giữ nguyên SHA-256, các lỗi `SCHEMA_COMPUTED_LABEL_INVALID` / `_DUPLICATE` / `_RESERVED` / `_COLUMN_UNKNOWN`); Vitest `computedColumns.test.ts`; Playwright `source-computed-columns.e2e.ts` (gõ nhãn, nhãn trùng / nhãn cố định khóa nút Lưu, mở lại thấy nhãn). Chạy tay mẫu 3.12 (`--ignored`): nhóm thanh toán trong BC là TM, CK, Ví, Khác (không có Thẻ).

| # | Việc làm (todo) | Đầu vào | Mong đợi | Kết quả |
|---|---|---|---|---|
| M9 | Đặt nhãn cho từng cột tiền | Mở khai báo M1 → ở "Nhãn phương thức", ô "Nhãn" cạnh mỗi cột đã chọn: Tiền mặt = TM, Chuyển khoản = CK, Ví = Ví, Thẻ = Thẻ → Lưu | Ô trống hiện tên cột làm gợi ý; lưu được phiên bản mới | ☐ Đạt ☐ Không |
| M10 | Nhãn không hợp lệ bị chặn | Trong M9 gõ lần lượt: Thẻ = "tm"; Thẻ = "Nhiều phương thức" | Cuối modal báo "hai cột cùng ra nhãn" / "trùng kết quả cố định", nút Lưu bị khóa; xóa nhãn thì hết lỗi | ☐ Đạt ☐ Không |
| M11 | Chạy lại phép so chữ | Modal Đối soát: khóa Mã hóa đơn ↔ Mã chứng từ, phép so chữ Phương thức thanh toán ↔ Nhóm thanh toán (bỏ khoảng trắng, không phân biệt hoa thường) → 2 tệp mẫu 3.12 → Xem trước | Ghi lại số đúng / sai / chưa biết: đúng ___ sai ___ chưa biết ___ (chạy tay lõi ngày 07/12/2026: 238 / 61 / 10; trước khi đặt nhãn: 69 / 230 / 10). Các đơn "Khác" trong BC không có cột tương ứng — cần chủ dự án xem | ☐ Đạt ☐ Không |

Ghi chú khi báo lỗi: chụp màn hình (che tên / số điện thoại khách hàng), ghi số bước (M1…), phiên bản khai báo; **không** gửi tệp Excel thật.
