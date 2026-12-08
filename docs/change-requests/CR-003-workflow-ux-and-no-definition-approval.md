# CR-003 — Khai báo cột từ tệp thật, bỏ duyệt định nghĩa, tạo quy trình mới

| Thuộc tính | Giá trị |
|---|---|
| Mã | CR-003 |
| Ngày | 2026-12-06 |
| Người yêu cầu | Chủ dự án, góp ý sau khi dùng thử W7 (06/12/2026) |
| Người phê duyệt | Chủ dự án, **đã chọn** Q-1 … Q-4 ngày 06/12/2026 |
| Trạng thái | `APPROVED` 06/12/2026; triển khai theo W8 (WF-082 … WF-086) |
| Hiện trạng 08/12/2026 | Q-3 ("Dùng bản này") bị thay bởi CR-005 Q-2; WF-085 bị thay bởi WF-095. Phần còn lại vẫn đúng. |
| Sửa đổi | CR-002 §1 mục 4, §2.4, Q-1; ADR-012 §5 (cổng chạy) — xem §4; `audit-workflow-spec.md` WF-FR-008, 011, 012, 014; thêm WF-FR-015 |
| Không thay đổi | `spec.md`, `business-rules.md`, `plan.md`, ADR-001..011, golden fixtures; bộ máy tiêu chí / đối soát (WF-074, WF-076); quy tắc CR-001, RT01 |

## 1. Góp ý (nguyên ý chủ dự án)

1. WF-080, WF-081 **bỏ qua trước**: giao diện workflow chưa tốt.
2. Khai báo cột trong thành phần Tệp Excel: không đọc từ "tệp mẫu"; **chọn tệp Excel rồi app tự lọc và liệt kê tiêu đề từng cột**. Chưa có ô **chọn tất cả**. Kiểu cột nên **tự kiểm tra và gán trước**. Điền đủ rồi bấm lưu thì modal **không đóng** và **không có thông báo** đã lưu.
3. Modal đối soát **không hiện cột** để chọn trong phép so.
4. Tab Quy trình **không có nút tạo quy trình mới**; "Sửa thành bản nháp mới" chỉ sửa trên quy trình có sẵn.
5. **Bỏ duyệt định nghĩa**: người dùng cá nhân tự chịu trách nhiệm cấu hình và tự kiểm tra, không cần bước duyệt.

## 2. Nguyên nhân đã kiểm tra (06/12/2026)

| Góp ý | Nguyên nhân trong mã |
|---|---|
| 3 — đối soát không hiện cột | Danh sách cột của phép so chỉ lấy cột kiểu **Tiền** / **Số lượng** (`amountColumns`, `lib/reconcileSet.ts`). Khi đọc tiêu đề, mọi cột mặc định kiểu **Chữ** (WF-FR-011 "app không đoán"), nên nếu người dùng chưa đổi kiểu thì danh sách rỗng, chỉ còn "Chọn cột". Sửa bằng góp ý 2 (gợi ý kiểu) + báo rõ khi một bên không có cột so được. |
| 2 — lưu không đóng | `SourceSchemaModal` sau khi lưu chỉ hiện dòng "Đã lưu vN" ở cuối modal (dễ bị khuất), không đóng. |
| 2 — "tệp mẫu" | Nút "Đọc tiêu đề từ tệp mẫu…" chỉ dùng được cho tệp có tiêu đề; chế độ theo chữ cột bắt gõ tay chữ cột bằng "Thêm cột". |
| 4 | Chỉ có workflow mẫu cài sẵn; lõi có `save_workflow_draft` cho workflow đã có, chưa có lệnh tạo workflow mới. |

## 3. Quyết định của chủ dự án (06/12/2026)

