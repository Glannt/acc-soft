# SPEC — PHẦN MỀM RÀ SOÁT HÓA ĐƠN KIOTVIET

| Thuộc tính | Giá trị |
|---|---|
| Phiên bản | 1.2.1 — tệp không đọc, đơn chưa biết bản đúng, cột thêm (CR-047, 28/12/2026). 1.2.0 — gộp tệp thành bước riêng, ngày lấy từ dữ liệu, đơn trùng, tên bước, Gom dòng mở rộng (CR-046, 28/12/2026). 1.1.0 — thêm mục tiêu, nghiệp vụ trả hàng và mua lại, các bước chung để dựng nghiệp vụ (CR-044) |
| Ngày | 24/12/2026 (1.0.0: 15/12/2026) |
| Thay thế | `spec.md` 0.1.0 (04/12/2026). Lịch sử quyết định: `docs/history.md` |
| Liên quan | `business-rules.md` (ngữ nghĩa kế toán), `plan.md` (kiến trúc), `tasks.md` (việc còn lại), `AGENTS.md` (quy tắc làm việc) |

Tài liệu nói sản phẩm **làm gì** và **tiêu chí nghiệm thu**. Cách làm ở `plan.md`. Ngữ nghĩa kế toán (công thức, thuế, kỳ, làm tròn) ở `business-rules.md`. Spec này không thay chúng.

---

## 1. Mục đích và nguyên tắc

Phần mềm desktop, chạy offline, giúp kế toán / chủ cửa hàng **rà soát dữ liệu xuất từ KiotViet**: đọc tệp Excel, đối soát hai tệp với nhau, kiểm tra từng dòng theo tiêu chí, và hiện các **phát hiện cần xác minh**.

**Mục tiêu có hai vế, thiếu một vế là chưa đạt:**

1. **Làm được nghiệp vụ thật.** Các nghiệp vụ ở §6 là việc phần mềm phải thực hiện được từ đầu tới cuối trên tệp KiotViet thật.
2. **Không cố định vào một nghiệp vụ.** Mỗi nghiệp vụ được dựng bằng các bước chung và cấu hình của người dùng. Nghiệp vụ khác, hay cùng nghiệp vụ nhưng đổi quy tắc, thì sửa cấu hình, không sửa code.

Khi một nghiệp vụ ở §6 chưa dựng được, cách xử lý là bổ sung **khả năng chung** cho các bước, không viết bước riêng cho nghiệp vụ đó.

Nguyên tắc:

1. Công cụ hỗ trợ rà soát; không thay quyết định của kế toán, không kết luận gian lận hay vi phạm.
2. Không sửa dữ liệu trên KiotViet, không sửa tệp Excel gốc, không phát hành / điều chỉnh hóa đơn.
3. Không kết luận vượt quá bằng chứng trong tệp đầu vào (§9).
4. Người dùng tự dựng quy trình rà soát từ các bước có sẵn, không viết code.
5. Mọi kết quả truy được về tệp (SHA-256, sheet, dòng, cột), phiên bản quy trình và phiên bản cấu hình.
6. Trống ≠ 0 ≠ không hợp lệ ≠ không áp dụng.
7. Dữ liệu workbook không rời máy.

## 2. Phạm vi

### 2.1 Trong phạm vi (MVP)

- Nguồn là **một tệp Excel** (một ngày hoặc nhiều ngày), hoặc **một thư mục** nhiều tệp: chạy từng ngày riêng (CR-042), hoặc gộp các ngày trong khoảng đã chọn vào một lần chạy (CR-044, chưa làm). Kỳ là kỳ dương lịch.
- Các nghiệp vụ ở §6, gồm trả hàng và mua lại, kể cả khi đơn gốc khác ngày (CR-044, chưa làm).
- Người dùng khai báo cột cho từng loại tệp: báo cáo cuối ngày KiotViet, hóa đơn chi tiết, tệp trả hàng, hoặc bất kỳ tệp bảng nào.
- Quy trình dạng sơ đồ gồm các bước: Bấm chạy, Tệp Excel, Thư mục Excel, Lọc bảng, Gom nhóm, Tính tổng, Ghép bảng và Phân loại (CR-044, chưa làm), Đối soát (hai tệp), Kiểm tra (bộ tiêu chí).
- Chạy thử bản đang sửa; chạy phiên bản đã lưu; lưu lần chạy; xem lại và xác minh phát hiện.
- Đăng nhập bằng tài khoản, phân quyền theo permission, chạy offline tối đa 7 ngày.

### 2.2 Ngoài phạm vi

- Xác minh tiền thực nhận: sao kê ngân hàng, sổ quỹ, ví điện tử, COD. Sao kê ngân hàng là đề xuất riêng, ngoài MVP (`docs/change-requests/off-direction/CR-017-…`).
- Tự chạy khi thư mục có tệp mới (`off-direction/CR-013-…`).
- OCR bill giấy; kê khai thuế; nối API KiotViet.
- Hạch toán hủy / trả hàng xuyên kỳ (ghi giảm doanh thu, thuế, điều chỉnh hóa đơn). Kiểm tra phương thức thanh toán của đơn trả khác ngày thì có (§6.2).
- Bước viết code, HTTP, plugin trong quy trình.
- Đồng bộ cấu hình lên cloud (CR-031, chưa duyệt). Gửi một bản sao quy trình cho tài khoản khác thì có (§5.1, CR-040); không có quy trình dùng chung.

## 3. Người dùng và quyền

