# CR-037 — Đối soát đọc theo dòng; “tổng theo mã” nằm trong phép so; bỏ mục “Chỉ có ở một tệp”

| Mục        | Nội dung |
| ---------- | -------- |
| Ngày       | 15/12/2026 |
| Trạng thái | `PROPOSED` — chờ chủ dự án chốt Q-37.1…Q-37.4; phần đổi ngữ nghĩa tiền cần kế toán duyệt trước khi chạy production |
| Liên quan  | ADR-012 (dòng 68: cách đọc mỗi bên `NONE` / `SUM_BY_KEY`, chọn tường minh), CR-008 / WF-104 (báo mã chỉ có ở một tệp), CR-016, CR-027 (Gom nhóm), CR-034 (Tính tổng), CR-036 (hộp Đối soát theo bước) |

## 1. Yêu cầu

Chủ dự án (15/12/2026), về hộp **Cấu hình đối soát**:

1. Mục **“Đơn chỉ có ở một tệp”** (bước 5) là thừa: báo hay không là việc của bước **Kiểm tra**, không phải một lựa chọn riêng của Đối soát.
2. Mục **“Mỗi tệp đem ra so thế nào”** (bước 2, *Gộp dòng*: “Báo mã lặp, không cộng” / “Cộng cột tiền / số lượng của các dòng cùng mã”) khó hiểu. Đọc **từng dòng** là logic cơ bản. Cộng theo mã (gom theo mã bằng map, tra nhanh) chỉ cần khi so một tổng, nên phải **nằm trong phép so**, không phải một lựa chọn chung cho cả tệp.

## 2. Hiện trạng (đọc từ code)

- `ReconcileSet.left_aggregation` / `right_aggregation: Aggregation { None, SumByKey }` (`crates/audit-core/src/reconcile_tables.rs:136`).
  - `None`: mã lặp → dòng đối soát bị đánh dấu lặp, các phép so của mã đó không kết luận.
  - `SumByKey`: mọi cột Tiền / Số lượng của các dòng cùng mã được cộng trước khi so (`side_value`).
- `ReconcileSet.missing: MissingReport { left_only, right_only: Option<Severity> }` (`reconcile_tables.rs:153`): cổng “Kết quả” của bước Đối soát ra một phát hiện cho mỗi mã chỉ có ở một bên.
- Bảng đối soát **đã có** cột `presence` (“Có ở”, kiểu Mã: `BOTH` / `LEFT_ONLY` / `RIGHT_ONLY`, `reconcile_tables.rs:965`), nên bước Kiểm tra nối sau đã viết được tiêu chí “Có ở = LEFT_ONLY”.
- Từ CR-027 (Gom nhóm) và CR-034 (Tính tổng), “cộng theo mã” đang làm được ở ba nơi.

## 3. Đề xuất

### 3.1 Bỏ mục “Chỉ có ở một tệp” khỏi hộp Đối soát

- Hộp chỉ còn 4 bước: Cột khóa → Phép so → Nhóm → (bỏ bước 5).
- Muốn báo mã chỉ có ở một tệp: thêm tiêu chí trên cột **“Có ở”** trong bước Kiểm tra nối sau Đối soát. Mức độ và câu báo do quy tắc quyết định, như mọi tiêu chí.
- Tương thích: cấu hình đã lưu có `missing.left_only` / `right_only` **vẫn chạy như cũ** (cổng “Kết quả” giữ nguyên). Hộp hiện một dòng chỉ đọc “Cấu hình cũ: đang báo mã chỉ có ở …”, kèm nút “Bỏ”. Không tự chuyển thành tiêu chí, vì sẽ đổi kết quả của lần chạy đã lưu (AGENTS §11).

### 3.2 Đối soát luôn đọc theo dòng; tổng theo mã chọn trong từng vế của phép so

