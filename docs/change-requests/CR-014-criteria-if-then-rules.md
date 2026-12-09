# CR-014 — Bộ tiêu chí kiểu "Nếu – thì": thay toàn bộ giao diện bộ tiêu chí hiện tại

| Thuộc tính     | Giá trị                                                                                                                                                                                                                                 |
| -------------- | --------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------- |
| Ngày           | 08/12/2026                                                                                                                                                                                                                              |
| Người yêu cầu  | Chủ dự án                                                                                                                                                                                                                               |
| Trạng thái     | `APPROVED` 08/12/2026 cho §3 (theo lời chủ dự án); Q-1…Q-5 ở §7 là đề xuất của agent, làm theo đề xuất nếu chủ dự án không đổi. WF-124…128 đã code (`IN_REVIEW`), WF-129 chưa làm |
| Thay thế       | Giao diện "Theo luật / Theo bảng" của CR-010 (WF-111) và các kiểu cũ trong `CriteriaModal`, `DecisionTableEditor`                                                                                                                       |
| Không thay đổi | `spec.md`, `business-rules.md`, `plan.md`, ADR, golden fixtures; ý nghĩa luật SALE R1–R3 (CR-004 D-6); logic Đúng / Sai / Không xác định; cách ghi kết quả (`record_outcome`, `criterion_result`, `audit_finding`); các lần chạy đã lưu |

## 1. Yêu cầu

Chủ dự án (08/12/2026):

- Giao diện bộ tiêu chí hiện tại khó hiểu: nhiều loại, nhiều dòng, "theo luật", "theo bảng". **Bỏ toàn bộ**, thiết kế lại cho dùng chung (generic), rõ ràng.
- Mục tiêu đầu tiên: dựng lại được **các luật SALE / giảm giá đang có**.
- Một luật là **Nếu – thì**. Thỏa "Nếu" thì **đạt** qua then hoặc Pass qua if next. Muốn thì bật **Ngược lại**: khi "Nếu" sai thì áp dụng điều ngược với "thì".
- Phải có hai hành động **Bắt buộc** và **Cấm**.
- Sửa cùng ngày: phần "thì" là **các tiêu chí tiếp theo**, mỗi tiêu chí chọn **Bắt buộc có**, **Cấm có** hoặc **Tùy chọn** (có hay không đều được).

## 2. Vì sao giao diện cũ rối

- Phải chọn cách kết hợp trước (biểu thức, phân loại, nhiều luật, bảng tiền tố, bảng quyết định), mỗi cách một giao diện riêng.
- Một dòng tiêu chí gom quá nhiều lựa chọn: cột / nhóm cột, phép thử, cách hiểu ô trống, "bất kỳ dòng / mọi dòng", vế phải là cột hay biểu thức.
- Luật viết bằng VÀ / HOẶC / KHÔNG: muốn nói "SALE thì không giảm giá hóa đơn" phải tự viết `KHÔNG(có SALE) HOẶC giảm giá HĐ = 0`.

## 3. Mô hình mới (đã chốt)

### 3.1. Ba phần trên màn hình

| Phần          | Nội dung                                                                                                                        |
| ------------- | ------------------------------------------------------------------------------------------------------------------------------- |
| **Tiêu chí**  | Mỗi tiêu chí là **một điều kiện đúng / sai** trên dữ liệu, có tên tiếng Việt. Xếp vào **nhóm** để dễ nhìn (nhóm chỉ là tiêu đề) |
| **Quy tắc**   | **Nếu** [các điều kiện] **thì** [các tiêu chí tiếp theo, mỗi cái: Bắt buộc / Cấm / Tùy chọn]; có thể bật **Ngược lại**          |
| **Xem trước** | Bảng tình huống tự sinh từ các quy tắc: điều kiện nào đúng / sai thì kết quả ra sao. Không cần tệp                              |

### 3.2. Tiêu chí

- Tên (bắt buộc, ví dụ "Sản phẩm SALE"), nhóm (chữ tự do, ví dụ "Tên hàng").
- Cột **hoặc** nhóm cột của tệp (nhóm cột như hiện có, ví dụ "Giảm giá sản phẩm" = Giảm giá % + Giảm giá).
- Phép thử, chỉ hiện các phép hợp với kiểu cột:

