# Đặc tả — Audit Workflow (luồng công việc đối soát kiểu node)

| Thuộc tính | Giá trị |
|---|---|
| Mã tài liệu | WF-SPEC-001 |
| Phiên bản | 0.7.0 (Draft) — sửa đổi CR-003 06/12/2026 |
| Ngày | 2026-12-04 |
| Người yêu cầu | Chủ dự án |
| Liên quan | `spec.md` §10.1 ("Workflow nghiệp vụ được hệ thống hỗ trợ"), §10.2, §10.3; `plan.md` §2, §4.2, §11, ADR-006, ADR-007; `AGENTS.md` §3, §5, §6, §10; CR-001 |
| Kế hoạch triển khai | [`audit-workflow-plan.md`](audit-workflow-plan.md) |
| Quyết định kiến trúc | [`ADR-011`](../adr/ADR-011-audit-workflow-engine.md) (Proposed) |

> Tài liệu này **không** sửa `spec.md`. Khi được duyệt, nội dung sẽ được đưa vào `spec.md` qua change request.

## 1. Mục tiêu

Cho phép người quản trị nghiệp vụ **lắp ráp quy trình đối soát bằng các khối (node) nối với nhau**, giống cách dùng n8n, nhưng **chỉ phục vụ công việc rà soát hóa đơn KiotViet** của ứng dụng này:

- Nhìn thấy toàn bộ quy trình: nguồn nào được nhập, kiểm tra gì, quy tắc nào chạy, kết quả đi đâu.
- Thêm nguồn mới (ví dụ **tệp trả hàng**) hoặc bật/tắt quy tắc mà không phải viết lại ứng dụng.
- Chạy lại cùng một quy trình cho nhiều ngày, xem từng bước đã làm gì, mất bao lâu, ra bao nhiêu bản ghi.
- Giữ nguyên các bảo đảm hiện có: offline, truy vết đến dòng nguồn, không tự sửa dữ liệu, có phiên bản.

### 1.1. Khác n8n ở đâu (cố ý)

| n8n | Audit Workflow |
|---|---|
| Hàng trăm node tích hợp dịch vụ ngoài | **Danh mục node khép kín**, chỉ các bước của công việc đối soát |
| Có node Code (JS/Python), HTTP request | **Không có** node chạy code tùy ý, **không** gọi mạng (`AGENTS.md` §5, `plan.md` §10) |
| Dữ liệu là JSON tự do giữa các node | Dữ liệu giữa các node có **kiểu cố định** (canonical schema); nối sai kiểu bị chặn khi lưu |
| Chạy trên server, webhook | Chạy **trên máy kế toán**, kích hoạt thủ công, theo lịch hoặc khi có tệp mới trong thư mục |
| Cấu hình đổi là chạy ngay | Có **nháp → kiểm tra → kích hoạt**; mỗi lần chạy cố định phiên bản workflow đã dùng |

Mọi khả năng mở rộng bằng code (node tự viết, adapter ngoài) vẫn thuộc **Extensible Audit Platform** (developer, dev/test) theo `plan.md` §4.2 và không nằm trong tài liệu này.

## 2. Phạm vi

### 2.1. Trong phạm vi

- Mô hình workflow: đồ thị có hướng không chu trình (DAG) gồm node và cạnh.
- Danh mục node dựng sẵn (mục 5).
- Trình chạy workflow trong lõi Rust, có nhật ký từng node.
- Lưu workflow theo phiên bản; nháp/kích hoạt/khôi phục.
- Giao diện canvas: xem, sửa, kiểm tra, chạy, xem lịch sử chạy.
- Kích hoạt: thủ công; theo lịch cục bộ; khi thư mục được chỉ định có tệp đúng mẫu tên.
- Workflow mẫu "Đối soát ngày" tương đương luồng hiện tại (CR-001).

### 2.2. Ngoài phạm vi (giai đoạn này)

- Node chạy code, HTTP, email, gửi dữ liệu ra ngoài.
- Nhiều người dùng sửa đồng thời, phân quyền (ADR-010).
- Đồng bộ hai chiều với Extensible Platform (`plan.md` §11.2).
- Logic nghiệp vụ của **tệp trả hàng**: node nguồn được dành chỗ (mục 5.2) nhưng quy tắc đối soát 3 tệp chờ chủ dự án cung cấp tệp mẫu và định nghĩa.

## 3. Khái niệm

| Thuật ngữ | Định nghĩa |
|---|---|
| Workflow | Một DAG có tên, phiên bản, trạng thái (`DRAFT`, `ACTIVE`, `RETIRED`) |
| Node | Một bước có loại (`type`), tham số (`params`), cổng vào/ra có kiểu |
| Cạnh | Nối một cổng ra với một cổng vào cùng kiểu dữ liệu |
| Kiểu dữ liệu | Một trong các tập dữ liệu chuẩn ở mục 4 |
| Lần chạy (Workflow Run) | Một lần thực thi một phiên bản workflow cho một **ngày bán** |
| Node Run | Kết quả từng node trong lần chạy: trạng thái, thời gian, số bản ghi vào/ra, mã lỗi |
| Trigger | Cách bắt đầu một lần chạy |

## 4. Kiểu dữ liệu giữa các node

Chỉ những kiểu sau được truyền giữa node. Mỗi kiểu có schema phiên bản hóa (ADR-006) và luôn giữ tham chiếu nguồn (tệp, sheet, dòng).

| Kiểu | Nội dung | Nguồn hiện có |
|---|---|---|
| `SourceFile` | Đường dẫn + SHA-256 + loại tệp | `persist::describe_file` |
| `ValidationReport` | Lỗi/cảnh báo kèm sheet/dòng/cột | DATA-010 |
| `DailyReport` | Dòng báo cáo cuối ngày đã chuẩn hóa, theo chứng từ | `daily_summary` |
| `InvoiceDetail` | Hóa đơn + dòng hàng + thanh toán | `invoice`, `invoice_line`, `payment` |
| `ReturnDetail` | Chứng từ trả hàng + dòng hàng (**dành chỗ**) | — |
| `Findings` | Danh sách kết quả đối soát có quy tắc, mức, vị trí | `audit_finding` |
| `Signal` | Tín hiệu điều khiển không mang dữ liệu (dùng cho nhánh) | — |

Quy tắc: nối hai cổng khác kiểu bị từ chối khi lưu; node không nhận dữ liệu không có cột cần thiết thì kết thúc `INSUFFICIENT_DATA`, không đoán.

## 5. Danh mục node

Mỗi node có mã ổn định, phiên bản và tài liệu tham số. Tham số chỉ là giá trị khai báo (số, chuỗi, danh sách, tham chiếu phiên bản cấu hình); **không có biểu thức tự do** ngoài bộ toán tử allowlist của ADR-007.

### 5.1. Kích hoạt (Trigger)

