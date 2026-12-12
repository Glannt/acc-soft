# Việc khác hướng đi hiện tại — để riêng

Cập nhật: 09/12/2026 (CR-018). Các mục dưới đây **không** nằm trong hướng đi hiện tại (xem [`decisions-index.md`](../../decisions-index.md) §1). Không làm, không xóa; chỉ mở lại khi chủ dự án quyết định, bằng CR mới hoặc chốt câu hỏi của CR tương ứng.

| Mục | Nội dung | Vì sao khác hướng đi | Mở lại khi |
| --- | --- | --- | --- |
| [CR-013](CR-013-folder-trigger-dynamic.md) · WF-050 | Chạy quy trình khi thư mục có đủ cặp tệp cùng ngày | Đưa lại `trigger.folder` mà CR-005 Q-1 đã gỡ; người dùng hiện bấm Chạy và chọn tệp | Chủ dự án chốt CR-013 Q-1…Q-4 |
| WF-061 (RT01) | Báo cáo tự ghép đơn trả ↔ đơn bán | Bước `rule.return_pairing` đã gỡ theo CR-005 Q-1; code lõi còn (`return_pairing_test.rs`), không có bước nào dùng | Có tệp trả hàng (G-1) và chủ dự án muốn đưa thành bước dynamic |
| CR-001 (bộ luật cũ) | Luật đối soát cố định theo chỉ thị 04/12 | Bước `rule.bc_reconcile` đã gỡ theo CR-005 Q-1; thay bằng đối soát người dùng khai báo (CR-002, CR-004) | Kế toán xác nhận (G-2) và muốn có luật mẫu dựng sẵn |
| WF-081 · "Chạy thử quy trình" | Chạy thử không lưu kết quả | Ngược CR-005 Q-2 ("bấm Chạy là lưu"). Xem trước bộ tiêu chí trên tệp mẫu đã có trong hộp Cài đặt | Chủ dự án muốn chạy thử cả quy trình; phác thảo bên dưới |
| [CR-017](CR-017-bank-statements-and-tinyml.md) · WF-150…157 | Sao kê ngân hàng, mô hình nhỏ gợi ý cách đọc tệp, PDF / OCR | Ngoài phạm vi MVP "một kỳ (tháng / năm) trong một tệp Excel" (CR-018); ngân hàng là OOS-02, OCR là OOS-06 trong `spec.md` | Sau khi MVP phát hành, chủ dự án mở phạm vi mới |
| [CR-016](../CR-016-multi-file-reconcile.md) phần N tệp · WF-141…145 | Đối soát N tệp, cổng `sources` 2…8, Tệp Excel đọc nhiều tệp / thư mục | Ngoài phạm vi MVP (CR-018); phần tệp nhiều ngày + hiệu năng của CR-016 vẫn trong MVP | Sau khi MVP phát hành |
| ADR-006…010, WF-044, Phase 6 (EXT-*) | Gói cấu hình, sandbox extension, đồng bộ, nhiều tài khoản / vai trò, nền tảng mở rộng | Ngoài phạm vi app offline một người dùng hiện nay | Có yêu cầu nhiều người dùng (G-3) hoặc bản preview mở rộng |

## Phác thảo "chạy thử quy trình" (chuyển từ `decisions-index.md` cũ §5)

Chỉ dùng nếu chủ dự án mở lại; cần CR trước khi code.

1. Lệnh `test_run_workflow`: lấy bản nháp, kiểm tra, chạy bằng `execute()` có sẵn.
2. Giữ kết quả trong RAM (`AppState`), ghi đè mỗi lần chạy; không ghi lịch sử lần chạy.
3. Giao diện: nút "Chạy thử", kết quả từng bước, nhãn "Chạy thử — chưa lưu".
4. Chặn tệp quá lớn; nút Hủy (engine cần kiểm tra cờ hủy giữa các bước).
5. Test: chạy thử không tạo bản ghi lần chạy; cùng đầu vào cùng kết quả.

Không làm (G-3, một máy): session theo account, TTL, `ExecutionResultStore` / Redis, giới hạn node song song.

Câu cần chốt: có làm không; nếu làm thì chạy trên bản nháp đang sửa hay phiên bản đang xem.
