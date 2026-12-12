# CR-023 — Combobox; chạy kiểu n8n không cần ô Gộp/Lưu; bước Lọc bảng; bộ tiêu chí kéo thả

| Thuộc tính     | Giá trị |
| -------------- | ------- |
| Ngày           | 10/12/2026 |
| Người yêu cầu  | Chủ dự án |
| Trạng thái     | `PROPOSED` 10/12/2026. Chủ dự án đồng ý hướng làm (“làm luôn”, “CR cứ viết và thực hiện chuẩn trước”, sẽ test tay rồi góp ý). §3.1, §3.2 đã code (`IN_REVIEW`); §3.3 đã code phần bước Lọc bảng trên bảng Tệp Excel; phần còn lại của §3.3 và §3.4 chưa làm |
| Thay đổi       | CR-012 / WF-119 (Select); CR-005 / ADR-011 (ô "Gộp kết quả", "Lưu lần đối soát" bắt buộc; chạy thật tự lưu); CR-014 (giới hạn 3 điều kiện / 5 tiêu chí đích / 20 quy tắc; giao diện hộp Bộ tiêu chí) |
| Không thay đổi | Công thức kiểm tra và đối soát, logic ba giá trị, cách sinh phát hiện, nội dung lần chạy đã lưu; lần chạy cũ đọc như cũ |

## 1. Yêu cầu

Chủ dự án (10/12/2026), tóm tắt:

1. Thêm một bước **lọc bảng**.
2. Bỏ các ô cố định, chỉ giữ **Tệp Excel** và **Bấm chạy**. Chạy giống n8n: mỗi bước chạy xong có kết quả, giữ trong RAM. Hết quy trình thì gộp lại. Người dùng bấm **Lưu**, hoặc bật **luôn lưu khi chạy**. Đóng màn xem thì giải phóng ngay.
3. Thiết kế lại hộp Bộ tiêu chí:
   - Tạo tiêu chí và quy tắc bằng hộp riêng.
   - Màn chính thể hiện luồng: tiêu chí → một hoặc nhiều quy tắc.
   - Kéo thả để sắp thứ tự; thứ tự chính là độ ưu tiên.
   - Không giới hạn tiêu chí và điều kiện. Tiêu chí và điều kiện thuộc riêng bộ đó.
   - Một bộ dùng được ở nhiều bước hoặc quy trình. Sửa bộ thì mọi nơi dùng đều theo; chủ dự án chấp nhận điều này. Tùy biến riêng cho từng quy trình thì để sau.
4. Mọi Select đổi thành combobox: vừa gõ tìm vừa chọn.
5. Bước Kiểm tra hoặc Đối soát cho ra một bảng chuẩn để bước Lọc bảng và các bước sau dùng lại.

## 2. Hiện trạng

- **Select:** một component chung (`components/Select.tsx`, Radix Select), dùng ở khoảng 36 chỗ. Không gõ tìm được.
- **Ô cố định:** quy trình phải có "Gộp kết quả" (`flow.merge_findings`) và "Lưu lần đối soát" (`output.store_run`). Kiểm tra cấu trúc báo lỗi `FINDINGS_NOT_STORED` khi cổng Kết quả chưa nối tới Lưu.
- **Cách chạy:**
  - Chạy bản đang sửa: chạy thử, không lưu.
  - Chạy phiên bản đã lưu: tự lưu nếu mọi cấu hình hợp lệ, nếu không thì là chạy thử (ADR-012 §5).
- **Bước Kiểm tra** chỉ ra danh sách phát hiện, không ra bảng.
- **Bộ tiêu chí "Nếu – thì"** (CR-014):
  - Tối đa 30 tiêu chí, 20 quy tắc. Mỗi quy tắc có tối đa 3 điều kiện và 5 tiêu chí đích.
  - Mọi quy tắc đều được tính; thứ tự không đổi kết quả.
  - Bộ tiêu chí có phiên bản. Bước chạy dùng phiên bản đã ghim, nếu không ghim thì dùng bản mới nhất. Lần chạy đã lưu giữ phiên bản đã dùng.

## 3. Thay đổi

### 3.1 Select thành combobox (đã code)

