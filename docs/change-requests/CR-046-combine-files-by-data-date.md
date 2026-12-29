# CR-046: Gộp tệp thành bước riêng, lấy ngày từ dữ liệu, tên bước dễ hiểu, link hướng dẫn

| | |
|---|---|
| Trạng thái | `APPROVED`, chủ dự án duyệt 28/12/2026, gồm chính sách khử trùng ở §4. §3.5 và §3.6 thêm theo yêu cầu trong cùng lời duyệt ("học và tối ưu giống Excel nhưng vẫn giữ tính đúng đắn, tốc độ"); chi tiết do người viết đề xuất. Chưa có code |
| Yêu cầu | Chủ dự án, 28/12/2026 |
| Sửa đổi | CR-042 §4 (ngày trong tên tệp), CR-044 §3 (gộp các ngày); CR-018 Q-4 / WF-172 (mã lặp chỉ báo cần kiểm tra); `spec.md` §5.2, §5.4, §5.11 (đề xuất ở §9) |
| Pháp lý / kế toán | Không đổi công thức. **Có chính sách khử trùng mới (§4)**: `business-rules.md` §8 yêu cầu chính sách này phải được duyệt. Chủ dự án duyệt cùng CR này, 28/12/2026. Kế toán chưa duyệt golden fixture |
| Người duyệt | Chủ dự án |
| Tiếp theo | CR-047 (`APPROVED` 28/12/2026): giao diện của các bước này. Q-47.1…5 đã đưa vào §3.1, §3.2, §3.4, §3.5, §4, §12 |

## 1. Yêu cầu của chủ dự án

1. Không đoán ngày từ tên tệp; dùng ngày giao dịch trong dữ liệu.
2. Áp dụng cho cả hai quy trình. Tệp từng ngày đã xuất cho quy trình 1 (HDCT ↔ BC) dùng lại được cho quy trình 2 (Trả hàng và mua lại).
3. Gộp tệp là một bước riêng, nhìn thấy được, theo kiểu "Combine & Transform Data" của Excel: tệp dư cột thì tạo thêm cột, rồi lọc ở bước sau.
4. Đơn trùng ở hai tệp chỉ giữ một, không cộng hai lần.
5. Đơn trùng mã nhưng khác nội dung: người dùng cấu hình dừng để chọn tệp, hoặc tách ra dữ liệu riêng để kiểm lại.
6. Ngày của báo cáo cuối ngày là ô "Ngày bán". Hai tệp lệch hoàn toàn thì app tự nhận ra.
7. Tên bước dễ hiểu với kế toán và người dùng Excel; mỗi bước có link tới trang hướng dẫn.
8. Học cách làm của Excel (Power Query, PivotTable) ở chỗ Excel hơn, giữ tính đúng đắn và tốc độ của app.

## 2. Hiện trạng (0.4.0)

- `source.folder` vừa chọn tệp theo ngày trong tên, vừa gộp. Tên không rõ ngày (`DanhSachChiTietHoaDon_KV24122026-…`) thì không được đọc.
- Chế độ gộp đọc mọi dòng của tệp, kể cả dòng ngoài khoảng ngày đã chọn. Mã có ở nhiều tệp chỉ bị cảnh báo, dòng vẫn vào bảng.
- Bước đọc báo cáo cuối ngày đã đọc "Ngày bán" và báo lỗi khi thiếu (`daily_summary::read_metadata`), nhưng không đưa ra thành cột.
- **Lọc bảng** chỉ lọc theo giá trị chọn sẵn ở một cột, chưa lọc được khoảng ngày.

## 3. Các bước mới

```text
Quy trình 1:  Lấy cả thư mục (HĐ) → Gộp các tệp → Gom → ┐
              Lấy cả thư mục (BC) → Gộp các tệp ─────── ┴→ Đối soát → Kiểm tra      (chạy từng ngày)
Quy trình 2:  Lấy cả thư mục (HĐ) → Gộp các tệp → Lọc khoảng ngày → Gom → Dò và ghép với trả hàng → Kiểm tra
```

### 3.1 Lấy cả thư mục (`source.files`, mới)

