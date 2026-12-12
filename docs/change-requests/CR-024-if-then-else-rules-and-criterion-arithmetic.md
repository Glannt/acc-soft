# CR-024 — Quy tắc "Nếu – Thì – Ngược lại thì"; phép tính trong tiêu chí

| Thuộc tính     | Giá trị |
| -------------- | ------- |
| Ngày           | 10/12/2026 |
| Người yêu cầu  | Chủ dự án |
| Trạng thái     | `PROPOSED` 10/12/2026. Chủ dự án yêu cầu làm ("đúng ra là 1 cùng 1 quy tắc if then else then"); đã code (`IN_REVIEW`), chờ chủ dự án test tay |
| Thay đổi       | CR-014 (quy tắc "Nếu – thì", ô "Ngược lại" chỉ lật hành động); CR-010 §6 (tiêu chí so cột với một cột hoặc một số) |
| Không thay đổi | Logic ba giá trị, cách sinh phát hiện, bộ tiêu chí cũ đọc và chạy như cũ, lần chạy đã lưu |

## 1. Yêu cầu (chủ dự án, 10/12/2026)

Ví dụ thật trên tệp trả hàng: "Người bán chứa ONLINE (mọi kiểu hoa thường) thì Đã trả khách phải bằng 0; ngược lại thì Cần trả khách phải bằng Đã trả khách (đổi dấu)".

1. Một quy tắc có hai nhánh: **Thì** và **Ngược lại thì**, mỗi nhánh có danh sách tiêu chí riêng.
2. Bỏ cách "Ngược lại" chỉ lật Bắt buộc ↔ Cấm trên cùng tiêu chí: khó hiểu, không viết được ví dụ trên.
3. Bắt buộc có / Cấm có / Tùy chọn khó hiểu: mỗi tiêu chí ở một nhánh chỉ là **phải đúng** hoặc **phải sai**.
4. Tiêu chí so số cần phép tính: so một cột với "A + B", "A − B", "A × B" (A, B là cột hoặc số).

## 2. Thay đổi

### 2.1 Quy tắc hai nhánh

- Định nghĩa quy tắc thêm `else: [Target]` (nhánh "Ngược lại thì"). Mỗi `Target` dùng lại cấu trúc cũ: tiêu chí, hành động, "ít nhất 1 dòng / mọi dòng", câu báo.
- Nghĩa: `Nếu` đúng thì xét `then`; `Nếu` sai thì xét `else`. `Nếu` không kết luận được (thiếu dữ liệu) thì như hiện nay: không kết luận, báo dữ liệu chưa đủ.
- Biên dịch: mỗi tiêu chí ở `else` thành luật `NOT(Nếu) AND <vi phạm>`, mã `{quy tắc}.nguoc_lai.{tiêu chí}`, câu báo là câu báo của chính tiêu chí đó.
- Kiểm tra: `else` cần ít nhất một điều kiện "Nếu"; tối đa 50 tiêu chí; không trùng tiêu chí trong một nhánh; mỗi tiêu chí cần câu báo trung lập; không dùng cùng lúc với ô "Ngược lại" kiểu cũ (`RULE_ELSE_AND_OTHERWISE`).
- Giao diện mới chỉ ghi `REQUIRE` ("phải đúng") hoặc `FORBID` ("phải sai") và không còn ô "Ngược lại" kiểu cũ. Bộ cũ có `OPTIONAL` hoặc `otherwise` vẫn chạy như cũ và mở ra vẫn thấy đúng giá trị đó.

### 2.2 Phép so trong tiêu chí giống phép so đối soát (sau góp ý 10/12/2026)

- Tiêu chí so số hiện như ô phép so của Cấu hình đối soát: khung **Vế trái** là cột của tiêu chí, dấu so (=, ≠, >…) ở giữa, khung **Vế phải** gồm tối đa 3 số hạng, mỗi số hạng có dấu **+ / −** và là một cột hoặc một số.
- Lưu thành biểu thức của lõi (`compare::Operand::Arith`, CR-010): −a + b − c = ((0 − a) + b) − c. Lõi giới hạn 3 tầng phép tính, nên tối đa 3 số hạng.
- Không có × ÷ (phép so đối soát cũng chỉ có + −; chia cần chọn cách làm tròn).
- Ví dụ trả hàng: Vế trái “Cần trả khách”, =, Vế phải “− Đã trả khách”.
- Thay cho cách “Phép tính / Với / Giá trị” xếp chồng làm lúc đầu (chủ dự án: quá phức tạp).

## 3. Cần xác nhận

- Q-24.1: "Đã trả khách" âm trong tệp trả hàng KiotViet nghĩa là đã chi trả cho khách? Tệp mẫu cho thấy Cần trả 469000, Đã trả −469000. Quy tắc nên viết theo dấu đã xác nhận.

## 4. Công việc

| Mã | Việc | Trạng thái |
|---|---|---|
| WF-205 | Lõi: nhánh `else` (kiểm tra, biên dịch, test) | `IN_REVIEW` |
| WF-206 | Giao diện: thẻ quy tắc Thì / Ngược lại thì, phải đúng / phải sai | `IN_REVIEW` |
| WF-207 | Giao diện: vế phải của tiêu chí gồm các số hạng + / − | `IN_REVIEW` |

## 5. Ghi chú khi code (10/12/2026)

- Lõi: `ConditionalRule.else_then` (JSON `else`), mã lỗi mới `RULE_ELSE_COUNT_INVALID`, `RULE_ELSE_NEEDS_CONDITION`, `RULE_ELSE_AND_OTHERWISE`. Luật biên dịch mang mã `{quy tắc}.nguoc_lai.{tiêu chí}`.
- Logic ba giá trị: khi "Nếu" không xác định mà cả hai nhánh đều thỏa thì đạt. Nếu một nhánh không thỏa thì không kết luận được, và lần chạy dừng như CR-014 §3.7.
- Giao diện: thẻ quy tắc có hai phần "Thì" và "Ngược lại thì". Hành động là "phải đúng" / "phải sai"; "tùy chọn (cũ)" chỉ hiện ở bộ cũ đang dùng nó. Ô "Ngược lại" kiểu cũ chỉ hiện ở bộ cũ và bỏ chọn được.
- Tiêu chí số: vế phải là các số hạng + / − như phép so đối soát (§2.2).
