# Nhật ký thay đổi

Ghi theo phiên bản ứng dụng (plan.md §16.2). Phiên bản cấu hình, schema và quy tắc được đánh số riêng.

## Chưa phát hành

## 0.4.2 — 30/12/2026

- **Kết quả lần chạy** có hai cột riêng: **Mã chứng từ** (mã hóa đơn, mã trả hàng) và **Dòng**. Đơn sai vài dòng thì ghi đúng các dòng đó, sai cả đơn thì ghi **Tất cả**. Tệp Excel xuất ra cũng vậy. Lần chạy đã lưu trước bản này không có mã ở các lỗi xét từng dòng.
- Các bảng kết quả, từ đối soát tới bảng của từng bước, có thêm **cột số thứ tự** hẹp ở đầu.
- Sửa lỗi: tên quy tắc lồng dài tràn sang ô bên cạnh và che nút ✕.
- Thẻ tiêu chí bị cắt tên: rê chuột vào để đọc tên và điều kiện đầy đủ.

## 0.4.1 — 29/12/2026

- **Nhận quy trình trùng tên** (CR-045): app hỏi **Ghi đè** quy trình đang có hay **Tạo quy trình mới**, thay vì luôn thêm " (2)". Ghi đè giữ lịch sử chạy, nhưng không hoàn tác được.
- **Tên bước dễ hiểu hơn** (CR-046): Bắt đầu, Lấy một tệp Excel, Lọc dòng, chọn cột, Gom dòng, Dò và ghép bảng, Đối soát hai bảng, Kiểm tra điều kiện. Dấu **?** ở danh mục và đầu hộp cấu hình nói khi nào dùng, giống gì trong Excel, và mở trang hướng dẫn. Quy trình cũ không đổi.
- **Gom dòng** thêm (CR-046): Đếm số dòng, Nhỏ nhất, Lớn nhất, gom theo ngày hoặc theo tháng, tối đa 5 cột nhóm, **Tách thành cột** (ví dụ TM, CK, Ví mỗi loại một cột).
- Bước **Gom dòng** và **Lọc dòng** nhanh hơn nhiều trên tệp lớn, kết quả không đổi (CR-046).
- **Tệp không đọc** trong thư mục (hỏng, bỏ chọn, tên không khớp) luôn được nêu tên và lý do ở kết quả và Lịch sử (CR-046). Ngày có dòng trong tệp đó ghi **Chưa đầy đủ**; mã không thấy vì chưa đọc hết tệp là chưa đủ dữ liệu, không còn báo "chỉ có ở một tệp".
- Cửa sổ không đứng khi chạy quy trình; lần chạy dùng ít bộ nhớ hơn (CR-046).
- **Hộp chạy** khóa mọi lựa chọn và không đóng được khi đang chạy; chạy xong mới đổi thư mục để chạy đợt mới (CR-048).
- **Xem và xác minh kết quả** không làm mất hộp chạy: **← Kết quả chạy** đưa về đúng ngày đang xem, các ngày còn lại vẫn chạy (CR-048). Đóng hộp mà còn kết quả nhiều ngày chưa lưu thì app hỏi lại.
- Sửa lỗi: lần chạy có mã **không so được** (ví dụ báo cáo thiếu cột tiền) vẫn ghi "✓ Không phát hiện sai sót". Nay hộp chạy, Lịch sử và tệp Excel xuất ra nêu số mã chưa đủ dữ liệu (CR-048 §5).
- Báo cáo cuối ngày có thêm cột **Ngày bán** (CR-046).
- Hộp chạy cho biết **ngày đầu, ngày cuối, số dòng** của từng tệp trong thư mục, lấy từ dữ liệu, và tệp nào không đọc được (CR-046), khi bấm **Kiểm tra tệp**. Đóng hộp thì dừng đọc.
- Bước mới **Lấy cả thư mục** và **Gộp các tệp** (CR-046): đọc mọi tệp, tên đặt thế nào cũng được, nối thành một bảng có Tên tệp và Ngày giao dịch. Đơn giống hệt ở nhiều tệp chỉ tính một lần, bản kia nằm ở **Đơn trùng**; đơn khác nội dung thì app dừng để bạn chọn tệp. Hiện chạy một lần cho cả kỳ.
- **Lọc dòng, chọn cột** lọc được theo khoảng ngày (CR-046): chọn Từ ngày, Đến ngày mỗi lần chạy, mỗi bước Lọc một khoảng. App báo số dòng ngoài khoảng và dòng trống hoặc sai ngày.
- **Kết quả lần chạy** gọn lại: một bảng **Lỗi** ghi rõ lỗi ở bước nào, một bảng **Đạt** gồm các mã, dòng đạt ở mọi bước, và bảng đối soát. Mã chưa kết luận được có thẻ riêng, chỉ hiện khi có. Kết quả riêng của từng bước chỉ hiện khi bấm bước đó trên sơ đồ.
- Sửa lỗi: **không thêm được tiêu chí có tên dài** (hơn khoảng 20 chữ, ví dụ "Giảm giá bằng 5% tổng tiền hàng"), và nhấn **Thêm** lần hai thì không thấy gì. Nay tên dài thêm được; khi chưa thêm được, lý do hiện ngay trong hộp.
- Sửa lỗi: ở hộp tiêu chí, ô chọn dấu chiếm gần hết hàng nên ô chọn cột ở Vế phải rất hẹp.
- **Tiêu chí** so được với **%, ×, ÷** của một cột, ví dụ Giảm giá hóa đơn = 5% Tổng tiền hàng. Tính chính xác, không làm tròn.
- **Kiểm tra tệp**: chọn thư mục xong app không tự mở tệp nữa; bấm nút này để xem ngày, số dòng và tệp không đọc được. Tệp đặt tên không đúng vẫn dùng được: sau khi kiểm tra, app lấy ngày trong dữ liệu.
- Bản này đổi cấu trúc dữ liệu (migration `0022`); không quay lại 0.4.0 trên dữ liệu đã nâng cấp.

