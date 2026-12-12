# CR-004 — Đối soát theo đơn, dòng tổng của báo cáo cuối ngày, nhóm cột và luật giảm giá

| Thuộc tính | Giá trị |
|---|---|
| Mã | CR-004 |
| Ngày | 2026-12-06 |
| Người yêu cầu | Chủ dự án, sau khi dựng thử quy trình đối soát trên mẫu 3.12.2026 (06/12/2026) |
| Người phê duyệt | Chủ dự án. Quyết định D-1 … D-6 (§3) **đã chốt** 06/12/2026; đề xuất của agent P-1 … P-5 (§5) **đã duyệt** 06/12/2026 |
| Trạng thái | `APPROVED` 06/12/2026 (chủ dự án: "Duyệt cả 5"); triển khai theo W9 (WF-087 … WF-093) |
| Sửa đổi | `audit-workflow-spec.md` WF-FR-011, 012, 013; thêm WF-FR-016, 017 |
| Không thay đổi | `spec.md`, `business-rules.md`, `plan.md`, ADR-001..012, golden fixtures; ba trình đọc cũ và quy tắc CR-001 / RT01; cổng chạy theo bản ghim (CR-003) |

## 1. Yêu cầu (nguyên ý chủ dự án, 06/12/2026)

1. Đối soát phải dùng **cả 4 cột** Tiền mặt, Thẻ, Ví, Chuyển khoản để xác định phương thức thanh toán; Tiền mặt **không được ẩn** khỏi danh sách cột. Lọc cột cũ dựng cho bộ quy tắc đơn nhanh / đơn chậm nay không còn đúng.
2. Hóa đơn chi tiết có nhiều dòng cùng mã (vd. HD300382) phải **gom thành một hóa đơn hoàn chỉnh**; khi gom thì không còn Thành tiền từng dòng mà có thêm cột **Tổng tiền đơn**.
3. Tổng tiền của hóa đơn phải khớp báo cáo cuối ngày theo loại đơn: đơn nhanh (tại cửa hàng, hoặc online đã chuyển khoản / ví), đơn chậm (đơn tỉnh), đơn một phần (đã chuyển tiền hàng, phần còn lại ghi nợ). Nghiệp vụ thường so **Thực thu + Ghi nợ** của báo cáo cuối ngày với tiền của hóa đơn chi tiết; app vẫn để người dùng **tự cấu hình** phép so.
4. Báo cáo cuối ngày có **dòng tổng** xen giữa các chứng từ ("Hóa đơn: 301", "Khác", "TM", dòng tổng giảm giá…) làm sai cột khóa: cần cách loại bỏ hoặc đọc lại cho chuẩn.
5. Sau đối soát cần **bảng kết quả**: đơn nào sai, sai ở phép so nào, cột nào; đúng màu xanh, sai màu đỏ. Trả hàng cũng vậy (ghép Mã hóa đơn + Mã trả hàng).
6. Luật SALE / không giảm hai lần, theo từng mã hóa đơn: phân biệt **giảm giá sản phẩm** (Giảm giá %, Giảm giá — trên từng sản phẩm) và **giảm giá hóa đơn** (trên tổng tiền hóa đơn); người dùng tự gom các cột này thành nhóm trong thành phần cấu hình.

## 2. Đã kiểm tra trên mẫu 3.12.2026 (06/12/2026)

Đọc `HOA DON NGAY 3.12.26.xlsx` và `BAO CAO CUOI NGAY 3.12.26.xls` bằng trình đọc hiện có; chỉ đếm, không in giá trị ô.

| Kiểm tra | Kết quả |
|---|---|
| Tiền mặt có được đọc không | Có: cột R, 170 / 301 hóa đơn có tiền mặt khác 0. Bị "ẩn" chỉ vì danh sách **cột khóa** lọc kiểu Chữ / Mã (`keyColumns`, `lib/reconcileSet.ts`) và lõi từ chối khóa khác kiểu (`RECONCILE_KEY_TYPE_INVALID`) |
| Hóa đơn nhiều dòng | 161 / 301 hóa đơn có nhiều dòng hàng (658 dòng) |
| Σ Thành tiền theo mã | = Tổng tiền hàng của hóa đơn chi tiết 301 / 301; = cột M (Tổng tiền hàng) báo cáo cuối ngày 301 / 301; = cột V (Ghi nợ) chỉ 2 |
| Thực thu (U) + Ghi nợ (V) | = Doanh thu (P) + Thu khác (Q) ở 299 / 303 dòng chứng từ; = Σ Thành tiền ở 229 / 303 (lệch khi có giảm giá hóa đơn hoặc thu khác) |
| Loại đơn theo U / V | Ghi nợ = 0: 241; Thực thu = 0: 61; cả hai khác 0: 1 |
| Thanh toán trong hóa đơn chi tiết | Tiền mặt + Thẻ + Ví + Chuyển khoản = Khách đã trả 301 / 301; 2 hóa đơn nhiều phương thức; 61 hóa đơn không có khoản thanh toán |
| Cấu trúc báo cáo cuối ngày | Dòng tổng "Hóa đơn", rồi từng **nhóm thanh toán** (Khác, TM, CK, Ví) gồm dòng tổng + dòng tiêu đề + các chứng từ HD…; phần trả hàng chia nhóm tương tự. 303 dòng chứng từ HD cho 301 mã (có mã lặp, chưa rõ lý do) |
| Giảm giá dòng | 43 dòng có Giảm giá %; cả 43 đều có số ở cột Giảm giá (tiền giảm tương ứng). Không hóa đơn nào vừa giảm dòng vừa giảm hóa đơn |
| SALE | 103 dòng tên có "SALE"; không dòng nào có giảm giá |

