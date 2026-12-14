# TASKS — PHẦN MỀM RÀ SOÁT HÓA ĐƠN KIOTVIET

| Thuộc tính | Giá trị |
|---|---|
| Dự án | Phần mềm rà soát hóa đơn KiotViet |
| Tài liệu | Implementation Backlog |
| Phiên bản | 0.1.0 |
| Ngày | 04/12/2026 |
| Trạng thái | Draft — cần refinement |
| Đầu vào | `spec.md` v0.1.0, `plan.md` v0.1.0 |

> Backlog này phân rã công việc theo SDD. Mỗi task cần được agent/developer thực hiện độc lập trong phạm vi rõ ràng, có output và tiêu chí kiểm chứng. Không giao toàn bộ phase cho agent bằng một prompt lớn.

---

# 1. Quy ước quản lý task

## 1.1. Trạng thái

- `TODO`: Chưa bắt đầu.
- `READY`: Đủ đầu vào và dependency để thực hiện.
- `IN_PROGRESS`: Đang triển khai.
- `BLOCKED`: Thiếu quyết định, dữ liệu hoặc dependency.
- `IN_REVIEW`: Đã triển khai, chờ review.
- `DONE`: Đã đáp ứng Definition of Done.

## 1.2. Priority

- `P0`: Blocker hoặc nền tảng bắt buộc.
- `P1`: Bắt buộc để hoàn thành MVP.
- `P2`: Quan trọng nhưng có thể sau MVP.
- `P3`: Tương lai/nâng cao.

## 1.3. Quy tắc SDD cho AI agent

Trước khi code mỗi task, agent phải:

1. Đọc `spec.md`, `plan.md` và task hiện tại.
2. Xác định requirement IDs và acceptance criteria liên quan.
3. Kiểm tra dependency và trạng thái task.
4. Nêu các điểm mơ hồ hoặc xung đột trước khi sửa code.
5. Đề xuất file sẽ tạo/sửa và cách kiểm thử.
6. Chỉ triển khai trong phạm vi task.
7. Viết/chỉnh tests cùng implementation.
8. Chạy các lệnh format, lint, test phù hợp.
9. Báo cáo file thay đổi, kết quả test, giới hạn còn lại.
10. Không tự thay đổi spec hoặc plan; tạo change request nếu cần.

Agent không được:
- Tự bịa cấu trúc file KiotViet.
- Tự quyết định công thức kế toán chưa được xác nhận.
- Tự bật rule trạng thái Pending Confirmation.
- Thêm arbitrary code execution vào configurable rule engine.
- Đưa Extensible Runtime vào production.
- Refactor diện rộng không liên quan task.
- Xóa/ghi đè dữ liệu hoặc fixture để làm test pass.

## 1.4. Definition of Done

Task chỉ được đánh dấu `DONE` khi:
- Đạt acceptance criteria của task.
- Có automated test phù hợp.
- Test liên quan pass.
- Không phá vỡ contract hoặc regression tests.
- Có xử lý lỗi và trạng thái biên.
- Không có side effect ngoài phạm vi.
- Cập nhật tài liệu nếu contract/UI behavior thay đổi.
- Đã review diff và không còn blocker.

---

# 2. Dependency overview

```mermaid
flowchart TD
    A["P0: Confirm spec & source samples"] --> B["P0: Architecture decisions & repository"]
    B --> C["P1: Desktop shell + core + database"]
    A --> D["P1: Source data dictionary & golden fixtures"]
    C --> E["P1: Import pipeline"]
    D --> E
    E --> F["P1: Canonical data model"]
    F --> G["P1: Audit core & reconciliation"]
    G --> H["P1: Discount / payment / order rules"]
    C --> I["P1: Session & configuration UI"]
    G --> J["P1: Review & export"]
    H --> J
    I --> E
    J --> K["P1: UAT & production hardening"]
    F --> L["P2: Canonical config package"]
    L --> M["P2: Extensible platform preview"]
    M --> N["P3: Production migration readiness"]
```

# 3. Phase 0 — Discovery và xác nhận nghiệp vụ

| Task ID | Priority | Task | Dependency | Status |
|---|---|---|---|---|
| DISC-001 | P0 | Thu thập file mẫu báo cáo cuối ngày | — | IN_PROGRESS |
| DISC-002 | P0 | Thu thập file mẫu chi tiết hóa đơn | — | IN_PROGRESS |
| DISC-003 | P0 | Lập data dictionary cho báo cáo cuối ngày | DISC-001 | TODO |
| DISC-004 | P0 | Lập data dictionary cho chi tiết hóa đơn | DISC-002 | TODO |
| DISC-005 | P0 | Xác nhận kỳ đối chiếu và timezone | DISC-001, DISC-002 | TODO |
| DISC-006 | P0 | Xác nhận semantics hóa đơn hủy/sửa/thay thế | DISC-001, DISC-002 | TODO |
| DISC-007 | P0 | Xác nhận semantics trả hàng/hoàn tiền | DISC-001, DISC-002 | TODO |
| DISC-008 | P0 | Xác nhận công thức doanh thu và giảm giá | DISC-001, DISC-002 | TODO |
| DISC-009 | P0 | Xác nhận trường và semantics thanh toán/công nợ | DISC-001, DISC-002 | TODO |
| DISC-010 | P1 | Xác nhận chính sách trả nhanh/trả chậm/COD | DISC-002 | TODO |
| DISC-011 | P1 | Xác nhận SALE và bảng khuyến mại | DISC-002 | TODO |
| DISC-012 | P1 | Tạo golden dataset và expected results | DISC-003..011 | TODO |
| DISC-013 | P0 | Cập nhật spec lên v1.0 và xin phê duyệt | DISC-003..012 | TODO |

