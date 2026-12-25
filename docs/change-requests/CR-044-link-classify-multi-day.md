# CR-044 — Nhiều ngày trong một lần chạy, Ghép bảng, Phân loại có nhánh ra (trả hàng và mua lại)

| Thuộc tính | Giá trị |
|---|---|
| Trạng thái | `APPROVED` — chủ dự án duyệt 24/12/2026. Q-44.5, 44.6 theo đề xuất tạm; Q-44.8, 44.10 còn chờ hình và tệp mẫu. Chưa có code |
| Yêu cầu | Chủ dự án, 24/12/2026 |
| Liên quan | CR-042 §4 (Thư mục Excel), CR-027 (Gom nhóm), CR-033 (thư viện tiêu chí), CR-037 (đối soát theo dòng), CR-018 Q-4 (mã lặp hai ngày) |
| Quy tắc nghiệp vụ | TC07, BR-DEC-009, đều chưa được kế toán duyệt. App chỉ thêm bước chung; quy tắc trả hàng là cấu hình của người dùng (AGENTS §5.1) |
| Người duyệt | Chủ dự án. Kế toán duyệt nếu muốn đưa thành quy tắc có sẵn |

## 1. Yêu cầu của chủ dự án

1. Khách mua một hóa đơn, trả một phần hoặc trả hết vào cùng ngày hoặc ngày sau, trong hạn đổi trả.
   - **Trả rồi mua đơn mới:** đơn mới phải có phần thanh toán bằng phương thức đã hoàn, bằng số tiền hoàn. Ví dụ trả 700.000 tiền mặt, mua 1.000.000 thì 700.000 là tiền mặt, phần còn lại tùy khách.
   - **Chỉ trả, không mua:** đơn gốc cùng ngày thì phương thức hoàn phải trùng đơn gốc; khác ngày thì không cần.
2. Phân loại đơn trước, đối soát sau: đơn giữ hàng, đơn trả hàng… Dấu hiệu thường nằm ở **Ghi chú**.
3. Người dùng tự đặt tên loại và điều kiện. Không có loại, quy tắc hay tên cột trả hàng nào nằm trong code.
4. Không tự chọn "đơn gần giờ nhất". Người dùng chọn từ ngày, đến ngày và độ lệch phút.
5. Xem một đơn trả phải thấy: hàng đã trả, số lượng, tiền hoàn, phương thức, hóa đơn liên kết và sản phẩm trong hóa đơn đó.
6. Nạp nhiều ngày vào một lần chạy: một tệp tổng hợp có khoảng ngày trong tên, hoặc một thư mục nhiều tệp.
7. Mỗi loại có một nhánh ra riêng.
8. Cấu hình trực quan, không dồn vào bảng.

## 2. Hiện trạng

- `source.folder` chạy mỗi ngày một lần riêng. Tên tệp là khoảng ngày (`1-5.12.2026`) bị coi là không rõ (`folder_scan.rs`, `has_range`).
- `UserTable` có đúng một `FileRef`, và `TableRecord.row` không cho biết dòng thuộc tệp nào.
- Cổng ra của mỗi bước cố định trong danh mục (`NodeSpec.outputs: &'static`); bộ chạy bỏ mọi cổng không khai báo.
- Đối soát ghép theo khóa và so số; không giữ các cột khác, không có điều kiện lệch giờ.
- Lọc bảng chỉ giữ dòng có giá trị bằng đúng giá trị đã nhập.
- Bộ tiêu chí tạo phát hiện, không thêm cột cho bước sau.

### Dữ liệu mẫu ngày 3/12/2026

- Hai tệp hóa đơn chi tiết và trả hàng đều có Mã khách hàng, Thời gian, Tiền mặt, Thẻ, Ví, Chuyển khoản và từng sản phẩm.
- Cột "Mã trả hàng" của hóa đơn có ở 4/301 hóa đơn, đều là hóa đơn **gốc**. Đơn mua mới không có liên kết nào tới đơn trả.
- 10/301 hóa đơn không có mã khách.
- 8 phiếu: 4 `TH…` có hoàn tiền; 4 `CHHD…` (chuyển hoàn) có số đã trả khách bằng 0.
- Một đơn mua mới được tạo **trước** phiếu trả 23 giây, nên độ lệch phải tính hai chiều.
- Không có ghi chú nào nói giữ hàng hoặc không gọi được khách.

## 3. Nhiều ngày trong một lần chạy

- **Một tệp tổng hợp**: bước Tệp Excel đọc như hiện nay, không giới hạn ngày.
- **Thư mục**: `source.folder` thêm tham số **Cách chạy**:
  - *Mỗi ngày một lần chạy*: như CR-042, là mặc định; quy trình cũ không đổi.
  - *Gộp các ngày*: nối các tệp trong khoảng đã chọn thành một bảng, chạy một lần.