Lõi đã có sẵn: gom theo mã (`group_key`, cột "giá trị của nhóm" tính một lần mỗi mã, cộng theo mã trong đối soát), phép so ± nhiều cột, ô trống tính là 0, bộ lọc dòng `row_filter` (chưa có giao diện; dòng bị lọc chỉ được đếm), tiêu chí theo dòng / nhóm với VÀ / HOẶC / KHÔNG.

## 3. Quyết định của chủ dự án (06/12/2026)

| # | Nội dung | Quyết định |
|---|---|---|
| D-1 | Cột Tiền mặt / 4 cột thanh toán | Không ẩn; sửa lõi để đối soát dùng được cả 4 cột |
| D-2 | Gom hóa đơn chi tiết | Gom theo mã hóa đơn; bảng theo đơn có cột **Tổng tiền đơn**, không còn Thành tiền từng dòng |
| D-3 | So với báo cáo cuối ngày | Phép so do người dùng cấu hình (thường: Thực thu + Ghi nợ so với tiền của đơn); app không cố định công thức |
| D-4 | Bảng kết quả | Mỗi đơn một dòng; từng phép so và cột liên quan; đúng xanh, sai đỏ |
| D-5 | Nhóm cột giảm giá | Người dùng tự gom cột thành nhóm: "Giảm giá sản phẩm" (Giảm giá %, Giảm giá), "Giảm giá hóa đơn" |
| D-6 | Luật SALE / giảm hai lần (theo từng mã hóa đơn) | Xem bảng dưới |

**D-6 — luật đã chốt** (sản phẩm có SALE = tên hàng chứa từ khóa SALE, không phân biệt hoa thường; dùng bộ từ khóa SALE đã có):

| Luật | Điều kiện | Kết quả |
|---|---|---|
| R1 | Sản phẩm có SALE **và** nhóm "Giảm giá sản phẩm" có giá trị | Không đạt — "Sản phẩm SALE có giảm giá trên sản phẩm" |
| R2 | Đơn có ít nhất một sản phẩm SALE **và** "Giảm giá hóa đơn" ≠ 0 | Không đạt — "Đơn có sản phẩm SALE nhưng có giảm giá hóa đơn" |
| R3 | Sản phẩm không SALE **và** nhóm "Giảm giá sản phẩm" có giá trị **và** "Giảm giá hóa đơn" ≠ 0 | Không đạt — "Giảm giá hai lần (sản phẩm và hóa đơn)" |
| — | Còn lại | Đạt |

Đơn không đạt khi có ít nhất một luật không đạt. Trong đơn có sản phẩm SALE, chỉ được giảm giá trên các sản phẩm không có chữ SALE.

Câu thông báo trung tính theo `AGENTS.md` §8. Đây là quy tắc do người dùng cấu hình (CR-002 Q-4), không phải quy tắc kế toán có kết quả mong đợi đã được kế toán duyệt; không thêm vào `business-rules.md`.

## 4. Thiết kế

### 4.1. Báo cáo cuối ngày: dòng tổng và nhóm thanh toán (P-1)

Áp dụng cho cách đọc "Báo cáo cuối ngày KiotViet" (trình đọc đã phân loại được dòng chứng từ / nhóm thanh toán / dòng khác):
- Chỉ dòng **chứng từ** (HD…, TH…, CHHD…) vào bảng chung dùng cho đối soát.
- Dòng tổng, dòng tiêu đề nhóm, dòng tổng giảm giá **không bị bỏ âm thầm**: kết quả đọc tệp liệt kê "Dòng không đưa vào đối soát" với số dòng và lý do (`AGENTS.md` §6.1).
- Thêm cột suy ra **Nhóm thanh toán** (`payment_group`: TM / CK / Ví / Thẻ / Khác) cho mỗi chứng từ = nhóm mà dòng đó nằm dưới. Ô giữ nguồn là dòng tiêu đề nhóm. Chứng từ không nằm dưới nhóm nào → không đủ dữ liệu, không đoán.

