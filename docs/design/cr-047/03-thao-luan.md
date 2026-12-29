# CR-047 · Thảo luận giữa các vai

Mỗi mục: ý trong tài liệu của vai trước, ý của vai này, lý do. Chủ dự án duyệt bản vẽ và Q-47.1…5 ngày 28/12/2026 (CR-047 §5). Chữ "chờ" bên dưới là tình trạng lúc thảo luận.

## Designer (bước 2, bản vẽ `02-ban-ve.html`)

### Khác với chữ của BA

| # | BA viết | Bản vẽ | Lý do |
|---|---|---|---|
| D-1 | UX-11: còn đơn đang tách thì "không màn nào" hiện là sạch, kể cả hàng của ngày | Đơn đang tách chỉ làm ngày của nó thành "Chưa đầy đủ". Đơn không rõ ngày và dòng trống mã thì mọi ngày đều nêu | Đơn ngày 03/12 không làm kết quả 01/12 thiếu gì; báo vàng cả đợt làm mất chỗ cần xem. CR-046 §3.4 chỉ yêu cầu "mọi lần chạy" cho đơn không rõ ngày. **BA cần chốt lại UX-11** |
| D-2 | §2.6: phát hiện trước, "Xem kết quả của" sau, cùng sơ đồ | "Xem kết quả của" nằm ngay trên bảng, sơ đồ ở cuối | Ô này đổi chính bảng bên dưới nó. App hiện cũng đặt như vậy |
| D-3 | Bấm Xem thì hiện kết quả của ngày, không nói ở đâu | Kết quả và hộp chọn tệp thay nội dung hộp chạy, có nút quay về | App hiện nối kết quả vào dưới bảng ngày: phải cuộn qua hai bảng. Không chồng hai hộp lên nhau |
| D-4 | "Chỉ tệp có tên chứa" là một ô riêng | Nằm trong nút lọc, kèm câu "Tệp khác không được đọc." | Để cạnh ô "Tìm tệp" thì hai ô gõ chữ giống nhau, một ô chỉ ẩn hàng, một ô đổi dữ liệu được đọc. Reviewer kiểm: có tìm ra không |
| D-5 | Danh mục có nút **Hướng dẫn** | Danh mục dùng nút dấu hỏi có tên đọc "Hướng dẫn: tên bước"; khung thuộc tính ghi đủ chữ | 11 lần chữ "Hướng dẫn" làm danh mục khó đọc lướt |
| D-6 | Tóm tắt "Trùng: dừng để chọn tệp" | "Trùng: dừng, chọn tệp" và "Trùng: tách riêng" | Câu gốc bị cắt ở thẻ bước rộng 160 px |
| D-7 | Ô của ngày ghi "có" kèm số dòng | Chỉ ghi "40 dòng" | Có số dòng là đã có |
| D-8 | Bảng các ngày hiện khi chọn thư mục | Chỉ hiện khi đã chọn đủ nguồn | Mới chọn Hóa đơn mà ghi "Báo cáo: Không có giao dịch" là sai |

### Chọn giữa hai cách

| # | Cách khác | Đã chọn | Lý do |
|---|---|---|---|
| D-9 | Gộp các tệp có hộp cấu hình riêng như Gom dòng | Ba lựa chọn nằm thẳng trong khung thuộc tính | Chỉ ba mục; Thư mục Excel hiện nay cũng làm vậy. Bớt một lần mở, một lần lưu |
| D-10 | Gom dòng: thêm hàng mới cho mỗi cách lấy | Một hàng mỗi cột, có "Thêm cách lấy" ngay dưới ô chọn | Tìm một cột vẫn ra đúng một hàng |
| D-11 | Tên cột ra chỉ hiện cạnh Tách thành cột | Khung bên phải luôn liệt kê mọi cột của bảng sau bước này | Kiểm được UX-13, UX-14 trước khi chạy. Dùng lại kiểu hai khung có sẵn trong app |
| D-12 | Để người dùng tự nối Bắt đầu vào bước lấy dữ liệu | Thêm bước lấy dữ liệu là tự nối với Bắt đầu; Bắt đầu không có trong danh mục | Mỗi quy trình có một Bắt đầu và nó chỉ nối được vào nguồn |
| D-13 | Nút Chạy, Sửa chỉ có biểu tượng hoặc nằm trong menu như hiện nay | Có chữ "Chạy", "Sửa", "Chạy thử". Lưu và Hủy vẫn ở menu "…" | Người mới không đoán biểu tượng. Lưu ở menu là ý chủ dự án 15/12/2026 nên giữ |
| D-14 | Nối sai: danh sách "Nối tới…" ẩn bước không hợp lệ như hiện nay | Vẫn liệt kê, chọn thì từ chối bằng câu M-01 ngay dưới ô | UX-02 cần làm được bằng bàn phím; ẩn đi thì người dùng không biết vì sao thiếu |

### Thêm ngoài tài liệu BA

