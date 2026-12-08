# CR-009 — Lưu thường không tạo phiên bản; màn xem lần chạy riêng; hướng dẫn mở bảng mẫu mã nhân viên

| Thuộc tính | Giá trị |
|---|---|
| Mã | CR-009 |
| Ngày | 2026-12-07 |
| Người yêu cầu | Chủ dự án (kết quả kiểm thử tay CR-007 M4 và góp ý màn xem lần chạy, 07/12/2026) |
| Trạng thái | Phần B `APPROVED` 07/12/2026 ("sửa UI trước") → WF-107 `IN_REVIEW`. Phần A: hoãn, bàn sau (chủ dự án 07/12/2026). Phần C: chờ phần A |
| Hiện trạng 08/12/2026 | Phần B xong (WF-107). Phần A (WF-106) còn chờ chọn A1 / A2 / A3. Phần C bị thay bởi WF-112 rồi WF-128. |
| Không thay đổi | `spec.md`, `business-rules.md`, `plan.md`, ADR, golden fixtures |

## 1. Góp ý (tóm tắt)

1. CR-007 M4 "Đạt", kèm ghi chú: *bấm lưu không nên tạo bản mới, chỉ lưu thông thường, không tạo version mới.*
2. Chạy xong rồi vào xem thì không có nút thoát / quay lại. Trang xem lần chạy không nên có hàng công cụ (Quy trình mới…). Chỉ cần tên quy trình, phiên bản, sơ đồ và các bảng đối soát / so sánh.
3. WF-105: chưa rõ cơ chế là dynamic hay đặt cứng. Trong `manual-test-WF-105.md` không tìm được chỗ mở bảng mẫu. Chủ dự án sẽ kiểm thử tay WF-105 sau khi sửa xong phần 1–2.

## 2. Phần A — Lưu thường (WF-106, `BLOCKED`)

### 2.1. Hiện trạng

- Trình sửa quy trình có hai nút:
  - **Lưu nháp**: ghi vào `workflow_draft`, sửa / xóa được, không lần chạy nào đọc.
  - **Lưu thành phiên bản**: thêm một dòng `workflow_version` mới.
- `workflow_version` chỉ được thêm, không được sửa hay xóa. Ràng buộc này do trigger của migration 0006 bảo đảm. Lần chạy ghi lại số phiên bản đã dùng; "Chạy lại" dựa vào đó để cho đúng kết quả cũ (`AGENTS.md` §4.14: tính toán phải tái lập được từ phiên bản cấu hình).
- Các modal cấu hình (Tệp Excel, Đối soát, Kiểm tra) cũng chỉ có "Lưu phiên bản mới" (`config_definition` chỉ thêm).

### 2.2. Ràng buộc

Không thể "lưu đè" lên một phiên bản **đã có lần chạy**. Nếu làm vậy, lần chạy cũ sẽ trỏ tới một sơ đồ đã đổi, và "Chạy lại" không còn cho đúng kết quả cũ.

### 2.3. Phương án — chủ dự án chọn một

| | Phương án | Người dùng thấy | Đổi CSDL | Rủi ro |
|---|---|---|---|---|
| **A1 (đề xuất)** | Nút chính trong trình sửa là **Lưu**: ghi vào bản đang sửa (dùng bảng `workflow_draft` có sẵn) và không tạo phiên bản. Phiên bản chỉ được tạo khi người dùng bấm **Tạo phiên bản mới**, hoặc khi **Chạy** phiên bản đang có bản sửa chưa chốt. Khi đó app hỏi: "Chốt bản đang sửa thành vN+1 rồi chạy?" | Lưu bao nhiêu lần cũng không sinh v2, v3…; chỉ có phiên bản mới khi thật sự chạy hoặc chủ động tạo | Không | Thấp. Lần chạy luôn dùng phiên bản đã chốt |
| A2 | **Lưu** ghi đè chính vN **khi vN chưa có lần chạy nào**. vN đã có lần chạy thì Lưu tự tạo vN+1 (như hiện nay) | Phần lớn lần lưu không sinh phiên bản | Có: migration mới nới trigger 0006 cho phiên bản chưa có lần chạy. Phải ghi lại thời điểm sửa để biết vN đã đổi | Trung bình. Đổi một bảo đảm có từ 0006; cần chủ dự án duyệt riêng |
| A3 | Giữ như hiện nay, chỉ đổi tên nút: "Lưu nháp" → **Lưu**, "Lưu thành phiên bản" → **Chốt phiên bản** | Như A1 nhưng không tự chốt khi Chạy: Chạy dùng bản đã chốt, bản đang sửa bị bỏ qua | Không | Thấp, nhưng dễ nhầm "đã lưu mà chạy không thấy thay đổi" |

