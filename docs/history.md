# Lịch sử quyết định — trạng thái đang có hiệu lực

Bản gộp CR-001…CR-037 và ADR-001…016, cập nhật 15/12/2026. Chỉ ghi điều **đang áp dụng**. Điều đã bị CR sau thay thì bỏ; CR bị thay toàn bộ chỉ còn ở bảng cuối. Mỗi gạch đầu dòng ghi nguồn trong ngoặc. Trạng thái `IN_REVIEW` = đã code, chờ chủ dự án thử tay; `PROPOSED` = chưa duyệt.

`spec.md`, `plan.md`, `tasks.md` được viết lại ngày 15/12/2026 theo tài liệu này và theo code. `business-rules.md` (ngữ nghĩa kế toán) không đổi. Các tệp CR / kế hoạch / test tay đã gộp vào đây thì đã xóa khỏi `docs/` (còn trong lịch sử git). CR mới: thêm tệp trong `docs/change-requests/`, khi duyệt và làm xong thì ghi vào mục tương ứng ở đây.

### Tài liệu còn giữ

| Tệp | Vì sao |
| --- | --- |
| `docs/adr/ADR-001…005, 011, 012, 015, 016` | Quyết định kiến trúc còn hiệu lực (§10) |
| `docs/change-requests/CR-020-…` | Hợp đồng giấy phép với repo `portal-kit` / PSH, Q-20.19…24 |
| `docs/change-requests/CR-031-…`, `CR-034-…`, `CR-037-…`, `CR-038-…` | Còn câu hỏi chưa trả lời |
| `docs/change-requests/off-direction/CR-013-…`, `CR-017-…` | Đề xuất ngoài MVP, để dành |
| `docs/workflow/workflow.schema.json` | Schema sơ đồ, test `validate_test.rs` đọc trực tiếp |
| `docs/operations/release.md` | Hướng dẫn phát hành |
| `docs/testing.md` | Quy ước test, fixture, golden |
| `docs/superpowers/plans/2026-12-14-cr-020-psh-launcher.md` | Kế hoạch LIC-008 đang làm |

## 0. Hướng đi chung

- App offline trên máy, người dùng tự dựng **quy trình** trên sơ đồ từ danh mục bước đóng; không có bước viết code, HTTP hay plugin (ADR-011, CR-002).
- Danh mục bước hiện có: `trigger.manual` (Bấm chạy), `source.excel` (Tệp Excel), `table.filter` (Lọc bảng), `table.group` (Gom nhóm), `table.totals` (Tính tổng), `reconcile.tables` (Đối soát), `check.criteria` (Kiểm tra). `flow.merge_findings` và `output.store_run` chỉ còn để mở sơ đồ cũ, chạy như bước đi qua (CR-005, CR-023, CR-027, CR-034).
- Phạm vi MVP: đối soát / kiểm tra dữ liệu **một tháng hoặc một năm nằm trong một tệp Excel cho mỗi nguồn**; không chọn kỳ, tệp có gì đối soát nấy; kỳ dương lịch (CR-018 Q-1, Q-2).
- Trong MVP còn: xuất Excel kết quả có chống formula injection (WF-052), tệp trả hàng (WF-060, WF-062) (CR-018 Q-7, Q-8).
- Không xử lý hủy / trả hàng xuyên kỳ trong MVP (CR-018 Q-5).
- Mọi phép tính tiền ở lõi Rust; UI chỉ hiển thị (ADR-001, ADR-002, ADR-003, CR-012).
- Kết quả là cảnh báo để người xem xác minh, ghi nhãn "Quy tắc do bạn tạo"; quy tắc người dùng tạo là cấu hình cá nhân, **không** phải quy tắc kế toán có kết quả mong đợi được kế toán duyệt (CR-002 Q-4, ADR-012).
- Bỏ duyệt định nghĩa và nhãn "Đang dùng": người dùng tự chịu trách nhiệm cấu hình (CR-003 Q-3, CR-005 Q-2). `AGENTS.md` §5.1 sửa theo quyết định này ngày 15/12/2026 (G-4 đóng).

## 1. Nguồn Excel và khai báo cột

- Bước Tệp Excel đọc tệp trực tiếp theo khai báo cột (`SOURCE_SCHEMA`), không nhập vào CSDL; không sửa workbook gốc (CR-011, ADR-012).
- Cách đọc: theo tên cột (`HEADER`), theo vị trí cột (`POSITION`), hoặc preset `KIOTVIET_DAILY_REPORT` cho báo cáo cuối ngày (ADR-012 §1, CR-002 Q-2).
- Mã ngắn (BC, HDCT, HDTH…) do người dùng tự đặt; app không tạo sẵn loại tệp nào (CR-002, ADR-012 §7).
- Chọn tệp thật, app tự dò dòng tiêu đề; không thấy thì liệt kê A, B, C… kèm tối đa 3 giá trị ví dụ chỉ để hiển thị, không lưu, không ghi log (CR-003 Q-1).
- Kiểu cột được **gợi ý** theo tên cột và tối đa 200 dòng đầu; chỉ gợi ý khi hai nguồn không mâu thuẫn; nhãn "Gợi ý" tới khi người dùng xác nhận (CR-003 Q-2).
- Kiểu cột: Chữ, Mã, Tiền, Số lượng, Phần trăm, Ngày giờ. Ô không đọc được là **không hợp lệ**, không phải 0, không phải trống (ADR-012 §1).
- Ô chọn tất cả ba trạng thái ở cột Dùng (CR-003).
- Bộ lọc dòng "Chỉ giữ dòng": thẻ có Đang bật / Đang tắt, nút Bật / Tắt bộ lọc, câu đọc được ("Chỉ giữ những dòng có [cột] [bắt đầu bằng / có giá trị] [HD, CHHD]"), nút "Thử trên tệp mẫu" báo số dòng bị bỏ và vị trí, không hiện giá trị ô. Lõi giữ hai dạng `PREFIX_IN`, `HAS_VALUE` (CR-004 P-2, CR-025 §2.1).
- Dòng bị lọc / dòng không đưa vào đối soát được liệt kê kèm vị trí và lý do, không bỏ âm thầm (CR-004 §4.1, §4.2).
- Khai báo tệp **không còn** "Nhóm theo", "Giá trị của nhóm", cột tính, nhóm cột; gom theo mã là việc của bước Gom nhóm (CR-027 §2.2).
- Báo cáo cuối ngày KiotViet: chỉ dòng chứng từ (HD…, TH…, CHHD…) vào bảng; dòng tổng, tiêu đề nhóm, tổng giảm giá liệt kê riêng (CR-004 §4.1).
- `payment_method` của một hóa đơn trong báo cáo cuối ngày = nhãn dòng tiêu đề gần nhất phía trên: `TM`, `CK`, `Ví`, `Thẻ`, `Khác`; dòng ngân hàng dưới CK cho `CK`. Không có tiêu đề → ô trống kèm `PAYMENT_GROUP_UNKNOWN`, không ghi `ALL`. Thêm cột `payment_group_row` (số dòng Excel của tiêu đề). `payment_group` giữ, cùng giá trị với `payment_method` (CR-028).
- Báo cáo cuối ngày ra nhiều bảng (CR-038, duyệt 15/12/2026): nhận mẫu "Mã chứng từ" và "Mã giao dịch" theo ô tiêu đề cột mã; bảng Chứng từ + bảng tổng do người dùng gom từ nhóm dòng (Tổng phần / Phương thức / Tài khoản × Hóa đơn / Trả hàng), tối đa 8 bảng; dòng 324 mặc định vào bảng Trả hàng (Q-38.1); dòng chỉ có nhãn bỏ khỏi bảng, ghi chú (Q-38.2); tài khoản con chung bảng với phương thức, cột Loại dòng (Q-38.3). Danh sách phương thức thanh toán (nhãn ở cột mã) do người dùng khai, mặc định TM, CK, Ví, Thẻ, Khác; lõi quét theo danh sách (CR-038 §3.6). Các bước có ô Bảng; trống = bảng Chứng từ, bảng đó tắt thì `TABLE_UNKNOWN` (không tự sang bảng tổng: cùng tên cột, khác dòng).
- Gửi quy trình cho tài khoản khác là gửi **bản sao độc lập**, không dùng chung, không cập nhật, không thu hồi; địa chỉ là mã nhận ngẫu nhiên `XXXX-XXXX` của từng tài khoản, vì tên hiển thị có thể trùng; công tắc mặc định tắt (CR-040, duyệt 22/12/2026).
- Đây là nơi báo cáo **liệt kê** hóa đơn, không chứng minh tiền đã nhận. Hóa đơn hai phương thức có hai dòng, giữ nguyên, không gộp (CR-028 §3, DISC-009).
- Tệp nhiều ngày (cả tháng / năm) nằm trong MVP; khóa theo Mã (hoặc Ngày + Mã) (CR-016 §1, §2.1 phần còn lại theo CR-018).
- Lưu "Tạo" khi khai báo mới, "Lưu" khi đã có (xem §9). Sau khi lưu: thông báo bằng toast (CR-036).

