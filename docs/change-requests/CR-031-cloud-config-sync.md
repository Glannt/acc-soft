# CR-031 — Lưu cấu hình acc-soft lên cloud (D1) và đồng bộ về máy khác

| Thuộc tính      | Giá trị |
| --------------- | ------- |
| Mã              | CR-031 |
| Ngày            | 2026-12-14 |
| Người yêu cầu   | Chủ dự án |
| Người phê duyệt | Chủ dự án — chưa duyệt |
| Trạng thái      | `PROPOSED` — owner đã chọn phạm vi và cách đồng bộ (14/12/2026); còn câu hỏi ở §4 |
| Sửa đổi         | CR-020 §1 mục 5 ("Worker chỉ giữ tài khoản, quyền, nhật ký quản trị") và Q-20.16 (dữ liệu chung theo máy): thêm **cấu hình** acc-soft; `portal-worker` thêm migration `0002` và endpoint đồng bộ; acc-soft thêm nút lưu/tải |
| Không thay đổi  | Dữ liệu workbook, hóa đơn, thanh toán, kết quả rà soát **không rời máy**; ngữ nghĩa đối soát, tiền, golden fixtures |

## 1. Yêu cầu (lời owner, 14/12/2026, tóm tắt)

- Nháp và lưu phiên bản mới vẫn ở máy (SQLite local) như hiện nay.
- Có nút **"Lưu lên cloud"** và **"Đồng bộ từ cloud"**; vào tài khoản ở máy mới thì kéo được cấu hình về.
- Lưu trên D1 của `portal-worker` (database `portal-kit`), gắn với tài khoản.

## 2. Owner đã chọn (14/12/2026)

| Câu hỏi | Lựa chọn |
| ------- | -------- |
| Dữ liệu đưa lên cloud | **Chỉ cấu hình**: workflow, các phiên bản đã lưu, mapping profile, định nghĩa cấu hình. Không có dữ liệu khách hàng, số liệu hóa đơn, kết quả chạy |
| Cách đồng bộ | **Nút thủ công** lưu lên / tải về; không tự động |
| Thứ tự | Deploy Worker hiện tại trước (đã deploy 14/12/2026); bảng đồng bộ thêm ở migration sau khi CR này được duyệt |

## 3. Hướng thiết kế đề xuất (chưa duyệt)

- D1 thêm bảng lưu **gói cấu hình** theo tài khoản (hoặc theo nhóm, xem Q-31.2): mã sản phẩm, loại (workflow version, mapping profile, config definition), id gốc, số phiên bản, nội dung JSON, hash SHA-256, người lưu, thời điểm. Chỉ thêm dòng, không ghi đè; mỗi lần lưu ghi `audit`.
- Worker: `POST /v1/sync/acc-soft/push`, `GET /v1/sync/acc-soft/pull`, xác thực bằng vé như admin API; quyền mới `acc-soft:config.sync` (tên chưa quyết).
- acc-soft: chỉ đẩy phiên bản đã lưu (không đẩy nháp); tải về thành phiên bản mới ở máy, không ghi đè phiên bản local; trạng thái duyệt/kích hoạt rule không đồng bộ (AGENTS §5: rule chỉ chạy khi đã duyệt ở máy đó — chưa quyết).
- Giới hạn D1 Free: 100.000 dòng ghi/ngày, 500 MB/database, thân request Worker hiện ≤ 16 KiB (gói cấu hình lớn hơn cần nâng giới hạn riêng cho endpoint này).

## 4. Câu hỏi còn mở

| Mã | Câu hỏi |
| -- | ------- |
| Q-31.1 | "Cấu hình" có chứa dữ liệu kinh doanh không? Mapping profile, bộ từ khóa bán hàng, tiêu chí có thể chứa tên nhân viên/khách hàng hoặc tên cột thật. Cần rà từng bảng trước khi duyệt (AGENTS §6.3) |
| Q-31.2 | Cấu hình thuộc **một tài khoản** hay dùng chung cho **cả nhóm/cửa hàng** (nhiều tài khoản cùng thấy)? |
| Q-31.3 | Khi tải về mà máy đã có phiên bản cùng workflow: giữ cả hai (khuyên dùng) hay hỏi người dùng chọn? |
| Q-31.4 | Phiên bản đã duyệt/kích hoạt ở máy A tải về máy B có tự ở trạng thái đã duyệt không, hay phải duyệt lại? |
| Q-31.5 | Ai được lưu lên / tải về (quyền nào), có cần admin xem được cấu hình của người khác không? |
| Q-31.6 | Thời gian giữ bản trên cloud và cách xóa (xóa tài khoản không có trong Worker hiện tại) |

## 5. Task (sau khi duyệt)

- PK-W4: migration `0002`, endpoint push/pull, giới hạn kích thước, audit, test.
- LIC-009: acc-soft xuất/nhập gói cấu hình (JSON có version, hash), nút lưu/tải, xử lý trùng.