- D-15: cạnh khoảng ngày ghi "Tệp có 01/11 – 31/12/2026". Khoảng ngày rộng hơn dữ liệu thì đơn mua mới bị báo "không có" oan. **BA cần quyết:** có tính là chưa đầy đủ khi khoảng ngày vượt quá ngày cuối của tệp không.
- D-16: phiếu trả không có đơn gốc trong khoảng ngày hóa đơn: ghi "?" và "Chưa đầy đủ", không ghi "Không đạt".
- D-17: khoảng ngày điền sẵn theo ngày đầu và ngày cuối của tệp, như app hiện nay. Người dùng sửa được.
- D-18: đơn người dùng đã chọn tệp thì bản bị bỏ vẫn mang lý do "Khác nội dung", không ghi "đã bỏ" như đơn giống hệt.

### Giới hạn của bản vẽ

- Các hộp giữ như hiện nay (Khai báo cột, Cấu hình đối soát, Bộ tiêu chí, Cách ghép, Chọn cột) không vẽ lại; bấm vào thì chọn sẵn một cấu hình.
- Chọn thư mục không mở hộp của Windows. Hai điều kiện ở quy trình 2 ("Trong 30 ngày", "Có đơn mua mới") là ví dụ, không phải quy tắc đã duyệt.

## Reviewer (vai kế toán)

Dùng bản vẽ trước khi đọc tài liệu, khung 1366 × 768. P0: bị chặn, hoặc hiểu sai về tiền hay độ đầy đủ. P1: việc chính khó hiểu. P2: có cách tránh. P3: hình thức. Đề xuất chưa được duyệt.

