# Kiểm thử tay — WF-091 (bộ tiêu chí nhiều luật, luật R1–R3 bằng cấu hình)

Ngày soạn: 07/12/2026 · Task: WF-091 · Thiết kế: CR-004 §4.5 (D-6, P-4)

## Cách dựng R1–R3 (đã chọn khi làm)

- R1, R3 xét **từng dòng** trong một bộ tiêu chí có hai luật (Giảm giá hóa đơn lặp trên mọi dòng của mã nên dùng được ở mức dòng).
- R2 xét **theo nhóm Mã hóa đơn** trong một bộ tiêu chí riêng: "có dòng nào" Tên hàng có từ khóa SALE **VÀ** nhóm "Giảm giá hóa đơn" có giá trị (giá trị của nhóm). Không thêm phép thử mới (CR-004 §4.5, cách thứ hai).
- Một bộ chỉ có một cấp độ (từng dòng hoặc theo nhóm), nên R1–R3 là **hai** bước Kiểm tra. Đơn không đạt = mã có ít nhất một dòng không đạt R1 / R3, hoặc không đạt R2.
- Cấu hình mẫu: `crates/audit-core/tests/fixtures/sale_rules_r1_r3.json` (khóa cột theo khai báo `hdct_theo_don`).

## Phần đã tự động (không cần làm tay)

Lõi Rust (fixture tổng hợp, không dùng dữ liệu thật). Lệnh: `cargo test --workspace`. Tệp: `crates/audit-core/tests/criteria_rules_test.rs`.

| # | Đã kiểm tra tự động |
|---|---|
| A1 | R1, R3 theo dòng: SALE + giảm hóa đơn → đạt; không SALE + giảm dòng + giảm hóa đơn → R3; SALE không giảm → đạt; SALE + Giảm giá % → R1; tên hàng trống + giảm dòng → không đủ dữ liệu; Giảm giá không hợp lệ trên dòng SALE → không đủ dữ liệu (không tính là đạt); WHOLESALE không phải từ SALE; số 0 là không giảm |
| A2 | R2 theo đơn: đơn có dòng SALE + giảm hóa đơn → R2; giảm hóa đơn = 0 → đạt; giảm hóa đơn không hợp lệ → không đủ dữ liệu; một đơn có dòng SALE và dòng không SALE được giảm, có giảm hóa đơn → R2 ở đơn và R3 ở dòng không SALE |
| A3 | Mỗi dòng / đơn không đạt có **một** phát hiện: liệt kê các luật không đạt kèm câu thông báo, mức độ riêng; mức độ của phát hiện = mức nặng nhất; có dòng nguồn. Kết quả `record_outcome` / `criterion_result` cùng `record_ref` với phát hiện |
| A4 | Bộ tiêu chí cũ (một biểu thức) đọc, lưu lại y như cũ (cùng SHA-256), cùng kết quả, phát hiện không có trường luật; viết lại thành một luật cho cùng kết quả |
| A5 | Giới hạn có mã ổn định: 1–20 luật (`RULES_COUNT_INVALID`), biểu thức tối đa 5 tầng (`EXPRESSION_TOO_DEEP`), mã luật (`RULE_ID_INVALID`, `RULE_ID_DUPLICATE`), tên (`RULE_NAME_INVALID`), câu thông báo trống / không trung tính (`RULE_MESSAGE_INVALID`, `RULE_MESSAGE_NOT_NEUTRAL`), tiêu chí chưa khai báo (`EXPRESSION_CRITERION_UNKNOWN`), mức độ "Biểu thức đúng" ở cấp bộ khi đã có luật (`RULES_FULL_MATCH_SEVERITY_UNEXPECTED`) |
| A6 | Chạy tay trên mẫu thật (`cargo test -p audit-core --test criteria_rules_test -- --ignored --nocapture`, chỉ in số đếm): 658 dòng, 301 đơn, 103 dòng SALE, 43 dòng có giảm giá sản phẩm, 0 dòng SALE có giảm giá, 0 dòng vừa giảm dòng vừa giảm hóa đơn, **0 đơn không đạt**, 0 không đủ dữ liệu |

