# PLAN — PHẦN MỀM RÀ SOÁT HÓA ĐƠN KIOTVIET

| Thuộc tính | Giá trị |
|---|---|
| Dự án | Phần mềm rà soát hóa đơn KiotViet |
| Tài liệu | Technical & Delivery Plan |
| Phiên bản | 0.1.0 |
| Ngày | 04/12/2026 |
| Trạng thái | Draft — chờ duyệt cùng spec.md |
| Đầu vào | `spec.md` v0.1.0 |
| Phương pháp | Specification-Driven Development (SDD) |

> **Lưu ý:** Đây là kế hoạch kỹ thuật đề xuất để chuyển các yêu cầu trong `spec.md` thành giải pháp triển khai. Các lựa chọn công nghệ là baseline đề xuất, chưa phải quyết định bất biến. Cần xác nhận trước khi tạo repository và khóa implementation.

---

# 1. Mục tiêu và nguyên tắc triển khai

## 1.1. Mục tiêu

Xây dựng một ứng dụng desktop offline cho kế toán sử dụng trong production, đồng thời phát triển nền tảng mở rộng dành cho developer. Hai hướng dùng chung mô hình cấu hình chuẩn và hợp đồng dữ liệu để có thể chuyển đổi về sau mà không phải viết lại toàn bộ cấu hình nghiệp vụ.

## 1.2. Nguyên tắc kiến trúc

1. **Business-first:** Luồng production phải đơn giản, dễ hiểu, phù hợp người dùng không chuyên kỹ thuật.
2. **Configurable trước, extensible song song:** Configurable Application là sản phẩm production đầu tiên; Extensible Audit Platform chỉ chạy ở môi trường developer/test cho đến khi đạt điều kiện release.
3. **Shared contract:** Hai ứng dụng dùng chung canonical configuration model, schema, rule semantics và audit metadata.
4. **No arbitrary code in production configuration:** Người dùng nghiệp vụ chỉ cấu hình qua các thành phần được hỗ trợ.
5. **Deterministic audit:** Cùng dữ liệu, phiên bản cấu hình và phiên bản engine phải cho cùng kết quả.
6. **Traceability:** Mỗi kết quả truy ngược được về file, dòng/bản ghi, mapping, rule và version.
7. **Fail closed:** Cấu hình không hợp lệ, dữ liệu không đủ hoặc logic không tương thích thì không chạy/không kết luận.
8. **No silent mutation:** Không sửa file nguồn hoặc dữ liệu KiotViet.
9. **Incremental delivery:** Hoàn thiện vertical slice có thể kiểm thử trước khi mở rộng rule.
10. **Spec governs implementation:** Nếu implementation phát hiện spec mơ hồ, tạo clarification/change request; không tự ý diễn giải thành nghiệp vụ mới.

# 2. Kiến trúc tổng thể đề xuất

## 2.1. Sản phẩm và môi trường

| Thành phần | Mục đích | Người dùng | Trạng thái ban đầu |
|---|---|---|---|
| Configurable Application | Import, cấu hình, chạy audit, review, export | Kế toán/người quản trị nghiệp vụ | Production |
| Audit Core | Chuẩn hóa, tính toán, rule evaluation, reconciliation | Được gọi bởi ứng dụng | Production |
| Canonical Config Package | Định dạng cấu hình dùng chung | Cả hai nền tảng | Production contract |
| Extensible Audit Platform | Workflow builder, transformation pipeline, adapter/node extensions | Developer | Dev/Test only |
| Config Sync & Compatibility | Export/import, validate và đồng bộ cấu hình | Admin/Developer | Dev/Test trước; production rollout sau |

## 2.2. Logical architecture