## 2. Quy trình (workflow), sơ đồ và trình sửa

- Quy trình là định danh (tên, mã, Đang dùng / Đã lưu trữ); phiên bản là một sơ đồ đã lưu; lần chạy là một lần thực thi một phiên bản (CR-015 §5.2).
- Quản lý quy trình: Tạo trống, Nhân bản thành quy trình mới, Đổi tên, Lưu trữ (ẩn), Đưa lại; **không xóa hẳn** (CR-003 Q-4, CR-015 §5.4).
- Trang danh sách: tìm theo tên / mã, lọc "Hiện đã lưu trữ"; thẻ có tên, mã, phiên bản mới nhất, lần chạy gần nhất, số lần chạy; bấm cả thẻ để vào chi tiết (CR-015 §5.4, CR-035 §3).
- Trang chi tiết: đường dẫn "Quy trình / Tên", 4 tab Tổng quan · Sơ đồ · Phiên bản · Lịch sử; Tổng quan có số lần chạy, tỷ lệ xong không lỗi, thời gian trung bình (số từ lõi) (CR-015 §5.3–5.4).
- Thanh sơ đồ: chọn phiên bản ở thanh đầu, nút Chạy chỉ là biểu tượng bên phải ô chọn; "Sửa" và "Tạo phiên bản mới" nằm trong menu ⋯ (CR-032 §6).
- Tab Phiên bản: Xem, Sửa; bản cũ có **Khôi phục** = tạo phiên bản mới chép từ bản đó, không ghi đè, không xóa (CR-015 §5.4).
- "Danh mục" quy trình chưa có trong dữ liệu (CR-015 Q-2).
- Canvas: kéo nền để di chuyển; vùng vẽ rộng hơn các bước một khung nhìn mỗi phía; mở ra tự vừa khung (≤ 100 %, thấp nhất 25 %); Ctrl + lăn chuột / Ctrl + = / − / 0; ẩn thanh cuộn (CR-019 §3.1–3.2, §3.11, CR-022 §3.1).
- Thêm bước: đặt giữa phần đang nhìn, lệch 40 px nếu trùng chỗ; **không** tự mở hộp cấu hình (CR-019 §3.3–3.4).
- Kéo bước từ danh mục bằng con trỏ (không dùng kéo-thả HTML); `dragDropEnabled` của Tauri tắt; thả dây lên bất kỳ chỗ nào của bước nhận được thì nối vào cổng vào trống đầu tiên đúng kiểu (CR-019 §3.13, §3.15).
- Thanh trên cùng trình sửa: tên quy trình, nút bút (tên + mô tả), "Sửa từ vN", nhãn kiểm tra Hợp lệ / n lỗi (bấm xem lỗi); danh mục bước gấp bằng tab ở mép trái-trên canvas; khung thuộc tính có nút đóng (CR-019 §3.5, §3.9).
- Bước "Có lỗi" cho biết lý do khi rê chuột hoặc chọn bước (CR-019 §3.15).
- Khung bước ở màn xem tóm tắt bằng lời theo loại bước; tham số thô chỉ ở chế độ Kỹ thuật (CR-019 §3.10).
- Dây nối có hiệu ứng dòng chảy; vẫn chạy khi Windows tắt "Animation effects" (CR-015 WF-167, CR-019 §3.11).
- Hover một bước đổi màu nền và viền (CR-035).
- Sơ đồ không còn nút / danh sách "Lần chạy"; lần chạy mở từ tab Lịch sử (CR-035).
- Thẻ bước: nền trắng, dải màu 3px theo loại bước, chọn = viền Blue 2px (CR-015 §3.4).
- Bước Lọc bảng / Gom nhóm / Tính tổng cấu hình trong khung riêng của bước (CR-023 §3.3, CR-027, CR-034).
- Ctrl+S = Lưu nháp, Ctrl+Shift+S = Lưu (ghi chú trong mã, owner 14/12/2026; chưa có CR).

## 3. Lọc bảng, Gom nhóm, Tính tổng

