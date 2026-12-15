# CR-034 — Bước “Tính tổng” (một hoặc hai Tệp Excel)

| Mục        | Nội dung |
| ---------- | -------- |
| Ngày       | 14/12/2026, sửa 15/12/2026 theo cơ chế chủ dự án mô tả |
| Trạng thái | `IN_REVIEW` — TOT-002…TOT-007 đã làm 15/12/2026 (xem §4.1); chờ Q-34.2…Q-34.5; TOT-008 `BLOCKED` |
| Liên quan  | `spec.md` §8.4 (BC01–BC09, AC-BC-001…005), CR-014/CR-024 (bộ tiêu chí, phép tính trên cột), CR-023 (Lọc bảng), CR-027 (Gom nhóm), ADR-005, ADR-011, ADR-012 |

## 1. Yêu cầu

Chủ dự án (15/12/2026): thêm bước **Tính tổng**. Nối một hoặc hai Tệp Excel vào bước; chọn các cột cần cộng của hai tệp (hoặc một tệp); bước cho ra kết quả, rồi đưa sang bước Kiểm tra / so sánh. Trong một bước có thể tính nhiều tổng khác nhau, không cố định: mỗi tổng chỉ là chọn cột rồi cộng bình thường.

Bước Tính tổng **chỉ cộng**, không so, không ra phát hiện. So sánh và phát hiện do bước Kiểm tra (bộ tiêu chí) phía sau làm, như mọi bảng khác.

## 2. Spec

### 2.1 Hành vi

- Bước `table.totals` “Tính tổng”, hai cổng vào bảng: `left` (bắt buộc) và `right` (không bắt buộc).
- Người dùng thêm bao nhiêu **tổng** cũng được (tối đa 50). Mỗi tổng có:
  - tên (ví dụ “Tổng tiền hàng HDCT”), làm tên cột ra;
  - một hoặc nhiều cột cần cộng, mỗi cột chọn từ tệp trái hoặc tệp phải.
- Giá trị một tổng = cộng giá trị mọi dòng của mọi cột đã chọn cho tổng đó.
- Cổng ra `table`: **một dòng**, mỗi tổng là một cột (kiểu Tiền hoặc Số lượng theo cột nguồn). Bước Kiểm tra nối sau đọc bảng này như mọi bảng: ví dụ tiêu chí “Tổng tiền hàng HDCT = Tổng tiền hàng BC” (phép tính trên cột của CR-024).

### 2.2 Đầu vào và độ hạt

- Chỉ chọn được cột kiểu Tiền hoặc Số lượng. Cột Chữ / Mã không có trong ô chọn; sơ đồ báo lỗi nếu tham số trỏ tới cột đó.
- Các cột của **một** tổng phải cùng kiểu (cùng Tiền, hoặc cùng Số lượng).
- Độ hạt: từng dòng của bảng vào. Muốn bỏ dòng (trạng thái, trả hàng…) hay tránh cộng trùng hóa đơn nhiều dòng (AC-BC-003) thì đặt Lọc bảng / Gom nhóm trước. Bước không tự đoán.

### 2.3 Công thức, tiền, làm tròn

- Tiền: số nguyên theo đơn vị nhỏ nhất (ADR-005), không dùng số thực. Số lượng: số thập phân chính xác, như CR-027 §2.1.
- Không làm tròn.
- Ô trống / không hợp lệ ở một dòng: tổng đó **không có giá trị** (`INSUFFICIENT_DATA`), không coi là 0 (AGENTS §4.9). Bảng ra ghi số dòng thiếu của tổng đó. Bước Kiểm tra phía sau gặp ô không có giá trị thì cho “Dữ liệu chưa đủ để kết luận”, như mọi ô trống.
- Bảng vào không có dòng: tổng = 0 kèm số dòng = 0 (cộng không có số hạng). Q-34.2 xác nhận.
- Mỗi ô kết quả giữ nguồn: tệp, sheet, các dòng và cột đã cộng (AGENTS §6.2).

### 2.4 Tiêu chí nghiệm thu

| ID | Tiêu chí |
| --- | --- |
| AC-TOT-001 | Một bước tính được nhiều tổng; mỗi tổng cộng một hoặc nhiều cột, từ một hoặc hai tệp |
| AC-TOT-002 | Chạy được khi chỉ nối một tệp |
| AC-TOT-003 | Tổng bằng số nguyên (Tiền) / thập phân chính xác (Số lượng); không số thực; tái lập được |
| AC-TOT-004 | Ô trống / không hợp lệ làm tổng không có giá trị, không bao giờ coi là 0 |
| AC-TOT-005 | Không chọn được cột Chữ / Mã; một tổng không trộn Tiền với Số lượng |
| AC-TOT-006 | Bảng ra đọc được bởi bước Kiểm tra; một tiêu chí so hai tổng cho kết quả đúng |
| AC-TOT-007 | Ô kết quả truy được về tệp, sheet, dòng, cột nguồn |
| AC-TOT-008 | Golden test với kết quả kỳ vọng do kế toán duyệt (TOT-006) |