| Mã | Mô tả | Tham số |
|---|---|---|
| `trigger.manual` | Người dùng bấm "Chạy" và chọn ngày bán | — |
| `trigger.schedule` | Chạy theo giờ cục bộ (UTC+7), ví dụ 21:00 mỗi ngày, cho ngày hôm đó | giờ, ngày trong tuần |
| `trigger.folder` | Khi thư mục được cấp quyền có đủ tệp `BAO CAO CUOI NGAY d.m.yy` và `HOA DON NGAY d.m.yy` cùng ngày | thư mục, mẫu tên |

### 5.2. Nguồn

| Mã | Ra | Ghi chú |
|---|---|---|
| `source.daily_report` | `SourceFile` | Chọn/nhận tệp báo cáo cuối ngày |
| `source.invoice_detail` | `SourceFile` | Chọn/nhận tệp chi tiết hóa đơn |
| `source.return_detail` | `SourceFile` | **Dành chỗ**, bật khi có tệp mẫu trả hàng |
| `source.ledger` | `DailyReport` / `InvoiceDetail` | Dùng dữ liệu đã có trong sổ cho ngày bán thay vì nhập lại |

### 5.3. Nhập và kiểm tra

| Mã | Vào → Ra | Hành vi |
|---|---|---|
| `import.validate` | `SourceFile` → `ValidationReport` | DATA-010; lỗi chặn các node phía sau |
| `import.duplicate_check` | `SourceFile` → `ValidationReport` | DATA-011 |
| `import.map_columns` | `SourceFile` → `DailyReport`/`InvoiceDetail` | Theo **source profile** có phiên bản (DATA-001/006); thay thế việc dò cột cố định hiện tại |
| `import.persist` | dữ liệu chuẩn → cùng kiểu | Ghi lô nhập, idempotent theo SHA-256 |

### 5.4. Đối soát và quy tắc

| Mã | Vào → Ra | Tương ứng |
|---|---|---|
| `rule.bc_reconcile` | `DailyReport` + `InvoiceDetail` → `Findings` | BC01–BC05 (CR-001); tham số: các chỉ tiêu bật/tắt |
| `rule.dg01_stacked_discount` | `InvoiceDetail` → `Findings` | DG01 |
| `rule.dg06_sale_line_discount` | `InvoiceDetail` → `Findings` | DG06; tham số: phiên bản bộ từ khóa SALE |
| `rule.return_reconcile` | `DailyReport` + `ReturnDetail` → `Findings` | **Dành chỗ** cho đối soát trả hàng |

### 5.5. Điều khiển

| Mã | Mô tả |
|---|---|
| `flow.filter_day` | Giữ bản ghi của một ngày bán (UTC+7) |
| `flow.merge_findings` | Gộp nhiều `Findings`, giữ nguyên từng kết quả, không gộp trùng âm thầm |
| `flow.if_findings` | Rẽ nhánh theo số lỗi (ví dụ có lỗi `ERROR` → nhánh xuất báo cáo) |

### 5.6. Đầu ra

| Mã | Hành vi |
|---|---|
| `output.store_run` | Lưu `audit_run` + `audit_finding` (bắt buộc cuối mọi workflow có quy tắc) |
| `output.export_excel` | Xuất kết quả ra Excel (APP-013), chống formula injection |
| `output.notify_local` | Thông báo trong ứng dụng (không gửi ra ngoài) |

## 6. Workflow mẫu "Đối soát ngày" (CR-001)

```mermaid
flowchart LR
    T[trigger.manual / trigger.folder] --> D[source.daily_report]
    T --> I[source.invoice_detail]
    D --> DV[import.validate] --> DD[import.duplicate_check] --> DM[import.map_columns] --> DP[import.persist]
    I --> IV[import.validate] --> ID[import.duplicate_check] --> IM[import.map_columns] --> IP[import.persist]
    DP --> BC[rule.bc_reconcile]
    IP --> BC
    IP --> DG1[rule.dg01_stacked_discount]
    IP --> DG6[rule.dg06_sale_line_discount]
    BC --> M[flow.merge_findings]
    DG1 --> M
    DG6 --> M
    M --> S[output.store_run]
    S --> X{flow.if_findings: có lỗi?}
    X -->|có| E[output.export_excel]
```

Mở rộng dự kiến khi có tệp trả hàng: thêm `source.return_detail → import.* → rule.return_reconcile` và nối vào `flow.merge_findings`.

## 7. Yêu cầu chức năng

### WF-FR-001 — Định nghĩa workflow
- Tạo, sửa, đổi tên, nhân bản workflow; mỗi lần lưu tạo phiên bản mới.
- Định dạng JSON có `schema_version` (ADR-006), lưu trong SQLite.
- **AC:** nối cổng khác kiểu bị từ chối; đồ thị có chu trình bị từ chối; node thiếu tham số bắt buộc bị từ chối, kèm vị trí node.

### WF-FR-002 — Vòng đời
- `DRAFT` → kiểm tra → `ACTIVE`; chỉ một phiên bản `ACTIVE` cho mỗi workflow; phiên bản cũ chuyển `RETIRED`, không xóa.
- **AC:** không chạy được bản `DRAFT` ở chế độ production; khôi phục bản cũ = kích hoạt lại thành phiên bản mới (spec §10.2).

### WF-FR-003 — Chạy
- Thực thi theo thứ tự topo; node chỉ chạy khi mọi đầu vào thành công.
- Node lỗi → các node phụ thuộc chuyển `SKIPPED`; lần chạy `FAILED` hoặc `PARTIAL`, không bao giờ hiển thị như hoàn tất (`spec.md` §7.2).
- Kết quả xác định: cùng dữ liệu + cùng phiên bản workflow + cùng phiên bản cấu hình ⇒ cùng kết quả (`AGENTS.md` §4 mục 14).
- **AC:** mỗi lần chạy lưu phiên bản workflow, phiên bản từ khóa, phiên bản quy tắc, SHA-256 các tệp nguồn.

### WF-FR-004 — Quan sát
- Xem từng node: trạng thái, bắt đầu/kết thúc, số bản ghi vào/ra, mã lỗi ổn định, tóm tắt kiểm tra.
- Bấm node quy tắc → mở danh sách kết quả của node đó (dùng lại tab Đối soát/FindingPanel).
- **AC:** không hiển thị giá trị ô hay dữ liệu cá nhân trong nhật ký node (`AGENTS.md` §6.3).

### WF-FR-005 — Kích hoạt tự động
- Lịch chạy cục bộ; theo dõi thư mục chỉ khi người dùng cấp quyền thư mục đó.
- **AC:** cùng một cặp tệp không kích hoạt hai lần (dựa trên SHA-256); ứng dụng tắt thì không chạy và không "chạy bù" âm thầm.

### WF-FR-006 — Canvas
- Kéo thả node từ danh mục, nối cổng, xem tham số, kiểm tra ngay khi sửa.
- Chế độ chỉ xem cho lần chạy cũ (đồ thị + trạng thái từng node).
- **AC:** dùng được bằng bàn phím; giao diện tiếng Việt.

