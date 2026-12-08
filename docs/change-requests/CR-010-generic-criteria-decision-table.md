# CR-010 — Bộ tiêu chí dùng chung: cách kiểm tra "Theo bảng", phép khớp chữ, danh mục phép toán (so sánh + số học)

| Thuộc tính | Giá trị |
|---|---|
| Mã | CR-010 |
| Ngày | 2026-12-07 (sửa lần 1 cùng ngày theo trả lời §7 bản đầu; sửa lần 2 ngày 08/12/2026 theo trả lời §8) |
| Người yêu cầu | Chủ dự án (góp ý về WF-105, 07/12/2026) |
| Trạng thái | `APPROVED` 08/12/2026 theo §8 (câu 1, 2 giữ đề xuất; câu 3, 4, 5 theo trả lời của chủ dự án). Số âm làm tròn như Excel FLOOR / CEILING (08/12/2026) |
| Hiện trạng 08/12/2026 | **Giao diện "Theo luật / Theo bảng" bị thay bởi CR-014** (WF-125, 08/12/2026). Còn dùng: phép khớp chữ (WF-109), phép so sánh và biểu thức số (WF-114), lõi đọc bộ `PREFIX_TABLE` / `RULES` cũ để chạy và xem. |
| Thay thế | Giao diện và định dạng lưu `PREFIX_TABLE` của WF-105 (CR-008 §4.4). Quy tắc DT- / DN- giữ nguyên ý nghĩa; nó trở thành **một cách dùng** của bảng chung |
| Không thay đổi | `spec.md`, `business-rules.md`, `plan.md`, ADR, golden fixtures |
| Hoãn | CR-009 phần A (bấm Lưu có tạo phiên bản mới hay không): bàn sau |

## 1. Góp ý (tóm tắt)

1. Không tách "Kiểm tra theo mã nhân viên" thành cách kiểm tra riêng. Bộ tiêu chí phải phục vụ nhiều mục đích, dynamic nhất có thể: theo từng dòng, theo nhóm, theo cột.
2. "Theo cột": người dùng chọn **cột chính** (ví dụ Nhân viên) và các **cột điều kiện**. Mỗi cột có kiểu dữ liệu; phép so đi theo kiểu. Với chữ, có cách khớp mẫu riêng của app.
3. Trả lời §7 bản đầu (07/12/2026):
   - Thứ tự dòng: **cần một mục ưu tiên riêng**, không dựa vào vị trí dòng.
   - Cách khớp mẫu: **app tự thiết kế**, không bắt buộc theo ví dụ `DT-*` / `*-HN`.
   - "Theo cột" = "Theo bảng": **đúng**.
   - Phép so: phải có **bảng phép so sánh** (lớn, bé, bằng…) và **bảng phép toán số học** (+, −, ×, ÷). Chủ dự án chưa rõ CSDL đang làm thế nào; xem §6.
4. Trả lời §8 (08/12/2026):
   - Phép toán là **enum trong mã**, không tạo bảng CSDL, vì chỉ có vài phép.
   - Phép chia: người dùng **chọn** làm tròn xuống / làm tròn lên / không làm tròn. Kết quả là số nguyên hay số lẻ tùy phép tính, vì ở Việt Nam vài trăm đồng cũng là tiền, cộng lại thành cả nghìn.
   - "Ô trống tính là 0": báo cáo cuối ngày không có ô trống; mỗi loại tiền có một dòng riêng → bỏ tùy chọn này (§5.3, §6.2).

## 2. Vì sao WF-105 đang tách riêng

WF-105 làm sát đúng CR-008 §4.4 (mẫu, một cột ≠ 0, một cột = 0). Để làm nhanh, giao diện và JSON được dựng theo đúng hình dạng đó. Bên trong, lõi đã dịch bảng đó thành các luật thường (`RULES`): bộ máy vốn là một, chỉ phần nhập liệu bị đóng khung cho một mục đích. CR này mở phần nhập liệu ra.

## 3. Hiện trạng (để đối chiếu)

