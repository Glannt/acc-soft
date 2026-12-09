# Kế hoạch triển khai — Audit Workflow

| Thuộc tính | Giá trị |
|---|---|
| Mã tài liệu | WF-PLAN-001 |
| Phiên bản | 0.10.0 (Draft) — thêm W8 (CR-003) 06/12/2026 |
| Ngày | 2026-12-04 |
| Đặc tả | [`audit-workflow-spec.md`](audit-workflow-spec.md) |
| Quyết định | [`ADR-011`](../adr/ADR-011-audit-workflow-engine.md) (Proposed) |

## 1. Hiện trạng làm nền

Những gì đã có và sẽ được bọc thành node, **không viết lại**:

| Thành phần | Mã nguồn | Thành node |
|---|---|---|
| Kiểm tra tệp | `import_engine::{daily_summary,invoice_detail}::validate_range` | `import.validate` |
| Chống nhập trùng | `import_engine::duplicates` | `import.duplicate_check` |
| Đọc + ghi sổ | `import_engine::persist::import_*` | `import.map_columns` + `import.persist` |
| Quy tắc CR-001 | `audit_core::rules::{reconcile, check_discounts}` | `rule.bc_reconcile`, `rule.dg01_*`, `rule.dg06_*` |
| Lưu kết quả | `audit_core::repository::run_audit` (phần store) | `output.store_run` |
| Xác minh, lịch sử | APP-010/011/012/014 | dùng lại nguyên vẹn |

Điểm phải làm trước: **source profile + mapping** (DATA-001/006). Hiện bộ đọc dò cột cố định (xem mục 6), nên `import.map_columns` cần một mô hình mapping có phiên bản để workflow thay nguồn mà không sửa code.

## 2. Kiến trúc

```mermaid
flowchart TB
    subgraph UI["apps/desktop (React)"]
        CANVAS["Workflow canvas<br/>(@xyflow/react, MIT)"]
        RUNS["Run inspector"]
    end
    subgraph Core["crates/workflow-engine (Rust, mới)"]
        MODEL["Model + JSON schema<br/>(ADR-006)"]
        VALID["Validator: DAG, kiểu cổng, tham số"]
        EXEC["Executor: topo order, node runs"]
        CATALOG["Node catalog (đóng)"]
    end
    subgraph Existing["Crates hiện có"]
        IE["import-engine"]
        AC["audit-core"]
        AI["audit-infrastructure (migrations)"]
    end
    CANVAS -->|Tauri commands| MODEL
    RUNS --> EXEC
    MODEL --> VALID --> EXEC --> CATALOG
    CATALOG --> IE
    CATALOG --> AC
    EXEC --> AI
```

Nguyên tắc:
- `workflow-engine` không biết công thức kế toán; mỗi node gọi hàm đã có của `import-engine`/`audit-core`.
- Node là **enum Rust đóng** (`NodeKind`), không nạp plugin, không đánh giá chuỗi lệnh.
- Dữ liệu giữa node truyền trong bộ nhớ của một lần chạy; chỉ kết quả và nhật ký được ghi xuống SQLite.
- Mọi bảng mới chỉ thêm (append-only) giống `audit_finding_event`.

### 2.1. Lược đồ dữ liệu dự kiến (migration 0004+)

| Bảng | Cột chính |
|---|---|
| `workflow` | `id`, `name`, `created_at` |
| `workflow_version` | `workflow_id`, `version`, `status` (`DRAFT`/`ACTIVE`/`RETIRED`), `definition_json` (+ `schema_version`), `sha256`, `note`, `created_at` |
| `workflow_run` | `id`, `workflow_id`, `version`, `business_date`, `trigger`, `status` (`RUNNING`/`COMPLETED`/`PARTIAL`/`FAILED`), `started_at`, `completed_at`, `audit_run_id` |
| `workflow_node_run` | `run_id`, `node_id`, `node_kind`, `status` (`SUCCEEDED`/`FAILED`/`SKIPPED`/`INSUFFICIENT_DATA`), `started_at`, `duration_ms`, `records_in`, `records_out`, `error_code` |

## 3. Giai đoạn và task

Mỗi task theo quy trình hiện tại: test đỏ trước, nhánh riêng, PR vào `dev`, CI xanh.

### W0 — Hợp đồng (trước khi code)

| ID | Task | Phụ thuộc | Tiêu chí nghiệm thu |
|---|---|---|---|
| WF-001 | Duyệt WF-SPEC-001 và ADR-011 | — | Chủ dự án duyệt; câu hỏi WF-Q1..Q5 có câu trả lời hoặc được hoãn rõ. **Một phần**: WF-Q1..Q5 đã trả lời (WF-Q1: tệp trả hàng chuẩn 05/12/2026, chủ dự án nhắc lại 09/12/2026); chủ dự án cho làm tiếp (04/12/2026); ADR-011 vẫn Proposed |
| WF-002 | JSON schema cho workflow + kiểu dữ liệu cổng (ADR-006) | WF-001 | Schema có `schema_version`; ví dụ "Đối soát ngày" hợp lệ; ví dụ sai bị từ chối. **IN_REVIEW**: `docs/workflow/workflow.schema.json`, mẫu `crates/workflow-engine/templates/daily-audit.json` (bước 1, 2, 4); 07/12/2026: mẫu này gỡ theo CR-005 (WF-094), ví dụ hợp lệ nay là `crates/workflow-engine/tests/fixtures/reconcile_and_check.json` |
| WF-003 | Source profile + mapping có phiên bản (DATA-001/006) cho 2 tệp hiện có, **và cặp đối soát do người dùng chọn** | WF-001 | Bộ đọc dùng profile thay vì dò cột cố định; 2 tệp 3.12.26 cho kết quả **y hệt** hiện tại. **IN_REVIEW**: xem mục 7 |

### W1 — Lõi chạy, chưa có giao diện

| ID | Task | Phụ thuộc | Tiêu chí nghiệm thu |
|---|---|---|---|
| WF-010 | Crate `workflow-engine`: model, parse, validator (DAG, kiểu cổng, tham số) | WF-002 | Test: chu trình, sai kiểu, thiếu tham số, node lạ đều bị từ chối kèm vị trí. **IN_REVIEW**: mục 8 |
| WF-011 | Executor: thứ tự topo, `SKIPPED` khi đầu vào lỗi, `PARTIAL`/`FAILED` | WF-010 | Test: lỗi ở một nhánh không chặn nhánh độc lập; kết quả xác định. **IN_REVIEW**: mục 9 |
| WF-012 | Bọc node có sẵn: source, import.*, rule.*, flow.*, output.store_run | WF-011, WF-003 | Workflow mẫu chạy trên 2 tệp 3.12.26 cho **đúng** các kết quả của `run_audit` hiện tại. **IN_REVIEW**: 11 kết quả (8 trả hàng BC01 + 3 RT01, 1 lỗi) trùng `run_audit` — con số đổi so với ban đầu vì đã thêm bước 4 (RT01) |
| WF-013 | Migration 0006 + lưu `workflow_run`/`workflow_node_run`, append-only | WF-011 | Trigger chặn UPDATE/DELETE nhật ký; liên kết `audit_run_id`. **IN_REVIEW**: mục 10 |
| WF-014 | Seed workflow mẫu "Đối soát ngày" `ACTIVE`; tab Đối soát chạy qua workflow | WF-012, WF-013 | Smoke IPC hiện có vẫn xanh; người dùng không thấy khác biệt. **IN_REVIEW**: mục 10 |

### W2 — Phiên bản và vòng đời

| ID | Task | Phụ thuộc | Tiêu chí nghiệm thu |
|---|---|---|---|
| WF-020 | Lưu phiên bản, `DRAFT`→`ACTIVE`→`RETIRED`, khôi phục | WF-013 | Một `ACTIVE`/workflow; bản `DRAFT` không chạy production. **IN_REVIEW**: mục 11 |
| WF-021 | Lần chạy ghi phiên bản workflow + từ khóa + quy tắc + SHA-256 nguồn | WF-020 | Chạy lại lần cũ với cùng đầu vào cho cùng kết quả. **IN_REVIEW**: mục 11 |

### W3 — Giao diện xem và quan sát

| ID | Task | Phụ thuộc | Tiêu chí nghiệm thu |
|---|---|---|---|
| WF-030 | Tab "Workflow": canvas chỉ xem (@xyflow/react) | WF-014 | Hiển thị workflow mẫu; kiểm tra offline (không URL ngoài) vẫn xanh. **IN_REVIEW**: mục 12 — sơ đồ SVG tự vẽ, chưa thêm @xyflow/react |
| WF-031 | Run inspector: trạng thái, thời gian, số bản ghi từng node; mở kết quả của node quy tắc | WF-030 | Log node không chứa giá trị ô (test giống `logging_test`). **IN_REVIEW**: mục 12 |

### W4 — Sửa workflow

| ID | Task | Phụ thuộc | Tiêu chí nghiệm thu |
|---|---|---|---|
| WF-040 | Kéo thả node, nối cổng, sửa tham số, kiểm tra trực tiếp | WF-030, WF-020 | Lỗi kiểm tra hiện ngay trên node; bàn phím dùng được. **IN_REVIEW**: mục 13 — vẫn SVG tự vẽ, không thêm thư viện |
| WF-041 | Nhân bản / đổi tên / so sánh hai phiên bản | WF-040 | Diff hiển thị node/cạnh/tham số thay đổi. **IN_REVIEW**: mục 13 |

### W4.1 — Giao diện cho người không chuyên (WF-FR-007, góp ý 05/12/2026)

| ID | Task | Phụ thuộc | Tiêu chí nghiệm thu |
|---|---|---|---|
| WF-042 | Bố cục trình sửa: sơ đồ rộng hết khung; danh mục bước là thanh bên đóng/mở (hamburger / fries); thuộc tính chỉ hiện khi chọn; nút "Giải thích" mở popover không làm mờ sơ đồ; "Thôi" → "Hủy" | WF-040 | Kéo từ thanh bên vào sơ đồ vẫn được; popover đóng bằng nút góc phải hoặc Esc; dùng được bằng bàn phím; màn hình hẹp vẫn dùng được. **IN_REVIEW**: mục 14 |
| WF-043 | Chữ thường thay ký hiệu: so sánh, lỗi kiểm tra, thuộc tính, sơ đồ đang sửa và chi tiết lần chạy gọi bước bằng tên, cổng bằng loại dữ liệu; nút "Kỹ thuật" hiện lại mã | WF-041, WF-042 | Chế độ mặc định không có mã bước / tên cổng / mã lỗi; test hàm tạo câu so sánh và câu lỗi. **IN_REVIEW**: mục 14 |
| WF-044 | Quyền thấy nút "Kỹ thuật" theo vai trò / giấy phép | ADR-010, WF-Q4, Q-017 | **BLOCKED**: chưa có tài khoản/giấy phép. Hiện một điểm kiểm tra duy nhất (`canUseTechnicalView`) trả "được" cho mọi người dùng |
| WF-045 | Chế độ xem kiểu draw.io: sơ đồ rộng hết khung, chi tiết bước là thanh bên mở khi bấm bước, badge "Lần chạy" ở giữa phía trên mở popover; thông báo thành công tự tắt sau 3 giây | WF-042 | Không còn cột bên phải; đóng bằng × hoặc Esc; "Chạy lại" vẫn dùng được từ popover. **IN_REVIEW**: mục 15 |

### W4.2 — Cấu hình theo tệp thật và trên canvas (góp ý 05/12/2026, lần 3)

| Task | Nội dung | Phụ thuộc | Tiêu chí xong |
|---|---|---|---|
| WF-046 | Cấu hình cột từ tiêu đề thật của tệp (WF-FR-008): lệnh `read_workbook_headers` chỉ trả tên cột + chữ cột; chọn cột bằng danh sách, "Tự gán theo tên", danh sách cột chưa dùng; profile trả hàng v2 theo tệp chuẩn 40 cột (CR-WF-005) | WF-003, WF-060 | Tệp chuẩn kiểm tra 0 lỗi; migration không ghi đè cấu hình người dùng đã lưu; test lõi + test hàm tự gán. **IN_REVIEW**: mục 16 |
| WF-047 | Mã các loại tệp BC / HDCT / HDTH (WF-FR-009): bảng có phiên bản `SOURCE_CODES`, sửa được trong tab Cấu hình; mô tả bước trong danh mục lõi viết bằng chữ, dùng dấu chỗ `{BC}` `{HDCT}` `{HDTH}` | WF-040 | Mã sai/trùng bị từ chối với mã lỗi ổn định; đổi mã thì sơ đồ và danh mục đổi theo, SHA-256 workflow không đổi. **IN_REVIEW**: mục 16 |
| WF-048 | Modal "Cấu hình đối soát" trên canvas (WF-FR-010): mở khi nối đủ đầu vào của bước so sánh, mở lại từ thanh bên; giữ cố định phiên bản cho bước; "Cột của tệp…" cho bước nguồn tệp | WF-042, WF-046 | Mở đúng một lần khi nối đủ; Esc/×/Đóng; phím trong modal không tác động sơ đồ; bước 3 không có quy tắc đoán. **IN_REVIEW**: mục 16 |
| WF-049 | Bỏ ba khu "Báo cáo cuối ngày", "Chi tiết hóa đơn", "Cấu hình đối soát", chỉ dùng canvas | WF-048 | **BLOCKED**: chủ dự án ghi "dự kiến, hiện giờ chưa bỏ"; chờ quyết định và kế hoạch chuyển nhập tệp vào canvas → **SUPERSEDED** 08/12/2026: đã làm qua WF-099 (gỡ tab 01–04) và WF-100 (cấu hình vào Cài đặt). |

### W5 — Kích hoạt tự động

| ID | Task | Phụ thuộc | Tiêu chí nghiệm thu |
|---|---|---|---|
| WF-050 | `trigger.folder`: theo dõi thư mục được cấp, ghép cặp tệp theo ngày `d.m.yy` | WF-021 | Không chạy hai lần cùng cặp SHA-256; thêm quyền Tauri giới hạn đúng thư mục — **BLOCKED** 08/12/2026: CR-005 Q-1 đã gỡ `trigger.folder` và hai loại tệp cố định; cần chốt CR-013 Q-1…Q-4 → **KHÁC HƯỚNG ĐI** 08/12/2026: chuyển sang [`off-direction.md`](../change-requests/off-direction/README.md) cùng CR-013. |
| ~~WF-051~~ | ~~`trigger.schedule` cục bộ~~ | — | **Bỏ** theo WF-Q3 (chỉ kích hoạt theo thư mục) |
| WF-052 | `output.export_excel` + `flow.if_findings` | APP-013 | Chống formula injection; lưu vào **thư mục kết quả do người dùng chọn** (WF-Q5) |

### W6 — Tệp trả hàng (khi có tệp mẫu)

| ID | Task | Phụ thuộc | Tiêu chí nghiệm thu |
|---|---|---|---|
| WF-060 | Profile + parser + validate cho tệp trả hàng | WF-Q1, WF-003 | Theo quy trình DATA-010/011 hiện có. **Một phần**: profile 40 cột theo tệp chuẩn 05/12/2026 (WF-046) + kiểm tra tiêu đề/giá trị; còn nhập vào sổ |
| WF-061 | Bước 4 `RT01`: báo cáo tự ghép đơn trả ↔ đơn bán (spec §9.1) | WF-Q2 | **IN_REVIEW**: cùng khách + NV, tiền cộng = 0, cột tiền tùy chỉnh; tệp thật: 5/8 ghép, 1 lỗi, 2 cảnh báo → **KHÁC HƯỚNG ĐI** 08/12/2026: bước `rule.return_pairing` đã gỡ theo CR-005 Q-1; code lõi còn, không có bước dùng. Xem [`off-direction.md`](../change-requests/off-direction/README.md). |
| WF-062 | Bước 3: tệp trả hàng ↔ báo cáo cuối ngày (spec §9.3) | WF-060 | Mã, tên khách, tổng tiền hàng, ghi nợ; chờ tệp mẫu |

### W7 — Tệp Excel do người dùng khai báo (CR-002, ADR-012; đã duyệt 05/12/2026)

Chủ dự án duyệt CR-002 / ADR-012 ngày 05/12/2026. Đã trả lời (05/12/2026): Q-1 người dùng tự duyệt; Q-2 làm sẵn cách đọc báo cáo cuối ngày KiotViet; Q-4 chưa cần tệp mẫu (ghi lại: xem trước kết quả về sau); Q-5 có công tắc "Gợi ý mức độ"; Q-3 thành phần Kiểm tra đọc được bảng đối soát, chỉ đọc.

