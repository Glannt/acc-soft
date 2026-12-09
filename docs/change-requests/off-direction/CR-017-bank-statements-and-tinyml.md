# CR-017 — Đọc sao kê ngân hàng; mô hình nhỏ (tinyML) gợi ý cách đọc tệp

| Thuộc tính     | Giá trị |
| -------------- | ------- |
| Ngày           | 09/12/2026 |
| Người yêu cầu  | Chủ dự án |
| Hiện trạng     | **Khác hướng đi** 09/12/2026 (CR-018): ngoài phạm vi MVP "một kỳ trong một tệp"; mở lại sau phát hành |
| Trạng thái     | `PROPOSED` 09/12/2026 — **lập plan trước**, chưa code. Cần ADR-014 (ML) trước pha M2 |
| Thay thế       | `spec.md` §phạm vi: "Sao kê ngân hàng … không phải nguồn đối soát MVP" (dòng 107–110) — phần này cần chủ dự án duyệt đổi phạm vi |
| Không thay đổi | AGENTS.md §3.1: app **không** xác nhận tiền đã thực vào tài khoản ngoài những gì sao kê ghi; kết quả vẫn là cảnh báo cho người xem. Quy tắc đối soát / tiêu chí vẫn xác định (không ML) |

## 1. Yêu cầu

Chủ dự án (09/12/2026):

- Học các mẫu Excel sao kê của các ngân hàng, kèm mô hình tinyML vài KB để làm nhanh việc khai báo cột.
- Học trước các mẫu sao kê để **tự OCR và hiểu** tệp.
- Dùng lại cho việc khác: ví dụ báo cáo cuối ngày KiotViet cắt nhóm **Khác, TM, CK, Thẻ** bằng các dòng tiêu đề **đè lên cột mã**; mô hình cần hiểu kiểu bố cục đó.
- **Nghĩa Nợ / Có:** sao kê là dữ liệu **phía ngân hàng**: Ghi Có = tiền vào tài khoản của mình, Ghi Nợ = tiền ra. Khác với sổ của doanh nghiệp. Giao diện ghi nhãn "Ghi Có (tiền vào)" / "Ghi Nợ (tiền ra)" (màu theo CR-015).

## 2. Nguyên tắc

1. **ML chỉ gợi ý, người dùng xác nhận.** Mô hình đề xuất vai trò cột, dòng tiêu đề, dòng nhóm; kết quả được lưu thành **khai báo cột có phiên bản** như hiện nay (ADR-012). Lúc chạy đối soát chỉ dùng khai báo đã lưu → kết quả vẫn xác định, tái lập được (AGENTS.md §4 mục 14, §5).
2. **Mô hình có phiên bản**, nằm trong app (không tải lúc chạy), ghi phiên bản mô hình vào khai báo cột được gợi ý.
3. **Offline, không gửi tệp ra ngoài** (AGENTS.md §6.3). Dữ liệu huấn luyện là tệp mẫu đã che thông tin cá nhân.
4. **Không đoán khi không chắc:** độ tin cậy dưới ngưỡng → để trống cho người dùng chọn, không điền sẵn.

## 3. Pha

### M0 — Mẫu và từ điển (không code)

- Chủ dự án gửi sao kê Excel của các ngân hàng đang dùng (tối thiểu 3 ngân hàng × 2 tháng), đã che số tài khoản / tên đối tác.
- Agent lập từ điển từng mẫu: dòng tiêu đề nằm đâu, các cột (Ngày giao dịch, Ngày hiệu lực, Số tham chiếu, Nội dung, Ghi Nợ, Ghi Có, Số dư), số âm / dương ghi thế nào, dòng tổng, dòng số dư đầu / cuối kỳ.
- Ghi vào `docs/domain/bank-statements.md`; fixture có `manifest.json` theo FOUND-009.

### M1 — Bộ đọc xác định, không ML (giá trị dùng ngay)

- Tổng quát hóa cái WF-087 đang làm riêng cho báo cáo cuối ngày thành tính năng của **mọi** Tệp Excel:
  - `header_row`: dòng tiêu đề có thể không ở dòng 1, có thể gộp 2 dòng.
  - `section_rows`: dòng tiêu đề nhóm đè lên một cột (vd. cột mã chứa "TM", "CK", "Thẻ", "Khác") → bỏ khỏi bảng, đổ giá trị xuống thành cột suy ra cho các dòng bên dưới; dòng tổng kết thúc nhóm. Báo cáo cuối ngày KiotViet chuyển sang dùng cái này (kết quả phải **y hệt** WF-087).
  - `debit_credit`: hai cột Ghi Nợ / Ghi Có, hoặc một cột có dấu, hoặc một cột số + cột chữ "C/D".
  - Bỏ dòng số dư đầu / cuối kỳ, dòng tổng (liệt kê trong "Dòng không đưa vào đối soát" như WF-087).