## 3.1. Chi tiết task quan trọng

### DISC-001 — Thu thập file báo cáo cuối ngày

**Mục tiêu:** Có workbook đại diện đúng báo cáo kế toán đang sử dụng.

**Thực hiện:**
- Nhận ít nhất một file thực tế đã ẩn dữ liệu cá nhân không cần thiết.
- Ghi lại tên workbook, sheet, header, kiểu dữ liệu và dòng tổng.
- Ghi nhận kỳ báo cáo và các bộ lọc được sử dụng khi xuất.
- Không chỉnh sửa cấu trúc file.

**Output:** `docs/data-samples/daily-report-profile.md` và fixture được quản lý an toàn.

**Acceptance Criteria:**
- Có file mẫu mở được.
- Ghi nhận đầy đủ sheet và header.
- Các chỉ tiêu tổng hợp được giải thích bởi kế toán.
- Có danh sách điểm chưa rõ.

### DISC-002 — Thu thập file chi tiết hóa đơn

**Mục tiêu:** Xác định cấu trúc bản ghi và khóa liên kết.

**Thực hiện:**
- Xác định một dòng là hóa đơn, sản phẩm, thanh toán hay loại bản ghi khác.
- Xác định mã hóa đơn, mã sản phẩm, số lượng, đơn giá, giảm giá, trạng thái.
- Kiểm tra hóa đơn nhiều dòng, thanh toán nhiều lần, hủy/trả hàng nếu có.
- Xác định các cột có thể liên kết với báo cáo.

**Output:** `docs/data-samples/invoice-detail-profile.md`.

**Acceptance Criteria:**
- Xác định được grain của từng sheet.
- Xác định được khóa định danh có thể dùng.
- Các trường chưa rõ được đánh dấu, không suy đoán.

### DISC-012 — Golden dataset

**Mục tiêu:** Tạo bộ dữ liệu có kết quả kỳ vọng được kế toán duyệt.

**Acceptance Criteria:**
- Có case hợp lệ và case bất thường cho từng rule được đưa vào MVP.
- Mỗi case có expected result và lý do.
- Kế toán xác nhận kết quả kỳ vọng.
- Dữ liệu nhạy cảm được giảm thiểu/ẩn danh.
- Fixture có version và không bị thay đổi tùy tiện.

---

# 4. Phase 1 — Technical foundation

| Task ID | Priority | Task | Dependency | Status |
|---|---|---|---|---|
| FOUND-001 | P0 | Chốt ADR cho stack và OS mục tiêu | DISC-013 hoặc quyết định chủ dự án | DONE |
| FOUND-002 | P0 | Khởi tạo repository và cấu trúc workspace | FOUND-001 | DONE |
| FOUND-003 | P0 | Thiết lập formatter, linter và CI | FOUND-002 | IN_PROGRESS |
| FOUND-004 | P1 | Tạo Tauri desktop shell | FOUND-002 | DONE |
| FOUND-005 | P1 | Tạo React + TypeScript frontend shell | FOUND-004 | DONE |
| FOUND-006 | P1 | Tạo Rust core crate và public interfaces | FOUND-002 | DONE |
| FOUND-007 | P1 | Thiết lập SQLite và migration framework | FOUND-006 | DONE |
| FOUND-008 | P1 | Thiết lập error model và logging | FOUND-006 | IN_REVIEW |
| FOUND-009 | P1 | Thiết lập test conventions và fixtures structure | FOUND-003 | IN_REVIEW |
| FOUND-010 | P1 | Xây dựng app startup/offline smoke test | FOUND-004..009 | IN_REVIEW |

### FOUND-002 — Repository structure

**Cấu trúc đề xuất:**

```text
project/
├── apps/
│   └── desktop/
├── crates/
│   ├── audit-domain/
│   ├── audit-application/
│   ├── audit-infrastructure/
│   ├── import-engine/
│   ├── rule-engine/
│   └── config-contract/
├── schemas/
│   └── config-package/
├── tests/
│   ├── fixtures/
│   ├── golden/
│   └── integration/
├── docs/
│   ├── adr/
│   ├── domain/
│   ├── data-samples/
│   └── operations/
├── spec.md
├── plan.md
├── tasks.md
└── README.md
```

**Acceptance Criteria:**
- Workspace build được.
- Module boundaries được ghi trong README.
- Không đặt nghiệp vụ tài chính trong UI.
- CI chạy được format, lint và test tối thiểu.

### FOUND-007 — SQLite foundation

**Acceptance Criteria:**
- Có migration versioned.
- Có repository layer hoặc data access boundary.
- Có test migration up/down hoặc phương án rollback an toàn.
- Không lưu số tiền bằng floating point.
- Không lưu raw personal data không cần thiết trong log.

