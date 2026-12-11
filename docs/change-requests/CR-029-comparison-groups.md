# CR-029 — Nhóm phép so trong một bước Đối soát

| Mục        | Nội dung                                                                                                                                                 |
| ---------- | -------------------------------------------------------------------------------------------------------------------------------------------------------- |
| Ngày       | 11/12/2026                                                                                                                                               |
| Trạng thái | `IN_REVIEW` — chủ dự án trả lời §6 và bảo làm (11/12/2026). WF-208..211 đã code; ô chọn cột chờ chủ dự án xem bản xem trước; WF-212 chờ kế toán (Q-29.4) |
| Liên quan  | WF-076 (bảng đối soát), WF-092 (phép so chữ), WF-195 (phép so tự báo), CR-022 §3.4, ADR-012 §4 (`Outcome`)                                               |

## 1. Vấn đề

Một bộ đối soát hiện có nhiều phép so, nhưng **chỉ có một cột “Kết quả”** cho mỗi mã. Cột này gộp mọi phép so theo `Outcome::classify`:

- mọi phép so khớp → Khớp hết (`FULL_MATCH`);
- mọi phép so lệch → Không khớp (`NO_MATCH`);
- lẫn lộn → Khớp một phần (`PARTIAL_MATCH`);
- một phép so thiếu dữ liệu → Không đủ dữ liệu.

Ví dụ ở bản nháp v6 của “Đối soát theo đơn (HDCT ↔ BC)”, bộ `hdct_bc_theo_don` v3 có hai phép so:

| Phép so        | Bên trái (HDCT đã gom theo đơn)              | Bên phải (BC)     |
| -------------- | -------------------------------------------- | ----------------- |
| `tong_don`     | Thành tiền (cộng các dòng)                   | Thực thu + Ghi nợ |
| `sau_giam_gia` | Tổng tiền hàng − Giảm giá hóa đơn + Thu khác | Thực thu + Ghi nợ |

Hai phép so này trả lời hai câu hỏi khác nhau, nhưng bị gộp thành một kết quả. Một đơn đúng theo cách tính này mà lệch theo cách kia thì thành “Khớp một phần”. Nhìn vào đó không biết câu hỏi nào đạt, và bước Kiểm tra phía sau đọc cột “Kết quả” sẽ ghép sai. Chủ dự án gọi đây là “matching sai”.

## 2. Yêu cầu (chủ dự án, 11/12/2026)

Làm giống cách **tiêu chí → quy tắc** của bộ tiêu chí:

1. **Tạo phép so trước.** Đây là danh sách phép so như hiện nay.
2. **Gom các phép so thành từng nhóm riêng.** Mỗi nhóm có tên và cho một kết quả riêng trên mỗi mã.
3. **Một phép so có thể nằm ở nhiều nhóm.**

### Tiêu chí chấp nhận

- **AC-1.** Một bộ đối soát có 0..n nhóm. Mỗi nhóm có mã (`id`), tên hiển thị và ít nhất một phép so của bộ.
- **AC-2.** Bảng đối soát có thêm, cho mỗi nhóm, cột “Kết quả · ‹tên nhóm›”. Giá trị là kết quả của riêng các phép so trong nhóm, tính theo đúng quy tắc của `classify` ở §1.
- **AC-3.** Cùng một phép so nằm ở hai nhóm thì được tính một lần. Hai nhóm đọc cùng một kết quả ✓ / ✗ / ? của phép so đó.
- **AC-4.** Bộ đối soát không có nhóm chạy và lưu như trước, ra cùng bảng và cùng mã băm. Bộ đã lưu không phải chuyển dữ liệu.
- **AC-5.** Bước Kiểm tra nối sau Đối soát chọn được cột kết quả của từng nhóm trong tiêu chí, như chọn cột “Kết quả” hiện nay.
- **AC-6.** Một nhóm có thể tự báo khi nó không khớp hoặc thiếu dữ liệu, ở mức độ người dùng chọn. Đây là cách CR-022 §3.4 đang làm cho từng phép so. Mỗi mã chỉ có một phát hiện cho mỗi nhóm.
- **AC-7.** Kiểm tra khi lưu bộ:
  - tên nhóm không trống;
  - mã nhóm không trùng giữa các nhóm (cột nhóm là `{mã}_outcome`, không đụng cột phép so nên không cần khác mã phép so);
  - nhóm không rỗng;
  - nhóm không trỏ tới phép so không có;
  - xóa một phép so thì bỏ nó khỏi mọi nhóm; nhóm nào thành rỗng thì báo lỗi, không tự xóa nhóm.
- **AC-8.** Mỗi phép so có thêm **tên hiển thị** (`label`, không bắt buộc). Cột của bảng đối soát dùng tên này thay vì mã. Ví dụ “Ghi nợ ↔ Cần trả khách · trái” thay vì “gn_ctk · trái”. Phép so chưa có tên thì vẫn hiện mã như trước.

## 3. Thiết kế (plan)