- Đăng nhập bằng tài khoản do chủ dự án cấp trên portal. App nhận **vé ký Ed25519**, hạn 7 ngày, làm mới khi mở app và mỗi 6 giờ khi có mạng. Lần đăng nhập đầu cần mạng.
- Phân quyền theo **permission**; vai trò chỉ là mẫu gán sẵn.

| Permission | Cho phép |
|---|---|
| `workflow.view` | Xem quy trình, sơ đồ, cấu hình |
| `workflow.edit` | Tạo / sửa / đổi tên / lưu trữ quy trình, khai báo cột; gửi bản sao quy trình (CR-040) |
| `workflow.run` | Chạy, chạy thử, lưu lần chạy, đổi trạng thái phát hiện (tạm, Q-20.20); nhận bản sao quy trình được gửi (CR-040) |
| `run.view` | Xem lần chạy đã lưu và phát hiện |
| `run.export` | Xuất kết quả (chưa có lệnh) |
| `config.reconcile.edit` | Sửa cấu hình đối soát |
| `config.criteria.edit` | Sửa bộ tiêu chí, thư viện tiêu chí |
| `settings.edit` | Cài đặt (chưa có lệnh) |
| `license.view` | Xem thông tin giấy phép |

- Mẫu vai trò: owner / admin = tất cả; account = xem, chạy, xem lần chạy, xuất, giấy phép; sale / online_sale = xem, xem lần chạy, giấy phép.
- **Chế độ chỉ xem** khi vé hết hạn mà không làm mới được, tài khoản bị chặn, hoặc đồng hồ máy lùi quá 5 phút: chỉ còn `run.view` và `license.view`.
- Nhiều tài khoản trên một máy dùng chung dữ liệu máy; nhật ký ghi id tài khoản.

**AC-LIC-001** Mọi lệnh của app kiểm permission ở lõi, không chỉ ẩn nút.
**AC-LIC-002** Không có vé hợp lệ thì chỉ thấy màn đăng nhập.
**AC-LIC-003** Vé, mật khẩu không bao giờ ghi vào log.

## 4. Khái niệm

| Khái niệm | Nghĩa |
|---|---|
| Quy trình | Một sơ đồ rà soát có tên, mã; Đang dùng hoặc Đã lưu trữ (không xóa hẳn) |
| Phiên bản | Một sơ đồ đã lưu của quy trình (v1, v2…) |
| Bước | Một nút trên sơ đồ, lấy từ danh mục đóng (§5.2) |
| Định nghĩa | Cấu hình có phiên bản mà bước đọc: khai báo cột (`SOURCE_SCHEMA`), cấu hình đối soát (`RECONCILE_SET`), bộ tiêu chí (`CRITERIA_SET`), tiêu chí thư viện (`CRITERION`) |
| Lần chạy | Một lần thực thi một phiên bản với các tệp cụ thể |
| Phát hiện | Một cảnh báo cần người xác minh, có mức độ, lý do, nguồn |

## 5. Yêu cầu chức năng

### 5.1 Quản lý quy trình (WF-FR-015)

- Danh sách quy trình: tìm theo tên / mã, "Hiện đã lưu trữ"; thẻ hiện phiên bản mới nhất, lần chạy gần nhất, số lần chạy.
- Tạo quy trình mới (tên 1–80 ký tự, không trùng quy trình chưa lưu trữ), nhân bản, đổi tên, lưu trữ, đưa lại. Mỗi việc ghi sự kiện.
- Trang quy trình có 4 tab: Tổng quan (số lần chạy, tỷ lệ xong không lỗi, thời gian trung bình), Sơ đồ, Phiên bản, Lịch sử.
- Phiên bản cũ: Xem, Sửa, **Khôi phục** (= tạo phiên bản mới chép từ bản đó).
- **Gửi cho người khác** (CR-040): gửi bản sao độc lập của phiên bản đang xem tới mã nhận riêng của tài khoản kia. Trước khi gửi, hộp hiện mọi chữ có trong bản gửi. Người nhận bấm **Nhận** ở **Được gửi** thì có quy trình mới cùng cấu hình riêng; trùng tên thì thêm " (2)". Bản gửi không có tệp, kết quả chạy, nháp, vé hay tên tác giả.
- Công tắc **Cho phép chia sẻ quy trình** mặc định tắt; tắt thì không gửi, không nhận và mã không tìm được. Quyền và công tắc do máy chủ kiểm.
- Bản nhận được kiểm toàn bộ trước khi lưu, lưu trong một giao dịch: hỏng, thiếu cấu hình hoặc tạo từ bản app mới hơn thì từ chối, không lưu dở.

### 5.2 Sơ đồ và trình sửa (WF-FR-001, WF-FR-007)

Danh mục bước:

| Bước | Vào | Ra | Làm gì |
|---|---|---|---|
| Bấm chạy | — | tín hiệu | Điểm bắt đầu, đúng một |
| Tệp Excel | tín hiệu | bảng | Đọc một tệp theo khai báo cột |
| Lấy cả thư mục (CR-046, chưa làm) | tín hiệu | danh sách tệp | Đọc các tệp trong một thư mục theo khai báo cột, không xét tên tệp (§5.11) |
| Gộp các tệp (CR-046, chưa làm) | danh sách tệp | bảng đã gộp, đơn trùng | Nối các tệp thành một bảng; mỗi đơn lấy từ một tệp (§5.11) |
| Thư mục Excel | tín hiệu | bảng | Bước cũ, chọn tệp theo ngày trong tên. Khi có hai bước trên thì chỉ mở và chạy quy trình cũ |
| Lọc bảng | bảng | bảng | Giữ cột đã chọn và dòng có giá trị đã chọn |
| Gom nhóm | bảng | bảng | Gom dòng theo 1–5 cột; mỗi cột còn lại: Bỏ / Lấy 1 lần / Cộng dồn / Gộp chữ |
| Tính tổng | bảng trái (bắt buộc), bảng phải | bảng một dòng | Mỗi tổng cộng các cột Tiền hoặc Số lượng đã chọn |
| Ghép bảng (chưa làm) | bảng trái, bảng phải | bảng | Nối mỗi dòng trái với các dòng phải thỏa điều kiện (§5.12) |
| Phân loại (chưa làm) | bảng | một bảng cho mỗi loại | Gắn loại do người dùng đặt cho từng dòng (§5.13) |
| Đối soát | bảng trái, bảng phải | bảng đối soát, kết quả | Ghép hai bảng theo cột khóa, so các cột |
| Kiểm tra | đúng một: bảng hoặc bảng đối soát | kết quả | Áp bộ tiêu chí lên từng dòng |

- **Tên bước mới** (CR-046 §6; mã bước không đổi): Bấm chạy → Bắt đầu; Tệp Excel → Lấy một tệp Excel; Lọc bảng → Lọc dòng, chọn cột; Gom nhóm → Gom dòng; Ghép bảng → Dò và ghép bảng; Đối soát → Đối soát hai bảng; Kiểm tra → Kiểm tra điều kiện. Các mục khác của spec còn dùng tên cũ.
- Mỗi bước có dấu **?** ở danh mục, khung thuộc tính và đầu hộp cấu hình: rê vào thì hiện khi nào dùng, giống gì trong Excel; bấm thì giữ tới khi bấm chỗ khác. Trong đó có nút mở trang hướng dẫn bằng trình duyệt; địa chỉ cố định trong lõi, không mang dữ liệu người dùng (CR-046 §7).
- Nối cổng khác kiểu, đồ thị có vòng, thiếu tham số bắt buộc, thiếu Bấm chạy, bước không tới được: bị từ chối kèm vị trí bước và mã lỗi ổn định. Giới hạn 100 bước, 400 dây, tên 80 ký tự.
- Bước cũ "Gộp kết quả", "Lưu lần đối soát" chỉ còn để mở sơ đồ cũ, không thêm được.
- Trình sửa: kéo bước từ danh mục, kéo nền để di chuyển, thu phóng (Ctrl + lăn chuột / Ctrl + = − 0), thả dây lên bước để nối. Nhãn Hợp lệ / n lỗi do lõi kiểm.
- Mặc định chữ thường cho người không chuyên kỹ thuật; mã và tham số thô chỉ hiện ở chế độ "Kỹ thuật".
- Lưu: **Lưu nháp** (giữ bản đang sửa, lưu được cả khi còn lỗi, không dùng khi chạy); **Lưu** (ghi đè phiên bản đang sửa); **Tạo phiên bản mới**. Ctrl+S / Ctrl+Shift+S.
- Màn xem sơ đồ chỉ đọc; bấm bước mở cấu hình của nó ở chế độ chỉ xem, nút bút để sửa.

### 5.3 Tệp Excel và khai báo cột (FR-IMPORT-003, WF-FR-016)

- Cách đọc: theo tên cột (tự dò dòng tiêu đề trong 20 dòng đầu), theo vị trí cột, hoặc preset báo cáo cuối ngày KiotViet.
- Mã ngắn (BC, HDCT…) do người dùng đặt. App không tạo sẵn loại tệp.
- Kiểu cột: Chữ, Mã, Tiền (đồng, số nguyên), Số lượng, Phần trăm, Ngày giờ. Kiểu chỉ được **gợi ý** từ tên cột và tối đa 200 dòng đầu; người dùng xác nhận.
- Ô không đọc được theo kiểu → **không hợp lệ** kèm mã (`MONEY_NOT_WHOLE`, `MONEY_NOT_A_NUMBER`, `NOT_A_DECIMAL`, `NOT_A_DATE_TIME`, `CELL_ERROR`). Không bao giờ đổi thành 0 hay trống.
- Bộ lọc dòng "Chỉ giữ dòng có [cột] [bắt đầu bằng / có giá trị] …", có nút thử trên tệp mẫu; dòng bị bỏ được đếm và liệt kê vị trí, không hiện giá trị ô.
- Báo cáo cuối ngày (WF-FR-016, CR-038): nhận hai mẫu KiotViet theo ô tiêu đề cột mã ("Mã chứng từ" hoặc "Mã giao dịch"); trường mẫu không có thì trống, không phải 0. Tệp ra nhiều bảng: **Chứng từ** (dòng HD…, TH…, CHHD…) và các bảng tổng (mặc định: Tổng toàn bộ; Tổng theo phương thức · Hóa đơn; Tổng theo phương thức · Trả hàng). Dòng tổng chia theo nhóm dòng (Tổng phần / Phương thức / Tài khoản × Hóa đơn / Trả hàng); người dùng bật / tắt bảng, chọn nhóm dòng và cột, thêm bảng (tối đa 8). Tên phương thức thanh toán KiotViet in ở cột mã, phía trên các chứng từ; người dùng khai danh sách này (mặc định TM, CK, Ví, Thẻ, Khác), lõi quét theo đó. Dòng tiêu đề chỉ có nhãn và dòng không thuộc bảng nào đang dùng được liệt kê với lý do.
- Các bước Lọc bảng, Gom nhóm, Tính tổng, Đối soát, Kiểm tra có ô **Bảng** khi nhận trực tiếp từ một Tệp Excel nhiều bảng; để trống = bảng Chứng từ (`documents`, hoặc `main` với cột tự khai báo); bảng đã chọn hoặc bảng Chứng từ đang tắt → `TABLE_UNKNOWN`, không tự sang bảng khác. Chi tiết tệp có một tab cho mỗi bảng. Phương thức thanh toán của hóa đơn = nhãn nhóm gần nhất phía trên (`TM`, `CK`, `Ví`, `Thẻ`, `Khác`); không có nhóm → trống kèm `PAYMENT_GROUP_UNKNOWN`. Đây là nơi báo cáo **liệt kê**, không chứng minh tiền đã nhận.
- Kiểm tra tệp (FR-IMPORT-003): đọc được, đúng định dạng, có sheet, có tiêu đề / cấu hình cột hợp lệ; tệp hỏng, quá lớn, có macro / công thức độc hại bị từ chối an toàn.
- Không thực thi macro, liên kết ngoài, nội dung động.