- **Lọc bảng** (`table.filter`): một bảng vào, một bảng ra; tick giữ / bỏ từng cột; "Giữ dòng khi" một cột bằng một hoặc nhiều giá trị (bỏ khoảng trắng hai đầu, không phân biệt hoa thường). Không tính lại, không đổi giá trị; mỗi dòng giữ nguồn gốc (CR-023 §3.3, §6).
- Hộp "Chọn cột và dòng" là một bảng: tiêu đề có ô chọn giữ cột, dưới là 20 dòng mẫu của tệp mẫu (CR-023 §7).
- Tách một bảng thành nhiều bảng: dùng nhiều bước Lọc bảng nối từ cùng nguồn; chưa có cổng ra động (CR-023 Q-23.2 tạm làm).
- Mã lỗi: `FILTER_COLUMN_UNKNOWN`, `FILTER_ROWS_INCOMPLETE` (CR-023 §6).
- **Gom nhóm** (`table.group`, kiểu GROUP BY): `group_by` 1–3 cột; mỗi cột còn lại chọn Bỏ / Lấy 1 lần (`once`) / Cộng dồn (`sum`, chỉ Tiền / Số lượng) / Gộp chữ (`join`, nối bằng ", ") (CR-027 §2.1).
- Bảng ra: mỗi nhóm một dòng, giữ danh sách dòng Excel gốc (`group_rows`) (CR-027 §2.1).
- Lấy 1 lần = giá trị đầu tiên không trống; các dòng ghi khác nhau → `GROUP_VALUE_MISMATCH` ("chưa đủ dữ liệu"), không đoán (CR-027 §2.1).
- Cộng dồn: tiền cộng nguyên đồng, số lượng là số thập phân chính xác; ô trống / không hợp lệ → ô của nhóm "chưa đủ dữ liệu", không coi là 0 (CR-027 §2.1).
- Dòng trống ở cột nhóm: không vào nhóm nào, liệt kê `GROUP_KEY_MISSING` (CR-027 §2.1).
- Cấu hình cũ (group_key, bảng theo đơn, quantifier…) được chuyển khi mở CSDL (`grouping_migration.rs`): chèn bước `gom_<tệp>`. Không chuyển được "mọi dòng" (`ALL_LINES`), tiêu chí theo nhóm cột, bộ trộn từng dòng và theo đơn, nhóm theo > 3 cột: báo lỗi, không đổi gì (CR-027 §2.5).
- **Tính tổng** (`table.totals`): cổng `left` bắt buộc, `right` không bắt buộc; tối đa 50 tổng, mỗi tổng tối đa 20 cột, tên ≤ 80 ký tự; chỉ **cộng**, không so, không ra phát hiện (CR-034 §2.1, §4.1).
- Bảng ra một dòng, mỗi tổng một cột (khóa = `id`, nhãn = `name`) (CR-034 §2.1, §3.1).
- Chỉ cột Tiền hoặc Số lượng; các cột của một tổng phải cùng kiểu (CR-034 §2.2).
- Tiền: số nguyên theo đơn vị nhỏ nhất (ADR-005); số lượng thập phân chính xác; **không làm tròn** (CR-034 §2.3).
- Ô trống / không hợp lệ → tổng đó **không có giá trị** (`INSUFFICIENT_DATA`), không coi là 0; ghi số dòng thiếu (CR-034 §2.3).
- Bảng vào rỗng: hiện cho tổng = 0 kèm cảnh báo `TOTALS_NO_ROWS`, chờ Q-34.2 (CR-034 §4.1).
- Độ hạt từng dòng; muốn bỏ dòng hay tránh cộng trùng hóa đơn nhiều dòng (AC-BC-003) thì đặt Lọc bảng / Gom nhóm trước (CR-034 §2.2).
- Mã lỗi: `TOTALS_SIDE_NOT_CONNECTED`, `TOTALS_COLUMN_UNKNOWN`, `TOTALS_COLUMN_TYPE`, `TOTALS_MIXED_TYPE`, `TOTALS_VALUE_UNKNOWN`, `TOTALS_NO_ROWS`, `SUM_OVERFLOW` (CR-034 §4.1).
- Lần chạy đã lưu **chưa** giữ bảng tổng (TOT-004 một phần) (CR-034 §4.1).

## 4. Đối soát hai tệp (`reconcile.tables`)

- Đúng hai cổng vào `left` / `right`; N tệp là khác hướng đi (CR-018, CR-016).
- Cột khóa ghép hai bên, chọn được mọi cột; khóa Tiền / Số lượng so theo giá trị số chuẩn hóa; khóa chữ / mã bỏ khoảng trắng, hoa thường theo lựa chọn; tối đa 5 cặp khóa (CR-004 §4.4, ADR-012 §6).
- Mỗi bên đọc theo dòng; mã lặp: báo lặp, không gộp ngầm; hoặc "Cộng các dòng cùng mã" (`SUM_BY_KEY`) cộng mọi cột Tiền / Số lượng như nhau. Cột "lấy 1 lần" phải gom trước bằng Gom nhóm (ADR-012 §2, CR-026 §3, CR-027 §2.4).
- Không còn lựa chọn "Mỗi đơn một dòng / Từng dòng hàng" (bảng theo đơn bị bỏ) (CR-026, CR-027).
- Phép so tiền: vế trái (± cột) với vế phải (± cột), so bằng theo đơn vị nhỏ nhất; **chênh lệch cho phép = 0**; ngưỡng khác cần duyệt có lý do. Không có ngưỡng trong đối soát (ADR-012 §2, CR-016 §1).
- Phép so chữ: Trái = Phải, tùy chọn bỏ khoảng trắng / không phân biệt hoa thường (CR-004 §4.4).
- Không có tùy chọn "ô trống tính là 0"; ô trống trong phép tính = Không đủ dữ liệu (CR-010 §6.2, Q-5).
- Mỗi phép so là một thẻ; có tên hiển thị (`label`) tùy chọn, dùng làm tên cột (CR-019 §3.12, CR-029 AC-8).
- Bảng đối soát: mỗi mã một dòng; `presence` (BOTH / LEFT_ONLY / RIGHT_ONLY); mỗi phép so có trái, phải, chênh lệch và kết quả Đúng / Sai / Không xác định; cột "Kết quả" chung (ADR-012 §2, §4).
- Kết quả chung phân 4 loại: FULL_MATCH, PARTIAL_MATCH, NO_MATCH, INSUFFICIENT_DATA (có ít nhất một UNKNOWN); ô trống / không hợp lệ không bao giờ là "không thỏa" (ADR-012 §4, CR-002 §2.2).
- **Nhóm phép so**: 0..n nhóm, mỗi nhóm tên + ≥ 1 phép so; một phép so ở nhiều nhóm được tính một lần; mỗi nhóm có cột "Kết quả · ‹tên›" tính theo cùng quy tắc phân loại; mã nhóm do app đặt (`nhom_1`…) (CR-029 AC-1…AC-3, §7).
- Cột "Kết quả" chung vẫn tính trên mọi phép so, kể cả phép so không thuộc nhóm (CR-029 Q-29.1, Q-29.2).
- Kiểm tra khi lưu: `GROUP_NAME_EMPTY`, `GROUP_ID_DUPLICATE`, `GROUP_EMPTY`, `GROUP_UNKNOWN_COMPARISON`; xóa phép so thì bỏ khỏi nhóm, nhóm rỗng báo lỗi, không tự xóa (CR-029 AC-7, §7).
- Bộ không có nhóm, không có tên: JSON, bảng và mã băm như trước (CR-029 AC-4).
- **Báo mã chỉ có ở một tệp**: checkbox cho từng bên, mức độ người dùng chọn (mặc định gợi ý Cảnh báo); dòng không có mã không tính là đơn thiếu; câu trung tính, không kết luận "mất đơn" (CR-008 phần A).
- **Phép so tự báo khi không khớp** ("Khi không khớp thì báo"): tắt mặc định; bật thì mỗi mã sai → một phát hiện `COMPARISON_MISMATCH` "Chênh lệch cần kiểm tra", mã có ở hai bên mà thiếu dữ liệu → `INSUFFICIENT_DATA` riêng; mã chỉ có một bên không báo trùng. Giá trị lấy từ bảng, không tính lại (`actual` = trái, `expected` = phải). **Chưa dùng chính thức** tới khi có golden test kế toán duyệt (CR-022 §3.4, Q-22.1, Q-22.2).
- **Nhóm tự báo**: một phát hiện cho mỗi mã và mỗi nhóm khi nhóm không phải FULL_MATCH, mã lý do `GROUP_MISMATCH` / `INSUFFICIENT_DATA`, mã quy tắc là mã bộ đối soát; phép so tự báo riêng mà cũng nằm trong nhóm tự báo → giữ cả hai phát hiện (CR-029 §3.2, §7, Q-29.3).
- Hộp "Cấu hình đối soát" chia 5 bước: Cột khóa · Gộp dòng · Phép so · Nhóm phép so · Chỉ có ở một tệp; nút ‹ › dạng icon, bấm tên bước để nhảy; Lưu bấm được ở mọi bước; dòng cuối liệt kê mọi lỗi (CR-036 §1).
- Bảng kết quả đối soát: viền mọi ô, viền đậm ở đầu mỗi phép so và cột Kết quả; lọc theo phép so / nhóm (CR-023 §7, CR-029 §3.4).
- Bảng đối soát vào được bước Kiểm tra (chỉ đọc) (CR-002 Q-3, ADR-012 Q-3).