```mermaid
flowchart TB
    subgraph Production["Production — Configurable Application"]
        UI["Desktop UI"]
        APP["Application Services"]
        IMPORT["Import & Validation"]
        MAP["Mapping & Normalization"]
        CORE["Audit Core"]
        REVIEW["Review & Export"]
        DB[("Local Database")]
        FILES[("Source Files / Artifacts")]
        UI --> APP
        APP --> IMPORT --> MAP --> CORE --> REVIEW
        APP <--> DB
        IMPORT --> FILES
        CORE <--> DB
        REVIEW --> FILES
    end

    subgraph Shared["Shared Contracts"]
        CONTRACT["Canonical Config Model"]
        SCHEMA["Canonical Data Schema"]
        RULE["Rule / Formula Semantics"]
        VERSION["Version & Compatibility Metadata"]
    end

    subgraph Dev["Developer Platform — Dev/Test only"]
        BUILDER["Visual Workflow Builder"]
        PIPELINE["Transformation Pipeline"]
        EXT["Adapter / Node Extensions"]
        RUNTIME["Extension Runtime"]
        VALIDATOR["Package Validator"]
        BUILDER --> PIPELINE --> RUNTIME
        EXT --> RUNTIME
        VALIDATOR --> RUNTIME
    end

    APP <--> CONTRACT
    CORE <--> SCHEMA
    CORE <--> RULE
    APP <--> VERSION
    Dev <--> Shared
    APP -->|"Export config package"| VALIDATOR
```

## 2.3. Boundary

- Desktop UI không chứa logic tính toán tài chính.
- Application Services điều phối use case và transaction.
- Importer chỉ đọc file và tạo raw records; không tự diễn giải nghiệp vụ.
- Mapping/Normalization biến raw records thành canonical records.
- Audit Core thuần logic, không phụ thuộc UI hoặc filesystem.
- Persistence chịu trách nhiệm lưu phiên, cấu hình, kết quả và audit trail.
- Exporter trình bày kết quả; không tự tính lại nghiệp vụ.
- Extension Runtime được cô lập khỏi production application trong giai đoạn đầu.

# 3. Tech stack baseline đề xuất

| Layer | Đề xuất | Lý do |
|---|---|---|
| Desktop shell | Tauri 2 | Desktop app nhẹ, hỗ trợ Windows/macOS |
| Core/backend | Rust | Kiểm soát kiểu dữ liệu, hiệu năng và xử lý file |
| Frontend | React + TypeScript | UI component ecosystem, dễ xây configuration builder |
| UI styling | Tailwind CSS + component library được chọn trong spike | Tốc độ phát triển và consistency |
| Local database | SQLite | Offline-first, phù hợp single-machine MVP |
| Database access | SQLx hoặc thư viện Rust tương đương | Typed queries/migrations |
| Excel import/export | Rust Excel reader/writer libraries được benchmark | Giữ xử lý dữ liệu trong core |
| Serialization | JSON cho package cấu hình; schema validation | Dễ versioning và trao đổi giữa hai app |
| Testing | Rust unit/integration tests; React component tests; E2E | Kiểm tra core, UI và luồng end-to-end |
| CI | GitHub Actions hoặc CI tương đương | Format, lint, test, build artifacts |

**Quyết định cần spike trước khi khóa:**
- Thư viện đọc/ghi Excel phải giữ được kiểu dữ liệu, ngày giờ, số tiền và workbook thực tế từ KiotViet.
- Kiểm tra khả năng xử lý file lớn và bộ nhớ.
- Kiểm tra Tauri plugin permissions, file-system access và auto-update policy nếu có.
- Chọn thư viện UI sau prototype configuration screens.
- Không dùng JavaScript `eval` hoặc cơ chế thực thi biểu thức tùy ý cho rule.

Nếu dự án đã có quyết định stack khác, cập nhật bảng này trước khi bắt đầu Phase 1.

# 4. Phân rã module

## 4.1. Configurable Application