| Task | Nội dung | Phụ thuộc | Tiêu chí xong |
|---|---|---|---|
| WF-070 | Duyệt CR-002, ADR-012; trả lời Q-1 … Q-5; đưa WF-FR-011 … 014 vào spec | — | **DONE** 05/12/2026: duyệt, Q-1 … Q-5 đã trả lời, WF-FR-011 … 014 trong spec |
| WF-071 | Kho định nghĩa chung `config_definition` + sự kiện trạng thái (migration), SHA-256, chỉ thêm không sửa; cổng chạy chỉ nhận bản Đang dùng, bản nháp chỉ chạy thử | WF-070 | Không UPDATE/DELETE được; chuyển trạng thái sai bị từ chối với mã lỗi; lần chạy ghi phiên bản + SHA-256 — **IN_REVIEW** 05/12/2026: migration 0009, `audit_core::definition_store`, 9 test (vòng đời, chỉ thêm, SHA-256, chạy thật / chạy thử). Ghi phiên bản vào lần chạy làm cùng WF-078 |
| WF-072 | Lược đồ tệp: cách đọc theo tên cột / theo vị trí, cách đọc sẵn "Báo cáo cuối ngày KiotViet" (Q-2, dùng lại trình đọc hiện có), lọc dòng, kiểu cột, cột nhóm và giá trị nhóm; đọc tệp thành bảng chung giữ giá trị gốc + đã chuẩn hóa + vị trí nguồn | WF-071, WF-046 | Ô sai kiểu là "không hợp lệ", không thành 0; giá trị nhóm không đồng nhất → không đủ dữ liệu; test thù địch (công thức, ô lớn, tệp hỏng) — **IN_REVIEW** 05/12/2026: lược đồ + bảng chung + cách đọc sẵn "Báo cáo cuối ngày KiotViet" (17 cột cố định, ô xuống dòng giữ dòng nguồn riêng), 16 test; khớp trình đọc cũ trên tệp mẫu thật (chỉ so số đếm) |
| WF-073 | Thành phần **Tệp Excel** trên canvas: bỏ tệp, đọc tiêu đề, khai báo cột trong modal, lưu lược đồ có phiên bản | WF-072, WF-048 | Tạo lược đồ cho cả tệp có tiêu đề và tệp đọc theo chữ cột; không ghi giá trị ô vào log — **IN_REVIEW** 05/12/2026: bước `source.excel` (cổng ra `SOURCE_TABLE`), modal khai báo cột ba cách đọc (theo tiêu đề / theo chữ cột / báo cáo cuối ngày KiotViet), lệnh `list_source_schemas` / `save_source_schema` lưu bản Nháp có phiên bản (nội dung trùng giữ bản mới nhất), log chỉ ghi khóa và số phiên bản; chạy bước này còn báo "chưa chạy được" (đọc bảng ở WF-077); kiểu cột do người dùng chọn, không đoán |
| WF-074 | Bộ máy tiêu chí: phép thử trong danh sách cho phép, biểu thức VÀ/HOẶC/KHÔNG (sâu ≤ 5), phân loại Full/Partial/No/Không đủ dữ liệu, cấp độ dòng / nhóm (có dòng nào, mọi dòng, giá trị nhóm) | WF-072 | Property test: ô trống luôn "chưa biết", phân loại đúng bảng ADR-012 §4; fixture cho từng phép thử; giới hạn ADR-012 §6 — **IN_REVIEW** 05/12/2026: `audit_core::criteria`, logic ba giá trị (ô sai kiểu luôn "chưa biết"; ô trống "chưa biết" trừ khi tác giả chọn `on_missing`); EXPRESSION đúng → FULL_MATCH, sai → NO_MATCH, chưa biết → INSUFFICIENT_DATA; 11 test (hai ví dụ CR-002 §2.3, mọi tổ hợp phân loại). Chủ dự án chấp nhận hai cách hiểu (`on_missing`, ánh xạ EXPRESSION) ngày 05/12/2026 |
| WF-075 | Thành phần **Kiểm tra** trên canvas: chọn cột từ lược đồ (danh sách theo kiểu cột), phép thử, cách kết hợp, mức độ (công tắc "Gợi ý mức độ", Q-5), câu thông báo trung tính; xem trước trên tệp mẫu | WF-074, WF-073, WF-077 | Dựng lại được hai ví dụ CR-002 §2.3 (SALE; giảm giá hai lần theo hóa đơn) bằng cấu hình; đọc được cả bảng đối soát (Q-3, chỉ đọc): dựng lại ví dụ CR-002 §4.1 — **IN_REVIEW** 05/12/2026: bước `check.criteria` (cổng vào `table` hoặc `reconcile`, validator buộc nối **đúng một**; cổng ra kết quả); nối đầu vào thì mở modal: cấp độ dòng / nhóm (có dòng nào, mọi dòng; cột giá trị của nhóm đọc giá trị nhóm), tiêu chí chọn cột và phép thử lọc theo kiểu cột, ô trống "chưa biết" trừ khi chọn khác, biểu thức VÀ / HOẶC / KHÔNG (gõ không dấu cũng được) hoặc phân loại, công tắc "Gợi ý mức độ" (Q-5, mặc định bật cho bộ mới, tắt khi mở bộ đã lưu), câu thông báo trung tính; lưu Nháp có phiên bản; xem trước trên tệp mẫu (`preview_criteria`, không lưu, ghi "Quy tắc do bạn tạo"). Bảng đối soát thành bảng chỉ đọc gồm `key`, `presence`, `outcome`, `{so}_left/_right/_diff/_result` (`ReconcileSet::table_columns`). Test: hai ví dụ CR-002 §2.3 (vitest), hai ví dụ §4.1 / Q-3 (Rust), smoke test trên tệp và trên bảng đối soát. Chạy trong lần chạy và lưu kết quả để WF-078 |
| WF-076 | Bộ máy đối soát hai bảng: khóa ghép, cộng theo mã hay không (bắt buộc chọn), cặp cột ± nhiều cột, bảng đối soát (có ở hai bên / một bên, từng phép so, chênh lệch, dòng nguồn) | WF-072 | Khóa lặp khi không cộng → báo trùng, không gộp ngầm; tiền số nguyên; property test cộng theo nhóm — **IN_REVIEW** 05/12/2026: `audit_core::reconcile_tables`, chênh lệch = trái − phải, có ở một bên → không đủ dữ liệu; khi cộng theo mã, cột "giá trị của nhóm" lấy một lần (không cộng lặp); ô trống "chưa biết" trừ khi phép so chọn `ZERO`; 9 test (dựng lại bảng CR-002 §4.1, 200 bảng sinh ngẫu nhiên). Chủ dự án chấp nhận cách lấy "giá trị của nhóm" một lần ngày 05/12/2026 |
| WF-077 | Thành phần **Đối soát** trên canvas: nối hai Tệp Excel → modal cấu hình → **xem bảng đối soát** | WF-076, WF-073 | Dựng lại được ví dụ hóa đơn ↔ báo cáo CR-002 §2.3 bằng cấu hình — **IN_REVIEW** 05/12/2026: bước `reconcile.tables` (hai cổng vào `SOURCE_TABLE` bên trái / bên phải, cổng ra `RECONCILE_TABLE`); nối tệp thứ hai thì mở modal cấu hình: cột khóa, gom dòng **bắt buộc chọn** cho từng bên, phép so ± nhiều cột, ô trống tính 0 chỉ khi chọn; lưu bản Nháp có phiên bản (`save_reconcile_set`); **xem bảng đối soát** trên hai tệp mẫu (`preview_reconcile`, không lưu, log chỉ ghi số dòng). Smoke test dựng lại bảng CR-002 §4.1 (HDCT cộng theo mã, "Tổng tiền hàng" là giá trị của nhóm ↔ BC đọc theo chữ cột, một hóa đơn ở hai phương thức thanh toán). Chạy bước này trong lần chạy và lưu kết quả để WF-078 |
| WF-078 | Lưu kết quả theo tiêu chí / theo dòng; nối vào xác minh, xuất Excel, lần chạy | WF-075, WF-077 | Mỗi kết quả truy tới tệp/trang/dòng và phiên bản định nghĩa; chạy lại cho cùng kết quả — **IN_REVIEW** 05/12/2026. Chủ dự án chọn (05/12/2026): nút **Chạy…** cạnh phiên bản trong tab Quy trình (chọn ngày + một tệp cho mỗi bước Tệp Excel); xác minh trong tab Đối soát; bản chưa Đang dùng → **chạy thử, không lưu**. Ba bước `source.excel`, `reconcile.tables`, `check.criteria` chạy thật; lần chạy thật chỉ khi phiên bản quy trình và mọi định nghĩa đều Đang dùng. Migration 0010: `audit_run.import_batch_id` không còn bắt buộc (dựng lại bảng, giữ nguyên lần chạy cũ), bảng `record_outcome` + `criterion_result` (ADR-012 §5, chỉ thêm). Mỗi kết quả ghi tệp (SHA-256), trang, dòng của cả hai bên khi đọc bảng đối soát, phiên bản + SHA-256 của bộ tiêu chí / cấu hình đối soát / khai báo cột; nhật ký lần chạy ghi mọi định nghĩa đã dùng (xong phần còn lại của WF-071). Chạy lại đọc lại đúng tệp, từ chối nếu SHA-256 đổi (`SOURCE_FILE_CHANGED`). Kết quả ghi "Quy tắc do bạn tạo". **Chưa làm:** xuất Excel (chưa có trong app, chờ WF-052) |
| WF-079 | Giao diện duyệt: Nháp → Đã kiểm tra → Đã duyệt → Đang dùng; người dùng tự duyệt (Q-1), lý do không bắt buộc; quay về bản đã duyệt trước; kết quả ghi "Quy tắc do bạn tạo" (Q-4) | WF-071, WF-070 | Bản chưa duyệt không chạy thật; lịch sử trạng thái đầy đủ — **IN_REVIEW** 06/12/2026: nút **Duyệt định nghĩa…** cạnh phiên bản trong tab Quy trình mở hộp duyệt cho mọi tệp Excel, đối chiếu và bộ tiêu chí; nút chỉ hiện bước Rust cho phép (`definition_lifecycle`, `set_definition_status`), bỏ bước bị từ chối với `DEFINITION_TRANSITION_INVALID`; lý do không bắt buộc; "Dùng lại bản này" đưa bản Ngừng dùng trở lại Đang dùng; lịch sử trạng thái ghi người, lúc, lý do. Lần chạy thật dùng bản **Đang dùng** của từng định nghĩa (không theo bản ghim trong bước), nên duyệt hoặc quay về có hiệu lực ngay, không cần sửa quy trình; chạy thử dùng bản ghim hoặc bản mới nhất; chạy lại dùng đúng các phiên bản đã ghi trong lần chạy cũ dù trạng thái nay đã đổi. Test: Rust (chạy thật theo bản Đang dùng, chạy lại theo bản cũ, quay về) và smoke test IPC (duyệt từng bước, bỏ bước bị từ chối, quay về, lịch sử). **Bị thay bởi WF-085** (CR-003, 06/12/2026): chủ dự án bỏ duyệt định nghĩa; giao diện duyệt sẽ được gỡ, không nghiệm thu → **SUPERSEDED** (thay bởi WF-085, rồi CR-005 bỏ duyệt) |
| WF-080 | Song song cũ / mới: ghi rõ kết quả do quy tắc cũ (CR-001, RT01) hay quy tắc người dùng tạo; quyết định bỏ phần cũ và ba tab (WF-049) | WF-078 | **BLOCKED — hoãn** (chủ dự án 06/12/2026: "bỏ qua trước", chờ giao diện workflow ổn sau W8) → **SUPERSEDED** 08/12/2026: CR-005 Q-1 đã gỡ bước của quy tắc cũ (CR-001, RT01), không còn chạy song song. |
| WF-081 | Xem trước kết quả của một quy tắc trên tệp mẫu (ghi lại từ Q-4) | WF-085 | **TODO — hoãn** (chủ dự án 06/12/2026: "bỏ qua trước"); không còn bước duyệt nên nếu làm thì xem trước trước khi "Dùng bản này" → **KHÁC HƯỚNG ĐI** (off-direction) |

### W8 — Sửa giao diện sau dùng thử W7 (CR-003, đã duyệt 06/12/2026)

Chủ dự án chọn (06/12/2026): Q-1 tệp không tiêu đề liệt kê chữ cột + giá trị ví dụ; Q-2 gợi ý kiểu theo tên cột + số liệu thật; Q-3 bỏ duyệt định nghĩa, hiệu lực theo phiên bản quy trình; Q-4 tạo trống, nhân bản thành quy trình mới, đổi tên, lưu trữ. Chi tiết: [`CR-003`](../change-requests/CR-003-workflow-ux-and-no-definition-approval.md), spec WF-FR-008/011/012/014 (sửa đổi CR-003), WF-FR-015.

| Task | Nội dung | Phụ thuộc | Tiêu chí xong |
|---|---|---|---|
| WF-082 | Lõi dò cột của tệp: lệnh mới (vd. `inspect_workbook_columns`) trả dòng tiêu đề nếu có, nếu không thì danh sách chữ cột tới cột cuối có dữ liệu + tối đa 3 giá trị ví dụ mỗi cột + dòng bắt đầu số liệu gợi ý; gợi ý kiểu từng cột theo tên **và** ≤ 200 dòng đầu (hàm thuần trong `import-engine`, không đụng trình đọc cũ). `read_workbook_headers` giữ nguyên cho tab "Cấu hình đối soát" | WF-072, WF-046 | — **IN_REVIEW** 06/12/2026: `import_engine::column_inspect` + lệnh `inspect_workbook_columns` (log chỉ ghi số cột). Dòng tiêu đề chỉ được nhận khi có nhãn ở ít nhất 4/5 số cột có số liệu bên dưới, nên báo cáo cuối ngày (nhãn lệch cột với số) đọc theo chữ cột. Trên 3 tệp thật: HDCT và trả hàng đọc theo tiêu đề, cột tiền gợi ý Tiền, "Mã hàng" (lẫn số / chữ) gợi ý Mã, "Điện thoại" / "Bảng giá" không gợi ý; báo cáo cuối ngày đọc theo chữ cột từ dòng 12, cột số không có tên nên không gợi ý (người dùng chọn). 6 test lõi, 1 test chạy tay trên tệp thật (`--ignored`), smoke test IPC. Tiêu chí ban đầu: tệp có tiêu đề (HDCT thật), tệp không tiêu đề (báo cáo cuối ngày thật), cột lẫn số / chữ → không gợi ý Tiền, tên "Mã giảm giá" + số liệu chữ → không gợi ý Tiền, ô công thức đọc nguyên văn; test log không chứa giá trị ví dụ; giới hạn số dòng / số cột đọc |
| WF-083 | Modal **Tệp Excel**: bước 1 "Chọn tệp Excel…" → bảng cột tự liệt kê (bỏ "Đọc tiêu đề từ tệp mẫu…", bỏ gõ tay bằng "Thêm cột"; vẫn sửa được chữ cột / tên cột / cách đọc); ô kiểu điền gợi ý kèm nhãn "Gợi ý", ô để trống phải chọn trước khi lưu; ô **"Chọn tất cả"** ba trạng thái ở cột "Dùng"; lưu thành công → đóng modal + thông báo 3 giây, lỗi giữ modal | WF-082, WF-073 | — **IN_REVIEW** 06/12/2026: "Chọn tệp Excel…" đặt trên phần cách đọc; tệp mới lấy cách đọc app dò được, khai báo đã có giữ cách đọc và lựa chọn, chỉ thêm cột mới; giá trị ví dụ dưới tên cột; ô kiểu trống viền đỏ + "Chọn kiểu…"; nhãn "Gợi ý"; ô "Chọn tất cả" ba trạng thái; lưu → trình sửa đóng modal, thông báo "Đã lưu khai báo cột … vN" 3 giây. Vitest + thử trên bản xem trước trình duyệt (chọn tất cả, trạng thái một phần, lưu đóng modal, không lỗi console). Chưa thử trên app desktop với tệp thật. Tiêu chí ban đầu: Vitest: chọn tất cả / bỏ chọn tất cả / trạng thái một phần; không lưu được khi còn ô kiểu trống; nhãn "Gợi ý" mất khi người dùng chọn lại; lưu xong gọi đóng + thông báo. Kiểm tra trên app với tệp HDCT và báo cáo cuối ngày thật |
| WF-084 | Modal **Đối soát** và **Kiểm tra**: bên nào không có cột Tiền / Số lượng (hoặc cột khóa Chữ / Mã) thì ô chọn ghi rõ lý do + nút "Cột của tệp…" mở modal Tệp Excel của bên đó, quay lại thì danh sách cập nhật; lưu thành công → đóng modal + thông báo 3 giây | WF-083, WF-077, WF-075 | — **IN_REVIEW** 06/12/2026: modal Đối soát hiện lý do (`missingColumnsHint`) + nút "Cột của tệp {mã}…" mở modal Tệp Excel của bên đó (đóng modal Đối soát; mở lại từ thanh bên); modal Đối soát và Kiểm tra lưu xong thì đóng + thông báo 3 giây, bỏ dòng "Đã lưu vN" trong modal và chữ "duyệt ở bước sau". Chưa làm: lý do riêng trong modal Kiểm tra. Tiêu chí ban đầu: Test hồi quy cho lỗi 06/12/2026 (khai báo toàn cột Chữ → hiện lý do, không còn danh sách rỗng câm); sau khi đổi kiểu, danh sách có cột |
| WF-085 | Bỏ duyệt định nghĩa, hiệu lực theo phiên bản quy trình: gỡ nút "Duyệt định nghĩa…" và `DefinitionApprovalModal` khỏi giao diện; lưu trong modal tự ghi Nháp → Đã kiểm tra và **ghim** phiên bản vào bước của bản nháp quy trình (đang xem thì tạo bản nháp mới); "Dùng bản này" ghi các bản ghim thành Đang dùng (lý do "Dùng cùng quy trình {tên} v{N}"); cổng chạy thật = quy trình đang dùng + mọi bước ghim một bản đã kiểm tra, dùng **bản ghim**; bước chưa ghim → `DEFINITION_NOT_PINNED` | WF-079, WF-078 | — **Bị thay bởi WF-095** (CR-005, 06/12/2026: bỏ luôn "Dùng bản này"). Mô tả cũ: Test Rust: sửa nháp không đổi kết quả chạy thật; "Dùng bản này" xong chạy thật dùng bản ghim; hai quy trình ghim hai phiên bản khác nhau của cùng một định nghĩa đều chạy đúng; chạy lại lần chạy cũ dùng phiên bản đã ghi; workflow cũ chưa ghim bị từ chối với mã lỗi. Smoke test IPC thay test duyệt của WF-079. Lệnh `set_definition_status` không còn được giao diện gọi (giữ trong lõi cho test / về sau, hoặc gỡ nếu không còn nơi dùng — ghi rõ khi làm) |
| WF-086 | Quản lý quy trình (WF-FR-015): "Tạo quy trình mới" (tên → sơ đồ trống), menu "…" (Nhân bản thành quy trình mới, Đổi tên, Lưu trữ), công tắc "Hiện quy trình đã lưu trữ" + "Hiện lại"; migration mới `workflow_event` (chỉ thêm: CREATED, RENAMED, CLONED_FROM, ARCHIVED, RESTORED; trigger chặn sửa/xóa); tên hiện tại / trạng thái lưu trữ lấy từ sự kiện mới nhất hoặc cột `workflow.name` cập nhật cùng sự kiện — chọn một khi làm và ghi lại | WF-041, WF-085 | — **IN_REVIEW** (08/12/2026): đổi tên, lưu trữ / hiện lại, migration `0014_workflow_event` (chỉ thêm, trigger chặn sửa/xóa); tạo mới ghi `CREATED`, nhân bản ghi `CLONED_FROM` (quy trình + phiên bản nguồn). **Chọn:** tên hiện tại = sự kiện `RENAMED` mới nhất, vì bảng `workflow` cũng chỉ thêm (trigger), không cập nhật được cột `name`. Lưu trữ = sự kiện `ARCHIVED`/`RESTORED` mới nhất; hiện lại bị từ chối nếu trùng tên quy trình đang hiện. Giao diện: nút "…" (Radix DropdownMenu: Đổi tên…, Lưu trữ / Hiện lại), công tắc "Hiện quy trình đã lưu trữ". Test: `workflow_create_test.rs` (+4), smoke IPC `a_workflow_is_cloned_renamed_archived_and_restored_through_ipc`, e2e `workflow-manage.e2e.ts` (2). Trước đó (2026-12-06): xong phần tạo mới + nhân bản (`create_workflow` trong `audit-core::workflow_store`, lệnh IPC `create_workflow`, nút "Quy trình mới ▾" ở tab Quy trình; test `workflow_create_test.rs` + smoke IPC). Còn: đổi tên, lưu trữ/hiện lại, migration `workflow_event`; tạo mới chưa ghi sự kiện CREATED/CLONED_FROM. Test: tên rỗng / quá 80 ký tự / trùng bị từ chối với mã lỗi ổn định; nhân bản không đổi quy trình gốc và giữ bản ghim; đổi tên không đổi SHA-256 phiên bản; quy trình lưu trữ không có trong danh sách mặc định, lần chạy cũ vẫn mở được; log không chứa tên quy trình. Smoke test IPC tạo → thêm bước → lưu → Dùng bản này → chạy |