### 3.1 Dữ liệu (`crates/audit-core/src/reconcile_tables.rs`)

```rust
pub struct Comparison {
    // … như cũ
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub label: Option<String>,            // AC-8
}

pub struct ComparisonGroup {
    pub id: String,                       // [a-z0-9_], như mã phép so
    pub name: String,
    pub comparisons: Vec<String>,         // mã phép so, ≥ 1, không trùng
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub report: Option<Severity>,         // AC-6
}

pub struct ReconcileSet {
    // … như cũ
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub groups: Vec<ComparisonGroup>,     // AC-4: trống → JSON và mã băm không đổi
}
```

- `ReconcileSet::validate` thêm các lỗi của AC-7, mỗi lỗi một mã ổn định:
  - `GROUP_NAME_EMPTY`
  - `GROUP_ID_DUPLICATE`
  - `GROUP_EMPTY`
  - `GROUP_UNKNOWN_COMPARISON`
- `ReconcileRow` thêm `groups: Vec<(String, Outcome)>`, theo thứ tự nhóm. Mỗi kết quả là `Outcome::classify` trên `truths` của các phép so trong nhóm. Khóa chỉ ở một bên hoặc bị lặp thì mọi nhóm là `INSUFFICIENT_DATA`, như cột Kết quả hiện nay.
- `table_columns` thêm cột `{group}_outcome`, nhãn “Kết quả · ‹tên›”, kiểu `Code`. Cột này đứng sau cột `outcome` chung. Nhãn cột của phép so dùng `label` khi có.
- `as_records` ghi ô `{group}_outcome` cùng mã như ô `outcome`.

### 3.2 Tự báo (`crates/audit-core/src/user_steps.rs`)

- Thêm `group_findings`, đặt cạnh cách báo từng phép so của CR-022 §3.4. Mỗi nhóm có `report` cho một phát hiện trên một mã khi kết quả của nhóm không phải `FULL_MATCH`.
  - Mã quy tắc: `RECONCILE_GROUP:{group_id}`.
  - Bằng chứng: các dòng nguồn hai bên, và kết quả của từng phép so trong nhóm.
- Một phép so vừa tự báo riêng, vừa nằm trong nhóm tự báo, sẽ ra hai phát hiện. Đó là hai câu hỏi khác nhau, nên giữ cả hai. Xem Q-29.3.

### 3.3 Lưu và lịch sử

- Không cần migration SQLite. Bộ đối soát lưu dạng JSON có phiên bản, và `groups` trống không được ghi.
- Lần chạy cũ giữ bảng đã lưu của nó. Bảng mới có thêm cột chỉ khi bộ có nhóm.

### 3.4 Giao diện (`apps/desktop/src/components/TableReconcileModal.tsx`)

- **Mục “Phép so”**: giữ như cũ, thêm ô “Tên phép so”.
- **Mục mới “Nhóm phép so”**, dưới “Phép so”, theo cách hộp quy tắc của `CriteriaModal`:
  - mỗi nhóm là một thẻ, bấm vào thì mở hộp sửa;
  - hộp sửa có tên, danh sách phép so để đánh dấu (một phép so được đánh dấu ở nhiều nhóm), và “Tự báo khi nhóm không khớp” kèm mức độ;
  - chân hộp có “Xóa nhóm”, “Hủy”, “Lưu”, như hộp tiêu chí và quy tắc.
- **Ô “Thử trên tệp mẫu”** hiện thêm cột “Kết quả · ‹nhóm›”.
- **Bảng kết quả** (`ResultTable.tsx`, `ReconcileResultTable`):
  - mỗi nhóm một cột;
  - phễu lọc có thêm ô chọn “Nhóm” bên cạnh ô “Phép so”;
  - “Chỉ đơn lệch” xét theo nhóm khi đã chọn nhóm.
- **Hộp tiêu chí của bước Kiểm tra sau Đối soát**: danh sách cột có thêm “Kết quả · ‹nhóm›”. Mọi cột của bảng đối soát dùng tên phép so (AC-8).

### 3.5 Test

- **Đơn vị** (`reconcile_tables`):
  - nhóm cho kết quả riêng;
  - một phép so ở hai nhóm;
  - khóa một bên hoặc bị lặp cho `INSUFFICIENT_DATA` ở mọi nhóm;
  - bộ không nhóm ra cùng JSON và cùng bảng;
  - mỗi lỗi của AC-7.
- **Tự báo**: một phát hiện cho mỗi mã và mỗi nhóm; nhóm không có `report` thì không báo.
- **Tích hợp**: `run_draft` với bộ có hai nhóm như ví dụ ở §1. Kiểm tra bước sau đọc `{group}_outcome`.
- **vitest**: sửa, thêm, bỏ nhóm trong bản nháp; bỏ phép so thì bỏ khỏi nhóm.
- **e2e**: tạo hai nhóm dùng chung một phép so; bảng đối soát có hai cột kết quả; phễu lọc theo nhóm.
- **Golden**: chưa có kết quả được kế toán duyệt cho trường hợp này. Không được coi là sẵn sàng production trước khi có (AGENTS.md §9.3).