- Cách đọc sẵn cho từng ngân hàng ở M0 (như "Báo cáo cuối ngày KiotViet").

### M2 — Mô hình gợi ý (tinyML)

- **Bài toán:** với mỗi cột (và mỗi dòng ở 30 dòng đầu), đoán vai trò: ngày / số tiền vào / số tiền ra / số dư / mã tham chiếu / nội dung / mã chứng từ / nhóm; và dòng nào là tiêu đề, tiêu đề nhóm, dòng tổng.
- **Đặc trưng** (tính trong Rust, không cần thư viện):
  - Chữ tiêu đề đã bỏ dấu, chữ thường, băm n-gram ký tự vào 256 ô.
  - Tỷ lệ ô là ngày / số / chữ / trống; số có dấu âm; có phần thập phân; độ dài chữ trung bình; vị trí cột.
  - Với dòng: số ô có giá trị, ô đầu có phải chữ ngắn lặp lại ("TM", "CK"…), các ô số có bằng tổng của dòng bên trên không.
- **Mô hình:** hồi quy logistic nhiều lớp hoặc cây quyết định nông; trọng số lưu JSON **vài KB**, suy luận bằng vài chục dòng Rust trong `import-engine` (không thêm crate ML). Huấn luyện ngoài app bằng script trong `tools/ml/` (chỉ cho dev), đầu vào là fixture M0.
- **Đo:** tách tệp theo ngân hàng để kiểm tra (để riêng một ngân hàng chưa thấy khi học); mục tiêu ≥ 95% vai trò cột đúng ở mức tin cậy được điền sẵn. Ghi số đo vào ADR-014.
- **Giao diện:** modal Tệp Excel có nút "Gợi ý cách đọc": điền sẵn vai trò cột, dòng tiêu đề, dòng nhóm kèm mức tin cậy; người dùng sửa / xác nhận rồi lưu như hiện nay.

### M3 — Tệp không phải Excel (PDF / ảnh) — để sau

- Mô hình vài KB **không đọc được chữ trong ảnh**; OCR cần bộ nhận dạng chữ riêng.
- Đề xuất theo thứ tự: (1) PDF có sẵn lớp chữ → trích chữ, không OCR; (2) ảnh / PDF quét → **OCR có sẵn của Windows** (`Windows.Media.Ocr`, cần gói ngôn ngữ tiếng Việt), không đóng gói thêm mô hình lớn. Sau OCR, bố cục đi qua M1/M2 như tệp Excel.
- AGENTS.md §3.1 ghi OCR không thuộc MVP → cần chủ dự án duyệt riêng khi tới pha này.

## 4. Câu hỏi cần chốt

| Q | Câu hỏi | Đề xuất |
| --- | --- | --- |
| Q-1 | Duyệt đưa sao kê ngân hàng vào phạm vi (sửa `spec.md` §phạm vi) | Duyệt cho M0–M2; M3 duyệt sau |
| Q-2 | Ngân hàng nào làm trước | Theo tệp chủ dự án gửi ở M0 |

## 5. Task

| ID | Pha | Việc | Nghiệm thu |
| --- | --- | --- | --- |
| WF-150 | M0 | Từ điển mẫu sao kê + fixture đã che | `bank-statements.md`, manifest hợp lệ |
| WF-151 | M1 | `header_row`, `section_rows` tổng quát trong khai báo cột; báo cáo cuối ngày KiotViet chuyển sang | Kết quả tệp 3.12.26 y hệt WF-087 |
| WF-152 | M1 | `debit_credit` + bỏ dòng số dư / tổng; cách đọc sẵn từng ngân hàng | Test mỗi mẫu M0 |
| WF-153 | M1 | Giao diện modal Tệp Excel cho §M1 (nhãn Ghi Có / Ghi Nợ) | e2e |
| WF-154 | M2 | ADR-014: mô hình, đặc trưng, định dạng trọng số, phiên bản, giới hạn | Chủ dự án duyệt |
| WF-155 | M2 | Trích đặc trưng + suy luận trong `import-engine`; script huấn luyện `tools/ml/` | Test xác định (cùng tệp → cùng gợi ý); số đo độ chính xác |
| WF-156 | M2 | Nút "Gợi ý cách đọc" + mức tin cậy | e2e: gợi ý → sửa → lưu |
| WF-157 | M3 | (Chờ duyệt) PDF lớp chữ + OCR Windows | — |

Thứ tự: 150 → 151 → 152 → 153 → 154 → 155 → 156. M1 dùng được ngay cả khi M2 chưa xong.

Khoảng trống liên quan: G-2.