## 5. Tiêu chí và quy tắc "Nếu – thì"

- Bộ tiêu chí kiểu `CONDITIONAL` là giao diện duy nhất; các kiểu cũ (`EXPRESSION`, `CLASSIFY`, `RULES`, `PREFIX_TABLE`, `DECISION_TABLE`) vẫn chạy để chạy lại đúng như cũ, mở ra **chỉ xem** (CR-014 §4, Q-1).
- Bộ tiêu chí luôn xét **từng dòng của bảng vào**; bỏ "Xét theo từng dòng / theo đơn", quantifier "ít nhất 1 dòng / mọi dòng". Muốn xét theo đơn: đặt bước Gom nhóm trước (CR-027 §2.3).
- Logic ba giá trị Đúng / Sai / Không xác định giữ nguyên (CR-014, CR-024, CR-030).
- **Tiêu chí** = một câu hỏi đúng / sai trên một cột: tên, nhóm hiển thị (`section`), cột, phép thử, giá trị so (CR-014 §3.2, CR-025 §2.4).
- Phép thử theo kiểu: Chữ / Mã — chứa từ khóa, bằng, là một trong, bắt đầu bằng; Số / Tiền — khác 0, bằng 0, lớn hơn, nhỏ hơn, trong khoảng; mọi kiểu — có giá trị, để trống (CR-014 §3.2).
- Lõi còn các phép khớp chữ của CR-010 (`TEXT_EQ`, `TEXT_NE`, `STARTS_WITH`, `ENDS_WITH`, `CONTAINS`, `NOT_CONTAINS`, `IN_LIST`, `CONTAINS_KEYWORD`, `MATCHES` với `*` `?`), mặc định không phân biệt hoa thường, bỏ khoảng trắng hai đầu; không dùng regex; mẫu ≤ 40 ký tự, ô ≤ 20 giá trị (CR-010 §5).
- Từ khóa SALE: không phân biệt hoa thường, khớp cả từ (`SALEM`, `WHOLESALE`, `SALES` không khớp; `SALE-OFF`, `(Sale)` khớp) (CR-001 §3.1 theo DG04, CR-004 D-6).
- Phép toán là enum trong mã Rust, không có bảng CSDL; `list_operators` trả danh sách cho UI; mã lạ trong JSON bị từ chối (CR-010 §6.4).
- Tiêu chí so số: Vế trái là cột của tiêu chí, dấu so (=, ≠, >, ≥, <, ≤, trong khoảng), Vế phải tối đa 3 số hạng, mỗi số hạng dấu + / − và là một cột hoặc một số; không có × ÷ trên giao diện (CR-024 §2.2).
- Hai vế phải cùng loại (tiền với tiền, số với số); so tiền với số lượng → lỗi khi lưu (CR-010 §6.1).
- Số học tính bằng số chính xác (`i128` + số chữ số lẻ), không số thực; tràn số → Không xác định kèm mã lỗi; chia cho 0 → Không xác định; ô trống trong phép tính → Không đủ dữ liệu; biểu thức sâu ≤ 3 tầng, ≤ 8 toán hạng; + − × không làm tròn (CR-010 §6.2).
- Phép chia (có ở lõi, chưa có trên giao diện tiêu chí): người dùng chọn Không làm tròn (`NONE`, phân số chính xác) / Làm tròn xuống (`DOWN`, như FLOOR) / Làm tròn lên (`UP`, như CEILING) tới 0–6 chữ số lẻ; số âm như Excel; làm tròn ngay tại phép chia (CR-010 §6.2.1, Q-4).
- Ô trống / ô lỗi của tiêu chí: mặc định "chưa đủ dữ liệu"; đổi được thành đúng / sai trong phần "Thêm" (CR-014 §3.2).
- **Thư viện tiêu chí dùng chung toàn app** (`CRITERION`): bộ giữ **bản sao** đầy đủ kèm `lib`; lần chạy đọc bản sao trong bộ (CR-033 §2.1, ADR-016).
- Lưu tiêu chí thư viện ghi đè bản sao trong mọi bộ có `lib` trùng; bộ về `DRAFT`; bộ thành không hợp lệ thì giữ nguyên và báo tên; cảnh báo trước khi lưu, nút "Chi tiết" liệt kê bộ và quy trình (kèm phiên bản) đang dùng (CR-033 §2.1, Q-33.4).
- "Xóa" tiêu chí thư viện = lưu trữ (`ARCHIVED`); bộ đang dùng giữ bản sao (CR-033 Q-33.2, ADR-016).
- Ô "Dùng cho": "Mọi bộ tiêu chí (thư viện)" hoặc "Chỉ bộ này" (CR-033 §2.3).
- Thư viện liệt kê tiêu chí thư viện, tiêu chí riêng của bộ, và tiêu chí riêng của bộ khác có cột trong bước (kéo vào = chép thành tiêu chí riêng) (CR-033 §2.3).
- Tiêu chí thư viện trỏ cột theo mã; bảng vào thiếu cột → `CRITERION_COLUMN_UNKNOWN` (CR-033 §2.1).
- **Quy tắc**: Nếu [điều kiện] Thì [tiêu chí phải đúng / phải sai] Ngược lại thì [tiêu chí phải đúng / phải sai] (CR-024 §2.1).
- Điều kiện "Nếu" nối bằng VÀ hoặc HOẶC; VÀ xét trước HOẶC; lưu `"or": true`; không có "Nếu" = áp dụng mọi dòng (CR-030, CR-022 §3.3).
- Nhánh `else` cần ít nhất một điều kiện "Nếu"; mỗi tiêu chí ở `else` biên dịch thành `NOT(Nếu) AND <vi phạm>`, mã `{quy tắc}.nguoc_lai.{tiêu chí}`; lỗi `RULE_ELSE_COUNT_INVALID`, `RULE_ELSE_NEEDS_CONDITION`, `RULE_ELSE_AND_OTHERWISE` (CR-024 §2.1, §5).
- "Nếu" không xác định mà cả hai nhánh đều thỏa → đạt; nếu một nhánh không thỏa → không kết luận (CR-024 §5).
- `OPTIONAL` ("Tùy chọn") và ô "Ngược lại" lật hành động chỉ còn ở bộ cũ, vẫn chạy (CR-024 §2.1).
- **Quy tắc lồng**: `then_rules` / `else_rules` trỏ quy tắc con cùng bộ; con chỉ xét khi nhánh cha áp dụng (đệ quy); cha chưa xác định → con chưa xác định; cha tắt → con không chạy; không vòng, một quy tắc chỉ lồng một nơi; không giới hạn số tầng (CR-033 §2.2, Q-33.1).
- Quy tắc gốc chạy tuần tự theo thứ tự danh sách; **mọi** quy tắc gốc đều được tính và báo, không dừng sớm; thứ tự chỉ là thứ tự chạy và hiển thị (CR-023 §3.4, CR-033 §2.2, Q-23.1 tạm làm).
- Một bản ghi có nhiều quy tắc không đạt → một kết quả, mức cao nhất (CR-014 §3.4).
- Câu báo của tiêu chí ở Thì / Ngược lại được để trống; Rust tự sinh câu trung tính từ tên tiêu chí (không dùng giá trị ô, ≤ 300 ký tự) (CR-033 Q-33.5).
- Bộ `CONDITIONAL` gặp kết quả "không xác định" → **cả lần chạy dừng**, báo mọi chỗ gây ra (dòng, cột, tiêu chí, quy tắc, lý do; không giá trị ô), tối đa 100 chỗ; mã `CONDITIONAL_CELL_INVALID`, `CONDITIONAL_CELL_BLANK`, `CONDITIONAL_CELL_NOT_FOR_TEST`, `CONDITIONAL_UNDETERMINED_MORE`; bước trong quy trình báo `CRITERIA_UNDETERMINED` (CR-014 §3.7, CR-024 §5).
- Giới hạn: 200 tiêu chí, 200 quy tắc, 50 điều kiện và 50 tiêu chí đích mỗi quy tắc (CR-023 §3.4, CR-030).
- Giao diện: hai cột — thư viện tiêu chí (tìm, kéo thả) và thẻ quy tắc (↑ / ↓ đổi thứ tự); tab "Xem trước"; nút "Sơ đồ" (Nếu / Đúng / Sai, lồng); điều kiện viết ngắn `Tên hàng · chứa · SALE`; "đúng / sai" là dấu tick xanh / X đỏ, có chữ cho trình đọc màn hình; nút xóa màu đỏ (CR-033 §2.3, Q-33.6, CR-023 §7).
- Thêm / sửa tiêu chí và quy tắc bằng hộp riêng, sửa trên bản sao: Thêm / Xong giữ, Đóng / Hủy bỏ (CR-023 §6).
- **Luật SALE do chủ dự án đặt** (cấu hình, không phải quy tắc kế toán đã duyệt, chờ G-2), theo từng mã hóa đơn: R1 sản phẩm SALE **và** nhóm "Giảm giá sản phẩm" có giá trị → không đạt; R2 đơn có ít nhất một sản phẩm SALE **và** "Giảm giá hóa đơn" ≠ 0 → không đạt; R3 sản phẩm không SALE **và** có giảm giá sản phẩm **và** "Giảm giá hóa đơn" ≠ 0 → không đạt ("Giảm giá hai lần"). Trong đơn có SALE chỉ được giảm giá trên sản phẩm không SALE (CR-004 D-6, CR-014 §3.5, Q-3).
- Sau CR-025, CR-027: "Giảm giá sản phẩm" viết bằng hai tiêu chí riêng (Giảm giá %, Giảm giá); R2 dùng bước Gom nhóm với Tên hàng "Gộp chữ" (CR-025 §2.3, CR-027 §2.1).
- Luật DT- / DN- (CR-008 §4.4) còn ở bộ `PREFIX_TABLE` cũ, chạy được, mở chỉ xem; viết lại được bằng "Nếu – thì" (CR-014 Q-2).