## 4. Task

| Task   | Nội dung                                                                                                                                                               | Phụ thuộc           | Trạng thái  |
| ------ | ---------------------------------------------------------------------------------------------------------------------------------------------------------------------- | ------------------- | ----------- |
| WF-208 | Mô hình `ComparisonGroup`, `Comparison.label`, kiểm tra AC-7, bảng và cột theo nhóm (§3.1) và test đơn vị                                                              | Duyệt CR, Q-29.1    | `IN_REVIEW` |
| WF-209 | Nhóm tự báo (§3.2) và test                                                                                                                                             | WF-208, Q-29.3      | `IN_REVIEW` |
| WF-210 | Hộp cấu hình đối soát: tên phép so, mục “Nhóm phép so”, xem thử (§3.4)                                                                                                 | WF-208              | `IN_REVIEW` |
| WF-211 | Bảng kết quả đọc cột nhóm và tên phép so, lọc theo nhóm: `IN_REVIEW`. Ô chọn cột của tiêu chí chia ngăn Chung / Nhóm / Từng phép so: chờ chủ dự án duyệt bản xem trước | WF-208              | `IN_REVIEW` |
| WF-212 | e2e nhóm phép so: xong. Sửa mẫu `hdct-bc-theo-don.json` thành nhóm: chờ kế toán (Q-29.4)                                                                               | WF-209..211, Q-29.4 | `BLOCKED`   |

## 5. Không làm trong CR này

- Nhóm lồng nhóm, hoặc điều kiện “hoặc” giữa các nhóm. Muốn kết hợp nhiều nhóm thì làm ở bước Kiểm tra phía sau.
- Đổi cách tính `classify`.
- Đổi kết quả của các lần chạy đã lưu.

## 6. Câu hỏi mở (cần chủ dự án trả lời)

- **Q-29.1.** Khi bộ đã có nhóm, cột “Kết quả” chung tính thế nào?
  - **Đề xuất:** giữ như cũ, tính trên mọi phép so, để bộ tiêu chí đang đọc cột này không đổi nghĩa.
  - **Cách khác:** bỏ cột này khi có nhóm.
  - Tính như bình thường và tôi cần trực quan hơn về phần chọn cột ở đoạn đối soát nối với kiểm tra. Làm UI cho tôi xem trước
- **Q-29.2.** Phép so không thuộc nhóm nào có vẫn được tính vào “Kết quả” chung không? Đề xuất: có, theo Q-29.1.ok
- **Q-29.3.** Phép so tự báo riêng mà cũng nằm trong nhóm tự báo: giữ cả hai phát hiện, hay chỉ báo theo nhóm? Đề xuất: giữ cả hai.ok
- **Q-29.4.** Với bộ `hdct_bc_theo_don`, cách chia nhóm đúng nghiệp vụ là gì? Ví dụ “Theo thành tiền” = {`tong_don`}, “Theo tổng tiền hàng sau giảm giá” = {`sau_giam_gia`}. Cần kế toán xác nhận trước khi sửa mẫu ở WF-212.(ví dụ nhóm là check người bán nhân viên thì sẽ đi chung với tiền mặt, chuyển khoản,ví,... thì tùy theo mà chọn xác nhận ghi nợ hay thực thu xét với hdct như thế nào kiểu thế nói chung là gom nhóm phép so lại các mục đích, kết hợp chung để rà soát cho chính xác)

## 7. Quyết định và tối ưu khi làm (11/12/2026)

- Q-29.1: cột “Kết quả” chung tính như cũ, trên mọi phép so. Q-29.2, Q-29.3: theo đề xuất.
- Mã nhóm do app tự đặt (`nhom_1`, `nhom_2`…), người dùng chỉ đặt tên. Mã chỉ cần không trùng giữa các nhóm.
- Đổi mã một phép so thì các nhóm chứa nó đổi theo; xóa phép so thì bỏ nó khỏi các nhóm, nhóm rỗng bị báo, không tự xóa.
- Bảng đối soát mang theo danh sách nhóm (`groups`) và tên phép so (`labels`) để bảng của lần chạy đã lưu tự hiện đúng tên cột. Bộ không có nhóm, không có tên: JSON và bảng như trước.
- Phát hiện của nhóm: mã lý do `GROUP_MISMATCH` / `INSUFFICIENT_DATA`, bằng chứng gồm kết quả của từng phép so trong nhóm; mã quy tắc là mã bộ đối soát như các phát hiện khác của bước (không tạo mã quy tắc mới `RECONCILE_GROUP:`).
- Q-29.4: chủ dự án mô tả nhóm theo mục đích, ví dụ kiểm tra người bán đi cùng tiền mặt / chuyển khoản / ví, chọn Ghi nợ hay Thực thu để so với HDCT tùy trường hợp. Cách chia cụ thể của bộ mẫu chưa được kế toán xác nhận nên mẫu chưa sửa.
