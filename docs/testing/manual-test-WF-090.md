# Kiểm thử tay — WF-090 (nhóm cột, tiêu chí theo nhóm cột)

Ngày soạn: 07/12/2026 · Task: WF-090 · Thiết kế: CR-004 §4.5 (D-5)

## Phần đã tự động (không cần làm tay)

Lõi Rust (fixture tổng hợp, không dùng dữ liệu thật). Lệnh: `cargo test --workspace`. Tệp: `crates/audit-core/tests/criteria_test.rs` (phần WF-090), `crates/import-engine/tests/source_table_test.rs`.

| # | Đã kiểm tra tự động |
|---|---|
| A1 | Bảng chân trị "có giá trị" / "để trống" của nhóm: không cột nào có giá trị → Sai / Đúng; một cột có số khác 0 → Đúng / Sai; số 0 tính là không có giá trị; chỉ có ô không hợp lệ → Chưa biết / Chưa biết; một ô không hợp lệ + một cột có giá trị → Đúng / Sai |
| A2 | Tiêu chí nhóm kết hợp với VÀ / HOẶC / KHÔNG như tiêu chí cột (ví dụ luật R1: SALE VÀ nhóm "Giảm giá sản phẩm" có giá trị) |
| A3 | Xét theo nhóm (Mã hóa đơn): nhóm gồm cột theo dòng cần "có dòng nào / mọi dòng"; nhóm gồm cột giá trị của nhóm đọc một lần; nhóm trộn hai loại bị từ chối (`CRITERION_GROUP_MIXED_GRAIN`) |
| A4 | Từ chối có mã ổn định: nhóm có cột không tồn tại (`SCHEMA_COLUMN_GROUP_COLUMN_UNKNOWN`), trùng tên (`SCHEMA_COLUMN_GROUP_NAME_DUPLICATE`, không phân biệt hoa thường / khoảng trắng), tên trống (`SCHEMA_COLUMN_GROUP_NAME_INVALID`), tên trùng khóa cột (`SCHEMA_COLUMN_GROUP_NAME_CLASHES_KEY`), nhóm rỗng (`SCHEMA_COLUMN_GROUP_EMPTY`), quá 20 nhóm / quá 20 cột / một cột chọn hai lần; phép thử khác "có giá trị" / "trống" trên nhóm (`CRITERION_TEST_NOT_FOR_GROUP`); nhóm không có trong lược đồ (`CRITERION_GROUP_UNKNOWN`); nhóm có cột không nằm trong bảng đang đọc, ví dụ nhóm cột dòng hàng trên bảng theo đơn (`CRITERION_GROUP_NOT_IN_TABLE`) |
| A5 | Khai báo cột cũ (không có `column_groups`) và bộ tiêu chí cũ (không có `group`) đọc và lưu lại y như cũ (cùng SHA-256); bộ tiêu chí cũ cho cùng kết quả dù lược đồ có nhóm cột |

Giao diện: Vitest `apps/desktop/src/lib/columnGroups.test.ts`; Playwright trên **bản xem trước trình duyệt** (`npm --prefix apps/desktop run test:e2e`, tệp `apps/desktop/e2e/column-groups.e2e.ts`):

| # | Đã kiểm tra tự động |
|---|---|
| A6 | Modal Tệp Excel: thêm nhóm, đặt tên, tích cột, bỏ nhóm; nhóm rỗng, trùng tên, cột của nhóm bị bỏ "Dùng" thì không lưu được; lưu → mở lại thấy đúng |
| A7 | Kiểm tra (Cài đặt → Bộ tiêu chí kiểm tra): nhóm hiện trong danh sách cột với nhãn "Nhóm cột: …"; chọn nhóm chỉ còn "có giá trị" / "để trống"; chọn lại cột thì có lại các phép thử của cột; lưu được bộ tiêu chí dùng nhóm |

## Phần cần làm tay (trên app desktop, dữ liệu thật)

Chuẩn bị: mở app desktop (`npm --prefix apps/desktop run tauri dev`). Có tệp `HOA DON NGAY 3.12.26.xlsx`. Một quy trình có bước Tệp Excel (HDCT) nối vào bước Kiểm tra. Số mong đợi lấy từ CR-004 §2; chỗ CR-004 chưa đếm thì ghi "ghi lại số".

