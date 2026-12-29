# CR-047 · Bước 1 (BA): luồng màn hình
Theo CR-046 (`APPROVED`) và CR-047 §1. Người dùng: kế toán biết Excel, không lập trình. Dữ liệu trong tài liệu là giả. Tài liệu này nói **thấy gì, bấm gì**. Bố cục do designer quyết định. Chỗ ghi "đề xuất" là ý của BA, chưa được chủ dự án duyệt. Đã sửa vòng 1 theo Reviewer và Dev (`03-thao-luan.md`); chỗ ghi chưa được quyết.

**Quy ước chung**
- Mỗi màn một câu dẫn, tối đa. Giải thích dài nằm ở **Hướng dẫn**.
- Chữ trước, màu sau: mọi trạng thái có chữ hoặc ký hiệu ✓ ✗ ?.
- Mã như `DUPLICATE_HELD` chỉ hiện ở chế độ "Kỹ thuật". Câu "mã SHA-256" ở chân hộp chạy đổi thành "Tệp chỉ được đọc, không bị sửa."
- Danh sách dài hiện 10 mục, rồi "và N mục nữa". Bảng có ô tìm và nút lọc cùng hàng. Bảng kết quả hiện 500 dòng đầu, kèm tổng số dòng; tìm và lọc trong 500 dòng đó.
- Lần chạy thiếu bất cứ thứ gì đều ghi một chữ: "Chưa đầy đủ". Chỗ lệch ghi "N chỗ cần kiểm tra", không ghi "N kết quả".
- Còn kết quả chưa lưu mà đóng hộp chạy: hỏi trước (M-21). Thông báo góc không che nút ở chân hộp.

## 1. Hai việc từ đầu đến cuối
### Việc A. Quy trình 1: hóa đơn với báo cáo cuối ngày, chạy từng ngày
Dữ liệu, mỗi dòng Excel là một dòng hàng:
- Thư mục Hóa đơn: `HD-A.xlsx` (01/12, 40 dòng), `HD-B.xlsx` (02/12 – 03/12, 85 dòng), `HD-C.xlsx` (03/12 – 04/12/2026, 90 dòng).
- Thư mục Báo cáo: `BC-1.xlsx`, `BC-2.xlsx`, `BC-3.xlsx`, mỗi tệp một ngày 01/12, 02/12, 03/12/2026.

`HD-B` và `HD-C` cùng có 18 đơn ngày 03/12 (45 dòng): 17 đơn giống hệt (43 dòng), đơn `HD900012` (2 dòng) khác nội dung.

**Dựng quy trình (một lần)**

| # | Người dùng bấm | Thấy |
|---|---|---|
| A1 | Mở quy trình, bấm bút sửa ở **Sơ đồ** | Sơ đồ và Danh mục bước; bước **Bắt đầu** có sẵn |
| A2 | Bấm **Bắt đầu**, chọn **Từng ngày** | Bước ghi "Từng ngày" |
| A3 | Thêm **Lấy cả thư mục**, chọn mẫu cột của hóa đơn | Bước tự nối với Bắt đầu và ghi tên mẫu cột |
| A4 | Thêm **Gộp các tệp** | Tự nối với Lấy cả thư mục nếu chỉ còn một bước chưa nối. Ba lựa chọn: Cột ngày, Nhận ra đơn trùng theo, Khi trùng mã nhưng khác nội dung |
| A5 | Chọn cột ngày và cột mã đơn; giữ **Dừng để chọn tệp** | Hai cổng ra: **Bảng đã gộp**, **Đơn trùng** |
| A6 | Thêm **Gom dòng** sau Bảng đã gộp, nhóm theo mã đơn | Mỗi đơn một dòng |
| A7 | Làm lại A3–A5 cho báo cáo | Cột ngày ghi sẵn "Ngày bán", không đổi được |
| A8–A9 | Thêm **Đối soát hai bảng**, nối hai nhánh, rồi **Kiểm tra điều kiện**; bấm **Lưu** | Nhãn "Hợp lệ", rồi "Đã lưu" |

**Chạy (mỗi kỳ)**