### 5.4 Lọc bảng, Gom nhóm, Tính tổng

- **Lọc bảng**: không đổi giá trị; mỗi dòng giữ nguồn gốc. Lỗi `FILTER_COLUMN_UNKNOWN`, `FILTER_ROWS_INCOMPLETE`. Lọc thêm được theo khoảng ngày của một cột Ngày giờ, tính cả hai đầu; dòng trống hoặc sai ngày được liệt kê và lần chạy ghi là chưa đầy đủ (CR-046, chưa làm).
- **Gom nhóm**: mỗi nhóm một dòng, giữ danh sách dòng Excel gốc.
  - Lấy 1 lần: giá trị đầu tiên không trống; các dòng khác nhau → chưa đủ dữ liệu (`GROUP_VALUE_MISMATCH`).
  - Cộng dồn: chỉ Tiền / Số lượng; ô trống hoặc không hợp lệ → ô của nhóm chưa đủ dữ liệu.
  - Gộp chữ: các chữ khác nhau nối bằng ", ".
  - Dòng trống ở cột nhóm: không vào nhóm nào, liệt kê `GROUP_KEY_MISSING`.
  - Đếm số dòng; Nhỏ nhất, Lớn nhất cho Tiền, Số lượng, Ngày giờ, mỗi phép một cột riêng cạnh cách lấy của cột, có ô trống thì chưa đủ dữ liệu; cột Ngày giờ gom được theo ngày hoặc theo tháng (CR-046 §3.5).
  - Tách thành cột (CR-046 §3.5): 1–12 giá trị người dùng khai của một cột Chữ hoặc Mã, mỗi giá trị một cột cộng dồn hoặc đếm; giá trị lạ vào cột "Ngoài danh sách" và được nêu tên. Không có dòng của một giá trị thì ô trống; dòng trống ở cột tách, hoặc trống số tiền, thì chưa đủ dữ liệu.
- **Tính tổng**: tối đa 50 tổng, mỗi tổng tối đa 20 cột cùng kiểu (Tiền hoặc Số lượng), từ bảng trái hoặc phải; không làm tròn; ô trống / không hợp lệ → tổng đó không có giá trị (`TOTALS_VALUE_UNKNOWN`, liệt kê dòng); bảng rỗng → 0 kèm `TOTALS_NO_ROWS` (chờ Q-34.2). Chỉ cộng, không so; bước Kiểm tra phía sau so các tổng.

### 5.5 Đối soát hai tệp

- Ghép hai bảng theo 1–5 cặp cột khóa; khóa chữ / mã có tùy chọn bỏ khoảng trắng, không phân biệt hoa thường; khóa số so theo giá trị.
- Mã lặp ở một bên: báo lặp, không gộp ngầm; hoặc chọn "Cộng các dòng cùng mã" cho bên đó. (CR-037 đề xuất thay bằng "tổng theo mã" trong từng vế phép so.)
- Phép so tiền / số: vế trái và vế phải là tổng có dấu của tối đa 10 cột; so bằng tuyệt đối, **chênh lệch cho phép = 0**; chênh lệch = trái − phải. Phép so chữ: bằng, có tùy chọn khoảng trắng / hoa thường. Ô trống mặc định là chưa đủ dữ liệu.
- Nhóm phép so: mỗi nhóm có cột "Kết quả · ‹tên›".
- Bảng đối soát: mỗi mã một dòng; cột "Có ở" (`BOTH` / `LEFT_ONLY` / `RIGHT_ONLY`); mỗi phép so có trái, phải, chênh lệch, Đúng / Sai / Không xác định; kết quả chung `FULL_MATCH` / `PARTIAL_MATCH` / `NO_MATCH` / `INSUFFICIENT_DATA`.
- Tự báo (tùy chọn): mã chỉ có ở một tệp; phép so không khớp (`COMPARISON_MISMATCH`); nhóm không khớp (`GROUP_MISMATCH`). Phép so tự báo chưa dùng chính thức tới khi có golden test được duyệt.
- Hai bảng đều có dòng mà không mã nào khớp: một phát hiện `NO_COMMON_KEYS` "Hai bảng không khớp mã nào, có thể khác ngày hoặc khác cửa hàng", thay cho một phát hiện mỗi mã; bảng đối soát vẫn đủ dòng (CR-046 §5, chưa làm).
- Hộp cấu hình chia bước, nút ‹ › để chuyển bước; lỗi báo bằng toast.