- Đọc mọi tệp Excel nằm ngay trong thư mục, theo một khai báo cột. Không đọc ngày từ tên. Còn ô "Chỉ tệp có tên chứa" và ô chọn từng tệp.
- Trước khi chạy, mỗi tệp hiện ngày đầu, ngày cuối và số dòng, lấy từ dữ liệu.
- Ra một danh sách tệp, chỉ nối được vào **Gộp các tệp**.
- Một tệp lỗi thì chưa chạy được và nêu tên tệp; bỏ chọn tệp đó thì chạy được.
- **Tệp không đọc** (hỏng, bỏ chọn, bị loại theo tên) luôn được nêu tên và lý do ở kết quả và Lịch sử (Q-47.4):
  - Ngày mà tệp đó có dòng là "Chưa đầy đủ". Tệp hỏng thì không biết có ngày nào, nên mọi ngày là "Chưa đầy đủ".
  - Ở các ngày đó, mã chỉ thấy ở một phía là chưa đủ dữ liệu, không ra "chỉ có ở một tệp" và không tính là chỗ cần kiểm tra.
  - Ngày mà tệp không chạm tới thì không bị ảnh hưởng. Lần chạy vì vậy phải lưu danh sách ngày của từng tệp không đọc.
  - Thư mục chứa hai loại tệp: tệp bị loại theo tên mà không khớp khai báo cột là tệp loại khác, chỉ nêu tên, không làm ngày nào "Chưa đầy đủ".
- **Đã làm cho bước Thư mục Excel hiện có, 28/12/2026.** Khai báo cột không nói cột ngày nào là ngày giao dịch, nên một dòng tính cho ngày ở mọi cột Ngày giờ của nó: có thể ghi thừa một ngày "Chưa đầy đủ", không bỏ sót ngày nào. Dòng không có ngày nào thì tệp tính cho mọi ngày. Chỉ mã vắng ở phía **có tệp chưa đọc** mới là chưa đủ dữ liệu; phía đã đọc đủ thì vẫn báo. Dò và ghép cũng vậy: không thấy dòng khớp thì ra "Không ghép được", không ra "Không tìm thấy". **Lưu** và **Chạy lại** dùng danh sách đã ghi, không mở lại tệp bỏ qua. Tệp mang tên ngày khác vẫn được mở để xem: chỉ nêu tên khi có dòng của ngày đang chạy mà không có ngày nào trùng ngày trong tên, hoặc khi không mở được.
- Hai tệp giống hệt nhau (cùng SHA-256) chỉ đọc một, có ghi lại; bước cũ dừng ở trường hợp này.
- Tối đa 1.000 tệp như hiện nay.

**Chủ dự án đổi, 29/12/2026:**

- App không tự đọc thư mục khi vừa chọn. Người dùng bấm **Kiểm tra tệp**. Với Lấy cả thư mục, bấm Chạy khi chưa kiểm tra thì app kiểm tra trước rồi chạy.
- Tên tệp sai không chặn chạy. Sau khi kiểm tra, tệp chỉ có dữ liệu của một ngày thì lấy ngày đó, kể cả khi tên ghi ngày khác; áp dụng cả cho bước Thư mục Excel (thay AC-11 ở điểm này). Tệp có nhiều ngày vẫn theo tên. Chưa kiểm tra thì vẫn theo tên như trước.
- Tệp không đọc được trong Lấy cả thư mục được tự bỏ chọn và nêu tên, không chặn nút Chạy (thay UX-04 ở điểm này). Lần chạy vẫn ghi "Chưa đầy đủ".

### 3.2 Gộp các tệp (`table.combine`, mới)

| Tham số | Nội dung |
|---|---|
| Cột ngày | Cột Ngày giờ dùng làm **Ngày giao dịch**; với báo cáo cuối ngày luôn là "Ngày bán" |
| Nhận ra đơn trùng theo | 1–3 cột. Hóa đơn, trả hàng: mã đơn. Báo cáo cuối ngày: mã **và** Ngày bán |
| Khi trùng mã nhưng khác nội dung | **Dừng để chọn tệp** (mặc định), hoặc **Tách ra bảng riêng** |

- Thêm hai cột: **Tên tệp**, **Ngày giao dịch** (ngày lịch, giờ Việt Nam).
- Cột chỉ có ở một số tệp: tạo thêm cột đó. Ô của tệp không có cột mang trạng thái riêng "tệp không có cột này", khác ô trống và khác 0. Lõi dùng ô không hợp lệ với mã `COLUMN_ABSENT`, nên lựa chọn "ô trống tính là 0" của Đối soát không áp dụng cho nó: Gom, Tính tổng, Đối soát, Kiểm tra đều ra chưa đủ dữ liệu, Xuất Excel ghi "tệp không có cột này".
- Cột ngoài khai báo được thêm với kiểu Chữ và được nêu tên. Các cột này chỉ ở trong bộ nhớ, không lưu vào lịch sử khi không bước nào dùng (AGENTS §6.3).
- Bước sau dùng một cột thêm thì app thêm cột đó vào khai báo cột, không bắt buộc, và nói rõ trước khi thêm (Q-47.2). Nhờ vậy kỳ sau tệp thiếu cột chỉ ra `COLUMN_ABSENT`, bước không lỗi. Khai báo cột dùng chung giữa các quy trình. Khai báo theo chữ cột (A, B, C) không có tên cột đáng tin: chỉ báo có cột ngoài khai báo.
- Gộp không bỏ dòng nào vì ngày. Dòng trống hoặc sai ngày vẫn ở trong bảng và được đếm; cách chạy xử lý chúng ở §3.4.
- Dòng trống ở cột nhận ra đơn trùng: không khử trùng được, vẫn ở trong bảng, được liệt kê, và lần chạy ghi là chưa đầy đủ.
- Mỗi dòng giữ tệp, sheet, số dòng gốc.