| Thành phần | Đang có |
|---|---|
| Phạm vi | `ROW` (từng dòng); `GROUP` (nhóm theo cột khóa, tiêu chí trên cột dòng cần "bất kỳ dòng / mọi dòng"); trên tệp có bảng theo đơn: bảng dòng hoặc bảng theo đơn |
| Tiêu chí | cột hoặc nhóm cột + phép thử + cách hiểu ô trống |
| Phép thử | chữ / mã: chứa từ khóa, bằng, là một trong, bắt đầu bằng (chỉ mã). Số: >, <, trong khoảng. Mọi kiểu: có giá trị, trống. **Chỉ so cột với hằng số**, chưa so cột với cột, chưa có phép tính |
| Cách kết hợp | biểu thức VÀ / HOẶC / KHÔNG, phân loại, nhiều luật (WF-091), bảng mẫu mã (WF-105) |
| Logic | ba giá trị: Đúng / Sai / Không xác định; ô không hợp lệ luôn Không xác định |
| Số | tiền = số nguyên VND; số lượng / % = số thập phân chính xác (số nguyên `i128` + số chữ số lẻ), không dùng số thực dấu phẩy động (`AGENTS.md` §4) |
| Phép toán lưu ở đâu | **Không có bảng CSDL**. Danh sách phép thử được viết cứng trong mã Rust (enum `Test`, danh sách cho phép, ADR-012 §3). Bộ tiêu chí lưu dạng JSON trong `config_definition` và chỉ nhắc tên phép thử |

## 4. Bộ tiêu chí: hai cách viết luật

| Cách kiểm tra | Dùng khi | Lưu (`combination.kind`) |
|---|---|---|
| **Theo luật** (đang có) | Mỗi luật là biểu thức VÀ / HOẶC / KHÔNG trên các tiêu chí | `RULES` (và `EXPRESSION` / `CLASSIFY` cũ) |
| **Theo bảng** (mới) | Nhiều trường hợp cùng hình dạng: chọn trường hợp theo cột chính, rồi kiểm các cột điều kiện | `DECISION_TABLE` |

Cả hai dùng chung phạm vi, danh mục phép toán (§6), logic ba giá trị và cách ghi kết quả (`record_outcome`, `criterion_result`, `audit_finding`). Lựa chọn "Kiểm tra theo mã nhân viên" bị bỏ.

### 4.1. Bảng (DECISION_TABLE)

Người dùng khai báo:

1. **Cột chính**: một cột bất kỳ. Giá trị của nó chọn dòng bảng nào áp dụng.
2. **Cột điều kiện**: 1–10 cột. Mỗi cột có thể là một cột của tệp, hoặc một **biểu thức số** của các cột (§6.3, ví dụ `Thực thu + Ghi nợ`). Mỗi cột chọn cách hiểu ô trống (§5.3).
3. **Dòng bảng** (1–50). Mỗi dòng gồm:
   - **Ưu tiên**: số nguyên 1–999, số nhỏ hơn được xét trước. Không được trùng trong một bảng. Khi thêm dòng, app tự đề xuất 10, 20, 30… để còn chỗ chen dòng mới vào giữa.
   - **Ô cột chính**: một phép khớp (§5) để chọn bản ghi.
   - **Mỗi ô điều kiện**: phép so sánh + vế phải (hằng số, cột khác hoặc biểu thức), hoặc "— không xét —".
   - **Tên trường hợp** (ví dụ "Đơn chậm"), **câu kết quả** (trung tính, có câu mặc định), **mức độ**.
4. **Không khớp dòng nào**: có báo hay không + mức độ. Mặc định báo, mức Thông tin, tên "Chưa xác định loại" (đã duyệt cho WF-105).
5. **Không đủ dữ liệu**: mức độ, mặc định Thông tin, câu "Dữ liệu chưa đủ để kết luận — cần xác minh với chứng từ nguồn" (đã duyệt cho WF-105).

Cách chạy, cho mỗi bản ghi (dòng hoặc nhóm):

1. Xét các dòng bảng theo **ưu tiên** tăng dần. Dòng đầu tiên có ô cột chính **Đúng** là dòng áp dụng.
   - Ô cột chính **Không xác định** (ô không hợp lệ) → bản ghi "Không đủ dữ liệu", dừng.
   - Ô cột chính trống → không khớp, trừ khi phép khớp là "trống".