| # | Người dùng bấm | Thấy |
|---|---|---|
| A10 | Bấm **Chạy** | Hộp chạy: hai mục "Chưa chọn thư mục", dòng "Cách chạy: Từng ngày" |
| A11 | Chọn thư mục Hóa đơn, rồi thư mục Báo cáo | "Đang đọc 2/3 tệp…", xong thì hiện từng tệp: ngày đầu, ngày cuối, số dòng. Đọc xong cả hai thì bảng tệp thu lại; **Xem tệp** mở ra |
| A12 | Xem bảng các ngày | 01, 02, 03/12 được chọn. 04/12 không chọn, ghi "Chỉ có Hóa đơn". Dưới bảng: "45 dòng trùng, chỉ tính một lần." Cạnh nút chạy: "Không chạy 1 ngày: 04/12." |
| A13 | Bấm **Chạy 3 ngày** | Dừng trước khi ngày nào chạy: hộp chọn tệp cho `HD900012`, có ngày giờ của đơn |
| A14 | So hai bản, chọn `HD-C.xlsx`, bấm **Dùng tệp đã chọn và chạy** | Từng ngày chạy, kết quả hiện dần ở mỗi hàng |
| A15 | Bấm **Xem** ở 03/12 | Kết quả của 03/12. "Hóa đơn, cả thư mục: Đọc 3 tệp · Bỏ 18 đơn trùng · 0 đơn trùng chưa xử lý". "Hóa đơn, ngày này: bỏ 18 đơn trùng · HD900012 dùng HD-C.xlsx" |
| A16 | Bấm **Xem** ở dòng "ngày này" | Mở thẳng **Đơn trùng**: 45 dòng, có Lý do, Đã giữ ở tệp, Tên tệp, dòng gốc |
| A17 | Bấm **Lưu lần đối soát** | Lưu theo từng ngày, dùng lại đúng tệp đã chọn ở A14 |

Số dòng để kiểm: đọc 215 = bảng đã gộp 170 + Đơn trùng 45.
Nếu A5 chọn **Tách ra bảng riêng**: A13 không dừng; bảng đã gộp 168, Đơn trùng 47, và lần chạy ghi "Còn 1 đơn trùng chưa xử lý".

### Việc B. Quy trình 2: hóa đơn nhiều ngày với một tệp trả hàng, chạy một lần
Dữ liệu: cùng thư mục Hóa đơn của việc A, thêm các tệp từ 01/11/2026; tệp `TH-thang12.xlsx`. Khoảng hóa đơn lùi về trước để tìm được đơn gốc của phiếu trả đầu tháng.

**Dựng quy trình (một lần)**

| # | Người dùng bấm | Thấy |
|---|---|---|
| B1 | Bấm **Bắt đầu**, chọn **Cả kỳ** | Bước ghi "Cả kỳ" |
| B2 | Lấy cả thư mục → Gộp các tệp, như A3–A5 | Như việc A |
| B3 | Thêm **Lọc dòng, chọn cột**, bật **Lọc theo khoảng ngày**, chọn cột Ngày giao dịch | Bước ghi "Theo khoảng ngày, chọn khi chạy" |
| B4 | Thêm **Gom dòng** theo mã đơn | Mỗi đơn một dòng |
| B5 | Thêm **Lấy một tệp Excel** cho trả hàng, rồi một bước **Lọc dòng, chọn cột** riêng | Hai bước Lọc, hai khoảng ngày độc lập |
| B6 | Thêm **Dò và ghép bảng** (trái: trả hàng, phải: hóa đơn), rồi **Kiểm tra điều kiện** | Nhãn "Hợp lệ" |
| B7 | Bấm **Lưu** | Quy trình đã lưu |

**Chạy**

| # | Người dùng bấm | Thấy |
|---|---|---|
| B8 | Bấm **Chạy** | Một mục thư mục, một mục tệp, hai khoảng ngày, "Cách chạy: Cả kỳ" |
| B9 | Chọn thư mục Hóa đơn và tệp `TH-thang12.xlsx` | Ngày đầu, ngày cuối, số dòng của từng tệp trong thư mục |
| B10 | Hóa đơn: 01/11 – 31/12/2026. Trả hàng: 01/12 – 31/12/2026 | "Lần chạy được ghi vào ngày 31/12/2026". Trả hàng có thêm câu M-22 vì tệp chỉ tới 30/12 |
| B11 | Bấm **Chạy** | Chạy một lần. Có đơn khác nội dung thì hiện hộp chọn tệp như A13 |
| B12 | Xem kết quả | Đầu kết quả ghi đủ hai khoảng ngày. Mỗi phiếu trả: đơn gốc, đơn mua mới, điều kiện nào đạt; số dòng ngoài khoảng, có nút Xem |
| B13 | Bấm **Lưu lần đối soát** | Một lần chạy trong Lịch sử, ghi đủ hai khoảng ngày |