**Báo cáo cuối ngày:**

- Nhận ra trùng bằng cả mã và Ngày bán để an toàn: nếu một mã có mặt hợp lệ ở báo cáo của hai ngày, chỉ xét mã sẽ bỏ nhầm một ngày. Chưa có hai báo cáo thật của hai ngày để xác minh việc này có xảy ra không (Q-46.2).
- Báo cáo ra nhiều bảng (CR-038). Bảng Chứng từ xét theo đơn. Các bảng tổng không có mã nên xét theo cả báo cáo, nhận ra bằng Chi nhánh và Ngày bán: giống hệt thì giữ một. Khác nhau thì luôn dừng để chọn tệp, kể cả khi đang chọn Tách, vì không tách được một phần của số tổng.
- Mỗi tệp báo cáo chỉ gồm một ngày. "Ngày bán" là một khoảng ngày thì bước báo lỗi như hiện nay, không chia ra từng ngày.

**Đã làm (CMB-003), 28/12/2026,** chỉ với cách Dừng để chọn tệp và chạy cả kỳ:

- Khi còn đơn chưa chọn tệp, app chỉ chạy tới bước Gộp: không bước nào khác chạy, không lưu, không ghi tệp Excel. Nội dung khác nhau chỉ có trên màn hình. Lần chạy lưu lựa chọn theo SHA-256 của tệp; tệp đã đổi thì phải chọn lại.
- So nội dung bỏ qua cột "Dòng nhóm thanh toán (Excel)", vì đó là vị trí trong tệp. Cột ngày trong khóa so theo giá trị, không theo cách ghi.
- Cột ngoài khai báo thứ hai trùng tên thì ghi "… (2)". Dòng chỉ có dữ liệu ở cột ngoài khai báo được coi là dòng trống, như bước Lấy một tệp Excel.
- Số tổng của báo cáo không dùng tới không nằm ở Đơn trùng; tệp đã chọn được nêu ở kết quả.
- Còn lại: thêm cột ngoài khai báo vào mẫu cột khi bước sau dùng (Q-47.2, AC-22), giới hạn số dòng.

### 3.3 Lọc dòng, chọn cột (`table.filter`, mở rộng)

- Thêm điều kiện khoảng ngày trên một cột Ngày giờ, tính cả hai đầu. Từ ngày – Đến ngày chọn ở hộp chạy, không nằm trong quy trình. Mỗi bước Lọc có khoảng riêng (spec §5.11), để hóa đơn lùi về trước phiếu trả đủ hạn đổi trả.
- Số dòng ngoài khoảng được báo. Dòng trống hoặc sai ngày không vào khoảng nào, được liệt kê vị trí, và lần chạy ghi là chưa đầy đủ.

**Đã làm (phần đầu CMB-005), 28/12/2026:** khoảng ngày xét sau điều kiện giá trị của cùng bước, theo ngày lịch ghi trong tệp. Hai khoảng gọi tên theo nguồn của bước ("Lọc dòng · Hóa đơn"), vì bước không có tên riêng. Lần chạy ghi vào Đến ngày muộn nhất. Không có khoảng nào thì ngày của tệp lấy theo cột ngày của bước Gộp, không còn lấy ngày giao hàng. Dòng sai ngày bị bỏ khỏi bảng; mã của nó thành chưa đủ dữ liệu ở bước sau là phần của CMB-004.

### 3.4 Chạy từng ngày hay cả kỳ

- Lựa chọn này chuyển từ bước Thư mục sang bước **Bắt đầu**, vì mọi nguồn trong một lần chạy phải theo cùng một cách.
- **Từng ngày:** app gộp và xử lý trùng trên toàn bộ tệp trước, rồi chạy sơ đồ mỗi ngày một lần, mỗi lần chỉ gồm dòng có Ngày giao dịch là ngày đó. Kết quả và lịch sử vẫn theo từng ngày.
- **Cả kỳ:** chạy một lần, như quy trình 2. Lịch sử ghi vào ngày muộn nhất của các khoảng, như hiện nay.
- Đơn trống ngày, sai ngày, hoặc có dòng ở nhiều ngày: không thuộc ngày nào. **Mọi** lần chạy trong đợt đều liệt kê các đơn này và ghi là chưa đầy đủ, để số tiền không mất âm thầm. Chúng đi theo bảng như đơn đang tách (§4), nên Đối soát ra chưa đủ dữ liệu, không ra "chỉ có ở Báo cáo".
- Mỗi tệp chỉ đọc một lần cho cả đợt, không đọc lại cho từng ngày. Hiện mỗi ngày là một lần gọi riêng nên bộ chạy phải sửa.
- Lần chạy lưu cách chạy, các khoảng ngày, tệp đã đọc và lựa chọn khi trùng. **Lưu lần đối soát** và **Chạy lại** dùng đúng các giá trị đó.
- Ngày chỉ có ở một nguồn (có hóa đơn, không có báo cáo) mặc định không chạy và được nêu rõ, như CR-042 §4.
- App ghi "Không có giao dịch ngày …", không ghi "thiếu tệp": dữ liệu không cho biết shop nghỉ hay xuất thiếu.

