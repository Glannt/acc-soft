# acc-soft - Phần mềm rà soát hóa đơn KiotViet

Ứng dụng desktop offline hỗ trợ kế toán đối chiếu báo cáo cuối ngày và chi tiết hóa đơn KiotViet, phát hiện chênh lệch có thể truy vết. Đây là **audit/reconciliation assistant**, không phải hệ thống kế toán hay phát hành hóa đơn.

> Trạng thái: **MVP slice 1** - workspace Rust, schema SQLite, import engine cho hai workbook KiotViet thật, và desktop shell Tauri 2 + React 19 để nhập và xem dữ liệu. Chưa có rule engine, audit finding hay export.

## Nguồn sự thật (đọc theo thứ tự)

1. [`AGENTS.md`](AGENTS.md) - hợp đồng vận hành bắt buộc cho AI agent.
2. [`spec.md`](spec.md) - phạm vi sản phẩm và tiêu chí chấp nhận.
3. [`business-rules.md`](business-rules.md) - ngữ nghĩa kế toán và rule đã duyệt.
4. [`plan.md`](plan.md) - kiến trúc và quyết định kỹ thuật.
5. [`tasks.md`](tasks.md) - backlog, dependency và trạng thái.

Không sửa các tài liệu trên để làm implementation/test pass. Tạo change request hoặc ADR thay thế.

## Cấu trúc repository

```text
acc-soft/
├── apps/desktop/                  # Tauri 2 + React 19 + TypeScript
│   ├── src/                       # tab nhập liệu, bảng dữ liệu, mock preview
│   └── src-tauri/                 # Tauri commands, SQLite state, views
├── crates/
│   ├── audit-infrastructure/      # SQLite schema + migration runner
│   └── import-engine/             # parser hai workbook KiotViet + persist
├── docs/
│   ├── adr/                       # Architecture Decision Records
│   └── domain/                    # Mô hình dữ liệu miền
├── samples/local/                 # File thật, KHÔNG commit (đã gitignore)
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
| `import-engine` | Đọc hai workbook KiotViet, chuẩn hóa, ghi canonical records | Tự sửa dữ liệu nguồn |
| `rule-engine` (dự kiến) | Rule allowlist, evaluation | `eval`, shell, network, filesystem |
| `apps/desktop` | Tauri shell + React UI, hiển thị giá trị đã lưu | Tính lại số liệu tài chính |

## Lệnh phát triển

```powershell
# Rust workspace
cargo fmt --all --check
cargo clippy --workspace --all-targets -- -D warnings
cargo test --workspace

# Desktop UI
cd apps/desktop
npm install
npm test
npm run build

# Chạy desktop thật (SQLite và cache WebView2 ở samples/local/app-data)
npm run tauri dev

# Chỉ xem giao diện trong trình duyệt với dữ liệu mẫu
npm run dev
```

CI (`.github/workflows/ci.yml`) chạy đúng các lệnh trên cho mọi pull request và cho `main`/`dev`, kèm bản build `audit-desktop.exe` cho Windows dưới dạng artifact.

Bản chạy bằng `npm run tauri dev` lưu dữ liệu trong `samples/local/app-data` (đã gitignore), tách khỏi bản cài đặt. Bản cài đặt lưu ở `%APPDATA%\com.accsoft.kiotviet-audit`. Vé đăng nhập từ PortableSoftwareHub luôn nhận ở `%APPDATA%`.

Chế độ trình duyệt được dán nhãn **Bản xem trước** và không ghi vào SQLite. Chỉ bản desktop mới mở cơ sở dữ liệu thật.

## Quy ước dữ liệu quan trọng

- Tiền lưu bằng **INTEGER minor units**, không dùng floating point.
- Mỗi trường tiền có trường `<field>_currency` tham chiếu `currency.code`; không có hậu tố `_vnd`.
- `VND` có `minor_unit = 0`.
- Số lượng thập phân lưu `TEXT` để không mất chính xác; Rust parse sang decimal khi tính.
- Thiếu dữ liệu là `NULL`, không tự đổi thành `0`.
- Timestamp là ISO-8601 theo **giờ Việt Nam UTC+7** (`YYYY-MM-DDTHH:MM:SS.sss+07:00`), không đổi sang UTC.
- `id` là UUID do application sinh.
- Lỗi trả về UI có mã ổn định (`code`) kèm thông báo tiếng Việt. Log ghi vào thư mục log của ứng dụng (`acc-soft.log`; trên Windows là `%LOCALAPPDATA%\com.accsoft.kiotviet-audit\logs`), không chứa dữ liệu khách hàng, giá trị ô hay đường dẫn đầy đủ.
- Không lưu số điện thoại khách hàng; file thật chỉ nằm trong `samples/local/` và không được commit.

Chi tiết: [`plan.md`](plan.md) §5.3 và `crates/audit-infrastructure/migrations/`.