## 3. Plan

Theo `plan.md` §2.3 / ADR-011; không thêm cạnh phụ thuộc crate. Làm theo mẫu bước Gom nhóm (CR-027), vì cùng dạng: một bước bảng, tham số trong JSON sơ đồ, khung riêng trong bảng thuộc tính.

### 3.1 Tham số (JSON sơ đồ)

```json
{ "type": "table.totals",
  "params": { "totals": [
    { "id": "t1", "name": "Tổng tiền hàng HDCT", "columns": [ { "side": "left", "column": "tien_hang" } ] },
    { "id": "t2", "name": "Tổng tiền hàng BC",   "columns": [ { "side": "right", "column": "tien_hang" }, { "side": "right", "column": "phi_ship" } ] }
  ] } }
```

- `id`: mã ổn định, làm khóa cột ra (đổi tên không làm gãy tiêu chí đang trỏ tới). `name`: tên hiện cho người dùng.
- Giới hạn: tối đa 50 tổng, mỗi tổng tối đa 20 cột (AGENTS §5).

### 3.2 Lõi (Rust)

| File | Việc |
| --- | --- |
| `crates/workflow-engine/src/catalog.rs` | Node `table.totals` “Tính tổng”, đặt cạnh `table.group` (dòng ~310). Cổng vào `left` (bắt buộc), `right` (không bắt buộc), kiểu bảng; cổng ra `table` |
| `docs/workflow/workflow.schema.json` | Thêm `table.totals` vào danh sách loại bước (dòng ~62) và schema của `params.totals` |
| `crates/workflow-engine/src/` validator | Kiểm: `id` / `name` không trùng, không rỗng; `side: right` chỉ khi cổng `right` có nối; trong giới hạn. Mã lỗi ổn định |
| `crates/audit-core/src/user_steps.rs` | Hàm `totals_table(left, right, &Totals) -> Table`. Dùng lại phép cộng chính xác của `group_table` (dòng ~294); tách phần cộng thành hàm chung nếu cần, không viết lại. Kiểm kiểu cột (Tiền / Số lượng, cùng kiểu trong một tổng) từ khai báo cột |
| `crates/audit-core/src/workflow.rs` | Nhánh `"table.totals" => totals_step(node, inputs)` cạnh `group_step` (dòng ~674) |
| `crates/audit-core/src/workflow_store.rs` | Thêm `table.totals` vào nhóm bước bảng lưu kết quả (dòng ~1194), để lần chạy xem lại được bảng tổng |
| Migration | Không cần: tham số nằm trong JSON sơ đồ, bảng ra lưu như bước bảng khác. Xác minh lại khi code; cần thì migration mới, không sửa migration cũ |

### 3.3 Desktop

| File | Việc |
| --- | --- |
| `apps/desktop/src-tauri/src/definitions.rs` | Xem thử bước `table.totals` như `table.group`; không công thức trong lệnh |
| `apps/desktop/src/lib/tableTotals.ts` (mới) | `TOTALS_KIND`, kiểu `TotalsParams`, kiểm tra nháp (tên trùng, cột trống, trộn kiểu) để báo lỗi trên giao diện. Không cộng |
| `apps/desktop/src/components/TableTotalsPanel.tsx` (mới) | Khung “Tính tổng”, theo mẫu `TableGroupPanel`: danh sách tổng; mỗi tổng một ô tên và các ô chọn cột (Select của nhà, nhóm theo tệp trái / phải, chỉ cột Tiền / Số lượng); nút thêm / bỏ tổng, thêm / bỏ cột. Đóng khung bằng Lưu / Hủy như các bước khác; chế độ xem chỉ đọc qua `ReadOnlyModal` |
| `apps/desktop/src/components/WorkflowEditor.tsx` | Mở khung khi chọn bước `table.totals` (như `GROUP_KIND`, dòng ~1271); `hasSettings` nhận `table.totals` để màn xem mở được |
| `apps/desktop/src/components/StepSummary.tsx` | Tóm tắt bước: “n tổng: A, B, …” |
| `apps/desktop/src/components/ResultTable.tsx` | Hiện bảng một dòng của bước; mỗi ô bấm xem nguồn (tệp, sheet, dòng, cột) |
| `apps/desktop/src/components/CriteriaModal.tsx` / `CriteriaBuilder.tsx` | Bước Kiểm tra nối sau đọc cột của bảng tổng (tên cột = `name`, khóa = `id`). Xác minh danh sách cột lấy được từ bước trước; sửa nếu đang chỉ đọc từ Tệp Excel / Đối soát |
| `apps/desktop/src/mock.ts`, `mockWorkflowEdit.ts` | Bản xem trước trong trình duyệt: cộng bằng số nguyên như mock các bước khác (chỉ để xem, không phải công thức thật) |
| Danh mục bước | “Tính tổng” trong nhóm bước Bảng của danh mục bên trái |

## 4. Tasks