| # | Mức | Màn | Chuyện xảy ra | Đề xuất |
|---|---|---|---|---|
| R-1 | P0 | Kết quả, Lịch sử | Bỏ chọn tệp hỏng `HD-loi.xlsx` như màn yêu cầu rồi chạy. Ngày 01/12 hiện xanh "✓ Không có chênh lệch", ghi "Đọc 3 tệp". Kết quả và Lịch sử không nói còn một tệp chưa đọc, dù không ai biết tệp đó chứa ngày nào | Ghi "Đọc 3/4 tệp · 1 tệp không đọc: HD-loi.xlsx" ở kết quả và Lịch sử. Tệp hỏng: mọi ngày là "Chưa đầy đủ". Tệp tự bỏ chọn hoặc bị lọc theo tên: ít nhất phải nêu tên. BA thêm vào §2.6 và UX-11 |
| R-2 | P0 | Hộp chạy, Kết quả | Ngày 04/12 không có tệp báo cáo mà ghi "Không có giao dịch". Bỏ chọn `HD-B.xlsx` thì 02/12 cũng ghi "Hóa đơn: Không có giao dịch", dù tệp có 40 dòng ngày đó. Tôi hiểu là hôm đó không bán hàng | "Không thấy dòng nào trong các tệp đã đọc". Ngày nằm trong tệp bị bỏ chọn: "Có ở HD-B.xlsx, tệp này không đọc". Sửa cả M-19 |
| R-3 | P1 | Kết quả từng ngày | Xem 01/12 vẫn thấy "Bỏ 18 đơn trùng · 1 đơn do người dùng chọn tệp", trong khi cả 18 đơn là của 03/12. Xem 03/12, mở bước Gộp thì bảng 170 dòng bắt đầu bằng đơn 01/12, có cả 04/12 không chạy. Ô chọn ngày ở trên làm tôi tưởng là số của ngày đó | Ghi rõ "Cả thư mục: …" và thêm "Ngày này: bỏ N đơn trùng". Bảng của bước lọc sẵn theo ngày đang xem, có nút xem cả thư mục |
| R-4 | P1 | Chọn tệp khi đơn trùng | Màn ghi "Lựa chọn chỉ dùng cho lần chạy này", nhưng bấm "Chạy lại" thì dùng luôn lựa chọn cũ, không hỏi. Chọn rồi bấm "Quay lại", bấm Chạy cũng chạy thẳng. Chọn nhầm thì phải đóng hộp và chọn lại cả hai thư mục | Hộp chạy hiện "HD900012: dùng HD-B.xlsx · Đổi". Hoặc mỗi lần chạy mở lại hộp chọn, giữ sẵn lựa chọn cũ. Sửa câu cho khớp |
| R-5 | P1 | Chọn tệp khi đơn trùng | Không biết bản nào đúng thì không có lối đi: chỉ có chọn đại, hoặc quay lại. Hộp cũng không ghi ngày của đơn để mở KiotViet tra | Ghi ngày giờ của đơn cạnh mã. Thêm lựa chọn "Chưa biết, tách đơn này ra kiểm tra sau" cho từng đơn. CR-046 mới duyệt hai cách cho cả bước, nên **BA và chủ dự án cần quyết** |
| R-6 | P1 | Hộp chạy, Kết quả | Chạy xong 4 ngày, chưa lưu, bấm ✕: đóng ngay, mất kết quả và thư mục đã chọn. Đánh dấu thêm một ngày thì kết quả của mọi ngày đã chạy về "—" | Còn kết quả chưa lưu thì hỏi trước khi đóng. Đánh dấu thêm ngày không xóa kết quả ngày khác |
| R-7 | P1 | Gom dòng | Muốn mỗi phương thức một cột thì phải tự gõ từng giá trị, không biết tệp ghi "TM" hay "Tiền mặt". Gõ khác chữ là tiền vào cột Khác, chạy xong mới biết. Enter không thêm; gõ "Chuyển khoản" rồi bấm Lưu thì chữ đó mất, không báo | Sau một lần chạy thử, cho chọn từ danh sách giá trị có trong tệp. Enter là Thêm. Còn chữ chưa thêm thì không cho Lưu và nói rõ |
| R-8 | P1 | Hộp chạy (D-4) | "Chỉ đọc tệp có tên chứa" nằm sau biểu tượng phễu. Tôi gõ vào "Tìm tệp" trước, bảng còn một tệp nhưng app vẫn đọc đủ. Dùng đúng ô trong phễu thì tệp bị loại biến mất, dòng tổng chỉ ghi "1 tệp" | Bỏ khỏi phễu. Đặt một dòng riêng cạnh tên thư mục: "Chỉ đọc tệp có tên chứa: [ ]". Tệp bị loại vẫn hiện mờ "Không đọc", dòng tổng ghi "1/4 tệp" |
| R-9 | P1 | Hộp chạy, Kết quả (cả kỳ) | Ngày của phiếu trả điền sẵn từ 30/11 trong khi tôi kiểm tháng 12. Ô đó nằm dưới mép màn, nút Chạy đã bật. Kết quả chỉ ghi "Cả kỳ · ghi vào 31/12/2026", không ghi hai khoảng ngày đã dùng. "2 dòng ngoài khoảng ngày" không có nút Xem | Đầu kết quả ghi "Hóa đơn 01/11 – 31/12 · Trả hàng 01/12 – 31/12". Thêm Xem cho dòng ngoài khoảng. Chọn xong thư mục thì thu bảng tệp lại để thấy đủ hai khoảng ngày |
| R-10 | P1 | Hộp chạy, Kết quả | "✗ 2 kết quả" không cho biết tốt hay xấu. Trên cùng màn, "0 đơn cần kiểm tra" nằm trên bảng có hai dòng "Cần kiểm tra" | "2 đơn lệch" hoặc "2 chỗ cần kiểm tra". Ở dòng Gộp ghi "0 đơn trùng chưa xử lý" |
| R-11 | P2 | Hộp chạy | Tổng ghi 215 dòng, cộng bốn ngày chỉ được 170. Không có chỗ nào giải thích 45 dòng kia | Ghi "45 dòng trùng, chỉ tính một lần" dưới bảng các ngày |
| R-12 | P2 | Đơn trùng (D-18) | "Xem" ở dòng "Bỏ 18 đơn trùng" mở thẻ Bảng đã gộp, phải bấm thêm thẻ Đơn trùng. `HD900012` chỉ ghi "Khác nội dung", không nói bị bỏ vì tôi chọn tệp kia. Đơn giống hệt không ghi đã giữ ở tệp nào | Có đơn bị bỏ thì mở thẳng Đơn trùng. Lý do: "Khác nội dung, bạn chọn HD-B.xlsx". Thêm cột "Đã giữ ở tệp" |
| R-13 | P2 | Kết quả | Tôi chọn `HD-B.xlsx`, `HD900012` lệch +199.000. Dòng này không nói số tiền đến từ lựa chọn của tôi | Ghi ở dòng đó "Bạn đã chọn HD-B.xlsx" |
| R-14 | P2 | Hộp chạy | 04/12 không được chọn và nằm dưới mép màn. Nút chỉ ghi "Chạy 3 ngày" nên dễ tưởng đã đủ | Cạnh nút: "Không chạy 1 ngày: 04/12". Tự thu bảng tệp khi cả hai thư mục đọc xong |
| R-15 | P2 | Mọi hộp | Thông báo góc phải che nút "Lưu lần đối soát" và nút Chạy, bấm không được cho tới khi nó tắt | Đặt thông báo phía trên chân hộp |
| R-16 | P2 | Sơ đồ (D-12) | Thêm Lấy cả thư mục thì tự nối, thêm Gộp các tệp ngay sau đó thì không. Khung ghi "Nối bước Lấy cả thư mục vào đây" nhưng không có ô để chọn | Chỉ có một bước Lấy cả thư mục chưa nối thì tự nối. Mục Nhận dữ liệu có ô "Nhận từ…" |
| R-17 | P2 | Lịch sử | Cột "Ngày" không rõ là ngày bán hay ngày chạy, không có giờ chạy. 01/12 và 02/12 cũng ghi "HD900012: HD-B.xlsx" dù đơn đó là của 03/12 | "Ngày bán" và "Chạy lúc". Chỉ ghi đơn đã chọn ở ngày của nó |
| R-18 | P3 | Danh mục, khung thuộc tính | Không hiểu "Khai báo cột". "Get Data › From Folder" không giúp người dùng Excel tiếng Việt | "Mẫu cột của tệp". Dùng tên lệnh tiếng Việt của Excel |