| Module | Trách nhiệm | Không chịu trách nhiệm |
|---|---|---|
| Workspace & Session | Tạo/chọn kỳ, quản lý phiên rà soát | Tính toán rule |
| Source Profile | Lưu profile file, sheet, header và mapping | Đọc hiểu nghiệp vụ chưa được xác nhận |
| Import Engine | Đọc workbook, preview, kiểm tra cấu trúc | Tự sửa dữ liệu nguồn |
| Canonicalizer | Mapping, normalization, validation | Quyết định kết luận ngoài schema |
| Reconciliation | So sánh chỉ tiêu tổng hợp với dữ liệu tính lại | Tự suy ra hóa đơn gây lệch tổng |
| Rule Engine | Chạy rule/formula có kiểm soát | Chạy code tùy ý |
| Review Center | Danh sách cảnh báo, ghi chú, trạng thái | Sửa dữ liệu KiotViet |
| Export | Tạo workbook kết quả | Thay đổi kết quả audit |
| Configuration Manager | Draft, validate, activate, version, rollback | Chấp nhận cấu hình không tương thích |
| Audit Trail | Ghi nhận hành động và provenance | Ghi dữ liệu cá nhân không cần thiết |

## 4.2. Extensible Audit Platform

| Module | Trách nhiệm | Release ban đầu |
|---|---|---|
| Workflow Builder | Kéo thả node và nối luồng | Developer preview |
| Transformation Pipeline | Chuỗi biến đổi dữ liệu | Developer preview |
| Adapter SDK | Hợp đồng adapter nguồn dữ liệu | Internal |
| Node SDK | Hợp đồng node xử lý | Internal |
| Extension Runtime | Thực thi extension có sandbox/permission | Local dev/test |
| Workflow Validator | Validate graph, schema và dependency | Internal |
| Config Package Importer | Nhập package từ Configurable Application | Dev/test |
| Compatibility Checker | Kiểm tra phiên bản và thành phần được hỗ trợ | Dev/test |
| Promotion Manager | Đưa workflow/config đã duyệt lên môi trường đích | Chưa production |

Không phát triển marketplace hoặc tải extension từ bên thứ ba trong MVP.

# 5. Mô hình dữ liệu miền

## 5.1. Entity/logical aggregate dự kiến

| Entity | Mục đích | Dữ liệu quan trọng |
|---|---|---|
| AuditWorkspace | Phạm vi làm việc | id, name, created_at |
| AuditSession | Một lần rà soát | id, period, status, created_at |
| SourceFile | Metadata file nguồn | id, session_id, source_type, file_hash, file_name |
| SourceProfile | Cấu hình định dạng nguồn | id, source_type, version |
| SchemaDefinition | Định nghĩa trường chuẩn | id, schema_version |
| FieldMapping | Mapping cột nguồn | source_column, target_field, transform |
| ImportBatch | Một lần đọc/import file | id, file_id, status, row_count |
| CanonicalRecord | Bản ghi đã chuẩn hóa | record_type, business_key, payload |
| ConfigPackage | Gói cấu hình có version | id, version, compatibility |
| RuleDefinition | Định nghĩa rule | rule_id, version, severity, enabled |
| RuleExecution | Một lần chạy rule | session_id, rule_version, status |
| AuditFinding | Cảnh báo/kết quả | rule_id, subject_ref, values, status |
| ReviewAction | Hành động xác minh | finding_id, actor, action, note |
| ExportArtifact | File xuất | session_id, artifact_path, created_at |
| AuditEvent | Sự kiện truy vết | actor, event_type, timestamp, metadata |

Đây là mô hình logic; schema vật lý, quan hệ và index sẽ được chốt trong design review.

## 5.2. Canonical transaction model

Không xây canonical model dựa trên giả định file nguồn luôn có một dòng cho một hóa đơn. Tách các khái niệm tối thiểu:

- `Invoice`: thông tin cấp hóa đơn.
- `InvoiceLine`: sản phẩm/dịch vụ thuộc hóa đơn.
- `Payment`: giao dịch thanh toán; cho phép nhiều lần thanh toán nếu nguồn hỗ trợ.
- `PaymentAllocation`: liên kết thanh toán với hóa đơn nếu cần.
- `Refund/Return`: trả hàng/hoàn tiền nếu dữ liệu nguồn thể hiện được.
- `DailySummary`: chỉ tiêu tổng hợp theo kỳ và chiều báo cáo.
- `SourceReference`: liên kết về file, sheet, dòng và cột gốc.