## 6. Chạy và kết quả

- Hai kiểu chạy: **Chạy thử** bản đang sửa (không lưu, không ghi lần chạy; sơ đồ lỗi → `WORKFLOW_INVALID`; bước lỗi / thiếu tệp vẫn hiện) và **chạy phiên bản đã lưu** (CR-019 §3.7, CR-023 §3.2, CR-035).
- Mọi lần chạy chỉ giữ kết quả trong bộ nhớ; đóng hộp kết quả là bỏ (CR-023 §3.2).
- Chỉ lần chạy từ phiên bản đã lưu có nút **"Lưu lần đối soát"**, kèm ô "Luôn lưu khi chạy" (nhớ theo máy, mặc định tắt) (CR-023 §3.2, Q-23.3, CR-035).
- Lưu = chạy lại đúng lần đó với cùng phiên bản quy trình, phiên bản cấu hình, tệp (SHA-256 phải khớp): tệp đổi → `FILE_CHANGED`; thiếu SHA → `RERUN_NOT_POSSIBLE`; cấu hình đổi → `DEFINITION_CHANGED`; lỗi DB → `DATABASE_ERROR`, lần chạy `FAILED`; báo lỗi thì không lưu gì (CR-023 §3.2, §6).
- Phát hiện của mọi bước được gom tự động theo bước sinh ra, rồi theo `sort_findings`; không tính hai lần; bỏ lỗi `FINDINGS_NOT_STORED` (CR-023 §3.2).
- Bước lỗi không làm mất kết quả bước độc lập; lần chạy ghi `PARTIAL` (CR-023 §6).
- Lần chạy ghi SHA-256 từng tệp, phiên bản quy trình, phiên bản từng định nghĩa (CR-005 §3, ADR-012 §5).
- Kết quả chạy thử hiện trên sơ đồ của bản đang sửa; bấm bước mở hộp "Chi tiết bước" (có nút Đóng) với trạng thái, mã lỗi, phát hiện của bước; bước Lọc bảng / Gom nhóm / Tính tổng / Đối soát / Kiểm tra hiện bảng của nó (Lọc bảng: 500 dòng đầu, số dòng giữ / bỏ) (CR-022 §3.2, CR-023 §6–7, CR-027 §2.1, CR-034).
- Trang lần chạy đã lưu: mở từ tab Lịch sử ("Mở"); "← Sơ đồ" quay về tab đã mở nó; trái là sơ đồ của đúng phiên bản đã chạy (trạng thái, số bản ghi vào / ra), phải là khung kết quả; vạch chia 30–80 % kéo được, nhớ độ rộng; nút toàn màn hình; Esc lùi từng tầng (CR-022 §3.1, CR-035).
- Bảng kết quả ảo hóa (TanStack Virtual), không giới hạn 500 dòng (CR-012 WF-120).
- Ký hiệu kết quả: xanh ✓ khớp, đỏ ✗ lệch, xám ? chưa đủ dữ liệu — luôn kèm ký hiệu / chữ, không chỉ màu (CR-004 §4.6, CR-015 §2).
- Câu báo trung tính: "Chênh lệch cần kiểm tra", "Dữ liệu chưa đủ để kết luận — cần xác minh với chứng từ nguồn" (CR-008, AGENTS.md §8).
- Hiệu năng: lưu kết quả bằng `prepare_cached` + `PRAGMA temp_store = MEMORY`; 200 000 + 100 000 dòng chạy 16–24 s; muốn nhanh hơn phải đổi cách lưu từng dòng → cần CR riêng (CR-018 §6).
- Lần chạy cũ trước CR-005 vẫn xem được phát hiện và lịch sử xử lý, không còn chi tiết hóa đơn (CR-011 Q-2).

## 7. Giấy phép, tài khoản, phân quyền

