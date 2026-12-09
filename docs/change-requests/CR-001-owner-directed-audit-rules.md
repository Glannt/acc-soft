# CR-001 — Kích hoạt bộ quy tắc đối soát theo chỉ thị chủ dự án

| Thuộc tính | Giá trị |
|---|---|
| Mã | CR-001 |
| Ngày | 2026-12-04 |
| Người yêu cầu / phê duyệt | Chủ dự án (Glannt), chỉ thị trực tiếp trong phiên làm việc 04/12/2026 |
| Phiên bản định nghĩa | `CR-001/1` (lưu ở `audit_run.rule_policy_version` và `evidence_json.policy_version`) |
| Trạng thái quy tắc | `ACTIVE` theo chỉ thị chủ dự án; chờ kế toán xác nhận lại trong DISC-008/009/011 |
| Hiện trạng 08/12/2026 | **Không còn chạy trong app** từ CR-005 Q-1 (gỡ bước `rule.bc_reconcile`); code lõi còn để đọc lại lần chạy cũ. Thay bằng đối soát người dùng khai báo (CR-002, CR-004). Câu hỏi DG02 và xác nhận kế toán (G-2) vẫn mở nếu muốn dùng lại. |
| Không thay đổi | `spec.md`, `business-rules.md`, `plan.md` (đề xuất cập nhật ở mục 5) |

## 1. Chỉ thị

> Check bill báo cáo cuối ngày với hóa đơn chi tiết trong ngày đó, lọc ra và hiển thị ở dòng mấy, mã đơn hàng nào; tên sản phẩm có chữ SALE thì không giảm giá sản phẩm đó nữa; từng đơn có giảm giá từng sản phẩm thì không giảm ở tổng hóa đơn nữa — có 1 trong 2 hoặc không giảm ở đâu hết, bắt buộc không được có cả 2 trên cùng 1 bill.

Chủ dự án yêu cầu triển khai ngay, chưa chờ DISC-003..013.

## 2. Phạm vi dữ liệu

- Một **ngày bán** (`YYYY-MM-DD`, giờ Việt Nam UTC+7).
- Lô `COMPLETED` mới nhất của mỗi loại tệp có kỳ bao trùm ngày đó: chi tiết hóa đơn (`HOA DON NGAY d.m.yy`) và báo cáo cuối ngày (`BAO CAO CUOI NGAY d.m.yy`).
- Mọi hóa đơn trong tệp chi tiết, mọi trạng thái (`Hoàn thành`, `Đang xử lý`…); trạng thái được ghi vào bằng chứng, chưa dùng để loại trừ.
- Báo cáo cuối ngày: chỉ các dòng chứng từ (`HD…`, `CHHD…`, `TH…`); dòng tổng và dòng phương thức thanh toán không tham gia.

## 3. Quy tắc

| Mã | Mức | Điều kiện | Vị trí hiển thị |
|---|---|---|---|
| **DG06** | Lỗi | Dòng hàng có tên chứa từ `SALE` và có giảm giá dòng (`Giảm giá` ≠ 0 hoặc `Giảm giá %` ≠ 0) | Mã hóa đơn, dòng chi tiết, tên sản phẩm, chữ khớp |
| **DG01** | Lỗi | Một hóa đơn có ít nhất một dòng giảm giá **và** `Giảm giá hóa đơn` ≠ 0 | Mã hóa đơn, dòng đầu hóa đơn + các dòng giảm giá |
| **BC01** | Lỗi | Mã hóa đơn chỉ có ở một trong hai tệp | Mã, dòng ở tệp có mã |
| BC01 | Thông tin | Chứng từ trả hàng (`CHHD…`, `TH…`) chỉ có ở báo cáo cuối ngày (tệp chi tiết hóa đơn không chứa trả hàng) | Mã, dòng báo cáo |
| **BC02** | Lỗi | `Tổng tiền hàng` (báo cáo) ≠ `Tổng tiền hàng` (chi tiết) | Mã, dòng hai tệp, giá trị, chênh lệch |
| **BC03** | Lỗi | −`Giảm giá` (báo cáo in số âm) ≠ `Giảm giá hóa đơn` (chi tiết) | như trên |
| **BC04** | Lỗi | `Doanh thu` + `Thu khác` (báo cáo) ≠ `Khách cần trả` (chi tiết) | như trên |
| **BC05** | Lỗi | `Thực thu` (báo cáo) ≠ `Khách đã trả` (chi tiết) | như trên |
| BC02–BC05 | Thông tin | Một bên trống: "Không đủ dữ liệu", không coi ô trống là 0 | như trên |
| SOURCE_MISSING | Thông tin | Chưa nhập báo cáo cuối ngày: chỉ chạy DG01, DG06 | — |