- Hộp chạy có **Từ ngày – Đến ngày**. Mỗi mục tệp có khoảng riêng, vì hóa đơn thường phải lùi về trước hơn phiếu trả cho đủ hạn đổi trả.
- Tên có khoảng ngày được đọc: `1-5.12.26`, `1.12-5.12.26`, `1.12.26-5.12.26`; dấu nối `-`, `–`, `~`, `đến`, `tới`. Ngày đầu sau ngày cuối hoặc ngày không có thật là không rõ, không đoán. `KV06122026` vẫn không phải ngày.
- Tên tệp chỉ dùng để chọn tệp. Ngày của một đơn luôn lấy từ cột **Thời gian** trong tệp, theo giờ Việt Nam.
- Danh sách tệp sẽ đọc hiện trước khi chạy. Ngày thiếu tệp và hai tệp có khoảng ngày chồng nhau được nêu rõ.
- Các tệp gộp dùng chung một khai báo cột. Một tệp lỗi thì bước báo Lỗi và nêu tên tệp, không âm thầm bỏ tệp đó.
- Cùng mã đơn ở hai tệp: không gộp, không bỏ, báo "Cần kiểm tra" (theo đề xuất CR-018 Q-4, WF-172).
- Mỗi dòng giữ tệp nguồn, sheet và số dòng. Lần chạy lưu SHA-256 của từng tệp.

**Đã làm (LNK-003):**

- Tham số `mode`: `each_day` (mặc định) hoặc `merged`; `code_column` là **Cột mã đơn** do người dùng chọn, bắt buộc khi gộp. Mã có ở nhiều tệp ra một kết quả mức Cảnh báo cho mỗi mã, liệt kê từng tệp và dòng. Bước có thêm cổng **Kết quả** để nối vào Xuất Excel; không nối thì kết quả vẫn hiện và vẫn được lưu.
- Hai tệp giống hệt nhau (cùng SHA-256): bước dừng, nêu tên hai tệp.
- Bước dừng vì một tệp thì không ghi tệp nào vào lần chạy, nên chạy lại không thể đọc thiếu ngày.
- Tệp chỉ có một phần nằm trong khoảng vẫn được đọc đủ mọi dòng và được nêu rõ. Muốn bỏ dòng ngoài khoảng thì lọc theo cột Thời gian ở bước sau.
- Thư mục chứa lẫn hai loại tệp: dùng ô **Chỉ tệp có tên chứa**, hoặc bỏ chọn từng tệp.
- Lần chạy nhiều ngày được ghi vào **Đến ngày** muộn nhất, vì Lịch sử chỉ giữ một ngày cho mỗi lần chạy.

## 4. Bước "Ghép bảng" (`table.link`)

Nối mỗi dòng bảng trái với **mọi** dòng bảng phải thỏa điều kiện. Bước không kết luận đúng sai.

| Tham số | Nội dung |
|---|---|
| Khóa | 1–5 cặp cột phải bằng nhau |
| Điều kiện thêm | Cột trái so với cột phải: bằng, khác, lớn hơn, nhỏ hơn |
| Lệch giờ | Hai cột Ngày giờ, tối đa N phút về trước và M phút về sau; để trống là không giới hạn |
| Cột lấy ra | Cột của hai bảng, đặt tên lại được |

- Ra một dòng cho mỗi cặp. Dòng trái không khớp vẫn được giữ, ô bên phải trống.
- Thêm cột **Số dòng khớp** (của dòng trái) và **Số lần dùng** (của dòng phải), để tiêu chí sau báo được trường hợp nhiều đơn phù hợp hoặc một đơn bị dùng hai lần.
- Ô khóa trống hoặc không hợp lệ: không ghép, có lý do riêng (`LINK_KEY_MISSING`), khác với "không tìm thấy".
- Muốn cộng nhiều đơn mua của một phiếu trả: nối tiếp bước Gom nhóm có sẵn.
- Bảng vào phải đúng cấp: tệp chi tiết lặp số tiền của đơn trên từng dòng hàng, nên phải Gom nhóm theo mã đơn trước. Nếu không, tiền bị nhân lên.
- Có giới hạn số dòng ra; vượt thì bước báo lỗi, không cắt bớt.

**Đã làm (LNK-006):** bước Ghép bảng và Thẻ đơn dùng được từ hộp sửa đến kết quả chạy.