**AC-REC-001** Mã chỉ có ở một bên là chưa đủ dữ liệu, không phải "lệch".
**AC-REC-002** Không gộp ngầm dòng trùng mã.
**AC-REC-003** Hiện trái, phải, chênh lệch cho mỗi phép so.

### 5.6 Bộ tiêu chí "Nếu – thì"

- **Tiêu chí**: một câu hỏi đúng / sai trên một cột (chứa từ khóa, bằng, là một trong, bắt đầu / kết thúc bằng, khớp mẫu `*` `?`, có giá trị, để trống, so số với cột / hằng số / tổng có dấu tối đa 3 số hạng). Không regex.
- Logic ba giá trị Đúng / Sai / Không xác định. Ô trống / lỗi mặc định là không xác định, đổi được trong phần "Thêm".
- **Quy tắc**: Nếu [điều kiện nối VÀ / HOẶC, VÀ xét trước] Thì [tiêu chí phải đúng / phải sai] Ngược lại thì [tiêu chí phải đúng / phải sai]; có mức độ (Lỗi / Cảnh báo / Thông tin).
- **Quy tắc lồng**: một quy tắc nêu ở nhánh Thì / Ngược lại của quy tắc khác chỉ được xét khi nhánh đó áp dụng. Không vòng, mỗi quy tắc chỉ lồng ở một nơi. Trên giao diện, quy tắc con là thẻ riêng ngay dưới thẻ cha; nhánh chỉ nêu tên.
- Mọi quy tắc gốc đều được xét theo thứ tự danh sách; nhiều quy tắc không đạt trên một dòng → một kết quả, mức cao nhất. Thứ tự đổi bằng kéo thả hoặc ↑ / ↓ trong cùng cấp.
- Gặp kết quả không xác định → cả lần chạy dừng, liệt kê tối đa 100 chỗ (dòng, cột, tiêu chí, quy tắc, lý do), không hiện giá trị ô.
- **Thư viện tiêu chí** dùng chung toàn app; bộ giữ bản sao; sửa tiêu chí thư viện cập nhật mọi bộ đang dùng sau khi cảnh báo nơi dùng; xóa = lưu trữ.
- Giới hạn: 200 tiêu chí, 200 quy tắc, 50 điều kiện và 50 tiêu chí đích mỗi quy tắc.
- Bộ dạng cũ (`EXPRESSION`, `CLASSIFY`, `RULES`, `PREFIX_TABLE`, `DECISION_TABLE`) vẫn chạy, chỉ mở để xem.
- Từ khóa SALE (AC-DG-001): không phân biệt hoa thường, khớp cả từ (`SALEM`, `WHOLESALE` không khớp).
- Câu báo trung tính, sinh từ tên tiêu chí khi để trống; không chứa giá trị ô.

### 5.7 Chạy và kết quả (WF-FR-003, WF-FR-004)

- Thực thi theo thứ tự topo; bước lỗi → bước phụ thuộc `SKIPPED`; lần chạy `COMPLETED` / `PARTIAL` / `FAILED`, không hiện là xong khi chưa xong.
- **Chạy thử** bản đang sửa: không lưu gì. **Chạy phiên bản đã lưu**: kết quả trong bộ nhớ; "Lưu lần đối soát" (hoặc "Luôn lưu khi chạy") chạy lại với cùng phiên bản và tệp (SHA-256 phải khớp) rồi lưu. Tệp đổi → `FILE_CHANGED`; cấu hình đổi → `DEFINITION_CHANGED`.
- Mỗi lần chạy lưu: phiên bản quy trình, phiên bản từng định nghĩa, SHA-256 từng tệp. Cùng dữ liệu + cùng phiên bản → cùng kết quả.
- Từng bước hiện trạng thái, số bản ghi vào / ra, mã lỗi; bảng của bước (Lọc bảng 500 dòng đầu, Gom nhóm, Tính tổng, Đối soát, Kiểm tra). Nhật ký bước không chứa giá trị ô.
- Phát hiện của mọi bước Kiểm tra và Đối soát được gom tự động.
- Ký hiệu ✓ khớp, ✗ lệch, ? chưa đủ dữ liệu, luôn kèm chữ / ký hiệu, không chỉ màu.

### 5.8 Xác minh phát hiện (FR-REVIEW-002, FR-REVIEW-003)

- Phát hiện có: mã quy tắc, mức độ, câu báo, giá trị mong đợi / thực tế / chênh lệch khi có, nguồn (tệp, sheet, dòng), phiên bản định nghĩa.
- Trạng thái xử lý (FR-REVIEW-002): Mới phát hiện (`OPEN`), Đang xác minh (`REVIEWED`), Đã xử lý (`RESOLVED`), Không phải sai lệch (`IGNORED`); mỗi lần đổi ghi lịch sử.
- Ghi chú (FR-REVIEW-003): lý do xác minh, kết quả xử lý.
- Đổi trạng thái không sửa dữ liệu nguồn hay kết quả đã lưu.

### 5.9 Cài đặt và thông báo

- Cài đặt (menu tài khoản): quản lý cấu hình đối soát và bộ tiêu chí ngoài quy trình.
- Lỗi đọc / lưu / chạy và "Đã lưu…" báo bằng toast (góc dưới phải, tự tắt sau 3 giây, có nút Đóng). Trạng thái lâu dài (chưa lưu, chỉ xem, chạy thử) hiện trong trang.

### 5.10 Xuất kết quả (chưa làm)