## 2. Từng màn
### 2.1 Danh mục bước và sơ đồ
**Phải hiện**
- Danh mục: tên mới (CR-046 §6), một câu "dùng khi nào", dòng "Giống trong Excel: …", nút **Hướng dẫn**. Bước không có tương đương thì bỏ dòng Excel.
- Trên sơ đồ, mỗi bước có một dòng tóm tắt cấu hình: "Từng ngày"; "Trùng: dừng, chọn tệp"; "Theo khoảng ngày".
- **Bắt đầu** giữ lựa chọn cách chạy: Từng ngày / Cả kỳ.
- Bước cũ hiện "Thư mục Excel (bản cũ)", không có trong danh mục.

**Làm được:** thêm, nối, mở cấu hình, mở Hướng dẫn. Danh sách tệp chỉ nối được vào Gộp các tệp. Mỗi bước có hai ô: "Nhận từ…" và "Nối tới…". Hai ô chỉ liệt kê bước nối được; riêng "Nối tới…" của Lấy cả thư mục liệt kê mọi bước, chọn sai thì hiện M-01.

| Trạng thái | Hiện |
|---|---|
| Trống | Chỉ có Bắt đầu và câu "Kéo một bước vào sơ đồ, hoặc bấm Thêm." |
| Đang đọc | "Đang mở sơ đồ…" |
| Lỗi | "N lỗi"; bấm vào thì tới đúng bước. Nối sai: M-01. Không mở được trình duyệt: M-02 |
| Xong | "Hợp lệ" |

- Chủ dự án, 28/12/2026: câu "dùng khi nào" và dòng Excel không ghi thẳng trong danh mục, chỉ hiện ở popover của dấu ? (danh mục, khung thuộc tính, đầu hộp cấu hình).
- **UX-01** Mọi bước thêm được trong danh mục có tên mới, câu "dùng khi nào" và nút Hướng dẫn mở đúng mục của bước đó; không có mã bước khi tắt "Kỹ thuật".
- **UX-02** Nối Lấy cả thư mục vào Lọc, Gom hay Đối soát bị từ chối với câu M-01; nối vào Gộp các tệp thì được. Làm được cả bằng bàn phím.

### 2.2 Lấy cả thư mục
Cấu hình trong quy trình chỉ có **Mẫu cột của tệp** (tên mới của "Khai báo cột"). Thư mục, tên tệp cần chứa và tệp bỏ chọn nằm ở hộp chạy, như hiện nay.

**Phải hiện (hộp chạy, sau khi chọn thư mục):** bảng tệp gồm ô chọn, tên tệp, ngày đầu, ngày cuối, số dòng, trạng thái; một dòng tổng "3 tệp · 01/12 – 04/12/2026 · 215 dòng", hoặc "3/4 tệp" khi có tệp không đọc. **Chỉ đọc tệp có tên chứa** là một dòng riêng trên bảng, không nằm trong ô tìm hay nút lọc. Tệp không đọc vẫn ở trong bảng, chữ mờ, ghi lý do.

**Làm được:** đổi thư mục, gõ "Chỉ đọc tệp có tên chứa", bỏ chọn từng tệp.

| Trạng thái | Hiện |
|---|---|
| Trống | "Chưa chọn thư mục". Thư mục không có tệp: M-03 |
| Đang đọc | "Đang đọc 12/31 tệp…"; đọc xong mới hiện bảng, đóng hộp là dừng |
| Lỗi | Hàng của tệp ghi M-04. Còn tệp lỗi đang được chọn thì không chạy được; bỏ chọn tệp đó thì chạy được. Quá 1.000 tệp: M-05 |
| Xong | Đủ ngày và số dòng. Tệp giống hệt: M-06. Có dòng trống hoặc sai ngày: M-07 |