### WF-FR-007 — Giao diện cho người dùng không chuyên kỹ thuật (chủ dự án, 05/12/2026)

Tab "Quy trình" dành cho người làm kế toán/kinh doanh, không phải lập trình viên. Mặc định chỉ hiện chữ thường; ký hiệu kỹ thuật nằm sau một nút riêng.

- **Bố cục trình sửa:**
  - sơ đồ chiếm hết chiều ngang khung (vẫn có lề trái/phải);
  - danh mục bước là **thanh bên** đóng/mở bằng nút menu: biểu tượng hamburger khi đóng, biểu tượng "fries" khi mở;
  - phần thuộc tính chỉ hiện khi đã chọn một bước hoặc một đường nối, không chiếm cột cố định cạnh sơ đồ;
  - hướng dẫn thao tác (bàn phím, nối bằng bàn phím) nằm sau nút **"Giải thích"**: bấm mở popover nằm đè lên sơ đồ (lớp trên cùng, **không làm mờ** sơ đồ), có nút đóng ở góc trên bên phải, Esc cũng đóng.
- **Chữ thường thay ký hiệu** ở chế độ mặc định:
  - bước gọi bằng **tên bước** (vd. "Bước 2 · HDCT ↔ BC", mã tệp theo WF-FR-009), không gọi bằng mã (`step2_reconcile`);
  - cổng gọi bằng **loại dữ liệu** đi qua (vd. "Chi tiết hóa đơn"), không gọi bằng tên cổng (`invoices`);
  - so sánh phiên bản viết thành câu, vd. "Bỏ bước Không giảm hai lần", "Nối Gộp kết quả tới Lưu lần đối soát", "Đổi chỗ trên sơ đồ: Lưu lần đối soát";
  - lỗi kiểm tra dùng tên bước và loại dữ liệu; không hiện mã lỗi;
  - tham số hiện bằng nhãn và giá trị dễ đọc (vd. "Loại tệp: Chi tiết hóa đơn").
- **Mục kỹ thuật** (nút "Kỹ thuật"): khi bật thì hiện thêm mã bước, loại bước, tên cổng, mã lỗi, mã quy tắc, mã định nghĩa SHA-256, giá trị tham số gốc, và cho đổi mã bước. Tắt/bật **không đổi dữ liệu**, chỉ đổi cách hiển thị.
- **Ai thấy nút "Kỹ thuật":** về sau theo **vai trò / giấy phép (license)** của tài khoản. Giấy phép nào cấp quyền thì mới hiện nút. Khi **chưa có tài khoản/giấy phép** (hiện tại), nút hiện cho mọi người dùng và mặc định tắt. Việc gắn quyền làm cùng ADR-010 / WF-Q4 / Q-017.
- Chữ trên nút: hủy một thao tác ghi là **"Hủy"** (không dùng "Thôi").
- **Chế độ xem** (góp ý 05/12/2026, lần 2), giống draw.io:
  - sơ đồ rộng hết khung, không có cột cố định bên phải;
  - bấm một bước thì **thanh bên chi tiết bước** mở bên phải, nằm trên sơ đồ, có nút đóng × (Esc cũng đóng);
  - **số lần chạy** là một badge nằm trong sơ đồ, ở **giữa phía trên**; bấm badge mở popover danh sách lần chạy và lần đang xem (kèm "Chạy lại", "Mở trong tab Đối soát");
  - thông báo thành công (đã lưu, đã nhân bản, đã đổi bản, đã chạy lại) **tự tắt sau 3 giây**; thông báo lỗi giữ nguyên tới khi xử lý.
- **AC:**
  - ở chế độ mặc định, phần so sánh, lỗi kiểm tra, khung thuộc tính và sơ đồ đang sửa không hiện mã bước, tên cổng hay mã lỗi;
  - bật "Kỹ thuật" thì thấy lại các mã đó;
  - popover "Giải thích" không chặn thao tác trên sơ đồ và đóng được bằng nút góc trên phải hoặc Esc;
  - thanh bên danh mục đóng/mở được bằng chuột và bàn phím; vẫn kéo bước từ thanh bên vào sơ đồ được;
  - quyền thấy nút "Kỹ thuật" đi qua một điểm kiểm tra duy nhất trong giao diện, để sau này gắn với vai trò/giấy phép mà không phải sửa từng màn hình.
  - chế độ xem: không còn cột bên phải; chi tiết bước chỉ hiện khi bấm một bước; badge lần chạy ở giữa phía trên sơ đồ; thông báo thành công biến mất sau 3 giây.

### WF-FR-008 — Cấu hình cột theo tiêu đề thật của tệp (chủ dự án, 05/12/2026)

Người dùng tự cấu hình cột thay vì gõ tên cột.

- Ở phần cấu hình cột của tệp có một dòng tiêu đề (hóa đơn chi tiết, trả hàng), nút **"Đọc tiêu đề từ tệp…"** đọc dòng tiêu đề của một tệp mẫu: trong 20 dòng đầu, dòng có nhiều ô chữ nhất. App chỉ trả về **tên cột và chữ cột** (A, B, …), không đọc hay trả về số liệu, không sửa tệp.
- Mỗi trường chọn cột từ danh sách tiêu đề của tệp (hoặc "không đọc"). Trường đang trỏ tới một cột tệp không có thì vẫn giữ giá trị và ghi rõ "không có trong tệp".
- **"Tự gán theo tên"**: trường nào trùng tên cột (không phân biệt hoa/thường, khoảng trắng thừa) thì gán cột đó; trường không tìm thấy cột thì **giữ nguyên**, không tự xóa.
- Hiện danh sách **cột trong tệp chưa dùng**. Muốn đọc thêm một cột chưa có trường thì cần change request (đổi hợp đồng dữ liệu nguồn), app không tự thêm.
- Lưu vẫn qua kiểm tra của lõi Rust; mỗi lần lưu là một phiên bản mới; lần nhập/lần chạy cũ giữ phiên bản đã dùng.
- **AC:** chọn tệp trả hàng chuẩn → đủ 40 cột, tự gán xong không còn trường thiếu; tên tệp/cột không được ghi vào log ứng dụng.
- **Sửa đổi CR-003 (06/12/2026), chỉ cho modal Tệp Excel (WF-FR-011):** khi tệp không có dòng tiêu đề, app được đọc tối đa 3 giá trị ví dụ mỗi cột để hiển thị, và tối đa 200 dòng đầu để gợi ý kiểu; không lưu, không ghi log. Ba trình đọc cũ và tab "Cấu hình đối soát" giữ nguyên quy tắc "chỉ đọc tiêu đề".

### WF-FR-009 — Mã các loại tệp (chủ dự án, 05/12/2026)

Quy ước chung: **BC** = báo cáo cuối ngày, **HDCT** = hóa đơn chi tiết, **HDTH** = hóa đơn trả hàng.