- Tài khoản và quyền trên Cloudflare D1 (`accounts`, `grants`, `products`, `audit`); Worker Rust `portal-worker` ở repo `portal-kit` (CR-020 §3.3, ADR-015 §7).
- Chuỗi tin cậy Ed25519: khóa gốc (owner, offline) ký IssuerCert của Worker → khóa Worker (Worker secret) ký vé; app chỉ nhúng khóa công khai gốc (CR-020 §3.1, ADR-015 §1).
- Vé `portal.license/1`: `account {id, displayName}` (không SĐT, địa chỉ, MST), `permissions`, `expiresAt` **bắt buộc** = `issuedAt` + 7 ngày, loại trừ (`now >= expiresAt` là hết hạn) (CR-020 §3.2, ADR-015 §3, §5.1).
- App chạy **offline tối đa 7 ngày**; đăng nhập lần đầu cần mạng; làm mới khi mở app rồi mỗi 6 giờ (CR-020 Q-20.17, ADR-015 "Quyết định khi làm LIC").
- Hết hạn không mạng, bị chặn (`ACCOUNT_BLOCKED`), hoặc đồng hồ lùi quá 5 phút → **chế độ chỉ xem**: chỉ `run.view` + `license.view` (CR-020 Q-20.15, ADR-015).
- Phân quyền **theo permission**, không theo role; mỗi lệnh Tauri kiểm ở Rust qua bảng `COMMAND_PERMS` (CR-020 §3.4, ADR-015).
- Permission acc-soft: `workflow.view`, `workflow.edit`, `workflow.run`, `run.view`, `run.export`, `config.reconcile.edit`, `config.criteria.edit`, `settings.edit`, `license.view` (CR-020 §3.4).
- Mẫu vai trò owner, admin, account, sale, online_sale (bảng tick ở CR-020 §3.4, Q-20.1, Q-20.12).
- Nhiều tài khoản trên một máy dùng chung dữ liệu máy; nhật ký ghi id tài khoản; một tài khoản dùng nhiều máy (CR-020 Q-20.3, Q-20.16, ADR-015).
- Chặn tài khoản có hiệu lực tới máy tối đa 7 ngày sau; đây là kiểm soát truy cập thông thường, không chống bẻ khóa (CR-020 §3.8, ADR-015 §10).
- PortableSoftwareHub (PSH) là launcher: một lần đăng nhập, ghi vé vào `%APPDATA%\<appDataId>\licenses\inbox\` (CR-020 §3.6, ADR-015).
- Đăng nhập **chỉ ở launcher** (CR-039, duyệt 17/12/2026): acc-soft không có màn hình đăng nhập, không có vé thì màn hình chờ "Mở Sổ Cái từ PortableSoftwareHub"; theo dõi hộp thư khi đang chạy; đăng xuất PSH ghi `psh-portal.signout` → app về màn hình chờ. Kích hoạt tài khoản bằng key; trang Quản trị (Tài khoản, Sản phẩm, khóa phát hành) trong PSH thay lệnh `wrangler`/`keytool` (CR-020 bản 4 §3.5–3.7, ADR-015 sửa đổi 3).
- Phát hành kèm `manifest.json` ký bằng khóa phát hành riêng của app (`portal.manifest/1`); `productName` = `Sổ Cái` (CR-020 LIC-008, ADR-015 §5.3, `docs/operations/release.md`).
- Dữ liệu workbook không rời máy; Worker chỉ giữ tài khoản, quyền, nhật ký quản trị (CR-020 §1) và bản sao quy trình đang chờ người nhận, tối đa 30 ngày (CR-040). Đồng bộ cấu hình lên cloud là `PROPOSED` (CR-031).

## 8. Giao diện

- Tailwind CSS 4 + shadcn/ui (bản gốc trong `components/ui/`) + Radix + Lucide; `cn` từ gói `cn`; phần riêng của app là component ghép ngoài `ui/` (CR-012, CR-032 §2).
- Form phẳng (đăng nhập, ghi chú rà soát, tên / mô tả quy trình, tên quy trình mới) dùng React Hook Form + Zod, **chỉ kiểm hình thức**; quy tắc nghiệp vụ do Rust kiểm, lỗi hiện qua `FieldError`; không parse response IPC bằng Zod (CR-032 §2).
- Mọi ô có nhãn theo `Field` / `FieldLabel` / `FieldDescription`; thông báo trong trang → `Alert`; trống → `Empty`; thẻ → `Card` (CR-032 §4, §6).
- Không dùng Zustand, TanStack Query, TanStack Table, thư viện biểu đồ (giữ `recharts` để sẵn, chưa dùng) (CR-012 Q-3, CR-032 §1, §6).
- Bảng màu Navy `#172B4D`, Blue `#2563EB`, nền `#F8FAFC`, mặt `#FFFFFF`, Thu / Có `#16A34A`, Chi / Nợ `#DC2626`, Cảnh báo `#D97706`, Trung tính `#64748B`; Blue chỉ cho hành động và lựa chọn; màu nghĩa luôn kèm dấu / chữ / biểu tượng (CR-015 §1–2).
- Nhãn Nợ / Có chỉ dùng cho dữ liệu ngân hàng; dữ liệu KiotViet dùng **Thu / Chi** (CR-015 §1).
- Font Be Vietnam Pro (`@fontsource/be-vietnam-pro`, đóng gói, không cần mạng); số `tabular-nums`, căn phải (CR-026 §3, CR-015 §2.2).
- Select là combobox có ô "Tìm…" (không phân biệt dấu, hoa thường), tối đa 5 dòng rồi cuộn, giữ vai trò `combobox` / `listbox` / `option` (CR-023 §3.1, CR-032 §2).
- Thanh bên: cột biểu tượng hẹp luôn hiện; thanh đầy đủ là `ui/sheet` trượt từ trái, đóng khi chọn mục / Esc / bấm ra ngoài; hiệu ứng trượt giữ cả khi Windows tắt hiệu ứng (CR-032 §6).
- Menu tài khoản ở thanh bên, có **Cài đặt** (hộp có mục Cấu hình đối soát, Bộ tiêu chí kiểm tra; chọn bộ đã lưu hoặc tạo mới) (CR-006, CR-015 §5.4).
- Hộp thoại không đóng khi bấm ra ngoài; Esc đóng danh sách trước rồi mới đóng hộp; phím trong hộp không lan ra sơ đồ (CR-012 §11, WF-118).
- **Toast** (sonner, góc dưới phải, có nút đóng) cho lỗi đọc / lưu / chạy và "Đã lưu / Đã tạo / Đã khôi phục…"; trạng thái lâu dài ("Chưa lưu", "Chạy thử — không lưu kết quả", chỉ xem, gợi ý thiếu cột) vẫn ở trong trang (CR-036 §2).
- Menu tài khoản không trả focus về nút sau khi mở Cài đặt (CR-036 §3).
- Mọi hộp có nút Đóng; chuyển trang thì có nút Quay về (CR-023 §3.4).

## 9. Lưu trữ, phiên bản và dữ liệu