**Sáu việc**

1. Hóa đơn với báo cáo, từng ngày: **xong**. Ngập ngừng khi chọn tệp cho `HD900012` (R-5) và ở chữ "Không có giao dịch" ngày 04/12 (R-2).
2. Trả hàng tháng 12: **xong**, 7 phiếu, 2 điều kiện không đạt. Suýt để lẫn 30/11 (R-9).
3. Đơn trùng bị bỏ và lý do: **xong**, 18 đơn, 45 dòng. Mở nhầm thẻ trước; phải tự ghép lý do của `HD900012` (R-12).
4. Tin kết quả của ngày được không: **chưa trả lời chắc được**. Đơn đang tách, đơn trống ngày, dòng trống mã thì màn nói rõ và Xem tới đúng dòng. Tệp không đọc thì màn im lặng (R-1), số của thư mục lẫn với số của ngày (R-3).
5. Gom dòng: **đặt được cấu hình**. Số dòng và số lớn nhất tìm thấy ngay; phương thức thanh toán phải đoán chữ (R-7). Bản vẽ chỉ có kết quả mẫu gom theo ngày nên chưa xem được bảng mỗi đơn một dòng.
6. Chỉ đọc một loại tệp: **làm được sau khi tìm nhầm ô** (R-8). Bản vẽ không có thư mục lẫn hai loại tệp, tôi thử bằng cách lọc tên `HD-B`.

**Tiêu chí**

- Đạt trên bản vẽ: UX-01, UX-04, UX-05, UX-06, UX-07, UX-09, UX-10, UX-12, UX-13.
- UX-02: câu từ chối đúng; chưa thử kéo dây và bàn phím.
- UX-08: đạt khi đóng rồi mở lại hộp; trong cùng hộp thì vướng R-4.
- UX-11: chưa đạt theo chữ hiện nay vì D-1; còn thiếu trường hợp tệp không đọc (R-1).
- UX-14: ra hai cột khác tên; chưa kiểm được phần chọn ở Kiểm tra điều kiện vì hộp đó không vẽ.
- UX-03: không kiểm được trên bản vẽ.

**Ý về điểm khác của designer**

- D-1: đồng ý, báo vàng cả đợt thì không biết xem ngày nào. Hai điều kiện: hai bản của đơn khác ngày nhau thì cả hai ngày đều "Chưa đầy đủ"; và phải sửa R-3, vì 01/12 đang vừa xanh vừa ghi "1 đơn cần kiểm tra".
- D-4: không đồng ý (R-8). Lý do tách khỏi ô Tìm tệp là đúng, nhưng phễu là chỗ để lọc cái đang xem.
- D-5: đồng ý, dấu hỏi dễ hiểu.
- D-9: đồng ý, ba lựa chọn đọc được ngay trong khung.
- D-12: đồng ý, cần làm nốt cho Gộp các tệp (R-16).

## Dev

Đọc code ở nhánh `feature/cr-046-combine-files` (ba43ee5), chưa build, chưa đo. S: tới 1 ngày; M: 2–4 ngày; L: 5 ngày trở lên. Viết tắt: `wf` = `audit-core/src/workflow.rs`, `store` = `audit-core/src/workflow_store.rs`, `steps` = `audit-core/src/user_steps.rs`, `cat` = `workflow-engine/src/catalog.rs`.

### Trả lời

