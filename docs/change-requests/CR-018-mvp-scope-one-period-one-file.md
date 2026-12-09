# CR-018 — Chốt phạm vi MVP: đối soát một kỳ (tháng / năm) trong một tệp Excel mỗi nguồn

| Thuộc tính     | Giá trị |
| -------------- | ------- |
| Ngày           | 09/12/2026 |
| Người yêu cầu  | Chủ dự án |
| Trạng thái     | `PROPOSED` 09/12/2026: phạm vi do chủ dự án chốt; phần mô hình kỳ chờ Q-1…Q-8 |
| Thay thế       | CR-016 phần N tệp / thư mục (WF-141…145); CR-017 toàn bộ (WF-150…157); giả định "một tệp = một ngày bán" của lần chạy |
| Không thay đổi | CR-014 (bộ tiêu chí), CR-015 (giao diện), hai cổng `left` / `right` của Đối soát, lần chạy đã lưu |

## 1. Yêu cầu

Nguyên văn chủ dự án (09/12/2026):

> Scope hiện tại là thực hiện để đối soát được trong tháng hoặc trong năm trong cùng 1 file excel. Sau khi thực hiện tới đó thì xong MVP và sẽ có scope tiếp theo sau khi release thành công.

MVP xong khi người dùng đối soát / kiểm tra được dữ liệu **một tháng hoặc một năm nằm trong một tệp Excel cho mỗi nguồn**, qua quy trình hiện có (danh sách → sơ đồ → chạy → kết quả). Mọi việc khác chờ phạm vi sau phát hành.

## 2. Việc đã làm theo CR này (09/12/2026)

- CR-017 chuyển sang [`off-direction/`](off-direction/README.md) (không xóa, theo quy ước thư mục đó).
- CR-016 tách đôi: phần **tệp nhiều ngày** (khóa Ngày + Mã, §1, §2.1) và **hiệu năng** (§2.3, WF-146) ở lại MVP. Phần **N tệp / thư mục / 2…8 cổng** (WF-141…145) chuyển sang `off-direction/`.
- Task thiết kế cũ trong `tasks.md` (luồng nhập, phiên rà soát, luật BC / DG cố định, kích hoạt cấu hình) đánh dấu `SUPERSEDED`; task đã thay trong `audit-workflow-plan.md` (WF-079, WF-081) ghi lại trạng thái đúng.

## 3. Còn phải làm cho MVP (task đề xuất, W21)

| Task | Nội dung | Chờ |
| --- | --- | --- |
| WF-170 | Lõi: kỳ `period_from` / `period_to` thay `business_date` đơn cho `workflow_run`, `audit_run` (migration mới; lần chạy cũ đọc như kỳ một ngày) | Q-1, Q-2, Q-3 |
| WF-171 | Hộp Chạy chọn kỳ (Ngày / Tháng / Năm); danh sách, Tổng quan, Lịch sử hiện và lọc theo kỳ | WF-170 |
| WF-172 | Đối soát tệp nhiều ngày: khóa Ngày + Mã (CR-016 §2.1, phần WF-140 còn trong MVP); mã lặp giữa các ngày | Q-4 |
| WF-173 | Kết quả có cột ngày, lọc / nhóm theo ngày trong kỳ; phân biệt "ngày không có đơn" với "thiếu hóa đơn" (AGENTS §7) | WF-172 |
| WF-174 | Bỏ hoặc đóng băng mã kiểm tra "ngày trong tên tệp" của luồng nhập cũ (`check_file_date`, `IMPORT_FILE_DATE_MISMATCH`, `parse_file_name_date`); đường chạy quy trình không gọi chúng | CR kiểu CR-011 |
| WF-146 | Đo hiệu năng trên một năm trong một tệp (mục tiêu số dòng / thời gian theo Q-6) | Q-6 |
| WF-175 | Fixture một tháng và một năm (che dữ liệu cá nhân), ngày giáp ranh, đơn xuyên ngày; expected do kế toán duyệt (AGENTS §9.2) | G-2 |
| WF-134 (phần còn lại), WF-129 | Chip lọc kết quả, ngăn chi tiết dòng; số chỗ không xác định của bước dừng (đổi hợp đồng lỗi ở lõi) | — |
| WF-052 | Xuất Excel có chống formula injection, nếu Q-7 = có | Q-7 |

## 4. Câu cần chủ dự án / kế toán chốt (agent không tự trả lời)

| # | Câu hỏi |
| --- | --- |
| Q-1 | Kỳ là ngày / tháng / năm dương lịch, hay theo ca / nhân viên; có theo năm tài chính khác năm dương lịch không (`spec.md` Q-004) |
| Q-2 | Ngày nào quyết định một đơn thuộc kỳ: ngày tạo, ngày thanh toán, ngày xuất hóa đơn (BC09) |
| Q-3 | Múi giờ nghiệp vụ và giờ cắt ngày (UTC+7, 00:00?) |
| Q-4 | Cùng mã đơn ở hai ngày khác nhau trong kỳ: lỗi, hay hợp lệ (khóa Ngày + Mã) |
| Q-5 | Hủy / sửa / trả hàng xuyên kỳ (DISC-006, DISC-007) |
| Q-6 | Số dòng / dung lượng tệp tối đa phải chạy được, thời gian chạy chấp nhận được |
| Q-7 | Xuất Excel có thuộc MVP không (`spec.md` dòng 1037 coi là tiêu chí nghiệm thu; WF-052 chưa xếp lịch) |
| Q-8 | Tệp trả hàng (WF-060, WF-062) trong hay ngoài MVP |

## 5. Tác động lên tài liệu nguồn (chủ dự án sửa hoặc duyệt, agent không tự sửa)

- `spec.md`: SCOPE-01/02/12, FR-SESSION-001, FR-IMPORT-001…003 còn mô tả luồng nhập / phiên cũ; thêm tiêu chí nghiệm thu "một kỳ trong một tệp"; §14.
- `plan.md`: bảng `workflow_run` (§2.1) có kỳ; Phase 5/6, §11 đồng bộ, ADR-006…010 ghi "sau MVP".
- `tasks.md` §15 (mô tả BC01–BC05, tab "04 Đối soát", `run_audit`) cần viết lại theo ứng dụng quy trình.
- `audit-workflow-spec.md` WF-FR-015 còn "Dùng bản này".
- `AGENTS.md` §5 còn trạng thái Approved / Active, lệch CR-005 (G-4).
