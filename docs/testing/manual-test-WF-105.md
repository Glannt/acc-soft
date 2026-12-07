# Kiểm thử tay — WF-105 (CR-008 phần B: kiểm tra theo mã nhân viên)

Ngày soạn: 07/12/2026 · Task: WF-105 · Đặc tả: `docs/change-requests/CR-008-missing-orders-and-order-type.md` §4.4

## Phần đã tự động (không cần làm tay)

Playwright, chạy trên **bản xem trước trình duyệt** (dữ liệu mẫu trong bộ nhớ, kết quả xem trước là kết quả giả). Lệnh: `npm --prefix apps/desktop run test:e2e`. Tệp: `apps/desktop/e2e/staff-prefix-check.e2e.ts`.

| # | Đã kiểm tra tự động |
|---|---|
| A1 | Modal Kiểm tra có lựa chọn "Kiểm tra theo mã nhân viên"; chọn rồi thì phần Tiêu chí / Kết hợp / Luật ẩn, hiện "Cột nhân viên" và bảng mẫu |
| A2 | Chọn cột Nhân viên; thêm 3 dòng; dòng 1 `DT-` (Ghi nợ ≠ 0, Thực thu = 0, Cảnh báo), dòng 2 `DN-` (Thực thu ≠ 0, Ghi nợ = 0, Lỗi) bằng ô chọn của app |
| A3 | Hai cột giống nhau → báo "hai cột cần khác nhau"; mẫu `dt-hn` chồng với `DT-` → báo chồng mẫu; bỏ dòng 3 → còn 2 dòng, giữ nguyên giá trị |
| A4 | Checkbox "Đơn không khớp mẫu nào → báo 'Chưa xác định loại'" mặc định bật, mức Thông tin; đổi được sang Cảnh báo; tắt thì ô mức độ ẩn |
| A5 | Xem kết quả có cột "Luật m1", "Luật chua_xac_dinh"; lưu phiên bản mới; mở lại thấy vẫn là bảng mẫu, đủ 2 dòng |

Lõi (Rust) có test: `crates/audit-core/tests/staff_prefix_test.rs` (DT- / DN- đạt và không đạt từng phía, không phân biệt hoa thường và khoảng trắng đầu, không khớp mẫu khi bật / tắt báo, ô Nhân viên trống, ô tiền không hợp lệ → không đủ dữ liệu, ô trống, mọi mã lỗi kiểm tra, lưu dạng bảng, bộ cũ không đổi, chạy Tệp Excel (báo cáo cuối ngày) → Kiểm tra → Lưu rồi đọc lại). Test bỏ qua chỉ in số trên mẫu 3.12: `cargo test -p audit-core --test staff_prefix_test -- --ignored --nocapture` (kết quả lúc soạn: 311 chứng từ, cả 311 "Chưa xác định loại", 0 không đạt, 0 không đủ dữ liệu — chưa phải số được duyệt).

## Quy tắc đang làm (để đối chiếu)

- Khớp mẫu: giá trị cột nhân viên, bỏ khoảng trắng hai đầu, **bắt đầu bằng** mẫu, không phân biệt hoa thường. Hai mẫu không được chồng nhau (ví dụ `DT-` và `DT-HN` bị từ chối), nên mỗi đơn khớp nhiều nhất một dòng.
- Đạt: cột "phải khác 0" khác 0 **và** cột "phải bằng 0" bằng 0.
- Ô "phải khác 0" để trống → không đạt. Ô "phải bằng 0" để trống → không đủ dữ liệu. Ô tiền không hợp lệ → không đủ dữ liệu, trừ khi vế còn lại đã sai chắc chắn (khi đó là không đạt).
- Ô nhân viên trống → không khớp mẫu nào.

## Phần cần làm tay (trên app desktop, dữ liệu thật)

Chuẩn bị: mở app desktop (`npm --prefix apps/desktop run tauri dev`). Có tệp **BAO CAO CUOI NGAY 3.12.26.xls** và một khai báo cột "Báo cáo cuối ngày" (đọc kiểu Báo cáo cuối ngày KiotViet). Có một quy trình Bấm chạy → Tệp Excel (báo cáo cuối ngày) → Kiểm tra → Gộp kết quả → Lưu lần đối soát.

Dữ liệu 3.12 **chưa có mã DT- / DN-** ở cột Nhân viên (chủ dự án 07/12/2026). Vì vậy các bước M5–M8 dùng **một bản sao** của tệp đã sửa tay; không sửa tệp gốc. Tạo bản sao: mở tệp trong Excel → Lưu thành `BAO CAO 3.12 - THU MA.xlsx` → ở cột **Nhân viên** (cột D), chọn 4 dòng hóa đơn (mã bắt đầu bằng HD) và ghi lại số dòng Excel, rồi sửa:

