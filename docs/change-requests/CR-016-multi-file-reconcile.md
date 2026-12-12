# CR-016 — Đối soát nhiều tệp theo cột chỉ định; một Tệp Excel đọc nhiều tệp

| Thuộc tính     | Giá trị |
| -------------- | ------- |
| Ngày           | 09/12/2026 |
| Người yêu cầu  | Chủ dự án |
| Hiện trạng     | Tách 09/12/2026 (CR-018): tệp nhiều ngày (khóa Ngày + Mã, §1, §2.1) và hiệu năng (§2.3, WF-146) thuộc MVP; N tệp / thư mục / 2…8 cổng (WF-141…145) **khác hướng đi**, xem [off-direction](off-direction/README.md) |
| Trạng thái     | `PROPOSED` 09/12/2026 → W19 (WF-140…146) |
| Thay thế       | Giới hạn "đúng hai cổng `left` / `right`" của `reconcile.tables` (CR-002, CR-004) |
| Không thay đổi | Cấu hình đối soát hai tệp đã lưu (đọc và băm như cũ); bộ tiêu chí (CR-014); lần chạy đã lưu; CR-013 (theo dõi thư mục) vẫn khác hướng đi |

## 1. Yêu cầu

Chủ dự án (09/12/2026):

- Đối soát **nhiều tệp** theo cột chỉ định. Mỗi tệp đã khai báo cột ở thành phần Tệp Excel; đối soát là **ghép (matching) các tệp theo cột khóa** đã khai báo, không hỏi lại cách so.
- Thường mỗi mã một dòng, nhưng sẽ có tệp lớn chứa **nhiều ngày, cả tháng, cả năm**, hoặc chia nhỏ **nhiều tệp trong một thư mục**.
- Mã thiếu ở tệp nào thì **ô của tệp đó để trống**.
- **Không có ngưỡng chênh lệch trong đối soát.** Kiểm tra đạt / không đạt là việc của bước **Kiểm tra** (bộ tiêu chí) đọc bảng đối soát.

## 2. Làm gì

### 2.1. `reconcile.tables` nhận 2…N tệp

- Cổng vào thành **một cổng nhiều cạnh** `sources` (2 ≤ N ≤ 8; shortcut: giới hạn 8 cho giao diện bảng, nâng khi có nhu cầu). Sơ đồ cũ có `left` / `right` đọc thành `sources[0]`, `sources[1]`; validator vẫn nhận sơ đồ cũ.
- Mỗi tệp chọn **cột khóa của chính nó** từ cột đã khai báo; số cột khóa của mọi tệp bằng nhau, ghép theo thứ tự (khóa ghép nhiều cột đã có: `keys: Vec<KeyPair>` → tổng quát thành mỗi tệp một danh sách). Tệp nhiều ngày thì khóa là **Ngày + Mã**.
- Mỗi tệp chọn cách đọc như hiện có: theo dòng hay cộng theo mã (`Aggregation`, `TableGrain`).
- **Ghép đầy đủ** (full outer join) trên khóa: bảng ra mỗi khóa một dòng; mỗi tệp đóng góp các cột đã chọn, đặt tên `{tệp}.{cột}`; khóa không có ở tệp nào thì ô của tệp đó **trống** (giá trị "không có", không phải 0) và cột `có_ở_{tệp}` = Có / Không.
- Phép so (`comparisons`) giữ nguyên ý nghĩa, nhưng mỗi phép so chỉ ra **hai cột thuộc hai tệp bất kỳ** trong N; vẫn ra `_left / _right / _diff`. Không thêm ngưỡng.
- Báo khóa chỉ có ở một phần các tệp (`missing`) tổng quát thành "thiếu ở tệp X", mức độ người dùng chọn như WF-104.
- Nguồn từng ô giữ tệp / sheet / dòng (AGENTS.md §6.2).

### 2.2. Tệp Excel đọc nhiều tệp cùng khai báo cột

- Khi chạy, thành phần Tệp Excel nhận **một hoặc nhiều tệp** (chọn nhiều tệp, hoặc chọn một thư mục một lần — chỉ đọc các tệp đang có, **không theo dõi thư mục**, nên không đụng CR-013).
- Các tệp nối dòng thành một bảng; mỗi dòng giữ tên tệp + SHA-256 + sheet + dòng. Tệp nào lệch khai báo cột → lỗi chặn kèm tên tệp. Cùng SHA-256 chọn hai lần → lỗi chặn (DATA-011).
- Lần chạy ghi đủ danh sách tệp và SHA-256.

### 2.3. Khối lượng lớn

- Ghép bằng bảng băm theo khóa, một lượt mỗi tệp (O(tổng số dòng)); không so từng cặp dòng.
- Bảng kết quả đã ảo hóa (WF-120). Lưu kết quả theo lô trong một giao dịch SQLite.
- Mục tiêu đo: 3 tệp × 500 000 dòng trên máy văn phòng; ghi số đo vào PROD-004.

## 3. Câu hỏi cần chốt

Không còn câu hỏi nghiệp vụ (chủ dự án trả lời 09/12/2026, §1). Chỗ agent tự đề xuất, đổi được khi duyệt: N tối đa 8; tên cột `{tệp}.{cột}`.

## 4. Task

| ID | Việc | Nghiệm thu |
| --- | --- | --- |
| WF-140 | Lõi `audit-core`: `ReconcileSet` N tệp (khóa mỗi tệp, phép so chọn hai tệp, thiếu ở tệp X); đọc cấu hình hai tệp cũ không đổi băm | Test: 3 tệp ghép đủ, ô trống đúng chỗ thiếu, khóa Ngày+Mã nhiều ngày, cấu hình cũ cho kết quả y hệt |
| WF-141 | `workflow-engine`: cổng `sources` nhiều cạnh, validator 2…8, đọc sơ đồ cũ `left/right` | Test: 1 cạnh / 9 cạnh bị từ chối kèm vị trí; sơ đồ cũ hợp lệ |
| WF-142 | `source.excel` nhận nhiều tệp khi chạy, nối dòng, nguồn từng dòng, lệch cột → lỗi kèm tên tệp | Test Rust + smoke IPC chọn 3 tệp |
| WF-143 | Hộp Chạy: chọn nhiều tệp / chọn thư mục cho từng Tệp Excel (quyền dialog chỉ đọc) | e2e |
| WF-144 | Hộp Đối soát: danh sách tệp đã nối, mỗi tệp chọn cột khóa + cách đọc; phép so chọn tệp + cột hai vế; xem trước | e2e dựng đối soát 3 tệp |
| WF-145 | Bảng kết quả N tệp + bộ tiêu chí đọc được cột `{tệp}.{cột}`, `có_ở_{tệp}` | e2e: Kiểm tra "có ở BC mà không có ở HDCT" bằng CR-014 |
| WF-146 | Đo hiệu năng §2.3, tài liệu thử tay `manual-test-WF-140.md` | Số đo ghi vào tài liệu |

Thứ tự: 140 → 141 → 142 → (143, 144) → 145 → 146.

Khoảng trống liên quan: G-2 (chưa có golden data kế toán duyệt).