Giao diện: Vitest `apps/desktop/src/lib/criteriaSet.test.ts` (phần "rules"), `apps/desktop/src/components/Select.test.ts`; Playwright trên **bản xem trước trình duyệt** (`npm --prefix apps/desktop run test:e2e`, tệp `apps/desktop/e2e/criteria-rules.e2e.ts`):

| # | Đã kiểm tra tự động |
|---|---|
| A7 | Modal Kiểm tra: "Thêm luật" thêm luật r2 có tên, biểu thức, câu thông báo, mức độ riêng; thiếu tên / câu thông báo không trung tính thì không lưu được; bảng xem trước có cột "Luật r1", "Luật r2"; lưu v1; "Bỏ luật r2" về một luật, lưu v2 |
| A8 | Ô chọn không còn tự đóng ngay khi vừa bấm sau lúc gõ một câu dài vào ô chữ (lỗi cũ của ô chọn) |

## Phần cần làm tay (trên app desktop, dữ liệu thật)

Chuẩn bị: mở app desktop (`npm --prefix apps/desktop run tauri dev`). Có tệp `HOA DON NGAY 3.12.26.xlsx`. Khai báo cột HDCT có nhóm cột như `manual-test-WF-090.md` M1 (Mã hóa đơn là cột nhóm; Tên hàng, Giảm giá %, Giảm giá; Giảm giá hóa đơn là "giá trị của nhóm"; nhóm "Giảm giá sản phẩm" = Giảm giá % + Giảm giá; nhóm "Giảm giá hóa đơn" = Giảm giá hóa đơn). Một quy trình có bước Tệp Excel (HDCT) nối vào **hai** bước Kiểm tra. Số mong đợi lấy từ CR-004 §2.