- `Select` giữ nguyên props và cách viết `<option>`, nên mọi chỗ đang dùng không phải sửa.
- Mở ra là có ô **Tìm…**. Danh sách chỉ giữ lựa chọn chứa đủ mọi từ đã gõ. Không phân biệt dấu và hoa thường, nên "hoa don" tìm ra "Hóa đơn".
- Phím: ↑ / ↓ di chuyển (bỏ qua lựa chọn bị khóa), Enter chọn, Esc đóng.
- Vai trò trợ năng giữ như cũ: nút `combobox`, danh sách `listbox`, dòng `option`. Hiện tối đa 5 dòng rồi cuộn. Không khớp gì thì báo "Không có lựa chọn khớp".
- Không thêm thư viện; dùng Popover của `radix-ui` có sẵn.

### 3.2 Chạy kiểu n8n: không còn ô Gộp / Lưu; nút Lưu

**Sơ đồ.** Danh sách bước bỏ "Gộp kết quả" và "Lưu lần đối soát". Phát hiện của mọi bước được gom tự động khi quy trình chạy xong. Thứ tự gom theo bước, rồi theo cách sắp phát hiện hiện có (`sort_findings`).

**Tương thích.** Phiên bản cũ có hai ô này vẫn mở và chạy được:
- "Gộp" và "Lưu" thành bước đi qua, không làm gì thêm.
- Phát hiện không bị tính hai lần: gom theo bước sinh ra phát hiện, không theo dây nối.
- Bỏ lỗi `FINDINGS_NOT_STORED`.

**Chạy.** Mọi lần chạy, kể cả từ phiên bản đã lưu, đều chỉ giữ kết quả trong bộ nhớ:
- Kết quả của từng bước hiện trên sơ đồ như CR-022.
- Đóng hộp kết quả thì bỏ kết quả đó đi; trong DB không còn gì.

**Lưu lần đối soát.** Hộp kết quả có nút **Lưu lần đối soát**, kèm ô chọn **Luôn lưu khi chạy**. Ô này nhớ trên máy, mặc định tắt.
- Chỉ lưu được lần chạy từ một phiên bản đã lưu (từ CR-005 không còn cổng "Đang dùng"). Chạy thử bản đang sửa chưa lưu thì không có nút Lưu, kèm lời nhắc "Lưu thành phiên bản rồi chạy từ phiên bản đó". Lý do: lần chạy đã lưu phải truy được về phiên bản quy trình và phiên bản cấu hình (AGENTS.md §4.14, §6.1).
- *Cách làm (đề xuất):* bấm Lưu thì chạy lại đúng lần đó rồi mới lưu:
  - dùng cùng phiên bản quy trình và ngày;
  - dùng đúng phiên bản các bộ cấu hình đã dùng, như "Chạy lại" (WF-089);
  - dùng cùng tệp, và tệp phải còn đúng mã băm SHA-256.

  Lõi xác định, nên kết quả lưu giống hệt kết quả đang xem. Tệp đã đổi thì báo `FILE_CHANGED`, không lưu. Cách này không phải giữ bảng lớn trong bộ nhớ Rust.
- Lưu xong thì lần chạy hiện ở tab Đối soát như hôm nay.

### 3.3 Bước Lọc bảng; bước Kiểm tra cho ra bảng

**Bước mới "Lọc bảng"** (`table.filter`): nhận một bảng và cho ra một bảng.
- Đầu vào là bảng của bước Tệp Excel, Lọc bảng, Kiểm tra hoặc Đối soát.
- Hộp cấu hình liệt kê các cột của bảng vào, kèm vài giá trị mẫu từ lần chạy thử gần nhất. Mỗi cột có một ô tick **giữ / bỏ**.
- **Giữ dòng khi** (không bắt buộc): chọn một cột và một hoặc nhiều giá trị, ví dụ "Loại chứng từ" là "Hóa đơn".
- Đầu ra đi tiếp vào Kiểm tra, Đối soát, hoặc một bước Lọc bảng khác.
- **Tách bảng** (ví dụ BCCN thành Hóa đơn và Trả hàng): dùng hai bước Lọc bảng nối từ cùng một bảng, mỗi bước giữ một loại dòng.
  - *Đề xuất:* chưa làm một bước có nhiều cổng ra. Lý do: mô hình cổng của `workflow-engine` hiện là cổng cố định (ADR-011), làm cổng ra động thì cần ADR mới.
  - Nếu khi test tay thấy hai bước bất tiện thì mở việc riêng.
