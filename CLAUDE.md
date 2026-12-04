# CLAUDE.md — Entry point for Claude Code

@AGENTS.md

## Bắt buộc đọc trước khi làm bất kỳ task nào

1. `AGENTS.md` — hợp đồng vận hành cho AI agent (quy tắc bắt buộc).
2. `spec.md` — phạm vi sản phẩm, yêu cầu, tiêu chí chấp nhận.
3. `business-rules.md` — ngữ nghĩa kế toán/kiểm soát và quy tắc audit đã duyệt.
4. `plan.md` — kiến trúc, lựa chọn công nghệ, ranh giới kỹ thuật.
5. `tasks.md` — phân rã công việc, phụ thuộc, ưu tiên và trạng thái.

## Ghi chú

- Đây là dự án **Specification-Driven Development (SDD)**. Tài liệu là nguồn sự thật.
- Không tự ý sửa `spec.md`, `business-rules.md`, `plan.md`, ADR hoặc golden expected results để làm test pass.
- Khi tài liệu xung đột hoặc thiếu dữ kiện: dừng lại, ghi blocker/decision note, không tự suy diễn nghiệp vụ.
- Ngôn ngữ: tài liệu nghiệp vụ bằng tiếng Việt; identifier trong code bằng tiếng Anh.

> `AGENTS.md` được import ở trên và là nguồn quy tắc chính. Nếu có mâu thuẫn giữa file này và `AGENTS.md`, `AGENTS.md` thắng.