---

# 5. Phase 2 — Import và canonical data

| Task ID | Priority | Task | Dependency | Status |
|---|---|---|---|---|
| DATA-001 | P1 | Định nghĩa source profile contract | DISC-003, DISC-004 | IN_REVIEW |
| DATA-002 | P1 | Benchmark/chọn Excel reader | DISC-001, DISC-002 | DONE |
| DATA-003 | P1 | Implement workbook inspector | DATA-001, DATA-002 | SUPERSEDED 09/12/2026 (CR-018: đọc tiêu đề + khai báo cột (WF-046, WF-072, WF-073)) |
| DATA-004 | P1 | Implement sheet/header selection | DATA-003 | SUPERSEDED 09/12/2026 (CR-018: đọc tiêu đề + khai báo cột (WF-046, WF-072, WF-073)) |
| DATA-005 | P1 | Implement raw row preview | DATA-003 | SUPERSEDED 09/12/2026 (CR-018: xem trước trong hộp Tệp Excel) |
| DATA-006 | P1 | Implement field mapping model | DATA-001 | IN_REVIEW |
| DATA-007 | P1 | Implement mapping UI | DATA-005, DATA-006 | IN_REVIEW |
| DATA-008 | P1 | Implement type conversion | DATA-006 | DONE |
| DATA-009 | P1 | Implement normalization pipeline | DATA-008 | DONE |
| DATA-010 | P1 | Implement import validation report | DATA-008, DATA-009 | IN_REVIEW |
| DATA-011 | P1 | Implement duplicate file detection | DATA-003 | IN_REVIEW |
| DATA-012 | P1 | Define canonical invoice/line/payment model | DISC-004..009 | DONE |
| DATA-013 | P1 | Implement canonical record builder | DATA-009, DATA-012 | DONE |
| DATA-014 | P1 | Preserve source references and raw values | DATA-013 | DONE |
| DATA-015 | P1 | Persist import batch and canonical records | FOUND-007, DATA-013 | DONE |
| DATA-016 | P1 | Import integration tests with KiotViet fixtures | DATA-015, DISC-012 | IN_PROGRESS |

> **WF-003 (04/12/2026):** DATA-001, DATA-006, DATA-007 và APP-004 được làm cùng nhau theo
> `docs/workflow/audit-workflow-plan.md` WF-003: profile báo cáo cuối ngày (chữ cái cột + tiêu
> đề kiểm tra), profile chi tiết hóa đơn (tên cột), cặp đối soát do người dùng chọn; lưu phiên bản
> append-only (migration 0004), `source_file.profile_version`, `audit_run.reconcile_profile_version`;
> tab "05 Cấu hình đối soát". Chưa làm: DATA-003..005 (inspector, chọn sheet/header, xem dòng
> thô) — mapping UI hiện sửa trực tiếp và kiểm tra thử bằng một tệp.

### DATA-003 — Workbook inspector

**Mục tiêu:** Đọc cấu trúc workbook, không áp dụng nghiệp vụ.

**Acceptance Criteria:**
- Liệt kê được sheet.
- Đọc được header và sample rows.
- Hiển thị lỗi workbook không đọc được.
- Không chạy macro hoặc nội dung active.
- Không thay đổi file gốc.

### DATA-006 — Field mapping model

**Acceptance Criteria:**
- Mapping source column → canonical field.
- Hỗ trợ required/optional.
- Phát hiện mapping thiếu hoặc xung đột.
- Mapping có version.
- Có thể serialize/deserialize.
- Mapping sai kiểu bị từ chối hoặc yêu cầu transform được hỗ trợ.

### DATA-009 — Normalization pipeline

**Acceptance Criteria:**
- Chuẩn hóa ngày, số tiền, mã và enum theo profile.
- Giữ raw value để truy vết.
- Phân biệt missing/blank/invalid/zero.
- Có test cho định dạng ngày và số theo file thật.
- Không tự điền giá trị thiếu bằng 0.

### DATA-012 — Canonical transaction model

**Acceptance Criteria:**
- Phân biệt Invoice và InvoiceLine.
- Có thể biểu diễn nhiều dòng sản phẩm trong một hóa đơn.
- Có thể biểu diễn Payment nếu nguồn có dữ liệu.
- Có SourceReference về file/sheet/row/column.
- Có semantics rõ cho trạng thái chưa biết.
- Không tự gộp hóa đơn hủy/trả hàng nếu chưa có rule được duyệt.

---

# 6. Phase 3 — Audit Core MVP