| Kiểu cột  | Phép thử                                       |
| --------- | ---------------------------------------------- |
| Chữ / mã  | chứa từ khóa, bằng, là một trong, bắt đầu bằng |
| Số / tiền | khác 0, bằng 0, lớn hơn, nhỏ hơn, trong khoảng |
| Mọi kiểu  | có giá trị, để trống                           |

- Ô trống / ô lỗi: mặc định **"chưa đủ dữ liệu"** (Không xác định). Đổi được thành đúng / sai, nằm trong phần "Thêm" của tiêu chí, không hiện sẵn.
- **Không còn** trong giao diện mới: so cột với cột, biểu thức số trong tiêu chí. Cần số tính toán thì dùng **cột tính** của tệp (đã có ở khai báo tệp).

### 3.3. Quy tắc

| Phần      | Lựa chọn                                                                                                                                                                                                                                                          |
| --------- | ----------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------- |
| Xét theo  | **Từng dòng**, hoặc **từng nhóm** theo cột nhóm của bộ (ví dụ Mã hóa đơn)                                                                                                                                                                                         |
| Nếu       | 0–3 điều kiện, nối bằng **VÀ**. Mỗi điều kiện: [tiêu chí] **đúng** / **không đúng**. Khi xét theo nhóm, tiêu chí trên cột của dòng chọn thêm **ít nhất 1 dòng** / **mọi dòng**. 0 điều kiện = "**Luôn luôn**"                                                     |
| Thì       | 1–5 **tiêu chí tiếp theo**. Mỗi tiêu chí chọn: **Bắt buộc có** / **Cấm có** / **Tùy chọn** (có hay không đều được, không kiểm). Khi xét theo nhóm, tiêu chí trên cột của dòng chọn thêm "ít nhất 1 dòng / mọi dòng". Mỗi tiêu chí Bắt buộc / Cấm có câu báo riêng |
| Ngược lại | Tắt (mặc định): "Nếu" sai → **đạt**. Bật: "Nếu" sai → đổi hành động từng tiêu chí: Bắt buộc ↔ Cấm, Tùy chọn vẫn Tùy chọn; có câu báo riêng                                                                                                                        |
| Khác      | Tên, mức độ, bật / tắt. Câu báo dùng lời trung tính (`AGENTS.md` §8)                                                                                                                                                                                              |

Muốn "HOẶC" thì viết hai quy tắc. Muốn kiểm tiếp sau một tiêu chí (chuỗi nhiều tầng) thì viết quy tắc khác có "Nếu" là tiêu chí đó (Q-4).

**Tùy chọn để làm gì:** ghi rõ trên màn hình và trong xem trước rằng tiêu chí đó được cân nhắc và **cố ý không ràng buộc** (ví dụ "có SALE thì giảm giá sản phẩm: tùy chọn"). Nó không tạo kết quả không đạt, không cần dữ liệu cột đó.

### 3.4. Cách tính (ba giá trị như hiện tại)

Tính riêng cho từng tiêu chí tiếp theo:

| "Nếu"          | Tiêu chí tiếp theo | Bắt buộc có                 | Cấm có                      | Tùy chọn |
| -------------- | ------------------ | --------------------------- | --------------------------- | -------- |
| Đúng           | Đúng               | Đạt                         | **Không đạt**               | Đạt      |
| Đúng           | Sai                | **Không đạt**               | Đạt                         | Đạt      |
| Đúng           | Không xác định     | Chưa đủ dữ liệu             | Chưa đủ dữ liệu             | Đạt      |
| Sai            | (bất kỳ)           | Đạt (hoặc theo "Ngược lại") | Đạt (hoặc theo "Ngược lại") | Đạt      |
| Không xác định | Đúng               | Chưa đủ dữ liệu             | Chưa đủ dữ liệu             | Đạt      |
| Không xác định | Sai                | Đạt                         | Đạt                         | Đạt      |

Đây đúng là logic VÀ ba giá trị đang có: "Cấm" = không đạt khi `Nếu VÀ tiêu chí`; "Bắt buộc" = không đạt khi `Nếu VÀ KHÔNG tiêu chí`; "Tùy chọn" không sinh biểu thức nào. Lõi dịch quy tắc mới sang biểu thức đang có, **không viết lại bộ máy đánh giá**.