## 0.4.0 — 25/12/2026

### Bước mới (CR-044)

- **Ghép bảng**: nối mỗi dòng với mọi dòng thỏa điều kiện ở bảng khác, theo 1–5 cặp cột khóa, điều kiện thêm và độ lệch phút trước / sau. Dòng không khớp vẫn được giữ. Có **Thẻ đơn** để xem một đơn cùng các đơn đã ghép.
- **Phân loại**: chia dòng vào các loại bạn tự đặt tên và điều kiện, mỗi loại một nhánh ra. Dòng không khớp vào **Chưa phân loại**, dòng thiếu dữ liệu vào **Chưa đủ dữ liệu**.
- **Kiểm tra** xét được theo nhóm dòng: nhóm đạt khi mọi dòng đạt, hoặc khi ít nhất một dòng đạt. Thêm phép so **cùng ngày / khác ngày**.

### Nhiều ngày trong một lần chạy

- **Thư mục Excel** thêm cách chạy **Gộp các ngày**: chọn Từ ngày – Đến ngày, các tệp nối thành một bảng. Tên tệp có khoảng ngày (`1-5.12.26`) đọc được. Mã có ở nhiều tệp ra kết quả Cảnh báo.
- Mỗi dòng và mỗi kết quả ghi rõ thuộc tệp nào, kể cả khi xuất Excel.

### Hộp chạy

- Chạy xong hiện ngay **Kết quả cuối**; danh sách **Xem kết quả của** mở kết quả từng bước. Quy trình kiểm tra theo nhóm có bảng kết quả của từng nhóm, cả nhóm đạt.

### Lưu ý

- Ghép bảng sau đó cộng tiền: một dòng khớp nhiều dòng thì tiền của nó lặp lại theo số dòng khớp. Gom nhóm theo mã đơn trước khi cộng.
- Bước mới là công cụ để bạn tự cấu hình. App không cài sẵn quy tắc trả hàng và mua lại; quy tắc này chưa được kế toán duyệt.

### Lưu ý khi nâng cấp

- Bản này đổi cấu trúc dữ liệu (migration `0021`). App tự sao lưu vào `%APPDATA%\com.accsoft.kiotviet-audit\backup` trước khi nâng cấp, thay bản sao lưu của lần nâng cấp trước.
- Không quay lại 0.3.2 trên dữ liệu đã nâng cấp.
- Bản 0.3.2 trở về trước không mở được quy trình có bước Ghép bảng hoặc Phân loại; người nhận cần cập nhật.

## 0.3.2 — 24/12/2026

### Quy trình được gửi (CR-042)

- Người nhận sửa, lưu, đổi tên, lưu trữ, nhân bản được quy trình mình nhận, cả cấu hình đi kèm. Sửa quy trình của người khác vẫn cần quyền sửa.
- Lần chạy vừa lưu hiện ngay trong **Lịch sử** khi đóng hộp chạy. Quy trình được gửi không kèm lần chạy của người gửi.