| Task ID | Priority | Task | Dependency | Status |
|---|---|---|---|---|
| AUDIT-001 | P0 | Xây money type và arithmetic policy | DISC-008 | TODO |
| AUDIT-002 | P1 | Xây rule result/finding contract | FOUND-006 | TODO |
| AUDIT-003 | P1 | Xây rule registry và versioning | AUDIT-002 | TODO |
| AUDIT-004 | P1 | Xây allowlisted expression evaluator | AUDIT-003 | TODO |
| AUDIT-005 | P1 | Xây aggregation/grouping primitives | DATA-013, AUDIT-001 | TODO |
| AUDIT-006 | P1 | Implement BC reconciliation engine | AUDIT-005, DISC-003..009 | SUPERSEDED 09/12/2026 (CR-018: đối soát người dùng khai báo (CR-002, CR-004)) |
| AUDIT-007 | P1 | Implement BC01–BC09 đã được duyệt | AUDIT-006, DISC-012 | SUPERSEDED 09/12/2026 (CR-018: luật cố định CR-001 khác hướng đi) |
| AUDIT-008 | P1 | Implement DG rule group | AUDIT-004, DISC-011, DISC-012 | SUPERSEDED 09/12/2026 (CR-018: luật cố định CR-001 khác hướng đi; bộ tiêu chí CR-014) |
| AUDIT-009 | P1 | Implement TC rule group | AUDIT-004, DISC-009, DISC-012 | TODO |
| AUDIT-010 | P1 | Implement TN/CH classification | AUDIT-004, DISC-010, DISC-012 | TODO |
| AUDIT-011 | P1 | Implement evidence/source linking | DATA-014, AUDIT-002 | TODO |
| AUDIT-012 | P1 | Implement deterministic execution | AUDIT-006..011 | TODO |
| AUDIT-013 | P1 | Persist rule execution and findings | FOUND-007, AUDIT-002 | IN_REVIEW |
| AUDIT-014 | P1 | Golden tests for approved rules | DISC-012, AUDIT-007..013 | TODO |
| AUDIT-015 | P1 | Rule execution error/insufficient-data handling | AUDIT-006..014 | TODO |

### AUDIT-001 — Money type

**Acceptance Criteria:**
- Không dùng IEEE floating point cho phép tính tiền.
- Có currency/unit rõ ràng.
- Cộng/trừ/nhân/chia có overflow/divide-by-zero handling.
- Rounding policy là explicit và testable.
- Có property tests cho các phép toán hỗ trợ.

### AUDIT-004 — Allowlisted expression evaluator

**Acceptance Criteria:**
- Chỉ chạy operator nằm trong allowlist.
- Validate AST trước khi execute.
- Có giới hạn độ sâu/kích thước expression.
- Không có eval, shell, network hoặc filesystem access.
- Null/missing semantics được định nghĩa và test.
- Expression lỗi trả về error có mã và vị trí.

### AUDIT-006 — Reconciliation engine

**Acceptance Criteria:**
- Nhận hai tập chỉ tiêu đã canonicalize.
- Chỉ so sánh metric cùng semantic definition.
- Hỗ trợ tolerance nếu nghiệp vụ duyệt.
- Trả expected/actual/difference.
- Phân biệt mismatch với insufficient data.
- Không suy ra hóa đơn gây lệch tổng khi không có bằng chứng.

### AUDIT-008 — Discount rules

**Acceptance Criteria:**
- Chỉ bật rule đã được nghiệp vụ xác nhận.
- SALE keyword matching theo cấu hình và boundary đã định nghĩa.
- Không coi giá bán đã là giá SALE là lỗi nếu không có căn cứ.
- Hỗ trợ phân biệt discount line và invoice-level discount khi nguồn có.
- Có finding evidence và reason code.
- Có golden tests cho DG rules đã duyệt.

### AUDIT-009 — Payment/debt rules

**Acceptance Criteria:**
- Hỗ trợ tổng hợp phương thức thanh toán theo dữ liệu có.
- Tính số còn nợ theo công thức được xác nhận.
- Phân biệt payment recorded và payment received.
- Xử lý missing/unknown payment method.
- Không tự xác minh chuyển khoản thực nhận nếu chưa có bank statement.
- Có golden tests cho TC rules đã duyệt.

### AUDIT-010 — Order classification

**Acceptance Criteria:**
- Thứ tự ưu tiên phân loại đúng theo policy đã duyệt.
- Cho phép manual classification khi có quyền.
- Không đủ dữ liệu thì trả CH01/unknown.
- Lưu reason/source cho kết quả phân loại.
- Không tự gán COD hoặc giao hàng thành trả chậm nếu policy chưa xác nhận.

---

# 7. Phase 4 — Session, configuration UI, review và export