| # | Kết luận | Bằng chứng | Thiết kế nhỏ nhất chạy được | Cỡ |
|---|---|---|---|---|
| 1. UXQ-2, cột thêm | Được, có sửa | Lưu quy trình chỉ kiểm hình dạng, không kiểm cột có thật (`store:270`), nên lưu được. Khi chạy, thiếu cột là cả bước lỗi `FILTER_COLUMN_UNKNOWN` (`steps:117-121`). Giao diện suy cột từ khai báo (`tableFilter.ts` `columnsAfter`) | Xem Q-D1 | M |
| 2. Đọc trước khi chạy | Được, có sửa | Lệnh chạy là hàm đồng bộ, giữ khóa CSDL suốt lần chạy (`src-tauri/workflows.rs:646,668`). Quét thư mục không mở tệp (`folder_scan.rs:1`). Đã có `blocking()` chạy nền (`license_client.rs:657`) | Lệnh `prepare_run` chạy nền, báo "12/31" bằng sự kiện, dừng bằng cờ khi đóng hộp. Bảng đã đọc giữ trong `AppState` theo SHA-256 của tệp và của khai báo; đóng hộp thì bỏ. Trước khi chạy băm lại tệp, khác thì M-11 | M |
| 3. Dừng để chọn tệp | Được, có sửa | Bộ chạy đi một mạch, không có chỗ dừng giữa chừng (`execute.rs:233`). `preview_link` đã chạy riêng các bước đứng trước một bước (`store:1826`) | Không thêm "tạm dừng". `prepare_run` chạy hết phần Lấy thư mục và Gộp, trả mọi đơn phải chọn của mọi nguồn cùng lúc. Chạy lại với `choices` = bước, đơn, SHA-256 tệp. Lưu `choices` trong `inputs_json`; Lưu và Chạy lại đọc từ đó, giá trị lạ thì từ chối | M |
| 4. Đơn đang tách | Được, phần khó nhất | `UserTable` chỉ có dòng thường (`steps:76`). Dò và ghép đã có `Undecided` ra "chưa đủ dữ liệu" (`link.rs:356,389-412`). Đối soát chỉ có ba trạng thái Có ở (`reconcile_tables.rs:849`) | Thêm `held` (dòng, mã đơn, lý do, các ngày) vào `UserTable`; mỗi bước xử lý theo bảng CR-046 §4. Đối soát thêm cờ "đang tách" ở dòng, không thêm giá trị Có ở | L |
| 4b. Từng ngày | Được | Bắt đầu chưa có tham số (`cat:278-286`). Giao diện đã chạy từng ngày một, có dừng sau ngày (`RunWorkflowModal.tsx:210-230`) | Tham số `run_by` ở Bắt đầu; vắng = Cả kỳ. Giữ vòng lặp ở giao diện, mỗi lượt cắt dòng của ngày từ bảng đã gộp sẵn trong bộ nhớ | M |
| 4c. D-1 | Đồng ý | CR-046 §3.4 chỉ bắt mọi ngày nêu đơn không rõ ngày | Đơn đang tách tính cho **mọi ngày có trong các bản** của nó; có bản trống ngày thì tính cho mọi ngày | — |
| 5. R-1, R-2 | Được | Kết quả chỉ biết tệp đã đọc (`Used.files`, `wf:165`). `inputs_json` là JSON tự do (`0019:25`) và đã chứa tệp lỗi, số nhánh (`store:1524`) | Thêm `skipped`: tên tệp, lý do (hỏng, bỏ chọn, lọc theo tên, giống hệt), ngày đầu và cuối nếu đã đọc. Lõi tự tính bằng cách so với thư mục. Lịch sử đọc cùng chỗ | S |
| 6a. Nhiều cách lấy | Được | Một cột chỉ nằm trong một danh sách (`steps:291-296`); khóa cột ra = khóa cột vào (`steps:330`) | Thêm danh sách `min`, `max` như `sum`, và ô Đếm. Cột ra `<khóa>_min`, `<khóa>_max`, `row_count`. Quy trình cũ không đổi. Không cho Lấy 1 lần cùng Cộng dồn trên một cột | M |
| 6b. Gom theo ngày, tháng | Được | So nhóm bằng chữ gốc (`source_table.rs` `group_of`). `made()` không ghi chữ gốc cho Ngày giờ (`steps:198`), nên gom tiếp trên cột đó sẽ mất nhóm: phải sửa cùng lúc | Theo ngày: vẫn là Ngày giờ, 00:00. Theo tháng: cột Chữ "2026-12", để không hiện thành 01/12 | trong 6a |
| 6c. Tách thành cột | Được, biết cột trước khi chạy | Cột sau Gom suy từ tham số ở cả hai phía (`steps:330`, `tableGroup.ts` `groupedColumns`) | Tham số mới, mỗi giá trị có mã cố định để đổi tên không đứt bước sau. Không dùng lại kiểu "Các loại": kiểu đó tự sinh cổng ra (`cat:173`) | M |
| 7. Hướng dẫn | Được | Test offline chỉ tìm địa chỉ trong `src/` và `index.html`, và khóa quyền ở `core:default`, `dialog:default` (`offline.test.ts:46-61`) | Địa chỉ nằm trong Rust. Gọi thẳng `tauri_plugin_opener::open_url`, **không** đăng ký plugin: không thêm quyền, không chèn script vào webview. Bản 2.5.4, Apache-2.0 hoặc MIT. Câu M-02 lấy địa chỉ từ lỗi Rust trả về. Lệnh mới phải có hàng trong `license_gate` | S |

**Bộ nhớ (ước tính, chưa đo).** Một ô khoảng 250 byte (chữ gốc, giá trị, chữ cột, khóa). 200.000 dòng × 20 cột khoảng 1 GB cho **một** bản. Hiện mỗi đường nối chép nguyên bảng (`execute.rs:256-260`) và giữ mọi kết quả tới cuối lần chạy, nên bốn, năm bước là hết RAM của máy 16 GB. Bắt buộc đổi `Data::Table` sang `Arc` (S) trước khi có Gộp. Giới hạn nên tính theo **số ô**, chốt sau khi đo ở CMB-002.

### Tranh luận

