# CR-048 · Thảo luận: khóa hộp chạy, giữ hộp chạy khi xem kết quả

Yêu cầu của chủ dự án, 28/12/2026:

1. "Khi chạy thì không cho đổi thư mục, lock lại, khi chạy xong thì mới cho đổi để chạy cái mới."
2. "Xem và xác minh kết quả khi back về sơ đồ thì mất modal đang chạy nên xem lại phần này."

Các vai lần lượt: BA, Designer, Dev. Quyết định cuối ở `docs/change-requests/CR-048-run-dialog-session.md`.

## BA

**Nguyên tắc.** Chỉ có một phiên chạy, chính là hộp chạy đang có. Đang chạy thì không đóng được hộp, nên không thể rời quy trình, mở trình soạn hay mở đợt thứ hai. Lối ra duy nhất là "Xem và xác minh kết quả", và "← Sơ đồ" đưa về đúng hộp đó.

### Luồng

**Một lần chạy**

1. Bấm **Chạy** trên quy trình, chọn thư mục hoặc tệp. Thấy "Đang đọc 2/3 tệp…".
2. Bấm **Chạy**. Thấy "Đang chạy…", mọi ô chọn và nút đóng bị khóa.
3. Xong: thấy kết quả và mọi thứ mở khóa.
4. Bấm **Xem và xác minh kết quả** (chỉ có khi đã lưu): mở trang lần chạy. Bấm **← Sơ đồ**: hộp chạy hiện lại, còn nguyên kết quả.

**Nhiều ngày, xem một ngày khi ngày khác còn chạy**

1. Bấm **Chạy 3 ngày**. Kết quả hiện dần theo hàng.
2. Bấm **Xem** ở 01/12, rồi **Xem và xác minh kết quả**. Trang lần chạy mở, 02 và 03/12 vẫn chạy.
3. Bấm **← Sơ đồ** (hoặc Esc). Hộp chạy hiện lại, vẫn mở 01/12, các hàng ghi tiến độ hiện tại.

**Đóng hộp**

- Đang chạy: X, **Hủy**, Esc và bấm ra ngoài không đóng được. Nhiều ngày thì có **Dừng sau ngày này**.
- Đang đọc: đóng được, việc đọc dừng.
- Đã xong, còn kết quả chưa lưu: hỏi "Kết quả của N ngày chưa lưu sẽ mất." (M-21 của CR-047).
- Đã xong, đã lưu hết: đóng ngay.

**Chạy thử trong trình soạn:** khóa như chạy thật. Xong thì đóng để sửa tiếp, không hỏi M-21.

**Đợt mới:** khi đợt cũ xong, chọn thư mục khác ngay trong hộp, kết quả cũ mất, lần đã lưu vẫn ở **Lịch sử**. Hoặc đóng hộp rồi bấm **Chạy**: hộp trống.

### Quy tắc BA đề xuất

- **BR-48.1 Khóa khi đang đọc:** nút chạy, ô chọn ngày và ô chọn tệp. Nút chọn thư mục, chọn tệp vẫn dùng được; chọn lại thay lần đọc cũ.
- **BR-48.2 Khóa khi đang chạy:** chọn thư mục, chọn tệp, ngày bán, khoảng ngày, "Chỉ tệp có tên chứa", ô chọn tệp, ô chọn ngày, thư mục lưu, **Lưu khi chạy**, nút chạy, mọi cách đóng hộp.
- **BR-48.3 Vẫn dùng khi đang chạy:** **Xem**, **Xem chi tiết**, chọn bước xem kết quả, **Xem và xác minh kết quả**, **Dừng sau ngày này**.
- **BR-48.4 Mở khóa** khi ngày cuối xong. Ngày lỗi không dừng đợt. **Dừng sau ngày này**: mở khóa khi ngày đang chạy xong; ngày chưa chạy ghi "—".
- **BR-48.5** Ở trang lần chạy, khi đợt còn chạy: **Chạy lại** bị tắt với lý do "Đang chạy".
- **BR-48.6** "Xem và xác minh kết quả" không đóng phiên chạy. "← Sơ đồ" và Esc đưa về hộp chạy với cùng lựa chọn, kết quả, ngày đang mở.
- **BR-48.7** Đổi thư mục, tệp, khoảng ngày hoặc ngày bán sau khi chạy: bỏ kết quả cũ. Đổi tệp của một ngày: chỉ bỏ kết quả của ngày bị đổi. Tick ngày, **Lưu khi chạy**, thư mục lưu: giữ kết quả.
- **BR-48.8** Đóng hộp là kết thúc phiên. Mở lại thì hộp trống.

### Tranh luận trong vai BA

A thiên về người dùng, B thiên về gọn và an toàn.

1. **Đóng hộp khi đang chạy.** A: ẩn hộp, chạy nền, nút quy trình ghi "Đang chạy 2/3". B: phải thêm nút trạng thái, hỏi khi rời quy trình, khóa **Sửa** (lưu đè phiên bản làm các ngày sau chạy nội dung khác). Kết quả: khóa đóng, đã có **Dừng sau ngày này**. Đánh đổi: lần chạy đơn không dừng được.
2. **Về từ trang lần chạy.** A: tự hiện lại hộp. B: thêm nút "Về hộp chạy". Kết quả: tự hiện lại, đúng lời "mất modal".
3. **Khóa chọn thư mục khi đang đọc.** A: khóa. B: chọn nhầm thư mục lớn thì chỉ còn cách đóng hộp. Kết quả: không khóa.
4. **Chạy thử có khóa đóng không.** A: không lưu gì nên cho đóng. B: mở lại sẽ chọn được thư mục khác khi lần cũ còn chạy. Kết quả: khóa như chạy thật.
5. **Chạy lại cả đợt nên bỏ qua ngày đã xong?** Để cho lát sau của CR-047.