| Task ID | Priority | Task | Dependency | Status |
|---|---|---|---|---|
| APP-001 | P1 | Implement workspace/session domain | FOUND-007 | SUPERSEDED 09/12/2026 (CR-018: phiên bản + lần chạy quy trình (CR-005)) |
| APP-002 | P1 | Implement create/list session UI | APP-001, FOUND-005 | SUPERSEDED 09/12/2026 (CR-018: danh sách quy trình (WF-166)) |
| APP-003 | P1 | Implement file import wizard | DATA-003..010, APP-002 | SUPERSEDED 09/12/2026 (CR-018: luồng nhập SQLite đã gỡ (CR-011, WF-115)) |
| APP-004 | P1 | Implement source profile management UI | DATA-001, DATA-006 | IN_REVIEW |
| APP-005 | P1 | Implement configuration draft/validate/activate | AUDIT-003, DATA-006 | SUPERSEDED 09/12/2026 (CR-018: phiên bản quy trình, không kích hoạt (CR-005)) |
| APP-006 | P1 | Bind session to immutable config version | APP-005 | SUPERSEDED 09/12/2026 (CR-018: lần chạy ghim phiên bản (WF-020)) |
| APP-007 | P1 | Implement run audit use case | AUDIT-012, APP-001 | SUPERSEDED 09/12/2026 (CR-018: chạy quy trình (WF-011…014)) |
| APP-008 | P1 | Implement session summary/dashboard | APP-007, AUDIT-013 | TODO |
| APP-009 | P1 | Implement findings list/filter | AUDIT-013 | IN_REVIEW |
| APP-010 | P1 | Implement finding detail/evidence view | AUDIT-011, APP-009 | IN_REVIEW |
| APP-011 | P1 | Implement review state transitions | APP-010 | IN_REVIEW |
| APP-012 | P1 | Implement review notes and history | APP-011 | IN_REVIEW |
| APP-013 | P1 | Implement Excel result export | APP-008..012 | TODO |
| APP-014 | P1 | Implement session history and rerun flow | APP-001, APP-007 | SUPERSEDED 09/12/2026 (CR-018: Lịch sử + Chạy lại (WF-021, WF-165)) |
| APP-015 | P1 | Implement audit trail for critical actions | FOUND-008, APP-005, APP-011 | TODO |
| APP-016 | P1 | End-to-end tests for complete review journey | APP-002..015 | TODO |
| APP-017 | P1 | Cửa sổ desktop mở lần đầu vừa màn hình (độ phân giải + scale factor), giao diện gọn khi cửa sổ thấp/hẹp | FOUND-010 | IN_REVIEW |
| LIC-002 | P1 | Dùng `license-format`, nhúng khóa công khai gốc (CR-020) | LIC-001 | IN_REVIEW (chờ owner UAT) |
| LIC-003 | P1 | Enum permission + mẫu vai trò (CR-020) | LIC-002 | IN_REVIEW (chờ owner UAT) |
| LIC-004 | P1 | Migration 0016/0017: kho vé, mốc đồng hồ, tài khoản bị chặn; tài khoản trong nhật ký (CR-020) | LIC-003 | IN_REVIEW (chờ owner UAT) |
| LIC-005 | P1 | Kiểm permission trong mọi lệnh Tauri (CR-020) | LIC-003, LIC-004 | IN_REVIEW (chờ owner UAT) |
| LIC-006 | P1 | UI: đăng nhập, chế độ chỉ xem, màn giấy phép (CR-020) | LIC-005, LIC-007 | IN_REVIEW (chờ owner UAT) |
| LIC-007 | P1 | Hộp thư `inbox` + làm mới vé (CR-020) | LIC-004 | IN_REVIEW (chờ owner UAT) |
| LIC-008 | P2 | Phát hành kèm manifest ký (CR-020) | LIC-007 | TODO — chuyển sang kế hoạch 4 cùng PSH (cần lệnh ký manifest trong `keytool`) |

### APP-003 — File import wizard

**Acceptance Criteria:**
- Người dùng chọn được loại nguồn và file.
- Có preview sheet/header/rows.
- Có mapping step.
- Có validation summary trước khi xác nhận import.
- Lỗi có hướng dẫn sửa.
- Không chạy audit nếu import chưa hợp lệ.

### APP-005 — Configuration lifecycle

**Acceptance Criteria:**
- Có Draft/Validated/Approved/Active lifecycle theo quyền.
- Validation lỗi ngăn kích hoạt.
- Mỗi lần thay đổi tạo version mới.
- Có thể xem diff/version history.
- Có rollback về version trước.
- Phiên đã chạy giữ config version ban đầu.

### APP-010 — Finding detail

**Acceptance Criteria:**
- Hiển thị rule ID/version và explanation.
- Hiển thị expected/actual/difference nếu áp dụng.
- Có source references để truy ngược.
- Hiển thị rõ insufficient data và not applicable.
- Không gán finding cho hóa đơn cụ thể nếu chỉ có chênh lệch tổng.

### APP-013 — Excel export

**Acceptance Criteria:**
- Có sheet tổng quan và các sheet chi tiết theo nhóm.
- Có rule ID, status, reason, source references.
- Kết quả export khớp dữ liệu phiên.
- Chống formula injection.
- Workbook xuất mở được bằng ứng dụng bảng tính phổ biến.

---

# 8. Phase 5 — Production hardening và UAT

| Task ID | Priority | Task | Dependency | Status |
|---|---|---|---|---|
| PROD-001 | P1 | Thiết lập permission model | APP-001, APP-005 | TODO |
| PROD-002 | P1 | Thiết lập backup/restore | FOUND-007 | TODO |
| PROD-003 | P1 | Security review file import/export | DATA-003, APP-013 | TODO |
| PROD-004 | P1 | Performance benchmark với file thực tế | DATA-016, AUDIT-014 | TODO |
| PROD-005 | P1 | UAT với kế toán | APP-016, DISC-012 | TODO |
| PROD-006 | P1 | Sửa lỗi UAT và regression | PROD-005 | TODO |
| PROD-007 | P1 | Viết user guide | APP-016 | TODO |
| PROD-008 | P1 | Viết operations/recovery guide | PROD-002 | TODO |
| PROD-009 | P1 | Build installer và release candidate | PROD-001..008 | TODO |
| PROD-010 | P1 | Production acceptance và release | PROD-009 | TODO |