Quy ước số tiền: VND nguyên; `expected` = giá trị báo cáo cuối ngày, `actual` = giá trị chi tiết hóa đơn, `difference = actual − expected`.

### 3.1. Nhận diện SALE (DG06)

Theo hướng dẫn DG04 của `business-rules.md`: không phân biệt hoa/thường, khớp cả từ. Chữ cái hoặc chữ số ngay trước/sau làm mất khớp: `SALEM`, `WHOLESALE`, `SALES` **không** khớp; `…)SALE`, `SALE-OFF`, `(Sale)` khớp. Chữ khớp, từ khóa và chính sách khớp được lưu trong bằng chứng.

### 3.2. Hóa đơn thanh toán nhiều phương thức

Báo cáo cuối ngày liệt kê một hóa đơn ở mỗi mục phương thức thanh toán (ví dụ `HD300293`: TM dòng 127, Ví dòng 288). Số tiền được **cộng theo mã hóa đơn** trước khi so (AC-BC-003: không cộng trùng). Trên tệp 3.12.26, sau khi cộng, 301/301 hóa đơn khớp cả bốn chỉ tiêu.

## 4. Kết quả trên dữ liệu thật 3.12.26

- 301 hóa đơn, 658 dòng hàng; 103 dòng có SALE, 0 dòng SALE bị giảm giá dòng.
- 0 hóa đơn giảm cả dòng lẫn tổng (13 chỉ giảm dòng, 15 chỉ giảm tổng).
- 0 lỗi BC; 8 chứng từ trả hàng được liệt kê ở mức thông tin: `CHHD299974`, `CHHD300181`, `CHHD300219`, `CHHD300223`, `TH008606`–`TH008609`.

## 5. Khác biệt với tài liệu hiện có (cần cập nhật khi duyệt spec)

- `spec.md` §8.5 **DG03** ("Sản phẩm SALE không có giảm giá dòng") có ý nghĩa **ngược** với chỉ thị này. CR-001 không dùng DG03 mà thêm **DG06**. Đề xuất: sửa hoặc loại DG03 khi cập nhật spec.
- `spec.md` DG01 trùng nghĩa với chỉ thị; dùng nguyên mã.
- `spec.md` DG02 (SALE có giảm giá hóa đơn) **chưa** kích hoạt: chỉ thị không yêu cầu. Câu hỏi mở: hóa đơn có sản phẩm SALE có được giảm ở tổng hóa đơn không?
- BC01 ở `business-rules.md` là đối chiếu số lượng; CR-001 đối chiếu theo từng mã hóa đơn (có khóa ổn định là mã hóa đơn).
- BC06–BC09 chưa kích hoạt.

## 6. Thay đổi kỹ thuật

- Crate `crates/audit-core`: `rules` (hàm thuần, không truy cập CSDL), `repository` (đọc theo ngày, lưu `audit_run` + `audit_finding`).
- Migration `0002_audit_run_business_day`: `audit_run.business_date`, `daily_batch_id`, `rule_policy_version`.
- Desktop: command `list_business_days`, `run_audit`; tab "04 Đối soát".