## Designer

**Hiện trạng.** Mọi ô chọn đã tắt khi đang chạy. Khóa bị thủng vì đóng hộp được khi đang chạy: mở lại là hộp mới, chọn thư mục khác được trong khi lần cũ còn chạy. Phần nhìn thấy chỉ cần khóa đóng, một câu lý do và đường về.

### Quyết định

| Chỗ | Đang đọc | Đang chạy | Xong |
|---|---|---|---|
| Nút trái chân hộp | **Đóng** | **Đóng**, mờ | **Đóng** |
| X | dùng được | mờ | dùng được |
| Esc | đóng | không đóng | như nút **Đóng** |
| Câu ở chân hộp | như cũ | "Đang chạy ngày 02/12/2026 (2/3). Chạy xong mới đổi hoặc đóng được." | như cũ |
| Chọn thư mục, tệp, ngày | dùng được | mờ | dùng được |
| Dừng (nhiều ngày) | không có | **Dừng sau ngày này**; bấm xong thành "Sẽ dừng sau ngày này", mờ | không có |

1. **Khóa đóng hẳn, không hỏi.** Chân hộp không cuộn nên câu lý do luôn thấy.
2. **Ô khóa chỉ mờ.** Không thêm biểu tượng khóa, lớp phủ hay chú thích từng ô.
3. **Đường về.** Còn phiên chạy thì nút ghi **← Kết quả chạy**; mở từ Lịch sử thì giữ **← Sơ đồ**. Về tới nơi: đúng ngày đang mở, cuộn tới kết quả, tiêu điểm ở **Xem và xác minh kết quả**.
4. **Trang lần chạy khi đợt còn chạy:** một dòng chữ "Đang chạy ngày 02/12/2026 (2/3)", **Chạy lại** mờ.
5. **Hỏi khi đóng (M-21) chỉ với nhiều ngày** có ngày xong mà chưa lưu.

### Khác với BA

| Điểm | BA | Designer | Kết quả |
|---|---|---|---|
| Nhãn đường về | Giữ "← Sơ đồ" | Bấm vào lại thấy hộp kết quả, nhãn không còn đúng | "← Kết quả chạy" khi còn phiên |
| M-21 | Hỏi cả một lần chạy | Người dùng đã tự tắt **Lưu khi chạy**, hỏi mỗi lần là phiền; cả đợt nhiều ngày thì đáng hỏi | Chỉ hỏi với nhiều ngày |
| Khóa ô khi đang đọc | Khóa ô ngày, ô tệp | Chủ dự án chỉ nói "khi chạy"; đổi ô chọn không ảnh hưởng việc đọc | Chỉ tắt nút chạy |
| Nút "Hủy" | Giữ | Đang chạy: tưởng là hủy lần chạy. Xong: không còn gì để hủy | "Đóng" ở mọi trạng thái |
| **Dừng sau ngày này** | Không nói sau khi bấm | Hiện bấm xong không thấy gì đổi | Đổi nhãn |

### Tranh luận trong vai Designer

C thiên về quen tay và trợ năng, D thiên về ít thứ trên màn hình.

1. **Esc khi đang chạy.** C: hộp không đóng được là trái thói quen, nên hỏi có dừng không. D: lần chạy đơn không dừng được nên câu hỏi không có đáp án; X mà nghĩa là "dừng" thì dễ bấm nhầm. Kết quả: khóa, có câu lý do luôn thấy.
2. **X mờ hay ẩn.** Kết quả: mờ, giữ chỗ; ẩn rồi hiện làm người dùng tưởng hộp hỏng.
3. **Tiến độ ở trang lần chạy.** D: bỏ. C: **Chạy lại** bị tắt mà không có lý do. Kết quả: một dòng chữ làm cả hai việc.

## Dev

Làm được cả, không cần migration, không đổi lõi Rust.

| Việc | Kết luận |
|---|---|
| Hộp sống qua trang lần chạy | Trang lần chạy là một nhánh `return` riêng nên hộp bị gỡ. Tách hộp ra một lớp bọc ngoài trang; phiên giữ quy trình, phiên bản, bước, cạnh lúc mở. Khi xem lần chạy chỉ ẩn phần hiện, trạng thái và vòng chạy còn nguyên |
| Kẽ hở lúc chọn thư mục (Designer tìm ra) | Có thật: từ lúc bấm **Chọn thư mục…** tới khi quét xong, nút chạy vẫn bật với thư mục cũ. Khóa hai chiều: đang chọn thì không chạy được, đang chạy thì không chọn được |
| Esc giữ lâu ở trang lần chạy | Bỏ qua phím lặp (`event.repeat`) |
| Nút tài khoản ở trang lần chạy | Chỉ mở bảng nổi, không gỡ phiên. Đăng xuất hoặc hết giấy phép vẫn gỡ như trước |
| Bộ nhớ | Một phiên, mất khi đóng hộp. Không giữ nhiều phiên |
| Lần chạy đơn không dừng được | Đúng. Lõi chưa có chỗ dừng giữa chừng; để CR khác nếu cần |

**Tranh luận.** Phương án "ẩn hộp, chạy nền" (vai A của BA) phải cấm sửa quy trình trong lúc chạy, vì "Lưu" ghi đè nội dung và các ngày sau sẽ chạy nội dung khác. Khóa đóng tránh được việc này mà không thêm luật. Chọn khóa đóng.
