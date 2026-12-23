# CR-041 — Lịch sử tự đủ, Lưu không tăng phiên bản

| | |
|---|---|
| Ngày | 23/12/2026 |
| Trạng thái | Code xong trên nhánh, chưa phát hành. Chủ dự án yêu cầu hướng làm ngày 23/12/2026; các mục ở §5 chờ duyệt |
| Thay | CR-023 §3.5 / §7 phần "Tạo phiên bản mới"; CR-015 §5.4 phần "Khôi phục"; CR-023 §3.2 phần nút "Lưu lần đối soát" và mặc định của "Luôn lưu khi chạy" |

## 1. Lý do và bằng chứng

- Quy trình tăng phiên bản liên tục dù người dùng chỉ cần một bản đang dùng.
- `workflow_run` có khóa ngoại tới `workflow_version` và màn lần chạy vẽ sơ đồ từ bảng đó. "Lưu" ghi đè nên lần chạy cũ hiện sơ đồ và cấu hình **mới**, không phải thứ nó đã chạy.

## 2. Hành vi

1. "Lưu" luôn ghi đè. Bỏ "Tạo phiên bản mới", "Khôi phục" và ô ghi chú phiên bản. Muốn hai biến thể thì "Nhân bản thành quy trình mới".
2. Mỗi lần chạy được lưu giữ bản riêng của: sơ đồ quy trình, nội dung từng cấu hình đã đọc, tên và SHA-256 từng tệp, trạng thái từng bước, phát hiện và bảng kết quả. Không giữ nội dung tệp Excel.
3. Màn lần chạy chỉ đọc bản riêng đó.
4. "Luôn lưu khi chạy" mặc định bật; người dùng tắt được.
5. "Chạy lại" vẫn dùng nội dung hiện tại của quy trình (không đổi so với CR-023 §7).
6. Phiên bản tạo trước đây còn nguyên, xem được ở tab Phiên bản.

## 3. Dữ liệu (migration `0019_self_contained_history`)

- Dựng lại `workflow_run`: bỏ khóa ngoại tới quy trình, thêm `workflow_key`, `snapshot_json`. Vẫn chỉ thêm, không sửa / xóa. Khóa ngoại tới `audit_run` (kết quả của chính lần chạy) giữ nguyên.
- Mọi lần chạy cũ được giữ. Sơ đồ của chúng chép từ phiên bản hiện có và đánh dấu `copied_at_upgrade`; giao diện ghi rõ có thể khác lúc chạy. Cấu hình chỉ được chép khi SHA-256 còn khớp; không khớp thì giao diện nói đang hiện cấu hình hiện tại.
- Bản app cũ không đọc được DB sau nâng cấp: sao lưu DB trước khi cài.

## 4. Ảnh hưởng nghiệp vụ và kiểm thử

- Không đổi công thức, quy tắc, mức độ, cách so khớp.
- Test: `cr023_overwrite_test` (lần chạy cũ không đổi sau khi ghi đè), `schema_test` (nâng cấp giữ đủ lần chạy), `runDefinitions.test.ts`, e2e.

## 5. Tài liệu cần chủ dự án duyệt sửa

- `spec.md` §3 (tab Phiên bản, Khôi phục), §5.2 (Tạo phiên bản mới), §5.7 (Lưu lần đối soát, mỗi lần chạy lưu gì).
- `plan.md` dòng 87, 109, 110.
- `AGENTS.md` §5 (lưu bản sao nội dung thay cho chỉ SHA-256; "restore of an older version as a new version") và §5.1 ("Lưu lần đối soát").