- Xuất Excel kết quả lần chạy; giá trị bắt đầu bằng `=`, `+`, `-`, `@`, tab, CR phải được mã hóa an toàn (chống formula injection). Cần permission `run.export`.

### 5.11 Nhiều ngày và nhiều tệp (WF-FR-017, CR-044, CR-046)

Bản 0.4.0 còn chọn tệp theo ngày trong tên (CR-044). Dưới đây là hành vi theo CR-046. Đã làm, trên bước Thư mục Excel hiện có: nêu tệp không đọc, đọc trước ngày và số dòng của từng tệp, cột "Ngày bán". Đã làm thành bước mới: Lấy cả thư mục, Gộp các tệp với cách dừng để chọn tệp, chạy cả kỳ. Lọc theo khoảng ngày chọn khi chạy. Chưa làm: tách đơn ra kiểm tra sau, chạy từng ngày, thêm cột vào khai báo khi bước sau dùng.

- Đọc được một tệp nhiều ngày, hoặc một thư mục nhiều tệp. Ngày lấy từ cột ngày trong dữ liệu, với báo cáo cuối ngày là "Ngày bán". Tên tệp không quyết định ngày.
- **Gộp các tệp** là một bước riêng. Thêm cột Tên tệp và Ngày giao dịch. Tệp dư cột thì tạo thêm cột; ô của tệp không có cột đó là "tệp không có cột này", khác ô trống và khác 0. Dùng một cột thêm ở bước sau thì app thêm cột đó vào khai báo cột, không bắt buộc.
- **Tệp không đọc** (hỏng, bỏ chọn, bị loại theo tên) luôn được nêu tên ở kết quả và Lịch sử. Ngày nằm trong tệp đó là "Chưa đầy đủ" (tệp hỏng: mọi ngày), và mã một phía của ngày đó là chưa đủ dữ liệu. Tệp loại khác trong cùng thư mục, bị loại theo tên, chỉ được nêu tên.
- Hộp chạy có **Từ ngày – Đến ngày** cho từng bước Lọc. Khoảng của hóa đơn và của phiếu trả đặt riêng được.
- Chạy **từng ngày** hoặc **cả kỳ**, chọn ở bước bắt đầu. Đơn trống hoặc sai ngày được nêu ở mọi lần chạy, và lần chạy ghi là chưa đầy đủ.
- **Đơn có ở nhiều tệp**, xét theo cả đơn:
  - Nội dung giống hệt: giữ một, bản kia vào cổng Đơn trùng.
  - Khác nội dung: dừng để người dùng chọn tệp (mặc định), hoặc tách mọi bản ra cổng Đơn trùng. Khi dừng, từng đơn chọn được "Chưa biết, tách đơn này ra kiểm tra sau".
  - Tổng, nhóm, phép ghép, đối soát và kiểm tra bị đơn đang tách chạm tới thì chưa đủ dữ liệu (`DUPLICATE_HELD`), không ra số thiếu hay "chỉ có ở một tệp". Xuất Excel ghi số đơn đang tách.
- Mỗi dòng giữ tệp, sheet, số dòng gốc.

### 5.12 Ghép bảng (WF-FR-018, CR-044, chưa làm)

- Người dùng chọn: 1–5 cặp cột khóa; điều kiện thêm giữa cột trái và cột phải (bằng, khác, lớn hơn, nhỏ hơn); độ lệch giờ tối đa về trước và về sau; cột lấy ra và tên của chúng.
- Trả về **mọi** dòng phải thỏa điều kiện, không tự chọn một dòng. Có cột cho biết số dòng khớp.
- Ba trường hợp tách riêng: có khớp, không tìm thấy, không ghép được vì khóa trống hoặc không hợp lệ. Không mất dòng trái nào.
- Bước chỉ nối dữ liệu, không kết luận đúng sai.

### 5.13 Phân loại (WF-FR-019, CR-044, chưa làm)

- Người dùng đặt tên cột kết quả, tên từng loại, điều kiện và thứ tự. Điều kiện dùng mọi cột của bảng vào và các phép so của §5.6, thêm phép **cùng ngày / khác ngày** giữa hai cột ngày giờ.
- Một loại nhận nhiều từ khóa; khớp một từ là đủ.
- Dòng nhận loại đầu tiên khớp. Không khớp thì vào **Chưa phân loại**; thiếu dữ liệu để xét thì vào **Chưa đủ dữ liệu**.
- **Mỗi loại là một nhánh ra** nối được vào bước khác. Có thêm nhánh **Tất cả**.
- Nối nhiều bước Phân loại để có nhiều cách phân loại cùng lúc trên một dòng.

### 5.14 Kiểm tra theo nhóm dòng (WF-FR-020, CR-044, chưa làm)

- Bước Kiểm tra có thêm lựa chọn xét theo nhóm: người dùng chọn cột nhóm, và nhóm đạt khi **mọi dòng đạt** hoặc khi **ít nhất một dòng đạt**.
- Không có dòng nào đạt nhưng có dòng chưa đủ dữ liệu: cả nhóm là chưa đủ dữ liệu.
- Mỗi nhóm không đạt tạo một phát hiện, kèm danh sách các dòng đã xét.

## 6. Nghiệp vụ phải thực hiện được

Mỗi nghiệp vụ dưới đây phải chạy được từ đầu tới cuối bằng các bước ở §5. Quy tắc, tên loại, từ khóa, tên cột và khoảng giờ là **cấu hình của người dùng**, không nằm trong code.

### 6.1 Đối chiếu, giảm giá, thanh toán

