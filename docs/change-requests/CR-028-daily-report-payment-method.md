# CR-028 — Phương thức thanh toán của báo cáo cuối ngày theo dòng tiêu đề

| Mục        | Nội dung |
| ---------- | -------- |
| Ngày       | 11/12/2026 |
| Trạng thái | `IN_REVIEW` — chủ dự án yêu cầu (11/12/2026) |
| Liên quan  | WF-087 (Nhóm thanh toán), DISC-009 |

## 1. Yêu cầu

Báo cáo cuối ngày của KiotViet xếp hóa đơn dưới các dòng tiêu đề (dòng trắng): `Khác`, `TM`, `CK` (và từng ngân hàng dưới CK), `Ví`, `Thẻ`. Cột “Phương thức thanh toán” của bảng đọc từ báo cáo đang ghi `ALL` cho mọi hóa đơn. Chủ dự án: lấy phương thức theo dòng tiêu đề đó, và lưu thêm số dòng Excel của tiêu đề để dễ tìm.

## 2. Thay đổi

- `payment_method` (Phương thức thanh toán) của một hóa đơn = nhãn của dòng tiêu đề gần nhất phía trên: `TM`, `CK`, `Ví`, `Thẻ`, `Khác`. Dòng của một ngân hàng dưới CK cho `CK`. Ô trỏ về dòng tiêu đề (cột B).
- Không có tiêu đề (sau một dòng tổng, hoặc dòng không nhận ra): ô trống, kèm cảnh báo `PAYMENT_GROUP_UNKNOWN` như trước. Không đoán, không ghi `ALL`.
- Cột mới `payment_group_row` “Dòng nhóm thanh toán (Excel)”: số dòng Excel của tiêu đề đó.
- `payment_group` (Nhóm thanh toán) giữ nguyên vì các bộ đối soát đã lưu đang dùng nó; nay cùng giá trị với `payment_method`.

## 3. Giới hạn

- Đây là nơi báo cáo **liệt kê** hóa đơn, không chứng minh tiền đã nhận.
- Một hóa đơn trả bằng hai phương thức có hai dòng (tệp 3.12.26: HD300117, HD300293, mỗi đơn một dòng TM và một dòng Ví). Tiền hàng ghi ở một dòng, dòng kia 0; Thực thu chia theo phương thức. Ý nghĩa này chưa được kế toán xác nhận (DISC-009); bảng giữ nguyên hai dòng, không gộp.

## 4. Test

`daily_preset_test::each_document_carries_the_payment_group_it_sits_under`: phương thức theo tiêu đề, dòng tiêu đề, ô trống khi không có tiêu đề.
