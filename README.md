# acc-soft — Phần mềm rà soát hóa đơn KiotViet

Ứng dụng desktop offline hỗ trợ kế toán đối chiếu báo cáo cuối ngày và chi tiết hóa đơn KiotViet, phát hiện chênh lệch có thể truy vết. Đây là **audit/reconciliation assistant**, không phải hệ thống kế toán hay phát hành hóa đơn.

> Trạng thái: **Foundation** — repository, workspace Rust và schema SQLite MVP đã có. Chưa có UI, import engine hay rule engine.

## Nguồn sự thật (đọc theo thứ tự)

1. [`AGENTS.md`](AGENTS.md) — hợp đồng vận hành bắt buộc cho AI agent.
2. [`spec.md`](spec.md) — phạm vi sản phẩm và tiêu chí chấp nhận.
3. [`business-rules.md`](business-rules.md) — ngữ nghĩa kế toán và rule đã duyệt.
4. [`plan.md`](plan.md) — kiến trúc và quyết định kỹ thuật.
5. [`tasks.md`](tasks.md) — backlog, dependency và trạng thái.

Không sửa các tài liệu trên để làm implementation/test pass. Tạo change request hoặc ADR thay thế.

## Cấu trúc repository

```text
acc-soft/
├── apps/desktop/                  # Tauri + React (chưa scaffold)
├── crates/
│   └── audit-infrastructure/      # SQLite schema + migration runner
│       ├── migrations/
│       └── tests/
├── docs/
│   ├── adr/                       # Architecture Decision Records
│   └── domain/                    # Mô hình dữ liệu miền
├── schemas/config-package/        # Canonical config contract (chưa có)
├── tests/
│   ├── fixtures/                  # Fixture đã ẩn danh
│   ├── golden/                    # Expected results được kế toán duyệt
│   └── integration/
├── AGENTS.md
├── business-rules.md
├── plan.md
├── spec.md
└── tasks.md
```

## Ranh giới module

| Module | Trách nhiệm | Không làm |
|---|---|---|
| `audit-domain` (dự kiến) | Money, invoice/line/payment, source reference | I/O, UI |
| `audit-application` (dự kiến) | Use case, orchestration | Công thức kế toán trong UI |
| `audit-infrastructure` | SQLite, migration, repository | Quyết định nghiệp vụ |
| `import-engine` (dự kiến) | Đọc workbook, mapping, normalization | Tự sửa dữ liệu nguồn |
| `rule-engine` (dự kiến) | Rule allowlist, evaluation | `eval`, shell, network, filesystem |
| `apps/desktop` (dự kiến) | Tauri shell + React UI | Tính lại nghiệp vụ tài chính |

## Lệnh phát triển

```powershell
cargo fmt --all --check
cargo clippy --workspace --all-targets -- -D warnings
cargo test --workspace
```

## Quy ước dữ liệu quan trọng

- Tiền lưu bằng **INTEGER minor units**, không dùng floating point.
- Mỗi trường tiền có trường `<field>_currency` tham chiếu `currency.code`; không còn hậu tố `_vnd`.
- `VND` có `minor_unit = 0`.
- Số lượng thập phân lưu `TEXT` để không mất chính xác; Rust parse sang decimal khi tính.
- Thiếu dữ liệu là `NULL`, không tự đổi thành `0`.
- Timestamp là ISO-8601 UTC (`YYYY-MM-DDTHH:MM:SS.sssZ`).
- `id` là UUID do application sinh.

Chi tiết: [`docs/domain/mvp-database-schema.md`](docs/domain/mvp-database-schema.md).