- Lưu trong một bảng có phiên bản (`mapping_profile`, loại `SOURCE_CODES`, migration 0008); người dùng tự đổi mã ở tab "Cấu hình đối soát" → "Mã các loại tệp".
- Mã: 1–10 ký tự, chữ in hoa A–Z hoặc số, mỗi loại tệp một mã, không trùng nhau. Gõ chữ thường/có dấu thì app đổi về chữ in hoa không dấu.
- Tên và mô tả bước trong danh mục lõi **không còn mã quy tắc** (DG06, BC01, RT01, DATA-010, WF-Q…); viết bằng chữ thường, và dùng dấu chỗ `{BC}`, `{HDCT}`, `{HDTH}` để giao diện điền mã người dùng đã chọn.
- Mã chỉ đổi **cách hiển thị**; không đổi cách đọc tệp, cách so sánh hay kết quả đã lưu. Mã quy tắc vẫn xem được trong mục "Kỹ thuật".
- **AC:** đổi HDCT thành HD rồi lưu → sơ đồ, danh mục bước và mô tả bước hiện "HD"; workflow đã lưu không đổi mã SHA-256.

### WF-FR-010 — Cấu hình đối soát ngay trên canvas (chủ dự án, 05/12/2026)

- Trong trình sửa, khi một thao tác nối làm **đủ mọi đầu vào** của bước so sánh (`rule.bc_reconcile`, `rule.return_reconcile`), app mở **modal "Cấu hình đối soát"** nằm trên sơ đồ. Thanh bên của bước so sánh (và bước ghép đơn trả) có nút "Cấu hình đối soát…" để mở lại.
- Modal dùng chung trình sửa với tab "Cấu hình đối soát" (cùng profile có phiên bản). Ở đầu modal chọn bước dùng **bản đang dùng** hay **giữ cố định** một phiên bản (`profile_version` của bước); lựa chọn này là một thay đổi của bản nháp, hoàn tác được.
- Bước nguồn tệp (`source.*`, `import.map_columns` có loại tệp) có nút "Cột của tệp…" mở modal cấu hình cột của tệp đó (WF-FR-008).
- Bước 3 (HDTH ↔ BC) chưa có quy tắc so sánh đã duyệt: modal ghi rõ điều đó và chỉ cho cấu hình trước cột của tệp trả hàng; **không** tạo quy tắc so sánh đoán trước.
- Đóng bằng nút × góc trên phải, nút "Đóng" hoặc Esc; phím gõ trong modal không tác động tới sơ đồ.
- Ba khu "Báo cáo cuối ngày", "Chi tiết hóa đơn", "Cấu hình đối soát" **vẫn giữ** trong giai đoạn này; kế hoạch sau tập trung vào canvas (chưa bỏ, chờ chủ dự án quyết định).

### WF-FR-011 — Tệp Excel do người dùng khai báo (CR-002, đã duyệt 05/12/2026)

- Người dùng tạo **lược đồ tệp**: tên, mã ngắn tự đặt (vd. BC, HDCT, HDTH; 1–10 ký tự A–Z/0–9, không trùng), trang tính, **cách đọc**: theo tên cột (dòng tiêu đề), theo vị trí cột (chữ cột, dòng bắt đầu) hoặc cách đọc sẵn "Báo cáo cuối ngày KiotViet". App không tạo sẵn loại tệp nào.
- Mỗi cột: khóa (định danh), tên cột hoặc chữ cột, **kiểu** (chữ, mã, tiền, số lượng, phần trăm, ngày giờ), bắt buộc, cột nhóm, cột giá trị của nhóm. Kiểu do người dùng khai báo, app không đoán.
- Lọc dòng chỉ theo danh sách cho phép (mã bắt đầu bằng…, cột có giá trị).
- Đọc tệp thành **bảng chung**: mỗi ô giữ giá trị gốc, giá trị đã chuẩn hóa, vị trí (tệp SHA-256, trang, dòng, cột). Ô sai kiểu là **không hợp lệ**, không thành 0 hay trống; giá trị nhóm không đồng nhất trong một nhóm → không đủ dữ liệu.
- **AC:** đọc được tệp có tiêu đề và tệp đọc theo chữ cột; tiền là số nguyên VND; không ghi giá trị ô vào log.

**Sửa đổi CR-003 (06/12/2026) — khai báo cột từ tệp thật** (thay câu "app không đoán" ở trên):
- Modal "Tệp Excel" bắt đầu bằng **"Chọn tệp Excel…"** (bỏ "Đọc tiêu đề từ tệp mẫu…"). App tự dò:
  - có dòng tiêu đề (trong 20 dòng đầu, dòng có nhiều ô chữ nhất) → cách đọc "theo tên cột", liệt kê từng tiêu đề + chữ cột;
  - không có → cách đọc "theo chữ cột", liệt kê A, B, C… tới cột cuối có dữ liệu, mỗi cột kèm tối đa **3 giá trị ví dụ chỉ để hiển thị** (không lưu vào định nghĩa, không ghi log); dòng bắt đầu số liệu được gợi ý, sửa được;
  - người dùng vẫn đổi được cách đọc (kể cả "Báo cáo cuối ngày KiotViet") và sửa chữ cột / tên cột; không còn phải gõ từng cột bằng "Thêm cột".
- **Gợi ý kiểu cột** theo tên cột (vd. Tiền / Giá / Giảm / Tổng / Thành tiền → Tiền; SL / Số lượng → Số lượng; % → Phần trăm; Mã → Mã; Ngày / Thời gian → Ngày giờ) **và** tối đa 200 dòng dữ liệu đầu (Tiền chỉ khi mọi ô có giá trị là số nguyên; Ngày giờ chỉ khi mọi ô có giá trị đọc được là ngày). Tên và số liệu mâu thuẫn hoặc không đủ dấu hiệu → ô kiểu **để trống**, phải chọn trước khi lưu. Ô được gợi ý ghi nhãn **"Gợi ý"** tới khi người dùng chọn lại hoặc xác nhận; kiểu được lưu là lựa chọn của người dùng, không có giá trị ngầm.
- Cột **Dùng** có ô **"Chọn tất cả"** ba trạng thái (tất cả / không cột nào / một phần).
- **Lưu** qua kiểm tra của lõi → modal **đóng**, thông báo "Đã lưu khai báo cột “{tên}” v{N}" tự tắt sau 3 giây (WF-FR-007); lỗi → modal giữ nguyên, hiện lỗi.
- **AC (CR-003):** chọn tệp HDCT thật → liệt kê đủ tiêu đề, các cột tiền được gợi ý "Tiền"; chọn báo cáo cuối ngày → liệt kê chữ cột kèm giá trị ví dụ; cột lẫn số và chữ không được gợi ý "Tiền"; log không chứa giá trị ví dụ; lưu thành công thì modal đóng và có thông báo.