| # | Câu hỏi | Chọn | Hệ quả |
|---|---|---|---|
| Q-1 | Tệp không có dòng tiêu đề chuẩn thì liệt kê gì? | **Chữ cột + giá trị ví dụ** | App tự dò dòng tiêu đề. Không thấy thì liệt kê A, B, C… tới cột cuối có dữ liệu, kèm tối đa 3 giá trị ví dụ **chỉ hiển thị** trong modal để nhận ra cột: không lưu vào định nghĩa, không ghi log. Sửa WF-FR-008 ("không đọc số liệu") cho riêng việc này. |
| Q-2 | Tự đoán kiểu cột dựa vào đâu? | **Tên cột + số liệu thật** | Gợi ý kiểu theo tên cột **và** kiểm tra tối đa 200 dòng dữ liệu đầu; chỉ gợi ý khi cả hai không mâu thuẫn; không chắc thì để trống và bắt chọn. Ô kiểu ghi nhãn "Gợi ý" tới khi người dùng xác nhận/sửa. Sửa WF-FR-011 ("app không đoán"). |
| Q-3 | Bỏ duyệt định nghĩa thì cấu hình có hiệu lực khi nào? | **Theo phiên bản quy trình** | Bỏ nút "Duyệt định nghĩa…" và hộp duyệt. Lưu trong modal = phiên bản định nghĩa mới, **ghim** vào bản nháp quy trình đang sửa. "Dùng bản này" của quy trình là điểm xác nhận duy nhất; các bản ghim có hiệu lực cùng lúc. |
| Q-4 | Thao tác quản lý quy trình | **Tạo trống, Nhân bản thành quy trình mới, Đổi tên, Lưu trữ (ẩn)** | Thêm WF-FR-015. Không có xóa hẳn (`AGENTS.md` §10). |

Q-1, Q-2 và việc bỏ duyệt là **đề xuất của agent** được chủ dự án chọn; lý do ghi trong §5.

## 4. Thay đổi so với CR-002 / ADR-012

- **CR-002 §1 mục 4, Q-1 và WF-FR-014**: không còn chuyển trạng thái do người dùng bấm. Trạng thái trong kho định nghĩa (`config_definition`, ADR-012 §5) **giữ nguyên** để truy vết; app tự ghi sự kiện:
  - lưu trong modal + qua kiểm tra của lõi → `DRAFT` rồi `VALIDATED`, người làm = người dùng cục bộ;
  - quy trình chứa bản ghim được "Dùng bản này" → bản ghim được ghi `ACTIVE` với lý do "Dùng cùng quy trình {tên} v{N}". `APPROVED` không còn dùng cho định nghĩa người dùng tạo.
- **ADR-012 §5 (cổng chạy)** đổi thành: lần chạy thật chỉ khi **phiên bản quy trình đang dùng** và **mỗi bước ghim đúng một phiên bản định nghĩa đã qua kiểm tra** (`VALIDATED` trở lên). Chạy thật dùng **bản ghim**, không dùng "bản Đang dùng mới nhất" như WF-079. Bản nháp quy trình vẫn chỉ **chạy thử**, không lưu kết quả.
- Một định nghĩa có thể được nhiều quy trình ghim ở các phiên bản khác nhau; vì vậy không còn ràng buộc "một bản ACTIVE cho mỗi khóa định nghĩa" khi xét cổng chạy.
- Lần chạy cũ giữ nguyên phiên bản + SHA-256 đã ghi; chạy lại vẫn dùng đúng các phiên bản đó.
- Kết quả vẫn ghi "Quy tắc do bạn tạo" (CR-002 Q-4): đây là cấu hình cá nhân, **không** phải quy tắc kế toán có kết quả mong đợi được kế toán duyệt (`AGENTS.md` §9.2).

ADR-012 không được sửa trực tiếp; mục này là bản sửa đổi đã duyệt. Khi cập nhật ADR-012 lần tới, chép lại §4 này vào ADR với tham chiếu CR-003.

## 5. Đề xuất của agent: mục đích, vị trí giao diện, tác dụng

