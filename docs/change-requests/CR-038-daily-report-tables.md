# CR-038 — Báo cáo cuối ngày ra nhiều bảng; bước chọn bảng để làm

| Thuộc tính        | Giá trị                                                                                                  |
| ----------------- | -------------------------------------------------------------------------------------------------------- |
| Trạng thái        | `APPROVED` 15/12/2026 — chủ dự án duyệt theo đề xuất; Q-38.1 đổi thành "người dùng tự gom bảng" (§3.1); Q-38.4 vẫn mở (thêm mẫu khi có) |
| Yêu cầu           | Chủ dự án, 15/12/2026, trên tệp `BAO CAO CUOI NGAY 3.12.26.xls`                                          |
| Sửa đổi nếu duyệt | `spec.md` §5.3 (WF-FR-016), §5.4, §5.5, §5.6; `plan.md` §4.1, §4.2; `docs/workflow/workflow.schema.json` |
| Không thay đổi    | `business-rules.md`, công thức tiền, ADR, golden fixtures                                                |

## 1. Yêu cầu

Chủ dự án (15/12/2026):

- Báo cáo cuối ngày tách thành nhiều bảng:
  - bảng chính là danh sách chứng từ;
  - bảng tổng theo phương thức thanh toán;
  - bảng tổng toàn bộ (dòng 12);
  - tổng theo phương thức của phần trả hàng (dòng 324…336) là bảng riêng.
- Các bước Kiểm tra, Tính tổng, Đối soát (và Lọc bảng, Gom nhóm) được **chọn bảng** khi tệp có nhiều bảng.
- Chọn được bảng và cột cần dùng.
- Chọn "Báo cáo cuối ngày KiotViet" cũng phải có giao diện cột đầy đủ như khai báo cột thường.

## 2. Hiện trạng

- `import-engine/src/daily_preset.rs` chỉ trả **một** bảng, gồm các dòng chứng từ `HD…`, `TH…`, `CHHD…`.
- Dòng tổng phần và dòng nhóm thanh toán bị loại khỏi bảng. Chúng chỉ còn trong ghi chú, không có số:
  - tổng phần: `ROW_EXCLUDED_SECTION_TOTAL`;
  - nhóm thanh toán: `PaymentGroup`.
- Hộp khai báo cột ở chế độ preset chỉ có một câu mô tả và bộ lọc dòng, không có danh sách cột.
- Bước Tệp Excel có một cổng ra `SOURCE_TABLE`, chở đúng một bảng.

Cấu trúc tệp 3.12.26 (số dòng Excel, không ghi giá trị ô):

| Dòng             | Loại                                                    | Ô có dữ liệu |
| ---------------- | ------------------------------------------------------- | ------------ |
| 12               | Tổng phần Hóa đơn ("Hóa đơn: N")                        | 10           |
| 14, 77, 248, 251 | Tổng theo phương thức (Khác, TM, CK, Ví) — phần Hóa đơn | 11           |
| 249, 252         | Tổng tài khoản con dưới CK / Ví — phần Hóa đơn          | 11           |
| 15               | Tiêu đề chỉ có nhãn (Khác)                              | 1            |
| 16…323           | Chứng từ                                                | —            |
| 324              | Tổng phần Trả hàng ("Trả hàng: N")                      | 10           |
| 326, 332, 336    | Tổng theo phương thức — phần Trả hàng                   | 11           |
| 337              | Tổng tài khoản con — phần Trả hàng                      | 11           |
| 327              | Tiêu đề chỉ có nhãn                                     | 1            |

Nhãn dòng tài khoản con chứa **tên ngân hàng và số tài khoản**: không ghi vào log, tài liệu, fixture hay ảnh chụp (AGENTS §6.3).

## 3. Đề xuất

### 3.0 Hai mẫu báo cáo, nhận tự động

Chủ dự án (15/12/2026) đưa hai mẫu thật trong `samples/local/`. Thiết kế phải chạy được cả hai, và thêm mẫu mới mà không phải sửa luồng đọc.

| Mẫu | Ô tiêu đề cột mã | Tiêu đề | Cột có | Nhóm thanh toán, phần trả hàng |
|---|---|---|---|---|
| `KV_EOD_DOCUMENT_CODE` (tệp 3.12.26, sheet `EndOfDayDocumentLC`) | "Mã chứng từ" | 2 dòng, ô gộp, số liệu lệch cột so với tiêu đề | đủ 15 trường | Có |
| `KV_EOD_TRANSACTION_CODE` (`EndOfDayDocument(1).xls`) | "Mã giao dịch" | 1 dòng, số liệu thẳng cột | Thời gian, SL, Doanh thu, Thu khác, VAT, Làm tròn, Phí trả hàng | Không |