| # | Tài liệu, bản vẽ | Dev | Đề xuất |
|---|---|---|---|
| Q-D1 | Cột thêm chọn được ở bước sau, sau khi Chạy thử | Nếu bước sau nhớ một cột ngoài khai báo, tháng sau không tệp nào có cột đó thì bước lỗi. Tệp khai báo theo chữ cột (`POSITION`) không có tên cột đáng tin để ghép giữa các tệp | Vẫn hiện cột thêm ở Bảng đã gộp. Ở bước sau, cột ghi "cột thêm"; chọn nó thì app thêm vào khai báo cột, không bắt buộc. Sau đó tệp thiếu cột ra `COLUMN_ABSENT`, bước không lỗi. Khai báo theo chữ cột: chỉ báo "có cột ngoài khai báo". **Hỏi chủ dự án**, vì khai báo dùng chung giữa các quy trình |
| Q-D2 | Đơn không rõ ngày chỉ được liệt kê | Chạy từng ngày, đơn đó vắng ở Hóa đơn nên Đối soát báo "chỉ có ở Báo cáo": sai | Dùng chung cơ chế `held` với lý do "không rõ ngày". Vì vậy chạy từng ngày phải làm **sau** CMB-004 |
| Q-D3 | Bảng CR-046 §4 không có Kiểm tra điều kiện, Xuất Excel | Nối Bảng đã gộp thẳng vào Kiểm tra thì đơn đang tách biến mất khỏi kết quả | Kiểm tra: mỗi đơn đang tách ra một dòng "chưa đủ dữ liệu"; kiểm theo nhóm thì nhóm bị chạm chưa đủ dữ liệu. Xuất Excel ghi số đơn đang tách. **BA bổ sung** |
| Q-D4 | Cột còn lại tên **Khác** | "Khác" đã là một phương thức thanh toán có sẵn (`source_schema.rs` `DEFAULT_PAYMENT_METHODS`); khai "Khác" thì trùng tên cột | Đổi thành **Ngoài danh sách**. Là sửa chữ của CR-046 §3.5 |
| Q-D5 | Lịch sử không hiện là sạch | Trạng thái chỉ có ba giá trị (`0006`) | Dùng `PARTIAL` cho mọi lần chạy chưa đầy đủ, đổi chữ "Có bước không chạy" thành "Chưa đầy đủ", lý do nằm trong `inputs_json`. Không cần migration. Sửa một câu ở spec §5 |
| Q-D6 | R-5: "Chưa biết, tách đơn này ra" | Rẻ khi đã có `held`: thêm một giá trị của `choices` | Đồng ý, làm trong CMB-004 nếu chủ dự án duyệt |
| Q-D7 | Dòng tách mất cột khóa sau Gom | Không biết nó thuộc mã nào, nên mọi kết luận "chỉ có ở một tệp" của bước sau đều không chắc | Khi đó mọi mã một phía ra chưa đủ dữ liệu, và nêu lý do |
| Q-D8 | AC-14: mỗi tệp chỉ đọc một lần | Phải băm lại tệp để biết tệp có đổi | Hiểu là "mở và phân tích Excel một lần". Chạy lại từ Lịch sử vẫn phải đọc cả thư mục cho mỗi ngày |

### Chỗ tốn hơn giá trị

| Bản vẽ | Vì sao tốn | Cách rẻ hơn |
|---|---|---|
| Tìm, lọc, lật trang trên mọi dòng của Bảng đã gộp | Kết quả chỉ gửi 500 dòng đầu (`store:1265`); gửi hết là chép cả bảng sang webview | Giữ 500 dòng. Gửi thêm riêng: đơn trùng, dòng trống mã, dòng trống ngày, mỗi loại tối đa 500, kèm tổng số. "Xem" mở đúng danh sách đó |
| Hộp chọn tệp hiện mọi đơn, mở rộng cả đơn | Hai thư mục xuất khác mẫu có thể ra hàng nghìn đơn khác nội dung | Gửi chi tiết 50 đơn đầu, còn lại chỉ mã. "Dùng tệp này cho các đơn còn lại" vẫn áp dụng cho tất cả |
| "Thêm cách lấy" nhiều hàng trong một ô | Phải viết lại bảng cột | Giữ ô chọn hiện có, thêm hai ô đánh dấu Nhỏ nhất, Lớn nhất |
| Hàng tệp hiện dần khi đọc | Vẽ lại bảng theo từng tệp | "Đang đọc 12/31 tệp…", xong thì hiện cả bảng |
| "Nối tới…" liệt kê bước không hợp lệ (D-14) | Danh sách dài gấp nhiều lần ở mọi bước | Chỉ làm cho cổng của Lấy cả thư mục |
| R-7: chọn giá trị từ tệp | Rẻ | Bước Gom đã phải nêu giá trị lạ; bấm vào giá trị đó là thêm |

### Thứ tự làm