- **UX-03** Đổi tên một tệp rồi chọn lại thư mục: ngày đầu, ngày cuối, số dòng của tệp đó không đổi.
- **UX-04** Thư mục có một tệp hỏng: tên tệp hiện ngay ở hàng của nó, nút Chạy tắt và nêu lý do; bỏ chọn tệp đó thì nút Chạy bật, dòng tổng ghi "3/4 tệp", và mọi lần chạy ghi "Chưa đầy đủ" (M-23).
- **UX-15** Thư mục lẫn hai loại tệp, gõ phần tên chung: tệp loại kia ghi "Không đọc: tên không chứa …", chạy được. Tệp bị loại theo tên mà không biết ngày thì không làm lần chạy thành chưa đầy đủ, chỉ được nêu tên; đã biết ngày thì theo UX-11.

### 2.3 Gộp các tệp
**Phải hiện, khi cấu hình**
- **Cột ngày:** các cột Ngày giờ; báo cáo cuối ngày: "Ngày bán", khóa.
- **Nhận ra đơn trùng theo:** 1–3 cột; báo cáo cuối ngày: mã và Ngày bán.
- **Khi trùng mã nhưng khác nội dung:** Dừng để chọn tệp (chọn sẵn) / Tách ra bảng riêng. Dưới có câu "Đơn giống hệt: giữ một bản, bản kia vào Đơn trùng."

**Phải hiện, sau khi chạy**
- Một dòng đầu, luôn đủ ba số kể cả khi bằng 0: "Đọc 3 tệp · Bỏ 18 đơn trùng · 0 đơn trùng chưa xử lý". Có tệp không đọc thì "Đọc 3/4 tệp".
- Chạy từng ngày: mở bước này thì chỉ thấy dòng và số của ngày đang xem, có nút **Xem cả thư mục**.
- Hai thẻ: **Bảng đã gộp** (có Tên tệp, Ngày giao dịch) và **Đơn trùng** (có Lý do, Đã giữ ở tệp, Cột khác nhau). Lý do: "Giống hệt, đã bỏ"; "Khác nội dung, bạn chọn `HD-B.xlsx`"; "Khác nội dung, đang tách".
- Khi có thì thêm thẻ **Trống mã đơn** và **Trống hoặc sai ngày**: danh sách riêng, không phụ thuộc 500 dòng đầu.
- Cột thêm được nêu tên và có ở tệp nào: M-08. Ô của tệp không có cột: chữ nhạt "tệp không có cột này".
- Dòng trống mã đơn: M-09, kèm tệp và số dòng.

**Làm được:** đổi ba mục cấu hình; xem hai bảng, tìm, lọc theo Lý do và Tên tệp; nối Đơn trùng vào Lọc hoặc Kiểm tra.

| Trạng thái | Hiện |
|---|---|
| Trống | Chưa nối: "Nối bước Lấy cả thư mục vào đây." Chưa chạy: "Chạy thử để xem số tệp và đơn trùng." Không có đơn trùng: "Không có đơn trùng." |
| Đang chạy | "Đang gộp 3 tệp…" |
| Lỗi | Thiếu cột ngày hoặc cột mã: nêu ngay dưới ô còn trống. Đơn khác nội dung: mở §2.4 |
| Xong | Dòng ba số và hai thẻ |

- **UX-05** Với dữ liệu việc A và cách Tách, dòng đầu ghi "Đọc 3 tệp · Bỏ 17 đơn trùng · 1 đơn trùng chưa xử lý"; cả thư mục: bảng đã gộp 168 dòng, Đơn trùng 47 dòng.
- **UX-06** Một tệp có thêm cột "Ghi chú": màn nêu tên cột và tệp; ô của tệp khác hiện "tệp không có cột này", nhìn khác ô trống và khác 0.

### 2.4 Chọn tệp khi đơn trùng khác nội dung
Mở khi cấu hình là Dừng và có đơn phải chọn. Báo cáo cuối ngày có số tổng khác nhau cũng mở hộp này, kể cả khi cấu hình là Tách (CR-046 §3.2).

**Phải hiện**
- Đầu hộp: M-10 và "Đã chọn 0/1".
- Mỗi đơn: mã, ngày giờ; mỗi tệp một cột; chỉ các dòng và cột khác nhau, chỗ khác có dấu "≠". Mở rộng để xem cả đơn.
- Số tổng của báo cáo: thay mã đơn bằng "Báo cáo ngày 03/12/2026 · Chi nhánh A".
- Hiện nội dung của 50 đơn đầu, mỗi lần 10 đơn. Các đơn sau chỉ có mã, ngày và ô chọn.
- Không gợi ý tệp nào đúng, không chọn sẵn, không ghi "tệp mới hơn".