### 4.2. Bộ lọc dòng cho tệp tự khai báo (P-2)

Modal Tệp Excel có phần **"Chỉ giữ dòng"** dùng `row_filter` có sẵn của lõi (cột … bắt đầu bằng … / cột … có giá trị). Kết quả đọc liệt kê số dòng bị lọc **và** vị trí (lõi hiện chỉ đếm).

### 4.3. Bảng theo đơn và cột tính (D-2)

Trong lược đồ tệp có cột nhóm, người dùng thêm **cột tính theo nhóm**, công thức chỉ chọn từ danh sách cho phép:
- **Tổng của** một cột dòng hàng (kiểu Tiền / Số lượng) **±** các cột "giá trị của nhóm" (vd. Tổng tiền đơn = Σ Thành tiền; hoặc Σ Thành tiền − Giảm giá hóa đơn + Thu khác — người dùng chọn);
- **Nhãn phương thức** từ các cột tiền đã chọn (P-3): đúng một cột khác 0 → tên cột; nhiều cột khác 0 → "Nhiều phương thức"; không cột nào → "Không có thanh toán"; có ô không hợp lệ → không đủ dữ liệu.

Tệp có cột nhóm cho ra hai bảng, không trộn mức dữ liệu (`AGENTS.md` §6.2):
- **Theo đơn**: mỗi mã một dòng; mã, các cột giá trị của nhóm (một lần), các cột tính; dòng nguồn = mọi dòng của mã. Dùng cho đối soát.
- **Theo dòng hàng**: như hiện tại. Dùng cho kiểm tra theo sản phẩm.

Bước Đối soát / Kiểm tra chọn bảng nào của tệp; Đối soát mặc định dùng bảng theo đơn khi tệp có cột nhóm.

### 4.4. Đối soát: khóa mọi kiểu, so chữ (D-1)

- Danh sách cột khóa liệt kê **mọi cột** của bảng. Khóa kiểu Tiền / Số lượng được so theo giá trị số đã chuẩn hóa (số nguyên VND / thập phân chính xác), không theo chữ hiển thị; khóa chữ / mã giữ cách so hiện tại (bỏ khoảng trắng, hoa thường theo lựa chọn).
- Thêm **phép so chữ** (Trái = Phải, theo lựa chọn bỏ khoảng trắng / không phân biệt hoa thường) để so vd. Nhóm thanh toán (báo cáo cuối ngày) với Nhãn phương thức (hóa đơn chi tiết). Phép so tiền giữ nguyên (± nhiều cột, ô trống tính 0 nếu chọn).

### 4.5. Nhóm cột và bộ tiêu chí nhiều luật (D-5, D-6, P-4)

- Lược đồ tệp có **nhóm cột** do người dùng đặt tên (vd. Giảm giá sản phẩm = Giảm giá % + Giảm giá). Tiêu chí chọn được nhóm thay cho một cột, chỉ với phép thử "có giá trị" / "trống": nhóm có giá trị khi ít nhất một cột trong nhóm có giá trị; một cột không hợp lệ và không cột nào có giá trị → chưa biết.
- Bộ tiêu chí có **nhiều luật**, mỗi luật có biểu thức VÀ / HOẶC / KHÔNG, câu thông báo và mức độ riêng. Bộ cũ (một biểu thức) đọc như một luật — tương thích ngược.
- R1, R3 là luật theo **dòng** (cột Giảm giá hóa đơn lặp trên mọi dòng của mã nên dùng được ở mức dòng). R2 cần "đơn có ít nhất một sản phẩm SALE": thêm phép thử mức nhóm **"có dòng nào trong nhóm …"** cho một tiêu chí khi bộ đang ở mức dòng, hoặc chạy R2 ở mức nhóm Mã hóa đơn với "có dòng nào có SALE" VÀ "Giảm giá hóa đơn có giá trị" (giá trị của nhóm). Chọn cách thứ hai nếu đủ (không thêm phép thử mới); ghi lại khi làm.
- Kết quả gom theo mã hóa đơn: một đơn, các dòng không đạt kèm luật và lý do.

### 4.6. Bảng kết quả (D-4, P-5)

Ở bản xem trước trong modal Đối soát / Kiểm tra và ở kết quả lần chạy (tab Quy trình):
- Mỗi mã một dòng; với mỗi phép so: Trái, Phải, Chênh lệch. Ô **xanh ✓** khớp, **đỏ ✗** lệch, **xám ?** chưa đủ dữ liệu — có ký hiệu, không chỉ dựa vào màu.
- Lọc: chỉ đơn lệch; theo phép so; chỉ có ở một tệp; mã trùng. Bấm một dòng → tệp, trang, dòng nguồn hai bên.
- Kết quả Kiểm tra: mỗi đơn, luật không đạt, sản phẩm / dòng liên quan.