### 3.5 Gom dòng (`table.group`, mở rộng), học từ PivotTable

| Thêm | Nghĩa với người dùng | Quy tắc |
|---|---|---|
| **Đếm số dòng** | Nhóm này có mấy dòng | Số dòng của bảng vào trong nhóm |
| **Nhỏ nhất**, **Lớn nhất** | Số bé nhất, lớn nhất; ngày sớm nhất, muộn nhất | Cột Tiền, Số lượng, Ngày giờ. Có ô trống hoặc không hợp lệ thì chưa đủ dữ liệu, như Cộng dồn |
| **Gom ngày theo** ngày hoặc tháng | 3/12 08:00 và 3/12 20:00 vào cùng một nhóm | Ngày lịch, giờ Việt Nam. Hiện app so nguyên chữ trong ô nên khác giờ là khác nhóm |
| **Tối đa 5 cột nhóm** | | Hiện là 3; 5 bằng số cặp khóa của Đối soát |
| **Tách thành cột** | Mỗi phương thức TM, CK, Ví thành một cột | Xem dưới |

**Tách thành cột:** người dùng chọn cột cần tách, khai 1–12 giá trị, chọn cột số và phép Cộng dồn hoặc Đếm.

- Tên cột ra cố định theo khai báo, nên bước sau nối được trước khi chạy. Không có giá trị nào nằm trong code.
- Giá trị ngoài khai báo vào cột **Ngoài danh sách** và được nêu tên. Không dùng tên "Khác" vì đó đã là một phương thức thanh toán (Q-47.3). Ô trống ở cột cần tách: nhóm đó chưa đủ dữ liệu.
- Nhóm không có dòng nào của một giá trị: ô trống, không phải 0 (AGENTS §4.9). Bước Đối soát có sẵn lựa chọn tính ô trống là 0.

Một cột được dùng cho nhiều phép; mỗi phép ra một cột riêng, tên dạng "Thành tiền (lớn nhất)".

**Giữ cách của app, không theo Excel:**

| Tình huống | Excel | App |
|---|---|---|
| Ô trống, số lưu dạng chữ khi cộng | Bỏ qua, vẫn ra tổng | Chưa đủ dữ liệu |
| Số của cả hóa đơn lặp trên mỗi dòng hàng | Cộng lặp | **Lấy 1 lần**, các dòng khác nhau thì báo |
| Tiền | Số thực | Số nguyên đồng |
| Nguồn của kết quả | Không có số dòng gốc | Giữ tệp, sheet, dòng |
| Bỏ dòng trùng (Remove Duplicates) | Bỏ từng dòng, không để lại dấu vết | Theo cả đơn, có cổng Đơn trùng |

**Không làm trong CR này:** trung bình và % (phải chốt cách làm tròn trước), tổng phụ, kéo thả kiểu Pivot. Không nhúng Power Query làm bước: ngôn ngữ M đọc được tệp và mạng tùy ý (trái ADR-011), làm mất dòng gốc và buộc máy phải có Excel. Bảng xuất phẳng kèm tệp mẫu Power Query để phân tích sau khi xuất là việc riêng, chưa có CR.

### 3.6 Tốc độ

- `group_table` sao chép cả bảng vào rồi bỏ ngay các dòng vừa chép. Đo 28/12/2026 (bản release, 200.000 dòng, 20 cột, dữ liệu giả): cả bước 1,8–2,2 giây, riêng phần sao chép khoảng 1,0 giây. Bỏ phần này, kết quả không đổi.
- **Lọc** cũng chép cả bảng trước khi bỏ dòng; chỉ chép dòng và cột được giữ.
- **Đã làm (CMB-009), 28/12/2026.** Gom còn chép cả bảng lần thứ hai ở bước chạy, và màn kết quả chép cả bảng để hiện 500 dòng; cả hai đã bỏ. Thời gian giữa của 5 lần, bản release, 200.000 dòng, 20 cột, dữ liệu giả; kết quả ra giống hệt trước khi sửa. Chưa tính phần chép thứ hai và màn kết quả, vì phép đo gọi thẳng hàm Gom, Lọc.

  | Bước | Trước | Sau |
  |---|---|---|
  | Gom, 100.000 nhóm | 3,8 giây | 0,9 giây |
  | Gom, 200 nhóm | 3,1 giây | 0,4 giây |
  | Lọc, giữ 1/10 dòng, 5 cột | 2,3–2,5 giây | 0,2 giây |