**Làm được:** chọn một tệp cho mỗi đơn; **Dùng tệp này cho các đơn còn lại** (câu hỏi UXQ-1); **Quay lại** hộp chạy, giữ nguyên thư mục và ngày; **Dùng tệp đã chọn và chạy**; mỗi đơn có thêm **Chưa biết, tách đơn này ra kiểm tra sau**, coi như đơn đang tách. Số tổng của báo cáo không có lựa chọn này.

Lựa chọn giữ tới khi đóng hộp chạy. Hộp chạy hiện "HD900012: dùng HD-C.xlsx" kèm nút **Đổi**.

| Trạng thái | Hiện |
|---|---|
| Đang đọc | "Đang tải nội dung đơn…" |
| Lỗi | Tệp đã đổi từ lúc đọc: M-11, xóa lựa chọn cũ |
| Xong | "Đã chọn 1/1"; nút chạy bật. Sau khi chạy, kết quả nêu "HD900012 dùng HD-C.xlsx"; dòng lệch của đơn đó ghi "Bạn đã chọn HD-C.xlsx" |

- **UX-07** Khi còn đơn chưa chọn, nút chạy tắt và chưa ngày nào có kết quả. Chọn đủ thì chạy tiếp, không phải chọn lại thư mục.
- **UX-08** Mở lại hộp chạy lần khác: các lựa chọn trước không còn. Lần chạy đã lưu nêu đúng đơn nào lấy từ tệp nào.

### 2.5 Hộp chạy
**Phải hiện**
- Mỗi nguồn một mục: tên, thư mục hoặc tệp đã chọn, nút chọn.
- "Cách chạy: Từng ngày" hoặc "Cách chạy: Cả kỳ", chỉ đọc; đổi ở bước Bắt đầu.
- Mỗi bước Lọc theo khoảng ngày: tên bước, **Từ ngày**, **Đến ngày**, tính cả hai đầu.
- **Từng ngày:** bảng các ngày gồm ô chọn, ngày, mỗi nguồn một cột ("40 dòng"; "Không thấy dòng nào trong các tệp đã đọc"; hoặc "Có ở HD-B.xlsx, tệp này không đọc"), kết quả. Trường hợp cuối không ghi "Chỉ có Báo cáo"; chạy ngày đó thì hàng ghi "? Chưa đầy đủ" kèm tên tệp. Bảng chỉ hiện khi đã chọn đủ nguồn.
- **Cả kỳ:** ngày mà lần chạy được ghi vào Lịch sử. Quy trình không có khoảng nào thì giữ ô "Ngày bán" như hiện nay.

**Làm được:** chọn nguồn; đặt khoảng ngày; chọn, bỏ ngày, kể cả ngày chỉ có ở một nguồn; chạy; "Dừng sau ngày này". Chọn thêm ngày không xóa kết quả đã có; nút ghi "Chạy 1 ngày mới". Đổi thư mục hay tệp thì kết quả cũ bị bỏ.

| Trạng thái | Hiện |
|---|---|
| Trống | "Chưa chọn thư mục" / "Chưa chọn tệp". Chưa có ngày: "Chọn thư mục để xem các ngày." |
| Đang đọc / chạy | "Đang đọc…"; "Đang chạy ngày 02/12 (2/3)…"; các ô chọn khóa |
| Lỗi | Từ ngày sau Đến ngày: M-12 ngay dưới ô, không chạy được. Báo cáo gồm nhiều ngày: M-13 |
| Xong | Từng ngày: mỗi hàng có kết quả và nút Xem. Cả kỳ: phần kết quả §2.6 |

- **UX-09** Với dữ liệu việc A: 01, 02, 03/12 chọn sẵn; 04/12 không chọn và ghi "Chỉ có Hóa đơn"; nút ghi "Chạy 3 ngày", cạnh đó "Không chạy 1 ngày: 04/12." Không có chữ "thiếu tệp" hay "Không có giao dịch". Bỏ chọn `HD-B.xlsx`: 02/12 ghi "Có ở HD-B.xlsx, tệp này không đọc".
- **UX-10** Quy trình có hai bước Lọc theo khoảng ngày: hai khoảng mang tên bước, đổi khoảng này không đổi khoảng kia, ngày ghi Lịch sử là ngày muộn nhất của hai khoảng. Khoảng rộng hơn dữ liệu của tệp thì có câu M-22; câu này không làm lần chạy thành chưa đầy đủ.