**Sửa đổi CR-004 (06/12/2026)** — [`CR-004`](../change-requests/CR-004-order-grain-reconcile-and-discount-rules.md) §4.2, §4.3, §4.5:
- Phần **"Chỉ giữ dòng"** trong modal cho bộ lọc dòng (cột … bắt đầu bằng … / cột … có giá trị). Dòng bị lọc được liệt kê kèm vị trí, không chỉ đếm.
- Lược đồ có cột nhóm được thêm **cột tính theo đơn**, công thức chỉ chọn từ danh sách: *Tổng của* một cột dòng hàng (Tiền / Số lượng) ± các cột giá trị của nhóm; *Nhãn phương thức* từ các cột tiền đã chọn (một cột khác 0 → tên cột; nhiều → "Nhiều phương thức"; không cột nào → "Không có thanh toán"; ô không hợp lệ → không đủ dữ liệu).
- **Nhóm cột** do người dùng đặt tên (vd. "Giảm giá sản phẩm" = Giảm giá % + Giảm giá). Nhóm có giá trị khi ít nhất một cột có giá trị; có cột không hợp lệ mà không cột nào có giá trị → chưa biết.
- **AC (CR-004):** cột tính đúng số nguyên VND; giá trị nhóm không đồng nhất → không đủ dữ liệu; định nghĩa cũ không có các trường mới đọc như cũ; nhóm chứa cột không tồn tại bị từ chối với mã lỗi ổn định.

### WF-FR-012 — Đối soát hai bảng (CR-002)

- Nối hai Tệp Excel vào thành phần **Đối soát**: chọn cột khóa hai bên, **bắt buộc chọn** cộng theo mã hay không cho từng bên, các cặp cột so sánh (± nhiều cột), chênh lệch cho phép mặc định 0.
- Ra **bảng đối soát** mỗi mã một dòng: có ở bên nào, từng phép so (đúng / sai / chưa biết), chênh lệch, dòng nguồn hai bên, phân loại Full Match / Partial Match / No Match / Không đủ dữ liệu.
- **AC:** khóa lặp khi không cộng → báo trùng, không gộp ngầm; ô trống → "chưa biết", không coi là 0.
- **Sửa đổi CR-003:** ô chọn cột của phép so vẫn chỉ liệt kê cột kiểu Tiền / Số lượng. Bên nào không có cột như vậy thì ô chọn ghi "Tệp {mã} chưa có cột Tiền hoặc Số lượng" kèm nút **"Cột của tệp…"** mở modal Tệp Excel của bên đó; tương tự cho cột khóa (Chữ / Mã). Lưu thành công → modal đóng + thông báo 3 giây (áp dụng cả modal Kiểm tra, WF-FR-013).
- **Sửa đổi CR-004 (06/12/2026)** — [`CR-004`](../change-requests/CR-004-order-grain-reconcile-and-discount-rules.md) §4.4, §4.6 (thay câu "tương tự cho cột khóa (Chữ / Mã)" ở trên):
  - Danh sách cột khóa liệt kê **mọi cột**, gồm cả cột Tiền (vd. Tiền mặt). Khóa kiểu Tiền / Số lượng so theo giá trị số đã chuẩn hóa (`125000` = `125000.0`); khóa Chữ / Mã giữ cách so hiện tại.
  - Thêm **phép so chữ** (Trái = Phải, tùy chọn bỏ khoảng trắng / không phân biệt hoa thường), vd. Nhóm thanh toán (BC) so với Nhãn phương thức (HDCT). Phép so tiền giữ nguyên.
  - **Bảng kết quả**: mỗi mã một dòng; mỗi phép so Trái / Phải / Chênh lệch; ô xanh ✓ khớp, đỏ ✗ lệch, xám ? chưa đủ dữ liệu (có ký hiệu, không chỉ màu); lọc chỉ đơn lệch / theo phép so / chỉ có ở một tệp / mã trùng; bấm dòng → tệp, trang, dòng nguồn hai bên. Dùng ở xem trước trong modal và kết quả lần chạy.
  - **AC (CR-004):** cột Tiền mặt có trong danh sách khóa; định nghĩa cũ cho kết quả không đổi; phép so chữ ra đúng / sai / chưa biết; ô có cả màu và ký hiệu.

### WF-FR-013 — Kiểm tra theo tiêu chí (CR-002)

- Thành phần **Kiểm tra** đọc một Tệp Excel **hoặc** một bảng đối soát (chỉ đọc).
- Cấp độ: từng dòng hoặc theo nhóm (có dòng nào / mọi dòng / giá trị của nhóm).
- Tiêu chí chọn **cột từ danh sách** của lược đồ + phép thử trong danh sách cho phép: có từ khóa (cả từ, không phân biệt hoa/thường), có giá trị, trống, bằng, trong danh sách, lớn hơn / nhỏ hơn / trong khoảng, bắt đầu bằng.
- Kết hợp: biểu thức VÀ / HOẶC / KHÔNG (sâu ≤ 5) hoặc phân loại Full / Partial / No Match / Không đủ dữ liệu.
- Mức độ cho từng kết quả do người dùng chọn; công tắc "Gợi ý mức độ" điền gợi ý (ADR-012). Câu thông báo trung tính.
- **AC:** dựng lại được bằng cấu hình: SALE không giảm giá dòng; hóa đơn giảm giá hai lần (theo nhóm Mã hóa đơn); lọc bảng đối soát theo chênh lệch / có ở một bên.
- **Sửa đổi CR-004 (06/12/2026)** — [`CR-004`](../change-requests/CR-004-order-grain-reconcile-and-discount-rules.md) §3 D-6, §4.5:
  - Tiêu chí chọn được **nhóm cột** (WF-FR-011) với phép thử có giá trị / trống.
  - Bộ tiêu chí có **nhiều luật**, mỗi luật có biểu thức, câu thông báo và mức độ riêng; bộ cũ đọc như một luật.
  - Không thêm bước "lặp" / "nếu–thì" trên sơ đồ; luật theo đơn dựng bằng bộ tiêu chí.
  - Kết quả gom theo mã: mỗi đơn, luật không đạt, dòng / sản phẩm liên quan.
  - **AC (CR-004):** dựng được luật SALE đã chốt bằng cấu hình — R1 sản phẩm SALE có giảm giá sản phẩm; R2 đơn có sản phẩm SALE mà có giảm giá hóa đơn; R3 sản phẩm không SALE vừa giảm giá sản phẩm vừa giảm giá hóa đơn → Không đạt, mỗi luật một câu thông báo; bộ tiêu chí cũ cho kết quả không đổi.

### WF-FR-014 — Vòng đời định nghĩa (CR-002)

- Lược đồ tệp, cấu hình đối soát, bộ tiêu chí lưu có phiên bản, chỉ thêm không sửa, kèm SHA-256.
- Trạng thái: Nháp → Đã kiểm tra → Đã duyệt → Đang dùng → Ngừng dùng / Lưu trữ; hoặc Từ chối. **Người dùng tự duyệt** (Q-1), lý do không bắt buộc.
- Lần chạy thật chỉ dùng bản Đang dùng; bản nháp chỉ chạy thử (không lưu thành kết quả đối soát). Kết quả ghi "Quy tắc do bạn tạo" (Q-4).
- **AC:** chuyển trạng thái sai bị từ chối với mã lỗi ổn định; lần chạy ghi phiên bản + SHA-256 của mọi định nghĩa đã dùng.

