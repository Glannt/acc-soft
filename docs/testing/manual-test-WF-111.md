# Kiểm thử tay — WF-111 (CR-010: bộ tiêu chí "Theo luật / Theo bảng")

**Đã thay** (08/12/2026, WF-128, CR-014) bởi [`manual-test-WF-125.md`](manual-test-WF-125.md). Giao diện "Theo luật / Theo bảng" không còn; bộ đã lưu theo kiểu này mở ra chỉ xem.

Ngày soạn: 08/12/2026 · Task: WF-112 (tài liệu cho WF-109, WF-110, WF-111, WF-113, WF-114) · Đặc tả: `docs/change-requests/CR-010-generic-criteria-decision-table.md`

Tài liệu này **thay** `manual-test-WF-105.md` (bảng mẫu mã nhân viên) và WF-108. Bảng mẫu mã cũ nay là một trường hợp của "Theo bảng".

## 1. Phần đã tự động (không cần làm tay)

Playwright chạy trên **bản xem trước trình duyệt**: dữ liệu mẫu trong bộ nhớ, kết quả xem trước là kết quả giả.

- Lệnh: `npm --prefix apps/desktop run test:e2e`
- Tệp: `apps/desktop/e2e/decision-table.e2e.ts`

| # | Đã kiểm tra tự động |
|---|---|
| A1 | Chọn "Theo bảng" thì phần Tiêu chí / Kết hợp / Luật ẩn và hiện "Bảng kiểm tra". Chưa chọn cột chính, chưa có dòng → chân modal báo lỗi, không lưu được |
| A2 | Thêm 3 cột điều kiện rồi bỏ cột 3 → còn 2 cột. Thêm 3 dòng → ưu tiên tự đề xuất 10, 20, 30 |
| A3 | Nhập bảng DT- / DN- bằng ô chọn của app: phép "≠ khác" / "= bằng", số 0, mức độ |
| A4 | Dòng `dt-hn` (ưu tiên 30) bị dòng `DT-` (10) che → cảnh báo "không bao giờ được dùng", nút Lưu vẫn bấm được |
| A5 | Đổi ưu tiên dòng 3 thành 10 → báo "Dòng 3: ưu tiên 10 trùng với dòng 1.", nút Lưu bị khóa. Đổi thành 5 → hết lỗi và hết cảnh báo |
| A6 | Cột biểu thức:<br>- chọn phép ÷ thì hiện "Không làm tròn / Làm tròn xuống / Làm tròn lên" và "đến … chữ số lẻ"; đổi sang + thì ô làm tròn ẩn;<br>- `Thực thu + Ghi nợ` so với cột Tổng tiền hàng;<br>- ô của cột biểu thức chỉ có phép so sánh |
| A7 | Bỏ một dòng, các dòng còn lại giữ nguyên |
| A8 | Xem kết quả có cột "Luật r1", "Luật chua_xac_dinh" |
| A9 | Lưu; mở lại đúng bảng: ưu tiên, giá trị, loại cột biểu thức, cột so sánh, ô "không xét" |
| A10 | Bộ WF-105 cũ (kiểu `PREFIX_TABLE`) mở thành bảng:<br>- ưu tiên 10, 20;<br>- phép "bắt đầu bằng" ở cột chính;<br>- ô "có giá trị" và "= 0";<br>- câu kết quả giữ như cũ |
| A11 | "Theo luật" dùng được phép mới: "khớp mẫu (* và ?)" với "Phân biệt hoa thường"; lưu, mở lại vẫn đúng |

Lõi (Rust) có test:

| Tệp test | Số test | Phần kiểm tra |
|---|---|---|
| `crates/audit-core/tests/decision_table_test.rs` | 10 | bảng chuyển từ bộ cũ cho cùng kết quả; ưu tiên; ô trống; cột biểu thức; theo nhóm; mọi mã lỗi; cảnh báo dòng bị che |
| `text_match_test.rs` | 10 | phép khớp chữ |
| `compare_test.rs` | 10 | so sánh và phép tính |
| `operators_test.rs` | 5 | danh mục phép |
| `apps/desktop/src-tauri/src/smoke_tests.rs` | — | `an_old_prefix_table_opens_as_a_decision_table` |

Vitest: `apps/desktop/src/lib/decisionTable.test.ts`.

## 2. Cơ chế (để đối chiếu khi kiểm thử)