| Dòng sửa | Nhân viên (gõ vào) | Thực thu (cột U) | Ghi nợ (cột V) | Mong đợi |
|---|---|---|---|---|
| D1 | `DT-01` | 0 | để nguyên nếu > 0, nếu = 0 thì gõ 100000 | Đạt (không có kết quả) |
| D2 | `DT-02` | gõ 50000 | gõ 100000 | Không đạt, mức của dòng DT-: "Nhân viên mã DT-: Ghi nợ cần khác 0 và Thực thu cần bằng 0 — cần kiểm tra" |
| D3 | `dn-03` (chữ thường) | để nguyên nếu > 0, nếu = 0 thì gõ 100000 | 0 | Đạt (không phân biệt hoa thường) |
| D4 | `DN-04` | 0 | 0 | Không đạt, mức của dòng DN-: "Nhân viên mã DN-: Thực thu cần khác 0 và Ghi nợ cần bằng 0 — cần kiểm tra" |

Chưa có con số nào được duyệt cho mẫu 3.12: các ô "ghi lại số" là để ghi, không phải để so với một số đúng.

| # | Việc làm (todo) | Đầu vào | Mong đợi | Kết quả |
|---|---|---|---|---|
| M1 | Mở chế độ bảng mẫu | Mở cấu hình bước Kiểm tra → chọn "Kiểm tra theo mã nhân viên" | Hiện "Cột nhân viên", nút "+ Thêm dòng", checkbox "Đơn không khớp mẫu nào → báo 'Chưa xác định loại'" (bật, Thông tin); phần Tiêu chí / Kết hợp / Luật ẩn | ☐ Đạt ☐ Không |
| M2 | Nhập bảng | Cột nhân viên = Nhân viên; dòng 1: `DT-`, phải khác 0 = Ghi nợ, phải bằng 0 = Thực thu, Cảnh báo; dòng 2: `DN-`, Thực thu, Ghi nợ, Lỗi; đặt tên, câu thông báo để mặc định | Chân modal ghi "Mỗi lần lưu là một phiên bản mới."; thử gõ thêm dòng `dt-x` → báo chồng mẫu, bỏ dòng đó → hết báo | ☐ Đạt ☐ Không |
| M3 | Xem trước trên tệp gốc | Chọn tệp mẫu **BAO CAO CUOI NGAY 3.12.26.xls** → **Xem kết quả** | Mọi dòng là "Chưa xác định loại" mức Thông tin (dữ liệu chưa có mã). Ghi lại số dòng | ☐ Đạt ☐ Không · Số dòng: ___ |
| M4 | Tắt báo không khớp | Bỏ chọn checkbox → Xem kết quả | Không còn dòng "Chưa xác định loại"; mọi dòng "Không báo" | ☐ Đạt ☐ Không |
| M5 | Xem trước trên bản sao | Bật lại checkbox → chọn tệp `BAO CAO 3.12 - THU MA.xlsx` → Xem kết quả | D1, D3: không báo; D2: Cảnh báo, câu DT-; D4: Lỗi, câu DN-; các dòng còn lại: "Chưa xác định loại" | ☐ Đạt ☐ Không |
| M6 | Lưu và chạy | **Lưu phiên bản mới** → ghim bước Kiểm tra vào phiên bản này → **Chạy vN…** với bản sao, ngày 03/12/2026 | Chạy xong; kết quả lần chạy có 2 kết quả không đạt (D2, D4) + các kết quả "Chưa xác định loại". Ghi lại số | ☐ Đạt ☐ Không · Lỗi: ___ · Cảnh báo: ___ · Thông tin: ___ |
| M7 | Nguồn đúng dòng | Mở kết quả của D2 | Nguồn: tên tệp bản sao, sheet, đúng số dòng Excel đã ghi ở D2; câu trung tính, không có "gian lận" | ☐ Đạt ☐ Không |
| M8 | Không đủ dữ liệu | Trên bản sao, xóa trắng ô Thực thu của D1 → lưu tệp → chạy lại | D1 thành "Không đủ dữ liệu" (mức của ô "Không đủ dữ liệu", mặc định Thông tin), không phải Đạt | ☐ Đạt ☐ Không |
| M9 | Mở lại là bảng | Đóng rồi mở lại cấu hình bước Kiểm tra | Vẫn ở chế độ "Kiểm tra theo mã nhân viên", đủ 2 dòng, đúng cột và mức độ | ☐ Đạt ☐ Không |
| M10 | Bộ cũ không đổi | Chạy một quy trình có bộ tiêu chí tạo trước WF-105 | Kết quả như trước khi cập nhật | ☐ Đạt ☐ Không |

Ghi chú khi báo lỗi: chụp màn hình, ghi số bước (M1…), phiên bản quy trình và phiên bản bộ tiêu chí, thao tác cuối; **không** gửi tệp Excel thật, che tên nhân viên / khách hàng trong ảnh chụp.