- Lọc chỉ chọn cột và chọn dòng. Không tính lại, không đổi giá trị. Mỗi dòng giữ nguồn gốc (tệp, sheet, dòng) của dòng gốc (AGENTS.md §6.2).
- Bảng ra có cột giữ đúng kiểu như bảng vào, nên bước sau đọc được như đọc một tệp.

**Bước Kiểm tra** có thêm cổng ra **Bảng kiểm tra**:
- Là bảng vào, cộng thêm cột **Kết quả**: Đạt / Không đạt / Chưa đủ dữ liệu, đúng giá trị lõi đã tính cho dòng hoặc nhóm.
- Đây là "bảng chuẩn" ở yêu cầu 5. Ví dụ: lọc giữ dòng "Đạt" rồi đối soát tiếp.

**Bảng đối soát** đi vào được bước Lọc bảng:
- Mỗi mã thành một dòng.
- Các cột trái / phải / chênh lệch / kết quả của từng phép so thành cột thường.

### 3.4 Hộp Bộ tiêu chí kéo thả, hộp riêng cho tiêu chí và quy tắc

**Màn chính của bộ** chỉ để xem và sắp xếp:
- Hai cột: **Tiêu chí** (kiểm tra trên cột: cột, phép thử, giá trị) và **Quy tắc** (Nếu… thì…), mỗi thứ một thẻ.
- Mỗi quy tắc ghi các tiêu chí nó dùng. Chọn một tiêu chí thì các quy tắc dùng nó được làm nổi.
- Kéo thả, hoặc dùng nút ↑ / ↓ cho người dùng bàn phím, để đổi thứ tự tiêu chí và quy tắc.

**Thêm hoặc sửa** tiêu chí và quy tắc bằng hộp riêng (`Dialog` có sẵn), mở từ nút trên thẻ hoặc nút "+ Thêm".

**Thứ tự = độ ưu tiên:**
- Thứ tự quy tắc là thứ tự chạy, thứ tự hiện phát hiện, và thứ tự liệt kê "quy tắc không đạt" của một dòng.
- *Đề xuất, chưa đổi nghiệp vụ:* mọi quy tắc vẫn được tính và đều báo; quy tắc trước **không** chặn quy tắc sau. Lý do: chặn thì đổi cách sinh phát hiện, cần CR nghiệp vụ và golden test (AGENTS.md §12). Xem Q-23.1.

**Giới hạn:**
- Bỏ các giới hạn nhỏ (3 điều kiện, 5 tiêu chí đích, 20 quy tắc, 30 tiêu chí).
- Thay bằng trần an toàn cao: 200 tiêu chí, 200 quy tắc, 50 điều kiện và 50 tiêu chí đích mỗi quy tắc. AGENTS.md §5 bắt buộc có giới hạn kích thước. Lõi vẫn kiểm tra khi lưu.

**Bộ tiêu chí dùng chung:**
- Tiêu chí và điều kiện chỉ thuộc bộ của nó. Hôm nay đã như vậy, không đổi dữ liệu.
- Một bộ được chọn ở nhiều bước Kiểm tra. Bước không ghim phiên bản thì sửa bộ là mọi nơi dùng theo bản mới nhất.
- Lần chạy đã lưu giữ phiên bản đã dùng, nên kết quả cũ không đổi (AGENTS.md §11).

**Góp ý sau khi test tay (10/12/2026):**
- Màn chính chỉ là các thẻ kéo lên / xuống để đổi vị trí. Bấm vào thẻ thì mở hộp sửa.
- Mọi hộp phải có nút Đóng. Nếu chuyển sang trang khác thì phải có nút Quay về.
- Quy tắc nằm cùng chỗ với tiêu chí, cũng là thẻ, sắp xếp như tiêu chí. Bấm "Tạo" thì mở hộp tạo; tạo xong hộp tự đóng.
- Thẻ phải đủ thông tin để nhìn là hiểu (không cần hết):
  - tiêu chí: tên, cột, phép, so với;
  - quy tắc: tên, xét theo, mức độ, Nếu… thì….
- **Ghi lại để làm sau:** mọi bước trên sơ đồ phải có hộp riêng để cấu hình. Bước Lọc bảng hiện cấu hình ngay trong khung Thuộc tính.

## 4. Câu hỏi cho chủ dự án