### W9 — Đối soát theo đơn và luật giảm giá (CR-004, đã duyệt 06/12/2026)

Chủ dự án chốt D-1 … D-6 và duyệt P-1 … P-5 (06/12/2026). Chi tiết: [`CR-004`](../change-requests/CR-004-order-grain-reconcile-and-discount-rules.md), spec WF-FR-011/012/013 (sửa đổi CR-004), WF-FR-016, WF-FR-017.

| Task | Nội dung | Phụ thuộc | Tiêu chí xong |
|---|---|---|---|
| WF-087 | Báo cáo cuối ngày (cách đọc "Báo cáo cuối ngày KiotViet"): chỉ dòng chứng từ vào bảng chung; dòng tổng / tiêu đề nhóm liệt kê trong "Dòng không đưa vào đối soát" (số dòng + lý do); cột suy ra `payment_group` (TM / CK / Ví / Thẻ / Khác) theo nhóm đứng trên, nguồn = dòng tiêu đề nhóm (CR-004 §4.1, P-1) | WF-072, WF-082 | — **IN_REVIEW** 06/12/2026: `daily_preset::read_records` chỉ trả dòng chứng từ, dòng khác trả riêng kèm lý do (`Excluded`); bảng chung báo mục không chặn `ROW_EXCLUDED_SECTION_TOTAL` / `ROW_EXCLUDED_PAYMENT_GROUP` / `ROW_EXCLUDED_NOT_DOCUMENT` kèm số dòng, `PAYMENT_GROUP_UNKNOWN` cho chứng từ không có nhóm; cột thứ 18 `payment_group` (ô trỏ về dòng tiêu đề nhóm, cột B; dòng tổng phần hóa đơn / trả hàng hoặc dòng lạ kết thúc nhóm, không đoán). Ngân hàng (Vietcombank…) theo phân loại cũ là CK. Giao diện: xem trước modal Đối soát / Kiểm tra tách lỗi chặn và ghi chú không chặn (`TableIssues`); gợi ý cách đọc báo cáo cuối ngày rút gọn; modal Tệp Excel có nút "Chọn tệp Excel…" cả ở cách đọc báo cáo cuối ngày, đọc thử qua lệnh mới `preview_source_table` (số chứng từ + dòng bị loại; smoke test IPC). 3 test lõi mới + test cũ sửa theo hành vi mới; chạy tay mẫu 3.12: 303 dòng HD, mọi chứng từ có nhóm, dòng loại + chứng từ = số dòng trình đọc cũ. Chưa thử trên app desktop với tệp thật. Tiêu chí ban đầu: Test lõi fixture tổng hợp: chứng từ dưới từng nhóm nhận đúng nhóm; chứng từ không có nhóm → không đủ dữ liệu; dòng tổng không vào bảng nhưng có trong danh sách loại. Chạy tay `--ignored` mẫu 3.12: 303 dòng chứng từ HD, không dòng tổng nào trong bảng. Log không chứa giá trị ô |
| WF-088 | Modal Tệp Excel: phần "Chỉ giữ dòng" cho `row_filter` có sẵn; lõi ghi vị trí dòng bị lọc (hiện chỉ đếm) (§4.2, P-2) | WF-083 | — **IN_REVIEW** 07/12/2026: phần "Chỉ giữ dòng" (bật / tắt; cột … bắt đầu bằng … / có giá trị) trong modal Tệp Excel, logic ở `lib/sourceSchema.ts`; lõi ghi vị trí dòng bị lọc thành ghi chú `ROW_FILTERED` (không chặn, chỉ số dòng) hiện ở đọc thử, Xem chi tiết tệp khi chạy; khai báo không có bộ lọc giữ nguyên nội dung lưu. Test: `rowFilter.test.ts`, `source_table_test.rs`, `daily_preset_test.rs`, `e2e/row-filter.e2e.ts`; kiểm thử tay `docs/testing/manual-test-WF-088.md`. Vitest bật / tắt bộ lọc; test lõi danh sách dòng bị lọc khớp số đếm |
| WF-089 | Lược đồ tệp: `computed_columns` (Tổng của cột dòng hàng ± cột giá trị của nhóm; Nhãn phương thức từ các cột tiền) chỉ khi có cột nhóm; đọc tệp có cột nhóm ra thêm **bảng theo đơn** (mỗi mã một dòng, dòng nguồn = mọi dòng của mã); bảng theo dòng giữ nguyên; modal Tệp Excel có phần "Cột tính theo đơn" (§4.3, D-2, P-3) | WF-087 | — **IN_REVIEW** 07/12/2026: lược đồ tệp thêm `computed_columns` (tùy chọn, không ghi khi rỗng nên SHA-256 khai báo cũ không đổi) với hai công thức `GROUP_SUM` (cột dòng Tiền / Số lượng ± cột giá trị của nhóm cùng kiểu, tùy chọn "Ô trống tính là 0") và `PAYMENT_LABEL` (cột Tiền là giá trị của nhóm); mã lỗi `SCHEMA_COMPUTED_WITHOUT_GROUP`, `…_SUM_COLUMN_INVALID`, `…_TERM_INVALID`, `…_LABEL_COLUMNS_INVALID`, `…_NAME_INVALID`, `…_TOO_MANY`. Bảng theo đơn dựng trong `audit_core::order_table` (dùng lại phép cộng của đối soát; dòng nguồn ở `TableRecord.group_rows`; ghi chú `COMPUTED_VALUE_UNKNOWN`); bảng theo dòng giữ nguyên. Chọn bảng: `left_table` / `right_table` trong cấu hình đối soát, `table` trong bộ tiêu chí (thiếu = bảng theo dòng như cũ); modal Đối soát đề xuất "Bảng theo đơn" cho cấu hình mới khi tệp có cột nhóm, modal Kiểm tra cho chọn khi đọc tệp. Modal Tệp Excel có phần "Cột tính theo đơn"; bản xem trước trình duyệt hỗ trợ. 9 test lõi + 1 test quy trình + 1 test chạy tay mẫu 3.12 (đạt: 301 đơn, Σ Thành tiền = Tổng tiền hàng 301 / 301, 2 "Nhiều phương thức", 61 "Không có thanh toán"); Vitest; Playwright `source-computed-columns.e2e.ts`; kiểm thử tay `docs/testing/manual-test-WF-089.md`. Chưa thử trên app desktop. Tiêu chí ban đầu: Test lõi: Σ cột dòng ± giá trị nhóm đúng số nguyên VND; giá trị nhóm không đồng nhất → không đủ dữ liệu; nhãn: một / nhiều / không phương thức, ô không hợp lệ → không đủ dữ liệu; định nghĩa cũ không có trường mới đọc như cũ. Chạy tay mẫu 3.12: Σ Thành tiền = Tổng tiền hàng 301 / 301; 2 đơn "Nhiều phương thức", 61 "Không có thanh toán". 07/12/2026: nhãn tùy chỉnh theo cột cho Nhãn phương thức (chủ dự án duyệt): trường tùy chọn `labels` (khóa cột → nhãn, không có = tên cột như cũ, SHA-256 định nghĩa cũ không đổi); từ chối nhãn trống / quá 40 ký tự (`SCHEMA_COMPUTED_LABEL_INVALID`), trùng nhau không phân biệt hoa thường kể cả tên cột không đặt nhãn (`SCHEMA_COMPUTED_LABEL_DUPLICATE`), trùng "Nhiều phương thức" / "Không có thanh toán" (`SCHEMA_COMPUTED_LABEL_RESERVED`), cho cột không chọn (`SCHEMA_COMPUTED_LABEL_COLUMN_UNKNOWN`); ô "Nhãn" cạnh mỗi cột tiền đã chọn; chạy tay mẫu 3.12 với TM / CK / Ví / Thẻ: phép so chữ đúng 238, sai 61, chưa biết 10 (trước: 69 / 230 / 10) |
| WF-090 | Lược đồ tệp: `column_groups` (tên + danh sách cột); tiêu chí chọn được nhóm với phép thử có giá trị / trống (ít nhất một cột có giá trị; không hợp lệ và không cột nào có giá trị → chưa biết); modal Tệp Excel có phần "Nhóm cột" (§4.5, D-5) | WF-074 | — **IN_REVIEW** 07/12/2026: lược đồ tệp thêm `column_groups` (tùy chọn, không ghi khi rỗng nên SHA-256 khai báo cũ không đổi), mã lỗi `SCHEMA_COLUMN_GROUP_COLUMN_UNKNOWN`, `…_NAME_DUPLICATE` (không phân biệt hoa thường / khoảng trắng), `…_NAME_INVALID`, `…_NAME_CLASHES_KEY`, `…_EMPTY`, `…_TOO_LARGE`, `…_COLUMN_DUPLICATE`, `SCHEMA_COLUMN_GROUPS_TOO_MANY` (tối đa 20 nhóm × 20 cột); tiêu chí có trường tùy chọn `group` (tham chiếu nhóm theo tên, `column` để trống), chỉ `HAS_VALUE` / `IS_EMPTY` (`CRITERION_TEST_NOT_FOR_GROUP`), số 0 tính là không có giá trị như một cột, “trống” = phủ định; nhóm không có trong lược đồ (hoặc trên bảng đối soát) → `CRITERION_GROUP_UNKNOWN`; nhóm có cột không nằm trong bảng đang đọc (vd. nhóm cột dòng hàng trên bảng theo đơn) → `CRITERION_GROUP_NOT_IN_TABLE`; xét theo nhóm: nhóm cột dòng cần “có dòng nào / mọi dòng”, nhóm cột giá trị của nhóm đọc một lần, nhóm trộn → `CRITERION_GROUP_MIXED_GRAIN`; modal Tệp Excel có phần “Nhóm cột”, modal Kiểm tra liệt kê “Nhóm cột: …” trong danh sách cột; test `criteria_test.rs`, `source_table_test.rs`, Vitest `columnGroups.test.ts`, Playwright `column-groups.e2e.ts`, kiểm thử tay `docs/testing/manual-test-WF-090.md`. Test lõi bảng chân trị nhóm (có / trống / không hợp lệ / trộn); nhóm chứa cột không tồn tại hoặc trùng tên bị từ chối với mã lỗi ổn định |
| WF-091 | Bộ tiêu chí nhiều luật: `rules` (biểu thức, câu thông báo, mức độ riêng); bộ cũ đọc như một luật; modal Kiểm tra thêm / bỏ luật; dựng R1–R3 (D-6) bằng cấu hình, R2 ở mức nhóm Mã hóa đơn nếu đủ (ghi lại lựa chọn) (§4.5, P-4) | WF-090, WF-075 | — **IN_REVIEW** 07/12/2026: bộ tiêu chí thêm cách kết hợp `RULES` (`combination.kind = RULES`, trường `rules`: mã, tên, biểu thức VÀ / HOẶC / KHÔNG, câu thông báo, mức độ riêng); bộ cũ (`EXPRESSION` / `CLASSIFY`) giữ nguyên đường chạy, đọc / lưu / băm SHA-256 y như cũ và là trường hợp một luật; bản ghi không đạt khi có ít nhất một luật đúng (HOẶC ba giá trị: không luật nào đúng mà có luật chưa biết → không đủ dữ liệu); **một phát hiện cho mỗi bản ghi** không đạt (theo nhóm = mỗi đơn), mức độ = mức nặng nhất của các luật không đạt, câu thông báo = câu của các luật không đạt nối bằng “; ”, bằng chứng thêm `rules` (kết quả từng luật) và `failed_rules` (mã, tên, câu, mức độ) cùng dòng nguồn; `record_outcome` / `criterion_result` như cũ (kết quả từng luật suy lại được từ tiêu chí + phiên bản bộ), không đổi bảng SQLite; khi có luật, mức độ `FULL_MATCH` cấp bộ bị từ chối (`RULES_FULL_MATCH_SEVERITY_UNEXPECTED`), mức độ cấp bộ chỉ còn cho `NO_MATCH` / `INSUFFICIENT_DATA` với câu thông báo của bộ; giới hạn 1–20 luật (`RULES_COUNT_INVALID`), biểu thức ≤ 5 tầng (`EXPRESSION_TOO_DEEP`), `RULE_ID_INVALID`, `RULE_ID_DUPLICATE`, `RULE_NAME_INVALID`, `RULE_MESSAGE_INVALID`, `RULE_MESSAGE_NOT_NEUTRAL`; modal Kiểm tra có phần “Luật” (luật r1 = biểu thức, câu, mức độ sẵn có; “Thêm luật” / “Bỏ luật”, mỗi luật thêm có tên, biểu thức, câu thông báo, mức độ riêng; còn một luật thì lưu như bộ cũ), bảng xem trước có cột từng luật; sửa ô chọn tự đóng khi ô chữ vừa rời tiêu điểm cuộn lại chữ. **R2: chọn cách thứ hai của §4.5** — bộ riêng theo nhóm Mã hóa đơn: “có dòng nào” Tên hàng có từ khóa SALE VÀ nhóm “Giảm giá hóa đơn” có giá trị (không thêm phép thử mới); R1, R3 là hai luật của một bộ theo dòng (một bộ chỉ có một cấp độ nên R1–R3 là hai bước Kiểm tra); cấu hình mẫu `crates/audit-core/tests/fixtures/sale_rules_r1_r3.json`. Test `criteria_rules_test.rs`, Vitest `criteriaSet.test.ts` / `Select.test.ts`, Playwright `criteria-rules.e2e.ts`, kiểm thử tay `docs/testing/manual-test-WF-091.md`; chạy tay mẫu 3.12: 658 dòng, 301 đơn, 103 dòng SALE, 43 dòng giảm giá sản phẩm, 0 đơn không đạt, 0 không đủ dữ liệu. Test lõi R1–R3 trên fixture tổng hợp: ca dương / âm / biên (SALE + giảm hóa đơn; không SALE + giảm dòng + giảm hóa đơn; SALE không giảm; ô trống; ô không hợp lệ); bộ tiêu chí cũ cho kết quả không đổi. Chạy tay mẫu 3.12: 0 đơn không đạt (theo số đếm ở CR-004 §2) |
| WF-092 | Đối soát: cột khóa mọi kiểu (Tiền / Số lượng so theo số đã chuẩn hóa); phép so chữ (bằng nhau, tùy chọn bỏ khoảng trắng / hoa thường); bỏ lọc `keyColumns` ở giao diện (§4.4, D-1) | WF-089 | — **IN_REVIEW** 07/12/2026: khóa mọi kiểu (Tiền / Số lượng / Phần trăm theo số đã chuẩn hóa, Ngày giờ theo giá trị chuẩn hóa, ô trống / không hợp lệ → dòng không có khóa như cũ); phép so chữ là trường tùy chọn `text` của phép so (định nghĩa cũ đọc, băm và cho kết quả như trước); test `reconcile_keys_test.rs`, Vitest, Playwright `reconcile-keys.e2e.ts`, kiểm thử tay `docs/testing/manual-test-WF-092.md`. Test lõi: khóa tiền `125000` / `125000.0` ghép được, khóa chữ như cũ; phép so chữ đúng / sai / chưa biết; định nghĩa cũ không đổi kết quả. Vitest danh sách khóa có cột Tiền mặt |
| WF-093 | Bảng kết quả: mỗi mã một dòng, mỗi phép so Trái / Phải / Chênh lệch, ô xanh ✓ / đỏ ✗ / xám ?; lọc chỉ đơn lệch / theo phép so / một bên / trùng; bấm dòng → dòng nguồn; kết quả Kiểm tra theo đơn kèm luật và dòng không đạt. Dùng ở xem trước modal và kết quả lần chạy (§4.6, D-4, P-5) | WF-092, WF-091, WF-078 | — **IN_REVIEW** 07/12/2026: thành phần dùng chung `ResultTable.tsx` (bảng đối soát: mỗi mã một dòng, Trái / Phải / Chênh lệch từng phép so, ô xanh ✓ / đỏ ✗ / xám ? kèm chữ cho trình đọc màn hình, phép so chữ không có số chênh lệch; lọc chỉ đơn lệch (có ít nhất một ✗) / theo phép so / chỉ có ở một tệp / mã trùng; bấm dòng → tệp, trang, dòng nguồn hai bên; bảng Kiểm tra: mỗi đơn một dòng, luật không đạt kèm câu thông báo, dòng nguồn). Dùng ở xem trước modal Đối soát, modal Kiểm tra (xem trước trả thêm `sources` mỗi bản ghi) và kết quả lần chạy trên màn Quy trình. Lần chạy lưu thêm bảng đối soát của mỗi bước Đối soát: migration 0012 `reconcile_result` (chỉ thêm, một dòng mỗi bước mỗi lần chạy, JSON bảng như bản xem trước + tệp / SHA-256 / trang / lược đồ hai bên, phiên bản bộ đối soát) — **chủ dự án duyệt 07/12/2026**; lệnh IPC `load_run_results`; lần chạy cũ không có bảng (chỉ còn danh sách kết quả). Logic lọc / ký hiệu / gộp ở `lib/resultTable.ts`; tiền hiện đúng số nguyên lõi trả. Chưa: dòng hàng cụ thể làm luật không đạt (lõi chỉ trả kết quả theo đơn, hiện mọi dòng của đơn); chạy tay trên mẫu 3.12 theo `docs/testing/manual-test-WF-093.md`. Tiêu chí gốc: Vitest màu + ký hiệu theo kết quả, bộ lọc; kiểm tra trên bản xem trước trình duyệt; với app desktop: quy trình mẫu HDCT ↔ BC trên mẫu 3.12 hiện đúng số đơn lệch |