CMB-008 không làm một cục ở cuối: mỗi lát có giao diện của nó. **Không lát nào cần migration**, vì đơn trùng, lựa chọn, tệp bỏ qua đều nằm trong `inputs_json`. Chỉ cần migration nếu muốn lưu đơn trùng vào `record_outcome` (cột loại chỉ nhận hai giá trị, `0010`) hoặc tìm đơn trùng bằng SQL.

| # | Lát | Kiểm được bằng | Cỡ |
|---|---|---|---|
| 1 | CMB-006: tên bước, mô tả, nút Hướng dẫn | AC-15, test offline. Phát hành sau CMB-007 | S |
| 2 | CMB-010: Đếm, Nhỏ nhất, Lớn nhất, ngày, tháng, 5 cột nhóm | AC-17, 18, UX-14 | M |
| 3 | CMB-011: Tách thành cột | AC-19, UX-13 | M |
| 4 | Nền: lệnh chạy nền, `Arc`, trạng thái "Chưa đầy đủ" và lý do, tệp bỏ qua cho bước Thư mục cũ (R-1) | AC-11, đo RAM trước và sau | M |
| 5 | CMB-002: cột "Ngày bán"; đọc trước có tiến độ, dừng, bộ nhớ đệm; đo 31 tệp. Bước mới để `Reserved` | AC-1, UX-03, 04 | M |
| 6 | CMB-003: Lấy cả thư mục, Gộp các tệp, chỉ cách **Dừng để chọn tệp**, chạy cả kỳ. Chưa cho chọn Tách | AC-3, 4, 7, 8, 9; UX-06, 07, 08 | L |
| 7 | CMB-005a: Lọc khoảng ngày. **Xong quy trình 2** | AC-10, UX-10 | M |
| 8 | CMB-004: `held` qua mọi bước, mở cách Tách; `NO_COMMON_KEYS` tách thành một commit riêng | AC-5, 6, 13; UX-05, 11, 12 | L |
| 9 | CMB-005b: chạy từng ngày ở Bắt đầu; bước Thư mục cũ thành `Legacy`. **Xong quy trình 1** | AC-2, 12, 14; UX-09 | M |

CMB-007 ở repo khác, làm song song, phải lên trước lát 1 khi phát hành. Cần quyết trước lát 3: Q-D4; trước lát 6: Q-D1; trước lát 8: Q-D3, Q-D6.

## Sửa vòng 1

Bản vẽ và `01-luong-man-hinh.md` đã sửa cùng nhau. "Chờ" là chờ chủ dự án duyệt; bản vẽ vẽ theo đề xuất.

| # | Kết quả | Ghi chú |
|---|---|---|
| R-1 | Đã sửa | Tệp hỏng đã bỏ chọn: mọi ngày "Chưa đầy đủ". Tệp tự bỏ chọn hoặc loại theo tên: chỉ nêu tên, kể cả ở Lịch sử |
| R-2 | Đã sửa | Bỏ hẳn "Không có giao dịch". Muốn ghi "Có ở HD-B.xlsx" thì `skipped` phải giữ **danh sách ngày**, ngày đầu và cuối chưa đủ (Dev) |
| R-3 | Đã sửa | Hai dòng riêng: cả thư mục, ngày này. Bảng Gộp lọc sẵn theo ngày đang xem |
| R-4 | Đã sửa | Hộp chạy hiện lựa chọn và nút Đổi. Đổi thư mục thì lựa chọn của tệp không còn tự mất hiệu lực |
| R-5, Q-D6 | Đã vẽ, **chờ** | Ngày giờ của đơn: xong. "Chưa biết, tách đơn này ra kiểm tra sau": UXQ-4 |
| R-6 | Đã sửa | Đổi thư mục hoặc tệp vẫn bỏ kết quả cũ, vì kết quả đó không còn đúng nguồn |
| R-7 | Đã sửa | Trước khi Chạy thử vẫn phải gõ tay |
| R-8 | Đã sửa | Bỏ D-4. Thêm trạng thái "Thư mục lẫn hai loại tệp" |
| R-9, D-15 | Đã sửa | Ngày vẫn điền theo tệp (D-17), nay nhìn thấy đủ trước khi chạy. Khoảng rộng hơn dữ liệu: chỉ nhắc |
| R-10 | Đã sửa | "N chỗ cần kiểm tra"; "0 đơn trùng chưa xử lý". M-14 đổi theo; câu trong CR-046 §4 còn ghi "cần kiểm tra" |
| R-11 – R-17 | Đã sửa | R-12 thay D-18: lý do ghi "bạn chọn HD-B.xlsx", có cột "Đã giữ ở tệp" |
| R-18 | Sửa một phần | "Mẫu cột của tệp" mới đổi trong bản vẽ và tài liệu này. Chỉ thêm "Lọc" cạnh Filter; các tên lệnh Excel khác chưa chắc tên tiếng Việt chính thức nên để nguyên |
| D-1 | Đã sửa | Tính theo mọi ngày có trong các bản của đơn. Có trạng thái "đơn tách có ở hai ngày" |
| Q-D1 | Đã vẽ, **chờ** | "Sẽ thêm vào mẫu cột" |
| Q-D2 | Đã sửa | Đơn không rõ ngày ra "chưa đủ dữ liệu", không ra "chỉ có ở Báo cáo" |
| Q-D3 | Đã sửa | Kiểm tra: mỗi đơn một dòng. Xuất Excel nêu số đơn. Kiểm theo nhóm chưa vẽ |
| Q-D4 | Đã vẽ, **chờ** | "Ngoài danh sách"; CR-046 §3.5 còn ghi "Khác" |
| Q-D5 | Đã sửa | "Chưa đầy đủ" ở mọi màn |
| Q-D7, Q-D8 | Để lại | Thuộc phần lõi, không có màn riêng |
| Chỗ tốn của Dev | Đã sửa | 500 dòng đầu; danh sách riêng cho đơn trùng, trống mã, trống ngày; 50 đơn có nội dung; ô đánh dấu Nhỏ nhất, Lớn nhất; "Nối tới…" chỉ từ chối ở Lấy cả thư mục |