- Thêm cột **Kết quả ghép** với ba giá trị: "Có khớp", "Không tìm thấy", "Không ghép được". "Không ghép được" là khóa trống hoặc không hợp lệ, hoặc không có dòng khớp nào nhưng có ô cần so bị trống nên chưa kết luận được (cách hiểu tạm, chờ chủ dự án xác nhận).
- Khi có dòng chưa xét được vì ô trống, **Số dòng khớp** và **Số lần dùng** là "chưa biết", không phải một con số thiếu.
- Dòng bảng phải có khóa trống hoặc không hợp lệ không ghép tới được và được liệt kê ở bảng đã ghép; dòng trái tương ứng vẫn là "Không tìm thấy".
- **Số lần dùng** đếm dòng của bảng trái. Bảng trái đã qua một bước ghép trước thì dòng lặp lại cũng được đếm.
- Giới hạn: 50.000 dòng ra, 1.000.000 cặp phải xét.
- Xem trước đọc tệp mẫu của mọi bước Tệp Excel phía trước. Các bước sau Ghép bảng không xem trước được trên tệp mẫu; dùng "Chạy thử".
- Thẻ đơn đọc lại đúng các dòng từ tệp đã chạy. Tệp đã đổi thì từ chối. Thẻ có trong hộp kết quả vừa chạy, chưa có trong lần chạy đã lưu. Bố cục tạm: các đơn xếp hai cột (Q-44.8 chưa trả lời). Cột ẩn / hiện nhớ trên máy theo khai báo cột.
- AC-9 đạt trên app thật với tệp 3/12: cả bốn phiếu ra đúng đơn đã dò.

## 5. Bước "Phân loại" (`table.classify`)

- Người dùng đặt **tên cột kết quả** và danh sách loại có thứ tự. Mỗi loại gồm tên và điều kiện nối bằng VÀ / HOẶC, dùng lại phép so và thư viện tiêu chí hiện có, trên mọi cột của bảng vào.
- Dòng nhận loại đầu tiên khớp. Không khớp loại nào thì vào **Chưa phân loại**. Điều kiện thiếu dữ liệu thì vào **Chưa đủ dữ liệu**, không rơi xuống loại sau.
- Thêm phép so **cùng ngày / khác ngày** giữa hai cột Ngày giờ.
- Nên dùng nhiều bước nối tiếp, mỗi bước một câu hỏi (tình trạng, đơn gốc, mua mới, phương thức). 2 + 2 + 2 + 2 = 8 loại cho ra 16 tổ hợp mà không phải khai từng tổ hợp.

### 5.1 Nhánh ra

- Mỗi loại một cổng ra, cộng **Chưa phân loại**, **Chưa đủ dữ liệu** và **Tất cả** (mọi dòng, có cột loại).
- Cổng mang mã ổn định, không mang tên: đổi tên hoặc thứ tự loại không làm đứt dây. Xóa loại đang có dây thì hỏi trước và nêu bước bị ảnh hưởng.
- Nhánh không có dòng nào vẫn chạy với bảng rỗng, không bị coi là bỏ qua hay lỗi.
- Tối đa 12 loại mỗi bước.
- Bộ chạy: cổng ra tính từ tham số của bước (`outputs_of(node)`), dùng chung cho kiểm tra sơ đồ, chạy và giao diện. Các bước khác giữ cổng cố định.

**Đã làm (LNK-004):** cổng của loại là `class:<mã>`, tính từ tham số `classes` bằng một hàm dùng chung cho kiểm tra, chạy và sơ đồ (ADR-011, phần sửa đổi). Dây của loại đã xóa thành lỗi của đường nối, không tự chuyển sang loại khác. Bước `table.classify` đã có trong danh mục nhưng ở trạng thái chưa dùng được: danh sách bước ghi “chưa dùng được”, không thêm và không chạy được. **Để LNK-005:** hộp sửa danh sách loại, câu hỏi khi xóa loại đang có dây (AC-7), và chia dòng khi chạy.

**Đã làm (LNK-005):** bước Phân loại dùng được từ hộp sửa đến kết quả chạy.

- Điều kiện của các loại lưu thành cấu hình loại `CLASSIFICATION` (migration 0021); tên loại và tên cột kết quả nằm trong tham số của bước. Mỗi lần lưu có thay đổi tạo một bản mới, nên sửa ở quy trình này không làm dừng quy trình khác. Mã và thứ tự loại của bước phải khớp với cấu hình, nếu không bước dừng với `CLASSES_CHANGED`.
- Mỗi nhánh mang các cột của bảng vào cộng cột kết quả. Số dòng từng nhánh hiện trong kết quả chạy và trong lần chạy đã lưu; có dòng “Chưa đủ dữ liệu” thì kết quả không ghi là không phát hiện sai sót.
- Mặc định, ô trống ở cột của điều kiện đưa dòng vào “Chưa đủ dữ liệu” (ví dụ đơn không có ghi chú). Người dùng đổi được ở từng tiêu chí.
- Xem trước chỉ đọc tệp mẫu, nên không xem trước được khi bảng vào đã qua một bước Phân loại; dùng “Chạy thử”.
- **Để LNK-008:** phép so cùng ngày / khác ngày. **Chưa làm, chưa giao việc nào:** công tắc bỏ qua dấu cho từ khóa (Q-44.5, tạm theo đề xuất); hiện có dấu và không dấu là khác nhau.