Các trường chưa có trong file nguồn phải nullable/unknown theo semantics rõ ràng; không tự điền 0.

## 5.3. Tiền và ngày giờ

- Số tiền được biểu diễn bằng integer theo đơn vị nhỏ nhất phù hợp với VND (không dùng floating point cho phép tính tiền).
- Đơn vị tiền tệ phải được ghi rõ.
- Ngày giờ lưu theo giá trị chuẩn cùng timezone/source semantics.
- Không tự chuyển ngày của hóa đơn sang kỳ khác nếu chưa có quy tắc kế toán.
- Cách làm tròn phải là policy được xác nhận và versioned.

# 6. Canonical Configuration Model

## 6.1. Các thành phần

```text
ConfigPackage
 ├── package_id
 ├── package_version
 ├── schema_version
 ├── engine_compatibility
 ├── source_definitions[]
 ├── schema_definitions[]
 ├── mappings[]
 ├── normalizations[]
 ├── formulas[]
 ├── rules[]
 ├── reconciliations[]
 ├── workflows[]
 └── dependencies[]
```

## 6.2. Rule representation

Rule production dùng declarative expression tree/DSL giới hạn, không dùng source code tự do.

Các operator được hỗ trợ cần có allowlist, ví dụ:
- Comparison: `eq`, `neq`, `gt`, `gte`, `lt`, `lte`.
- Boolean: `and`, `or`, `not`.
- Arithmetic: `add`, `subtract`, `multiply`, `divide`.
- Null handling: `is_null`, `is_not_null`, `coalesce` với semantics được định nghĩa.
- String: `contains`, `starts_with`, `matches_configured_keyword` với giới hạn rõ ràng.
- Aggregation: `sum`, `count`, `distinct_count`, `group_by` trên schema đã cho phép.

Không hỗ trợ:
- `eval`, shell command, dynamic library loading.
- Network access từ rule.
- File-system access từ rule.
- Vòng lặp không giới hạn hoặc recursion tùy ý.
- Truy cập dữ liệu ngoài scope được cấp.

## 6.3. Versioning và lifecycle

Trạng thái cấu hình:
1. Draft.
2. Validated.
3. Approved.
4. Active.
5. Deprecated.
6. Archived.

Mỗi phiên audit lưu snapshot/reference bất biến của package version và engine version. Thay đổi config tạo version mới, không cập nhật ngược kết quả cũ.

# 7. Import, mapping và normalization pipeline

## 7.1. Pipeline

```mermaid
flowchart LR
    A["Select workbook"] --> B["Workbook inspection"]
    B --> C["Sheet/header selection"]
    C --> D["Preview raw rows"]
    D --> E["Field mapping"]
    E --> F["Type conversion"]
    F --> G["Normalization"]
    G --> H["Validation"]
    H --> I{"Valid?"}
    I -->|Yes| J["Canonical records"]
    I -->|No| K["Import error report"]
```

## 7.2. Quy tắc xử lý

- Giữ raw value và source reference để phục vụ truy vết.
- Không overwrite raw data bằng canonical value.
- Phân biệt `missing`, `blank`, `invalid`, `zero`, `not_applicable`.
- Mapping không rõ ràng phải yêu cầu người dùng chọn.
- Lỗi theo dòng/cột phải hiển thị được vị trí nguồn.
- File hash dùng để cảnh báo nhập trùng; không tự động bỏ qua file chỉ dựa vào tên.
- Import lại cùng file phải có hành vi xác định: cảnh báo trùng, cho phép tạo phiên mới theo quyền/chính sách.
- Workbook nguồn được giữ nguyên.

# 8. Audit execution design

## 8.1. Execution stages

1. Validate session inputs.
2. Resolve immutable config snapshot.
3. Validate schema compatibility.
4. Build canonical datasets.
5. Compute supported derived fields.
6. Execute reconciliation rules.
7. Execute discount rules.
8. Execute payment/debt rules.
9. Execute order classification rules.
10. Persist findings and execution metadata.
11. Mark session completed/failed.
12. Generate summary and exportable result set.