### Chạy

- Chạy tới đâu hay tới đó: thiếu tệp hoặc (khi **Chạy thử**) bước cấu hình sai thì bước đó đỏ kèm lý do, nhánh khác vẫn chạy và xanh.
- Bước mới **Thư mục Excel**, cạnh Tệp Excel: khi chạy chọn cả thư mục, app ghép tệp theo ngày trong tên (`hóa đơn 1.12.2026`), mỗi ngày một lần chạy. Tên không rõ ngày thì liệt kê riêng, hai tệp cùng ngày thì bạn chọn.
- Bước mới **Xuất Excel** sau Kiểm tra, Đối soát: đặt tên tệp, chọn màu dòng Lỗi / Cảnh báo / Thông tin, xuất tệp mới có cột ghi chú hoặc bản sao tô màu của tệp đã nạp. Không sửa tệp đã nạp, không ghi đè tệp có sẵn.

### Hộp chạy và bảng

- **Luôn lưu khi chạy** là công tắc trong menu ⋯; khi tắt, hộp chạy có công tắc **Lưu khi chạy** cho riêng lần đó.
- Chọn Ngày bán bằng lịch; chọn bảng kết quả hiển thị; nút sao chép cạnh mỗi mã trong bảng.
- **Cài đặt** không còn mục Bộ tiêu chí; cấu hình trong bước Kiểm tra.
- Nút **Kỹ thuật** chỉ còn hiện với owner và admin.

### Lưu ý khi nâng cấp (CR-043)

- **Mỗi quy trình chỉ còn bản mới nhất** (migration `0020`): các phiên bản cũ và nháp chưa lưu của chúng bị xóa. Lịch sử chạy giữ nguyên, lần chạy của bản cũ vẫn chạy lại được.
- App tự sao lưu dữ liệu vào `%APPDATA%\com.accsoft.kiotviet-audit\backup` trước khi nâng cấp và kiểm bản sao lưu; nâng cấp hỏng thì dữ liệu giữ nguyên. Lần nâng cấp sau xóa bản sao lưu này: cần các phiên bản cũ thì chép nó ra chỗ khác.
- Không quay lại 0.3.1 trên dữ liệu đã nâng cấp.
- Bản 0.3.1 trở về trước không mở được quy trình có bước Xuất Excel hoặc Thư mục Excel; người nhận cần cập nhật.

## 0.3.1 — 23/12/2026

### Kết quả chạy

- Chạy một phiên bản đã lưu giờ hiện kết quả trên sơ đồ: trạng thái, số dòng vào / ra của từng bước và bảng kết quả, bấm bước để xem chi tiết. Trước đây chỉ **Chạy thử** có phần này.
- Bỏ khung “Chưa lưu” và nút “Lưu lần đối soát”. **Luôn lưu khi chạy** giờ bật sẵn, tắt được ở cuối hộp chạy.

### Lưu và Lịch sử (CR-041)

- **Lưu** luôn ghi đè quy trình, không tăng phiên bản. Bỏ “Tạo phiên bản mới” và “Khôi phục”; cần hai biến thể thì dùng **Nhân bản thành quy trình mới**. Phiên bản tạo trước đây còn nguyên, xem được ở tab Phiên bản.
- Mỗi lần chạy trong Lịch sử giữ bản riêng của sơ đồ, cấu hình, kết quả, tên và SHA-256 từng tệp, nên sửa quy trình không làm đổi lần chạy cũ. Nội dung tệp Excel không được giữ.

### Lưu ý khi nâng cấp

- **Sao lưu dữ liệu trước khi cài**: thư mục `%APPDATA%\com.accsoft.kiotviet-audit`. Bản này đổi cấu trúc dữ liệu (migration `0019`); không quay lại 0.3.0 trên dữ liệu đã nâng cấp.
- Lần chạy có từ trước giữ nguyên kết quả. Sơ đồ của chúng được chép lại khi nâng cấp và có ghi chú có thể khác lúc chạy.

## 0.3.0 — 22/12/2026

### Gửi quy trình cho người khác (CR-040)

- Menu của quy trình có **Gửi cho người khác…**: gửi một bản sao độc lập tới mã nhận riêng của tài khoản kia. Trước khi gửi, hộp hiện mọi chữ có trong bản gửi để soát. Tệp Excel, dữ liệu và kết quả chạy không được gửi.
- Màn **Được gửi** ở danh sách quy trình: nhận hoặc bỏ qua. Bản nhận chạy được ngay trên tệp của mình, không phải khai báo lại; trùng tên thì thêm " (2)".
- Công tắc **Cho phép chia sẻ quy trình** mặc định tắt; người gửi và người nhận đều phải bật.