| ID | Việc | Phụ thuộc | DoD / Test |
| --- | --- | --- | --- |
| TOT-001 | Chốt Q-34.2…Q-34.5 | — | Câu trả lời ghi vào CR |
| TOT-002 | Catalog + schema JSON + validator `table.totals` | — | `validate_test.rs`: nhận một / hai tệp; từ chối `id` trùng, cột ở phía chưa nối, quá giới hạn |
| TOT-003 | `totals_table` + `totals_step`, dùng lại phép cộng của `group_table` | TOT-002 | `tests/totals_step_test.rs` (mới, như `group_step_test.rs`): nhiều tổng; một tổng lấy cột từ hai tệp; chỉ một tệp; ô trống → không có giá trị; số âm; trộn kiểu bị từ chối; nguồn của ô đúng. Property: tổng không đổi khi đảo thứ tự dòng. Bảng rỗng theo Q-34.2 |
| TOT-004 | Lưu bảng tổng trong lần chạy | TOT-003 | Test `workflow_store`: chạy, mở lại lần chạy, thấy bảng tổng |
| TOT-005 | Nối sang Kiểm tra | TOT-003 | Integration: Tệp Excel ×2 → Tính tổng → Kiểm tra “tổng A = tổng B”: phát hiện khi lệch, “Dữ liệu chưa đủ để kết luận” khi có ô trống |
| TOT-006 | `tableTotals.ts` + `TableTotalsPanel` + nối vào editor, danh mục, màn xem | TOT-002 | vitest cho `tableTotals.ts` (kiểm tra nháp); `npm run build` |
| TOT-007 | Tóm tắt bước, bảng kết quả, cột cho bộ tiêu chí, mock | TOT-006, TOT-003 | e2e `table-totals.e2e.ts`: kéo bước vào, nối hai tệp, thêm hai tổng, chạy thử, thấy bảng một dòng; nối Kiểm tra, chọn được cột tổng |
| TOT-008 | Golden fixture hai tệp mẫu (đã che dữ liệu cá nhân) | TOT-001 | **Kỳ vọng do kế toán duyệt**; chưa có thì `BLOCKED`, không production-ready (AGENTS §9.3) |

Thứ tự đề xuất: TOT-002 → TOT-003 → TOT-004/005 (lõi xong, có test) → TOT-006 → TOT-007. TOT-001 và TOT-008 chạy song song với chủ dự án / kế toán. Phần lõi làm được trước khi có Q-34.2 trừ một test (bảng rỗng).

### 4.1 Đã làm (15/12/2026)

| Task | Trạng thái | Ghi chú |
|---|---|---|
| TOT-002 | Xong | `ParamKind::Totals` (≤ 50 tổng, ≤ 20 cột, tên ≤ 80 ký tự); sai → `PARAM_INVALID` |
| TOT-003 | Xong | `user_steps::totals_table`; 8 test trong `totals_step_test.rs` (gồm đảo thứ tự dòng) |
| TOT-004 | Một phần | Bảng tổng hiện trong lần chạy thử (như Gom nhóm); lần chạy lưu chưa giữ bảng tổng |
| TOT-005 | Xong | Kiểm tra đọc một bản ghi; nguồn của finding là các dòng đã cộng của từng tệp |
| TOT-006 | Xong | `lib/tableTotals.ts` (4 vitest), `TableTotalsPanel.tsx`, danh mục, màn xem chỉ đọc |
| TOT-007 | Một phần | e2e `table-totals.e2e.ts`: thêm bước, nối, chọn tổng, lưu. Bản xem trước trên trình duyệt (mock) chưa tính tổng khi chạy thử |

Mã lỗi / cảnh báo: `TOTALS_SIDE_NOT_CONNECTED`, `TOTALS_COLUMN_UNKNOWN`, `TOTALS_COLUMN_TYPE`, `TOTALS_MIXED_TYPE`, `TOTALS_VALUE_UNKNOWN` (ô trống / không hợp lệ, nêu dòng), `TOTALS_NO_ROWS` (bảng rỗng: tổng 0 kèm cảnh báo, theo tiền lệ `side_value`; chờ Q-34.2), `SUM_OVERFLOW`.

## 5. Câu hỏi

| Q | Câu hỏi | Đề xuất | Trả lời |
| --- | --- | --- | --- |
| Q-34.1 | Cơ chế bước | — | **Đã trả lời 15/12/2026**: nối 1–2 tệp, chọn cột, nhiều tổng tự do, kết quả đưa sang Kiểm tra / so sánh |
| Q-34.2 | Bảng vào rỗng: tổng = 0 hay “không có giá trị”? | 0, kèm số dòng = 0 | |
| Q-34.3 | Một tổng có được cộng cột Tiền của hai tệp khác cơ sở (gồm / chưa gồm VAT)? Hệ thống không biết cơ sở tính | Cho phép; người cấu hình chịu trách nhiệm, ghi chú trong hướng dẫn | |
| Q-34.4 | Cần thêm phép khác ngoài cộng (đếm dòng, cộng có điều kiện)? | Không, CR sau | |
| Q-34.5 | Ai duyệt golden data cho TOT-006? | Kế toán phụ trách | |
