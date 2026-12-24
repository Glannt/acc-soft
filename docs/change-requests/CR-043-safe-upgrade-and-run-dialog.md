# CR-043: Nâng cấp database an toàn, chỉnh hộp chạy

| | |
|---|---|
| Trạng thái | `IN_REVIEW`, 23/12/2026 — chủ dự án yêu cầu cùng ngày |
| Phạm vi | `audit-infrastructure`, `db.rs`, giao diện; portal-kit (`migrate-d1.mjs`) |

## 1. Database trên máy (SQLite)

- App tự nâng cấp khi mở bản mới. Trước đó sao lưu vào `backup/` cạnh database, kiểm `integrity_check`, rồi mới xóa bản sao lưu cũ hơn. Chỉ xóa tệp `audit-truoc-nang-cap-*.sqlite` do app tạo.
- Sao lưu hỏng: không migrate, không xóa gì.
- Mọi migration đang chờ chạy trong một transaction: xong hết hoặc giữ nguyên như cũ.
- Một lệnh cho máy dev, có kiểm cấu trúc so với database mới tinh:
  `cargo run -p audit-infrastructure --example migrate -- samples/local/app-data/audit.sqlite`
- Đã thử trên bản sao database thật ở lược đồ 12, 14, 18: đủ hàng, khóa ngoại đúng, cấu trúc giống database mới. Không cần sửa cấu trúc nào; chỉ gộp phiên bản (§4).

## 2. D1 (portal-kit)

`node migrate-d1.mjs --local|--remote [--apply]`: sao lưu, kiểm, xóa bản cũ hơn, diễn tập trên bản sao, rồi mới migrate khi có `--apply`. Thứ tự khi phát hành: dev trước, D1 thật sau.

## 3. Giao diện

- "Luôn lưu khi chạy" là công tắc trong menu ⋯ của quy trình. Khi tắt, hộp chạy hiện công tắc "Lưu khi chạy" cho riêng lần đó.
- Ngày bán chọn bằng lịch shadcn (`react-day-picker`, MIT), tiếng Việt.
- Có từ hai bảng kết quả trở lên: chọn bảng hiển thị. Chỉ ẩn trên màn hình, luôn ghi số bảng đang ẩn.
- Nút sao chép cạnh mỗi mã trong các bảng.

## 4. Mỗi quy trình một phiên bản (migration `0020_one_version_per_workflow`)

- Chủ dự án quyết định ngày 23/12/2026: gộp, xóa bản cũ. Đây là ngoại lệ một lần của `AGENTS.md` §5 ("nothing is hard-deleted").
- Giữ bản mới nhất và số của nó (ví dụ v9), vì lịch sử ghi lần chạy theo số phiên bản. Xóa các bản cũ hơn, sự kiện trạng thái và nháp chưa lưu gắn với chúng.
- Lịch sử chạy không đổi. "Chạy lại" một lần chạy của bản đã xóa dùng bản sao quy trình nằm trong chính lần chạy đó.
- Quy trình từng hiện tên theo bản đang dùng cũ thì tên đó được giữ, ghi thành sự kiện đổi tên.
- Bản sao lưu trước nâng cấp còn đủ các bản cũ, tới lần nâng cấp database kế tiếp.
- Không đụng tới phiên bản của cấu hình (khai báo tệp, bộ tiêu chí, bộ đối soát).