| # | Việc làm (todo) | Đầu vào | Mong đợi | Kết quả |
|---|---|---|---|---|
| M1 | Tiêu chí cho R1, R3 | Bước Kiểm tra thứ nhất → bảng theo dòng hàng, cấp độ "Từng dòng" → "Thêm tiêu chí" 3 lần, đổi mã thành `sale`, `giam_sp`, `giam_hd`: `sale` = Tên hàng "có từ khóa" SALE; `giam_sp` = "Nhóm cột: Giảm giá sản phẩm" "có giá trị"; `giam_hd` = "Nhóm cột: Giảm giá hóa đơn" "có giá trị" | Không có dòng báo lỗi ở cuối modal về tiêu chí | ☐ Đạt ☐ Không |
| M2 | Luật r1 = R1 | Tên bộ "SALE và giảm giá theo dòng"; Cách kết hợp "Biểu thức"; biểu thức `sale VÀ giam_sp`; câu thông báo "Sản phẩm SALE có giảm giá trên sản phẩm" | Phần Mức độ hiện "Biểu thức đúng" | ☐ Đạt ☐ Không |
| M3 | Luật r2 = R3 | Phần **Luật** → "Thêm luật" → Tên luật "R3 · Giảm giá hai lần"; Biểu thức `KHÔNG sale VÀ giam_sp VÀ giam_hd`; Câu thông báo "Giảm giá hai lần (sản phẩm và hóa đơn)"; Mức độ chọn một mức (ví dụ Cảnh báo) | Có dòng luật mã r2; nhãn mức độ đổi thành "Luật r1 (biểu thức trên) đúng"; cuối modal "Mỗi lần lưu là một phiên bản mới." | ☐ Đạt ☐ Không |
| M4 | Báo lỗi luật | Ở M3, tạm xóa tên luật r2, rồi gõ câu thông báo có chữ "gian lận" | Nút Lưu bị khóa, cuối modal ghi "Luật r2: chưa đặt tên." / "Luật r2: Câu thông báo cần trung tính…"; trả lại như M3 thì hết | ☐ Đạt ☐ Không |
| M5 | Xem trước R1, R3 trên mẫu 3.12 | Chọn tệp mẫu HDCT 3.12 → "Xem kết quả" | Bảng có cột `sale`, `giam_sp`, `giam_hd`, "Luật r1", "Luật r2"; 658 dòng; **0** dòng có Luật r1 hoặc Luật r2 "Đúng"; huy hiệu Lỗi / Cảnh báo = 0. Đếm số `sale` Đúng = 103, `giam_sp` Đúng = 43 (CR-004 §2). Ghi lại số "Không đủ dữ liệu" (mong đợi 0) | ☐ Đạt ☐ Không · Số: |
| M6 | Lưu R1, R3 | Mức độ "Không đủ dữ liệu" = Thông tin → "Lưu phiên bản mới" | "Đã lưu bộ tiêu chí … v1" | ☐ Đạt ☐ Không |
| M7 | Bộ R2 theo đơn | Bước Kiểm tra thứ hai → "Tạo bộ tiêu chí mới" → cấp độ "Theo nhóm", nhóm theo Mã hóa đơn → `co_sale` = Tên hàng "có từ khóa" SALE, Trong nhóm "có dòng nào"; `giam_hd` = "Nhóm cột: Giảm giá hóa đơn" "có giá trị" (không có ô "Trong nhóm") → Tên bộ "Đơn có SALE và giảm giá hóa đơn"; biểu thức `co_sale VÀ giam_hd`; câu thông báo "Đơn có sản phẩm SALE nhưng có giảm giá hóa đơn" | Không có dòng báo lỗi về tiêu chí | ☐ Đạt ☐ Không |
| M8 | Xem trước R2 trên mẫu 3.12 | Chọn tệp mẫu → "Xem kết quả" | 301 nhóm (đơn); **0** đơn "Biểu thức đúng"; ghi lại số "Không đủ dữ liệu" (mong đợi 0) → Lưu | ☐ Đạt ☐ Không · Số: |
| M9 | Chạy quy trình | Lưu quy trình có hai bước Kiểm tra M6, M8 → Chạy với tệp HDCT 3.12 | Hai bước chạy xong; **0** phát hiện từ hai bước này (0 đơn không đạt theo CR-004 §2) | ☐ Đạt ☐ Không · Số: |
| M10 | Một phát hiện, nhiều luật | Sao một bản tệp mẫu, sửa **bản sao**: một dòng không SALE thêm Giảm giá 1000 và đơn đó có Giảm giá hóa đơn khác 0; một dòng SALE thêm Giảm giá % 10 → Chạy lại với bản sao | Dòng không SALE có một phát hiện "Giảm giá hai lần (sản phẩm và hóa đơn)"; dòng SALE có một phát hiện "Sản phẩm SALE có giảm giá trên sản phẩm"; mở phát hiện thấy luật không đạt và dòng nguồn. Không sửa tệp gốc | ☐ Đạt ☐ Không |
| M11 | Bỏ luật | Mở lại bộ M6 → "Bỏ luật r2" → Lưu | Lưu thành phiên bản mới với một luật (như bộ cũ); Xem kết quả: không còn cột "Luật r1/r2" | ☐ Đạt ☐ Không |
| M12 | Bộ tiêu chí cũ không đổi | Mở một bộ tiêu chí đã lưu trước WF-091 (ví dụ "R1 · SALE không giảm giá sản phẩm" của quy trình mẫu) → Xem kết quả với tệp mẫu | Cùng số Đúng / Sai / Chưa biết như trước khi cập nhật; không có phần luật thêm | ☐ Đạt ☐ Không · Số: |
| M13 | Ô chọn mức độ của luật | Ở M3, gõ câu thông báo dài hơn ô chữ rồi bấm ngay ô "Mức độ" của luật | Danh sách mở và đứng yên để chọn | ☐ Đạt ☐ Không |
| M14 | Không có giá trị ô trong log | Sau M5–M10, mở log của app | Log chỉ có số đếm / mã lỗi; không có tên hàng, mã hóa đơn, số tiền | ☐ Đạt ☐ Không |

Ghi chú khi báo lỗi: chụp màn hình (che tên / số điện thoại khách hàng), ghi số bước (M1…), phiên bản bộ tiêu chí; **không** gửi tệp Excel thật.
