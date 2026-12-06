# CR-002 — Tệp Excel do người dùng khai báo, đối soát và kiểm tra theo cột

| Thuộc tính | Giá trị |
|---|---|
| Mã | CR-002 |
| Ngày | 2026-12-05 |
| Người yêu cầu | Chủ dự án, trong phiên làm việc 05/12/2026 |
| Người phê duyệt | Chủ dự án, **đã duyệt** 05/12/2026 ("Duyệt, bắt đầu W7") |
| Trạng thái | `APPROVED` 05/12/2026; đã trả lời đủ Q-1 … Q-5; triển khai theo W7 |
| Quyết định kiến trúc | [`ADR-012`](../adr/ADR-012-dynamic-excel-sources-and-criteria.md) (Accepted) |
| Không thay đổi | `spec.md`, `business-rules.md`, `plan.md`, ADR-001..011, golden fixtures hiện có |

## 1. Yêu cầu (nguyên ý chủ dự án)

> Thiết kế dynamic: không còn là báo cáo cuối ngày, hóa đơn chi tiết, hóa đơn trả hàng nữa mà là những file Excel. Ở workflow chỉ cần thêm các component file Excel (bỏ file liên kết vào), sau đó connect đối soát với nhau thì hiện ra bảng đối soát, rồi hiện cấu hình đối soát để tự config. Thêm các component khác như kiểm tra (theo cột, keyword theo cột, vd. chữ SALE), trong đó có các field select option theo tên cột (vd. select option giảm giá: true, giảm giá %: true). Kết quả các tiêu chí độc lập phân loại Full Match / Partial Match / No Match.

Chủ dự án xác nhận thêm:

1. Lược đồ tệp phải đọc được **theo tên cột** và **theo vị trí cột**. Báo cáo cuối ngày không có một dòng tiêu đề chuẩn, đang đọc theo chữ cột B, C, H….
2. **Cấp độ so phải khai báo rõ**: cộng các dòng theo mã rồi mới so, hay so từng dòng. Trường hợp hướng tới là kiểm tra **theo từng hóa đơn** xem có bị giảm giá hai lần hay không.
3. Không tạo sẵn ba loại tệp. Người dùng tự tạo lược đồ, tự nhập mã (BC, HDCT, HDTH…) và tự thêm quy tắc, để đầu ra đồng bộ và người dùng tự hiểu.
4. Quy tắc người dùng tạo phải qua **Nháp → Đã duyệt** rồi mới chạy thật; thay đổi phạm vi cần ADR-012 và change request này.

## 2. Thay đổi đề xuất

### 2.1. Thành phần mới trên canvas

| Thành phần | Việc làm | Cấu hình (trong modal trên canvas) |
|---|---|---|
| **Tệp Excel** (`source.excel`) | Người dùng bỏ tệp vào; app đọc dòng tiêu đề, hoặc dùng chữ cột | Tên, mã ngắn, trang tính, **cách đọc** (theo tên cột / theo vị trí), lọc dòng (vd. mã bắt đầu `HD`, `CHHD`, `TH`), từng cột: tên, **kiểu** (chữ, mã, tiền, số lượng, phần trăm, ngày giờ), bắt buộc, cột nhóm (vd. Mã hóa đơn), cột giá trị của nhóm (vd. Giảm giá hóa đơn) |
| **Đối soát** (`reconcile.tables`) | Nối hai tệp → **bảng đối soát** mỗi mã một dòng | Cột khóa ghép hai bên, **cộng theo mã hay không** cho từng bên, các cặp cột so sánh (± nhiều cột), chênh lệch cho phép (mặc định 0) |
| **Kiểm tra** (`check.criteria`) | Kiểm tra từng dòng hoặc từng nhóm | **Cấp độ** (từng dòng / theo nhóm), danh sách tiêu chí chọn từ **cột của tệp** + phép thử (có từ khóa, có giá trị, trống, bằng, trong danh sách, lớn/nhỏ hơn, bắt đầu bằng), cách kết hợp (biểu thức VÀ/HOẶC/KHÔNG, hoặc phân loại Full/Partial/No), mức độ cho từng kết quả, câu thông báo trung tính |

Danh mục node vẫn **đóng** (ADR-011): chỉ thêm ba loại node chung. Người dùng cấu hình được nhưng không thêm được loại node mới hay viết công thức tự do.

### 2.2. Phân loại kết quả