## 8.2. Finding contract

Mỗi finding tối thiểu cần:

```json
{
  "finding_id": "stable-id",
  "session_id": "session-id",
  "rule_id": "BC02",
  "rule_version": 1,
  "status": "warning",
  "subject_type": "daily_summary",
  "subject_ref": "source-reference",
  "expected_value": 1000000,
  "actual_value": 980000,
  "difference": -20000,
  "reason_code": "TOTAL_MISMATCH",
  "explanation": "Giá trị tính từ hóa đơn khác báo cáo",
  "evidence_refs": [],
  "config_version": "1.0.0"
}
```

Đây là contract minh họa, không phải schema cuối cùng. Trường dữ liệu và trạng thái phải thống nhất với spec và test cases.

## 8.3. Determinism

- Rule engine không phụ thuộc thời gian hệ thống trừ khi rule khai báo rõ.
- Không dùng random values trong tính toán nghiệp vụ.
- Sắp xếp kết quả ổn định.
- Version hóa rounding, null handling và normalization.
- Lưu engine version và config snapshot/reference.
- Có golden test để bảo đảm cùng input/config cho cùng output.

# 9. Persistence, file handling và backup

## 9.1. Dữ liệu cần lưu

- Workspace/session metadata.
- File metadata và hash.
- Source profile và mapping versions.
- Config package versions.
- Canonical data hoặc dữ liệu trung gian cần thiết để tái hiện kết quả.
- Rule execution và findings.
- Review actions.
- Export metadata.
- Audit events.

## 9.2. File storage

- Database lưu metadata; file gốc và artifact có vùng lưu riêng.
- Không lưu đường dẫn tuyệt đối làm định danh duy nhất.
- Xử lý trường hợp file bị di chuyển/mất.
- Có chính sách retention và backup được cấu hình.
- Không tự xóa file nguồn trước khi hết thời hạn lưu hoặc có xác nhận.

## 9.3. Offline

- Luồng import, audit, review và export không yêu cầu Internet.
- Không gửi file kế toán ra dịch vụ cloud trong MVP.
- Update ứng dụng nếu có phải tách khỏi luồng audit và không bắt buộc để sử dụng offline.

# 10. Security và trust boundaries

- Tauri capabilities chỉ cấp quyền cần thiết.
- Frontend không được truy cập tùy ý filesystem.
- Backend command phải validate input.
- File Excel được xem là dữ liệu không tin cậy.
- Không chạy macro hoặc nội dung active trong workbook.
- Export phải chống spreadsheet formula injection.
- Không log dữ liệu cá nhân/nhạy cảm nếu không cần thiết.
- Extension Runtime không được chia sẻ quyền với production core.
- Developer extension phải khai báo permissions và dependencies.
- Trước khi đưa runtime vào production cần threat model, sandbox validation, resource limits và security review.

# 11. Đồng bộ Configurable Application sang Extensible Platform

## 11.1. Luồng đề xuất

1. Người quản trị export một Config Package version.
2. Package được serialize theo format có version.
3. Extensible Platform import package vào staging.
4. Validator kiểm tra schema, rule operators, dependencies và engine compatibility.
5. Hệ thống tạo compatibility report.
6. Developer có thể chuyển package thành workflow graph hoặc dùng trực tiếp phần tương thích.
7. Chạy test trên dữ liệu giả lập/được phép.
8. Lưu mapping giữa package version và workflow version.

## 11.2. Quy tắc đồng bộ

- Ban đầu chỉ hỗ trợ **một chiều Configurable Application → Extensible Platform**.
- Không ghi ngược thay đổi từ developer platform vào production config.
- Thành phần không hỗ trợ phải được báo rõ; không tự bỏ qua.
- Package import phải idempotent theo package ID/version.
- Không đồng bộ dữ liệu giao dịch mặc định.
- Mọi import/export có checksum, version và audit event.
- Rollback về package version trước phải được hỗ trợ ở môi trường đích.

