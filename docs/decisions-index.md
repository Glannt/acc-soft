# Chỉ mục ADR / CR — đọc file này trước

Cập nhật: 08/12/2026. File ADR/CR gốc giữ nguyên chỗ; đây chỉ là bảng gom nhóm.
Trạng thái lấy từ `docs/workflow/audit-workflow-plan.md` và `tasks.md`.

---

## 1. Đã làm (code xong, đang `IN_REVIEW` hoặc `DONE`)

| Mã | Nội dung, một dòng |
|---|---|
| ADR-001…004 | Tauri 2, Rust, React + TS, SQLite |
| ADR-005 | Tiền lưu số nguyên, có đơn vị tiền tệ |
| ADR-011 | Engine quy trình với danh mục node đóng (đã code; **file vẫn ghi Proposed**, xem G-5) |
| ADR-012 | Tệp Excel, đối soát, tiêu chí do người dùng khai báo |
| CR-001 | Bộ luật đối soát theo chỉ thị chủ dự án (đang chạy, chờ kế toán, xem G-2) |
| CR-002 | Tệp Excel do người dùng khai báo (W7) |
| CR-003 | Khai báo cột từ tệp thật, bỏ duyệt định nghĩa (W8) |
| CR-004 | Đối soát theo đơn, luật giảm giá (W9) |
| CR-005 | Chỉ giữ thành phần dynamic, bỏ "Đang dùng" (W10) |
| CR-006 | Menu tài khoản, hộp Cài đặt (WF-100) |
| CR-007 | Bản nháp theo phiên bản (W11) |
| CR-008 | Báo đơn chỉ có ở một tệp; đơn nhanh / chậm (W12) |
| CR-009 phần B | Màn xem lần chạy riêng (WF-107) |
| CR-010 | Bộ tiêu chí "Theo bảng", phép khớp chữ (W14) |
| CR-011 | Gỡ bảng nhập / đối soát cũ (W15) |

## 2. Chưa làm xong (trong scope, đã duyệt)

| Mã | Còn lại | Chờ gì |
|---|---|---|
| CR-012 | WF-117…122 đã code (`IN_REVIEW`); WF-119 theo lựa chọn B | Chủ dự án thử trên app desktop |
| CR-003 | WF-086 Quản lý quy trình (tạo, đổi tên, lưu trữ) | Đã code (`IN_REVIEW`), chờ chủ dự án thử |
| CR-014 | Bộ tiêu chí "Nếu – thì" thay giao diện CR-010 (W17: WF-124…129; §3.7: không xác định thì dừng, chủ dự án chốt 08/12/2026) | WF-124, WF-126 đã code (IN_REVIEW), WF-125, WF-127, WF-128 chưa làm; Q-1…Q-5 có đề xuất, chủ dự án đổi nếu muốn |
| CR-009 phần A | WF-106 Lưu không tạo phiên bản | Chủ dự án chọn A1 / A2 / A3 |
| W5 | WF-050 theo dõi thư mục | Lệch CR-005 (đã gỡ `trigger.folder`) → chủ dự án chốt CR-013 Q-1…Q-4 |
| W5 | WF-052 xuất Excel | Chưa xếp lịch |
| W6 | WF-060, WF-062 tệp trả hàng | G-1 |
| W4.2 / W7 | WF-049 bỏ 3 khu cũ, WF-080 song song cũ/mới | Chủ dự án hoãn |

## 3. Đề xuất, chưa nằm trong scope hiện tại

| Mã | Nội dung | Vì sao chưa làm |
|---|---|---|
| ADR-006…009 | Gói cấu hình, biểu thức, sandbox extension, đồng bộ | Chỉ có tên trong `plan.md` §15, chưa có file |
| ADR-010 | Nhiều người dùng / tài khoản | App đang là offline một người dùng |
| WF-044 | Quyền thấy nút "Kỹ thuật" theo vai trò | Cần ADR-010 |
| WF-081 | Xem trước kết quả trên tệp mẫu | Chủ dự án hoãn |
| Phase 6 (EXT-*) | Extensible Audit Platform | Bản preview riêng, không chặn MVP |
| Đề xuất "Session-based Test Execution" | Chạy thử quy trình theo session của account | Xem mục 5 |

---

## 4. Cách viết gọn từ nay

**Khoảng trống đã biết.** Khi gặp lại, chỉ ghi mã (ví dụ "chờ G-1"), không viết lại cả đoạn.

| Mã | Khoảng trống | Ảnh hưởng |
|---|---|---|
| G-1 | Chưa có tệp mẫu trả hàng (WF-Q1) | WF-060, WF-062 |
| G-2 | Kế toán chưa xác nhận luật và golden data (DISC-008/009/011/012) | Chưa được tuyên bố production-ready |
| G-3 | Chưa có tài khoản / vai trò (ADR-010) | WF-044, mọi thứ "theo account" |
| G-4 | `AGENTS.md` §5 (Draft → Active) lệch CR-005 (bỏ duyệt) | Chủ dự án cần sửa `AGENTS.md` nếu giữ lâu dài |
| G-5 | ADR-011 đã code nhưng file vẫn ghi Proposed | Chủ dự án duyệt hoặc ghi lý do |

**Đã chốt thì không hỏi lại.** Đã ghi trong bảng 1 thì coi là quyết định, trừ khi chủ dự án mở lại.

**Mẫu CR ngắn** (chỉ thêm mục khi thật sự cần):

```text
# CR-0xx — Tên
| Trạng thái | PROPOSED / APPROVED <ngày> → task |
1. Yêu cầu: 1–3 dòng, theo lời chủ dự án
2. Làm gì: gạch đầu dòng
3. Câu hỏi cần chốt: bảng Q / đề xuất / trả lời
4. Task: bảng ID / việc / nghiệm thu
Khoảng trống liên quan: G-x (không viết lại)
```

---

## 5. Nếu chọn phương án A (một process) cho "chạy thử quy trình"

Đây là việc mới: cần một CR trước khi code.

**Cần làm**

1. Lệnh `test_run_workflow`: lấy bản nháp, kiểm tra, rồi chạy bằng `execute()` có sẵn.
2. Giữ kết quả chạy thử trong RAM (`AppState`), mỗi lần chạy mới thì ghi đè. Không ghi vào lịch sử lần chạy.
3. Giao diện: nút "Chạy thử", hiện kết quả từng bước, nhãn rõ "Chạy thử — chưa lưu".
4. Chặn tệp quá lớn (giới hạn dòng / dung lượng).
5. Nút Hủy: engine phải kiểm tra cờ hủy giữa các bước (hiện chưa có).
6. Test: chạy thử không tạo bản ghi lần chạy; cùng đầu vào cho cùng kết quả.

**Không làm** (vì G-3 và app chạy một máy)

- Session theo account, kiểm tra quyền sở hữu, TTL.
- Trait `ExecutionResultStore` / Redis.
- Giới hạn số node chạy song song.

**Cần chủ dự án chốt**

- Có làm "chạy thử" không? Nó mở lại WF-081 và đi ngược CR-005 Q-2 ("bỏ chạy thử, bấm Chạy là lưu").
- Nếu làm: chạy thử trên bản nháp đang sửa, hay trên phiên bản đang xem?