**Sửa đổi CR-003 (06/12/2026) — bỏ duyệt định nghĩa, hiệu lực theo phiên bản quy trình** (thay gạch đầu dòng thứ hai và thứ ba ở trên):
- Không còn nút "Duyệt định nghĩa…" hay hộp duyệt. Người dùng cá nhân tự chịu trách nhiệm cấu hình và tự kiểm tra.
- Lưu trong modal (Tệp Excel / Đối soát / Kiểm tra) = phiên bản định nghĩa mới, qua kiểm tra của lõi, và **ghim** vào bước tương ứng của bản nháp quy trình đang sửa. Lưu khi đang ở chế độ xem → app tạo bản nháp quy trình mới chứa bản ghim (không sửa phiên bản quy trình đã có).
- **"Dùng bản này"** của quy trình là điểm xác nhận duy nhất: các bản ghim trong phiên bản đó có hiệu lực cùng lúc.
- Lần chạy thật: phiên bản quy trình **đang dùng** + mỗi bước ghim đúng một phiên bản định nghĩa đã qua kiểm tra; dùng **bản ghim**. Bản nháp quy trình chỉ chạy thử. Bước chưa ghim → từ chối chạy thật với mã lỗi `DEFINITION_NOT_PINNED`, câu thông báo chỉ cách mở modal và lưu.
- Trạng thái trong kho định nghĩa vẫn được ghi tự động để truy vết (CR-003 §4): lưu → Nháp → Đã kiểm tra; "Dùng bản này" → Đang dùng, lý do "Dùng cùng quy trình {tên} v{N}".
- **AC (CR-003):** sửa bản nháp không đổi kết quả chạy thật của bản đang dùng; "Dùng bản này" xong thì chạy thật dùng đúng bản ghim; chạy lại lần chạy cũ vẫn dùng phiên bản đã ghi.

### WF-FR-015 — Quản lý quy trình (CR-003, chủ dự án 06/12/2026)

Tab "Quy trình", cạnh ô chọn quy trình:
- **"Tạo quy trình mới"**: nhập tên (bắt buộc, 1–80 ký tự, không trùng tên quy trình chưa lưu trữ) → mở trình sửa với sơ đồ trống; lưu tạo v1 (Nháp).
- Menu **"…"** của quy trình đang chọn:
  - **Nhân bản thành quy trình mới**: sao phiên bản đang xem (cả bản ghim định nghĩa) thành quy trình khác, tên mới, lịch sử riêng, v1 Nháp; quy trình gốc không đổi;
  - **Đổi tên**: chỉ đổi tên hiển thị; phiên bản, SHA-256 và lần chạy cũ không đổi;
  - **Lưu trữ**: ẩn khỏi danh sách, không xóa; lần chạy cũ vẫn mở được từ tab Đối soát. Công tắc **"Hiện quy trình đã lưu trữ"** để xem và **"Hiện lại"**. Không có xóa hẳn (`AGENTS.md` §10).
- Quy trình mẫu cài sẵn đổi tên / nhân bản / lưu trữ được như quy trình khác.
- Mỗi thao tác ghi sự kiện chỉ thêm (người dùng cục bộ, thời điểm, tên cũ / mới); tên quy trình không ghi vào log ứng dụng.
- **AC:** tạo quy trình trống, thêm bước, lưu, "Dùng bản này", chạy được; nhân bản không đổi quy trình gốc; đổi tên không đổi SHA-256 phiên bản; quy trình lưu trữ không hiện trong danh sách mặc định nhưng lần chạy cũ vẫn mở được.

### WF-FR-016 — Báo cáo cuối ngày: dòng tổng và nhóm thanh toán (CR-004, chủ dự án 06/12/2026)

Áp dụng cho cách đọc "Báo cáo cuối ngày KiotViet" ([`CR-004`](../change-requests/CR-004-order-grain-reconcile-and-discount-rules.md) §4.1):
- Chỉ dòng **chứng từ** (HD…, TH…, CHHD…) vào bảng chung dùng cho đối soát / kiểm tra.
- Dòng tổng ("Hóa đơn: N", tổng từng nhóm), dòng tiêu đề nhóm, dòng tổng giảm giá **không bị bỏ âm thầm**: kết quả đọc tệp liệt kê "Dòng không đưa vào đối soát" kèm số dòng và lý do.
- Cột suy ra **Nhóm thanh toán** (`payment_group`: TM / CK / Ví / Thẻ / Khác) cho mỗi chứng từ = nhóm mà dòng đó nằm dưới; nguồn = dòng tiêu đề nhóm. Chứng từ không nằm dưới nhóm nào → không đủ dữ liệu.
- Mã chứng từ lặp trong báo cáo → báo trùng, không gộp ngầm.
- **AC:** trên mẫu 3.12.2026: 303 dòng chứng từ HD vào bảng, không dòng tổng nào trong bảng; mỗi dòng bị loại có vị trí và lý do; log không chứa giá trị ô.

### WF-FR-017 — Bảng theo đơn (CR-004, chủ dự án 06/12/2026)

- Tệp có cột nhóm cho ra hai bảng, không trộn mức dữ liệu ([`CR-004`](../change-requests/CR-004-order-grain-reconcile-and-discount-rules.md) §4.3):
  - **Theo đơn**: mỗi mã một dòng; mã, cột giá trị của nhóm (một lần), cột tính theo đơn (vd. Tổng tiền đơn); không còn cột dòng hàng như Thành tiền; dòng nguồn = mọi dòng của mã. Dùng cho đối soát.
  - **Theo dòng hàng**: như hiện tại. Dùng cho kiểm tra theo sản phẩm.
- Bước Đối soát / Kiểm tra chọn bảng nào của tệp; mặc định Đối soát dùng bảng theo đơn khi tệp có cột nhóm.
- Công thức so với báo cáo cuối ngày do người dùng cấu hình (vd. Thực thu + Ghi nợ so với Tổng tiền đơn); app không cố định công thức.
- **AC:** trên mẫu 3.12.2026: 301 đơn; Tổng tiền đơn = Σ Thành tiền = Tổng tiền hàng 301 / 301.

## 8. Yêu cầu phi chức năng

- Offline hoàn toàn; không thêm quyền Tauri nào ngoài `fs` giới hạn thư mục được chọn khi bật `trigger.folder`.
- Lõi chạy workflow là Rust; UI không tính toán nghiệp vụ.
- Một lần chạy cho một ngày (≈ 300 hóa đơn, 700 dòng) dưới 5 giây trên máy văn phòng (cần benchmark).
- Mọi thay đổi workflow và mọi lần chạy có audit event.

## 9. Câu hỏi và trả lời

Trả lời của chủ dự án ngày 04/12/2026.