## 11.3. Điều kiện cho đồng bộ ngược

Chỉ xem xét sau khi:
- Canonical model ổn định.
- Có conflict resolution.
- Có ownership rõ ràng.
- Có approval workflow.
- Có migration/rollback.
- Có test tương thích giữa hai engine.

# 12. Kiểm thử và xác minh

## 12.1. Test pyramid

| Loại test | Mục tiêu |
|---|---|
| Unit | Công thức, parser, normalization, rule operators |
| Property-based | Tính chất số học, null semantics, grouping |
| Golden tests | Input/output chuẩn được kế toán xác nhận |
| Integration | Import → canonicalization → audit → persistence |
| Contract tests | Config package, schema, finding contract |
| UI tests | Mapping, review, configuration workflows |
| E2E | Luồng tạo phiên đến export |
| Regression | Không làm thay đổi kết quả đã baseline |
| Security tests | File không tin cậy, permission, formula injection |
| Performance tests | File lớn, nhiều rule, bộ nhớ và thời gian |

## 12.2. Golden dataset

Kế toán cần cung cấp hoặc xác nhận:
- File mẫu hợp lệ.
- File có hóa đơn nhiều dòng.
- Hóa đơn hủy/trả hàng/hoàn tiền.
- Giao dịch thanh toán nhiều phương thức.
- Đơn còn nợ/đơn thanh toán nhiều lần.
- Giảm giá dòng và giảm giá hóa đơn.
- Sản phẩm SALE và trường hợp giá bán đã là giá SALE.
- Dữ liệu lệch kỳ.
- Dữ liệu thiếu/không hợp lệ.

Mỗi fixture phải có expected result đã được nghiệp vụ duyệt. Không lấy dữ liệu chưa được gán nhãn làm chuẩn nghiệm thu.

## 12.3. Definition of Done chung

Một task chỉ Done khi:
- Acceptance criteria liên quan được đáp ứng.
- Có test phù hợp và test pass.
- Không làm hỏng test hiện có.
- Error handling và logging phù hợp.
- Không tạo side effect lên file nguồn.
- Tài liệu/contract được cập nhật nếu có thay đổi.
- Code review hoàn tất.
- Không còn blocker hoặc security issue chưa được chấp thuận.

# 13. Kế hoạch triển khai theo phase

## Phase 0 — Discovery và xác nhận nghiệp vụ

**Mục tiêu:** Loại bỏ blocker từ spec trước khi triển khai rule tài chính.

Deliverables:
- Hai file Excel mẫu đã ẩn dữ liệu không cần thiết.
- Data dictionary cho từng nguồn.
- Mapping sơ bộ và định nghĩa kỳ.
- Quy tắc hóa đơn hủy/trả hàng/hoàn tiền.
- Định nghĩa doanh thu, giảm giá, thanh toán, công nợ.
- Golden dataset và expected outputs.
- Spec v1.0 được duyệt.

Exit criteria:
- Không còn blocker ảnh hưởng tính đúng đắn của MVP.
- Các rule chưa được xác nhận được loại khỏi MVP hoặc được đánh dấu không kích hoạt.

## Phase 1 — Technical foundation

**Mục tiêu:** Tạo desktop shell, core và persistence tối thiểu.

Deliverables:
- Repository và build pipeline.
- Tauri desktop shell.
- React/TypeScript UI shell.
- Rust core crate.
- SQLite migrations.
- Logging/error model.
- CI chạy format, lint và tests.

Exit criteria:
- App khởi chạy offline trên OS mục tiêu.
- Core tests và CI pass.
- Có thể tạo và đọc workspace/session thử nghiệm.

## Phase 2 — Import & canonical data

**Mục tiêu:** Nhập hai nguồn Excel và tạo dữ liệu chuẩn có truy vết.

