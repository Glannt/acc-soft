# CR-046: việc còn lại (ghi 28/12/2026)

Đọc tệp này trước khi làm tiếp. Yêu cầu gốc ở [CR-046](CR-046-combine-files-by-data-date.md), màn hình ở [CR-047](CR-047-workflow-ui-redesign.md) và `docs/design/cr-047/`.

## 1. Đang ở đâu

| PR | Nhánh | Nội dung | Vào |
|---|---|---|---|
| #61 | `feature/cr-046-combine-files` | CR-045, CR-046 lát 1–5, CR-048 | `main` |
| #62 | `feature/cmb-003-combine-files` | Lấy cả thư mục, Gộp các tệp | nhánh của #61 |
| #63 | `feature/cmb-005-date-range` | Lọc dòng theo khoảng ngày (lát 7) | nhánh của #62 |
| #64 | `fix/criteria-percent-and-file-check` | Tiêu chí %, ×, ÷; nút Thêm; Kiểm tra tệp | nhánh của #63 |
| PR kết quả | `feature/run-outcome-tables` | Kết quả cuối: bảng Lỗi, bảng Đạt | nhánh của #64 |

Merge đúng thứ tự trên. Mỗi lần merge xong, đổi nhánh đích của PR kế tiếp sang `main` để CI chạy.

## 2. Làm tiếp, theo thứ tự

### Lát 8. CMB-004: đơn đang tách (`held`), AC-5, 6, 13, 21; UX-05, 11

Chưa có dòng code nào. Yêu cầu ở CR-046 §4. Hướng làm **đề xuất**, sau khi đọc code các bước:

- `UserTable` thêm danh sách `held`: các dòng chưa biết, mỗi dòng có mã đơn và lý do (`DUPLICATE_HELD`, hoặc không rõ ngày). Không để chung với `records`: bước nào quên xử lý sẽ cộng cả hai bản.
- **Gộp:** tham số "Khi trùng mã nhưng khác nội dung" (Dừng / Tách). `Choice` thêm giá trị "Chưa biết". Số tổng của báo cáo khác nhau thì vẫn dừng, kể cả khi chọn Tách. Cột Lý do: "Khác nội dung, đang tách".
- **Lọc:** dòng `held` đi theo cùng điều kiện; ô chưa biết thì giữ lại. Dòng sai ngày của lọc khoảng ngày cũng vào `held` (hiện bị bỏ khỏi bảng, xem mục 3).
- **Gom dòng:** nhóm bị chạm chuyển cả nhóm sang `held`: cột nhóm giữ giá trị, cột khác là `Invalid("DUPLICATE_HELD")`. Vẫn hiện trong bảng kết quả.
- **Tính tổng:** bảng còn `held` thì mọi tổng của bảng đó chưa có giá trị.
- **Đối soát:** mã có ở `held` là chưa đủ dữ liệu, không ra "chỉ có ở". Dùng chung cách của `other_side_unread` và `undecided_keys` trong `reconcile_tables.rs`.
- **Dò và ghép:** dòng trái có thể khớp dòng `held` bên phải thì ra "Không ghép được", dùng `Found.undecided` trong `link.rs`; không ra "không tìm thấy".
- **Phân loại:** dòng `held` không quyết định được thì vào `held` của mọi nhánh.
- **Kiểm tra:** mỗi đơn `held` một kết quả chưa đủ dữ liệu, không tính là chỗ lệch; kiểm theo nhóm thì nhóm bị chạm chưa đủ dữ liệu.
- **Xuất Excel, kết quả, Lịch sử:** "Còn N đơn trùng chưa xử lý", lần chạy `PARTIAL`, không có dấu xanh.

### Lát 8b. `NO_COMMON_KEYS` (commit riêng), CR-046 §5, UX-12

Hai bảng đều có dòng mà không mã nào khớp: đúng một phát hiện mức Cảnh báo, thay cho một phát hiện mỗi mã. Bảng đối soát vẫn đủ dòng.

### Lát 9. Phần sau CMB-005: chạy từng ngày, CR-046 §3.4; AC-14, 20; UX-09, 11

Làm **sau** lát 8, vì đơn không rõ ngày cần `held`.

- Bước **Bắt đầu** có "Từng ngày / Cả kỳ".
- Gộp và chọn đơn trùng một lần cho cả đợt, rồi chạy sơ đồ mỗi ngày một lần. Mỗi tệp chỉ đọc một lần.
- Bảng các ngày ở hộp chạy theo `01-luong-man-hinh.md` §2.5.
- `source.folder` thành bước cũ, quy trình cũ vẫn cho kết quả như trước (AC-11).

## 3. Còn thiếu ở phần đã làm

| Việc | Ghi chú |
|---|---|
| Dòng trống, sai ngày khi lọc khoảng ngày | Bị bỏ khỏi bảng, nên mã của nó có thể ra "chỉ có ở một tệp". Lần chạy đã ghi "Chưa đầy đủ". Hết khi xong lát 8 |
| Cột ngoài khai báo dùng ở bước sau | Q-47.2, AC-22: tự thêm vào mẫu cột |
| Giới hạn số dòng khi gộp | Chưa đo bộ nhớ với nhiều tệp lớn; đo rồi mới đặt giới hạn |
| Thử trên app thật (Windows) | Chưa thử Lấy cả thư mục, Gộp các tệp, Lọc khoảng ngày. Mới có test lõi, test lệnh IPC và e2e với dữ liệu giả |
| Danh sách dòng sai ngày | Màn hình hiện tối đa 500 dòng, kèm tổng số |

## 4. Chặn phát hành

- **CMB-007:** trang hướng dẫn ở repo `glannt-docs` cần đủ các mục nêu ở CR-046 §7, gồm `lay-ca-thu-muc` và `gop-cac-tep`.
- Chưa có golden fixture được kế toán duyệt cho đơn trùng và lọc ngày (AGENTS §9.2, §13).

## 5. Mẹo khi chạy test

- E2e: chạy `npx vite --port 1440 --strictPort` trước. Sửa tệp trong `src/` khi server đang chạy thì phải khởi động lại, nếu không `combine-files` hỏng vì app và test nạp hai bản mock.
- Máy ít RAM: `CARGO_BUILD_JOBS=2`; e2e chia hai nửa bằng `--shard=1/2` và `--shard=2/2`.