### Đăng nhập qua PortableSoftwareHub (CR-039)

- Sổ Cái không còn màn hình đăng nhập và nút Đăng xuất riêng. Đăng nhập, đổi tài khoản và đăng xuất ở PortableSoftwareHub.

### Khác

- Thẻ Tổng quan hiện đúng người tạo quy trình.
- Biểu tượng ứng dụng mới.

### Lưu ý khi nâng cấp

- Cài PortableSoftwareHub v0.1.0 trở lên **trước** khi cập nhật Sổ Cái: không có Hub thì không đăng nhập được.
- Người gửi cần quyền `workflow.edit`, người nhận cần `workflow.run`. Tài khoản owner cũng phải được cấp hai quyền này.
- Quy trình gửi đi nằm trên máy chủ cho tới khi được nhận hoặc bỏ qua, tối đa 30 ngày.

## 0.2.0 — bản thử (candidate), 12/12/2026

Chưa phải bản production (AGENTS.md §13): CR-028, CR-029, CR-030 còn chờ duyệt, chưa có golden test được kế toán duyệt và chưa có nghiệm thu của kế toán. Chỉ dùng với dữ liệu thử hoặc dữ liệu đã được phép dùng.

### Quy trình đối soát

- Trang quy trình: danh sách quy trình, các tab Tổng quan, Sơ đồ, Lịch sử, Phiên bản; khôi phục phiên bản cũ (CR-015).
- Trình sửa sơ đồ: kéo bước từ danh sách vào sơ đồ, phóng to bằng Ctrl + lăn chuột, đường nối thả vào cả khung bước, chạy thử bản nháp mà không lưu kết quả (CR-019).
- Kết quả chạy hiện ngay trên sơ đồ, khung kết quả kéo được độ cao và mở toàn màn hình (CR-022).
- Bước “Gom nhóm” thay cho gom nhóm trong khai báo tệp; dữ liệu cũ tự chuyển sang khi mở lần đầu (CR-023…CR-027).
- Không nối được hai bước khi kiểu dữ liệu không khớp; đường nối sai trong bản nháp cũ được tự chuyển sang cổng phù hợp khi mở.

### Đối soát hai tệp

- Hộp cấu hình đối soát dùng lời thường; phép so có thể tự báo chỗ lệch (CR-022).
- Nhóm phép so: gom các phép so theo mục đích, mỗi nhóm có cột kết quả riêng và báo thẳng ra cổng Kết quả, không cần bước Kiểm tra; phép so đặt được tên (CR-029).
- Kết quả và mã hiện bằng tiếng Việt: “Khớp hết”, “Khớp một phần”, “Chỉ có ở HDCT”… Tiêu chí trên bảng đối soát chọn giá trị từ danh sách thay vì gõ mã.

### Bộ tiêu chí

- Quy tắc “Nếu – thì” và “Ngược lại thì”, bảng tình huống, dừng khi dữ liệu không đủ để kết luận (CR-014, CR-024).
- Soạn theo luật hoặc theo bảng quyết định (CR-010).
- Điều kiện “Nếu” nối bằng VÀ hoặc HOẶC; VÀ được xét trước (CR-030).
- Khi chạy thử, bước Kiểm tra cho xem dữ liệu đã đọc và kết quả từng dòng.

### Nhập tệp

- Báo cáo cuối ngày: phương thức thanh toán lấy theo dòng tiêu đề (Khác, TM, CK, Ví, Thẻ) thay vì “ALL”, kèm số dòng Excel của tiêu đề (CR-028).

### Bảng

- Mọi bảng có ô tìm kiếm và nút lọc trên cùng một hàng; bảng kết quả chia trang, chọn được số dòng mỗi trang.

### Hiệu năng

- Ghi kết quả một lần chạy nhanh hơn; dữ liệu tạm của SQLite để trong bộ nhớ (CR-018).

### Lưu ý khi cài lên máy đang dùng bản cũ

- Sao lưu `%APPDATA%\com.accsoft.kiotviet-audit\audit.sqlite` trước khi cài. Lần mở đầu tiên sẽ chuyển dữ liệu gom nhóm cũ sang bước “Gom nhóm”.
- Bộ cài chưa được ký số nên Windows SmartScreen sẽ cảnh báo.