| ID | Câu hỏi | Trả lời | Ảnh hưởng |
|---|---|---|---|
| WF-Q1 | Cấu trúc tệp trả hàng KiotViet | **Đã có tệp mẫu** (05/12/2026): tệp `DanhSachChiTietTraHang` chủ dự án gửi là **bản chuẩn**, 40 cột, mỗi dòng một sản phẩm trả (§9.2). | `source.return_detail` |
| WF-Q2 | Quy tắc đối soát trả hàng | Xem §9.1 (bước 4, đã làm) và §9.3 (bước 3, chờ tệp mẫu). | `rule.return_reconcile` |
| WF-Q3 | Lịch chạy tự động có cần không? | **Chỉ theo thư mục**: chạy khi thư mục đã chọn có đủ cặp tệp cùng ngày `d.m.yy`; vẫn bấm tay được. Không có lịch giờ cố định → WF-051 bỏ. | WF-FR-005, WF-050 |
| WF-Q4 | Ai được chạy và sửa workflow / mapping | **Hoãn**: hiện một người dùng, ai mở app cũng chạy và sửa được; phân quyền làm cùng ADR-010. | ADR-010, PROD-001 |
| WF-Q5 | Xuất Excel tự động khi có lỗi | **Thư mục riêng**: người dùng chọn một thư mục kết quả cố định trong cài đặt; tên tệp đề xuất `DOI SOAT d.m.yy.xlsx` (chưa duyệt tên). | `output.export_excel`, WF-052 |

### 9.0. Quy trình 4 bước (chủ dự án, 04/12/2026)

Nhập 3 tệp (chi tiết hóa đơn, trả hàng, báo cáo cuối ngày) rồi chạy:

1. **Giảm giá** (chi tiết hóa đơn): DG06, DG01 như CR-001.
2. **Hóa đơn ↔ báo cáo cuối ngày**: BC01 + các phép so (mặc định BC02–BC05), người dùng chỉnh được (WF-003).
3. **Tệp trả hàng ↔ báo cáo cuối ngày**: mã đơn trả, tên khách, tổng tiền hàng, ghi nợ (§9.3). Chờ tệp mẫu.
4. **Báo cáo cuối ngày tự ghép đơn trả với đơn bán** (RT01, §9.1).

Cả 4 bước luôn chạy; kết quả xếp theo bước. Khi bước 1–2 còn lỗi, giao diện ghi chú rằng kết quả bước 4 có thể thay đổi sau khi sửa (trả lời ngày 04/12/2026: "vẫn chạy, ghi rõ").

### 9.1. RT01 — báo cáo tự ghép đơn trả với đơn bán (đã làm)

Chủ dự án mô tả (04/12/2026), ví dụ thật ngày 3.12.26:

| Chứng từ | Khách hàng | Nhân viên | Tổng tiền hàng | Thu khác | Ghi nợ |
|---|---|---|---|---|---|
| `HD300227` (đơn bán) | Loan Hothithanh | ONLINE (Đức) | 367.000 | 25.000 | 392.000 |
| `CHHD299974` (đơn trả) | Loan Hothithanh | ONLINE (Đức) | −367.000 | 0 | −367.000 |

Quy tắc như đã cài:

1. Mỗi đơn trả (`CHHD…`, `TH…`) cần một **đơn bán** (`HD…`) cùng **tên khách hàng** và cùng **nhân viên** (mỗi điều kiện bật/tắt được; tên so không phân biệt hoa/thường, khoảng trắng thừa).
2. **Số tiền đơn bán + số tiền đơn trả = 0.** Mặc định mỗi bên chỉ lấy **Tổng tiền hàng**; người dùng tự cộng thêm cột (vd. "Thu khác" = phí ship) cho đơn bán hoặc đơn trả.
3. Nhiều đơn bán phù hợp → chọn đơn có số tiền khớp; vẫn nhiều thì đơn **gần giờ đơn trả nhất** (trả lời 04/12/2026). Mỗi đơn bán chỉ ghép một đơn trả; đơn trả xét theo thứ tự giờ.
4. Mức độ: không có đơn bán nào khớp tiền nhưng có đơn cùng khách/NV → **Lỗi** (so với đơn gần giờ nhất); không còn đơn bán cùng khách/NV → **Cảnh báo** (có thể là trả không đổi, hoặc đơn bán ở ngày khác); thiếu tên/số tiền → **Thông tin**. *Mức "Cảnh báo" là lựa chọn tạm, chờ chủ dự án xác nhận.*

Dữ liệu: cột C (Khách hàng), D (Nhân viên), H (giờ chứng từ) của báo cáo cuối ngày, đọc qua profile (migration 0005). Không ghi tên khách/nhân viên vào log.

Kết quả trên tệp thật 3.12.26: 5/8 đơn trả ghép được. `TH008608` (−139.000) gặp đơn bán `HD300308` 278.000 cùng khách và nhân viên → **Lỗi lệch 139.000**; `TH008607`, `TH008609` **không có đơn bán** cùng khách và nhân viên → **Cảnh báo**. Cần chủ dự án xem: đổi một phần hàng (đơn bán lớn hơn đơn trả) có được coi là đúng không?

### 9.2. Cột của tệp trả hàng (WF-Q1, đã có tệp chuẩn 05/12/2026)

Chủ dự án gửi `DanhSachChiTietTraHang_KV05122026-103832-145.xlsx` và xác nhận đây là **bản chuẩn** của tệp trả hàng. Đọc trên máy (chỉ tiêu đề, kiểu dữ liệu và số lượng; không in giá trị):

- 40 cột theo thứ tự: Chi nhánh, Mã trả hàng, Thời gian, Thời gian tạo, Mã hóa đơn, Mã vận đơn bán, Mã vận đơn trả, Người bán, Mã khách hàng, Tên khách hàng, Người nhận trả, Kênh bán, Người tạo, Ghi chú, Tổng tiền hàng trả, Giảm giá phiếu trả, Tổng sau giảm giá, Thu khác hoàn lại, Phí trả hàng, Cần trả khách, Đã trả khách, Tiền mặt, Thẻ, Chuyển khoản, Ví, Điểm, Trạng thái, Mã hàng, Mã vạch, Tên hàng, Thương hiệu, ĐVT, Ghi chú hàng hóa, Số lượng, Giá bán, Giảm giá, Giảm giá %, Giá nhập lại, Trạng thái HĐDC, Mã số HĐDC.
- **Mỗi dòng một sản phẩm trả**; các cột của cả phiếu (mã, thời gian, tiền…) lặp lại trên mọi dòng cùng phiếu. Tệp mẫu: 32 dòng, 15 phiếu, tối đa 4 dòng một phiếu.
- Số tiền ghi **số dương**; mọi dòng đều có "Mã hóa đơn"; mã phiếu bắt đầu bằng `TH` hoặc `CHHD`.
- **"Giảm giá phiếu trả"** là giảm giá của cả phiếu; **"Giảm giá"** là giảm giá của từng sản phẩm. Danh sách 24 cột ngày 04/12/2026 gán nhầm "Giảm giá" cho cả phiếu; profile mới tách hai trường.
- Tên tệp không có ngày dạng `d.m.yy`.