- **Đã làm (lát nền), 28/12/2026.** Lần chạy ở luồng nền, có kết nối CSDL riêng nên cửa sổ và lệnh khác không phải chờ; mỗi lúc chỉ một lần chạy. Bảng, bảng đối soát và bộ kết quả dùng chung giữa các bước, không chép qua từng đường nối. Đo bằng `perf_test`, bản release, 50.000 + 25.000 dòng, 3 cột, có lưu, dữ liệu giả; máy đang chạy việc khác nên thời gian dao động:

  | | Trước | Sau |
  |---|---|---|
  | Đỉnh bộ nhớ riêng | 1.019 MB | 691 MB |
  | Cả lần chạy | 6,8–8,2 giây | 5,5–6,1 giây |

- **Đã làm (CMB-002), 28/12/2026.** Chọn thư mục xong, app đọc ngay mọi tệp ở luồng nền, báo "Đang đọc 12/31 tệp…"; đóng hộp thì dừng. Mỗi tệp hiện ngày đầu, ngày cuối, số dòng, lấy từ dữ liệu. Tệp đã đọc được giữ theo SHA-256 của tệp và của khai báo cột tới khi đóng hộp, tối đa 1 triệu ô (khoảng 300 MB); phần vượt quá thì lần chạy đọc lại. Đo bằng `read_31_files_time`, bản release, dữ liệu giả, 20 cột:

  | 31 tệp | Đọc trước khi chạy | Lấy lại khi chạy | Đỉnh bộ nhớ riêng |
  |---|---|---|---|
  | 1.500 dòng, 195 KB mỗi tệp | 2,5 giây | 0,01 giây | 320 MB |
  | 6.000 dòng, 783 KB mỗi tệp | 7,4 giây | 5,2 giây (giữ được 8 tệp) | 408 MB |

  Bước Thư mục Excel hiện có vẫn chọn tệp theo ngày trong tên (AC-11); bảng này chỉ cho người dùng thấy trước. **Lưu lần đối soát** và **Chạy lại** vẫn đọc lại tệp.
- Gộp nối dòng bằng cách chuyển, không chép; so trùng bằng một lượt đi qua dữ liệu, chỉ so từng ô ở mã có trong hai tệp trở lên.
- Đọc nhiều tệp song song chỉ làm khi số đo cho thấy cần, có giới hạn số luồng, và thứ tự kết quả không phụ thuộc luồng nào xong trước.
- Số đo cũ ngày 09/12: khoảng nửa thời gian của lần chạy 200.000 + 100.000 dòng là lưu SQLite. Đổi cách lưu ảnh hưởng truy vết (ADR-012), không làm ở đây.

## 4. Đơn trùng

- **Xét theo cả đơn, không theo từng dòng.** Hai dòng hàng giống hệt nhau trong cùng một tệp là hợp lệ và được giữ.
- **Giống hệt:** cùng tập dòng, cùng số lần mỗi dòng, cùng giá trị ở mọi cột cả hai tệp đều có; không tính thứ tự dòng. App giữ trọn đơn từ một tệp: tệp có nhiều cột hơn, bằng nhau thì tệp đứng trước theo tên.
- **Khác nội dung:** theo lựa chọn ở §3.2.
  - *Dừng để chọn tệp:* bước báo lỗi, nêu mã, cột khác nhau và tên các tệp; người dùng chọn rồi chạy lại. Lựa chọn của người dùng chỉ dùng cho lần chạy đó và được ghi vào lần chạy.
  - Khi dừng, mỗi đơn có thêm lựa chọn **"Chưa biết, tách đơn này ra kiểm tra sau"** (Q-47.1): riêng đơn đó được xử lý như cách Tách dưới đây.
  - *Tách ra bảng riêng:* không bản nào vào bảng chính. Các đơn khác vẫn chạy.
  - Đơn đang tách làm "Chưa đầy đủ" mọi ngày có trong các bản của nó; có bản trống ngày thì mọi ngày.
- Không tự chọn "tệp xuất sau": tên và giờ của tệp có thể đã bị đổi.

| Cổng ra | Nội dung |
|---|---|
| **Bảng đã gộp** | Mỗi đơn lấy từ đúng một tệp |
| **Đơn trùng** | Bản bị bỏ, và mọi bản của đơn khác nội dung; có Tên tệp, dòng gốc, cột **Lý do** ("Giống hệt, đã bỏ" / "Khác nội dung"). Nối được vào Lọc, Kiểm tra |