Deliverables:
- Workbook inspector.
- Sheet/header selection.
- Preview.
- Source profiles.
- Field mapping.
- Normalization.
- Validation report.
- Canonical invoice/line/payment/summary records theo file thực tế.

Exit criteria:
- Hai file mẫu được import đúng.
- Lỗi hiển thị theo vị trí.
- Raw values và source references được giữ.
- Chưa chạy rule tài chính khi mapping/schema chưa được xác nhận.

## Phase 3 — Audit Core MVP

**Mục tiêu:** Hoàn thành engine và các rule đã được duyệt.

Thứ tự:
1. Arithmetic primitives và money policy.
2. Reconciliation BC.
3. Discount DG.
4. Payment/debt TC.
5. Order classification TN/CH.
6. Finding persistence và deterministic replay.

Exit criteria:
- Golden tests pass.
- Mỗi finding có evidence/source references.
- Rule chưa được xác nhận không được activate.
- Không có kết luận vượt quá dữ liệu.

## Phase 4 — Review, export và production hardening

**Mục tiêu:** Hoàn thiện trải nghiệm kế toán và đưa Configurable Application vào production.

Deliverables:
- Dashboard/session view.
- Findings list/detail.
- Review states và notes.
- Excel export.
- Configuration lifecycle.
- Backup/restore.
- Permission model.
- User acceptance test.
- Installer/release package.

Exit criteria:
- Kế toán thực hiện được một kỳ rà soát hoàn chỉnh.
- Nghiệm thu bằng bộ dữ liệu thật đã ẩn thông tin cần thiết.
- Backup/restore được kiểm thử.
- Không còn lỗi nghiêm trọng.
- Tài liệu vận hành được bàn giao.

## Phase 5 — Extensible Platform developer preview

**Mục tiêu:** Xây nền tảng mở rộng song song, không ảnh hưởng production app.

Deliverables:
- Canonical config package importer/exporter.
- Schema/rule compatibility validator.
- Workflow graph model.
- Visual workflow builder prototype.
- Transformation nodes.
- Adapter/Node SDK.
- Extension runtime prototype với sandbox/permissions.
- Test harness và sample extensions.

Exit criteria:
- Import được config package từ Configurable Application.
- Hiển thị đầy đủ compatibility report.
- Workflow có thể chạy trên test data.
- Runtime không có quyền production.
- Có test isolation và resource limits ở mức prototype.

## Phase 6 — Production readiness và migration

**Mục tiêu:** Chỉ thay thế Configurable Application khi Extensible Platform đã đạt tiêu chí tương đương hoặc tốt hơn.

Điều kiện bắt buộc:
- Feature parity với các luồng production đang dùng.
- Canonical config tương thích và migration không mất cấu hình.
- Golden tests và regression tests pass.
- Security/threat model được duyệt.
- Backup, rollback và disaster recovery được thử.
- User acceptance test với kế toán.
- Performance và stability đạt ngưỡng đã thống nhất.
- Có kế hoạch rollout theo nhóm người dùng và phương án quay lại app cũ.
- Có phê duyệt production release.

Không đặt lịch thay thế cố định trước khi đạt các exit criteria.

# 14. Rủi ro và phương án giảm thiểu

| ID | Rủi ro | Ảnh hưởng | Giảm thiểu |
|---|---|---|---|
| R-01 | File KiotViet thay đổi cấu trúc | Import sai hoặc fail | Source profile versioning, fixture regression |
| R-02 | Chỉ tiêu báo cáo không cùng định nghĩa | Sai kết luận đối chiếu | Data dictionary và kế toán xác nhận |
| R-03 | Hóa đơn nhiều dòng bị cộng trùng | Sai doanh thu/số lượng | Canonical Invoice + InvoiceLine và grouping tests |
| R-04 | Hủy/trả hàng/hoàn tiền chưa rõ | Sai kỳ và tổng tiền | Block rule liên quan cho đến khi xác nhận |
| R-05 | Floating point gây sai tiền | Chênh lệch số học | Integer money representation |
| R-06 | Config quá linh hoạt | Người dùng cấu hình sai | Allowlisted operators, validation, preview, approval |
| R-07 | Config và workflow engine lệch semantics | Kết quả khác nhau | Shared contracts và cross-engine golden tests |
| R-08 | Extension có quyền quá rộng | Rủi ro dữ liệu/hệ thống | Sandbox, permissions, runtime isolation |
| R-09 | Developer platform kéo dài | Trì hoãn MVP | Tách release train, không block production app |
| R-10 | File lớn làm chậm/crash | Gián đoạn vận hành | Benchmark sớm, streaming/chunking nếu cần |
| R-11 | Người dùng không hiểu cảnh báo | Xử lý sai | Explanation, evidence, UAT |
| R-12 | Backup không dùng được | Mất lịch sử | Restore drill định kỳ |