- **Q-23.1** Hai quy tắc cùng bắt một dòng thì sao: quy tắc ưu tiên cao thắng và quy tắc sau bỏ qua dòng đó, hay cả hai cùng báo? Tạm làm: cả hai cùng báo, thứ tự chỉ để chạy và hiển thị. Nếu chọn "quy tắc trước thắng" thì cần CR nghiệp vụ, golden test và kế toán duyệt.
- **Q-23.2** Bước Lọc bảng có cần cổng ra động để tách nhiều bảng trong một bước không? Tạm làm: dùng nhiều bước Lọc bảng (§3.3).
- **Q-23.3** "Luôn lưu khi chạy" nhớ theo máy hay theo từng quy trình? Tạm làm: theo máy.

## 5. Công việc

| Mã | Việc | Trạng thái |
| -- | ---- | ---------- |
| WF-198 | Select thành combobox có tìm kiếm (§3.1) | `IN_REVIEW` |
| WF-199 | Bỏ ô Gộp / Lưu; gom phát hiện tự động; chạy chỉ giữ trong bộ nhớ; nút Lưu và "Luôn lưu khi chạy" (§3.2) | `IN_REVIEW` |
| WF-200 | Bước Lọc bảng; bước Kiểm tra cho ra bảng; bảng đối soát vào được Lọc bảng (§3.3) | Một phần: bước `table.filter` (lõi, kiểm tra cấu trúc, giao diện, test) trên bảng Tệp Excel đã code (`IN_REVIEW`). Chưa làm: cổng Bảng kiểm tra, bảng đối soát vào Lọc bảng, giá trị mẫu trong hộp Lọc bảng |
| WF-201 | Hộp Bộ tiêu chí kéo thả, hộp riêng cho tiêu chí và quy tắc, nâng giới hạn (§3.4) | `IN_REVIEW` |

## 6. Ghi chú khi code (10/12/2026)

- **§3.2:**
  - Bước bị lỗi không làm mất kết quả của các bước độc lập khác, như ô Gộp trước đây. Những kết quả đó vẫn được lưu, và lần chạy ghi `PARTIAL` kèm các bước bị bỏ.
  - Không có bước Kiểm tra / Đối soát nào chạy xong thì không có gì để lưu.
  - Lỗi ghi DB khi lưu được báo `DATABASE_ERROR`, và lần chạy ghi `FAILED`.
- **§3.2, lệnh mới:**
  - `run_workflow_from_editor` nhận thêm `store` (mặc định không lưu).
  - Lệnh mới `save_workflow_run(key, version, date, inputs)`. `inputs` là danh sách tệp kèm SHA-256 và phiên bản các bộ cấu hình mà lần chạy trả về.
- **§3.3, cách lọc:**
  - "Giữ dòng có giá trị" so chữ như đọc từ tệp: bỏ khoảng trắng hai đầu, không phân biệt hoa thường.
  - Lọc dòng chạy trên bảng dòng. Cột giữ lại có thể là cột của bảng dòng hoặc bảng theo đơn.
  - Bảng theo đơn vẫn được dựng từ đủ cột, nên bỏ cột nhóm vẫn gom được đơn.
- **§3.3, mã lỗi:**
  - `FILTER_COLUMN_UNKNOWN`: cột không có trong bảng, hoặc bước lọc trước đã bỏ cột đó.
  - `FILTER_ROWS_INCOMPLETE`: có cột lọc mà không có giá trị, hoặc ngược lại.
- **§3.3, giới hạn hiện tại:** hộp Cấu hình đối soát và hộp Bộ tiêu chí sau một bước Lọc bảng vẫn liệt kê mọi cột của khai báo cột. Nếu chọn một cột đã bị bỏ, bước sẽ dừng với `DEFINITION_COLUMNS_MISMATCH` khi chạy.
- **Sau review (10/12/2026), lệnh Lưu kiểm tra `inputs` do giao diện gửi lại:**
  - Tệp nào thiếu SHA-256 thì báo `RERUN_NOT_POSSIBLE`.
  - Bộ cấu hình nào không còn đúng mã băm như lúc chạy thì báo `DEFINITION_CHANGED`.
  - Báo lỗi thì không lưu gì.