**Các bước sau phải biết đơn đang bị tách.** Bảng mang theo nguyên các dòng bị tách, không chỉ mã, vì gom hoặc ghép theo cột khác (nhân viên, khách) cũng bị ảnh hưởng. Chỗ nào bị chạm thì ra chưa đủ dữ liệu, mã `DUPLICATE_HELD`, câu "Có đơn đang tách riêng để kiểm tra":

| Bước | Khi có đơn đang tách |
|---|---|
| Gom dòng | Nhóm mà dòng bị tách thuộc về |
| Tính tổng | Mọi tổng của bảng đó |
| Đối soát | Mã của đơn; không ra "chỉ có ở một tệp" |
| Dò và ghép | Dòng trái có thể khớp với đơn bị tách; không ra "không tìm thấy", nên không bị hiểu là "không mua mới" |
| Kiểm tra điều kiện | Mỗi đơn một dòng chưa đủ dữ liệu; kiểm theo nhóm thì nhóm bị chạm chưa đủ dữ liệu (Q-47.5) |
| Xuất Excel | Ghi số đơn đang tách và "Chưa đầy đủ" (Q-47.5) |
| Lọc, Phân loại | Dòng bị tách đi tiếp theo cùng điều kiện; điều kiện khác nhau giữa các bản thì đi theo mọi nhánh |

Lần chạy nêu "Còn N đơn trùng chưa xử lý" và không hiện là sạch.

AGENTS §4.12 cấm bỏ âm thầm dòng giống trùng. Cách trên phát hiện, phân loại và giữ bằng chứng: số đơn, mã, tệp giữ và tệp bỏ đều lưu cùng lần chạy.

## 5. Hai tệp lệch hoàn toàn

- Đối soát có dòng ở cả hai bên mà không mã nào khớp: ra **một** phát hiện "Hai bảng không khớp mã nào, có thể khác ngày hoặc khác cửa hàng" (`NO_COMMON_KEYS`), thay cho một phát hiện mỗi mã. Mức Cảnh báo, trạng thái chưa đủ dữ liệu, nguồn là hai tệp. Có cả khi tắt tự báo mã chỉ có ở một tệp. Bảng đối soát vẫn đủ mọi dòng, và bước Kiểm tra phía sau vẫn chạy.
- Đây là lớp kiểm tra, không dùng để suy ra ngày.

## 6. Tên bước

Chỉ đổi chữ hiển thị; mã bước và quy trình đã lưu không đổi. Tên người dùng tự đặt cho bước giữ nguyên.

| Mã | Tên cũ | Tên đề xuất | Người dùng Excel hiểu là |
|---|---|---|---|
| `trigger.manual` | Bấm chạy | **Bắt đầu** | — |
| `source.excel` | Tệp Excel | **Lấy một tệp Excel** | Get Data, From Workbook |
| `source.files` | (mới) | **Lấy cả thư mục** | Get Data, From Folder |
| `table.combine` | (mới) | **Gộp các tệp** | Combine Files |
| `table.filter` | Lọc bảng | **Lọc dòng, chọn cột** | Filter, ẩn cột |
| `table.group` | Gom nhóm | **Gom dòng** | Group By, PivotTable |
| `table.totals` | Tính tổng | **Tính tổng** | SUM |
| `table.link` | Ghép bảng | **Dò và ghép bảng** | VLOOKUP, nhưng lấy mọi dòng khớp |
| `table.classify` | Phân loại | **Phân loại** | IF nhiều nhánh |
| `reconcile.tables` | Đối soát | **Đối soát hai bảng** | So hai sheet theo mã |
| `check.criteria` | Kiểm tra | **Kiểm tra điều kiện** | IF, tô màu có điều kiện |
| `output.excel` | Xuất Excel | **Xuất Excel** | Save As |

- `source.folder` thành bước cũ "Thư mục Excel (bản cũ)": mở và chạy như trước, không thêm mới được.
- Mỗi bước có một câu mô tả "dùng khi nào" và dòng "Giống trong Excel: …". Chủ dự án, 28/12/2026: không ghi thẳng trong danh mục hay hộp cấu hình; nằm trong popover của dấu **?**, rê vào thì hiện, rê ra thì tắt, bấm thì giữ tới khi bấm chỗ khác.

## 7. Link hướng dẫn