- Một bản ghi có nhiều quy tắc không đạt → **một** kết quả, mức độ cao nhất (như WF-091).
- Kết quả giữ đúng mức của quy tắc: quy tắc theo dòng báo theo dòng, theo nhóm báo theo đơn (như hai bộ R1/R3 và R2 hiện nay).
- "Chưa đủ dữ liệu" có mức độ và câu báo chung của bộ (như hiện tại).

### 3.5. Luật SALE hiện tại viết theo cách mới

Tiêu chí:

| Nhóm     | Tiêu chí             | Cột                          | Phép thử          |
| -------- | -------------------- | ---------------------------- | ----------------- |
| Tên hàng | Sản phẩm SALE        | Tên hàng                     | chứa từ khóa SALE |
| Giảm giá | Có giảm giá sản phẩm | nhóm cột "Giảm giá sản phẩm" | có giá trị (≠ 0)  |
| Giảm giá | Có giảm giá hóa đơn  | Giảm giá hóa đơn             | khác 0            |

Quy tắc (bộ có cột nhóm = Mã hóa đơn):

|     | Xét theo  | Nếu                                                       | Thì                                                                               |
| --- | --------- | --------------------------------------------------------- | --------------------------------------------------------------------------------- |
| R1  | Từng dòng | Sản phẩm SALE đúng                                        | Có giảm giá sản phẩm: **Cấm**                                                     |
| R2  | Từng nhóm | Sản phẩm SALE đúng ở **ít nhất 1 dòng**                   | Có giảm giá sản phẩm (ít nhất 1 dòng): **Tùy chọn**; Có giảm giá hóa đơn: **Cấm** |
| R3  | Từng dòng | Sản phẩm SALE **không đúng** VÀ Có giảm giá sản phẩm đúng | Có giảm giá hóa đơn: **Cấm**                                                      |

R2 "Tùy chọn" ghi đúng ý: đơn có SALE vẫn được giảm giá sản phẩm (trên dòng không SALE; dòng SALE thì R1 bắt). Nó không đổi kết quả so với hiện nay.

Không quy tắc nào bật "Ngược lại": đơn không có SALE thì R2 **đạt**. R1, R3 vẫn xét như hiện nay.

**Chỗ lệch với bảng 6 tình huống trong đề xuất (08/12/2026)** — giữ R1–R3 đã duyệt cho đến khi chủ dự án nói khác (Q-3):

| Tình huống trong đề xuất                      | Đề xuất ghi          | Theo R1–R3 (CR-004 D-6)                                                                        |
| --------------------------------------------- | -------------------- | ---------------------------------------------------------------------------------------------- |
| 1. Không SALE, có giảm giá SP, có giảm giá HĐ | Kiểm tra bình thường | **Không đạt** R3 (giảm giá hai lần) trên dòng có giảm giá SP                                   |
| 3. Có SALE, có giảm giá SP, không giảm giá HĐ | Hợp lệ               | Đạt nếu giảm giá nằm ở sản phẩm **không** SALE; **không đạt** R1 nếu nằm ở chính sản phẩm SALE |
| 2, 4, 5, 6                                    |                      | Khớp                                                                                           |

Bảng của đề xuất xét theo cả đơn nên không phân biệt dòng nào có giảm giá; R1, R3 xét theo từng dòng.

### 3.6. Lưu trữ

- Kiểu kết hợp mới `CONDITIONAL` trong JSON bộ tiêu chí (cạnh các kiểu cũ). Bộ tiêu chí thêm "cột nhóm" (tùy chọn); tiêu chí thêm `label` (tên) và `section` (nhóm hiển thị). Không có bảng CSDL mới.
- Giới hạn (`AGENTS.md` §5): tối đa 30 tiêu chí, 20 quy tắc, 3 điều kiện và 5 tiêu chí tiếp theo mỗi quy tắc.
- Kiểm tra lúc lưu, có mã lỗi ổn định: tiêu chí chưa dùng (cảnh báo, không chặn), quy tắc trỏ tới tiêu chí không có, "theo nhóm" mà bộ chưa có cột nhóm, tên trùng.

### 3.7. Không xác định thì dừng và báo chỗ lỗi (chủ dự án chốt 08/12/2026)

Chỉ áp dụng cho bộ `CONDITIONAL`. Bộ kiểu cũ giữ "Chưa đủ dữ liệu" như đã duyệt.

