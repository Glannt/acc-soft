# ADR-016 — Thư viện tiêu chí dùng chung: loại định nghĩa `CRITERION` và bản sao trong bộ

- **Status:** Proposed (chờ owner duyệt)
- **Date:** 2026-12-14
- **Deciders:** Project owner
- **Change request:** CR-033 (Q-33.3; đã gộp vào `docs/history.md` §5)
- **Related:** ADR-012 §5 (kho định nghĩa có phiên bản), CR-023 §3.5 ("Lưu" ghi đè), `AGENTS.md` §4.14 (tái lập kết quả), §5

> **Owner cần đọc**
> - Tiêu chí tạo một lần trong thư viện, kéo vào nhiều bộ. Mỗi bộ giữ **bản sao** của tiêu chí; lần chạy đọc bản sao trong bộ.
> - Sửa tiêu chí thư viện thì app ghi đè bản sao trong mọi bộ đang dùng. Bộ đó về `DRAFT` và các quy trình đọc nó có thể lỗi. App cảnh báo trước khi lưu, kèm danh sách bộ và quy trình.
> - "Xóa" tiêu chí thư viện = lưu trữ (`ARCHIVED`). Không xóa dòng nào. Bộ đang dùng vẫn giữ bản sao và chạy như cũ.

## Context

ADR-012 chỉ có ba loại định nghĩa: tệp Excel, cấu hình đối soát, bộ tiêu chí. Tiêu chí nằm trong từng bộ. CR-033 (owner, 14/12/2026) đổi thành thư viện chung toàn ứng dụng; quy tắc vẫn thuộc từng bộ.

## Options considered

1. **Bảng SQLite riêng cho thư viện.** Mất phiên bản, trạng thái và SHA-256 mà kho định nghĩa đã có. Bỏ.
2. **Bộ chỉ tham chiếu tiêu chí thư viện, đọc bản mới nhất lúc chạy.** Kết quả một lần chạy phụ thuộc trạng thái thư viện lúc đó; SHA-256 của bộ không còn mô tả đủ cái đã chạy (trái `AGENTS.md` §4.14). Bỏ.
3. **Loại `CRITERION` trong kho định nghĩa + bản sao trong bộ (chọn).** Bộ giữ nguyên nội dung tiêu chí và thêm `lib` (mã thư viện). Engine, cách tính, SHA-256 của bộ và bản ghi phiên bản trong lần chạy không đổi.

## Decision

- `DefinitionKind::Criterion` (`"CRITERION"`), migration `0018` nới `CHECK kind` (dựng lại bảng như 0015, giữ trigger chỉ-thêm).
- Nội dung = một `Criterion` (cần tên, mã hợp lệ, không có `lib`). Kiểm bằng `Criterion::validate_library`.
- Tiêu chí trong bộ có `lib` tùy chọn. `lib` chỉ để hiển thị và cập nhật, không bao giờ được đánh giá.
- `save_library_criterion`: lưu tiêu chí ("Lưu" ghi đè như CR-023 §3.5), rồi ghi đè bản sao trong bản mới nhất của mọi bộ có `lib` trùng (giữ mã tiêu chí trong bộ). Bộ thành không hợp lệ thì giữ nguyên và được liệt kê.
- `criterion_usage`: các bộ có bản sao và các phiên bản quy trình có bước đọc các bộ đó. Giao diện dùng cho cảnh báo khi sửa và khi xóa.
- `archive_library_criterion`: bản mới nhất sang `ARCHIVED` (`ACTIVE` qua `DEPRECATED` trước). Thư viện không hiện bản đã lưu trữ.

## Consequences

- Tái lập: một lần chạy đọc bản sao trong phiên bản bộ đã ghi lại, như trước.
- Sửa thư viện lan sang nhiều bộ, cùng ngữ nghĩa "Lưu" ghi đè đã duyệt ở CR-023. Rủi ro là các quy trình đang dùng bị lỗi; app cảnh báo trước khi lưu.
- Chưa quyết: lưu thư viện và các bộ hiện không nằm trong một transaction. Lỗi database giữa chừng để lại trạng thái lệch một phần; không mất dữ liệu.