**Không có gì đặt cứng theo DT- / DN-.** Bảng là cấu hình của người dùng, lưu dạng JSON trong bộ tiêu chí (`combination.kind = DECISION_TABLE`). Mỗi lần lưu là một phiên bản mới. Lõi dịch bảng thành các luật thường, nên kết quả ghi giống mọi bộ tiêu chí khác.

### 2.1 Một bản ghi được xét thế nào

Bản ghi là một dòng, hoặc một nhóm nếu chọn "Theo nhóm".

1. Xét các dòng của bảng theo **ưu tiên tăng dần** (số nhỏ trước). Dòng đầu tiên có ô **cột chính** đúng là dòng áp dụng.
   - Ô cột chính không hợp lệ → "Không đủ dữ liệu", dừng.
   - Ô cột chính trống → không khớp dòng nào (trừ khi phép là "trống").
2. Có dòng áp dụng thì xét các ô điều kiện của dòng đó (ô "— không xét —" bỏ qua):
   - mọi ô đúng → **Đạt** (không ghi kết quả);
   - có ô sai → **Không đạt**, với câu kết quả và mức độ của dòng;
   - không ô nào sai nhưng có ô không xác định → **Không đủ dữ liệu**.
3. Không dòng nào áp dụng:
   - "Chưa xác định loại" nếu bật ô "Bản ghi không khớp dòng nào → báo…" (mặc định bật, mức Thông tin);
   - tắt ô đó thì không ghi gì.
4. Dòng không có ô điều kiện nào chỉ để **phân loại**: bản ghi khớp dòng đó thì không bao giờ có kết quả.

### 2.2 Ô trống

Cột "Ô trống" của mỗi cột điều kiện để "theo phép" thì:

| Phép | Ô trống |
|---|---|
| `≠ 0`, "có giá trị" | Sai |
| "trống" | Đúng |
| mọi phép khác (so số, phép tính, khớp chữ) | Không xác định |

- Đổi được cho từng cột: chưa biết / tính là sai / tính là đúng.
- Ô không hợp lệ luôn Không xác định.
- Trong phép tính, ô trống **không** được coi là 0.

### 2.3 Cảnh báo dòng bị che

App chỉ cảnh báo khi **chắc chắn** một dòng không bao giờ được dùng. Ví dụ:

- dòng trên `bắt đầu DT-`, dòng dưới `bắt đầu DT-HN`;
- dòng trên là `mẫu *`.

Trường hợp không chắc thì không cảnh báo. Ví dụ `bắt đầu DT-` và `kết thúc -HN` cùng khớp `DT-01-HN`: ưu tiên quyết định. Cảnh báo không chặn lưu.

### 2.4 Danh mục phép (đọc từ app, `list_operators`)

| Nhóm | Phép trên ô chọn | Dùng cho |
|---|---|---|
| So sánh | `= bằng`, `≠ khác`, `> lớn hơn`, `≥ lớn hơn hoặc bằng`, `< nhỏ hơn`, `≤ nhỏ hơn hoặc bằng`, `[a, b] trong khoảng (gồm hai đầu)` | Cột tiền / số lượng / phần trăm; ngày chỉ so với một cột ngày khác. "So với": số nhập tay hoặc một cột |
| Khớp chữ | bằng, khác, bắt đầu bằng, kết thúc bằng, có chứa, không chứa, là một trong, chứa từ khóa (nguyên từ), khớp mẫu (* và ?) | Cột chữ / mã. Nhiều giá trị cách nhau bằng dấu phẩy: đúng khi khớp **ít nhất một**; riêng "khác" và "không chứa" đúng khi không khớp giá trị nào. Mặc định không phân biệt hoa thường, bỏ khoảng trắng hai đầu |
| Có / trống | có giá trị, trống | Mọi cột |
| Phép tính (cột biểu thức) | `+ − × ÷` | Cột số với cột số hoặc một số |

Phép ÷ có lựa chọn kết quả:

- **Không làm tròn**: giữ phân số chính xác.
- **Làm tròn xuống** / **Làm tròn lên**: chọn "đến" số nguyên hoặc 1–6 chữ số lẻ.
  - Số âm làm tròn như FLOOR / CEILING của Excel: −3.333,3 xuống → −3.334, lên → −3.333.
  - Chia cho 0 → Không xác định.

Khớp mẫu:

- `*` là mọi chuỗi, `?` là đúng một ký tự.
- Gõ `\*`, `\?`, `\\` để được ký tự thật.
- Ví dụ: `DT-??-*` khớp `DT-01-HN`, không khớp `DT-1-HN`.