- Mỗi bước có nút **Hướng dẫn** ở danh mục và hộp cấu hình, mở trình duyệt mặc định tới `https://glannt-docs.tongnguyenthanhdo.workers.dev/acc-soft/huong-dan/thanh-phan/loai-buoc/#<bước>`. Đây là địa chỉ đang chạy (kiểm 28/12/2026); `glannt-docs.pages.dev` ghi trong repo docs không truy cập được. Đổi sang tên miền riêng sau khi phát hành thì địa chỉ cũ phải chuyển hướng.
- Địa chỉ nằm cố định trong lõi, đi theo mã bước. Giao diện chỉ gửi mã bước, không gửi địa chỉ; mã lạ thì từ chối. Địa chỉ không mang dữ liệu người dùng.
- Mở bằng `tauri-plugin-opener` gọi từ Rust (plugin chính thức của Tauri, MIT hoặc Apache-2.0), không cấp quyền mở địa chỉ cho webview. Kiểm lại giấy phép và phiên bản khi thêm.
- Không mở được trình duyệt: hiện địa chỉ để sao chép. App vẫn chạy khi không có mạng.
- Trang "Các loại bước" ở `glannt-docs` hiện là một bảng, chưa có mục cho từng bước nên chưa có `#<bước>` để trỏ tới, và chưa có Thư mục, Ghép bảng, Phân loại, Xuất Excel. Phải viết lại trang, mỗi bước một mục: dùng khi nào, giống gì trong Excel, ví dụ, lỗi thường gặp. Việc này ở repo khác, phải lên trước khi phát hành app.
- **Đã làm phần app (CMB-006), 28/12/2026.** Mỗi mục trên trang phải có đúng `id` sau: `bat-dau`, `lay-mot-tep-excel`, `thu-muc-excel`, `loc-dong-chon-cot`, `gom-dong`, `tinh-tong`, `do-va-ghep-bang`, `lay-ca-thu-muc`, `gop-cac-tep`, `phan-loai`, `doi-soat-hai-bang`, `kiem-tra-dieu-kien`, `xuat-excel`, `buoc-cu`. Chưa có mục thì trình duyệt mở đầu trang. `source.folder` còn tên "Thư mục Excel" tới khi bước thay thế có mặt.

## 8. Ảnh hưởng

- **Tương thích:** quy trình cũ chạy không đổi, không tự chuyển. App cũ không mở được quy trình có bước mới; nhận qua chia sẻ báo "Cần cập nhật Sổ Cái".
- **Kiến trúc:** thêm một kiểu dữ liệu cho danh sách tệp đã đọc vào danh mục đóng (kiểu `SourceFile` có sẵn là một tệp, không dùng lại được), cần ghi chú sửa đổi ADR-011. Trùng và gộp nằm ở `audit-core`; đọc tệp vẫn ở `import-engine`.
- **Lưu trữ:** lần chạy lưu thêm danh sách đơn trùng và lựa chọn của người dùng. Có cần migration hay không, chốt ở CMB-001.
- **Hiệu năng:** phải mở mọi tệp trước khi chạy. Đo với 31 tệp ngày và tệp lớn nhất đang có (1,1 MB) rồi mới đặt giới hạn số dòng; vượt giới hạn thì báo lỗi, không cắt bớt.
- **Riêng tư:** mã đơn được lưu; giá trị ô khác nhau chỉ hiện trên màn hình, không ghi vào log.

## 9. Sửa `spec.md`, `business-rules.md` (đã sửa 28/12/2026)

- §5.2: thêm hai bước mới, đổi tên bước theo §6.
- §5.4: Lọc theo khoảng ngày.
- §5.5: phát hiện `NO_COMMON_KEYS`.
- §5.11: bỏ câu nhận ngày trong tên tệp và câu tên tệp chỉ để chọn tệp; giữ câu mỗi mục tệp một khoảng riêng. Câu "Một mã xuất hiện ở hai tệp: báo cần kiểm tra, không gộp, không bỏ" thay bằng §4.
- `business-rules.md` §8: ghi chính sách khử trùng ở §4, ngày duyệt và người duyệt.

## 10. Câu hỏi

| ID | Câu hỏi | Đề xuất tạm |
|---|---|---|
| Q-46.1 | Tên bước ở §6 đã ổn chưa? | Đã duyệt cùng CR; CR-047 thử lại với vai người dùng, đổi tên thì hỏi lại |
| Q-46.2 | Một chứng từ có thể có trong báo cáo cuối ngày của hai ngày không? | Chưa biết; cần hai báo cáo thật của hai ngày. Trong lúc đó xét theo mã **và** Ngày bán, là cách không bỏ nhầm |
| Q-46.3 | Duyệt chính sách khử trùng ở §4? | **Đã duyệt**, chủ dự án, 28/12/2026 |

## 11. Công việc