Việc 5 thử ở Gom dòng (đặt cấu hình rồi Chạy thử) hoặc trạng thái "Sau khi chạy: mỗi đơn một dòng". Việc 6 thử ở "Thư mục lẫn hai loại tệp".
Còn hở: chạy một ngày nằm trong tệp tự bỏ chọn thì đơn ra "Chỉ có ở Báo cáo", kèm câu "HD-B.xlsx có dòng của ngày này nhưng không đọc". Reviewer xem câu đó đã đủ chưa, hay phải ghi "Chưa đầy đủ".

## Reviewer, xem lại vòng 1

Bấm lại trên bản vẽ: việc 1 và 4 với tệp hỏng, rồi với `HD-B.xlsx` bỏ chọn; việc 5; việc 6; từng mục R-1 đến R-17.

- **Đạt:** R-1 đến R-17. R-5 đạt trên bản vẽ, còn chờ chủ dự án duyệt.
- **Việc 1, 5, 6: xong.** Việc 5 ra đúng mỗi đơn một dòng; chạy thử xong thì chọn được "CK", "Ví" từ tệp. Việc 6 tìm thấy ô tên tệp ngay.
- **Việc 4:** trả lời được khi có tệp hỏng. Chưa trả lời đúng khi chạy ngày nằm trong tệp bỏ chọn (N-1).

| # | Mức | Chuyện xảy ra | Đề xuất |
|---|---|---|---|
| N-1 | P1 | Bỏ chọn `HD-B.xlsx`, vẫn chạy 02/12: "Chạy xong · 16 chỗ cần kiểm tra", 16 đơn ghi "Chỉ có ở Báo cáo". Lịch sử cũng ghi như vậy | Xem dưới |
| N-2 | P3 | Tệp hỏng được nêu hai lần liền nhau, ở khung vàng và khung dưới | Đã có ở khung vàng thì bỏ dòng dưới |

**Điểm còn hở: có, gây hiểu nhầm.** App biết `HD-B.xlsx` có dòng của ngày 02/12 mà vẫn kết luận đơn chỉ có ở Báo cáo. Câu ghi chú nằm thứ tư trong khung xám, còn 16 dòng vàng đập vào mắt trước. Đây là thiếu dữ liệu, không phải chênh lệch (AGENTS §7). Nên ghi:

- Đầu kết quả, hàng của ngày và Lịch sử: "? Chưa đầy đủ". Lý do trong khung vàng: "HD-B.xlsx có dòng của ngày 02/12 nhưng không đọc (bỏ chọn)."
- Đơn chỉ thấy ở Báo cáo: mức "? Chưa đủ dữ liệu", nội dung "Không thấy trong các tệp Hóa đơn đã đọc". Không đếm vào "chỗ cần kiểm tra".
- 03/12 cũng "Chưa đầy đủ", vì `HD-B.xlsx` có dòng của ngày đó. Đơn có ở cả hai bên mà lệch tiền vẫn là "Cần kiểm tra".
- 01/12 giữ "✓": tệp bỏ chọn đã biết ngày và không có 01/12. Áp dụng như nhau cho tệp bị loại theo tên khi đã biết ngày của nó.

## Sửa vòng 2

| # | Kết quả | Ghi chú |
|---|---|---|
| N-1 | Đã sửa | Làm đúng đề xuất, cả với tệp loại theo tên và chiều ngược lại (tệp Báo cáo không đọc). Bảng các ngày cũng bỏ "Chỉ có Báo cáo" ở ngày đó. Thay điểm còn hở ở vòng 1 |
| N-2 | Đã sửa | Tệp đã nêu ở khung vàng thì không nhắc lại ở khung dưới |
| Tệp hỏng | Đã sửa (điều phối) | Mã một phía ra "chưa đủ dữ liệu" ở mọi ngày, vì chưa biết tệp hỏng có ngày nào |