Bộ tiêu chí đã lưu bằng phép cũ ("lớn hơn", "bắt đầu bằng (cũ)"…) vẫn hiện đúng phép đó khi mở lại. Lưu lại thì giữ nguyên phép cũ.

### 2.5 Bộ "Kiểm tra theo mã nhân viên" (WF-105) đã lưu

- Mở ra thành bảng:
  - mỗi mẫu là một dòng, ưu tiên 10, 20…, phép "bắt đầu bằng";
  - cột "phải khác 0" thành ô "có giá trị", cột "phải bằng 0" thành ô "= 0";
  - câu kết quả và mức độ giữ như cũ.
- Kết quả chạy giống hệt bản cũ (test `a_prefix_table_opens_as_a_table_with_the_same_results`).
- Lưu lại thì thành phiên bản mới dạng bảng. Lần chạy cũ không đổi.
- Nếu không mở và lưu lại, bộ cũ vẫn chạy như trước.

## 3. Đường đi bấm tới bảng

Cách 1, trong quy trình:

1. Tab **Quy trình** → chọn quy trình → **Sửa**.
2. Bấm bước **Kiểm tra** trên sơ đồ. Bước này phải được nối với đúng một **Tệp Excel** đã khai báo cột, hoặc một bước **Đối soát** đã cấu hình.
3. Ở khung bên phải, bấm **Bộ tiêu chí…**.
4. Mục **Cách kiểm tra** → **Theo bảng**.

Cách 2, ngoài quy trình:

1. Góc trên phải → **Người dùng cục bộ** → **Cài đặt** → **Bộ tiêu chí kiểm tra**.
2. Chọn **Tệp Excel** (khai báo cột) → mục **Cách kiểm tra** → **Theo bảng**.

Bộ tạo ở Cách 2 chưa gắn vào bước nào. Muốn chạy, mở Cách 1 rồi chọn bộ đó ở ô **Bộ tiêu chí**.

## 4. Dữ liệu thử

Chuẩn bị:

- Mở app desktop: `npm --prefix apps/desktop run tauri dev`.
- Có tệp **BAO CAO CUOI NGAY 3.12.26.xls** và khai báo cột "Báo cáo cuối ngày" (đọc kiểu Báo cáo cuối ngày KiotViet).
- Có quy trình: Bấm chạy → Tệp Excel (báo cáo cuối ngày) → Kiểm tra → Gộp kết quả → Lưu lần đối soát.

Dữ liệu 3.12 **chưa có mã DT- / DN-** ở cột Nhân viên. Vì vậy dùng **một bản sao** đã sửa tay; **không sửa tệp gốc**.

1. Mở tệp trong Excel → Lưu thành `BAO CAO 3.12 - THU BANG.xlsx`.
2. Chọn 6 dòng hóa đơn (mã bắt đầu bằng HD).
3. Ghi lại **số dòng Excel** của từng dòng, rồi sửa như bảng dưới. Cột Thực thu là U, Ghi nợ là V, như ở `manual-test-WF-105.md`; nếu khai báo cột của bạn khác thì theo tên cột.

| Dòng sửa | Nhân viên (cột D) | Thực thu | Ghi nợ | Dùng ở bước |
|---|---|---|---|---|
| D1 | `DT-01` | 0 | 100000 | M5: Đạt |
| D2 | `DT-02` | 50000 | 100000 | M5: Không đạt (dòng DT-) |
| D3 | `dn-03` (chữ thường) | 100000 | 0 | M5: Đạt |
| D4 | `DN-04` | 0 | 0 | M5: Không đạt (dòng DN-) |
| D5 | `DT-HN-05` | 100000 | 0 | M7: ưu tiên |
| D6 | `DN-06` | 100000 | 0 | M9: phép chia |

**Chưa có con số nào được duyệt cho mẫu 3.12.**

- Cột "Mong đợi" dưới đây là kết quả của **cấu hình bạn nhập** trên các dòng đã sửa, không phải quy tắc kế toán.
- Ô "ghi lại số" là để ghi, không để so với một số đúng.

## 5. Phần cần làm tay

