# CR-007 — Bản nháp riêng cho từng phiên bản sơ đồ và sắp xếp lại màn Quy trình

| Thuộc tính | Giá trị |
|---|---|
| Mã | CR-007 |
| Ngày | 2026-12-07 |
| Người yêu cầu | Chủ dự án, góp ý sau khi dùng thử CR-005 / CR-006 (07/12/2026) |
| Người phê duyệt | Chủ dự án (trả lời 3 câu hỏi 07/12/2026, chọn phương án đề xuất) |
| Trạng thái | `APPROVED` 07/12/2026; triển khai WF-101, WF-102, WF-103 |
| Sửa đổi | Cách lưu khi sửa sơ đồ (thêm bản nháp theo phiên bản); vị trí nút ở màn Quy trình và trình sửa; "So sánh với" chỉ ở chế độ kỹ thuật |
| Không thay đổi | `spec.md`, `business-rules.md`, `plan.md`, ADR, golden fixtures. `workflow_version` vẫn chỉ thêm (không sửa, không xóa); lần chạy cũ chạy lại đúng phiên bản đã ghi (WF-021) |

## 1. Góp ý (tóm tắt)

1. "Phiên bản sơ đồ" khác "Quy trình mới" thế nào; "Tạo phiên bản mới" không dùng được; "So sánh với" không có ý nghĩa nghiệp vụ khi dùng.
2. Quy trình mới là quy trình hoàn toàn mới, không liên quan phiên bản. Một quy trình có nhiều phiên bản; khi nghiệp vụ bên ngoài đổi, người dùng tạo phiên bản mới (sao chép bản cũ rồi sửa tiếp).
3. Quy trình không chỉ dùng cho đối soát mà cho nhiều nghiệp vụ kế toán khác.
4. Sửa chỉ là sửa; bấm Lưu mới lưu. Vì phiên bản không ghi đè được, mỗi phiên bản có **một bản nháp riêng**.
5. Đồng bộ nút, combobox, select; nút "tạo mới" gần nút "Sửa"; nút "Chạy" gần sơ đồ; trong trình sửa, nút Lưu / Hủy và ô ghi chú luôn thấy ngay, không phải cuộn.

## 2. Quyết định (chủ dự án, 07/12/2026)

| Câu hỏi | Chọn |
|---|---|
| Lưu khi sửa | **Bản nháp riêng theo phiên bản**: "Lưu nháp" ghi đè bản nháp của phiên bản đang sửa (không tạo phiên bản); "Lưu thành phiên bản" tạo vN+1 và xóa bản nháp. Chạy luôn dùng phiên bản đã lưu, không dùng bản nháp. |
| So sánh với | Chỉ hiện khi bật chế độ kỹ thuật ("Hiện mã bước…"). |
| Tạo phiên bản mới | Sao chép phiên bản đang xem rồi mở ngay trình sửa; chỉ tạo vN+1 khi bấm "Lưu thành phiên bản". |

Lý do không ghi đè phiên bản: `workflow_version` chỉ thêm (migration 0006) để chạy lại một lần cũ cho đúng kết quả cũ (AGENTS §3.2, §4.14). Bản nháp là dữ liệu làm việc, không phải lịch sử kiểm toán, nên được ghi đè / xóa.

## 3. Cách làm

- Migration mới `workflow_draft` (một dòng cho mỗi quy trình + phiên bản gốc; định nghĩa JSON, thời điểm cập nhật). Bảng này được sửa / xóa; không có lần chạy nào trỏ vào nó.
- Lõi: đọc / ghi / xóa bản nháp; bản nháp được lõi kiểm tra như khi lưu phiên bản nhưng **lưu được cả khi còn lỗi** (là bản đang làm dở); lưu thành phiên bản vẫn chặn khi có lỗi.
- Giao diện: tiêu đề màn là "Quy trình" (không chỉ đối soát). Hàng công cụ: chọn quy trình · "Quy trình mới ▾" · chọn phiên bản · "Sửa" · "Tạo phiên bản mới". Nút "Chạy…" và số lần chạy nằm ngay trên sơ đồ. Trình sửa có thanh trên cùng dính (sticky): ghi chú phiên bản, Lưu nháp, Lưu thành phiên bản, Hủy. Phiên bản có bản nháp hiện nhãn "Có bản nháp".

## 4. Task

| Task | Nội dung | Tiêu chí xong |
|---|---|---|
| WF-101 | Bản nháp theo phiên bản: migration `workflow_draft`, lõi + IPC đọc / ghi / xóa, trình sửa mở bản nháp nếu có | Test Rust: ghi đè bản nháp không tạo phiên bản, không đổi SHA-256 phiên bản; lưu thành phiên bản xóa bản nháp; chạy dùng phiên bản không dùng nháp; lần chạy cũ chạy lại như cũ. Smoke IPC |
| WF-102 | "Tạo phiên bản mới" = sao chép rồi mở trình sửa; "So sánh với" chỉ ở chế độ kỹ thuật; tiêu đề "Quy trình" | Playwright trên bản xem trước trình duyệt |
| WF-103 | Sắp xếp lại nút: tạo mới cạnh Sửa, Chạy cạnh sơ đồ, thanh Lưu / Hủy / ghi chú dính trên cùng trình sửa; đồng bộ nút / select | Playwright: nút Lưu nằm trong khung nhìn khi mở trình sửa và sau khi cuộn; danh sách kiểm thử tay |