### 5.2 Kiểm tra theo nhóm dòng

Bước Kiểm tra thêm lựa chọn: cột nhóm, và nhóm đạt khi **mọi dòng đạt** hoặc **ít nhất một dòng đạt**. Mặc định như hiện nay, từng dòng. Cần cho Q-44.2; không gắn với trả hàng.

Tiêu chí hiện cho tối đa 3 số hạng mỗi vế, trong khi tổng bốn phương thức cần 4. Dùng cột tổng có sẵn trong tệp (Cần trả khách, Khách đã trả), hoặc nâng giới hạn ở LNK-008.

**Đã làm (LNK-008):** bước Kiểm tra xét được theo nhóm dòng; có phép so cùng ngày / khác ngày.

- Tham số của bước: cột nhóm và cách đạt (`group_column`, `group_pass` = `all` hoặc `any`). Không có thì chạy từng dòng như trước.
- "Mọi dòng đạt": có dòng không đạt thì nhóm không đạt; không có mà còn dòng chưa đủ dữ liệu thì cả nhóm chưa đủ dữ liệu. "Ít nhất một dòng đạt": có một dòng đạt là nhóm đạt; không có mà còn dòng chưa đủ dữ liệu thì cả nhóm chưa đủ dữ liệu.
- Mỗi nhóm không đạt là một phát hiện, kèm mọi dòng đã xét và kết quả từng dòng; mức độ lấy theo quy tắc nặng nhất. Nhóm chưa đủ dữ liệu không tạo phát hiện, trừ khi bộ tiêu chí tự đặt mức cho trường hợp này; lần chạy vẫn ghi số nhóm đó và không báo là sạch.
- **Khác với kiểm từng dòng:** khi xét theo nhóm, dòng không xác định được không làm dừng lần chạy. Spec §5.6 ghi "cả lần chạy dừng", §5.14 ghi "cả nhóm là chưa đủ dữ liệu". Đang làm theo §5.14 cho kiểm theo nhóm và giữ §5.6 cho kiểm từng dòng, chờ chủ dự án xác nhận.
- Dòng không có quy tắc nào áp dụng thì tính là đạt. Với "ít nhất một dòng đạt", một dòng như vậy làm cả nhóm đạt dù dòng khác không đạt; cách hiểu này chờ chủ dự án xác nhận. Dòng để trống cột nhóm được gom riêng, ra "Chưa đủ dữ liệu".
- Chỉ dùng cho bộ "Nếu – thì" trên một bảng; không dùng cho bảng đối soát và Tính tổng. Lõi chạy được cả bộ "Theo luật" cũ, nhưng giao diện chỉ mở bộ cũ để xem.
- Xuất Excel chỉ tô những dòng không đạt của nhóm; danh sách kết quả vẫn nêu mọi dòng của nhóm. Còn dòng hoặc nhóm chưa đủ dữ liệu (kể cả ở bước Phân loại) thì tệp xuất ghi "Chưa đầy đủ".
- **Cùng ngày / khác ngày** so ngày lịch của hai cột Ngày giờ, dùng ở Kiểm tra và Phân loại. Ô trống hoặc không đọc được ra "không xác định", không ra "khác ngày" (AC-10).
- Giới hạn 3 số hạng mỗi vế giữ nguyên; dùng cột tổng có sẵn trong tệp.
- Xem trước trong hộp Bộ tiêu chí vẫn theo từng dòng và dừng khi có dòng chưa đủ dữ liệu.

## 6. Giao diện

- **Ghép bảng:** cấu hình viết thành câu có ô chọn. Có tệp mẫu thì xem trước từng dòng trái cùng các dòng khớp và lý do dòng khác bị loại.
- **Thẻ đơn:** mã, giờ, sản phẩm, số lượng, tiền, phương thức; cạnh đó là hóa đơn gốc và đơn mua mới với đủ sản phẩm. Đơn không có trong tệp đã nạp thì ghi rõ như vậy. Cột nào hiện trên thẻ do người dùng chọn, không gắn cứng tên cột KiotViet.
- **Phân loại:** mỗi loại một thẻ, kéo để đổi thứ tự, hiện số dòng rơi vào từng loại.
- Kết quả cả kỳ vẫn dùng bảng, vì cần dò và so nhiều dòng.