**Release gate:**
- Không còn blocker nghiệp vụ.
- Golden tests pass.
- UAT được kế toán ký xác nhận.
- Backup/restore đã thử.
- Security review không còn issue nghiêm trọng.
- Có phương án rollback application/config.

---

# 9. Phase 6 — Extensible Audit Platform (developer preview)

Các task này chạy song song sau khi canonical contract được định nghĩa. Không được block MVP production.

| Task ID | Priority | Task | Dependency | Status |
|---|---|---|---|---|
| EXT-001 | P2 | Đặc tả canonical config package schema | DATA-001, APP-005 | TODO |
| EXT-002 | P2 | Implement config package export | EXT-001 | TODO |
| EXT-003 | P2 | Implement package importer | EXT-001 | TODO |
| EXT-004 | P2 | Implement schema/version compatibility validator | EXT-003 | TODO |
| EXT-005 | P2 | Implement rule compatibility report | AUDIT-004, EXT-004 | TODO |
| EXT-006 | P2 | Define workflow graph model | EXT-001 | TODO |
| EXT-007 | P2 | Implement workflow graph validator | EXT-006 | TODO |
| EXT-008 | P2 | Prototype visual workflow builder | EXT-006, FOUND-005 | TODO |
| EXT-009 | P2 | Define transformation node contract | EXT-006 | TODO |
| EXT-010 | P2 | Implement built-in transformation nodes | EXT-009 | TODO |
| EXT-011 | P2 | Define adapter SDK | EXT-001 | TODO |
| EXT-012 | P2 | Define extension permission model | EXT-011 | TODO |
| EXT-013 | P2 | Prototype isolated extension runtime | EXT-012 | TODO |
| EXT-014 | P2 | Implement package-to-workflow mapping | EXT-004, EXT-007 | TODO |
| EXT-015 | P2 | Cross-engine golden tests | EXT-005, EXT-014 | TODO |
| EXT-016 | P2 | Developer documentation and sample extension | EXT-011..015 | TODO |

**Developer preview exit criteria:**
- Import được config package có version.
- Compatibility report chỉ rõ supported/unsupported components.
- Workflow graph được validate.
- Chạy được workflow trên test fixtures.
- Extension runtime tách biệt với production application.
- Không có quyền production mặc định.
- Cross-engine golden tests pass với phần logic được hỗ trợ.

---

# 10. Phase 7 — Production migration readiness (chưa cam kết thời điểm)

| Task ID | Priority | Task | Dependency | Status |
|---|---|---|---|---|
| MIG-001 | P3 | Feature parity assessment | EXT-015 | TODO |
| MIG-002 | P3 | Security threat model và runtime review | EXT-013 | TODO |
| MIG-003 | P3 | Migration plan và compatibility policy | MIG-001 | TODO |
| MIG-004 | P3 | Backup/rollback migration rehearsal | MIG-003 | TODO |
| MIG-005 | P3 | UAT workflow builder với kế toán | MIG-001 | TODO |
| MIG-006 | P3 | Performance/stability validation | MIG-001, EXT-015 | TODO |
| MIG-007 | P3 | Controlled pilot rollout | MIG-002..006 | TODO |
| MIG-008 | P3 | Production cutover approval | MIG-007 | TODO |

**Không thực hiện cutover nếu thiếu bất kỳ release gate bắt buộc nào.** Configurable Application tiếp tục là production fallback cho đến khi có phê duyệt thay thế.

---

# 11. Mapping task với requirement

| Spec requirement | Task coverage |
|---|---|
| FR-SESSION-001 | APP-001, APP-002, APP-014 |
| FR-IMPORT-001..003 | DATA-001..005, DATA-010, APP-003 |
| FR-MAP-001 | DATA-006, DATA-007, APP-004 |
| FR-NORM-001 | DATA-008, DATA-009 |
| BC01–BC09 | AUDIT-005..007 |
| DG01–DG05 | AUDIT-008 |
| TC01–TC08 | AUDIT-009 |
| TN01–TN02, CH01 | AUDIT-010 |
| FR-REVIEW-001..004 | APP-009..012, APP-014 |
| FR-EXPORT-001 | APP-013 |
| Configuration lifecycle | APP-005, APP-006, EXT-001..005 |
| Traceability/auditability | DATA-014, AUDIT-011, APP-015 |
| Offline/security/reliability | FOUND-010, PROD-001..004 |
| Extensible platform | EXT-001..016, MIG-001..008 |

---

# 12. Sprint/release slicing đề xuất

Không gán thời lượng cố định trước khi biết quy mô đội ngũ và chất lượng file nguồn. Có thể chia theo các release slice sau:

| Slice | Nội dung | Demo/exit |
|---|---|---|
| Slice A | Desktop shell + session + SQLite | Tạo và xem session |
| Slice B | Import 2 file + preview + mapping | Import file mẫu, xem lỗi |
| Slice C | Canonical records + validation | Dữ liệu chuẩn có source references |
| Slice D | BC reconciliation | Đối chiếu được chỉ tiêu đã xác nhận |
| Slice E | DG/TC/TN rules | Các rule được duyệt chạy qua golden tests |
| Slice F | Review + export | Kế toán xử lý và xuất kết quả |
| Slice G | UAT + hardening | Release Configurable Application |
| Parallel track | Config package + workflow builder prototype | Developer preview, không production |