| Đề xuất | Giao diện nằm ở đâu | Mục đích | Tác dụng với dự án |
|---|---|---|---|
| Liệt kê cột từ tệp thật (cả tệp không tiêu đề) | Modal **Tệp Excel** (mở từ bước Tệp Excel trên canvas): bước 1 "Chọn tệp Excel", bước 2 bảng cột | Bỏ gõ tay chữ cột / tên cột | Giảm sai khai báo; một luồng cho mọi tệp; bỏ nút "Thêm cột" thủ công (vẫn sửa được chữ cột khi cần) |
| Gợi ý kiểu cột (tên + số liệu) | Cột **Kiểu** trong bảng cột, nhãn "Gợi ý" | Cột tiền/số lượng có kiểu đúng ngay | Sửa gốc lỗi "đối soát không hiện cột"; kiểu vẫn do người dùng xác nhận nên không vi phạm `AGENTS.md` §1.2 |
| Ô "Chọn tất cả" ba trạng thái | Đầu cột **Dùng** của bảng cột | Bật/tắt mọi cột một lần | Nhanh với tệp 40+ cột |
| Lưu → đóng modal + thông báo 3 giây | Mọi modal cấu hình trên canvas (Tệp Excel, Đối soát, Kiểm tra) | Người dùng biết đã lưu | Thống nhất với WF-FR-007 (thông báo thành công tự tắt sau 3 giây); lỗi thì modal giữ nguyên |
| Báo rõ khi một bên không có cột so được | Modal **Đối soát**, chỗ chọn cột của phép so | Không còn danh sách rỗng câm | Có nút "Cột của tệp…" mở thẳng modal Tệp Excel của bên đó |
| Hiệu lực theo phiên bản quy trình | Tab **Quy trình**: bỏ "Duyệt định nghĩa…"; giữ "Dùng bản này" | Một điểm xác nhận | Sửa nháp không làm đổi quy trình đang chạy thật; vẫn truy vết đủ phiên bản |
| Quản lý quy trình | Tab **Quy trình**, cạnh ô chọn quy trình: "Tạo quy trình mới", menu "…" (Nhân bản thành quy trình mới, Đổi tên, Lưu trữ), bộ lọc "Hiện quy trình đã lưu trữ" | Tạo quy trình riêng thay vì sửa mẫu | Người dùng dựng nhiều quy trình độc lập |

## 6. Ảnh hưởng

| Mục | Ảnh hưởng |
|---|---|
| Yêu cầu / AC | Sửa WF-FR-008, 011, 012, 014; thêm WF-FR-015 trong `audit-workflow-spec.md` |
| Quy tắc nghiệp vụ | Không đổi. Gợi ý kiểu chỉ là gợi ý; không có tính toán nào dựa trên kiểu chưa xác nhận |
| Giả định nguồn | App đọc tối đa 200 dòng đầu để gợi ý kiểu và 3 giá trị ví dụ mỗi cột để hiển thị; không lưu, không log |
| Hợp đồng dữ liệu | Migration mới: `workflow_event` (tạo, đổi tên, nhân bản, lưu trữ, hiện lại; chỉ thêm). Không sửa bảng cũ |
| Tương thích | Workflow / định nghĩa / lần chạy cũ không đổi. Bước chưa ghim phiên bản trong workflow cũ: lần chạy thật bị từ chối với mã lỗi, kèm hướng dẫn mở modal và lưu để ghim |
| Bảo mật / riêng tư | Giá trị ví dụ chỉ nằm trong bộ nhớ giao diện; test log không chứa giá trị ô; tên quy trình không ghi vào log |
| Kiểm thử | Test lõi cho dò tiêu đề / gợi ý kiểu (fixture có tiêu đề, không tiêu đề, cột lẫn kiểu); test cổng chạy theo bản ghim; smoke test IPC tạo / nhân bản / đổi tên / lưu trữ; vitest chọn tất cả, đóng modal sau lưu |
| Kế hoạch | W8 trong `audit-workflow-plan.md`; WF-079 bị thay bởi WF-085; WF-080, WF-081 hoãn |