2. Có dòng áp dụng:
   - mọi ô điều kiện Đúng → **Đạt**;
   - có ô Sai → **Không đạt**, kèm câu và mức của dòng, liệt kê từng ô sai;
   - không ô nào Sai nhưng có ô Không xác định → **Không đủ dữ liệu**.
3. Không dòng nào áp dụng → "Chưa xác định loại" nếu bật báo; nếu tắt thì Đạt, không ghi kết quả.

Kiểm tra khi lưu: ưu tiên không trùng; dòng có ô cột chính bị một dòng ưu tiên cao hơn che hết (§5.4) → cảnh báo "dòng này không bao giờ được dùng". Đây là cảnh báo, vẫn lưu được.

Lõi dịch bảng thành `RULES`. Mỗi dòng là một luật: `khớp dòng này VÀ không khớp các dòng ưu tiên cao hơn VÀ KHÔNG(mọi ô điều kiện)`. Không cần bộ máy đánh giá mới; kết quả từng ô vẫn ghi vào `criterion_result`.

Ví dụ: quy tắc DT- / DN- (CR-008 §4.4) viết bằng bảng:

| Ưu tiên | Nhân viên (cột chính) | Ghi nợ | Thực thu | Tên | Mức độ |
|---|---|---|---|---|---|
| 10 | bắt đầu bằng `DT-` | ≠ 0 | = 0 | Đơn chậm | Cảnh báo |
| 20 | bắt đầu bằng `DN-` | = 0 | ≠ 0 | Đơn nhanh | Lỗi |
| — | *(không khớp dòng nào)* | | | Chưa xác định loại | Thông tin |

Ví dụ khác với cột điều kiện là biểu thức (chỉ minh họa, chưa phải quy tắc được duyệt):

| Ưu tiên | Phương thức (cột chính) | `Thực thu + Ghi nợ` | Tên |
|---|---|---|---|
| 10 | chứa `chuyển khoản` | = cột `Tổng tiền đơn` | CK thu + nợ phải bằng tổng đơn |

## 5. Phép khớp chữ (app tự thiết kế)

### 5.1. Phép khớp

| Phép | Ký hiệu trên giao diện | Ví dụ | Lưu (`op`) |
|---|---|---|---|
| Bằng | `=` | `= DT-01` | `TEXT_EQ` |
| Khác | `≠` | `≠ DT-01` | `TEXT_NE` |
| Bắt đầu bằng | `bắt đầu` | `bắt đầu DT-` | `STARTS_WITH` |
| Kết thúc bằng | `kết thúc` | `kết thúc -HN` | `ENDS_WITH` |
| Chứa | `chứa` | `chứa HN` | `CONTAINS` |
| Không chứa | `không chứa` | `không chứa test` | `NOT_CONTAINS` |
| Là một trong | `∈` | `∈ TM, Tiền mặt` | `IN_LIST` (đã có) |
| Chứa từ khóa (nguyên từ) | `từ khóa` | `từ khóa SALE` | `CONTAINS_KEYWORD` (đã có) |
| Khớp mẫu | `mẫu` | `mẫu DT-??-*` | `MATCHES` |
| Có giá trị / Trống | `có` / `trống` | | `HAS_VALUE` / `IS_EMPTY` (đã có) |

- Mỗi ô nhận **một hoặc nhiều giá trị**, cách nhau bằng dấu phẩy. Ô đúng khi khớp **ít nhất một** giá trị; riêng `≠` và `không chứa` đúng khi không khớp **giá trị nào**.
- Mặc định **không phân biệt hoa thường** và **bỏ khoảng trắng hai đầu ô**. Mỗi ô có tùy chọn "Phân biệt hoa thường".
- **Khớp mẫu** dùng hai ký tự đặc biệt: `*` = mọi chuỗi (kể cả rỗng), `?` = đúng một ký tự. Gõ `\*`, `\?`, `\\` để được ký tự thật.
  - `DT-*` tương đương "bắt đầu DT-";
  - `*-HN` tương đương "kết thúc -HN";
  - `DT-??-*` = "DT-", hai ký tự bất kỳ, "-", rồi gì cũng được.