### W10 — Chỉ giữ thành phần dynamic, bỏ "Đang dùng", gộp tab cũ (CR-005, đã duyệt 06/12/2026)

Chủ dự án chọn (06/12/2026): Q-1 gỡ 2 quy trình mẫu cố định và 11 loại bước chỉ chúng dùng; Q-2 chạy là lưu, theo phiên bản quy trình đang xem. Chi tiết: [`CR-005`](../change-requests/CR-005-dynamic-only-workflow-no-active-version.md). Sao lưu trước khi gỡ: nhánh `backup/before-cr005-20261206`, CSDL desktop và bản vá chưa commit trong thư mục tạm của phiên.

| Task | Nội dung | Phụ thuộc | Tiêu chí xong |
|---|---|---|---|
| WF-094 | Gỡ quy trình mẫu `daily-audit-ledger`, `daily-audit-files` và 11 loại bước cố định (CR-005 Q-1) khỏi catalog, engine, template và giao diện; lần chạy cũ xem được, chạy lại báo mã lỗi ổn định | CR-005, WF-099 | — **IN_REVIEW** 07/12/2026: catalog còn đúng 6 loại bước (`trigger.manual`, `source.excel`, `reconcile.tables`, `check.criteria`, `flow.merge_findings`, `output.store_run`); gỡ `template.rs` + `templates/*.json`, handler và kiểu dữ liệu của bước cố định trong `audit-core::workflow`, `ensure_builtin_workflows` / `run_day` / `activate` trong `workflow_store`, `workflow.schema.json` chỉ còn 6 loại. Bước đã gỡ bị validator từ chối (`NODE_TYPE_UNKNOWN`); chạy lại lần chạy của phiên bản có bước đã gỡ → `WORKFLOW_STEP_REMOVED`; lần chạy cũ vẫn mở xem được. Tab Quy trình: phiên bản có bước không còn trong danh mục chỉ xem (khóa Sửa / Chạy / Tạo phiên bản mới), thay danh sách ẩn cố định. Gỡ 17 loại (11 loại CR-005 liệt kê + `rule.dg01`, `rule.dg06`, `source.return_detail` và 3 loại dự trữ) theo tiêu chí "catalog chỉ còn 6": **chủ dự án chấp nhận 07/12/2026**. Kiểm tra `FINDINGS_NOT_STORED` (trước chỉ áp cho bước `rule.*`, nay không còn) áp cho bước `check.criteria`: kết quả không đi tới "Lưu lần đối soát" thì không lưu được sơ đồ (chủ dự án chốt 07/12/2026; test `a_check_whose_findings_are_not_stored_is_refused_with_its_node`). Trước đó 06/12/2026: tab Quy trình ẩn 2 quy trình mẫu cố định (mở thẳng quy trình của người dùng). **Còn lại làm cùng WF-099**: tab 04 "Chạy đối soát" đang chạy quy trình mẫu `daily-audit-ledger` (`run_day`), gỡ lõi trước sẽ làm hỏng tab 04. Test Rust: catalog chỉ còn 6 loại bước; sơ đồ chứa bước đã gỡ bị từ chối khi lưu / chạy với mã lỗi; lần chạy cũ vẫn mở được, chạy lại bị từ chối. Smoke IPC cập nhật |
| WF-095 | Bỏ duyệt và "Đang dùng" (CR-005 Q-2, thay WF-085): gỡ "Duyệt định nghĩa…", `DefinitionApprovalModal`, "Dùng bản này", chạy thử, nhãn trạng thái phiên bản; Chạy = lưu với phiên bản đang xem, định nghĩa theo bản ghim trong bước; bước chưa ghim dùng bản mới nhất lúc chạy và ghi lại phiên bản đã dùng | WF-094 | — **IN_REVIEW** (07/12/2026: chủ dự án chưa chốt vì tab cũ còn; tab cũ đã gỡ khỏi giao diện ở WF-099, `activate_workflow_version` đã gỡ 07/12/2026 cùng WF-094) 06/12/2026: lõi bỏ cổng chạy thử (`run_from_editor` luôn lưu; bước người dùng dùng bản ghim, không ghim thì bản mới nhất; chạy lại theo bản đã ghi); gỡ `DefinitionApprovalModal`, lệnh IPC `definition_lifecycle` / `set_definition_status`, nút "Duyệt định nghĩa…", "Dùng bản này", nhãn trạng thái phiên bản / định nghĩa; nút "Sửa" (thay "Sửa thành bản nháp mới") và "Tạo phiên bản mới" luôn hiện; phiên bản mới nhất mở trước. `activate_workflow_version` còn trong lõi cho quy trình mẫu của tab 04, gỡ cùng WF-099. Test: `user_steps_test` (chạy bản nháp lưu; lưu bản định nghĩa mới không đổi bản ghim; chạy lại), smoke IPC chạy bản nháp lưu. Test Rust gốc: chạy bản nháp lưu kết quả; sửa định nghĩa sau đó không đổi kết quả chạy lại; hai phiên bản quy trình ghim hai bản định nghĩa khác nhau đều chạy đúng. Smoke IPC thay test duyệt |
| WF-096 | "Tạo quy trình mới" chỉ lưu khi bấm Lưu: mở sơ đồ trống chưa ghi CSDL, Lưu lần đầu mới tạo quy trình (tên bắt buộc); Hủy thì không còn gì | WF-095 | — **IN_REVIEW** 07/12/2026: "Tạo quy trình mới…" hỏi tên rồi mở trình sửa, không ghi CSDL; nút **Lưu** lần đầu gọi `create_workflow` (tạo v1, lõi kiểm tra sơ đồ), **Hủy** không để lại gì; nhân bản vẫn tạo ngay như cũ. Nút "Lưu bản nháp" / "Bỏ, không lưu" đổi thành "Lưu" / "Hủy". Đã thử trên bản xem trước trình duyệt (hủy: danh sách không đổi; lưu: quy trình mới v1 mở ra). Chưa có vitest / smoke IPC riêng (lõi `create_workflow` đã có test) |
| WF-097 | Xem chi tiết tệp trong hộp Chạy: chọn tệp Excel xong có nút "Xem chi tiết" → modal hiện bảng dữ liệu đã đọc theo khai báo cột (số dòng, cột, dòng bị loại, lỗi), phân trang; không lưu, không ghi log giá trị ô | WF-095 | — **DONE** 07/12/2026 (chủ dự án chạy thử với tệp thật). 06/12/2026: hộp Chạy có nút "Xem chi tiết" cạnh tệp đã chọn của bước Tệp Excel → `FileDetailModal` đọc tệp qua khai báo cột của bước (bản ghim, không ghim thì bản mới nhất), 50 dòng một trang (lõi giới hạn 200), hiện trang tính, số dòng đưa vào / bị lọc / trống, ghi chú và lỗi; lệnh IPC `read_source_rows` (log chỉ ghi số đếm). Bản xem trước trên trình duyệt báo không đọc được tệp (`PREVIEW_NO_FILES`), không bịa dòng. Test: smoke IPC `a_picked_file_reads_one_page_of_rows_through_its_schema`, vitest `sourceRows.test.ts`. Tiêu chí gốc: Lệnh IPC đọc tệp theo lược đồ trả dòng (giới hạn trang); test Rust + vitest; thay chức năng tab 03 Sổ đã nhập |
| WF-098 | Kết quả trong tab Quy trình: danh sách lần chạy và bảng kết quả (xác minh, xuất Excel) của tab 04 chuyển vào tab Quy trình; trạng thái xanh khi 0 kết quả | WF-095 | — **IN_REVIEW** 07/12/2026: bảng kết quả của tab 04 tách thành `RunFindings` (lọc theo mức / quy tắc / trạng thái xác minh, bấm dòng mở `FindingPanel` để xác minh, ô xanh "✓ Không phát hiện sai sót" khi 0 kết quả) và hiện dưới sơ đồ khi chọn một lần chạy; hộp Chạy có nút "Xem và xác minh kết quả" mở đúng lần chạy vừa lưu; gỡ nút "Mở trong tab Đối soát". **Xuất Excel chưa làm**: tab 04 cũng chưa có chức năng này, cần lệnh IPC mới và chống chèn công thức (AGENTS.md §6.3), tách thành việc riêng. Chưa kiểm tra được trên bản xem trước (dữ liệu mẫu không có lần chạy); cần thử trên app desktop |
| WF-099 | Gỡ tab 01 Báo cáo cuối ngày, 02 Chi tiết hóa đơn, 03 Sổ đã nhập, 04 Đối soát và lệnh IPC chỉ chúng dùng; dữ liệu đã nhập giữ trong CSDL (không xóa) | WF-097, WF-098 | — **IN_REVIEW** 07/12/2026: gỡ 17 lệnh IPC chỉ tab cũ dùng (`mapping.rs` xóa), 14 hàm `api.ts` / `mock.ts`, `MappingTab`, `ReconcileModal`, `ValidationSummary`; dữ liệu đã nhập giữ nguyên trong CSDL. Smoke IPC viết lại theo quy trình người dùng (tạo → chạy → xem → xác minh). CSS `.hero*` thừa chưa gỡ (không ảnh hưởng chức năng). Trước đó: **phần giao diện xong**: gỡ thanh tab, tab 01–05 và `AuditTab`, `DataTab`, `ImportTab`, `KeywordSettings`; app mở thẳng màn Quy trình; tab 05 chuyển vào Cài đặt (CR-006, WF-100). **Còn lại** (làm cùng WF-094): gỡ lệnh IPC chỉ tab cũ dùng (`import_*`, `validate_*`, `list_daily_summary`, `list_invoices`, `list_import_batches`, `list_business_days`, `run_audit`, `list_audit_runs`, `*_sale_keywords`, `*_mapping`) cùng hàm trong `api.ts` / `mock.ts`, `MappingTab` + `ReconcileModal` (còn dùng cho bước cố định trong trình sửa) và CSS thừa (`.tabs`, `.hero`). Tiêu chí gốc: App mở thẳng tab Quy trình; không còn lệnh IPC thừa; test nhập cũ được gỡ cùng mã |
| WF-100 | Menu tài khoản + modal Cài đặt: sidebar Cấu hình đối soát / Bộ tiêu chí kiểm tra; chọn bộ đã lưu để sửa (lưu = phiên bản mới) hoặc tạo mới ngay trong modal (CR-006) | WF-099 | — **IN_REVIEW** 07/12/2026: `Masthead` có nút "Người dùng cục bộ" → menu "Cài đặt"; `SettingsModal` nhúng đúng trình sửa của bước (`TableReconcileModal`, `CriteriaModal` thêm chế độ `embedded`), người dùng chọn khai báo cột để có danh sách cột. Đã thử trên bản xem trước trình duyệt; tsc + vitest qua |

### W11 — Bản nháp theo phiên bản, sắp xếp màn Quy trình (CR-007, đã duyệt 07/12/2026)

| Task | Nội dung | Phụ thuộc | Tiêu chí / trạng thái |
|---|---|---|---|
| WF-101 | Bản nháp riêng cho từng phiên bản: migration 0011 `workflow_draft` (sửa / xóa được, không lần chạy nào đọc); lõi `version_draft` / `save_version_draft` / `discard_version_draft`; IPC `get_version_draft`, `save_version_draft`, `discard_version_draft`, `save_workflow_draft` nhận `baseVersion` để xóa nháp sau khi lưu thành phiên bản; Sửa mở bản nháp nếu có | CR-007 | — **IN_REVIEW** 07/12/2026: `workflow_draft_test.rs` (3 test: ghi đè nháp không tạo phiên bản, không đổi SHA-256; nháp phải là JSON object của phiên bản có thật; chạy dùng phiên bản không dùng nháp, lưu thành phiên bản xóa nháp) + smoke IPC. Kiểm thử tay: `docs/testing/manual-test-CR-007.md` M1–M7 |
| WF-102 | Tạo phiên bản mới = sao chép rồi mở trình sửa (từ bản mới nhất phải sửa mới lưu, từ bản cũ lưu ngay được); "So sánh với" chỉ khi bật Kỹ thuật; tiêu đề "Quy trình" | WF-101 | — **IN_REVIEW** 07/12/2026: Playwright `apps/desktop/e2e/workflow-screen.e2e.ts` (A1, A6, A7) |
| WF-103 | Sửa / Tạo phiên bản mới / Quy trình mới cạnh nhau ở hàng công cụ; "Chạy vN…" ngay trên sơ đồ; thanh Ghi chú / Lưu nháp / Lưu thành phiên bản / Bỏ bản nháp / Hủy dính trên cùng trình sửa; 6 nút chính trong modal chưa có kiểu nút → kiểu chính / phụ chung | WF-101 | — **IN_REVIEW** 07/12/2026: Playwright A1–A5; kiểm thử tay M8–M10 (đánh giá bố cục, đồng bộ nút trên app desktop). Thêm devDependency `@playwright/test` 1.65.2 (Apache-2.0, Microsoft, chỉ dùng khi phát triển; chạy bằng Chrome đã cài, không tải trình duyệt) |

### W12 — Báo đơn chỉ có ở một tệp (CR-008, phần A đã duyệt 07/12/2026)