- Khi kết quả của một dòng hoặc một nhóm ra "không xác định", **cả lần chạy dừng**: bộ tiêu chí không cho kết quả nào. Lần chạy báo **mọi** chỗ gây ra, để sửa một lần rồi chạy lại.
- Ô hỏng mà không làm kết quả thành "không xác định" thì không chặn. Ví dụ: tên hàng trống nhưng không có giảm giá, R1 vẫn chắc chắn đạt.
- Ô trống vẫn theo cài đặt của từng tiêu chí ("trống thì coi là sai / đúng"). Chỉ dừng khi tiêu chí đặt "trống thì không xác định".
- Mỗi chỗ ghi: dòng, cột (chữ cột và tên cột), tiêu chí, quy tắc, nhóm nếu xét theo nhóm, và lý do. Không ghi giá trị ô.

| Mã                              | Lý do                                                                        |
| ------------------------------- | ---------------------------------------------------------------------------- |
| `CONDITIONAL_CELL_INVALID`      | Ô sai định dạng (kèm mã lý do của lúc đọc tệp, ví dụ `MONEY_NOT_A_NUMBER`)   |
| `CONDITIONAL_CELL_BLANK`        | Ô trống, tiêu chí đặt "trống thì không xác định"                             |
| `CONDITIONAL_CELL_NOT_FOR_TEST` | Giá trị ô không dùng được cho phép thử của tiêu chí                          |
| `CONDITIONAL_GROUP_KEY_BLANK`   | Quy tắc xét theo nhóm mà dòng không có mã nhóm                               |
| `CONDITIONAL_UNDETERMINED_MORE` | Danh sách dừng ở 100 chỗ; dòng cuối ghi còn bao nhiêu chỗ khác               |

- **Xem trước** bộ tiêu chí hiện cả danh sách. Một **bước trong quy trình** gặp chuyện này thì báo mã `CRITERIA_UNDETERMINED` kèm câu hướng dẫn mở "Xem trước". Lý do: lỗi bước hiện chỉ mang mã (WF-FR-004). Hiện cả danh sách trong lịch sử chạy là WF-129.
- Hệ quả: với bộ `CONDITIONAL`, các ô "Nếu" hoặc tiêu chí = Không xác định của §3.4 không bao giờ ra kết quả. Q-5 chỉ còn là chuyện ghi tài liệu cho đúng.

## 4. Bỏ gì

- Giao diện: chọn cách kết hợp, "Theo luật", "Theo bảng" (`DecisionTableEditor`), biểu thức / phân loại / bảng tiền tố, so cột với cột, biểu thức số.
- Lõi **giữ** cách tính các kiểu cũ: các phiên bản bộ tiêu chí cũ đã ghim trong quy trình vẫn chạy và chạy lại đúng như cũ (CR-005 Q-2, `AGENTS.md` §10).

## 5. Task (W17)

| ID     | Việc                                                                                                                                                                       | Nghiệm thu                                                                                                                                                                                 |
| ------ | -------------------------------------------------------------------------------------------------------------------------------------------------------------------------- | ------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------ |
| WF-124 | Lõi: kiểu `CONDITIONAL` (§3.3–3.6): dữ liệu, kiểm tra lúc lưu, dịch sang biểu thức, ghi kết quả theo dòng / theo nhóm trong cùng một bộ                                    | Test Rust: bảng §3.4 đủ ô cả ba hành động; R1–R3 viết theo §3.5 cho **đúng** kết quả từng đơn HD1…HD10 như `criteria_rules_test.rs` hiện nay; "Ngược lại"; "Luôn luôn"; giới hạn và mã lỗi |
| WF-125 | Giao diện mới thay `CriteriaModal` (cả chỗ nhúng trong Cài đặt và Đối soát): ba phần §3.1; xóa `DecisionTableEditor` và phần giao diện cũ. Bộ dạng cũ mở **chỉ xem** (Q-1) | `tsc`; dựng bộ SALE §3.5 trong bản xem trước — **IN_REVIEW** 08/12/2026                                                                                                                                      |
| WF-126 | Xem trước: hàm thuần sinh bảng tình huống từ quy tắc, mỗi tiêu chí tiếp theo một bảng (tối đa 3 điều kiện + 1 tiêu chí = 16 dòng)                                          | vitest: bảng của R1, R2, R3 khớp §3.4 từng ô; có "Tùy chọn", "Ngược lại" và "Luôn luôn"                                                                                                    |
| WF-127 | e2e: thay các test của giao diện cũ (`criteria-rules`, `decision-table`, phần tiêu chí của `column-groups`) bằng test dựng bộ SALE, lưu, mở lại, xem trước                 | Playwright xanh; bỏ `criteria-rules`, `decision-table` (giao diện đã bỏ) — **IN_REVIEW** 08/12/2026, 28/28 test                                                                                                                                    |
| WF-128 | Tài liệu: hướng dẫn thử tay (`docs/testing/`), cập nhật CR-010 "bị thay giao diện bởi CR-014"                                                                              | `docs/testing/manual-test-WF-125.md` — **IN_REVIEW** 08/12/2026                                                                                                                                                                                         |
| WF-129 | Lịch sử chạy hiện danh sách chỗ không xác định của bước dừng (§3.7). Cần đổi hợp đồng lỗi bước của workflow-engine (hiện chỉ có mã); vẫn không ghi giá trị ô | Test: bước dừng lưu và hiện đúng dòng, cột, lý do; nhật ký vẫn không có giá trị ô |