---

# 13. Task execution template cho AI agent

Sử dụng mẫu dưới đây khi giao từng task:

```text
You are implementing one task in a Specification-Driven Development project.

Read:
- spec.md
- plan.md
- tasks.md
- The exact task assigned below

Task:
- ID: <TASK-ID>
- Name: <TASK-NAME>

Requirements:
1. Do not invent business rules or source-file columns.
2. Follow the approved architecture and module boundaries.
3. Identify ambiguities and blockers before coding.
4. State the files/modules you intend to change.
5. Implement only the assigned task and its direct tests.
6. Do not change spec.md or plan.md silently.
7. Do not enable Pending Confirmation rules.
8. Do not add arbitrary code execution to configurable rules.
9. Run formatting, linting and relevant tests.
10. Report changed files, test commands/results, limitations and remaining risks.

Before implementation, return:
- Requirement IDs covered
- Acceptance criteria
- Dependencies/status
- Implementation approach
- Test plan
- Ambiguities/blockers

After approval, implement and verify.
```

---

# 14. Backlog governance

- Mỗi task phải có một owner chịu trách nhiệm review.
- Task quá lớn cần được tách trước khi giao cho agent.
- Không giao hai agent sửa cùng module/file đồng thời nếu không có phân công rõ.
- Mỗi task nên có branch/commit riêng hoặc phạm vi diff rõ.
- Nếu phát hiện requirement thiếu, tạo clarification issue và chuyển task sang `BLOCKED`.
- Khi spec thay đổi, cập nhật traceability và đánh giá task bị ảnh hưởng.
- Task mới phát sinh phải có ID và acceptance criteria.
- Không đánh dấu `DONE` chỉ vì agent báo code đã chạy.

**Kết thúc — TASKS v0.1.0**
---

# 15. Trạng thái triển khai hiện tại (04/12/2026)

Đã có bằng chứng chạy được cho MVP slice 1:

- `crates/audit-infrastructure`: schema 12 bảng, migration idempotent, mở file SQLite với WAL + foreign keys; 13 test.
- `crates/import-engine`: hai hàm nhập riêng cho báo cáo cuối ngày và chi tiết hóa đơn; giữ tiền INTEGER, số lượng TEXT, thiếu dữ liệu NULL, timestamp UTC+7; 19 test.
- `apps/desktop`: Tauri 2 shell với 6 command (`app_status`, hai import, ba danh sách đọc), React 19 ba tab, chọn tệp, tìm kiếm, trạng thái rỗng/lỗi; 3 test Rust + 12 test frontend; build TypeScript/Vite thành công.
- Chế độ trình duyệt dùng dữ liệu mẫu và được dán nhãn "Bản xem trước"; chỉ desktop ghi SQLite.