| Task | Nội dung | Phụ thuộc | Tiêu chí / trạng thái |
|---|---|---|---|
| WF-104 | Trường tùy chọn `missing` trong bộ đối soát (`left_only` / `right_only`, mỗi bên một mức độ Lỗi / Cảnh báo / Thông tin; tắt cả hai = không ghi, SHA-256 như cũ); mỗi mã `LEFT_ONLY` / `RIGHT_ONLY` → một kết quả USER_DEFINED kèm mã, tệp có / tệp thiếu (theo tên khai báo cột), nguồn (tệp, sheet, mọi dòng của mã, kể cả bảng theo đơn); dòng không mã không báo. Bước Đối soát có cổng ra tùy chọn `findings`; lưu qua Gộp kết quả → Lưu lần đối soát (`record_outcome` `RECONCILE_SET` + `audit_finding`). `FINDINGS_NOT_STORED`: validator báo khi cổng đã nối mà không tới bước Lưu; kiểm tra có đọc bộ đối soát (`workflow_store::check_with_definitions`, dùng cho IPC `check_workflow`, lưu và tạo quy trình) báo khi bộ bật báo mà cổng chưa nối; khi chạy, bộ đối soát thực dùng bật báo mà cổng không tới bước Lưu (bộ được sửa sau khi lưu quy trình) → bước Đối soát lỗi `FINDINGS_NOT_STORED`, bước phụ thuộc bỏ qua, lần chạy PARTIAL / FAILED, không bỏ kết quả thầm. Modal Đối soát: mục "Đơn chỉ có ở một tệp" (2 checkbox + Select mức độ, mặc định Cảnh báo), xem trước có số mã chỉ có ở mỗi tệp | WF-089, WF-092, WF-090 | — **IN_REVIEW** 07/12/2026: `crates/audit-core/tests/missing_orders_test.rs` (7 test: đúng số kết quả + dòng nguồn, mã theo đơn nhiều dòng, dòng không mã, bên tắt, mã lặp, bộ cũ giữ nội dung + SHA-256, cổng chưa nối, chạy reconcile → Gộp → Lưu đọc lại bằng `load_run`, bộ bật báo sau khi lưu quy trình → bước lỗi `FINDINGS_NOT_STORED`); `validate_test.rs` (cổng tùy chọn, cổng tới ngõ cụt); Vitest (`reconcileSet.test.ts`, `workflowEditor.test.ts`); Playwright `apps/desktop/e2e/missing-orders.e2e.ts`. Mẫu 3.12 (test bỏ qua, chỉ in số): HDCT theo đơn 301, chỉ có ở HDCT 0, chỉ có ở BC 8 — chưa phải số được duyệt. Kiểm thử tay: `docs/testing/manual-test-WF-104.md` |
| WF-105 | Phần B theo CR-008 §4.4: bộ tiêu chí kiểu bảng mẫu mã, `combination.kind = PREFIX_TABLE` (`staff_column`, `rows[]` = `prefix` / `non_zero` / `zero` / `severity`, `unmatched` = `report` / `severity`), lưu nguyên dạng bảng trong `config_definition` (không migration); khi chạy dịch thành bộ `RULES` dùng phép thử có sẵn (`PREFIX_IN` trên cột nhân viên — ô trống = không khớp; `HAS_VALUE` cột phải khác 0 — ô trống = không đạt; `BETWEEN 0 0` cột phải bằng 0 — ô trống = không đủ dữ liệu; logic ba giá trị). Mẫu không được chồng nhau (`PREFIX_TABLE_PREFIX_OVERLAP`) nên mỗi đơn khớp nhiều nhất một dòng; đơn không khớp → luật `chua_xac_dinh` "Chưa xác định loại" (mặc định Thông tin) khi bật báo. Kiểm tra: 1–50 dòng, mẫu 1–40 ký tự, không trùng / chồng, hai cột khác nhau, cột tồn tại và đúng kiểu (nhân viên chữ / mã, hai cột kia tiền / số), chỉ ROW, mức độ chỉ cho Không đủ dữ liệu. Kết quả qua `record_outcome` / `criterion_result` / `audit_finding` như bộ nhiều luật, câu "Nhân viên mã DT-: Ghi nợ cần khác 0 và Thực thu cần bằng 0 — cần kiểm tra", không chứa giá trị ô. Modal Kiểm tra: "Kiểm tra theo mã nhân viên" (Cột nhân viên, bảng mẫu, + Thêm dòng, checkbox Chưa xác định loại + mức độ); xem trước nhận tên / câu luật từ Rust (`CheckPreview.rules`) | WF-091, WF-087 | — **IN_REVIEW** 07/12/2026: `crates/audit-core/tests/staff_prefix_test.rs` (5 test: DT- / DN- đạt và không đạt, hoa thường, không khớp bật / tắt, ô nhân viên trống, ô tiền không hợp lệ, ô trống, mọi mã lỗi kiểm tra, lưu dạng bảng + bộ cũ không đổi, chạy Tệp Excel báo cáo cuối ngày → Kiểm tra → Lưu đọc lại bằng `load_run`); Vitest `staffPrefix.test.ts`; Playwright `apps/desktop/e2e/staff-prefix-check.e2e.ts`. Mẫu 3.12 (test bỏ qua, chỉ in số): 311 chứng từ, 311 "Chưa xác định loại" (dữ liệu chưa có mã) — chưa phải số được duyệt. Kiểm thử tay: `docs/testing/manual-test-WF-105.md` → Giao diện thay bởi CR-010 rồi CR-014; bộ đã lưu vẫn chạy, mở ra chỉ xem. |

### W13 — Lưu thường, màn xem lần chạy, tài liệu WF-105 (CR-009, đề xuất 07/12/2026)

| Task | Nội dung | Phụ thuộc | Tiêu chí / trạng thái |
|---|---|---|---|
| WF-106 | Nút Lưu không tạo phiên bản (phương án A1 / A2 / A3, CR-009 §2.3) | Chủ dự án chọn phương án | — **BLOCKED** 07/12/2026: chờ chọn phương án |
| WF-107 | Màn xem lần chạy: "← Quay lại sơ đồ" + Esc; ẩn hàng công cụ; chỉ tên quy trình, phiên bản, sơ đồ, bảng của lần chạy (CR-009 §3) | — | — **IN_REVIEW** 07/12/2026: `WorkflowTab.tsx` (`runView` khi có lần chạy đang xem: đầu trang = ← Quay lại sơ đồ, tên quy trình, vN · ngày bán · giờ chạy · trạng thái, nút Kỹ thuật; ẩn tiêu đề "Quy trình", hàng công cụ, "Chạy vN…", "So sánh với"; Esc đóng danh sách lần chạy / ngăn chi tiết bước trước rồi mới rời trang). Bấm bước → cuộn tới bảng: chưa làm, bấm bước vẫn mở ngăn chi tiết như cũ. Playwright `apps/desktop/e2e/run-view.e2e.ts` (3 test). Kiểm thử tay: `docs/testing/manual-test-WF-107.md` |
| WF-108 | `manual-test-WF-105.md`: đường đi bấm tới bảng mẫu, phần cơ chế (CR-009 §4) | WF-106 | — **SUPERSEDED** 07/12/2026 bởi WF-112 (CR-010) |

### W14 — Bộ tiêu chí dùng chung: "Theo bảng", phép khớp chữ, danh mục phép toán (CR-010, duyệt 08/12/2026)

| Task | Nội dung | Phụ thuộc | Tiêu chí / trạng thái |
|---|---|---|---|
| WF-113 | Enum `CompareOp`, `ArithOp`, `TextOp`, `Rounding` (ký hiệu, tên, kiểu, ô trống mặc định); IPC `list_operators`. Không bảng CSDL, không migration (CR-010 §6.4, chủ dự án 08/12/2026) | — | — **IN_REVIEW** 08/12/2026: `crates/audit-core/src/operators.rs` (`CompareOp` 7, `ArithOp` 5, `TextOp` 9, `PresenceOp` 2, `Rounding` NONE / DOWN / UP + scale 0–6; mỗi giá trị có mã JSON, ký hiệu, tên, số toán hạng, kiểu cột, ô trống mặc định); IPC `list_operators`; bản xem trước đọc `apps/desktop/src/seeds/operators.json`. Test: `operators_test.rs` (5: mã enum = mã JSON hai chiều, mã lạ bị từ chối, mục đủ thông tin / không trùng / ô trống mặc định §5.3, ba dạng làm tròn + giới hạn, bản JSON của bản xem trước khớp enum) + smoke IPC. Chưa có cách tính (WF-109, WF-114); không có giao diện nên không có kiểm thử tay |
| WF-109 | Phép khớp chữ: bằng, khác, bắt đầu, kết thúc, chứa, không chứa, mẫu `*` `?`; nhiều giá trị; hoa thường; ô trống theo phép (CR-010 §5) | WF-113 | — **IN_REVIEW** 08/12/2026: `criteria::Test` thêm `TEXT_EQ`, `TEXT_NE`, `STARTS_WITH`, `ENDS_WITH`, `CONTAINS`, `NOT_CONTAINS`, `MATCHES` (`values` 1–20, mỗi giá trị ≤ 40 ký tự, không trùng; `case_sensitive` tùy chọn, mặc định không phân biệt hoa thường, bỏ khoảng trắng); chỉ cột chữ / mã; mẫu `*` `?` `` so bằng thuật toán không quay lui bùng nổ (`operators::text_matches`); mẫu sai → `CRITERION_PATTERN_INVALID`; ô trống theo `on_missing`, ô không hợp lệ luôn Không xác định. Phép cũ (`EQUALS`, `IN_LIST`, `PREFIX_IN`, `CONTAINS_KEYWORD`) giữ nguyên JSON. Test: `text_match_test.rs` (10). Chưa có giao diện (WF-111) nên chưa có kiểm thử tay |
| WF-114 | Phép so sánh = ≠ > ≥ < ≤ với vế phải là hằng / cột / biểu thức; phép tính + − × ÷ |x| bằng số chính xác; ÷ người dùng chọn Không làm tròn (phân số chính xác) / Làm tròn xuống / lên tới 0–6 chữ số lẻ; ô trống = Không đủ dữ liệu (CR-010 §6.1–6.3) | WF-113 | — **IN_REVIEW** 08/12/2026: `crates/audit-core/src/compare.rs` (số chính xác = phân số `i128`, không số thực; + − × không làm tròn; ÷ làm tròn ngay tại phép theo lựa chọn `NONE` / `DOWN` / `UP` + 0–6 chữ số lẻ, số âm như FLOOR / CEILING; tràn số, chia 0, ô không hợp lệ, sai kiểu → Không xác định; ô trống → theo `on_missing` của tiêu chí, mặc định Không xác định, không coi là 0). Phép thử `COMPARE` (`cmp`, `left` tùy chọn, `right`, `high` cho `BETWEEN`); vế là cột / hằng / biểu thức; kiểm tra kiểu (tiền với tiền, số với số, ngày với ngày; không tiền × tiền, không số ÷ tiền), tối đa 3 tầng và 8 cột / số; theo nhóm cần "có dòng nào / mọi dòng" trừ khi mọi cột là giá trị cả nhóm. `Rounding` lưu `{ "mode": …, "scale": … }`. Test: `compare_test.rs` (10). Chưa có giao diện (WF-111) nên chưa có kiểm thử tay |
| WF-110 | `DECISION_TABLE`: cột chính + cột điều kiện + dòng có ưu tiên, dịch thành `RULES`; `PREFIX_TABLE` cũ đọc / chuyển được (CR-010 §4.1, §7) | WF-109, WF-114 | `criteria/decision_table.rs`, `decision_table_test.rs` (10); ô trống "≠ 0" = Sai; cảnh báo dòng bị che (chỉ trường hợp chắc chắn); IPC kiểm thử trả dòng áp dụng + cảnh báo — **IN_REVIEW** |
| WF-111 | Modal Kiểm tra: "Theo luật / Theo bảng", ưu tiên, ô biểu thức, phép đọc từ danh mục; thay `StaffPrefixTable` | WF-110 | `CellEditor`, `DecisionTableEditor`, `lib/cells.ts`, `lib/decisionTable.ts`; IPC `criteria_as_table`, `criteria_warnings`; vitest `decisionTable.test.ts` (7), Playwright `decision-table.e2e.ts` (3) — **IN_REVIEW** → **SUPERSEDED** 08/12/2026: giao diện thay bởi WF-125 (CR-014); phép khớp chữ và phép so sánh (WF-109, WF-114) vẫn dùng. |
| WF-112 | Tài liệu kiểm thử tay của bảng; thay `manual-test-WF-105.md` và WF-108 | WF-111 | `docs/testing/manual-test-WF-111.md` (cơ chế, danh mục phép, đường đi bấm, dữ liệu thử, M1–M14); `manual-test-WF-105.md` thành ghi chú chuyển hướng — **IN_REVIEW** 08/12/2026, chờ chủ dự án kiểm thử tay trên app desktop → **SUPERSEDED** 08/12/2026 bởi WF-128. |


### W15 — Gỡ bảng nhập / đối soát cũ (CR-011, duyệt 08/12/2026)

| Task | Nội dung | Phụ thuộc | Tiêu chí / trạng thái |
|---|---|---|---|
| WF-115 | Migration `0013`: dựng lại `audit_run` bỏ 4 cột cũ, `DROP` `payment`, `invoice_line`, `invoice`, `daily_summary`, `source_file`, `import_batch`, `sale_keyword_set`; gỡ `run_audit`, nhập Excel vào CSDL (`persist` ghi), `duplicates`, từ khóa SALE, chi tiết hóa đơn của phát hiện, ba số đếm `app_status` (CR-011 §8) | Sao lưu CSDL dev | — **IN_REVIEW** 08/12/2026: migration `0013_drop_legacy_import.sql` (dựng lại `audit_run` giữ mọi dòng, `DROP` 7 bảng); gỡ `repository::run_audit`, `business_days`, `list_runs`, từ khóa SALE, cặp đối chiếu, chi tiết hóa đơn / dòng báo cáo của phát hiện; `persist.rs` chỉ còn `file_name_of`, `file_sha256`, `check_file_date`; xóa `duplicates.rs`; `app_status` chỉ còn đường dẫn CSDL; hợp đồng giao diện 0.11.0. Test: `schema_test.rs` (0010 + 0013 giữ lần chạy cũ, bảng cũ không còn), `review_test.rs` viết lại không qua nhập, `hostile_workbook_test.rs` chuyển sang `workbook::read_sheet`; xóa `repository_test`, `persist_test`, `duplicate_test`, `import_gate_test`, `logging_test`. Chạy thử 0013 trên bản sao backup: 0 vi phạm khóa ngoại, số dòng các bảng còn dùng không đổi. Chưa chạy app thật sau migration |

### W16 — Bộ thư viện giao diện: Tailwind 4 + shadcn/ui + Radix (CR-012, duyệt 08/12/2026)

| Task | Nội dung | Phụ thuộc | Tiêu chí / trạng thái |
|---|---|---|---|
| WF-116 | Cài Tailwind 4, `radix-ui`, `lucide-react`, tiện ích shadcn; token màu hiện có, không preflight; chuyển một thành phần (đề xuất `SettingsModal` → `Dialog`) (CR-012 §4, §5) | Duyệt CR-012 | — **IN_REVIEW** 08/12/2026: `src/app.css` (lớp `theme`, `legacy`, `utilities`; token màu cũ), `components/ui/dialog.tsx`, `SettingsModal` → Dialog, Select: Esc khi danh sách mở chỉ đóng danh sách; `e2e/settings-dialog.e2e.ts` (2). Chi tiết CR-012 §11. Chưa chạy trên app desktop |
| WF-117 | `Button`, `Badge`, `Tooltip`; biểu tượng Lucide thay SVG viết tay (không đụng sơ đồ) | WF-116 | **IN_REVIEW** 08/12/2026: `ui/button.tsx`, `ui/tooltip.tsx`, `Badge`, Lucide; chi tiết CR-012 §12 |
| WF-118 | 6 hộp thoại còn lại → `Dialog`, mỗi commit một cái | WF-116 | **IN_REVIEW** 08/12/2026: 6 hộp thoại → `Dialog` / `SheetContent` / `DialogFrame`; CR-012 §12 |
| WF-119 | `Select` → Radix Select, giữ API, 5 dòng rồi cuộn, vai trò `combobox` / `listbox` / `option`; sửa `pick` trong e2e nếu cần | WF-116 | **IN_REVIEW** 08/12/2026: chủ dự án chọn B; `Select` trên Radix Select, giữ API; e2e đọc `data-value` và mở danh sách để đọc mục; CR-012 §12 |
| WF-120 | `ResultTable` → TanStack Table + Virtual, bỏ giới hạn 500 dòng (theo Q-2) | WF-116 | **IN_REVIEW** 08/12/2026: TanStack Virtual, bỏ giới hạn 500 dòng; không thêm TanStack Table; CR-012 §12 |
| WF-121 | Popover "Giải thích", badge "Lần chạy", thanh bên → `Popover` / `Sheet` không làm mờ | WF-116 | **IN_REVIEW** 08/12/2026: Popover cho "Giải thích" và "Lần chạy"; thanh bên giữ `<aside>` (lý do CR-012 §12) |
| WF-122 | Bật preflight, xóa CSS thừa, đo bundle trước / sau | WF-117…121 | **IN_REVIEW** 08/12/2026: preflight dưới lớp `legacy`, xóa 182 khối CSS; CSS 55,83 → 44,64 kB; CR-012 §12 |
| WF-123 | *(Tùy chọn, Q-3)* TanStack Query cho hàm đọc của `api.ts` | WF-122 | Không làm (Q-3 = A) |

### W17 — Bộ tiêu chí kiểu "Nếu – thì" (CR-014, duyệt 08/12/2026)

| Task | Nội dung | Phụ thuộc | Tiêu chí / trạng thái |
|---|---|---|---|
| WF-124 | Lõi: kiểu `CONDITIONAL` (Nếu – thì, tiêu chí tiếp theo Bắt buộc / Cấm / Tùy chọn, Ngược lại), theo dòng / theo nhóm trong một bộ | CR-014 | R1–R3 viết theo cách mới cho đúng kết quả HD1…HD10 của `criteria_rules_test.rs` — `IN_REVIEW` (08/12/2026: `criteria/conditional.rs`, 4 test `conditional_*`; §3.7 dừng khi không xác định: 2 test `conditional_undetermined_*`) |
| WF-125 | Giao diện mới thay `CriteriaModal`; xóa giao diện "Theo luật / Theo bảng"; bộ cũ chỉ xem | WF-124, WF-126 | Dựng được bộ SALE trong bản xem trước — `IN_REVIEW` 08/12/2026: `CriteriaModal` viết lại, `lib/conditionalDraft.ts` (+4 vitest); xóa `DecisionTableEditor`, `lib/decisionTable.ts`, lệnh `criteria_as_table` / `criteria_warnings` |
| WF-126 | Xem trước: bảng tình huống sinh từ quy tắc | WF-124 | vitest khớp CR-014 §3.4 — `IN_REVIEW` (08/12/2026: `lib/conditionalRules.ts`; ô "Nếu" = Không xác định của Bắt buộc theo công thức, xem CR-014 Q-5) |
| WF-127 | e2e thay test của giao diện cũ bằng test bộ SALE | WF-125 | Playwright xanh — `IN_REVIEW` 08/12/2026: `e2e/conditional-rules.e2e.ts` (dựng R1–R2, bảng tình huống, xem trước, lưu, mở lại; bộ cũ chỉ xem); xóa `criteria-rules`, `decision-table`; sửa phần tiêu chí của `column-groups` |
| WF-128 | Hướng dẫn thử tay, ghi chú CR-010 | WF-127 | — `IN_REVIEW` 08/12/2026: `docs/testing/manual-test-WF-125.md`; CR-010 có dòng "thay bởi CR-014" |
| WF-129 | Lịch sử chạy hiện các chỗ không xác định của bước dừng (CR-014 §3.7) | WF-125 | Cần đổi hợp đồng lỗi bước — chưa làm; 09/12/2026 gộp vào WF-134 (CR-015) |