| Kết quả | Điều kiện |
|---|---|
| Full Match | Mọi tiêu chí / phép so đều thỏa |
| Partial Match | Có tiêu chí thỏa, có tiêu chí không thỏa, không có tiêu chí "chưa biết" |
| No Match | Không tiêu chí nào thỏa |
| **Không đủ dữ liệu** | Có ít nhất một tiêu chí "chưa biết" (ô trống, sai kiểu, thiếu bên) |

So với bảng đề xuất ban đầu, có thêm dòng **"Không đủ dữ liệu"**: ô trống hoặc sai kiểu không được coi là "không thỏa" (`AGENTS.md` §1.2, §4). "Partial Match" không tự động là lỗi; mức độ do người tạo đặt và được duyệt cùng định nghĩa.

### 2.3. Ví dụ cấu hình (minh họa, không tạo sẵn)

- **SALE không giảm giá dòng**, cấp độ từng dòng: tiêu chí 1 "Tên hàng" có từ khóa `SALE`; tiêu chí 2 "Giảm giá" có giá trị; tiêu chí 3 "Giảm giá %" có giá trị. Biểu thức: `1 VÀ (2 HOẶC 3)`.
- **Hóa đơn giảm giá hai lần**, cấp độ theo nhóm "Mã hóa đơn": tiêu chí 1 *có dòng nào* "Giảm giá" có giá trị; tiêu chí 2 *có dòng nào* "Giảm giá %" có giá trị; tiêu chí 3 "Giảm giá hóa đơn" (giá trị của nhóm) có giá trị. Biểu thức: `(1 HOẶC 2) VÀ 3`.
- **Hóa đơn ↔ báo cáo**: khóa "Mã hóa đơn" ↔ cột B; báo cáo **cộng theo mã** (một hóa đơn nằm ở nhiều mục phương thức thanh toán); so "Tổng tiền hàng" ↔ "Tổng tiền hàng"…

### 2.4. Lưu trữ và vòng đời

- Định nghĩa (lược đồ tệp, cấu hình đối soát, bộ tiêu chí) lưu dạng JSON đã kiểm tra, **có phiên bản, chỉ thêm không sửa**, kèm SHA-256 (ADR-012 §5).
- Trạng thái: Nháp → Đã kiểm tra → **Đã duyệt** → Đang dùng → Ngừng dùng / Lưu trữ / Từ chối, ghi người làm, lý do, thời điểm.
- Lần chạy thật chỉ dùng phiên bản **Đang dùng**. Bản nháp chỉ chạy ở chế độ **chạy thử**: kết quả không lưu thành kết quả đối soát.
- Kết quả lưu theo từng dòng / nhóm, từng tiêu chí, truy vết tới tệp, trang, dòng.

### 2.5. Phần giữ nguyên

- Bộ quy tắc CR-001 (DG06, DG01, BC01–BC05), RT01, quy trình mẫu "Đối soát ngày", ba trình đọc tệp hiện có và test của chúng **chạy như cũ**.
- Việc bỏ chúng hoặc bỏ ba tab cũ (WF-049) là quyết định riêng, sau khi thành phần mới được dùng thật.

## 3. Ảnh hưởng

| Mục | Ảnh hưởng |
|---|---|
| Yêu cầu / AC | Thêm WF-FR-011 (tệp Excel do người dùng khai báo), WF-FR-012 (đối soát hai bảng), WF-FR-013 (kiểm tra theo tiêu chí), WF-FR-014 (vòng đời duyệt định nghĩa) vào `audit-workflow-spec.md` **khi CR được duyệt** |
| Quy tắc nghiệp vụ | Không đổi quy tắc đã có. Quy tắc người dùng tạo là cấu hình, cần duyệt; app không tự tạo quy tắc kế toán |
| Giả định nguồn | Bỏ giả định "chỉ ba loại tệp cố định" cho thành phần mới; ba loại cũ giữ nguyên |
| Hợp đồng dữ liệu | Thêm bảng định nghĩa chung `config_definition`, sự kiện trạng thái, kết quả theo tiêu chí (migration mới) |
| Tương thích | Workflow đã lưu, profile mapping, lần chạy cũ không đổi; danh mục node thêm 3 loại |
| Bảo mật / riêng tư | Không công thức, không mã, không truy cập mạng/tệp từ định nghĩa; từ khóa và tên cột không ghi vào log; giới hạn kích thước định nghĩa (ADR-012 §6) |
| Kiểm thử | Property test cho cộng theo nhóm, ô trống, phân loại; fixture cho từng phép thử; test hồi quy CR-001 giữ nguyên; quy tắc người dùng tạo không bắt buộc tệp mẫu kèm kết quả mong đợi (Q-4), sau này có thể thêm xem trước kết quả |
| Kế hoạch | Giai đoạn W7, task WF-070 … WF-080 trong `audit-workflow-plan.md` |