- Validation trước khi nhập (DATA-010, `IN_REVIEW`; FR-IMPORT-003, AC-IMPORT-001..005): mỗi loại tệp có hàm `validate_*` riêng, trả báo cáo lỗi/cảnh báo kèm sheet, dòng Excel (1-based) và cột (nhãn header hoặc chữ cột). Lỗi chặn nhập và không ghi gì: tệp không đọc được, thiếu header/cột bắt buộc, thiếu giá trị bắt buộc, ô tiền/số lượng/ngày không chuyển đổi được (trước đây ô tiền sai định dạng bị âm thầm thành `NULL`), lệch ngày tên tệp. Cảnh báo không chặn: dòng có dữ liệu nhưng thiếu mã, cùng mã hóa đơn nhưng khác `Thời gian`. Giao diện tự kiểm tra sau khi chọn tệp và khóa nút nhập khi có lỗi. Hai tệp thật 3.12.26: 0 lỗi, 0 cảnh báo.
- Phát hiện nhập trùng (DATA-011, `IN_REVIEW`; AGENTS.md §3 mục 12, §6): bước kiểm tra trước khi nhập so sánh với sổ, chỉ tính lô `COMPLETED`. Cùng nội dung SHA-256 với lô đã nhập → lỗi, chặn nhập. Cùng tên nhưng khác nội dung, đã có lô cùng loại cho cùng ngày, mã hóa đơn đã có trong sổ → cảnh báo, không gộp hay bỏ bản nào. Phụ thuộc DATA-003 chỉ mang tính hình thức: SHA-256 đã có từ `describe_file`, không cần workbook inspector.
- Error model và logging (FOUND-008, `IN_REVIEW`; AGENTS.md §6.3, §10): `ImportError`, `PersistError`, `MigrationError` có mã lỗi ổn định (`IMPORT_VALIDATION_FAILED`, `IMPORT_FILE_DATE_MISMATCH`, `DATABASE_ERROR`…). Mọi Tauri command trả `{code, message}` (hợp đồng giao diện 0.3.0); UI hiển thị kèm mã lỗi. Log file qua `tauri-plugin-log` (thư mục log của ứng dụng, Info trở lên, xoay vòng 5 × 5 MB, giờ máy): chỉ ghi loại tệp, tên tệp, mã lô, số đếm, thời lượng và mã lỗi; không ghi đường dẫn đầy đủ, giá trị ô hay nội dung thông báo lỗi. Có test kiểm tra log không chứa dữ liệu cá nhân. `schema_migrations.applied_at` từ nay ghi theo UTC+7 (dòng cũ giữ nguyên).
- Quy ước test và cấu trúc fixture (FOUND-009, `IN_REVIEW`; AGENTS.md §9): `docs/testing.md` mô tả quy trình RED→GREEN, các lớp test và nơi đặt, cách đặt tên, chính sách dữ liệu. `tests/fixtures/` và `tests/golden/` có README; mỗi case cần `manifest.json` ghim SHA-256 và khai báo `personal_data`; golden `APPROVED` cần `owner`, `approval_ref`, `approved_at`. `fixture_policy_test` chặn fixture bị sửa/thiếu/không khai báo. Security test cho workbook rỗng, cắt cụt, byte ngẫu nhiên, tệp không tồn tại và chuỗi giống công thức (lưu nguyên văn, không đánh giá). Chưa có golden case nào (chờ DISC-012); chưa có giới hạn kích thước tệp (spec chưa chốt).
- Smoke test khởi động/offline (FOUND-010, `IN_REVIEW`; plan.md §9.3, §10, §13 exit criteria Phase 1): app được dựng trên runtime giả lập của Tauri với đúng danh sách command, capabilities và cửa sổ thật, mở SQLite thật trong thư mục tạm, rồi gọi qua IPC: trạng thái → kiểm tra → nhập → xem → nhập trùng bị từ chối; mở lại sổ vẫn còn dữ liệu; command lạ và origin từ Internet bị chặn. Kiểm tra tĩnh: CSP chỉ cho phép chính ứng dụng, không có updater, quyền chỉ `core:default` và `dialog:default`, mã giao diện không chứa URL ngoài. Giới hạn: chưa tự động mở cửa sổ thật trên Windows; CI chỉ build `audit-desktop.exe`.
- Đối soát theo ngày (CR-001, chỉ thị chủ dự án 04/12/2026; `docs/change-requests/CR-001-owner-directed-audit-rules.md`): crate `audit-core` chạy BC01–BC05 (báo cáo cuối ngày ↔ chi tiết hóa đơn theo mã, cộng các dòng thanh toán nhiều phương thức), DG01 (không giảm cả dòng lẫn hóa đơn) và DG06 (sản phẩm SALE không giảm giá dòng). Mỗi kết quả có mã hóa đơn, dòng Excel ở từng tệp, sản phẩm, giá trị báo cáo/chi tiết/chênh lệch; lưu vào `audit_run`/`audit_finding` (migration 0002). Tab "04 Đối soát" chọn ngày, chạy và lọc theo quy tắc. Tệp thật 3.12.26: 0 lỗi, 8 chứng từ trả hàng ở mức thông tin. AUDIT-007/008 và APP-007 vẫn `IN_PROGRESS` vì mới có tập quy tắc của CR-001 (chưa có BC06–BC09, DG02–DG05, phiên rà soát); AUDIT-013, APP-009 `IN_REVIEW`.
- Xác minh kết quả đối soát (APP-010/011/012, `IN_REVIEW`; FR-REVIEW-001..004): bấm một kết quả để xem quy tắc + phiên bản, giải thích, giá trị báo cáo/chi tiết/chênh lệch, tệp nguồn, toàn bộ bill (dòng bị gắn cờ được tô) và các dòng báo cáo cuối ngày. Trạng thái dùng 4 giá trị có sẵn: Mới phát hiện / Đang xác minh / Đã xử lý / Không phải sai lệch; hai trạng thái đóng bắt buộc ghi chú. Mỗi lần đổi được ghi vào `audit_finding_event` (migration 0003, chỉ thêm, trigger chặn sửa/xóa). Còn thiếu so với FR-REVIEW-002: "Xác nhận có sai lệch" và "Chờ bổ sung dữ liệu" (cần đổi CHECK của `audit_finding.status`).
- Lịch sử đối soát (APP-014, `IN_PROGRESS`): danh sách các lần chạy theo ngày, mở lại kết quả đã lưu với trạng thái xác minh hiện tại mà không chạy lại; lần chạy mới không đụng kết quả cũ. Chưa có khái niệm phiên rà soát (APP-001).
- Từ khóa SALE cấu hình được (AC-DG-001/002, spec §10.2): bảng `sale_keyword_set` có phiên bản, chỉ thêm; kiểm tra hợp lệ trước khi lưu; khôi phục = lưu lại danh sách cũ thành phiên bản mới; mỗi lần đối soát ghi `keyword_set_version` và bằng chứng DG06 ghi từ khóa đã khớp.
- Câu hỏi mở cho DISC-009: báo cáo cuối ngày 3.12.26 liệt kê một số chứng từ hai lần (ví dụ `HD300293` dòng 127 và 288). Chưa coi là trùng cho đến khi kế toán xác nhận ý nghĩa.

Chưa làm trong slice này: rule engine, audit finding, preview/mapping tổng quát cho workbook lạ, export Excel, CI, logging, UAT. Các task tương ứng vẫn `TODO` hoặc `IN_PROGRESS`.