### W18 — Hệ thiết kế Navy / Blue, mọi màn hình (CR-015, `PROPOSED` 09/12/2026)

| Task | Nội dung | Phụ thuộc | Tiêu chí / trạng thái |
|---|---|---|---|
| WF-130 | Token màu / chữ mới, bí danh tên cũ, bỏ nền vân giấy | CR-015 | `IN_REVIEW` 09/12/2026: `styles.css` `:root` theo CR-015 §2.1 (tên cũ là bí danh), `app.css` thêm lớp Tailwind `navy`, `blue`, `in`, `out`, `warn`…; bỏ nền vân giấy, dấu tròn đỏ rượu, font serif; mã màu viết cứng trong `styles.css`, `Badge`, `button`, `dialog` đổi sang token. build, vitest 161, e2e 28 xanh |
| WF-131 | Component `ui/` theo token mới, Badge theo nghĩa | WF-130 | `IN_REVIEW` 09/12/2026: `Tone` đổi tên theo nghĩa (`info`, `ok`, `warn`, `error`, `neutral`, `muted`; thay `accent`, `teal`, `amber`, `danger`) ở mọi chỗ dùng; Badge có biểu tượng cho `error`; Button, Tooltip, Popover, Dialog, Sheet, Select dùng token mới, bo góc theo CR-015 §2.3. build, vitest 161, e2e 28 xanh |
| WF-132 | Thanh công cụ tab Quy trình 2 tầng (CR-015 §5.1) | WF-131 | `IN_REVIEW` 09/12/2026: `WorkflowTab` tầng 1 quy trình + ⋯ + Quy trình mới, tầng 2 phiên bản + nhãn "Đang xem vN" + Sửa / Tạo phiên bản mới + Kỹ thuật; Sửa thành nút phụ, Chạy vN là nút chính duy nhất, ở thanh trên sơ đồ với dòng "Đang chọn phiên bản vN để thực thi"; bỏ `.wf-toolbar`, `.wf-version`. build, vitest 164, e2e 28 xanh |
| WF-160 | Lõi thống kê quy trình + lần chạy gần nhất (CR-015 §5) | CR-015 §5 | `IN_REVIEW` 09/12/2026: `workflow_store::run_stats` (đếm theo `COMPLETED` / `PARTIAL` / `FAILED`, thời gian trung bình ms bằng `julianday` trên giờ có `+07:00`; giờ không đọc được bị bỏ khỏi trung bình, không tính là 0; không có lần chạy → `None`), lệnh `get_workflow_stats`, `api.getWorkflowStats` + bản xem trước. Không tính tỷ lệ ở lõi: giao diện hiện từ số đếm. Test: `workflow_stats_test` (4), smoke IPC. fmt, clippy, cargo test 393, vitest 164 xanh |
| WF-161 | Trang chi tiết: đầu trang + 4 tab | WF-166 | `IN_REVIEW` 09/12/2026: một dòng đầu trang (← danh sách, tên + mã + Đang dùng / Đã lưu trữ, tab Tổng quan · Sơ đồ · Phiên bản · Lịch sử, Kỹ thuật, Chạy vN…, ⋯ = Đổi tên, Nhân bản, Tạo phiên bản mới, Lưu trữ / Hiện lại). Sơ đồ mở trước; thanh mảnh chọn phiên bản + Sửa / Tạo phiên bản mới; sơ đồ lấp phần còn lại. Tab giữ nguyên khi mở rồi quay lại từ lần chạy. Bỏ ô chọn quy trình và menu "Quy trình mới ▾": đổi / tạo quy trình qua trang danh sách. Tổng quan, Phiên bản (Xem), Lịch sử (Mở) ở mức tối thiểu; WF-162/164/165 làm đầy, popover "Lần chạy" trên sơ đồ còn đến WF-165. e2e: `workflow-detail.e2e.ts` (5), e2e cũ đi qua trang danh sách. build, vitest 164, e2e 38 xanh |
| WF-162 | Tab Tổng quan | WF-160, WF-161 | `IN_REVIEW` 09/12/2026: hai thẻ. Thông tin chung: mã, trạng thái, mô tả ("Chưa có mô tả" khi trống), ngày tạo = lúc lưu v1, người tạo = "Người dùng cục bộ" (G-3), phiên bản mới nhất, số phiên bản. Lần chạy (từ `get_workflow_stats`, đếm lại sau mỗi lần chạy / chạy lại): tổng, Hoàn tất / Một phần / Không lưu được kèm tỷ lệ trên tổng (chỉ hiển thị, không phải tiền), thời gian chạy trung bình ("Chưa có" khi lõi trả rỗng, không thay bằng 0), lần chạy gần nhất. Bỏ "danh mục" theo Q-2. e2e: số liệu khớp dữ liệu mẫu + quy trình chưa chạy. build, vitest 164, e2e 39 xanh |
| WF-163 | Tab Sơ đồ 3 vùng (gồm WF-133) | WF-161 | `IN_REVIEW` 09/12/2026: trình sửa chiếm trọn trang: một thanh (tên, Hoàn tác / Làm lại / Giải thích dạng biểu tượng, Kỹ thuật, ghi chú, Lưu nháp, Lưu thành phiên bản, Bỏ bản nháp, Hủy); dưới là danh mục bước (trái, luôn hiện, kéo vào sơ đồ) · sơ đồ · khung Thuộc tính (phải: bước / đường nối đang chọn, không chọn gì thì tên + mô tả quy trình; luôn có phần Kiểm tra và ghi chú lưu). Thu phóng −, %, +, Vừa khung nổi ở góc sơ đồ, cả khi xem và khi sửa (`lib/zoom.ts` + vitest). Nút "Danh mục bước" bỏ (danh mục luôn hiện). e2e: bố cục 3 vùng, thu phóng; build, vitest 168, e2e 41 xanh |
| WF-164 | Tab Phiên bản + Khôi phục | WF-161 | `IN_REVIEW` 09/12/2026: bảng phiên bản (Mới nhất / Đã lưu, Có bản nháp, ngày lưu, ghi chú; hàng đang xem tô nền). Hàng mới nhất: Xem, Sửa; hàng cũ: Xem, Khôi phục. Khôi phục hỏi lại rồi lưu bản chép y nguyên thành v(n+1), ghi chú "Khôi phục từ vN"; không phiên bản nào bị ghi đè; từ chối khi bản cũ có bước không còn trong danh mục. Dùng lệnh lưu phiên bản sẵn có, không thêm lệnh lõi. e2e: khôi phục v1 tạo v3 giống v1, Sửa từ bảng |
| WF-165 | Tab Lịch sử (gồm WF-134) | WF-161 | `IN_REVIEW` 09/12/2026: Lịch sử lọc theo kết quả (Tất cả / Hoàn tất / Một phần / Không lưu được, kèm số); nút "Lần chạy" ở góc trên phải khung sơ đồ, cách 1rem; danh sách chỉ còn các lần chạy (bỏ "Chỉ xem sơ đồ" và phần "Lần chạy đang xem", Chạy lại lên đầu màn lần chạy) |
| WF-166 | Thanh bên + trang danh sách quy trình | WF-160 | `IN_REVIEW` 09/12/2026: `Sidebar` (thay `Masthead`: thương hiệu, Quy trình, Cài đặt, chân là tệp dữ liệu + menu tài khoản mở lên trên); `WorkflowList` là trang mở đầu: tìm theo tên / mã (bỏ dấu), lọc đã lưu trữ, cả thẻ bấm được để vào quy trình (chủ dự án 09/12/2026: bỏ nút Mở / Chạy trên thẻ), thẻ có mã, phiên bản mới nhất, lần chạy gần nhất + trạng thái, số lần chạy. Thanh bên thu gọn thành biểu tượng (nhớ trên máy). Màn quy trình: toàn chiều rộng, không lề; một thanh gọn trên sơ đồ (← về danh sách, quy trình, ⋯, Quy trình mới, phiên bản, Sửa, Tạo phiên bản mới, Kỹ thuật, Chạy vN…); sơ đồ chiếm phần còn lại của cửa sổ. Chưa có mục "Lần chạy" toàn cục (cần lệnh mới, làm cùng WF-165). e2e: `workflow-list.e2e.ts` (5), các e2e cũ vào qua `openWorkflowScreen`. build, vitest 164, e2e 33 xanh |
| WF-167 | Đường nối có hiệu ứng dòng chảy màu từ điểm đầu tới điểm cuối (chủ dự án 09/12/2026) | WF-163 | `IN_REVIEW` 09/12/2026: nét Blue chạy theo chiều dây (CSS, 1,2 s), khi xem và khi sửa; dây của bước bị bỏ qua không chạy; tắt khi hệ thống bật giảm chuyển động. e2e |
| WF-133 | Sơ đồ: thẻ bước, cạnh nối | WF-131 | `IN_REVIEW` 09/12/2026 (cùng WF-163): dải màu theo loại bước (Tệp Navy, Đối soát Blue, Kiểm tra Cảnh báo, Kết quả Trung tính; trạng thái lần chạy vẫn đè lên), chọn = viền Blue, bước có lỗi = chấm đỏ + chữ "Có lỗi" |
| WF-134 | Màn xem lần chạy mới + WF-129 | WF-131, WF-136 | `IN_REVIEW` 09/12/2026 (cùng WF-165), trừ WF-129: đầu màn ← Sơ đồ, tên · thời điểm chạy, phiên bản, ngày bán, kích hoạt, trạng thái, tệp (SHA-256 khi Kỹ thuật), Chạy lại; trái là các bước theo thứ tự chạy (trạng thái, vào / ra, thời gian), bấm để xem chi tiết bước ở đầu cột phải; phải là bảng kết quả và danh sách kết quả như cũ; không còn sơ đồ. Chưa làm: chip lọc theo Đạt / Chênh lệch / Không xác định (bảng kết quả chưa có bộ lọc dùng chung), ngăn chi tiết dòng dưới bảng, số chỗ không xác định của bước dừng (WF-129 cần đổi hợp đồng lỗi bước ở lõi). Bản xem trước: lần chạy mẫu có nhật ký bước (số liệu 0) |
| WF-135 | 5 hộp thoại cấu hình: form + xem trước | WF-131 | `IN_REVIEW` 09/12/2026: khung hộp thoại dùng chung nhận phần xem trước và trạng thái kiểm tra. Đối soát, Kiểm tra: cấu hình bên trái, xem trước trên tệp thật bên phải luôn hiện (hẹp hơn 900px thì xếp dọc; trong Cài đặt vẫn xếp dọc). Đầu hộp: "Hợp lệ" / "n lỗi" có biểu tượng (cả Tệp Excel). Chân hộp: Hủy trái, ghi chú, nút chính Blue phải (cả Tệp Excel, Chạy; "Đóng" đổi thành "Hủy"). Lỗi chặn có biểu tượng đỏ, ghi chú biểu tượng màu cảnh báo. Chưa làm: hộp Tệp Excel giữ một cột vì bảng cột đã là phần xem trên tệp mẫu; hộp Cài đặt không đổi bố cục. e2e |
| WF-136 | Định dạng số có dấu + màu nghĩa | WF-130 | `IN_REVIEW` 09/12/2026: `formatSignedMoney` (`lib/format.ts`) và `signedCellText` (`lib/reconcileSet.ts`, đọc dấu của DECIMAL từ chữ lõi trả, không tính lại) trả chữ có dấu + / − và hướng `in` / `out` / `zero` / `none`; lớp `.amount-*` tô màu. Dùng ở cột Chênh lệch của bảng đối soát (chỉ dấu, nền ô vẫn theo kết quả), `FindingPanel`, `RunFindings`. vitest 164 (+3), e2e 28 xanh |
| WF-137 | Xóa tên cũ / CSS thừa, đo bundle, thử tay | WF-132…136 | `IN_REVIEW` 09/12/2026: bỏ 17 bí danh màu cũ (`--paper*`, `--ink*`, `--rule*`, `--accent*`, `--teal*`, `--amber*`, `--danger*`) và lớp Tailwind theo tên cũ, mọi chỗ dùng trỏ thẳng tên theo vai trò; bỏ 14 bộ chọn không còn thành phần nào dùng. CSS 58,05 → 56,23 kB (gzip 12,72 → 12,21); JS 686 kB (gzip 204). Tài liệu thử tay `docs/testing/manual-test-WF-130.md` (chưa có người thử) |

### W19 — Đối soát nhiều tệp; Tệp Excel đọc nhiều tệp (CR-016, `PROPOSED` 09/12/2026)

| Task | Nội dung | Phụ thuộc | Tiêu chí / trạng thái |
|---|---|---|---|
| WF-140 | Lõi `ReconcileSet` N tệp, ô trống khi thiếu, cấu hình cũ không đổi | CR-016 | `TODO` → 09/12/2026 (CR-018): chỉ phần tệp nhiều ngày (khóa Ngày + Mã) còn trong MVP, làm ở WF-172; phần N tệp khác hướng đi |
| WF-141 | Cổng `sources` nhiều cạnh, validator 2…8, đọc sơ đồ cũ | WF-140 | `TODO` → **KHÁC HƯỚNG ĐI** 09/12/2026 (CR-018): chuyển sang off-direction |
| WF-142 | `source.excel` nhận nhiều tệp khi chạy | CR-016 | `TODO` → **KHÁC HƯỚNG ĐI** 09/12/2026 (CR-018): chuyển sang off-direction |
| WF-143 | Hộp Chạy: chọn nhiều tệp / thư mục | WF-142 | `TODO` → **KHÁC HƯỚNG ĐI** 09/12/2026 (CR-018): chuyển sang off-direction |
| WF-144 | Hộp Đối soát N tệp | WF-141 | `TODO` → **KHÁC HƯỚNG ĐI** 09/12/2026 (CR-018): chuyển sang off-direction |
| WF-145 | Bảng kết quả N tệp; tiêu chí đọc cột mới | WF-144 | `TODO` → **KHÁC HƯỚNG ĐI** 09/12/2026 (CR-018): chuyển sang off-direction |
| WF-146 | Đo hiệu năng, thử tay | WF-145 | `IN_REVIEW` 09/12/2026 (CR-018): đo + sửa bước lưu, 200 000 dòng 60 s → 16–24 s (CR-018 §6); còn thử tay trên tệp thật |

### W20 — Sao kê ngân hàng + mô hình gợi ý cách đọc (CR-017, **khác hướng đi** 09/12/2026, CR-018)

| Task | Nội dung | Phụ thuộc | Tiêu chí / trạng thái |
|---|---|---|---|
| WF-150 | M0: từ điển mẫu sao kê + fixture đã che | CR-017 Q-1, tệp mẫu | `BLOCKED`: chờ duyệt phạm vi + tệp mẫu → **KHÁC HƯỚNG ĐI** 09/12/2026 (CR-018): chuyển sang off-direction |
| WF-151 | M1: `header_row`, `section_rows` tổng quát; BC KiotViet chuyển sang | CR-017 | `TODO` (không cần tệp ngân hàng) → **KHÁC HƯỚNG ĐI** 09/12/2026 (CR-018): chuyển sang off-direction |
| WF-152 | M1: `debit_credit`, cách đọc sẵn từng ngân hàng | WF-150, WF-151 | `TODO` → **KHÁC HƯỚNG ĐI** 09/12/2026 (CR-018): chuyển sang off-direction |
| WF-153 | M1: giao diện | WF-152 | `TODO` → **KHÁC HƯỚNG ĐI** 09/12/2026 (CR-018): chuyển sang off-direction |
| WF-154 | M2: ADR-014 | WF-150 | `TODO` → **KHÁC HƯỚNG ĐI** 09/12/2026 (CR-018): chuyển sang off-direction |
| WF-155 | M2: đặc trưng + suy luận + script huấn luyện | WF-154 | `TODO` → **KHÁC HƯỚNG ĐI** 09/12/2026 (CR-018): chuyển sang off-direction |
| WF-156 | M2: nút "Gợi ý cách đọc" | WF-155 | `TODO` → **KHÁC HƯỚNG ĐI** 09/12/2026 (CR-018): chuyển sang off-direction |
| WF-157 | M3: PDF / OCR Windows | duyệt riêng | ngoài phạm vi MVP |

### W22 — Trình sửa sơ đồ: kéo canvas, thanh trên cùng, chạy thử, khung bước (CR-019, 09/12/2026)

| Task | Nội dung | Phụ thuộc | Tiêu chí / trạng thái |
|---|---|---|---|
| WF-180 | Kéo nền canvas; vùng vẽ theo khung nhìn + một khung quanh các bước | CR-019 | `IN_REVIEW` 09/12/2026 (e2e) |
| WF-181 | "Thêm" đặt bước giữa màn hình và mở hộp cấu hình | CR-019 | `IN_REVIEW` 09/12/2026 (e2e) |
| WF-182 | Thanh trên cùng: tên + bút, nhãn kiểm tra có danh sách lỗi, gấp hai cột; lý do khóa "Lưu thành phiên bản" | CR-019 | `IN_REVIEW` 09/12/2026 (e2e) |
| WF-183 | Chạy thử bản đang sửa, không lưu (`run_draft`, `run_workflow_draft`) | CR-019 | `IN_REVIEW` 09/12/2026 (cargo test + e2e) |
| WF-184 | Nút Lần chạy không đè khung bước; nút đóng ở mọi khung bên phải; khung bước tóm tắt bằng lời | CR-019 | `IN_REVIEW` 09/12/2026 (e2e) |