Các nhóm kiểm tra trong `business-rules.md` (BC01–BC09 đối chiếu báo cáo cuối ngày với hóa đơn, DG01–DG06 giảm giá / SALE, TC01–TC08 thanh toán / công nợ, TN / CH phân loại đơn) **không còn là luật cài sẵn**. Người dùng dựng chúng bằng quy trình: Tệp Excel → (Lọc bảng / Gom nhóm / Tính tổng) → Đối soát / Kiểm tra.

- Ví dụ BC02: Tệp HDCT → Gom nhóm theo Mã hóa đơn → Đối soát với BC theo mã → phép so tổng tiền.
- Ví dụ luật SALE R1–R3 của chủ dự án: bộ tiêu chí "Nếu – thì" trên HDCT đã gom theo đơn.

### 6.2 Trả hàng và mua lại (NV-TH, chủ dự án mô tả và chốt 24/12/2026)

**Bối cảnh.** Cuối ngày nhân viên nộp tiền theo từng phương thức thanh toán tính từ KiotViet. Khách trả hàng, có thể mua đơn khác, nên phương thức ghi trên các đơn phải khớp nhau thì số nộp mới đúng.

**Dữ liệu.** Tệp hóa đơn chi tiết và tệp trả hàng. Mỗi phiếu trả hoặc hóa đơn có số tiền theo từng phương thức: Tiền mặt, Thẻ, Ví, Chuyển khoản.

| Từ | Nghĩa |
|---|---|
| Phiếu trả | Phiếu có hoàn tiền trong tệp trả hàng; trả một phần hoặc trả hết |
| Đơn gốc | Hóa đơn bị trả, theo cột Mã hóa đơn của phiếu trả |
| Đơn mua mới | Hóa đơn khác đơn gốc, cùng khách, có giờ lệch với phiếu trả trong khoảng người dùng chọn, trước hoặc sau |

**Quy tắc**

| Mã | Khi | Phải đúng |
|---|---|---|
| NV-TH-01 | Không có đơn mua mới, đơn gốc **cùng ngày** | Phương thức hoàn trùng phương thức đơn gốc: với từng phương thức, tiền hoàn ≤ tiền đơn gốc đã thu |
| NV-TH-02 | Không có đơn mua mới, đơn gốc **khác ngày** | Không yêu cầu trùng phương thức |
| NV-TH-03 | Có đơn mua mới, tổng mua **≥** tổng hoàn | Đơn mới có phần thanh toán cùng phương thức đã hoàn: với từng phương thức, tiền mua ≥ tiền hoàn. Phần còn lại tùy khách |
| NV-TH-04 | Có đơn mua mới, tổng mua **<** tổng hoàn | Phần chênh lệch hoàn lại khách bằng **tiền mặt**: với từng phương thức khác tiền mặt, tiền hoàn = tiền mua |
| NV-TH-05 | Có nhiều đơn mua mới phù hợp | Chỉ cần **một** đơn đạt NV-TH-03 hoặc NV-TH-04 |
| NV-TH-06 | Có đơn mua mới, tổng mua **≥** tổng hoàn, **và** đơn gốc cùng ngày | Kiểm cả đơn mua mới (NV-TH-03) **và** đơn gốc (NV-TH-01). Mua ít hơn trả thì chỉ theo NV-TH-04, không so với đơn gốc |

- Khác phương thức là **sai** theo quy tắc: mức Lỗi, câu báo "Không khớp theo quy tắc đã cấu hình".
- Đơn gốc không có trong dữ liệu đã nạp: "Chưa đủ dữ liệu", **không** coi là khác ngày. Phần kiểm đơn mua mới vẫn chạy.
- Phiếu trả không có mã khách: "Chưa đủ dữ liệu" cho phần đơn mua mới, không coi là không mua.
- Phiếu chuyển hoàn và đơn không gọi được khách thuộc phần đối chiếu báo cáo cuối ngày, không thuộc nghiệp vụ này.
- Vì sao NV-TH-04 không so với đơn gốc: khách mua lại ít hơn thì shop phải bù phần chênh lệch, và phần bù luôn là tiền mặt, dù đơn gốc trả bằng phương thức nào.
- Có nhiều đơn mua mới thì xét từng đơn theo đúng trường hợp của đơn đó (≥ hay <), rồi áp NV-TH-05.
- Nhiều phiếu trả cho cùng một đơn gốc: chưa có quy tắc, chờ tệp mẫu. Gặp trường hợp này thì báo "Dữ liệu chưa đủ để kết luận", không tự cộng.

**Ví dụ**

| Phiếu trả | Đơn mua mới | Kết quả |
|---|---|---|
| 700.000 tiền mặt | 1.000.000 = 700.000 tiền mặt + 300.000 ví | Đạt |
| 700.000 tiền mặt | 1.000.000 tiền mặt | Đạt |
| 700.000 tiền mặt | 1.000.000 ví | Sai: thiếu 700.000 tiền mặt |
| 500.000 ví + 200.000 tiền mặt | 500.000 ví | Đạt: chênh lệch 200.000 hoàn tiền mặt |
| 700.000 ví | 500.000 ví | Sai: chênh lệch 200.000 hoàn bằng ví |
| 500.000 ví + 200.000 tiền mặt, đơn gốc cùng ngày 700.000 ví | 500.000 ví | Đạt: phần bù 200.000 là tiền mặt, không so với đơn gốc |

**Người xem phải thấy** cho mỗi phiếu trả: hàng đã trả, số lượng, tiền hoàn, phương thức; đơn gốc và các đơn mua mới với đủ sản phẩm, tiền, phương thức; quy tắc nào đạt, quy tắc nào sai.