## 5. Đề xuất của agent: mục đích, vị trí giao diện, tác dụng (đã duyệt 06/12/2026)

| # | Đề xuất | Giao diện | Mục đích | Tác dụng |
|---|---|---|---|---|
| P-1 | Dòng tổng của báo cáo cuối ngày không vào đối soát, liệt kê riêng; cột suy ra Nhóm thanh toán | Modal Tệp Excel (cách đọc "Báo cáo cuối ngày KiotViet"), mục "Dòng không đưa vào đối soát"; cột "Nhóm thanh toán" trong danh sách cột | Hết lệch cột khóa do dòng tổng; có phương thức thanh toán của từng chứng từ | So được phương thức từng đơn giữa hai tệp; không mất dòng nào trong truy vết |
| P-2 | Giao diện cho bộ lọc dòng có sẵn | Modal Tệp Excel, phần "Chỉ giữ dòng" | Loại dòng tổng / dòng trống cho tệp tự khai báo | Dùng lại lõi có sẵn; dòng bị lọc có vị trí |
| P-3 | Cột tính "Nhãn phương thức" | Modal Tệp Excel, phần "Cột tính theo đơn" | Xác định phương thức từ 4 cột tiền | Không gán ngầm một phương thức cho đơn nhiều phương thức |
| P-4 | Luật SALE dựng bằng bộ tiêu chí nhiều luật + nhóm cột, **không** thêm bước "lặp" / "nếu–thì" trên sơ đồ | Modal Kiểm tra | Mỗi luật một lý do riêng | Không có vòng lặp tự do trên sơ đồ (`AGENTS.md` §5: giới hạn, kiểm tra được trước khi chạy); sơ đồ gọn |
| P-5 | Bảng kết quả xanh / đỏ / xám có ký hiệu và bộ lọc | Modal Đối soát / Kiểm tra (xem trước) và kết quả lần chạy | Thấy ngay đơn sai, sai ở đâu | Dễ dùng cho người không chuyên; đạt yêu cầu truy vết nguồn |

## 6. Ảnh hưởng

| Mục | Ảnh hưởng |
|---|---|
| Yêu cầu / AC | Sửa WF-FR-011 (cột tính, nhóm cột, bộ lọc dòng), WF-FR-012 (khóa mọi kiểu, so chữ, bảng kết quả), WF-FR-013 (nhiều luật, nhóm cột); thêm WF-FR-016 (báo cáo cuối ngày: dòng tổng, nhóm thanh toán), WF-FR-017 (bảng theo đơn) |
| Quy tắc nghiệp vụ | Không đổi `business-rules.md`. Luật D-6 và công thức so là cấu hình của người dùng |
| Giả định nguồn | Báo cáo cuối ngày: chứng từ nằm dưới dòng tiêu đề nhóm thanh toán (đã thấy trên mẫu 3.12; cần thêm mẫu ngày khác để xác nhận). Mã chứng từ lặp trong báo cáo: báo trùng, không gộp ngầm |
| Hợp đồng dữ liệu | Lược đồ tệp thêm `computed_columns`, `column_groups`; bộ tiêu chí thêm `rules`; đối soát thêm phép so chữ. Tất cả là trường tùy chọn, định nghĩa cũ đọc như cũ. Không đổi bảng SQLite (định nghĩa lưu JSON có phiên bản) |
| Tương thích | Định nghĩa / lần chạy cũ không đổi. Đổi kiểu cột khóa được phép chỉ ảnh hưởng định nghĩa mới |
| Bảo mật / riêng tư | Không ghi giá trị ô, tên khách, tên sản phẩm vào log. Danh sách dòng bị loại chỉ ghi vị trí và lý do |
| Kiểm thử | Test lõi bằng fixture tổng hợp (không dùng dữ liệu thật) cho từng mục; chạy tay `--ignored` trên mẫu 3.12 để so với số đếm ở §2; luật R1–R3 có ca dương, âm, biên (SALE + giảm hóa đơn, nhiều phương thức, ô trống, ô không hợp lệ) |
| Kế hoạch | W9 trong `audit-workflow-plan.md` (WF-087 … WF-093) |

## 7. Còn mở

- Vì sao báo cáo cuối ngày 3.12 có 2 mã chứng từ xuất hiện hai lần, và 4 chứng từ có Thực thu + Ghi nợ khác Doanh thu + Thu khác.
- Định nghĩa "Loại đơn" (nhanh / chậm / một phần) chỉ nên là cột hiển thị suy ra từ Thực thu / Ghi nợ nếu chủ dự án cần; chưa đưa vào W9.