## 4. Thứ tự đề xuất

`WF-001 → WF-002 → WF-003 → W1 → W2 → W3 → W4 → W5 → W6 → W7 → W8 → W9 → W10`

W7 (CR-002): `WF-070 → WF-071 → WF-072 → (WF-073, WF-074, WF-076) → WF-077 → WF-075 → WF-078 → WF-079`; WF-080 bị thay (CR-005), WF-081 khác hướng đi (CR-005 Q-2).

W8 (CR-003): `WF-082 → WF-083 → WF-084`; song song `WF-085 → WF-086`. Làm WF-082 → WF-084 trước vì sửa lỗi đang chặn người dùng (đối soát không có cột).

W9 (CR-004): `WF-087 → WF-089 → WF-092 → WF-093`; song song `WF-090 → WF-091`; WF-088 làm bất kỳ lúc nào sau WF-083.

W10 (CR-005): `WF-094 → WF-095 → (WF-096, WF-097, WF-098) → WF-099`.

W11…W17: theo bảng từng giai đoạn ở trên.

W18 (CR-015): `WF-130 → WF-131 → WF-136 → WF-132` (xong); tiếp `WF-160 → WF-166 → WF-161 → (WF-162, WF-163, WF-164, WF-165) → WF-135 → WF-137` (§5, 09/12/2026). W19 (CR-016): `WF-140 → WF-141 → WF-142 → (WF-143, WF-144) → WF-145 → WF-146`. W20 (CR-017): `WF-151` làm ngay được; `WF-150 → WF-152 → WF-153 → WF-154 → WF-155 → WF-156`. Ưu tiên 09/12/2026: W18 → W19 → W20. Việc còn mở và việc khác hướng đi: xem [`decisions-index.md`](../decisions-index.md) §3–§4.

W1–W2 có giá trị ngay cả khi chưa có canvas: tab Đối soát chạy qua engine có nhật ký từng bước và phiên bản. Canvas (W3–W4) là phần tốn công nhất nên làm sau khi lõi ổn định.

## 5. Rủi ro

| Rủi ro | Giảm thiểu |
|---|---|
| Workflow trở thành "ngôn ngữ lập trình" trá hình | Danh mục node đóng; tham số khai báo; không node code/HTTP (ADR-011) |
| Kết quả khác `run_audit` hiện tại sau khi chuyển sang engine | WF-012 yêu cầu so khớp từng kết quả trên tệp thật + test hồi quy |
| Mapping cố định vỡ khi KiotViet đổi mẫu xuất | WF-003 trước W1; validation hiện có chặn nhiều trường hợp nhưng không chặn được cột số bị đổi chỗ (mục 6) |
| Theo dõi thư mục cần thêm quyền hệ thống tệp | Quyền giới hạn đúng thư mục người dùng chọn; kiểm tra tĩnh capabilities cập nhật theo |
| Phạm vi canvas phình to | Chỉ những gì WF-FR-006 yêu cầu; không marketplace (`plan.md` §4.2) |
| Người dùng cấu hình sai kiểu cột / cấp độ so → sai tiền (W7, W8) | Kiểu cột và cấp độ bắt buộc khai báo; gợi ý kiểu chỉ khi tên và số liệu khớp, ô không chắc để trống (CR-003); xem trước + chạy thử; chỉ chạy thật sau "Dùng bản này" của quy trình (thay bước duyệt, CR-003); kết quả ghi "Quy tắc do bạn tạo"; xem trước kết quả về sau (WF-081) |
| Bỏ duyệt định nghĩa làm mất kiểm soát (W8) | Trạng thái và sự kiện vẫn ghi tự động; phiên bản chỉ thêm; chạy thật theo bản ghim của quy trình đang dùng; lần chạy ghi phiên bản + SHA-256 mọi định nghĩa |
| Hai cách làm cùng một kiểm tra (cũ và mới) gây nhầm (W7) | Ghi nguồn quy tắc trên mỗi kết quả; bỏ phần cũ bằng quyết định riêng (WF-080) |

## 6. Ghi chú: mapping hiện tại hoạt động thế nào

- **Chi tiết hóa đơn:** bộ đọc tìm dòng tiêu đề có ô đầu là `Mã hóa đơn`, rồi tra cột **theo tên tiêu đề** (`Tổng tiền hàng`, `Giảm giá`, `Tên hàng`…). Đổi thứ tự cột vẫn đọc đúng; đổi **tên** cột thì kiểm tra báo "thiếu cột bắt buộc" (với cột bắt buộc) hoặc cột đó thành trống.
- **Báo cáo cuối ngày:** tệp không có tiêu đề cho từng cột tiền, nên bộ đọc dùng **vị trí cột cố định** đã kiểm chứng trên tệp thật (B = mã chứng từ, M = tổng tiền hàng, N = giảm giá, P = doanh thu, Q = thu khác, U = thực thu, V = ghi nợ) cùng nhãn `Ngày bán:`… ở phần đầu. Nếu KiotViet chèn thêm một cột số, giá trị có thể bị đọc lệch cột mà kiểm tra hiện tại không phát hiện được. Đây là lý do WF-003 đứng trước.
- Hai tệp **không** giống nhau từ đầu: một tệp là mỗi dòng một sản phẩm, header hóa đơn lặp lại; tệp kia chia mục theo phương thức thanh toán, có dòng tổng, dòng xuống hàng. Việc ghép hai tệp diễn ra **lúc đối soát**, theo mã hóa đơn, sau khi cộng các dòng của cùng một chứng từ.

## 7. WF-003 đã làm (04/12/2026)

| Phần | Nội dung |
|---|---|
| Profile báo cáo cuối ngày | `import_engine::profile::DailyProfile`: chữ cái cột cho từng trường + **tiêu đề kiểm tra** (nhãn phải nằm ở ô nào của dòng tiêu đề hoặc dòng trên). Mặc định = bố cục đã kiểm chứng (B, M, N, P, Q, R, S, T, U, V, K, H/I). Chèn thêm cột → lỗi `PROFILE_HEADER_MISMATCH` chỉ rõ ô mong đợi và cột nhãn đang nằm, thay vì đọc lệch. |
| Profile chi tiết hóa đơn | `InvoiceProfile`: trường → tên cột trong tệp (34 trường, 4 bắt buộc). |
| Cặp đối soát | `audit_core::reconcile_profile`: mỗi cặp = Σ trường báo cáo (có dấu ±) **=** một trường chi tiết hóa đơn; bật/tắt, thêm cặp mã riêng (vd. `NO01`). Mặc định = BC02–BC05. BC01 luôn chạy. |
| Lưu phiên bản | Bảng `mapping_profile` (migration 0004), append-only, v1 = mặc định (test bảo đảm khớp code). `source_file.profile_version`, `audit_run.reconcile_profile_version`. |
| Giao diện | Tab "05 Cấu hình đối soát": sửa bản nháp, kiểm tra thử với một tệp (không ghi), lưu kèm ghi chú, lịch sử, nạp lại phiên bản cũ, về mặc định. |
| Kiểm chứng | Dữ liệu đọc từ 2 tệp 3.12.26 trùng từng byte trước/sau; đối soát cho cùng 8 dòng trả hàng, 0 lỗi. |

Còn lại cho DATA-003..005: chọn sheet/dòng tiêu đề và xem dòng thô khi lập profile mới.

## 8. WF-002 + WF-010 đã làm (04/12/2026)

- **Danh mục node đóng** (`catalog.rs`): 20 loại, 4 loại "dành chỗ" bị từ chối khi dùng (`source.return_detail`, `rule.return_reconcile` chờ tệp trả hàng; `output.export_excel` chờ APP-013; `output.notify_local`). Không có `trigger.schedule` (WF-Q3). Thêm so với spec: `rule.return_pairing` (bước 4, RT01). Bỏ `flow.filter_day` (dữ liệu đã lọc theo ngày ở nguồn).
- Cổng có kiểu cố định hoặc theo tham số `file` (`daily_report` / `invoice_detail` / `return_detail`), nên `import.*` dùng chung cho mọi loại tệp. `import.validate` và `import.duplicate_check` cho ra lại tệp (đi tiếp khi không lỗi) và báo cáo kiểm tra.
- **Validator** báo mọi lỗi một lần, mỗi lỗi có mã ổn định và bước/cạnh gây lỗi: phiên bản định dạng, tên, mã bước (trùng/sai ký tự), loại lạ, loại dành chỗ, tham số (thiếu/lạ/sai), cạnh tới bước/cổng không có, **sai kiểu cổng**, một cổng nhận hai cạnh, cổng bắt buộc chưa nối, **vòng lặp**, số bước kích hoạt ≠ 1, bước không nối từ kích hoạt, kết quả quy tắc không đi tới `output.store_run`.
- **Thứ tự chạy** theo topo, hòa thì theo thứ tự khai báo ⇒ cùng định nghĩa luôn cùng thứ tự.
- Kiểm chứng: 20 test; thử phá validator (bỏ kiểm tra kiểu cổng, bỏ kiểm tra bước không nối) thì test tương ứng đỏ.

Tiếp theo: WF-011 (executor: SKIPPED/PARTIAL/FAILED), rồi WF-012 bọc node vào hàm có sẵn và so kết quả với `run_audit` trên tệp 3.12.26.

## 9. WF-011 + WF-012 đã làm (04/12/2026)

**Executor** (`workflow_engine::execute`), không biết nghiệp vụ; mỗi bước do một `NodeHandler` làm:

- Chạy theo thứ tự đã kiểm tra, mỗi bước tối đa một lần.
- Bước chỉ chạy khi mọi cổng vào đã có dữ liệu; nếu không thì `SKIPPED` và ghi **nguyên nhân gốc**: bước phía trước lỗi (`UPSTREAM_FAILED`), bước phía trước chạy được nhưng không cho dữ liệu ra, vd. tệp có lỗi kiểm tra (`BLOCKED`), hoặc nhánh rẽ không được chọn (`BRANCH_NOT_TAKEN`, không tính là lỗi).
- `INSUFFICIENT_DATA` là trạng thái riêng (thiếu cột/giá trị), không đoán.
- **"Gộp kết quả" vẫn chạy với các bước còn sống** và ghi lại bước nào thiếu, để một bước lỗi không làm mất kết quả của các bước độc lập (vd. báo cáo cuối ngày sai ngày → vẫn lưu kết quả bước 1).
- Lần chạy: `COMPLETED` khi mọi bước chạy; `FAILED` khi không lưu được gì; còn lại `PARTIAL`. Nhật ký bước chỉ có mã, số bản ghi, thời gian.

**Handler đối soát** (`audit_core::workflow::run_workflow`): mỗi bước gọi đúng hàm đang dùng — kiểm tra tệp theo cấu hình cột, chống nhập trùng (SHA-256, mã hóa đơn), đọc cột, ghi sổ, DG06/DG01, phép so bước 2, RT01, lưu lần đối soát. Tham số phiên bản (`profile_version`, `keyword_version`) cho phép chạy lại với cấu hình cũ.

Kiểm chứng: mẫu "Đối soát ngày" trên tệp giả lập và **tệp thật 3.12.26** cho đúng tập kết quả của `run_audit`; tệp báo cáo sai ngày → nhánh báo cáo dừng, bước 1 vẫn được lưu, lần chạy `PARTIAL`; chạy lại cùng cặp tệp → không nhập lại, không lưu, `FAILED` (đúng WF-FR-005). Thử phá handler (DG06 lọc nhầm quy tắc) và executor (bỏ "gộp với bước còn sống") thì test tương ứng đỏ.

Tiếp theo: WF-013 (migration lưu `workflow_run` / `workflow_node_run`, append-only), WF-014 (tab Đối soát chạy qua workflow; người dùng không thấy khác biệt).

## 10. WF-013 + WF-014 đã làm (04/12/2026)

- **Migration 0006**: `workflow`, `workflow_version` (định nghĩa + SHA-256), `workflow_run` (ngày bán, kích hoạt, trạng thái, liên kết `audit_run`), `workflow_node_run` (thứ tự, trạng thái, nguyên nhân bỏ qua, mã lỗi, số bản ghi, thời gian, bước thiếu ở cổng gộp). Cả 4 bảng **append-only** (trigger chặn UPDATE/DELETE); nhật ký ghi một lần khi lần chạy kết thúc.
- **Mẫu có sẵn** được lưu từ Rust khi chạy lần đầu (`daily-audit-ledger`, `daily-audit-files`); bản dựng sau có định nghĩa khác thì thêm phiên bản mới, giữ bản cũ. Vòng đời DRAFT/ACTIVE/RETIRED để WF-020; hiện bản mới nhất là bản chạy.
- **Tab Đối soát chạy qua workflow** "Đối soát ngày từ dữ liệu đã nhập" (`source.ledger` → bước 1, 2, 4 → lưu). Kết quả, thông báo "Chưa nhập báo cáo cuối ngày" và mã lỗi `AUDIT_INVOICE_DETAIL_MISSING` giữ nguyên; kết quả trả thêm `workflowRunId`, `workflowStatus`, `workflowVersion` (hợp đồng UI 0.7.0). Thiếu chi tiết hóa đơn vẫn ghi một lần chạy `FAILED` để tra cứu.
- Kiểm chứng: tập kết quả trùng `run_audit` (có/không có báo cáo cuối ngày; tệp thật 3.12.26: 11 kết quả); smoke IPC xanh.

Tiếp theo: W2 (WF-020 vòng đời phiên bản, WF-021 chạy lại lần cũ cho cùng kết quả), W3 (WF-030 canvas chỉ xem, WF-031 xem từng bước của lần chạy).

## 11. WF-020 + WF-021 đã làm (04/12/2026)

- **Migration 0007**: `workflow_version.origin` (`BUILTIN`/`USER`); `workflow_version_event` ghi mỗi lần đổi trạng thái (append-only, sự kiện mới nhất là trạng thái hiện tại); `workflow_run.inputs_json`, `workflow_run.rerun_of`.
- **Vòng đời** (`audit_core::workflow_store`): `save_draft` (kiểm tra đầy đủ; trùng bản mới nhất → `WORKFLOW_UNCHANGED`), `activate` (bản đang dùng chuyển `RETIRED`, luôn đúng một `ACTIVE`), `restore` (chép bản cũ thành bản mới rồi kích hoạt, không viết lại lịch sử). Chỉ bản `ACTIVE` chạy ở tab Đối soát; bản nháp không chạy.
- **Mẫu có sẵn của ứng dụng** khi đổi ở bản dựng sau: tự kích hoạt nếu đang dùng mẫu có sẵn; nếu người dùng đang dùng bản tự chỉnh thì mẫu mới chỉ thêm ở dạng nháp, **không đè**.
- **Ghim đầu vào trước khi chạy**: phiên bản từ khóa SALE, phiên bản quy tắc so sánh, đúng lô báo cáo cuối ngày và lô chi tiết hóa đơn; ghi vào `inputs_json` kèm tên tệp, SHA-256 và phiên bản cấu hình cột của từng nguồn.
- **Chạy lại** (`rerun`, lệnh `rerun_workflow_run`): dùng đúng phiên bản workflow cũ (kể cả đã `RETIRED`) và đúng các ghim; tạo lần đối soát mới, lần cũ giữ nguyên; ghi `rerun_of`.
- Kiểm chứng: sau khi đổi từ khóa, tắt BC05 và nhập báo cáo cuối ngày đã sửa, chạy bình thường cho kết quả khác, còn **chạy lại lần cũ cho đúng kết quả cũ**. Thử bỏ phần ghim lô thì test đỏ.
- Lệnh mới cho W3: `rerun_workflow_run`, `list_workflow_versions` (hợp đồng UI 0.8.0).

Tiếp theo: W3 — WF-030 tab "Workflow" xem sơ đồ (chỉ xem), WF-031 xem từng bước của một lần chạy, nút "Chạy lại".

## 12. WF-030 + WF-031 đã làm (05/12/2026)