# 15. Quyết định kỹ thuật cần chốt

| ID | Quyết định | Đề xuất hiện tại | Khi nào phải chốt |
|---|---|---|---|
| ADR-001 | Desktop framework | Tauri 2 | Trước Phase 1 |
| ADR-002 | Core language | Rust | Trước Phase 1 |
| ADR-003 | Frontend | React + TypeScript | Trước Phase 1 |
| ADR-004 | Local database | SQLite | Trước Phase 1 |
| ADR-005 | Excel library | Chọn sau benchmark file thật | Phase 0–1 |
| ADR-006 | Canonical config serialization | Versioned JSON package | Trước Phase 2 |
| ADR-007 | Rule expression | Allowlisted declarative AST | Trước Phase 3 |
| ADR-008 | Extension isolation | Separate runtime, deny-by-default | Trước Phase 5 |
| ADR-009 | Sync direction | Configurable → Extensible | Trước Phase 5 |
| ADR-010 | Multi-user support | Chưa nằm trong baseline offline single-user | Cần xác nhận vận hành |

Mỗi ADR cần ghi context, options, decision, consequences và status.

# 16. Release strategy

## 16.1. Release tracks

- `production`: Configurable Application đã được nghiệm thu.
- `developer-preview`: Extensible Audit Platform, chỉ dùng dữ liệu test hoặc dữ liệu được phê duyệt.
- `candidate`: Bản kiểm thử tích hợp trước khi promotion.

## 16.2. Versioning

- Application version độc lập với config package version.
- Schema version độc lập với rule version.
- Workflow version độc lập với extension version.
- Mọi package cần khai báo compatibility range.
- Breaking change phải có migration path hoặc bị từ chối import.

## 16.3. Rollback

- Có thể quay lại application release trước.
- Có thể chọn config package version trước.
- Không xóa session/result cũ khi rollback.
- Nếu migration dữ liệu không thể đảo ngược, phải có backup và quy trình phục hồi đã kiểm thử.

# 17. Deliverables

| Deliverable | File/Artifact |
|---|---|
| Business/spec baseline | `spec.md` |
| Technical plan | `plan.md` |
| Implementation backlog | `tasks.md` |
| Architecture decisions | `docs/adr/ADR-*.md` |
| Domain model | `docs/domain/` |
| Canonical config schema | `schemas/config-package/` |
| Rule semantics | `docs/rules/` |
| Test fixtures | `tests/fixtures/` |
| Golden expected results | `tests/golden/` |
| User guide | `docs/user-guide/` |
| Operations guide | `docs/operations/` |
| Release notes | `CHANGELOG.md` |

# 18. Điều kiện chuyển sang Tasks

Có thể bắt đầu task kỹ thuật nền tảng sau khi:
- Spec được chủ dự án duyệt.
- Stack baseline được chấp thuận hoặc ADR được thay thế.
- OS mục tiêu được xác nhận.
- Có file mẫu hoặc mock fixtures được xác định rõ.

Không bắt đầu implement rule tài chính nếu:
- Chưa có định nghĩa trường/công thức.
- Chưa có expected result.
- Chưa xử lý semantics của hóa đơn hủy/trả hàng/hoàn tiền liên quan.

---

**Kết thúc — PLAN v0.1.0**