## 7. Cấu hình trả hàng mẫu (người dùng tạo, không có sẵn trong app)

1. Gom hóa đơn và phiếu trả theo mã; Phân loại 1 theo Ghi chú: giữ hàng, bình thường. Bỏ phiếu không hoàn tiền.
2. Ghép phiếu trả với hóa đơn theo **Mã hóa đơn** → đơn gốc.
3. Ghép tiếp với hóa đơn theo **Mã khách hàng**, mã đơn khác đơn gốc, lệch giờ trong khoảng đã chọn → đơn mua mới.
4. Phân loại 2: đơn gốc cùng ngày, khác ngày. Phân loại 3: có mua mới, không mua.
5. Kiểm tra theo nhánh, theo quy tắc NV-TH-01…06 ở `spec.md` §6.2. Spec là bản chuẩn của quy tắc; CR này không chép lại.
6. Nhiều đơn mua phù hợp: Kiểm tra theo nhóm mã phiếu trả, "ít nhất một dòng đạt" (§5.2).

- Dùng ≥ chứ không phải = khi mua nhiều hơn trả, vì khách có thể trả cả đơn mới bằng phương thức đã hoàn: `TH008609` hoàn 469.000 tiền mặt, `HD300332` thu 669.000 tiền mặt.
- **Không tìm thấy đơn gốc trong dữ liệu đã nạp không có nghĩa là khác ngày.** Khoảng ngày có thể chưa đủ. Kết quả là "Chưa đủ dữ liệu".
- Đơn mua mới là suy ra từ khách và giờ, không phải liên kết có trong KiotViet. Phát hiện phải ghi rõ và dùng câu trung tính (AGENTS §8).
- Phương thức trên KiotViet không chứng minh tiền đã thực nhận.

**Đã làm (LNK-007):** dựng cấu hình này chỉ bằng các bước có sẵn. App không cài sẵn nó; bản dùng để kiểm nằm ở `crates/audit-core/tests/fixtures/returns_and_repurchase.json`.

