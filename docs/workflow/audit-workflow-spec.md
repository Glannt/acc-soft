# Đặc tả — Audit Workflow (luồng công việc đối soát kiểu node)

| Thuộc tính | Giá trị |
|---|---|
| Mã tài liệu | WF-SPEC-001 |
| Phiên bản | 0.4.0 (Draft) |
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
  - bước gọi bằng **tên bước** (vd. "Bước 2 · Hóa đơn ↔ báo cáo"), không gọi bằng mã (`step2_reconcile`);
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

## 8. Yêu cầu phi chức năng

- Offline hoàn toàn; không thêm quyền Tauri nào ngoài `fs` giới hạn thư mục được chọn khi bật `trigger.folder`.
- Lõi chạy workflow là Rust; UI không tính toán nghiệp vụ.
- Một lần chạy cho một ngày (≈ 300 hóa đơn, 700 dòng) dưới 5 giây trên máy văn phòng (cần benchmark).
- Mọi thay đổi workflow và mọi lần chạy có audit event.

## 9. Câu hỏi và trả lời

Trả lời của chủ dự án ngày 04/12/2026.

| ID | Câu hỏi | Trả lời | Ảnh hưởng |
|---|---|---|---|
| WF-Q1 | Cấu trúc tệp trả hàng KiotViet | **Một phần**: danh sách 24 cột chủ dự án xuất (§9.2). Còn chờ **tệp mẫu thật** để biết dấu số tiền, dạng ngày, có dòng sản phẩm hay không. | `source.return_detail` |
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

### 9.2. Cột của tệp trả hàng (WF-Q1, một phần)

Chủ dự án xuất **mọi cột** (04/12/2026), lược bớt sau: Mã trả hàng, Mã hóa đơn, Mã vận đơn bán, Mã vận đơn trả, Người bán, Thời gian, Thời gian tạo, Mã KH, Khách hàng, Chi nhánh, Người nhận trả, Người tạo, Kênh bán, Ghi chú, Tổng tiền hàng, Giảm giá, Tổng sau giảm giá, Giảm thuế hoàn lại, Phí trả hàng, Thu khác hoàn lại, Cần trả khách, Đã trả khách, Trạng thái, Trạng thái giao hàng.

Đã có: profile `RETURN_DETAIL` (bắt buộc: Mã trả hàng, Thời gian), kiểm tra tiêu đề/giá trị khi bấm "Thử với một file". Chưa có: nhập vào sổ và bước 3.

### 9.3. Bước 3 — tệp trả hàng ↔ báo cáo cuối ngày (chờ tệp mẫu)

So theo **mã đơn trả** (Mã trả hàng ↔ cột B của báo cáo): **tên khách** (Khách hàng ↔ cột C), **tổng tiền hàng**, **ghi nợ** (trả lời 04/12/2026: "thu nợ" = cột Ghi nợ của báo cáo). Dự kiến: báo cáo ghi đơn trả là số âm; nếu tệp trả hàng ghi số dương thì Ghi nợ báo cáo = −(Cần trả khách − Đã trả khách) — **phải kiểm chứng trên tệp mẫu** trước khi cài.

### 9.4. Đang chờ chủ dự án (ghi ngày 04/12/2026)

Chủ dự án sẽ gửi cùng tệp trả hàng; cho tới lúc đó giữ nguyên hành vi hiện tại.

| # | Việc | Hiện tại | Ảnh hưởng |
|---|---|---|---|
| P-1 | Gửi một tệp trả hàng thật (vd. `TRA HANG 3.12.26.xlsx`, xuất đủ 24 cột) | Chưa có | WF-060 (nhập), WF-062 (bước 3) |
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