## 4. Quyết định của chủ dự án

Trả lời ngày 05/12/2026:

| # | Câu hỏi | Trả lời | Hệ quả |
|---|---|---|---|
| Q-1 | Ai bấm "Duyệt" khi chưa có tài khoản? | **Người dùng tự duyệt**: đây là đối soát cá nhân, người dùng tự kiểm tra | Người dùng máy này chuyển Nháp → Đã duyệt → Đang dùng. Người duyệt được ghi là người dùng cục bộ, kèm lý do (không bắt buộc) và thời điểm. Khi có tài khoản (ADR-010) thì xét lại |
| Q-2 | Làm sẵn cách đọc "Báo cáo cuối ngày KiotViet" trong lõi? | Chủ dự án nhắc lại đề xuất, không phản đối → **làm sẵn** (ghi là chấp nhận đề xuất; sửa nếu hiểu sai) | Thêm cách đọc `KIOTVIET_DAILY_REPORT` bên cạnh "theo tên cột" và "theo vị trí cột": gộp dòng xuống hàng, giữ tách dòng chứng từ / dòng tổng / mục phương thức thanh toán, dùng lại trình đọc đã kiểm chứng |
| Q-3 | Thành phần Kiểm tra có đọc bảng đối soát không? | **Có, chỉ đọc** (sau khi giải thích bằng ví dụ ở mục 4.1) | Thành phần Kiểm tra nhận đầu vào là tệp **hoặc** bảng đối soát; lọc và xếp mức độ theo cột của bảng (chênh lệch, có ở bên nào, mã…); không sửa bảng đối soát |
| Q-4 | Bắt buộc tệp mẫu + kết quả mong đợi khi duyệt? | **Chưa cần**: khi chạy người dùng tự kiểm tra. Ghi lại để sau này làm **xem trước kết quả** | Không bắt buộc. Ghi chú: quy tắc người dùng tạo là cấu hình đối soát cá nhân, **không** được coi là quy tắc kế toán đã có kết quả mong đợi được kế toán duyệt (`AGENTS.md` §9.2); giao diện ghi rõ "Quy tắc do bạn tạo" trên kết quả |
| Q-5 | Gợi ý sẵn mức độ hay để trống? | **Có gợi ý**, bật/tắt bằng công tắc "Gợi ý mức độ" | Công tắc tắt: các ô mức độ để trống, người dùng tự chọn. Bật: điền gợi ý (ADR-012 §4.1), người dùng sửa được; mức độ lưu là lựa chọn của người dùng, không phải mặc định ngầm |

Đã trả lời đủ Q-1 … Q-5. Chủ dự án duyệt CR-002 / ADR-012 ngày 05/12/2026.

### 4.1. Giải thích lại Q-3

Thành phần **Đối soát** tạo ra một **bảng đối soát**, mỗi mã một dòng. Ví dụ hóa đơn chi tiết (HDCT) ↔ báo cáo (BC):

| Mã | Có ở | Tổng tiền hàng HDCT | Tổng tiền hàng BC | Chênh lệch | Kết quả |
|---|---|---|---|---|---|
| HD1 | Cả hai | 500.000 | 500.000 | 0 | Full Match |
| HD2 | Cả hai | 300.000 | 280.000 | 20.000 | No Match |
| HD3 | Chỉ HDCT | 150.000 | — | — | Không đủ dữ liệu |

Câu hỏi Q-3: có cho nối **tiếp** bảng này vào một thành phần **Kiểm tra** để lọc thêm theo cột của chính bảng đối soát không? Ví dụ:

- "Chênh lệch lớn hơn 50.000" → Lỗi; nhỏ hơn → Cảnh báo;
- "Chỉ có ở một bên" **và** "Mã bắt đầu bằng HD" → Lỗi; mã `CHHD`/`TH` chỉ có ở BC → Thông tin.

Nếu **không**: kết quả của bảng đối soát dùng thẳng như trên, phân loại Full/Partial/No là hết. Nếu **có**: thêm được bước lọc và xếp mức độ như hai ví dụ. Đề xuất: **có**, chỉ đọc (không sửa bảng đối soát).