- **Còn mở:** một bước dừng trước khi đọc bộ cấu hình thì lần chạy không ghi phiên bản bộ đó. Khi Lưu, bước ấy dùng bản mới nhất. Kết quả lưu vẫn có bước đó dừng như lúc xem, trừ khi tệp hay cấu hình đã được sửa trong lúc ấy.
- **§3.4 (10/12/2026):**
  - Màn chính của bộ: thẻ tiêu chí và thẻ quy tắc, kéo tay nắm ⠿ hoặc bấm ↑ / ↓ để đổi thứ tự.
  - Bấm thẻ mở hộp "Sửa…", nút "Thêm tiêu chí" / "Thêm quy tắc" mở hộp "Thêm…". Hộp sửa trên bản sao: "Thêm" / "Xong" thì giữ, Đóng / Hủy thì bỏ.
  - Giới hạn mới ở lõi: 200 tiêu chí, 200 quy tắc, 50 điều kiện, 50 tiêu chí đích.
  - Thứ tự vẫn chỉ là thứ tự chạy và hiện (Q-23.1 còn mở).
- **§3.3, sau góp ý:** lần chạy trả về bảng của từng bước Lọc bảng (cột giữ lại, 500 dòng đầu, số dòng giữ và bị lọc). Bấm bước Lọc bảng trên sơ đồ kết quả thì thấy bảng đó.

## 7. Góp ý lần 3 và quyết định của chủ dự án (10/12/2026)

- **§3.5 Lưu ghi đè (quyết định "Luôn ghi đè").**
  - "Lưu" trong mọi hộp cấu hình (khai báo cột, cấu hình đối soát, bộ tiêu chí) ghi đè phiên bản mới nhất của bộ đó. "Lưu" trong trình sửa sơ đồ ghi đè phiên bản đang sửa. Không tạo phiên bản nào.
  - Ghi đè cả khi phiên bản đó đã có lần đối soát được lưu. Chủ dự án chấp nhận "Chạy lại" lần cũ có thể ra kết quả khác.
  - Mỗi lần ghi đè có nội dung khác được ghi sự kiện ("Ghi đè khi Lưu"). Bộ cấu hình về lại `DRAFT`, nên phê duyệt cũ không áp vào nội dung mới.
  - Migration 0015 nới trigger: chỉ được đổi nội dung (`definition_json`, `sha256`, lý do, `schema_version`). Khóa, phiên bản, tác giả, ngày tạo và trạng thái phiên bản quy trình vẫn không sửa được, và không xóa gì.
- **§3.5 Phiên bản chỉ tạo bằng nút "Tạo phiên bản mới".**
  - Phiên bản quy trình đang xem được ghim vào đúng phiên bản các bộ cấu hình nó đang dùng.
  - Phiên bản mới có bản sao riêng của từng bộ cấu hình mà các bước đọc (mỗi bộ một bản, dù nhiều bước cùng đọc). "Lưu" sau đó chỉ ghi đè bản của phiên bản mới.
  - Nút có ở màn quy trình (tạo ngay từ phiên bản đang xem) và trong trình sửa (tạo từ sơ đồ đang sửa).
  - **Cần chủ dự án cập nhật ADR:** quyết định này thay nguyên tắc "cấu hình bất biến theo phiên bản" của các ADR đã Accepted. Tài liệu này không sửa ADR.
- **Chạy thử:** bấm một bước trên sơ đồ kết quả mở hộp "Chi tiết bước" có nút Đóng, thay cho khung kéo bên cạnh.
- **Lọc bảng:** hộp "Chọn cột và dòng" là một bảng thường: mỗi cột là tiêu đề có ô chọn giữ cột, dữ liệu mẫu (20 dòng của tệp mẫu chọn) nằm dưới.
- **Bảng kết quả đối soát:** viền mọi ô, viền đậm ở đầu mỗi phép so và cột Kết quả.
- **Bộ tiêu chí (góp ý cuối, thay quyết định "quy tắc thuộc tiêu chí ở Thì đầu tiên"):**
  - Tiêu chí và quy tắc độc lập; tiêu chí chỉ thuộc một bộ, quy tắc chỉ thuộc một bộ và dùng tiêu chí của bộ đó.
  - Tiêu chí không có thứ tự ưu tiên: danh sách thẻ, không kéo thả. Quy tắc có thứ tự ưu tiên: thẻ kéo thả hoặc ↑ / ↓, chạy từ trên xuống.
  - Nút xóa / bỏ màu đỏ.