Áp dụng cho cả ba modal cấu hình? Đề xuất **có**, theo cùng phương án đã chọn. Nếu cũng theo A1, bộ cấu hình cần bản nháp riêng, tức một migration mới thêm bảng `config_draft` (giống 0011).

## 3. Phần B — Màn xem lần chạy (WF-107)

Khi đang xem một lần chạy (sau "Chạy… → Mở lần chạy", hoặc chọn trong "Lần chạy"):

| Hiện | Ẩn |
|---|---|
| Nút **← Quay lại sơ đồ** ở đầu trang (phím Esc cũng quay lại) | Hàng công cụ: chọn Quy trình / Phiên bản, Sửa, Tạo phiên bản mới, Quy trình mới ▾ |
| Tên quy trình · vN · ngày bán · trạng thái lần chạy (chỉ đọc) | "Chạy vN…", "So sánh với" |
| Sơ đồ có đánh dấu kết quả từng bước | |
| Ngay dưới sơ đồ: các bảng đối soát / so sánh / kết quả của lần chạy (bấm bước → cuộn tới bảng: chưa làm trong WF-107; bấm bước mở ngăn chi tiết như cũ) | |
| "Chạy lại" và "Lần chạy" khác (đổi qua lại giữa các lần chạy không cần quay lại) | |

- Quay lại thì về đúng quy trình và phiên bản đang xem trước đó.
- Không đổi lõi, IPC hay CSDL; chỉ sửa `WorkflowTab.tsx` và CSS.

## 4. Phần C — Tài liệu WF-105 (WF-108)

- Viết lại bước M1 của `manual-test-WF-105.md` với đường đi bấm cụ thể: Quy trình → chọn quy trình → **Sửa** → bấm bước **Kiểm tra** trên sơ đồ → **Bộ tiêu chí…** → mục **Cách kiểm tra** → **Kiểm tra theo mã nhân viên**. Đường đi khác: menu Người dùng cục bộ → Cài đặt → Bộ tiêu chí kiểm tra.
- Thêm phần "Cơ chế" (cái gì người dùng tự chọn, cái gì cố định) theo §4.4 CR-008.
- Nếu phần A đổi tên nút thì sửa M2 / M6 cho khớp ("Lưu phiên bản mới").

## 5. Task

| Task | Nội dung | Phụ thuộc | Tiêu chí xong |
|---|---|---|---|
| WF-106 | Phần A theo phương án được chọn ở §2.3 | Chủ dự án chọn A1 / A2 / A3 | Playwright: Lưu nhiều lần không thêm phiên bản; theo A1: Chạy khi có bản sửa → hỏi chốt → chạy vN+1. Test lõi: lần chạy cũ + Chạy lại không đổi. Cập nhật `manual-test-CR-007.md` M4 |
| WF-107 | Phần B: màn xem lần chạy | — | Playwright: mở lần chạy → hàng công cụ ẩn, có tên / phiên bản / sơ đồ / bảng; "← Quay lại sơ đồ" và Esc về đúng phiên bản. Kiểm thử tay trên app desktop với lần chạy thật |
| WF-108 | Phần C: tài liệu WF-105 | WF-106 (nếu đổi tên nút) | `manual-test-WF-105.md` có đường đi bấm và phần cơ chế; chủ dự án mở được bảng mẫu theo hướng dẫn |

Thứ tự làm: WF-107 (không bị chặn) → WF-106 (sau khi chọn phương án) → WF-108.