### 2.6 Kết quả
> **Chủ dự án đổi, 29/12/2026:** kết quả cuối chỉ có một bảng **Lỗi** (mỗi lỗi ghi bước), một bảng **Đạt**, và bảng đối soát. Bảng "đơn cần kiểm tra", "Danh sách kết quả" và "Kết quả từng nhóm" (CR-044) được gộp vào hai bảng này. Kết quả của từng bước chỉ hiện khi bấm bước đó, ở cả hộp chạy và trang của lần chạy.
> Một mã là Đạt khi mọi bước xét nó đều đạt. Mã chưa đủ dữ liệu, hoặc lệch mà bộ đối soát không đặt báo, nằm ở thẻ **Chưa kết luận**, chỉ hiện khi có. Các bước được nối với nhau theo dòng nguồn trong tệp: một dòng có lỗi thì cả đơn không phải Đạt. Số lượng do lõi đếm trên mọi dòng; bảng hiện 5.000 mục đầu.

**Phải hiện, theo thứ tự này**
1. Một dòng trạng thái: "Chạy xong", "Chưa đầy đủ" hoặc "Có bước lỗi", kèm "N chỗ cần kiểm tra". Cả kỳ: ghi thêm các khoảng ngày đã dùng.
2. Các lý do chưa đầy đủ, mỗi lý do một dòng có nút **Xem**: tệp không đọc được (M-23), tệp không đọc có dòng của ngày này (M-24), đơn đang tách (M-14), đơn không rõ ngày (M-15), dòng không rõ ngày ngoài khoảng (M-16), dòng trống mã (M-09).
3. Số của bước Gộp ở hai dòng riêng: cả thư mục, và ngày đang xem. Tệp không đọc: tên và lý do; đã nêu ở mục 2 thì không nhắc lại.
4. Phát hiện. Hai bảng lệch hoàn toàn: **một** phát hiện M-17, nêu hai nguồn; bảng đối soát vẫn đủ dòng. Mỗi đơn đang tách hoặc không rõ ngày: **một** dòng "? Chưa đủ dữ liệu" ở Kiểm tra điều kiện, không tính là chỗ lệch. Đơn chỉ thấy ở một bên mà bên kia có tệp không đọc chứa ngày đó: cũng "? Chưa đủ dữ liệu", ghi "Không thấy trong các tệp Hóa đơn đã đọc".
5. "Xem kết quả của" từng bước nằm ngay trên bảng mà nó đổi; sơ đồ ở cuối.

Ô, nhóm, tổng bị đơn đang tách chạm tới: "? Có đơn đang tách riêng để kiểm tra", không hiện số.

**Làm được:** Xem từ một lý do tới đúng dòng; tới bảng Đơn trùng; chuyển ngày; Lưu lần đối soát; Xuất Excel (tệp ghi rõ còn bao nhiêu đơn chưa đủ dữ liệu).

**Lịch sử:** Ngày bán, Chạy lúc, Cách chạy, Khoảng ngày, Tệp đã chọn khi trùng (chỉ ở ngày của đơn đó), Tệp không đọc, Kết quả.

| Trạng thái | Hiện |
|---|---|
| Trống | Không có phát hiện, không có lý do ở mục 2: "✓ Không có chênh lệch theo quy tắc đã cấu hình" |
| Đang chạy | "Đang chạy…" |
| Lỗi | Tên bước và câu lỗi dễ hiểu; các bước sau ghi "Bỏ qua" |
| Xong nhưng chưa đủ | "Chưa đầy đủ" và mục 2; không có dấu ✓ xanh |

- **UX-11** Không hiện là sạch ở hàng của ngày, đầu kết quả và Lịch sử, khi:
  - có tệp không đọc được đã bị bỏ chọn, đơn không rõ ngày, hoặc dòng trống mã: **mọi** ngày của đợt;
  - có đơn đang tách: mọi ngày có trong **bất kỳ bản nào** của đơn đó; có bản trống ngày thì mọi ngày.
  - có tệp bị bỏ chọn hoặc loại theo tên mà app đã biết là có dòng của ngày đó: **chỉ** những ngày đó (M-24). Ngày khác vẫn có thể sạch, tệp được nêu tên. Ví dụ bỏ chọn `HD-B.xlsx`, chạy 01 – 03/12: 01/12 sạch; 02 và 03/12 "Chưa đầy đủ"; 16 đơn của 02/12 là "? Chưa đủ dữ liệu", không có "Chỉ có ở Báo cáo", không đếm vào "chỗ cần kiểm tra".
