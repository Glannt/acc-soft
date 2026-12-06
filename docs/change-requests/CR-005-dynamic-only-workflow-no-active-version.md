# CR-005 — Chỉ giữ thành phần dynamic, bỏ "Đang dùng", gộp các tab cũ vào Quy trình

| Thuộc tính | Giá trị |
|---|---|
| Mã | CR-005 |
| Ngày | 2026-12-06 |
| Người yêu cầu | Chủ dự án, góp ý sau khi chạy thử quy trình theo đơn (06/12/2026) |
| Người phê duyệt | Chủ dự án, **đã chọn** Q-1, Q-2 ngày 06/12/2026 |
| Trạng thái | `APPROVED` 06/12/2026; triển khai theo W10 (WF-094 … WF-099) |
| Sửa đổi | CR-003 Q-3 (bỏ luôn "Dùng bản này"); WF-085 (bị thay bởi WF-095); ADR-012 §5 (cổng chạy); `audit-workflow-spec.md` WF-FR-014, 015 |
| Không thay đổi | `spec.md`, `business-rules.md`, `plan.md`, ADR-001..011, golden fixtures; bộ máy đối soát / tiêu chí (WF-074, WF-076, CR-004); dữ liệu lần chạy và kết quả đã lưu |

## 1. Góp ý (nguyên ý chủ dự án, tóm tắt)

1. Sao lưu rồi **loại bỏ các thành phần chưa đúng**, quy trình cố định không dynamic.
2. Kéo bước trên canvas bị bôi chọn chữ (đã sửa ngay, không cần task).
3. Lập kế hoạch bỏ các tab **01 Báo cáo cuối ngày, 02 Chi tiết hóa đơn, 03 Sổ đã nhập, 04 Đối soát**.
4. "Sổ đã nhập" chuyển vào phần chạy: chọn tệp Excel xong có nút **xem chi tiết** mở modal hiện nội dung tệp đó.
5. **Bỏ duyệt định nghĩa và "Đang dùng"**. Tạo quy trình mới là một quy trình mới; bấm lưu thì lưu, không thì thôi, không theo từng bước.
6. Thiếu nút **tạo phiên bản mới** (đã thêm "Tạo phiên bản mới").
7. Đổi "Sửa thành bản nháp mới" thành **"Sửa"** (đã đổi).

## 2. Quyết định của chủ dự án (06/12/2026)

| # | Câu hỏi | Chọn | Hệ quả |
|---|---|---|---|
| Q-1 | Gỡ những gì? | **Gỡ 2 quy trình mẫu cố định và 11 loại bước chỉ chúng dùng** | Gỡ `daily-audit-ledger`, `daily-audit-files` và các bước `source.daily_report`, `source.invoice_detail`, `source.ledger`, `trigger.folder`, `import.validate`, `import.duplicate_check`, `import.map_columns`, `import.persist`, `rule.bc_reconcile`, `rule.return_pairing`, `flow.if_findings`. Giữ: Bấm chạy, Tệp Excel, Đối soát, Kiểm tra, Gộp kết quả, Lưu lần đối soát. Lần chạy cũ vẫn **xem** được (dữ liệu không xóa, `AGENTS.md` §10) nhưng **không chạy lại** được: báo mã lỗi ổn định. |
| Q-2 | Bỏ duyệt và "Đang dùng" thì kết quả lưu khi nào? | **Chạy là lưu, theo bản đang xem** | Bỏ "Duyệt định nghĩa…", "Dùng bản này", chạy thử và nhãn trạng thái phiên bản. Bấm Chạy = chạy và lưu với đúng phiên bản quy trình đang xem; mỗi bước dùng phiên bản định nghĩa **ghim** trong bước. Lần chạy ghi phiên bản quy trình và từng định nghĩa để chạy lại đúng như cũ. |

## 3. Kiểm soát còn giữ

- Mỗi phiên bản quy trình và định nghĩa vẫn bất biến, có SHA-256; sửa = phiên bản mới.
- Lần chạy ghi SHA-256 từng tệp, phiên bản quy trình, phiên bản từng định nghĩa; chạy lại dùng đúng các phiên bản đó.
- Kết quả vẫn là cảnh báo để người kiểm tra xác minh, nhãn "Quy tắc do bạn tạo".
- Bỏ duyệt là lựa chọn của chủ dự án cho người dùng cá nhân tự chịu trách nhiệm cấu hình (như CR-003 Q-3).
- **Mâu thuẫn cần ghi nhận:** `AGENTS.md` §5 yêu cầu các trạng thái Draft … Active và không chạy bản chưa duyệt trong lần đối soát thật. CR này đi ngược yêu cầu đó theo quyết định của chủ dự án; agent không tự sửa `AGENTS.md` — chủ dự án cần cập nhật riêng nếu giữ lâu dài. Bảng trạng thái và sự kiện trong CSDL vẫn giữ (chỉ thêm), không xóa lịch sử.

## 4. Task (W10)

Xem `docs/workflow/audit-workflow-plan.md` mục W10.
