# CR-045: Nhận quy trình trùng tên: ghi đè hoặc tạo mới

| | |
|---|---|
| Trạng thái | `IN_REVIEW`, 25/12/2026 — chủ dự án yêu cầu cùng ngày |
| Yêu cầu | "check xem hiện tại có làm xóa quy trình của người nhận khi được gửi chưa hoặc trùng tên thì cho client chọn ghi đè hoặc tạo quy trình mới" |
| Sửa đổi | CR-040 §4.2 (bước 3), §5.2; `spec.md` §5.1 (đề xuất ở §4) |
| Pháp lý / kế toán | Không có: không đổi công thức, quy tắc |
| Dữ liệu | Migration `0022`: thêm loại sự kiện `REPLACED` cho `workflow_event`; dòng cũ giữ nguyên |
| Máy chủ | Không đổi Worker, D1 hay định dạng gói |

## 1. Hiện trạng (0.4.0)

Nhận quy trình không xóa hay sửa gì của người nhận. Trùng tên thì app tự thêm " (2)", không hỏi.

## 2. Hành vi mới

- Bấm **Nhận**, trùng tên với một quy trình chưa lưu trữ (không phân biệt hoa thường): chưa lưu gì, app hỏi.
  - **Ghi đè**: sơ đồ của quy trình đang có thành bản được gửi. Giữ tên, giữ chỗ trong danh sách, giữ lịch sử chạy. Bản nháp chưa lưu bị bỏ. Không hoàn tác được.
  - **Tạo quy trình mới**: như trước, thêm " (2)".
  - **Đóng**: không làm gì, mục vẫn ở hộp nhận.
- Ghi đè cần quyền `workflow.edit`, hoặc là người tạo quy trình đó (CR-042 §2). Không đủ quyền thì app không hỏi mà tạo quy trình mới.
- Quy trình đã lưu trữ không tính là trùng tên.

## 3. Cách lưu

- Lõi Rust tìm quy trình trùng tên, kiểm quyền và ghi trong cùng một giao dịch. Lỗi giữa chừng thì giữ nguyên như cũ.
- Cấu hình nhận được luôn có mã mới, kể cả khi ghi đè, vì quy trình khác có thể đang dùng cấu hình cũ. Cấu hình cũ vẫn còn trong danh sách cấu hình.
- Ghi đè ghi sự kiện `REPLACED` (ai, lúc nào, mã lượt gửi). Nhận lại cùng lượt gửi không ghi lần hai.
- "Chạy lại" một lần chạy cũ dùng nội dung mới của quy trình, như khi **Lưu** (CR-023 §7).

## 4. Đề xuất sửa `spec.md` §5.1 (chờ duyệt)

Thay "trùng tên thì thêm " (2)"" bằng: "trùng tên thì chọn **Ghi đè** quy trình đang có hoặc **Tạo quy trình mới** (thêm " (2)")".

## 5. Tiêu chí nghiệm thu

| Mã | Tiêu chí |
|---|---|
| AC-SNM-001 | Trùng tên, chưa chọn: số dòng và cấu hình trong cơ sở dữ liệu không đổi, mục vẫn ở hộp nhận |
| AC-SNM-002 | Ghi đè: không thêm quy trình, lịch sử chạy và mọi cấu hình cũ không đổi, chạy ra cùng phát hiện với bản gửi |
| AC-SNM-003 | Không có quyền sửa và không phải người tạo: lõi từ chối ghi đè |
| AC-SNM-004 | Lỗi khi đang ghi đè: quy trình cũ còn nguyên |
| AC-SNM-005 | Nhận lại cùng lượt gửi sau khi ghi đè: không đổi gì |