- Bỏ lựa chọn “Gộp dòng” cho cả tệp. Mặc định như `NONE` hiện nay: mỗi mã một dòng; mã lặp được báo để kiểm tra, không âm thầm gộp (ADR-012 giữ nguyên tinh thần “không gộp ngầm”).
- Mỗi vế (`Term`) của phép so được chọn **“giá trị của dòng”** (mặc định) hoặc **“tổng theo mã”** (`SUM`):
  - `SUM`: cộng cột đó trên mọi dòng cùng mã của bên đó. Gom theo mã một lần cho mỗi bên (map mã → các dòng, như `side_value` hiện có). Ô trống / không hợp lệ ở một dòng → tổng không có giá trị, không coi là 0 (AGENTS §4.9).
  - Giá trị của dòng: mã lặp ở bên đó → vế này không kết luận (lý do “mã lặp”).
- Hệ quả: một phép so “Tổng thành tiền HDCT = Tổng tiền hàng BC” chọn `SUM` cho vế HDCT, vế BC là giá trị của dòng. Không cần bước Gom nhóm trước nữa cho trường hợp này. Cột “lấy 1 lần” (tổng tiền hàng lặp trên mọi dòng của đơn) vẫn dùng Gom nhóm, vì cộng nó là sai.
- Chỉ cột Tiền / Số lượng chọn được `SUM`.

### 3.3 Dữ liệu và chuyển đổi

- `Term { column, negate, sum: bool }` (`#[serde(default)]`, mặc định `false`).
- Đọc cấu hình cũ có `left_aggregation = SUM_BY_KEY`: coi mọi vế Tiền / Số lượng của bên đó là `sum = true`. Kết quả bằng hệ thức cũ, vì `SumByKey` cộng đúng các cột đó. Cấu hình lưu lại thì ghi dạng mới; phiên bản cũ không bị sửa.
- Lần chạy đã lưu không bị tính lại (AGENTS §11).

## 4. Tasks

| ID      | Việc | Phụ thuộc | Kiểm chứng |
|---------|------|-----------|------------|
| REC-001 | Chốt Q-37.1…Q-37.4 | — | Câu trả lời ghi vào CR |
| REC-002 | `Term.sum`, đọc cấu hình cũ `SUM_BY_KEY` → `sum` | REC-001 | Test: cấu hình cũ cho kết quả y hệt trước khi đổi (golden hiện có của đối soát) |
| REC-003 | Đánh giá vế `sum` / vế theo dòng, mã lặp chỉ chặn vế theo dòng | REC-002 | Unit + property: tổng không đổi khi đảo thứ tự dòng; ô trống → không có giá trị |
| REC-004 | Hộp Đối soát: bỏ bước “Gộp dòng” và “Chỉ có ở một tệp”; ô “tổng theo mã” cạnh mỗi vế; dòng cấu hình cũ chỉ đọc | REC-002 | vitest + e2e `reconcile-keys`, `missing-orders` sửa theo |
| REC-005 | Tài liệu: ADR-012 thêm ghi chú “được thay một phần bởi CR-037” (ADR mới nếu chủ dự án muốn), `docs/history.md` | REC-003 | Review |

## 5. Câu hỏi

| ID      | Câu hỏi | Người trả lời | Trả lời |
|---------|---------|---------------|---------|
| Q-37.1  | Bỏ hẳn cổng “Kết quả” của bước Đối soát khi cấu hình không còn báo mã một bên, hay giữ cổng cho cấu hình cũ? | Chủ dự án | |
| Q-37.2  | Cấu hình cũ có báo mã một bên: giữ chạy như cũ (đề xuất) hay đề nghị người dùng chuyển sang tiêu chí? | Chủ dự án | |
| Q-37.3  | Một vế `SUM` trên bên có mã lặp, vế kia theo dòng nhưng bên kia cũng lặp: không kết luận (đề xuất)? | Chủ dự án | |
| Q-37.4  | Đổi cách gộp ảnh hưởng số tiền so sánh: ai duyệt kết quả kỳ vọng mới? | Kế toán phụ trách | |