**AC-TH-001** Sáu quy tắc và sáu ví dụ trên cho đúng kết quả, chỉ bằng cấu hình.
**AC-TH-002** Đơn gốc ở ngày trước, nằm trong khoảng đã nạp, được tìm thấy và nhận đúng cùng ngày hay khác ngày.
**AC-TH-003** Mỗi phát hiện chỉ ra phiếu trả, đơn gốc, mọi đơn mua mới đã xét, tệp và dòng.

### 6.3 Phân loại đơn theo dấu hiệu người dùng đặt (NV-PL)

- Gắn loại cho đơn theo từ khóa trong Ghi chú, theo nhân viên hoặc bất kỳ cột nào. Ví dụ: giữ hàng cho khách, nhóm nhân viên bán online. Từ khóa do người dùng nhập ở bước Phân loại hoặc Kiểm tra; app không có sẵn danh sách.
- Mỗi loại đi tiếp vào bước kiểm tra riêng, hoặc được gom nhóm và tính tổng theo loại.

### 6.4 Nghiệp vụ khác

**AC-DYN-001** NV-TH và NV-PL đều dựng được từ cùng một danh mục bước, không có bước riêng cho nghiệp vụ nào.
**AC-DYN-002** Đổi khoảng giờ, thêm phương thức thanh toán, thêm loại, đổi từ khóa hoặc đổi quy tắc: người dùng tự làm trong app, không cần bản phát hành mới.
**AC-DYN-003** Code không chứa tên loại, từ khóa, tên phương thức hay quy tắc của NV-TH và NV-PL.
**AC-DYN-004** Một nghiệp vụ không liên quan tới trả hàng, trên tệp có cột khác, dựng được bằng Ghép bảng và Phân loại.

### 6.5 Trạng thái duyệt

Ngữ nghĩa, điều kiện áp dụng và trạng thái duyệt của từng nhóm theo `business-rules.md`. NV-TH do chủ dự án chốt, chưa được kế toán duyệt. Luật do người dùng tạo là cấu hình cá nhân, **không** phải quy tắc kế toán đã duyệt. Chưa có golden data được kế toán duyệt thì không tuyên bố production-ready (`AGENTS.md` §9.3).

## 7. Yêu cầu phi chức năng

- **Dễ dùng**: thuật ngữ nghiệp vụ, lỗi nói nguyên nhân và cách sửa, cấu hình có xem trước trên tệp mẫu, mọi hộp có nút Đóng.
- **Tin cậy**: không đổi tệp gốc; lần chạy lỗi không hiện là xong; kết quả tái lập được từ tệp và phiên bản đã lưu.
- **Hiệu năng**: mục tiêu đo được 200 000 + 100 000 dòng chạy và lưu trong 16–24 giây trên máy văn phòng. Bảng kết quả ảo hóa, không giới hạn 500 dòng.
- **Bảo mật / riêng tư**: log không có tên khách, SĐT, địa chỉ, MST, giá trị ô, vé, mật khẩu; workbook không tải lên dịch vụ ngoài.
- **Truy vết**: lưu lịch sử chạy, thay đổi cấu hình (sự kiện kèm tác nhân), xác minh phát hiện; không xóa lần chạy / phát hiện cũ.
- **Cửa sổ**: lần đầu mở cỡ hợp lý, giữa màn hình; đóng thì lưu cỡ, vị trí, phóng to; lần sau khôi phục; vị trí ngoài màn hình thì về giữa.

## 8. Quy tắc dữ liệu

- Tiền là số nguyên theo đơn vị nhỏ nhất (VND: đồng); số lượng / phần trăm là số thập phân chính xác; không dùng số thực.
- Thiếu dữ liệu khác bằng 0; không hợp lệ khác không áp dụng.
- Không gộp bản ghi khi chưa có khóa và quy tắc gộp người dùng chọn.
- Không so hai chỉ tiêu chỉ vì tên cột giống nhau.
- Giờ theo giờ Việt Nam (+07:00), nêu rõ, không dùng múi giờ máy.

## 9. Giới hạn kết luận

| Tình huống | Có thể kết luận |
|---|---|
| Hai tệp có định nghĩa tương đương, đủ dữ liệu | Có / không có chênh lệch theo phép so |
| Chỉ có số tổng hợp | Chênh lệch tổng hợp; không chỉ ra hóa đơn gây ra |
| Mã chỉ có ở một tệp | Cần kiểm tra; không chứng minh mất hóa đơn |
| Đơn mua mới tìm theo khách và giờ | Có thể liên quan tới phiếu trả; KiotViet không ghi liên kết này nên không chứng minh được |
| Không có sao kê / sổ quỹ | Không xác minh được tiền thực nhận |
| Không có chính sách khuyến mại | Chỉ kiểm tra tính toán nội bộ; không kết luận vi phạm chính sách |

Câu báo dùng: "Chênh lệch cần kiểm tra", "Dữ liệu chưa đủ để kết luận — cần xác minh với chứng từ nguồn", "Không khớp theo quy tắc đã cấu hình".

## 10. Điều kiện phát hành

Theo `AGENTS.md` §13: golden data kế toán duyệt, UAT ký, không còn lỗi bảo mật nghiêm trọng / cao, đã thử nhập / xuất và sao lưu / khôi phục, kết quả tái lập được, có hướng dẫn sử dụng và kế hoạch quay lui. Việc còn thiếu ở `tasks.md`.