- Mỗi mẫu là một **bố cục dữ liệu** trong lõi: nhãn ô tiêu đề cột mã, cột mã, và với mỗi trường thì cột số liệu cùng ô tiêu đề để kiểm.
- Lõi thử lần lượt từng bố cục và dùng bố cục đầu tiên có ô tiêu đề cột mã khớp ("Mã chứng từ" / "Mã giao dịch"). Không khớp bố cục nào thì báo lỗi, không đoán.
- Kết quả đọc ghi bố cục đã dùng. Hộp khai báo và kết quả chạy hiện tên mẫu đó.
- Cột của bảng cố định theo bảng. Trường mà mẫu không có thì ô **trống** (không có giá trị), không phải 0, và hộp khai báo ghi "Mẫu này không có cột này".
- Thêm mẫu mới là thêm một bố cục kèm test, không đổi bảng hay cột.

### 3.1 Preset báo cáo cuối ngày ra nhiều bảng

| Khóa                    | Tên hiển thị                     | Dòng                                                         | Cột                                                                                                                                                   |
| ----------------------- | -------------------------------- | ------------------------------------------------------------ | ----------------------------------------------------------------------------------------------------------------------------------------------------- |
| `documents`             | Chứng từ                         | Dòng chứng từ, như hiện nay | Như hiện nay, kể cả "Nhóm thanh toán" |
| `section_totals`        | Tổng toàn bộ                     | Tổng phần · Hóa đơn (dòng 12) | Cột tổng (dưới đây) |
| `payment_totals`        | Tổng theo phương thức · Hóa đơn  | Phương thức + Tài khoản · Hóa đơn | Cột tổng |
| `return_payment_totals` | Tổng theo phương thức · Trả hàng | Tổng phần + Phương thức + Tài khoản · Trả hàng (dòng 324…337) | Cột tổng |

**Cột tổng** (chung cho mọi bảng tổng, nên gộp hay tách bảng đều được):
- Loại dòng: `SECTION_TOTAL` / `PAYMENT_METHOD` / `PAYMENT_ACCOUNT`.
- Phần: `Hóa đơn` / `Trả hàng`.
- Phương thức: `TM` / `CK` / `Ví` / `Thẻ` / `Khác`. Dòng tài khoản lấy phương thức của dòng phương thức phía trên.
- Nhãn: chữ gốc của ô mã.
- Số chứng từ, Số lượng, và 9 cột tiền như bảng Chứng từ.

**Người dùng tự gom bảng (Q-38.1, chủ dự án 15/12/2026):**
- Mỗi bảng tổng là một tập **nhóm dòng**: (Tổng phần / Phương thức / Tài khoản) × (Hóa đơn / Trả hàng). Hộp khai báo cho tick các nhóm này.
- Bốn bảng ở trên là mặc định. Người dùng có thể gộp, tách, đổi tên, thêm bảng tổng (tối đa 8 bảng), hoặc tắt bảng.
- Một nhóm dòng có thể nằm trong nhiều bảng. Nhóm không nằm trong bảng nào thì các dòng của nó được liệt kê trong ghi chú.
- Muốn bỏ dòng nào khỏi một bảng thì dùng bước Lọc bảng phía sau, theo cột Loại dòng hoặc Phần.

- Phần Hóa đơn bắt đầu từ dòng tổng "Hóa đơn: N". Phần Trả hàng bắt đầu từ dòng "Trả hàng: N". Không đoán phần khi thiếu dòng tổng: dòng đó vào ghi chú với mã `SECTION_UNKNOWN`.
- Tiền đọc nguyên giá trị ô, kiểu Tiền (đồng, số nguyên). Ô sai kiểu là **không hợp lệ**, không thành 0.
- App **không** tự cộng hay so dòng tài khoản con với dòng phương thức, hay bảng Chứng từ với bảng tổng. Việc so là cấu hình của người dùng (Tính tổng, Đối soát, Kiểm tra).
- Dòng tiêu đề chỉ có nhãn (15, 327) không vào bảng nào. Chứng từ bên dưới vẫn nhận "Nhóm thanh toán" như hiện nay (Q-38.2).
- Mỗi dòng của mọi bảng giữ nguồn gốc (tệp, sheet, dòng, cột).

### 3.2 Tệp nhiều bảng và chọn bảng ở bước sau