| # | Việc làm (todo) | Đầu vào | Mong đợi | Kết quả |
|---|---|---|---|---|
| M1 | Mở chế độ bảng | Đường đi bấm §3 → **Theo bảng** | Hiện:<br>- "Bảng kiểm tra";<br>- ô **Cột chính**;<br>- nút "+ Thêm cột điều kiện", "+ Thêm dòng";<br>- ô "Bản ghi không khớp dòng nào → báo 'Chưa xác định loại'" (bật, Thông tin).<br>Phần Tiêu chí / Kết hợp / Luật ẩn. Chân modal báo "Chọn cột chính." | ☐ Đạt ☐ Không |
| M2 | Nhập bảng DT- / DN- | - Tên bộ: "Loại đơn theo bảng".<br>- Cột chính = Nhân viên.<br>- Cột điều kiện 1 = Ghi nợ, cột 2 = Thực thu.<br>- Thêm 2 dòng:<br>  - dòng 1: ưu tiên 10, tên "Đơn ghi nợ", cột chính "bắt đầu bằng" `DT-`, Ghi nợ "≠ khác" 0, Thực thu "= bằng" 0, Cảnh báo;<br>  - dòng 2: ưu tiên 20, "Đơn thu ngay", `DN-`, Thực thu ≠ 0, Ghi nợ = 0, Lỗi.<br>- Câu kết quả: để mặc định hoặc gõ câu trung tính | Ưu tiên tự đề xuất 10, 20. Chân modal ghi "Mỗi lần lưu là một phiên bản mới." | ☐ Đạt ☐ Không |
| M3 | Chặn sai | Lần lượt thử, mỗi lần xong thì sửa lại:<br>a) ưu tiên dòng 2 = 10;<br>b) ưu tiên = 1000;<br>c) câu kết quả có chữ "gian lận";<br>d) ô Ghi nợ "≠ khác" gõ `1.5` | Chân modal báo lỗi tương ứng, nút **Lưu phiên bản mới** bị khóa:<br>a) "ưu tiên 10 trùng với dòng 1";<br>b) "ưu tiên là số 1–999";<br>c) "câu thông báo cần trung tính";<br>d) "số tiền là số nguyên đồng".<br>Sửa lại thì hết báo | ☐ Đạt ☐ Không |
| M4 | Xem trước trên tệp gốc | Chọn tệp mẫu **BAO CAO CUOI NGAY 3.12.26.xls** → **Xem kết quả** | Mọi dòng là "Chưa xác định loại" mức Thông tin (dữ liệu chưa có mã). Ghi lại số dòng. Bỏ chọn ô "Bản ghi không khớp…" → Xem kết quả → mọi dòng "Không báo". Bật lại | ☐ Đạt ☐ Không · Số dòng: ___ |
| M5 | Xem trước trên bản sao | Chọn `BAO CAO 3.12 - THU BANG.xlsx` → Xem kết quả | - D1, D3: không báo (D3 chữ thường vẫn khớp).<br>- D2: Cảnh báo, câu của dòng "Đơn ghi nợ".<br>- D4: Lỗi, câu của dòng "Đơn thu ngay".<br>- D5 (`DT-HN-05`): khớp dòng `DT-`; Ghi nợ = 0 và Thực thu ≠ 0 nên **Không đạt**, Cảnh báo. Ghi lại thực tế.<br>- Các dòng khác: "Chưa xác định loại" | ☐ Đạt ☐ Không · D5: ___ |
| M6 | Ô trống | Trên bản sao:<br>- xóa trắng ô Thực thu của D1;<br>- xóa trắng ô Thực thu của D3;<br>- lưu tệp → Xem kết quả | - D1 ("= 0" trống) → **Không đủ dữ liệu**.<br>- D3 ("≠ 0" trống) → **Không đạt**, Lỗi.<br>Sau đó gõ lại số cũ cho D1, D3 | ☐ Đạt ☐ Không |
| M7 | Ưu tiên và cảnh báo dòng bị che | **+ Thêm dòng** (đề xuất ưu tiên 30):<br>- tên "Đơn ghi nợ Hà Nội";<br>- cột chính "bắt đầu bằng" `DT-HN`;<br>- Ghi nợ "— không xét —";<br>- Thực thu "≠ khác" 0;<br>- Thông tin | Hiện khung "Cảnh báo (vẫn lưu được)": dòng "Đơn ghi nợ Hà Nội" không bao giờ được dùng vì dòng "Đơn ghi nợ" (ưu tiên 10) luôn khớp trước. Đổi ưu tiên dòng mới thành **5** → cảnh báo mất. Xem kết quả: D5 nay **Đạt** (áp dụng dòng DT-HN, chỉ xét Thực thu ≠ 0) | ☐ Đạt ☐ Không |
| M8 | Cột biểu thức (cộng) | **+ Thêm cột điều kiện**:<br>- Loại = "Biểu thức số";<br>- Cột = Thực thu, Phép tính = +, Vế phải = Ghi nợ.<br>Ở dòng "Đơn thu ngay", ô `Thực thu + Ghi nợ`:<br>- phép "= bằng";<br>- So với = cột tổng của đơn (ví dụ Tổng tiền hàng, hoặc cột tổng tiền khách trả theo khai báo của bạn).<br>Xem kết quả | Ô cột biểu thức chỉ có phép so sánh, không có "có giá trị" / khớp chữ. Kết quả các dòng DN-: ghi lại (chưa có số duyệt) | ☐ Đạt ☐ Không · Ghi chú: ___ |
| M9 | Phép chia và làm tròn | Đổi cột biểu thức thành Thực thu **÷** số `3`:<br>- "Làm tròn xuống", đến "số nguyên".<br>Ở dòng "Đơn thu ngay", ô biểu thức "= bằng" số `33333`.<br>Xem kết quả cho D6 (Thực thu 100000). Rồi đổi sang "Làm tròn lên" | - Làm tròn xuống: 100000 ÷ 3 → 33333 → D6 **Đạt**.<br>- Làm tròn lên: → 33334 → D6 **Không đạt**.<br>- "Không làm tròn": 33333,33… ≠ 33333 → **Không đạt**.<br>Đặt lại như M8 hoặc bỏ cột này (**Bỏ cột điều kiện 3**) trước khi lưu | ☐ Đạt ☐ Không |
| M10 | Lưu, mở lại, chạy | **Lưu phiên bản mới** → đóng → mở lại **Bộ tiêu chí…** (Cách 1) → chọn "Loại đơn theo bảng · vN" → ghim vào bước Kiểm tra → **Lưu** quy trình → **Chạy vN…** với bản sao, ngày 03/12/2026 | - Mở lại vẫn ở "Theo bảng", đủ dòng, cột, ưu tiên, ô "không xét".<br>- Chạy xong, lần chạy có kết quả như M5–M7 (D2, D4 Không đạt).<br>- Ghi lại số | ☐ Đạt ☐ Không · Lỗi: ___ · Cảnh báo: ___ · Thông tin: ___ |
| M11 | Nguồn đúng dòng | Mở kết quả của D2 | Nguồn:<br>- tên tệp bản sao, sheet, đúng số dòng Excel đã ghi;<br>- câu trung tính;<br>- không chứa giá trị ô (tên nhân viên, số tiền) | ☐ Đạt ☐ Không |
| M12 | Bộ WF-105 cũ (nếu đã từng lưu) | Mở một bộ "Kiểm tra theo mã nhân viên" đã lưu trước 08/12/2026. Xem kết quả trên cùng bản sao | - Hiện dạng "Theo bảng": ưu tiên 10, 20…, "bắt đầu bằng", ô "có giá trị" / "= 0", câu và mức độ như cũ.<br>- Kết quả giống lần chạy cũ với bộ đó.<br>- Không lưu thì phiên bản cũ không đổi.<br>Không có bộ cũ → ghi "Không có" | ☐ Đạt ☐ Không ☐ Không có |
| M13 | Phép mới trong "Theo luật" | Bộ mới → **Theo luật** → **Thêm tiêu chí**:<br>- c1 = Nhân viên, "khớp mẫu (* và ?)" `DT-??*`;<br>- biểu thức `KHÔNG c1`;<br>- câu "Mã nhân viên không theo mẫu — cần kiểm tra".<br>Xem kết quả trên bản sao | - D1 (`DT-01`), D2 không báo.<br>- D5 (`DT-HN-05`) không báo (`??` = `HN`).<br>- `dn-03`, `DN-04`, D6 và mọi dòng có Nhân viên không theo mẫu đều có kết quả.<br>- Bật "Phân biệt hoa thường" → không đổi gì với các dòng DT- chữ hoa | ☐ Đạt ☐ Không |
| M14 | Bộ khác không đổi | Chạy một quy trình có bộ tiêu chí "Theo luật" tạo trước CR-010 | Kết quả như trước khi cập nhật. Mở bộ đó: phép cũ (ví dụ "lớn hơn") vẫn hiện đúng | ☐ Đạt ☐ Không |

**Khi báo lỗi:**

- Chụp màn hình.
- Ghi số bước (M1…), phiên bản quy trình, phiên bản bộ tiêu chí và thao tác cuối.
- **Không** gửi tệp Excel thật.
- Che tên nhân viên / khách hàng trong ảnh chụp.