- **Tab "06 Quy trình"** (chỉ xem): chọn quy trình và phiên bản (mặc định bản đang dùng; xem được bản nháp và bản đã ngừng), sơ đồ các bước theo vị trí đã lưu, đường nối ghi loại dữ liệu đi qua (di chuột), nhãn phiên bản + mã SHA-256 rút gọn. Không có thao tác sửa.
- **Sơ đồ vẽ bằng SVG trong ứng dụng, chưa thêm `@xyflow/react`.** Lý do: W3 chỉ cần hộp + đường nối ở vị trí có sẵn; không thêm phụ thuộc mới; bản đóng gói của thư viện có chuỗi URL ngoài trong thông báo lỗi, dễ làm đỏ kiểm tra offline. Việc chọn thư viện để kéo thả dời sang WF-040 (cần chủ dự án quyết; ADR-011 vẫn Proposed).
- **Xem lần chạy**: danh sách 50 lần mới nhất (ngày bán, giờ, kết quả, phiên bản, "Bấm chạy"/"Chạy lại"). Chọn một lần → sơ đồ đổi sang **đúng phiên bản lần đó đã chạy** và tô theo trạng thái từng bước (chạy xong / lỗi / bỏ qua / thiếu dữ liệu) kèm số bản ghi vào → ra và thời gian; bảng các bước theo thứ tự chạy; khung "Lần chạy đang xem" ghi các ghim (từ khóa, cặp đối soát, tên tệp + SHA-256 + cấu hình cột).
- **Chi tiết bước**: loại bước, tham số, trạng thái, **lý do bỏ qua bằng lời** (nêu bước gốc gây ra), mã lỗi kèm diễn giải cho các mã thường gặp, bước không nhận được ở "Gộp kết quả". Bước quy tắc liệt kê **kết quả của chính bước đó** (lọc theo mã do lõi Rust trả: DG06, DG01, RT01; bước 2 = BC01 + các cặp của **phiên bản cấu hình đã ghim**, gồm cặp tự thêm như NO01) và nút "Mở trong tab Đối soát".
- **Nút "Chạy lại"** gọi `rerun_workflow_run` (WF-021), báo số kết quả của lần mới, lần cũ giữ nguyên; tắt khi lần chạy không có đầu vào đã ghi.
- **Lệnh mới** (hợp đồng UI 0.9.0): `list_workflows`, `get_workflow_graph`, `list_workflow_runs`, `get_workflow_run`; lõi: `workflow_store::{list_workflows, graph, list_runs, run_detail}`, `workflow::rule_codes`. Đều chỉ đọc.
- **Kiểm chứng**: `workflow_view_test` (sơ đồ, bản nháp/ngừng, lần chạy PARTIAL có bước bỏ qua, mã bước 2 theo cấu hình đã ghim — thử bỏ phần ghim thì test đỏ); `workflow_logging_test` (nhật ký bước trong SQLite, dữ liệu inspector và log ứng dụng không chứa tên hàng, mã hóa đơn, số tiền của tệp); smoke IPC cho 4 lệnh; `lib/workflow.test.ts`; kiểm tra offline vẫn xanh; xem thử trên bản trình duyệt (desktop và màn hình 375 px).

Tiếp theo: W4 — WF-040 sửa workflow (cần chốt thư viện canvas), WF-041 nhân bản/so sánh phiên bản.

## 13. WF-040 + WF-041 đã làm (05/12/2026)

- **Sửa workflow trong tab "06 Quy trình"**: nút "Sửa thành bản nháp mới" mở trình sửa từ phiên bản đang xem. Mọi thay đổi chỉ lưu thành **phiên bản DRAFT mới** (WF-020); bản đang dùng và lịch sử giữ nguyên. Bản nháp không chạy cho tới khi kích hoạt.
- **Kéo thả** (vẫn SVG tự vẽ, **không thêm thư viện**; quyết định thư viện canvas vẫn để mở, ADR-011 Proposed):
  - kéo bước từ bảng "Các bước có sẵn" (catalog đóng, theo nhóm; bước dự phòng bị khóa) thả lên sơ đồ, hoặc bấm "Thêm";
  - kéo bước để dời (bám lưới 10 px);
  - kéo từ cổng ra tới cổng vào để nối; chỉ cổng **cùng loại dữ liệu** được nhận; cổng vào chỉ nhận một đường thì đường mới thay đường cũ;
  - bấm đường nối để chọn, Delete để xóa.
- **Bàn phím**: Tab tới bước, Enter chọn, phím mũi tên dời (Shift = 50 px), Delete xóa; nối cổng bằng danh sách "Nối tới…" ở khung bên; Ctrl+Z / Ctrl+Y hoàn tác / làm lại (100 bước).
- **Sửa tham số và đổi mã bước** ở khung bên (lựa chọn / phiên bản cấu hình / chữ). Mã bước theo `[a-z0-9_-]{1,40}`, không trùng; đổi mã cập nhật luôn các đường nối.
- **Kiểm tra trực tiếp** (250 ms sau mỗi thay đổi) bằng **chính bộ kiểm tra Rust** (`check_workflow`), không viết lại quy tắc ở giao diện. Bước/đường lỗi được tô đỏ; bấm lỗi để chọn đúng chỗ. Không lưu được khi còn lỗi, khi chưa đổi gì, hoặc khi đang kiểm tra.
- **Điều kiện riêng của quy trình tab Đối soát** (`daily-audit-ledger`), thêm vào bộ kiểm tra khi lưu, kích hoạt và khôi phục:
  - `WORKFLOW_LEDGER_TRIGGER`: chỉ bắt đầu bằng nút bấm (`trigger.manual`);
  - `WORKFLOW_LEDGER_FILES`: không đọc tệp trực tiếp (chỉ `source.ledger`, không `import.*`);
  - `WORKFLOW_LEDGER_NO_INVOICES`: phải có nguồn chi tiết hóa đơn.
- **Đổi mã bước vẫn chạy đúng**: lõi nhận biết "thiếu chi tiết hóa đơn" theo tham số `file` của bước, không theo mã bước cố định.
- **Không lưu bản trùng**: so sánh nội dung đã phân tích (không phụ thuộc cách viết JSON, thứ tự khóa, `220` hay `220.0`) → `WORKFLOW_UNCHANGED`.
- **WF-041**:
  - **Đổi tên** quy trình = sửa tên trong trình sửa → phiên bản mới; tên hiển thị lấy từ bản đang dùng.
  - **Nhân bản**: "Nhân bản thành bản nháp" lưu một phiên bản cũ thành bản nháp mới nhất (ghi chú "Nhân bản từ vN") **trong cùng quy trình**. Chưa có tạo quy trình riêng mới.
  - **So sánh**: chọn "So sánh với" một phiên bản khác → liệt kê tên/mô tả đổi, bước thêm/bớt/đổi (tham số, vị trí, loại), đường nối thêm/bớt; trên sơ đồ bước thêm/đổi được đánh dấu.
  - **Kích hoạt** "Dùng bản này" có xác nhận và ô lý do; bản cũ chuyển RETIRED.
- **Lệnh mới** (hợp đồng UI 0.10.0): `get_workflow_catalog`, `check_workflow`, `save_workflow_draft`, `activate_workflow_version`; lõi: `workflow_store::check`.
- **Giới hạn**: người dùng trong ứng dụng tự kích hoạt (chưa có phân quyền/người duyệt); trình sửa chưa thu phóng sơ đồ; danh sách nối bằng bàn phím chỉ liệt kê cổng cùng loại.
- **Kiểm chứng**: `workflow_edit_test` (6 test: điều kiện quy trình Đối soát, lỗi gắn bước/đường, không lưu bản không hợp lệ hoặc trùng nội dung, đổi mã bước + đổi tên vẫn chạy — thử khôi phục cách nhận biết theo mã bước thì test đỏ); smoke IPC cho 4 lệnh; `lib/workflowEditor.test.ts` (8 test, đã bắt được lỗi so sánh bỏ qua thứ tự khóa trong mảng); xem thử trên bản trình duyệt: kéo dời, kéo nối, thả từ bảng bước, phím mũi tên + hoàn tác, lưu nháp v2, so sánh v2↔v1, kích hoạt v2.

Tiếp theo: W4.1 (mục 14), rồi W5 — WF-050 kích hoạt theo thư mục, WF-052 xuất Excel + rẽ nhánh khi có kết quả.

## 14. WF-042 + WF-043 đã làm (05/12/2026)

- **Bố cục trình sửa** (WF-042):
  - sơ đồ rộng hết khung, vẫn có lề;
  - nút "Danh mục bước" (hamburger khi đóng, fries khi mở) mở thanh bên trái nằm trên sơ đồ; kéo bước từ thanh bên vào sơ đồ vẫn được;
  - khung thuộc tính nằm bên phải, chỉ hiện khi chọn một bước hoặc đường nối, có nút đóng ×;
  - nút "Giải thích" mở popover đè lên sơ đồ (lớp trên cùng, không làm mờ, vẫn thao tác được sơ đồ), nút × góc trên phải, Esc cũng đóng; khi mở, con trỏ bàn phím vào nút ×, khi đóng trả về nút "Giải thích";
  - màn hình hẹp: thanh bên và khung thuộc tính chiếm hết chiều ngang khung sơ đồ;
  - hộp xác nhận "Dùng bản này": "Thôi" → "Hủy".
- **Chữ thường thay ký hiệu** (WF-043), mặc định:
  - sơ đồ đang sửa: dòng nhỏ trên tên bước là tệp đọc ("Chi tiết hóa đơn") hoặc nhóm bước ("Quy tắc"); cổng vào ghi loại dữ liệu; cổng ra không ghi chữ (di chuột để xem);
  - khung thuộc tính: "Nhận dữ liệu" / "Gửi dữ liệu" theo loại dữ liệu, nối "từ/tới" theo tên bước, lựa chọn tham số bằng chữ ("Chi tiết hóa đơn" thay `invoice_detail`); ô "Mã bước" chỉ hiện ở chế độ Kỹ thuật;
  - lỗi kiểm tra: thay mã bước và tên cổng trong câu của lõi Rust bằng tên bước và loại dữ liệu; "cạnh" → "đường nối"; không hiện mã lỗi;
  - so sánh phiên bản: câu theo tên, vd. "Bỏ bước Không giảm hai lần", "Nối Gộp kết quả tới Lưu lần đối soát (Kết quả đối soát)";
  - chi tiết lần chạy: ẩn mã bước, loại bước, mã định nghĩa SHA-256, SHA-256 tệp nguồn, mã quy tắc; tham số và lý do lỗi bằng chữ.
- **Nút "Kỹ thuật"** ở thanh công cụ tab và trình sửa: bật thì hiện lại các mã (mã bước, loại bước, tên cổng, mã lỗi, mã quy tắc, SHA-256, mã thay đổi trong so sánh) và cho đổi mã bước. Ghi nhớ trên máy (localStorage), mặc định tắt. Chỉ đổi cách hiển thị.
- **Quyền thấy nút** đi qua một hàm duy nhất `canUseTechnicalView()` (`lib/plainWorkflow.ts`), hiện trả "được" cho mọi người dùng. WF-044 gắn hàm này với vai trò/giấy phép khi có tài khoản (BLOCKED).
- Sửa kèm: thông báo xanh có tiêu đề đúng việc vừa làm ("Đã lưu bản nháp", "Đã nhân bản", "Đã đổi bản đang dùng", "Đã chạy lại"); trước đây luôn ghi "Đã chạy lại".
- **Kiểm chứng**: `lib/plainWorkflow.test.ts` (8 test: tên bước, loại dữ liệu, tham số bằng chữ, câu so sánh không chứa mã, câu lỗi — gồm trường hợp mã bước trùng tên cổng như `invoices`, và "Cổng" ở đầu câu; hai trường hợp này test đã bắt lỗi thật khi viết); xem thử trên bản trình duyệt ở 1280 px và 375 px: thanh bên, popover, Esc, khung thuộc tính, bật/tắt Kỹ thuật, lỗi kiểm tra bằng chữ, lưu nháp v2, so sánh v1→v2, nút "Hủy".

## 15. WF-045 đã làm (05/12/2026)

- **Chế độ xem rộng hết khung**: bỏ cột bên phải ("Lần chạy", "Lần chạy đang xem", "Chi tiết bước"). Sơ đồ nằm trong khung cao 620 px (520 px trên màn hình hẹp).
- **Chi tiết bước**: bấm một bước (hoặc tên bước trong bảng các bước) → thanh bên phải nằm trên sơ đồ, rộng 340 px, nút × hoặc Esc để đóng. Nội dung giữ nguyên như trước (tham số bằng chữ, trạng thái, lý do bỏ qua, kết quả của bước, mã chỉ hiện khi bật "Kỹ thuật").
- **Badge "Lần chạy"** ở giữa phía trên sơ đồ: số lần chạy, và khi đang xem một lần thì ghi ngày bán + trạng thái. Bấm → popover chứa danh sách lần chạy và khung "Lần chạy đang xem" (ghim từ khóa / cặp đối soát / tệp, "Chạy lại", "Mở trong tab Đối soát"). Không làm mờ sơ đồ; đóng bằng ×, Esc hoặc bấm lại badge; con trỏ bàn phím chuyển vào nút × khi mở và trả về badge khi đóng.
- **Thông báo thành công tự tắt sau 3 giây** (`NOTICE_MS`), áp dụng cho cả 4 loại: đã lưu bản nháp, đã nhân bản, đã đổi bản đang dùng, đã chạy lại. Thông báo lỗi không tự tắt.
- **Kiểm chứng**: 74 test giao diện, `npm run build`; xem thử trên bản trình duyệt: badge khi chưa có lần chạy ("Chưa có lần chạy"), chạy đối soát rồi chọn lần chạy (badge ghi ngày + trạng thái, sơ đồ tô theo trạng thái), "Chạy lại" từ popover (badge lên 2), thông báo biến mất (đo khoảng 4 giây vì khung xem trước chạy nền làm chậm bộ hẹn giờ; ở tiền cảnh là 3 giây), Esc đóng popover, bấm bước mở thanh bên, nút × đóng.
- **Còn lại** (đã xử lý ở WF-047, mục 16): mô tả bước trong danh mục lõi từng nhắc mã quy tắc (vd. "BC01–BC05").

## 16. WF-046 + WF-047 + WF-048 đã làm (05/12/2026)

- **Tệp trả hàng chuẩn** (WF-046, CR-WF-005): `RETURN_FIELDS` 40 trường theo thứ tự tệp `DanhSachChiTietTraHang` (spec §9.2). "Giảm giá phiếu trả" (`discount_amount`, cả phiếu) tách khỏi "Giảm giá" (`unit_discount`, từng sản phẩm). Hai trường cũ (`tax_refund`, `delivery_status`) nằm trong `RETURN_FIELDS_LEGACY`: cấu hình đã lưu vẫn hợp lệ, mặc định không đọc. Kiểm tra số nguyên cho 15 cột tiền.
- **Migration 0008**: dựng lại `mapping_profile` để thêm loại `SOURCE_CODES` (SQLite không sửa được CHECK), chép nguyên mọi dòng, tạo lại trigger chỉ-thêm; thêm `SOURCE_CODES` v1 và `RETURN_DETAIL` v2 — v2 **chỉ thêm khi sổ còn v1 mặc định**, nên cấu hình người dùng đã lưu không bị thay.
- **Đọc tiêu đề** (WF-046): `workbook::header_labels` chọn trong 20 dòng đầu dòng có nhiều ô chữ nhất, trả tên cột đã cắt khoảng trắng và chữ cột; lệnh Tauri `read_workbook_headers` chỉ trả tên tệp, tên trang, số dòng tiêu đề và danh sách cột — không có số liệu. Giao diện: nút "Đọc tiêu đề từ tệp…", mỗi trường là danh sách cột của tệp, cột "Trong tệp đã đọc" (Có / Không thấy / Không đọc), "Tự gán theo tên" (`autoMatch`: so lỏng hoa/thường, khoảng trắng; trường không tìm thấy giữ nguyên), "Cột trong tệp chưa dùng".
- **Mã các loại tệp** (WF-047): `SourceCodes` (mã lỗi `SOURCE_CODE_KIND_UNKNOWN`, `SOURCE_CODE_MISSING`, `SOURCE_CODE_INVALID`, `SOURCE_CODE_DUPLICATE`), `save_source_codes` / `active_source_codes`; tab Cấu hình có khu "Mã các loại tệp" (gõ chữ thường/có dấu tự đổi về in hoa không dấu). Danh mục nút của lõi viết lại bằng chữ, bỏ DG06, DG01, BC01, RT01, DATA-010/011, WF-003, WF-Q1, WF-Q5, APP-013, SHA-256, `d.m.yy`; tên bước so sánh là "Bước 2 · {HDCT} ↔ {BC}", "Bước 3 · {HDTH} ↔ {BC}". `get_workflow_catalog` trả thêm `sourceCodes`; `api.ts` điền mã vào danh mục và sơ đồ (`lib/sourceCodes.ts`), nên đổi mã không đổi định nghĩa workflow đã lưu.
- **Modal trên canvas** (WF-048): `completedCompare` tìm bước so sánh vừa được nối đủ đầu vào (trước đó chưa đủ) → chọn bước và mở `ReconcileModal`. Modal dùng lại `RulesEditor` / `HeaderEditor` / `DailyEditor` của tab Cấu hình, có ô "Bước này dùng phiên bản" (bản đang dùng hoặc giữ cố định một bản → tham số `profile_version`, hoàn tác được). Bước 3 chỉ cho cấu hình cột tệp trả hàng và ghi rõ chưa có quy tắc so sánh đã duyệt. Thanh bên: "Cấu hình đối soát…" (bước 2, 3, 4), "Cột của tệp…" (bước nguồn tệp). Esc / × / "Đóng"; phím trong modal không lan ra sơ đồ.
- **Kiểm chứng**: `cargo test` (test mới: 40 trường và hai cột giảm giá, trường cũ vẫn nhận, giá bán lẻ bị báo, mã tệp hợp lệ/sai/trùng/thiếu, migration 0008 không thay cấu hình người dùng, đọc dòng tiêu đề, chữ cột), 81 test giao diện (tự gán, cột chưa dùng, điền mã, mở modal đúng lúc), bản trình duyệt: đổi HDCT → HD (sơ đồ ghi "HD ↔ BC"), gỡ rồi nối lại đầu vào bước 2 → modal mở, chọn giữ cố định v1 → tham số bước = 1, Esc đóng; đọc tiêu đề tệp trả hàng → 40 cột, tự gán không thiếu trường.
- **Còn lại**: nhập tệp trả hàng vào sổ và bước 3 (WF-060, WF-062) vẫn chờ quy tắc so sánh được duyệt; bỏ ba khu cũ (WF-049) chờ chủ dự án.