| ID | Việc | Phụ thuộc |
|---|---|---|
| CMB-001 | Duyệt CR, sửa spec, business-rules, ghi chú ADR-011 (xong 28/12/2026); còn: chốt cách lưu đơn trùng | — |
| CMB-009 | Bỏ sao chép thừa ở Gom dòng và Lọc; đo trước và sau. Làm trước, tách riêng được | CR-045 đã commit |
| CMB-002 | "Ngày bán" thành cột; đọc thư mục không theo tên; đo hiệu năng | CMB-001, CR-045 đã commit |
| CMB-003 | Gộp các tệp: thêm cột, đơn trùng, hai cổng ra | CMB-002 |
| CMB-004 | Mã bị tách đi theo bảng; Đối soát, Dò và ghép nhận biết; `NO_COMMON_KEYS` | CMB-003 |
| CMB-005 | Lọc khoảng ngày; chạy từng ngày hoặc cả kỳ theo dữ liệu | CMB-003 |
| CMB-006 | Tên bước, mô tả, nút Hướng dẫn | CMB-001 |
| CMB-007 | Viết lại trang "Các loại bước" ở `glannt-docs` | Q-46.1 |
| CMB-008 | Giao diện các bước mới | CR-047 duyệt |
| CMB-010 | Gom dòng: Đếm, Nhỏ nhất, Lớn nhất, gom theo ngày hoặc tháng, 5 cột nhóm | CMB-009 |
| CMB-011 | Gom dòng: Tách thành cột | CMB-010 |

## 12. Tiêu chí nghiệm thu

| Mã | Tiêu chí |
|---|---|
| AC-1 | Đổi tên tệp tùy ý không làm đổi phát hiện, số dòng hay ngày |
| AC-2 | Hóa đơn, trả hàng: tệp từng ngày và một tệp nhiều ngày cho cùng phát hiện, ở cả hai quy trình. Báo cáo luôn là tệp từng ngày |
| AC-3 | Thư mục có `3/12` và `1–6/12`: tổng tiền bằng khi chỉ có `1–6/12`; đơn bị bỏ được liệt kê đủ |
| AC-4 | Đơn có hai dòng hàng giống hệt trong một tệp: giữ cả hai |
| AC-5 | Đơn khác nội dung: chế độ Dừng không ra kết quả cho tới khi chọn tệp; chế độ Tách không đưa bản nào vào bảng chính |
| AC-6 | Đơn đang tách không bao giờ bị báo "chỉ có ở một tệp" hay "không tìm thấy"; lần chạy không hiện là sạch |
| AC-7 | Cùng mã ở báo cáo của hai Ngày bán khác nhau: giữ cả hai |
| AC-8 | Số dòng đọc được từ các tệp (sau bộ lọc dòng của khai báo, không tính tệp giống hệt bị bỏ) = số dòng bảng đã gộp + số dòng ở Đơn trùng |
| AC-9 | Ô "tệp không có cột này" không thành trống hay 0 ở bước sau |
| AC-10 | Giao dịch lúc 23:59 và 00:00 vào đúng ngày, theo giờ Việt Nam |
| AC-11 | Quy trình cũ dùng `source.folder` cho kết quả không đổi |
| AC-12 | Đơn trống ngày hoặc trống mã: mọi lần chạy đều nêu ra và không lần nào hiện là đầy đủ |
| AC-13 | Có đơn đang tách: tổng, nhóm và phép ghép bị chạm ra chưa đủ dữ liệu, không ra một con số thiếu |
| AC-14 | Chạy từng ngày cho 31 ngày: mỗi tệp chỉ được đọc một lần |
| AC-15 | Mỗi bước mở đúng mục hướng dẫn; mã bước lạ bị từ chối |
| AC-16 | Bỏ sao chép thừa: kết quả Gom và Lọc giống hệt trước; Gom 200.000 dòng, 20 cột nhanh hơn ít nhất 40% trên cùng máy |
| AC-17 | Nhỏ nhất, Lớn nhất, Đếm đúng với ô trống, ô sai kiểu, số âm; có ô trống thì không ra số |
| AC-18 | Gom theo ngày: 00:00 và 23:59 cùng ngày vào một nhóm; ngày cuối tháng không lẫn sang tháng sau |
| AC-19 | Tách thành cột: tổng các cột, kể cả Ngoài danh sách, bằng Cộng dồn của nhóm; giá trị lạ được nêu tên |
| AC-20 | Tệp hỏng hoặc bỏ chọn: tên tệp có ở kết quả và Lịch sử; ngày bị ảnh hưởng không hiện là sạch; mã một phía của ngày đó là chưa đủ dữ liệu; ngày khác không đổi |
| AC-21 | Dừng, chọn "Chưa biết" cho một đơn: kết quả giống hệt khi đơn đó được tách, các đơn khác theo tệp đã chọn |
| AC-22 | Cột thêm đã dùng ở bước sau: kỳ sau không tệp nào có cột đó thì quy trình vẫn chạy, chỗ dùng cột ra chưa đủ dữ liệu |

Chưa có golden fixture được kế toán duyệt cho phần đơn trùng; theo AGENTS §9.3 chưa được tuyên bố sẵn sàng production.