- Các bước (13, kể cả Bắt đầu; rút gọn từ 22 ngày 24/12/2026): gom phiếu trả và hóa đơn theo mã → Phân loại theo Người bán → Kiểm tra mã phiếu; song song, Phân loại bỏ đơn chậm và phiếu không hoàn tiền → Ghép phiếu trả khác của cùng đơn gốc → Ghép đơn gốc → Ghép đơn mua mới (± 5 phút) → Ghép đơn mua nhỏ hơn tiền hoàn → Kiểm tra phương thức thanh toán theo nhóm mã phiếu trả.
- Các trường hợp (không mua, có mua, thiếu đơn gốc, nhiều phiếu trả) là quy tắc "Nếu – thì" trong một bộ tiêu chí, không còn là nhánh riêng. Phiếu vừa có lỗi vừa thiếu đơn gốc giờ ra một kết quả là lỗi; trước đây ra hai dòng, lỗi và "Chưa đủ dữ liệu".
- So bản 22 bước với bản 13 bước trên tệp thật 3/12, 24–25/10, 9/12 và 1/10–24/12: phát hiện và số phiếu từng loại như nhau, trừ điểm vừa nêu.
- Sáu ví dụ và các trường hợp của NV-TH-01…06 trong spec §6.2 ra đúng, trên dữ liệu tự tạo gồm hai tệp ngày (AC-TH-001…003, `return_repurchase_test.rs`). Kết quả này theo spec, chưa được kế toán duyệt.
- Nghiệp vụ không liên quan (AC-DYN-004): phiếu giao hàng với nhật ký cổng kho, `unrelated_use_case_test.rs`.
- Tệp thật ngày 3/12, trên app thật: 8 phiếu, 4 phiếu không hoàn tiền bị loại. Phần đơn mua mới: `TH008606`, `TH008607`, `TH008609` đạt. `TH008608` không mua mới, đơn gốc cùng ngày, đạt. Đơn gốc của ba phiếu đầu không có trong tệp đã nạp nên ra "Chưa đủ dữ liệu".
- **Chưa kiểm được:** dữ liệu thật của hai ngày khác nhau. Tệp 4/12 hiện có là bản sao của ngày 3/12, nên chỉ thử được việc nạp hai tệp. Cần tệp hóa đơn của ngày có đơn gốc (`HD292921`, `HD299975`, `HD299984`).
- Tệp trả hàng ghi "Đã trả khách" là số âm, còn "Cần trả khách" và bốn cột phương thức là số dương. Cấu hình dùng "Cần trả khách" làm tổng tiền hoàn.
- Tổng mua lấy cột "Khách cần trả", không lấy "Khách đã trả": nếu không, đơn mua chưa thanh toán sẽ bị coi là mua ít hơn và được cho đạt. Vì vậy đơn mua chưa thanh toán (COD, công nợ) ra không khớp NV-TH-03; cách này chờ chủ dự án xác nhận.
- Nhiều phiếu trả cho một đơn gốc ra một kết quả mức Thông tin "Dữ liệu chưa đủ để kết luận" (Q-44.10 còn chờ tệp mẫu).
- **Chủ dự án chốt 24/12/2026 (Q-44.13):** phân loại phiếu trả theo Người bán trước, rồi kiểm mã phiếu trả.

  | Loại | Từ khóa Người bán trong cấu hình mẫu | Mã phiếu trả phải bắt đầu bằng | Kiểm tiếp |
  |---|---|---|---|
  | Bán trực tiếp | `SHOPEE` | `TH` (`CHHD` là không đạt) | NV-TH-01…06 |
  | Đơn nhanh | `DN-` | `TH` | NV-TH-01…06, và phải trùng phương thức với hóa đơn |
  | Đơn chậm | `DT-`, `ONLINE` | `CHHD` | Không, đúng mã là đạt |
  | Không khớp từ khóa nào | | | Mức Thông tin "Chưa xác định loại", vẫn kiểm NV-TH-01…06 |

  - `DN-`, `DT-` và mức Thông tin theo CR-008 §4.4. `ONLINE` lấy từ tệp thật 3/12: cả 4 phiếu của người bán ONLINE là `CHHD`. Người dùng sửa từ khóa ở bước Phân loại.
  - `TTTH` là phiếu chi hoàn tiền sinh ra từ phiếu trả `TH` (chủ dự án, 24/12/2026). Các tệp trả hàng, hóa đơn và báo cáo cuối ngày đang có chỉ chứa `TH`, `CHHD`, không có `TTTH`; vì vậy chủ dự án bỏ `TTTH` khỏi quy trình, đơn nhanh kiểm mã phiếu trả `TH`.
  - Đơn nhanh **luôn** phải trùng phương thức với đơn gốc: mua bằng phương thức nào thì trả bằng phương thức đó, kể cả khi khác ngày hoặc có mua đơn mới (chủ dự án nhấn mạnh 24/12/2026). NV-TH-02 không áp dụng cho loại này. Có mua đơn mới thì vẫn kiểm thêm NV-TH-03, 04. Đơn gốc không có trong tệp thì "Dữ liệu chưa đủ để kết luận".
  - Cấu hình: quy tắc "Đơn nhanh: trùng PTTT với HD" trong bước Kiểm tra phương thức thanh toán. Với từng phương thức, tiền hoàn ≤ tiền đơn gốc đã thu, như NV-TH-01.
  - Tệp thật 3/12: 4 phiếu `CHHD` đạt; 4 phiếu `TH` "Chưa xác định loại" vì tên nhân viên chưa có trong từ khóa.
- **Chủ dự án chốt 24/12/2026 (Q-44.11):** hoàn 700.000 tiền mặt, mua 1.000.000 ví thì không đạt, dù có thêm một đơn nhỏ 50.000 tiền mặt. Muốn đạt, đơn 1.000.000 phải là tiền mặt, hoặc tiền mặt kết hợp ví.
  - Cấu hình: phiếu trả có đơn mua từ bằng tiền hoàn trở lên thì chỉ xét các đơn đó; đơn nhỏ hơn ra không khớp NV-TH-05. Không có đơn nào như vậy thì mới xét NV-TH-04.
  - Ý "không hoàn cho khách bằng ví được" của chủ dự án là nói về đơn kết hợp này.
  - Hệ quả: đơn gốc cùng ngày không khớp thì đơn mua nhỏ hơn cũng không làm phiếu đạt, khi đã có đơn mua đủ (NV-TH-06).
  - Đề xuất câu mới cho NV-TH-05 ở spec §6.2, chờ duyệt, spec chưa sửa: "Có đơn mua từ bằng tiền hoàn trở lên thì chỉ xét các đơn đó, cần **một** đơn đạt (NV-TH-03, NV-TH-06). Không có thì cần **một** đơn đạt NV-TH-04".
  - Đối chiếu báo cáo cuối ngày 9/12: `TH008649` hoàn 650.000 ví; `HD302077` thu 106.000 tiền mặt và 650.000 ví, giờ lệch dưới một phút. Theo NV-TH-03 là đạt. Đây là đọc tay từ báo cáo và một test cùng số tiền; chưa chạy trên app vì chưa có tệp hóa đơn và tệp trả hàng ngày 9/12.