- **UX-12** Hai nguồn không có mã chung: đúng một phát hiện M-17, không có danh sách "chỉ có ở một tệp"; bấm Xem thấy hai tệp nguồn.

### 2.7 Gom dòng
**Phải hiện**
- Bảng cột như hiện nay: Cột, Kiểu, Cách lấy (Bỏ / Nhóm theo / Lấy 1 lần / Cộng dồn / Gộp chữ). Cột Tiền, Số lượng, Ngày giờ có thêm hai ô đánh dấu **Nhỏ nhất**, **Lớn nhất** cạnh ô chọn; mỗi ô ra một cột riêng, tên dạng "Thành tiền (lớn nhất)". Cột cũ giữ tên cũ.
- Cột Ngày giờ đang "Nhóm theo": thêm **Theo ngày / Theo tháng**. Quy trình cũ hiện "Nguyên giờ trong tệp", không tự đổi.
- Ô **Đếm số dòng**, ngoài bảng cột.
- "Nhóm theo 2/5 cột".
- **Tách thành cột** (tắt sẵn): cột cần tách; 1–12 giá trị; cột số; Cộng dồn hoặc Đếm. Cột phần còn lại tên **Ngoài danh sách**. Đã Chạy thử thì bấm để thêm giá trị có trong tệp; Enter là Thêm; còn chữ chưa thêm thì không lưu được.
- Khung bên phải luôn liệt kê các cột của bảng sau bước này.
- Cột thêm (UXQ-2) hiện sau Chạy thử; chọn thì ghi "Sẽ thêm vào mẫu cột".
- Đoạn giải thích dài hiện nay chuyển sang Hướng dẫn; mỗi cách lấy còn một câu ngắn khi mở danh sách.

**Làm được:** tìm cột, chọn cách lấy, đánh dấu Nhỏ nhất, Lớn nhất, thêm và bỏ giá trị tách, lưu.

| Trạng thái | Hiện |
|---|---|
| Trống | Chưa nối: "Nối một bảng vào bước này." Chưa chọn nhóm: "Chọn 1–5 cột để nhóm." |
| Đang đọc | "Đang đọc mẫu cột…" |
| Lỗi | Quá 5 cột nhóm, quá 12 giá trị, giá trị trùng nhau: câu ngay dưới ô, nút Lưu tắt |
| Xong (sau khi chạy) | Bảng đã gom, không chỉ số dòng. Giá trị lạ: M-18. Ô trống ở cột tách, hoặc ô trống khi tính Nhỏ nhất, Lớn nhất: "? Chưa đủ dữ liệu". Nhóm không có giá trị nào của một cột tách: ô trống, không phải 0 |

- **UX-13** Tách "Phương thức" thành TM, CK trên bảng có TM, CK, Ví: thấy trước ba cột TM, CK, Ngoài danh sách; sau khi chạy, màn nêu "Ví" nằm trong cột Ngoài danh sách. Gom theo mã đơn với Đếm và Lớn nhất: mỗi đơn một dòng.
- **UX-14** Chọn "Thành tiền" vừa Cộng dồn vừa Lớn nhất: ra "Thành tiền" và "Thành tiền (lớn nhất)", cả hai chọn được ở bước Kiểm tra điều kiện trước khi chạy.