- Cổng ra của Tệp Excel vẫn là `SOURCE_TABLE`, nhưng chở **một hoặc nhiều bảng có tên**. Khai báo cột thường cho ra một bảng `main` ("Bảng chính").
- Mỗi cổng vào nhận bảng của Lọc bảng, Gom nhóm, Tính tổng (trái / phải), Đối soát (trái / phải) và Kiểm tra có thêm tham số **Bảng**:
  - ô chọn hiện tên các bảng của tệp nối vào;
  - để trống thì dùng bảng đầu tiên (`documents` hoặc `main`), nên sơ đồ cũ chạy như cũ.
- Bước Lọc bảng, Gom nhóm, Tính tổng ra **một** bảng như hiện nay.
- Bảng đã chọn không còn trong tệp (ví dụ người dùng tắt nó, §3.3) thì báo lỗi `TABLE_UNKNOWN` kèm tên bước. Trình sửa báo lỗi này trước khi chạy; lõi báo khi chạy.
- Phương án bị loại: mỗi bảng một cổng ra riêng. Danh mục bước có cổng cố định (ADR-011); cổng thay đổi theo định nghĩa thì validator phải đọc định nghĩa, mà validator hiện không có quyền đó.

### 3.3 Giao diện khai báo cho preset

Chọn "Báo cáo cuối ngày KiotViet" thì hộp khai báo hiện:

- Một thẻ cho mỗi bảng, có công tắc **Dùng** (mặc định bật). Không được tắt hết.
- Trong mỗi thẻ là danh sách cột giống chế độ khai báo cột thường: Tên, Kiểu, Cột Excel, Mã, và ô **Dùng** cho từng cột. Kiểu và cột Excel do preset cố định, chỉ xem.
- Một bảng phải còn ít nhất một cột được dùng.
- "Đọc thử" trên tệp mẫu hiện số dòng của từng bảng và vài dòng đầu của bảng đang mở. Ghi chú vẫn liệt kê các dòng không vào bảng nào.

### 3.4 Kết quả chạy

- Chi tiết bước Tệp Excel có một tab cho mỗi bảng, với số dòng của bảng đó.
- Số vào / ra của bước là tổng dòng của mọi bảng.

### 3.5 Dữ liệu và tương thích

- Định nghĩa `SOURCE_SCHEMA` dạng preset có thêm `tables`: danh sách `{ key, name, enabled, rows: [nhóm dòng], columns: [khóa cột tắt] }`. Bảng `documents` có `rows` cố định.
  - Thiếu `tables` = bốn bảng mặc định, mọi cột đều bật.
  - Phiên bản cũ cho ra bảng `documents` giống hệt hiện nay. Các bảng mới chỉ thêm vào, không ảnh hưởng sơ đồ cũ.
- Tham số `table` của các bước là chữ, không bắt buộc. Schema sơ đồ vẫn `schema_version = 1`.
- Không cần migration. Lần chạy cũ giữ ghi chú `ROW_EXCLUDED_*` như đã lưu.
- Chạy lại lần chạy cũ: bảng `documents` giống như cũ. Các bảng mới có mặt nhưng chưa bước nào dùng.

### 3.6 Danh sách phương thức thanh toán (chủ dự án, 15/12/2026)

- KiotViet in tên phương thức (TM, CK, Ví, Thẻ, Khác…) vào **cột mã** phía trên các chứng từ của phương thức đó, không phải mã chứng từ.
- Chọn "Báo cáo cuối ngày KiotViet" thì người dùng nhập danh sách phương thức trước (mặc định `TM, CK, Ví, Thẻ, Khác`). Lõi quét tệp theo danh sách đó rồi trả ra các bảng; có tệp mẫu thì sửa danh sách là quét lại.
- Khai báo có thêm `payment_methods` (1–20 nhãn, mỗi nhãn 1–40 ký tự, không trùng, không bắt đầu "Hóa đơn" / "Trả hàng"; lỗi `SCHEMA_PAYMENT_METHODS_*`, `SCHEMA_PAYMENT_METHOD_INVALID`). Thiếu = mặc định, nên khai báo cũ giữ nguyên SHA-256 và kết quả.
- Dòng có số liệu mà nhãn không thuộc danh sách, nằm dưới một phương thức, là tài khoản của phương thức đó; chứng từ bên dưới nhận phương thức ấy.

## 4. Ảnh hưởng kế toán / pháp lý