- SQLite, migration chỉ thêm, không sửa migration đã phát hành; tiền `INTEGER` theo đơn vị nhỏ nhất kèm cột tiền tệ; VND `minor_unit = 0`; số lượng thập phân lưu `TEXT` (ADR-004, ADR-005).
- Định nghĩa (`SOURCE_SCHEMA`, `RECONCILE_SET`, `CRITERIA_SET`, `CRITERION`) lưu JSON có phiên bản và SHA-256 trong `config_definition`; vòng đời trong `config_status_event` (ADR-012 §5, ADR-016).
- **"Lưu" ghi đè**: Lưu trong hộp cấu hình ghi đè phiên bản mới nhất của bộ; Lưu trong trình sửa sơ đồ ghi đè phiên bản đang sửa; ghi đè cả khi đã có lần chạy lưu (chủ dự án chấp nhận "Chạy lại" có thể khác). Mỗi lần ghi đè ghi sự kiện, bộ về `DRAFT`. Migration 0015 chỉ cho đổi nội dung; khóa, phiên bản, tác giả, ngày tạo, trạng thái giữ nguyên; không xóa gì (CR-023 §7, migration `0015_overwrite_on_save.sql`).
- Phiên bản mới **chỉ** tạo bằng "Tạo phiên bản mới" (từ màn quy trình hoặc trình sửa); phiên bản mới có bản sao riêng của từng bộ cấu hình mà các bước đọc (CR-023 §7).
- Bản nháp sơ đồ (`workflow_draft`): "Lưu nháp" giữ bản đang sửa, lưu được cả khi còn lỗi, không dùng khi chạy (CR-007, mã hiện tại).
- Bước không ghim phiên bản cấu hình thì dùng bản mới nhất (CR-019 §2, CR-023 §3.4).
- `workflow_event` ghi tạo / đổi tên / nhân bản / lưu trữ / hiện lại (CR-003 §6).
- Kết quả: `workflow_run`, `audit_run`, `audit_finding`, `record_outcome`, `criterion_result`, `reconcile_result` (ADR-012 §5, CR-011 §2.3).
- Bảng nhập cũ (`import_batch`, `source_file`, `daily_summary`, `invoice`, `invoice_line`, `payment`, `sale_keyword_set`) đã xóa ở migration 0013; `audit_run` bỏ 4 cột liên quan; sao lưu trước đó ở `%APPDATA%\com.accsoft.kiotviet-audit\backup\` (CR-011 §8).
- `mapping_profile` giữ nguyên; loại `SOURCE_CODES` còn dùng (CR-011 Q-4).
- `app_status` chỉ còn đường dẫn CSDL (CR-011 Q-3).
- Migration giấy phép: 0016 (`license`), 0017 (`license_clock.max_seen` có thể đặt lại, `max_issued_at`, `license_blocked`); 0018 nới `CHECK kind` cho `CRITERION` (ADR-015, ADR-016).
- Không xóa lịch sử lần chạy / phát hiện làm lối tắt (AGENTS.md §10, CR-005 Q-1).

## 10. ADR

| ADR | Còn / thay | Quyết định (một dòng) |
| --- | --- | --- |
| ADR-001 | Còn | Tauri 2 làm vỏ desktop; Rust làm dữ liệu / tệp, webview chỉ hiển thị |
| ADR-002 | Còn | Lõi bằng Rust; frontend không lặp công thức tài chính; cấm `unsafe` |
| ADR-003 | Còn (phần "chọn thư viện style trong spike" đã chốt ở CR-012 / CR-032, chưa có ADR-013) | React + TypeScript trong webview |
| ADR-004 | Còn | SQLite, `rusqlite` bundled, migration chỉ thêm |
| ADR-005 | Còn | Tiền `INTEGER` theo minor unit + cột tiền tệ, bảng `currency`, VND scale 0; số lượng `TEXT` |
| ADR-011 | Còn, file vẫn ghi `Proposed` (G-5) | Engine quy trình với danh mục bước đóng trong Rust, JSON DAG, không code / HTTP / plugin |
| ADR-012 | Còn một phần | Tệp Excel, đối soát, kiểm tra do người dùng khai báo (JSON có phiên bản, 4 loại kết quả). **Bị thay**: §5 cổng chạy theo bản `ACTIVE` / chạy thử (CR-003, CR-005, CR-019, CR-023); "định nghĩa chỉ thêm, không UPDATE" (CR-023 §7); Draft → Approved do người dùng bấm (CR-003); grain `GROUP` / `GROUP_VALUE` / quantifier ở §1, §3 (CR-027); giới hạn 50 tiêu chí ở §6 (CR-023) |
| ADR-015 | Còn (Accepted 12/12/2026, sửa đổi 2) | Vé Ed25519 7 ngày do Worker trên D1 cấp, chuỗi khóa gốc → IssuerCert; danh mục và manifest ký; các mục "Quyết định khi làm …" chờ owner xác nhận |
| ADR-016 | `Proposed` 14/12/2026 | Thư viện tiêu chí: loại `CRITERION`, bộ giữ bản sao kèm `lib`, xóa = `ARCHIVED` |

ADR-006…010 chỉ có tên trong `plan.md`, ngoài phạm vi hiện tại. ADR-013 (thư viện giao diện) và ADR-014 (ML) chưa có file.

## 11. Còn mở

### 11.1 Câu hỏi chưa trả lời

| Mã | Câu hỏi | CR |
| --- | --- | --- |
| Q-4 (CR-018) | Cùng mã đơn ở hai ngày khác nhau: đề xuất báo "Cần kiểm tra" (WF-172) | CR-018 |
| Q-5 (CR-014) | Hai ô cột Bắt buộc ở bảng §3.4 khi "Nếu" = Không xác định: lõi làm theo công thức, chờ xác nhận để sửa bảng | CR-014 |
| Q-3 (CR-014) | Tình huống 1, 3 theo R1–R3 hay theo bảng đề xuất (đang theo R1–R3) | CR-014 |
| Q-20.19 | Chế độ chỉ xem có thêm `workflow.view` không | CR-020 |
| Q-20.20 | Permission cho `set_finding_status` (tạm `workflow.run`) | CR-020 |
| Q-20.21 | Thêm cột actor cho `audit_finding_event`, `workflow_version_event` | CR-020 |
| Q-20.22 | Lệnh nào gắn `settings.edit`, `run.export` | CR-020 |
| Q-20.23 | Giới hạn cứng chuỗi làm mới vé từ lần đăng nhập | CR-020 |
| Q-20.24 | Thêm `expires_at` vào `Grant` (`license-format` v0.1.1) | CR-020 |
| Q-22.3 | Nhắc trùng khi bộ đối soát tự báo và có bước Kiểm tra so giống vậy (chưa làm) | CR-022 |
| Q-23.1 | Quy tắc ưu tiên cao thắng hay mọi quy tắc cùng báo (tạm: cùng báo) | CR-023 |
| Q-23.2 | Cổng ra động cho Lọc bảng (tạm: nhiều bước) | CR-023 |
| Q-23.3 | "Luôn lưu khi chạy" theo máy hay theo quy trình (tạm: theo máy) | CR-023 |
| Q-24.1 | "Đã trả khách" âm trong tệp trả hàng có nghĩa đã chi trả cho khách? | CR-024 |
| Q-25.1 | Khôi phục kiểm tra "một trong vài cột có giá trị" | CR-025 |
| Q-27.1 | Cần "đếm dòng thỏa điều kiện" ngay không | CR-027 |
| Q-29.4 | Cách chia nhóm phép so đúng nghiệp vụ cho bộ `hdct_bc_theo_don` (kế toán) | CR-029 |
| Q-31.1…Q-31.6 | Phạm vi dữ liệu, chủ sở hữu, xung đột, duyệt, quyền, thời gian giữ của đồng bộ cloud | CR-031 |
| Q-34.2 | Bảng vào rỗng: tổng = 0 hay không có giá trị | CR-034 |
| Q-34.3 | Cộng cột Tiền khác cơ sở (gồm / chưa gồm VAT) trong một tổng | CR-034 |
| Q-34.4 | Phép khác ngoài cộng | CR-034 |
| Q-34.5 | Ai duyệt golden data | CR-034 |
| Q-37.1…Q-37.4 | Bỏ cổng "Kết quả", cấu hình cũ báo mã một bên, mã lặp hai bên, ai duyệt kỳ vọng mới | CR-037 |
| — | Chu kỳ làm mới, chống lùi đồng hồ, thu hồi cert Worker, chống quay lui bản phát hành, quy tắc admin khác: các mục agent tự chốt trong ADR-015 chờ owner xác nhận | ADR-015 |
| — | Lưu thư viện và các bộ chưa trong một transaction | CR-033, ADR-016 |
| — | Vì sao báo cáo 3.12 có 2 mã chứng từ lặp và 4 chứng từ Thực thu + Ghi nợ ≠ Doanh thu + Thu khác | CR-004 §7 |
| — | Bước dừng trước khi đọc bộ cấu hình: khi Lưu dùng bản mới nhất | CR-023 §6 |

### 11.2 BLOCKED / chờ kế toán / chờ duyệt

| Việc | Trạng thái | CR |
| --- | --- | --- |
| G-2: kế toán chưa xác nhận luật và golden data (DISC-008/009/011/012); không được tuyên bố production-ready | Mở | CR-001, CR-004, CR-014 |
| WF-212 sửa mẫu `hdct-bc-theo-don.json` theo nhóm | `BLOCKED` (Q-29.4) | CR-029 |
| TOT-008 golden fixture Tính tổng | `BLOCKED` | CR-034 |
| WF-195 phép so tự báo: chưa dùng chính thức, chờ golden test | `IN_REVIEW` | CR-022 |
| WF-175 fixture một tháng / một năm, kỳ vọng kế toán duyệt | Chờ G-2 | CR-018 |
| WF-106 / CR-009 A | Bị CR-023 §7 thay; xem 11.3 | CR-009 |
| WF-211 ô chọn cột chia ngăn Chung / Nhóm / Từng phép so | Chờ chủ dự án xem | CR-029 |
| TOT-004 lần chạy lưu giữ bảng tổng; TOT-007 mock chưa tính tổng | Một phần | CR-034 |
| WF-200 cổng "Bảng kiểm tra", bảng đối soát vào Lọc bảng | Chưa làm (CR-023 §5) | CR-023 |
| WF-170…174, WF-146, WF-052, WF-060/062 | Chưa xác nhận trạng thái trong tài liệu | CR-018 |
| LIC-002…007 `IN_REVIEW`; LIC-008 + PSH-100/101/104/105 | Kế hoạch 4 | CR-020 |
| CR-030, CR-033: bảng duyệt chưa ký | `IN_REVIEW` | CR-030, CR-033 |
| CR-031, CR-037 | `PROPOSED` | CR-031, CR-037 |
| WF-196 trang hướng dẫn sử dụng (VitePress, Cloudflare Pages) | Kế hoạch chờ duyệt | CR-022 |
| G-5: ADR-011 đã code nhưng vẫn `Proposed` | Mở | ADR-011 |
| ADR-013 chưa có file; ADR cần cập nhật theo CR-023 §7 ("Cần chủ dự án cập nhật ADR") | Mở | CR-012, CR-023 |

### 11.3 Tài liệu mâu thuẫn chưa tự giải được

- **CR-021 vs CR-023 §7** — đã đóng 15/12/2026 theo code: CR-021 (`config_draft`, chưa code) bị CR-023 §7 thay ("Lưu" ghi đè, migration `0015_overwrite_on_save.sql`). Muốn làm phần "Hủy" / "Sao lưu trong phiên" thì mở CR mới.
- **CR-037 (`PROPOSED`) muốn bỏ** bước "Gộp dòng" và "Chỉ có ở một tệp" của hộp Đối soát (CR-008 A, CR-036 bước 2 và 5) và đưa "tổng theo mã" vào từng vế phép so. Đang áp dụng vẫn là CR-008 A + CR-036.
- **CR-015 Q-1** (không mở lại chạy thử) bị CR-019 §3.7 thay (CR-019 ghi rõ là thay đổi CR-005); chỉ ghi để biết.
- **CR-019 §5** ghi "Thu phóng bằng Ctrl + lăn chuột chưa có" nhưng §3.11 cùng file và CR-022 §3.1 ghi đã có. Bản này theo §3.11 / CR-022.

## 12. CR đã bị thay toàn bộ

| CR | Bị thay bởi | Ghi chú |
| --- | --- | --- |
| CR-001 bộ luật cố định DG06, DG01, BC01–BC05 | CR-002, CR-004, CR-005 Q-1 | Bước `rule.bc_reconcile` gỡ; code `rules.rs` còn (`POLICY_VERSION = "CR-001/1"`); câu DG02 bỏ ngỏ |
| CR-009 (A Lưu thường, B màn lần chạy, C tài liệu WF-105) | A: CR-023 §7; B: CR-015 §3.2 → CR-022 §3.1 → CR-035; C: CR-010 → CR-014 | — |
| CR-010 giao diện "Theo luật / Theo bảng", `DECISION_TABLE` | CR-014 → CR-024 → CR-033 | Phần còn hiệu lực (phép khớp chữ, enum phép toán, làm tròn chia) đã ghi ở §5 |
| CR-008 phần B (bảng mẫu mã nhân viên `PREFIX_TABLE`) | CR-010 → CR-014 | Bộ cũ chạy, chỉ xem |
| CR-021 phiên sửa `config_draft` | CR-023 §7 (xem 11.3) | Chưa code |
| CR-025 §2.2 "Cột nhóm" / "Nhóm theo" của bộ tiêu chí; §2.3 lõi đọc `column_groups` | CR-027 | Phần bộ lọc dòng (§2.1) và chữ (§2.4) còn |
| CR-026 bảng theo đơn / cột tính (phần lõi giữ để đọc cũ, Q-26.1) | CR-027 (bỏ hẳn khỏi lõi + chuyển dữ liệu) | Phần font Be Vietnam Pro còn |
| CR-007 "Lưu thành phiên bản" | CR-023 §7 ("Tạo phiên bản mới"), CR-032 | `workflow_draft` / "Lưu nháp" còn |
| CR-005 Q-2 "Chạy là lưu" | CR-019 §3.7, CR-023 §3.2 | Phần bỏ duyệt / "Đang dùng" và gỡ 11 loại bước còn |
| CR-003 Q-3 "Dùng bản này" | CR-005 Q-2 | Phần còn lại của CR-003 còn |
| CR-002 vòng đời Nháp → Đã duyệt → Đang dùng, chạy thử theo trạng thái | CR-003, CR-005 | — |
| CR-012 Q-4 bảng màu giấy / đỏ son; "Không dùng RHF + Zod"; Select trên Radix (WF-119) | CR-015; CR-032; CR-023 §3.1 | Tailwind + shadcn + Radix + Lucide còn |
| CR-014 giới hạn 30 / 20 / 3 / 5; "Bắt buộc / Cấm / Tùy chọn"; "Ngược lại" lật hành động; "Xét theo từng nhóm" | CR-023 §3.4; CR-024; CR-027 | Mô hình "Nếu – thì", ba giá trị, dừng khi không xác định còn |
| CR-015 §3.1 khung Masthead; §3.2 màn lần chạy không sơ đồ; font Segoe UI | CR-015 §5; CR-022; CR-026 | Token màu, sơ đồ, trang Quy trình 4 tab còn |
| CR-016 phần N tệp / thư mục (WF-141…145) | CR-018 → off-direction | Tệp nhiều ngày + hiệu năng còn |
| CR-019 nút "Lần chạy" trên canvas (§3.8) và tự mở hộp khi thêm bước (§3.4) | CR-035; owner 10/12 | — |
| CR-022 §3.2 khung kéo bên cạnh khi chạy thử | CR-023 §7 (hộp "Chi tiết bước") | — |
| CR-023 §7 "tiêu chí chỉ thuộc một bộ" | CR-033 | — |
| CR-013 chạy theo thư mục; CR-017 sao kê ngân hàng + tinyML | CR-018 (khác hướng đi) | Ở `off-direction/` |