- Không dùng regex: regex do người dùng nhập có thể chạy rất lâu và khó đọc (`AGENTS.md` §5). Mẫu được so bằng thuật toán có thời gian chạy giới hạn (tối đa độ dài ô × độ dài mẫu). Giới hạn: mẫu ≤ 40 ký tự, ô ≤ 20 giá trị.
- `PREFIX_IN` (WF-105) vẫn chạy cho bộ đã lưu. Giao diện hiện nó thành "bắt đầu".

### 5.2. Phép khớp dùng được ở đâu

Ở cả cột chính và cột điều kiện của bảng, và trong tiêu chí của cách "Theo luật".

### 5.3. Ô trống — mặc định theo phép (khái quát quyết định WF-105 #2 đã duyệt)

| Phép | Ô trống mặc định |
|---|---|
| `≠ 0`, "có giá trị" | Sai |
| `trống` | Đúng |
| mọi phép khác (so số, phép tính có ô trống, khớp chữ) | Không xác định |

Người dùng đổi được cho từng cột điều kiện ("Ô trống là: Không xác định / Sai / Đúng"). Ô không hợp lệ luôn Không xác định. Nếu ô khác của cùng dòng đã Sai thì kết quả là Không đạt (WF-105 #3).

### 5.4. Cảnh báo dòng bị che

App chỉ cảnh báo khi chắc chắn dòng bị che. Ví dụ: dòng ưu tiên cao hơn là `bắt đầu D`, dòng dưới là `bắt đầu DT-`. Hoặc: dòng trên là `mẫu *`. Các trường hợp không chắc (ví dụ `bắt đầu DT-` và `kết thúc -HN` cùng khớp được `DT-01-HN`) không cảnh báo, và ưu tiên quyết định.

## 6. Danh mục phép toán: phép so sánh và phép tính số học

### 6.1. Phép so sánh

| Mã | Ký hiệu | Tên | Kiểu dùng được |
|---|---|---|---|
| `EQ` | `=` | bằng | số, tiền, ngày giờ |
| `NE` | `≠` | khác | số, tiền, ngày giờ |
| `GT` | `>` | lớn hơn | số, tiền, ngày giờ |
| `GTE` | `≥` | lớn hơn hoặc bằng | số, tiền, ngày giờ |
| `LT` | `<` | nhỏ hơn | số, tiền, ngày giờ |
| `LTE` | `≤` | nhỏ hơn hoặc bằng | số, tiền, ngày giờ |
| `BETWEEN` | `[a, b]` | trong khoảng, gồm hai đầu | số, tiền, ngày giờ |

- Vế trái: cột hoặc biểu thức. Vế phải: hằng số, **cột khác** hoặc biểu thức.
- Hai vế phải cùng loại: tiền với tiền, số với số, ngày với ngày (`AGENTS.md` §7: so đúng loại). So tiền với số lượng → lỗi khi lưu.
- Các phép thử `GT` / `LT` / `BETWEEN` đang có được giữ nguyên và trở thành trường hợp "vế phải là hằng số".

### 6.2. Phép tính số học

| Mã | Ký hiệu | Tên | Quy tắc kiểu |
|---|---|---|---|
| `ADD` | `+` | cộng | tiền + tiền = tiền; số + số = số |
| `SUB` | `−` | trừ | tiền − tiền = tiền; số − số = số |
| `MUL` | `×` | nhân | tiền × số = tiền; số × số = số; **không** cho tiền × tiền |
| `DIV` | `÷` | chia | tiền ÷ số; tiền ÷ tiền = số (tỉ lệ); số ÷ số. Người dùng chọn cách làm tròn, xem §6.2.1 |
| `ABS` | `|x|` | giá trị tuyệt đối | giữ kiểu |

- Tính bằng số chính xác (số nguyên `i128` + số chữ số lẻ, như `reconcile_tables` đang làm), không dùng số thực dấu phẩy động (`AGENTS.md` §4).
- Tràn số → Không xác định kèm mã lỗi, không bao giờ cho ra số sai.
- Chia cho 0 → Không xác định ("Không đủ dữ liệu"), không phải 0.
- "Ô trống" là ô Excel không có giá trị nào. Báo cáo cuối ngày không có ô trống: mỗi loại tiền là một dòng, ô số luôn có số (đã đếm trên mẫu 3.12: dòng HD luôn có Thực thu / Ghi nợ). Tệp khác (ví dụ Hóa đơn chi tiết) có thể có. Nếu gặp ô trống trong phép tính thì kết quả là Không xác định ("Không đủ dữ liệu"), không tự coi là 0 (`AGENTS.md` §4.9). **Không có** tùy chọn "trống tính là 0" (chủ dự án 08/12/2026); nếu sau này có tệp thật cần thì làm CR riêng.
- Giới hạn: biểu thức sâu tối đa 3 tầng, tối đa 8 toán hạng (`AGENTS.md` §5: biểu thức có giới hạn).
- + − × không làm tròn: kết quả giữ đúng mọi chữ số (tiền × số lượng lẻ cho ra tiền có số lẻ thì giữ số lẻ).

#### 6.2.1. Phép chia: người dùng chọn cách làm tròn (chủ dự án 08/12/2026)

Mỗi phép chia có một ô chọn bắt buộc. Lựa chọn được lưu trong định nghĩa, nên lần chạy cũ chạy lại vẫn cho đúng kết quả.

| Lựa chọn | Lưu (`rounding`) | Ý nghĩa | Ví dụ 10.000 ÷ 3 |
|---|---|---|---|
| **Không làm tròn** | `NONE` | Giữ kết quả chính xác: chia hết thì là số nguyên, có lẻ thì giữ số lẻ. Phép so sánh dùng giá trị chính xác (phân số), nên không mất vài trăm đồng nào | 3.333,333… (so sánh dùng đúng 10.000/3) |
| **Làm tròn xuống** | `DOWN` | Về số nhỏ hơn, tới số chữ số lẻ đã chọn (số âm: −3.333,3 → −3.334, như FLOOR) | 3.333 (0 chữ số lẻ) |
| **Làm tròn lên** | `UP` | Về số lớn hơn, tới số chữ số lẻ đã chọn (số âm: −3.333,3 → −3.333, như CEILING) | 3.334 (0 chữ số lẻ) |

- Với Làm tròn xuống / lên có thêm ô **"đến"**: đồng (0 chữ số lẻ, mặc định cho tiền) hoặc 1–6 chữ số lẻ (cho số lượng, %).
- "Không làm tròn" được làm bằng phân số chính xác (tử số / mẫu số `i128`), không dùng số thực dấu phẩy động. Nhờ vậy `a ÷ b = c` được so là `a = c × b`, không sai vì cắt số. Khi hiển thị, số lẻ vô hạn được ghi tối đa 6 chữ số kèm dấu "…".
- Làm tròn xảy ra **ngay tại phép chia đó**, không phải ở cuối biểu thức (`AGENTS.md` §4.5: nói rõ làm tròn ở bước nào).

### 6.3. Biểu thức trong JSON

```json
{ "op": "ADD",
  "left":  { "column": "received" },
  "right": { "column": "debt" } }
```

Toán hạng là một trong ba dạng: `{ "column": "…" }`, `{ "const": "12500" }` (luôn là chữ, không dùng số thực), hoặc một biểu thức lồng. Phép chia mang theo `"rounding": { "mode": "NONE" }` hoặc `"rounding": { "mode": "DOWN" | "UP", "scale": 0 }` (0–6). Trường lạ trong toán hạng (ví dụ gõ nhầm `"colum"`) bị từ chối, không bị bỏ qua.

Một tiêu chí so sánh (WF-114) lưu là phép thử `COMPARE`; vế trái là cột của tiêu chí, hoặc `left` (khi đó tiêu chí để trống cột):

```json
{ "id": "c1", "column": "",
  "test": { "op": "COMPARE", "cmp": "EQ",
            "left":  { "op": "ADD", "left": { "column": "received" }, "right": { "column": "debt" } },
            "right": { "column": "total" } } }
```

`BETWEEN` thêm `high`. Ngày chỉ so với cột ngày (chưa có hằng số ngày).

### 6.4. Danh mục phép toán: enum trong mã, không thêm bảng CSDL (chủ dự án 08/12/2026)

**CSDL hiện nay (không đổi):**

```
config_definition   (migration 0009, chỉ thêm, không sửa / xóa)
  kind = 'CRITERIA_SET', def_key, version, definition_json, sha256, author, change_reason, created_at
  → definition_json chứa cả bộ tiêu chí, nhắc phép bằng mã ("op": "GTE", "op": "ADD")
```

**Phép toán là ba enum Rust** trong `crates/audit-core` (đúng một nơi định nghĩa):

```rust
enum CompareOp { Eq, Ne, Gt, Gte, Lt, Lte, Between }                  // §6.1
enum ArithOp   { Add, Sub, Mul, Div, Abs }                             // §6.2; Div mang Rounding bên cạnh trong biểu thức
enum PresenceOp { HasValue, IsEmpty }                                  // có giá trị / trống
enum TextOp    { TextEq, TextNe, StartsWith, EndsWith, Contains,
                 NotContains, InList, ContainsKeyword, Matches }       // §5.1
enum Rounding  { None, Down { scale: u8 }, Up { scale: u8 } }          // §6.2.1
```

- Mỗi giá trị enum mang sẵn: ký hiệu, tên tiếng Việt, số toán hạng, kiểu dùng được, ô trống mặc định (§5.3). Tất cả viết ngay cạnh enum, có test để không giá trị nào thiếu thông tin.
- Lưu trong JSON bằng mã chữ in hoa (`"GTE"`, `"ADD"`), như các phép thử hiện nay. Đọc JSON có mã lạ → báo lỗi khi lưu / khi chạy, không bỏ qua.
- IPC `list_operators` trả danh sách sinh từ enum, để giao diện không viết lại danh sách.
- Thêm phép mới = thêm giá trị enum + test + phiên bản app mới. Bỏ một phép: chỉ đánh dấu "không chọn được cho bộ mới"; bộ đã lưu vẫn chạy để chạy lại cho cùng kết quả.
- Không tạo bảng `operator_catalog`, không migration 0013: chỉ có vài phép, và enum vẫn bảo đảm người dùng hay cấu hình không thêm được phép có hành vi tùy ý (`AGENTS.md` §5).

Kết quả lần chạy không đổi chỗ lưu: `record_outcome`, `criterion_result`, `audit_finding`. Mỗi ô của bảng là một tiêu chí, nên `criterion_result` biết ô nào Đúng / Sai.

## 7. Bộ đã lưu và tương thích

- Bộ `PREFIX_TABLE` (WF-105) đã lưu: vẫn đọc và chạy như cũ, SHA-256 không đổi. Mở trong modal thì hiện dưới dạng bảng chung: ưu tiên 10, 20…, phép `bắt đầu`, ô `≠ 0` / `= 0`. Lưu lại → phiên bản mới kiểu `DECISION_TABLE`. Các lần chạy cũ giữ nguyên (đã duyệt: §8 bản đầu, câu 4).
- Bộ `EXPRESSION` / `CLASSIFY` / `RULES` và các phép thử cũ: không đổi, SHA-256 không đổi.

## 8. Cần chủ dự án quyết định

1. **Ưu tiên**: số 1–999, nhỏ hơn xét trước, không được trùng; app đề xuất 10, 20, 30…. Đồng ý?
2. **Phép khớp chữ** như §5.1 (bắt đầu / kết thúc / chứa / mẫu `*` `?` …), mặc định không phân biệt hoa thường. Đồng ý?
3. ~~Bảng `operator_catalog`~~ → **enum trong mã**, không migration (chủ dự án 08/12/2026, §6.4).
4. **Phép chia**: người dùng chọn Không làm tròn / Làm tròn xuống / Làm tròn lên (chủ dự án 08/12/2026, §6.2.1). Số âm (chủ dự án 08/12/2026: **đồng ý, như Excel**): với **số âm** (ví dụ chênh lệch âm), "xuống" = về phía số nhỏ hơn (−3.333,3 → −3.334), "lên" = về phía số lớn hơn (−3.333,3 → −3.333), giống hàm FLOOR / CEILING của Excel. Đồng ý?
5. ~~"Trống tính là 0"~~ → bỏ tùy chọn; ô trống trong phép tính = Không đủ dữ liệu (chủ dự án 08/12/2026, §6.2).

Câu 1 (ưu tiên) và câu 2 (phép khớp chữ): giữ như đề xuất, chủ dự án không đổi (08/12/2026).

## 9. Không làm trong CR này

- Regex đầy đủ.
- Hàm khác ngoài §6.2 (làm tròn riêng, min / max, ngày cộng ngày…).
- Danh mục giá trị dùng chung (`VALUE_LIST`, CR-008 §4.1).
- Bấm Lưu có tạo phiên bản mới hay không (CR-009 phần A).

## 10. Task

| Task | Nội dung | Phụ thuộc | Tiêu chí xong |
|---|---|---|---|
| WF-113 | Lõi: enum `CompareOp`, `ArithOp`, `TextOp`, `Rounding` kèm ký hiệu / tên / kiểu / ô trống mặc định (§6.4); IPC `list_operators` | Duyệt CR-010 | Test: mỗi giá trị enum có đủ thông tin; JSON mã lạ bị từ chối; danh sách IPC đủ phép |
| WF-109 | Lõi: phép khớp chữ §5.1 (`TEXT_EQ`, `TEXT_NE`, `STARTS_WITH`, `ENDS_WITH`, `CONTAINS`, `NOT_CONTAINS`, `MATCHES` với `*` `?` `\`), nhiều giá trị mỗi ô, tùy chọn phân biệt hoa thường; ô trống theo §5.3 | WF-113 | Test lõi: từng phép, nhiều giá trị, ký tự thoát, hoa thường, khoảng trắng, ô trống / không hợp lệ; mẫu dài bị từ chối; thời gian so mẫu bị giới hạn; bộ cũ không đổi SHA-256 |
| WF-114 | Lõi: phép so sánh §6.1 với vế phải là hằng / cột / biểu thức; phép tính §6.2 (số chính xác, kiểu, tràn số, chia 0, ô trống = Không đủ dữ liệu, giới hạn độ sâu); chia theo §6.2.1 (Không làm tròn = phân số chính xác; xuống / lên tới 0–6 chữ số lẻ) | WF-113 | Test lõi: bảng kiểu (tiền × tiền bị từ chối…), tràn số, chia 0, ô trống, so cột với cột, 10.000 ÷ 3 với cả ba cách làm tròn, `a ÷ b = c` so chính xác không làm tròn, số âm, test thuộc tính cho + − (giao hoán, kết hợp với số chính xác) |
| WF-110 | Lõi: `DECISION_TABLE` (§4.1) có ưu tiên, dịch thành `RULES`; cảnh báo dòng bị che (§5.4); `PREFIX_TABLE` cũ đọc / chuyển được (§7); IPC xem trước trả dòng áp dụng | WF-109, WF-114 | Test lõi: viết lại toàn bộ ca `staff_prefix_test.rs` bằng bảng, cho cùng kết quả; ưu tiên; ô "không xét"; nhóm với bất kỳ / mọi dòng; biểu thức trong cột điều kiện; chạy Tệp Excel → Kiểm tra → Lưu rồi đọc lại |
| WF-111 | Giao diện: modal Kiểm tra "Theo luật / Theo bảng"; cột ưu tiên; ô chọn phép đọc từ `list_operators`; ô biểu thức (chọn cột / hằng + phép tính; phép chia có ô chọn Không làm tròn / Làm tròn xuống / Làm tròn lên + "đến"); thay `StaffPrefixTable`; phép mới dùng được trong "Theo luật" | WF-110 | Playwright: tạo bảng DT- / DN-, thêm / bỏ cột và dòng, đổi ưu tiên, trùng ưu tiên bị chặn, cảnh báo dòng bị che, cột biểu thức `Thực thu + Ghi nợ`, mở lại đúng bảng; mở bộ `PREFIX_TABLE` cũ thấy đúng nội dung |
| WF-112 | Tài liệu: `manual-test-WF-111.md` (đường đi bấm tới bảng, cơ chế, danh mục phép, dữ liệu thử); thay `manual-test-WF-105.md` và WF-108 | WF-111 | Chủ dự án mở được bảng theo hướng dẫn và kiểm thử tay trên app desktop |

Thứ tự: WF-113 → (WF-109, WF-114) → WF-110 → WF-111 → WF-112. Theo yêu cầu (07/12/2026), lần này chỉ viết spec / plan / task, chưa code và chưa chạy test.