## 3. Câu chữ
| Mã | Khi | Câu |
|---|---|---|
| M-01 | Nối danh sách tệp sai chỗ | Lấy cả thư mục chỉ nối được vào Gộp các tệp. |
| M-02 | Không mở được trình duyệt | Không mở được trình duyệt. Sao chép địa chỉ này: … |
| M-03 | Thư mục không có tệp | Thư mục không có tệp Excel nào. |
| M-04 | Một tệp lỗi | Không đọc được tệp này: *lý do*. Bỏ chọn tệp hoặc sửa rồi chọn lại thư mục. |
| M-05 | Quá giới hạn | Thư mục có N tệp, tối đa 1.000. |
| M-06 | Hai tệp giống hệt | Giống hệt `HD-A.xlsx`, chỉ đọc một tệp. |
| M-07 | Dòng không rõ ngày trong tệp | N dòng trống hoặc sai ngày. |
| M-08 | Cột thêm | Thêm cột: Ghi chú (có ở `HD-C.xlsx`). |
| M-09 | Dòng trống mã đơn | N dòng trống mã đơn, chưa xét trùng được. |
| M-10 | Đơn khác nội dung, cách Dừng | 1 đơn có ở nhiều tệp nhưng khác nội dung. Chọn tệp để dùng cho mỗi đơn. |
| M-11 | Tệp đổi trong lúc chọn | Tệp `HD-C.xlsx` đã thay đổi. Hãy chọn lại. |
| M-12 | Khoảng ngày ngược | Từ ngày đang sau Đến ngày. |
| M-13 | Báo cáo nhiều ngày | `BC-2.xlsx` gồm nhiều ngày bán. Hãy xuất báo cáo cho từng ngày. |
| M-14 | Đơn đang tách | Còn N đơn trùng chưa xử lý. |
| M-15 | Đơn không thuộc ngày nào | N đơn trống ngày, sai ngày hoặc có nhiều ngày, chưa được đối soát. |
| M-16 | Lọc theo khoảng ngày | N dòng ngoài khoảng ngày. / N dòng trống hoặc sai ngày, chưa được xét. |
| M-17 | Không có mã chung | Hai bảng không khớp mã nào, có thể khác ngày hoặc khác cửa hàng. |
| M-18 | Giá trị lạ khi tách cột | Giá trị lạ, đã vào cột Ngoài danh sách: Ví. |
| M-19 | Ngày không có dòng | Không thấy dòng nào của ngày 04/12/2026 trong các tệp Báo cáo đã đọc. |
| M-20 | Lưu khi tệp đã đổi | Tệp đã thay đổi sau khi chạy. Hãy chạy lại rồi lưu. |
| M-21 | Đóng khi chưa lưu | Kết quả của N ngày chưa lưu sẽ mất. |
| M-22 | Khoảng ngày vượt dữ liệu | Khoảng ngày rộng hơn dữ liệu của tệp (tới 30/12). |
| M-23 | Tệp hỏng đã bỏ chọn | 1 tệp Hóa đơn không đọc được: `HD-loi.xlsx`. Chưa biết tệp này có ngày nào. (Mã chỉ thấy ở nguồn kia ghi như khi có tệp chưa đọc: chưa đủ dữ liệu, không ghi "chỉ có ở".) |
| M-24 | Tệp không đọc có dòng của ngày đang xem | `HD-B.xlsx` có dòng của ngày 02/12 nhưng không đọc (bỏ chọn). |

- Câu "N dòng ngoài khoảng ngày" của M-16 chỉ là thông tin, không làm lần chạy thành chưa đầy đủ.
- "✓ Không phát hiện sai sót" hiện nay đổi thành "✓ Không có chênh lệch theo quy tắc đã cấu hình" (AGENTS §8).

## 4. Câu hỏi đã chốt

Chủ dự án duyệt cùng bản vẽ, 28/12/2026 (CR-047 §5).

| ID | Câu hỏi | Đã chốt |
|---|---|---|
| UXQ-1 | Nhiều đơn khác nội dung giữa cùng các tệp: có cho chọn một lần cho mọi đơn không? | Có, bằng nút **Dùng tệp này cho các đơn còn lại**. Chỉ áp dụng cho đơn có trong tệp đó và chưa chọn; từng đơn vẫn đổi được |
| UXQ-2 | Cột thêm chỉ biết sau khi đọc tệp. Chọn nó ở bước sau bằng cách nào? | Sau **Chạy thử**, cột thêm có ở bước sau, ghi "Cột thêm". Chọn nó thì app thêm vào mẫu cột, không bắt buộc. Mẫu cột dùng chung giữa các quy trình (Q-47.2) |
| UXQ-3 | Chạy từng ngày mà quy trình có bước **Lấy một tệp Excel**, vốn không có Ngày giao dịch: tệp đó dùng thế nào? | Giữ như hiện nay: đọc cả tệp cho mỗi ngày, hộp chạy ghi "dùng cho mọi ngày". Tệp nhiều ngày thì hướng dẫn dùng Lấy cả thư mục |
| UXQ-4 | Đơn khác nội dung mà chưa biết bản nào đúng? | Cho chọn "Chưa biết, tách đơn này ra kiểm tra sau" ở từng đơn. (Q-47.1) |
