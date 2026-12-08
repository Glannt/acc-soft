# Quy ước kiểm thử

| Thuộc tính | Giá trị |
|---|---|
| Task | FOUND-009 |
| Nguồn quy tắc | `AGENTS.md` §6.3, §9; `plan.md` §12; `spec.md` §17 (Traceability Matrix) |
| Cập nhật | 2026-12-04 |

Tài liệu này mô tả cách viết và đặt test trong repo. Nó không thay thế `AGENTS.md`; khi mâu thuẫn, `AGENTS.md` thắng.

## 1. Chạy test

```powershell
cargo fmt --all --check
cargo clippy --workspace --all-targets --locked -- -D warnings
cargo test --workspace --locked

cd apps/desktop
npm test
npm run build
```

CI (`.github/workflows/ci.yml`) chạy đúng các lệnh này. Test với file KiotViet thật trong `samples/local/` tự bỏ qua khi file không có (CI không có file thật).

## 2. Quy trình

1. Viết test mô tả hành vi mong muốn và chạy để thấy **fail** đúng lý do (RED).
2. Viết code tối thiểu cho test pass (GREEN), rồi dọn code.
3. Nếu test pass ngay lần đầu, ghi rõ trong PR rằng đó là test khóa hành vi hiện có.
4. Không sửa expected value, fixture hay golden result để làm test pass (`AGENTS.md` §9.2).

## 3. Các lớp test (`AGENTS.md` §9.1)

| Lớp | Nơi đặt | Hiện trạng |
|---|---|---|
| Unit: parse, chuẩn hóa, thời gian | `crates/import-engine/tests/{time,file_date,daily_summary,invoice_detail}_test.rs` | Có |
| Validation trước khi nhập | `crates/import-engine/tests/validation_test.rs` | Có |
| Integration: nhập workbook → SQLite | `crates/import-engine/tests/{persist,import_gate,import_file_date,duplicate}_test.rs` | Có |
| Schema/migration | `crates/audit-infrastructure/tests/schema_test.rs` | Có |
| Contract UI ↔ Rust | `apps/desktop/src-tauri/src/commands.rs` (tests), `apps/desktop/src/lib/*.test.ts` | Có |
| Security: workbook hỏng, nội dung độc hại | `crates/import-engine/tests/hostile_workbook_test.rs` | Có (chưa có giới hạn kích thước tệp: spec chưa chốt) |
| Logging không lộ dữ liệu cá nhân | `crates/import-engine/tests/logging_test.rs` | Có |
| Chính sách fixture/golden | `crates/import-engine/tests/fixture_policy_test.rs` | Có |
| Smoke khởi động qua IPC (runtime giả lập, capabilities thật) | `apps/desktop/src-tauri/src/smoke_tests.rs` | Có |
| Offline và quyền tối thiểu (CSP, capabilities, không URL ngoài) | `apps/desktop/tests/offline.test.ts` | Có |
| Quy tắc đối soát CR-001 (BC01–BC05, DG01, DG06) | `crates/audit-core/tests/rules_test.rs` (hàm thuần) | Có (hàm thuần). `repository_test.rs` đã gỡ cùng luồng nhập cũ (CR-011); bước không còn trong quy trình (CR-005 Q-1) |
| Xác minh, lịch sử đối soát, từ khóa SALE | `crates/audit-core/tests/{review,keywords}_test.rs`, smoke IPC | Có |
| Money arithmetic, property tests | AUDIT-001 | Chưa (chờ DISC-008) |
| Golden tests | `tests/golden/` | Chưa (chờ DISC-012) |
| End-to-end import → audit → review → export | APP-016 | Chưa |

## 4. Đặt tên

- Tệp test Rust: `<chủ đề>_test.rs` trong `tests/` của crate. Test frontend: `<module>.test.ts` cạnh module trong `src/`; test cần Node API (đọc tệp cấu hình) đặt trong `apps/desktop/tests/` để không lẫn kiểu Node vào code chạy trên trình duyệt.
- Tên test là một câu mô tả hành vi, ví dụ `a_money_cell_that_is_not_a_number_is_an_error_not_a_silent_null`.
- Mỗi test liên quan yêu cầu nghiệp vụ ghi mã yêu cầu ở đầu tệp (`//! DATA-010 / FR-IMPORT-003 …`).

## 5. Dữ liệu test

### 5.1. Workbook dựng bằng code (mặc định)

`crates/import-engine/tests/common/mod.rs` dựng các tệp `.xlsx` nhỏ theo layout KiotViet bằng `rust_xlsxwriter`. Ưu tiên cách này vì test chạy được trên CI, đọc được trong diff và không chứa dữ liệu thật.

### 5.2. Fixture (`tests/fixtures/`)

- Mỗi case một thư mục, kèm `manifest.json` ghim từng tệp bằng SHA-256 và khai báo `personal_data` (`none` hoặc `masked`). Xem `tests/fixtures/README.md`.
- Fixture là bất biến: muốn thay đổi thì thêm case mới hoặc tăng `version` trong một thay đổi được review. `fixture_policy_test` chặn tệp bị sửa, thiếu hoặc không khai báo.

### 5.3. Golden (`tests/golden/`)

- Kết quả kỳ vọng do kế toán duyệt (DISC-012). Case `APPROVED` bắt buộc có `owner`, `approval_ref`, `approved_at`.
- Chỉ case `APPROVED` được dùng làm tiêu chí nghiệm thu.

### 5.4. File thật (`samples/local/`)

- Chỉ nằm trên máy phát triển, đã gitignore, không bao giờ commit.
- Test dùng file thật phải tự bỏ qua khi file không có và in lý do (`skipping: …`).

## 6. Dữ liệu cá nhân

- Không đưa tên khách hàng, số điện thoại, địa chỉ, mã số thuế, tài khoản ngân hàng thật vào fixture, ảnh chụp hay báo lỗi (`AGENTS.md` §6.3).
- Dùng giá trị giả rõ ràng: `KHÁCH MẪU`, `KH0001`, `0000000000`.
- Log không được chứa giá trị ô; `logging_test` kiểm tra điều này.