| # | Việc làm (todo) | Đầu vào | Mong đợi | Kết quả |
|---|---|---|---|---|
| M1 | Khai báo nhóm cột | Modal Tệp Excel của HDCT → Chọn tệp HDCT 3.12 → dùng Mã hóa đơn (Nhóm theo), Tên hàng, Giảm giá %, Giảm giá, Giảm giá hóa đơn ("Giá trị của nhóm") → phần **Nhóm cột**: "Thêm nhóm cột" → tên "Giảm giá sản phẩm", tích Giảm giá % và Giảm giá → "Thêm nhóm cột" → tên "Giảm giá hóa đơn", tích Giảm giá hóa đơn → Lưu | Lưu được, thông báo "Đã lưu khai báo cột … vN" | ☐ Đạt ☐ Không |
| M2 | Lỗi khai báo nhóm | Mở lại M1 → thêm nhóm tên "giảm giá  SẢN PHẨM"; rồi bỏ nhóm đó, bỏ "Dùng" ở cột Giảm giá % | Nút Lưu bị khóa, cuối modal ghi "Tên nhóm cột … bị trùng." rồi "… không còn được dùng."; trả lại như M1 thì lưu được | ☐ Đạt ☐ Không |
| M3 | Nhóm có giá trị, theo dòng | Modal Kiểm tra (bảng theo dòng hàng, Từng dòng) → c1: cột "Nhóm cột: Giảm giá sản phẩm", phép thử "có giá trị"; biểu thức `c1` → chọn tệp mẫu → Xem kết quả | Số dòng "Đúng" của c1 ≥ 43 (CR-004 §2: 43 dòng có Giảm giá %, cả 43 đều có số ở cột Giảm giá). Ghi lại số dòng Đúng / Sai / Chưa biết. Nếu > 43: có dòng chỉ có Giảm giá, ghi lại số | ☐ Đạt ☐ Không · Số: |
| M4 | "Để trống" là phủ định | Như M3, đổi phép thử thành "để trống" → Xem kết quả | Số dòng Đúng của M4 = số dòng Sai của M3; số Chưa biết bằng nhau | ☐ Đạt ☐ Không |
| M5 | Chỉ hai phép thử cho nhóm | Ở M3, mở ô "Phép thử" | Chỉ có "có giá trị" và "để trống" | ☐ Đạt ☐ Không |
| M6 | Luật R1 (CR-004 D-6) | c1: Tên hàng "có từ khóa" SALE; c2: nhóm Giảm giá sản phẩm "có giá trị"; biểu thức `c1 VÀ c2`; câu thông báo "Sản phẩm SALE có giảm giá trên sản phẩm" → Xem kết quả | 0 dòng biểu thức đúng (CR-004 §2: 103 dòng tên có SALE, không dòng nào có giảm giá) | ☐ Đạt ☐ Không |
| M7 | Luật R3 theo dòng | c1: Tên hàng "có từ khóa" SALE; c2: nhóm Giảm giá sản phẩm "có giá trị"; c3: nhóm Giảm giá hóa đơn "có giá trị"; biểu thức `KHÔNG c1 VÀ c2 VÀ c3` → Xem kết quả | 0 dòng biểu thức đúng (CR-004 §2: không hóa đơn nào vừa giảm dòng vừa giảm hóa đơn). Ghi lại số "Không đủ dữ liệu" | ☐ Đạt ☐ Không · Số: |
| M8 | Theo nhóm Mã hóa đơn | Cấp độ "Theo nhóm", nhóm theo Mã hóa đơn → c1: nhóm Giảm giá sản phẩm, "có dòng nào", "có giá trị" → Xem kết quả | Có ô "Trong nhóm" cho c1; ghi lại số đơn Đúng. Nhóm Giảm giá hóa đơn không có ô "Trong nhóm" | ☐ Đạt ☐ Không · Số: |
| M9 | Bảng theo đơn | Chọn "Bảng theo đơn" trong modal Kiểm tra → mở danh sách cột của tiêu chí | Có "Nhóm cột: Giảm giá hóa đơn", **không** có "Nhóm cột: Giảm giá sản phẩm" (cột dòng hàng không có trong bảng theo đơn) | ☐ Đạt ☐ Không |
| M10 | Bộ tiêu chí cũ không đổi | Mở một bộ tiêu chí đã lưu trước WF-090 → Xem kết quả với tệp mẫu | Cùng số Đúng / Sai / Chưa biết như trước khi cập nhật (ghi lại số trước và sau) | ☐ Đạt ☐ Không · Số: |
| M11 | Đổi tên nhóm đang được dùng | Đổi tên nhóm "Giảm giá sản phẩm" ở M1 thành "Giảm giá dòng" → Lưu → mở lại bộ tiêu chí M6 → Xem kết quả | Không chạy ngầm: báo nhóm "Giảm giá sản phẩm" không có (tiêu chí tham chiếu nhóm theo tên). Chọn lại nhóm mới rồi lưu bộ tiêu chí | ☐ Đạt ☐ Không |
| M12 | Không có giá trị ô trong log | Sau M3–M10, mở log của app | Log chỉ có số đếm / mã lỗi; không có tên hàng, mã hóa đơn, số tiền | ☐ Đạt ☐ Không |

Ghi chú khi báo lỗi: chụp màn hình (che tên / số điện thoại khách hàng), ghi số bước (M1…), phiên bản khai báo; **không** gửi tệp Excel thật.