Thứ tự: WF-124 → WF-126 → WF-125 → WF-127 → WF-128; WF-129 làm sau WF-125.

## 6. Ảnh hưởng

- Kế toán: không đổi ý nghĩa R1–R3; luật vẫn là luật do chủ dự án đặt, chờ kế toán xác nhận (G-2).
- Tương thích ngược: dữ liệu cũ không đổi; bộ cũ vẫn chạy. Bộ mới là phiên bản mới của định nghĩa.
- Di chuyển dữ liệu: không.

## 7. Câu hỏi còn lại (đề xuất của agent, làm theo nếu không có ý khác)

| #   | Câu hỏi                                                                                                    | Đề xuất                                                                                                                                                                                          |
| --- | ---------------------------------------------------------------------------------------------------------- | ------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------ |
| Q-1 | Bộ tiêu chí dạng cũ trên màn hình mới?                                                                     | Mở **chỉ xem** (tóm tắt tiêu chí và luật bằng chữ) kèm nút "Tạo bản mới theo cách mới" (sơ đồ trống, giữ tên); vẫn chạy được. Không tự chuyển đổi: dễ sai nghĩa                                  |
| Q-2 | Luật DT- / DN- (CR-008, đang dùng "Theo bảng") có phải dựng lại ngay không?                                | Không trong CR này (ưu tiên SALE). Viết được bằng "Nếu mã nhân viên bắt đầu DT- thì Bắt buộc Thực thu khác 0" và "… thì Cấm Ghi nợ khác 0"; đã kiểm khi làm WF-125: đủ phép (bắt đầu bằng, khác 0) |
| Q-3 | Tình huống 1 và 3 ở §3.5 theo R1–R3 hay theo bảng đề xuất?                                                 | Theo R1–R3 (đã duyệt, có test). Nếu chủ dự án muốn theo bảng đề xuất thì đó là đổi luật D-6: chỉ cần tắt / sửa R1, R3 trong bộ tiêu chí, không cần sửa code                                      |
| Q-4 | "Kiểm tra điều kiện tiếp theo" có cần lồng nhiều tầng trong một quy tắc (Nếu A thì B; nếu B thì C…) không? | Không lồng: một quy tắc một tầng; tầng sau là quy tắc khác có "Nếu" là tiêu chí trước. (Mũi tên nối các quy tắc dùng chung tiêu chí: chưa làm, chỉ là ý tưởng)                          |
| Q-5 | Bảng §3.4, hai dòng "Nếu" = Không xác định: cột Bắt buộc ghi giống cột Cấm, trái với câu công thức ngay dưới bảng ("Bắt buộc = không đạt khi Nếu VÀ KHÔNG tiêu chí"). Theo công thức: Không xác định / Đúng → **Đạt**; Không xác định / Sai → **Chưa đủ dữ liệu** | Theo câu công thức (logic ba giá trị đang có). Lõi WF-124 và bảng xem trước WF-126 đã làm như vậy, để xem trước và chạy thật cho cùng kết quả. Chủ dự án xác nhận thì sửa hai ô của cột Bắt buộc trong §3.4 |

Khoảng trống liên quan: G-2.