- **Chủ dự án chốt 24/12/2026 (Q-44.12):** khách không mua đơn mới, phiếu trả hoàn bằng ví thì khớp, trừ khi có ghi chú cố định dùng để giữ đơn thì không khớp.
  - Cấu hình: quy tắc "Ghi chú giữ đơn" xét Ghi chú của phiếu trả và của đơn gốc, chứa từ khóa là không khớp. NV-TH-01 vẫn áp dụng khi đơn gốc cùng ngày.
  - Từ khóa mẫu là "giữ hàng"; người dùng đổi thành câu ghi chú của shop trong bộ tiêu chí (Q-44.4). Tệp ngày 3/12 không có ghi chú nào chứa chữ "giữ", nên mới kiểm bằng dữ liệu tự tạo.
  - Đề xuất thêm vào spec §6.2, chờ duyệt, spec chưa sửa: "Không có đơn mua mới, hoàn bằng ví, có ghi chú giữ đơn: không khớp".
- **Chờ chủ dự án chốt:** một đơn mua khớp với nhiều phiếu trả của các đơn gốc khác nhau. Cấu hình đang cho đơn mua đó dùng chung; cột "Số lần dùng" đã có để chặn nếu cần.

## 8. Ảnh hưởng

- **Phạm vi:** `spec.md` 1.1.0 đã đưa chạy nhiều ngày và kiểm phương thức của đơn trả khác ngày vào phạm vi, theo yêu cầu của chủ dự án 24/12/2026. Hạch toán trả hàng xuyên kỳ vẫn ở ngoài.
- **Kiến trúc:** cổng ra động là thay đổi của ADR-011, cần ghi chú sửa đổi ADR.
- **Nguồn gốc dòng:** `TableRecord` phải mang tham chiếu tệp; phát hiện, chi tiết tệp và Xuất Excel đang nhận tệp theo bước nên phải sửa theo. Bước Tệp Excel cũ cho kết quả không đổi.
- **Lưu trữ:** loại cấu hình mới `CLASSIFICATION` cần migration, vì `config_definition.kind` có `CHECK`. Lịch sử cũ giữ nguyên, không tính lại.
- **Tương thích:** bản app cũ không mở được quy trình có bước mới; nhận qua chia sẻ báo "Cần cập nhật Sổ Cái". Gửi quy trình (CR-040) phải mang theo cấu hình phân loại, và từ khóa được liệt kê trong hộp gửi.
- **Riêng tư:** Ghi chú có tên người chuyển khoản và số tham chiếu ngân hàng. Không ghi nội dung ghi chú vào log hay thông báo lỗi.
- **Pháp lý / kế toán:** không thêm quy tắc có sẵn, không đổi công thức.

## 9. Câu hỏi

| ID | Câu hỏi | Đề xuất tạm | Trả lời |
|---|---|---|---|
| Q-44.1 | Mua mới **ít hơn** tiền trả thì kiểm thế nào? | — | Chênh lệch hoàn lại khách, bắt buộc bằng tiền mặt (NV-TH-04) |
| Q-44.2 | Một phiếu trả có nhiều đơn mua phù hợp? | — | Chỉ cần một đơn đạt (NV-TH-05) |
| Q-44.3 | "Không gọi được khách" là phiếu nào? | — | Thuộc báo cáo cuối ngày; bỏ khỏi CR này |
| Q-44.4 | Nhân viên ghi gì cho đơn giữ hàng? | — | Không cần chốt trước: người dùng nhập từ khóa ở bước Phân loại hoặc Kiểm tra |
| Q-44.5 | Từ khóa có bỏ qua dấu không ("giữ hàng" khớp "giu hang")? | Có, là lựa chọn bật tắt, mặc định tắt | |
| Q-44.6 | Hạn đổi trả tối đa bao nhiêu ngày? | Người dùng tự chọn khoảng ngày | |
| Q-44.7 | Trả cùng ngày **và** có mua mới: có kiểm cả hai không? | — | Có, kiểm cả đơn mua mới và đơn gốc (NV-TH-06) |
| Q-44.8 | Bố cục thẻ đơn "giống như hình" | Chưa nhận được hình | |
| Q-44.9 | Mua lại ít hơn trong cùng ngày, đơn gốc trả bằng ví, phần bù là tiền mặt: có so với đơn gốc không? | — | Không. Mua ít hơn thì phải bù, và bù bằng tiền mặt; Q-44.7 không áp dụng cho trường hợp này (NV-TH-04, NV-TH-06) |
| Q-44.10 | Nhiều phiếu trả cho cùng một đơn gốc: so thế nào? | Cộng các phiếu rồi so | Hoãn tới khi có tệp mẫu. Trong lúc đó báo "Dữ liệu chưa đủ để kết luận" |
| Q-44.11 | Đã có đơn mua từ bằng tiền hoàn trở lên nhưng sai phương thức; một đơn nhỏ hơn đạt NV-TH-04 thì phiếu có đạt không? | — | Không. Xét theo đơn mua đủ (chủ dự án, 24/12/2026) |
| Q-44.12 | Khách không mua đơn mới mà phiếu trả hoàn bằng ví: có báo không khớp không? | — | Khớp, trừ khi có ghi chú cố định dùng để giữ đơn thì không khớp (chủ dự án, 24/12/2026) |
| Q-44.13 | Loại đơn theo Người bán quyết định mã phiếu trả thế nào? | — | Bán trực tiếp: TH. Đơn nhanh: TH, luôn trùng phương thức với hóa đơn. Đơn chậm: CHHD (chủ dự án, 24/12/2026) |