- Không thêm công thức, thuế hay quy tắc làm tròn.
- Việc dòng nào là tổng là **cấu trúc nguồn**, được chủ dự án xác nhận trên tệp 3.12.26. Mẫu báo cáo khác (có Thẻ, nhiều ngân hàng, không có phần Trả hàng) cần thêm tệp mẫu (Q-38.4).
- So tổng chứng từ với tổng phương thức là cấu hình của người dùng, không phải quy tắc đã duyệt (AGENTS §5.1). Dòng tổng của báo cáo chỉ là số **báo cáo liệt kê**, không chứng minh tiền đã nhận.

## 5. Kế hoạch test

- **import-engine:** tệp tổng hợp (không dữ liệu thật), có đủ các trường hợp:
  - 2 phần;
  - dòng phương thức;
  - dòng tài khoản con;
  - dòng tiêu đề chỉ có nhãn;
  - ô tiền sai kiểu.

  Mỗi dòng phải vào đúng bảng, giữ đúng dòng nguồn. Ô sai kiểu thì không hợp lệ.

- **Tương thích:** bảng `documents` của định nghĩa cũ (không có `tables`) phải giống ảnh chụp kết quả hiện tại.
- **audit-core:**
  - tham số `table` trên từng bước;
  - để trống thì dùng bảng đầu;
  - bảng bị tắt thì báo `TABLE_UNKNOWN`.
- **UI (vitest + e2e):**
  - thẻ bảng và cột của preset, bật / tắt;
  - ô chọn Bảng ở các bước;
  - tab bảng trong kết quả chạy.
- Chạy `cargo fmt --check`, clippy `-D warnings`, `cargo test --workspace`, `npm run build`, `npm test`, e2e liên quan.
- Golden: chưa có. Kết quả kỳ vọng trên tệp thật cần kế toán duyệt (G-2).

## 6. Việc

| ID      | Việc                                                                                                              |
| ------- | ----------------------------------------------------------------------------------------------------------------- |
| DRT-001 | `daily_preset.rs`: đọc 4 bảng, giữ nguồn gốc; test                                                                |
| DRT-002 | `SourceTable` nhiều bảng có tên; bước Tệp Excel trả các bảng; cấu hình `tables`                                   |
| DRT-003 | Tham số `table` cho Lọc bảng, Gom nhóm, Tính tổng, Đối soát, Kiểm tra; lỗi `TABLE_UNKNOWN`; catalog + schema JSON |
| DRT-004 | Hộp khai báo preset: thẻ bảng, danh sách cột, bật / tắt, đọc thử từng bảng                                        |
| DRT-005 | Ô chọn Bảng trong hộp cấu hình các bước; nguồn cột theo bảng đã chọn                                              |
| DRT-006 | Kết quả chạy: tab bảng của bước Tệp Excel; mock trình duyệt                                                       |
| DRT-007 | E2e; cập nhật `spec.md`, `plan.md`, `docs/history.md`                                                             |

## 7. Câu hỏi

| ID     | Câu hỏi                                                                                                     | Đề xuất                                                                                  |
| ------ | ----------------------------------------------------------------------------------------------------------- | ---------------------------------------------------------------------------------------- |
| Q-38.1 | Dòng 324 ("Trả hàng: N") vào bảng Tổng toàn bộ cùng dòng 12, phân biệt bằng cột Phần?                       | **Chốt:** Không. Mặc định 324 vào bảng Trả hàng; người dùng tự gom bảng theo nhóm dòng (§3.1) |
| Q-38.2 | Dòng tiêu đề chỉ có nhãn (15, 327) bỏ khỏi bảng, chỉ liệt kê trong ghi chú?                                 | **Chốt:** Có                                                                                       |
| Q-38.3 | Dòng tài khoản con (249, 252, 337) chung bảng với dòng phương thức, cột Cấp phân biệt? Hay tách bảng riêng? | **Chốt:** Chung bảng, cột Loại dòng                                                                      |
| Q-38.4 | Có tệp báo cáo cuối ngày khác (có Thẻ, nhiều ngân hàng, ngày không có trả hàng) để thử?                     | Cần ít nhất 1 tệp                                                                        |
| Q-38.5 | Tệp khai cột thường có nhiều sheet: chọn bảng theo sheet?                                                   | **Chốt:** Ngoài CR này                                                                             |

- Tập trung vào giải quyết cái này trước báo cáo cuối ngày có 2 bản 1 là bản EndOfDayDocument(1) trong samples/local, 1 bản là BAO CAO CUOI NGAY 3.12.26 trong cùng thư mục nên thiết kế cho hợp lý, dynamic cho phần kiotviet này