Đã có: profile `RETURN_DETAIL` phiên bản 2 theo 40 cột (migration 0008, chỉ thêm khi sổ còn bản mặc định v1 nên không ghi đè cấu hình người dùng đã lưu), tệp mẫu kiểm tra 0 lỗi. Hai trường cũ không có trong tệp chuẩn ("Giảm thuế hoàn lại", "Trạng thái giao hàng") vẫn được nhận nếu một cấu hình đã lưu có dùng, nhưng mặc định không đọc. Chưa có: nhập vào sổ và bước 3.

**Change request (CR-WF-005, 05/12/2026):** đổi giả định cột của nguồn trả hàng theo `AGENTS.md` §12. Lý do và bằng chứng: tệp chuẩn của chủ dự án. Ảnh hưởng: profile `RETURN_DETAIL` v2, kiểm tra tiêu đề/giá trị; không đổi công thức tiền, không đổi quy tắc đã duyệt. Tương thích: profile cũ vẫn đọc được. Người duyệt: chủ dự án (chờ xác nhận).

### 9.3. Bước 3 — tệp trả hàng ↔ báo cáo cuối ngày (chờ tệp mẫu)

So theo **mã đơn trả** (Mã trả hàng ↔ cột B của báo cáo): **tên khách** (Khách hàng ↔ cột C), **tổng tiền hàng**, **ghi nợ** (trả lời 04/12/2026: "thu nợ" = cột Ghi nợ của báo cáo). Tệp chuẩn ghi số tiền **dương** (§9.2). Dự kiến: báo cáo ghi đơn trả là số âm, nên Ghi nợ báo cáo = −(Cần trả khách − Đã trả khách) — **phải kiểm chứng trên tệp mẫu** trước khi cài.

### 9.4. Đang chờ chủ dự án (ghi ngày 04/12/2026)

Chủ dự án sẽ gửi cùng tệp trả hàng; cho tới lúc đó giữ nguyên hành vi hiện tại.

| # | Việc | Hiện tại | Ảnh hưởng |
|---|---|---|---|
| P-1 | Gửi một tệp trả hàng thật | **Đã gửi** 05/12/2026 (tệp chuẩn 40 cột, §9.2) | WF-060 (nhập), WF-062 (bước 3) |
| P-2 | Đơn trả **không có đơn bán đi kèm**: Cảnh báo hay Lỗi? | **Cảnh báo** (tạm) | RT01 mức độ |
| P-3 | **Đổi một phần** (đơn bán lớn hơn đơn trả, vd. `TH008608` −139.000 / `HD300308` 278.000): đúng hay sai? | Báo **Lỗi** lệch tiền | RT01: nếu đúng thì cần quy tắc "đơn bán ≥ đơn trả" hoặc ghép một đơn bán với nhiều dòng |

Ghi chú khác: `TH…` dùng chung quy tắc với `CHHD…`.

### 9.5. Góp ý giao diện tab Quy trình (chủ dự án, 05/12/2026)

Ghi lại nguyên ý góp ý sau khi xem W4; chuyển thành WF-FR-007 và task WF-042 … WF-045.

1. Sơ đồ trình sửa để rộng hết khung, vẫn có lề trái/phải. Danh mục "Kéo một bước vào sơ đồ, hoặc bấm Thêm" thành thanh bên đóng/mở (hamburger khi đóng, fries khi mở). Đoạn hướng dẫn ở khung "Thuộc tính" (bàn phím, nối ở mục "Cổng ra") thành nút "Giải thích" mở popover đè lên sơ đồ, không làm mờ sơ đồ, có nút đóng góc trên phải.
2. Hộp "Xác nhận dùng bản này": chữ "Thôi" đổi thành "Hủy".
3. Phần so sánh phiên bản ghi bình thường theo tên, không dùng ký hiệu như `merge.findings → save.findings`. Có nút "Kỹ thuật" để xem các ký hiệu. Giao diện phải trực quan cho người không chuyên; phần kỹ thuật về sau hiện theo vai trò/giấy phép của tài khoản.
4. (Lần 2) Ở chế độ xem, "Lần chạy (0)" và "Chi tiết bước" chưa nên nằm ở cột bên phải. Bấm một bước thì mở thanh bên trên sơ đồ (kiểu draw.io) để sơ đồ rộng hết khung. Số lần chạy làm thành badge popover ngay trong sơ đồ, ở giữa phía trên.
5. (Lần 2) Thông báo "Đã nhân bản v1 thành bản nháp v4…" phải tự tắt sau 3 giây.
6. (Lần 3) Tệp `DanhSachChiTietTraHang_KV05122026-103832-145.xlsx` là bản chuẩn của trả hàng; thiết kế lại phần cấu hình cột để người dùng tự cấu hình (→ WF-FR-008, §9.2).
7. (Lần 3) Trên canvas, khi đã thêm các bước và tệp Excel rồi nối các bước so sánh với nhau thì mở modal trên canvas để cấu hình đối soát trực quan ngay tại đó. Về sau sẽ bỏ ba khu trước đó và chỉ tập trung vào canvas, nhưng hiện chưa bỏ (→ WF-FR-010).
8. (Lần 3) Mô tả bước lấy từ danh mục lõi vẫn nhắc mã quy tắc (vd. "BC01–BC05"): viết lại bằng chữ thường. Quy ước chung BC = báo cáo, HDCT = hóa đơn chi tiết, HDTH = hóa đơn trả hàng, lưu trong một bảng và cho người dùng tự đổi (→ WF-FR-009).

### 9.6. Góp ý sau khi dùng thử W7 (chủ dự án, 06/12/2026)

Nguyên ý và quyết định trong [`CR-003`](../change-requests/CR-003-workflow-ux-and-no-definition-approval.md); chuyển thành sửa đổi WF-FR-008, 011, 012, 014, thêm WF-FR-015 và task W8 (WF-082 … WF-086).

1. WF-080, WF-081 bỏ qua trước vì giao diện workflow chưa tốt.
2. Khai báo cột: chọn tệp Excel rồi app tự liệt kê tiêu đề cột; có "Chọn tất cả"; kiểu cột tự kiểm tra và gán trước; lưu xong phải đóng modal hoặc báo đã lưu.
3. Modal đối soát không hiện cột để chọn.
4. Chưa có nút tạo quy trình mới.
5. Bỏ duyệt định nghĩa: người dùng cá nhân tự làm và tự kiểm tra.

### 9.7. Đối soát theo đơn và luật giảm giá (chủ dự án, 06/12/2026)

Nguyên ý, số liệu kiểm tra trên mẫu 3.12.2026 và quyết định trong [`CR-004`](../change-requests/CR-004-order-grain-reconcile-and-discount-rules.md) (đã duyệt 06/12/2026); chuyển thành sửa đổi WF-FR-011, 012, 013, thêm WF-FR-016, 017 và task W9 (WF-087 … WF-093).