Chủ dự án trả lời Q-44.1, 2, 3, 4, 7, 9, 10 ngày 24/12/2026, và xác nhận: đơn mua và đơn trả khác phương thức là sai.

## 10. Công việc

| ID | Việc | Phụ thuộc |
|---|---|---|
| LNK-001 | Duyệt CR (xong 24/12/2026); ghi chú sửa đổi ADR-011 | — |
| LNK-002 | Dòng mang tệp nguồn; phát hiện và Xuất Excel theo tệp | LNK-001 |
| LNK-003 | Đọc khoảng ngày trong tên; thư mục gộp ngày; hộp chạy chọn khoảng | LNK-002 |
| LNK-004 | Cổng ra tính từ tham số: danh mục, kiểm tra, chạy, sơ đồ | LNK-001 |
| LNK-005 | Phân loại: lõi, migration, giao diện, gửi quy trình | LNK-004 |
| LNK-006 | Ghép bảng: lõi, giao diện, thẻ đơn | LNK-002 |
| LNK-007 | Chạy cấu hình §7 trên dữ liệu thật nhiều ngày; thử một nghiệp vụ không liên quan (AC-DYN-004) | LNK-003, 005, 006, 008 |
| LNK-008 | Kiểm tra theo nhóm dòng; phép so cùng ngày / khác ngày | LNK-001 |

**LNK-002 để lại cho LNK-003** (khi thật sự đọc nhiều tệp vào một bảng):

- Gán số thứ tự tệp cho mọi chỗ mang dòng: dòng, dòng của nhóm, ô lấy từ dòng khác, danh sách dòng của thông báo.
- Từ chối hoặc báo hai tệp trùng SHA-256: bản ghi được nhận diện bằng SHA-256 của tệp, nên hai tệp giống hệt nhau sẽ lẫn vào nhau.
- `Used.files` và nhật ký chạy đang giữ một tệp cho mỗi bước.
- Giao diện và bản xem trước chưa hiểu dòng dạng `[tệp, dòng]`.

LNK-003, 006 và 008 phát hành riêng được. Mỗi việc một nhánh tách từ `main`.

## 11. Tiêu chí nghiệm thu

| Mã | Tiêu chí |
|---|---|
| AC-1 | Hai tệp ngày và một tệp tổng hợp cùng nội dung cho cùng phát hiện; mỗi phát hiện chỉ đúng tệp và dòng |
| AC-2 | Quy trình CR-042 cũ chạy mỗi ngày một lần, kết quả không đổi |
| AC-3 | Tên khoảng ngày sai hoặc mơ hồ không bị đoán; tệp chồng ngày và ngày thiếu được nêu |
| AC-4 | Lệch giờ đúng ở biên (đúng N phút thì khớp), cả hai chiều, qua nửa đêm |
| AC-5 | Dòng không khớp, thiếu khóa và nhiều dòng khớp là ba kết quả khác nhau; không mất dòng trái nào |
| AC-6 | Tổng số dòng các nhánh bằng số dòng vào; mỗi dòng ở đúng một nhánh, không tính nhánh Tất cả |
| AC-7 | Đổi tên, đổi thứ tự loại không đứt dây; xóa loại có dây phải hỏi |
| AC-8 | Trong code không có tên loại, từ khóa hay quy tắc trả hàng |
| AC-9 | Dữ liệu 3/12, lệch ± 5 phút: `TH008609` → `HD300332`; `TH008606` → `HD300228`; `TH008607` → `HD300293` và `HD300294`; `TH008608` không có đơn mua mới |
| AC-11 | Đạt AC-TH-001…003 và AC-DYN-001…004 của `spec.md` |
| AC-10 | Đơn gốc ngoài khoảng đã nạp ra "Chưa đủ dữ liệu", không ra "khác ngày" |

AC-9 là kết quả dò trên dữ liệu mẫu, chưa phải kết quả mong đợi được kế toán duyệt.
