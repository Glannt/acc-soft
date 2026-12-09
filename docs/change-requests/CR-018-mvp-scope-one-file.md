# CR-018 — Chốt phạm vi MVP: đối soát dữ liệu một tháng / một năm trong một tệp Excel mỗi nguồn

| Thuộc tính     | Giá trị |
| -------------- | ------- |
| Ngày           | 09/12/2026 |
| Người yêu cầu  | Chủ dự án |
| Trạng thái     | `PROPOSED` 09/12/2026: phạm vi và Q-1, Q-3, Q-5…Q-8 do chủ dự án trả lời 09/12/2026 (§4); còn Q-4 và G-2 |
| Thay thế       | CR-016 phần N tệp / thư mục (WF-141…145); CR-017 toàn bộ (WF-150…157); giả định "một tệp = một ngày bán" của lần chạy |
| Không thay đổi | CR-014 (bộ tiêu chí), CR-015 (giao diện), hai cổng `left` / `right` của Đối soát, lần chạy đã lưu |

## 1. Yêu cầu

Nguyên văn chủ dự án (09/12/2026):

> Scope hiện tại là thực hiện để đối soát được trong tháng hoặc trong năm trong cùng 1 file excel. Sau khi thực hiện tới đó thì xong MVP và sẽ có scope tiếp theo sau khi release thành công.

MVP xong khi người dùng đối soát / kiểm tra được dữ liệu **một tháng hoặc một năm nằm trong một tệp Excel cho mỗi nguồn**, qua quy trình hiện có (danh sách → sơ đồ → chạy → kết quả). Mọi việc khác chờ phạm vi sau phát hành.

## 2. Việc đã làm theo CR này (09/12/2026)

- CR-017 chuyển sang [`off-direction/`](off-direction/README.md) (không xóa, theo quy ước thư mục đó).
- CR-016 tách đôi: phần **tệp nhiều ngày** (khóa Ngày + Mã, §1, §2.1) và **hiệu năng** (§2.3, WF-146) ở lại MVP. Phần **N tệp / thư mục / 2…8 cổng** (WF-141…145) chuyển sang `off-direction/`.
- Task thiết kế cũ trong `tasks.md` (luồng nhập, phiên rà soát, luật BC / DG cố định, kích hoạt cấu hình) đánh dấu `SUPERSEDED`; task đã thay trong `audit-workflow-plan.md` (WF-079, WF-081) ghi lại trạng thái đúng.

## 3. Còn phải làm cho MVP (task đề xuất, W21)

Theo trả lời ở §4: **không chọn kỳ**. Tệp chứa bao nhiêu ngày thì lần chạy đối soát bấy nhiêu, như hóa đơn chi tiết xuất "liệt kê hết". Lần chạy ghi lại khoảng ngày có trong dữ liệu để hiện và lọc, không dùng để lọc dòng.

| Task | Nội dung | Chờ |
| --- | --- | --- |
| WF-170 | Lõi: lần chạy ghi `date_from` / `date_to` lấy từ dữ liệu thay `business_date` một ngày (migration mới; lần chạy cũ đọc như một ngày). Bỏ ô "Ngày bán" bắt buộc trong hộp Chạy | — |
| WF-171 | Múi giờ nghiệp vụ: mặc định UTC+7, cho nhập trong Cài đặt; lưu vào lần chạy để chạy lại cho cùng kết quả | — |
| WF-172 | Đối soát tệp nhiều ngày: khóa theo Mã; mã gặp ở hai ngày khác nhau thì báo "Cần kiểm tra", không gộp im lặng (AGENTS §4.12) | Q-4 (chốt cách xử lý khi gặp) |
| WF-173 | Kết quả có cột ngày, lọc / nhóm theo ngày; phân biệt "ngày không có đơn" với "thiếu hóa đơn" (AGENTS §7) | WF-170 |
| WF-174 | Bỏ hoặc đóng băng mã kiểm tra "ngày trong tên tệp" của luồng nhập cũ (`check_file_date`, `IMPORT_FILE_DATE_MISMATCH`, `parse_file_name_date`) | CR kiểu CR-011 |
| WF-146 | Hiệu năng: chạy nhanh trên một năm trong một tệp (§4 Q-6, số đo §6) | — |
| WF-175 | Fixture một tháng và một năm (che dữ liệu cá nhân), ngày giáp ranh; expected do kế toán duyệt (AGENTS §9.2) | G-2 |
| WF-052 | Xuất Excel kết quả, chống formula injection (Q-7 = có) | — |
| WF-060, WF-062 | Tệp trả hàng: nhập + đối soát với báo cáo cuối ngày (Q-8 = có) | tệp mẫu trả hàng |
| WF-134 (phần còn lại), WF-129 | Chip lọc kết quả, ngăn chi tiết dòng; số chỗ không xác định của bước dừng | — |

## 4. Trả lời của chủ dự án (09/12/2026)

| # | Câu hỏi | Trả lời |
| --- | --- | --- |
| Q-1 | Kỳ dương lịch hay năm tài chính | Dương lịch |
| Q-2 | Ngày nào quyết định đơn thuộc kỳ | Không cần: không lọc theo kỳ, tệp có gì đối soát nấy |
| Q-3 | Múi giờ, giờ cắt ngày | Mặc định UTC+7; cho người dùng nhập |
| Q-4 | Cùng mã đơn ở hai ngày khác nhau | Chưa rõ, thường không có. Đề xuất WF-172: báo "Cần kiểm tra", chờ chủ dự án chốt |
| Q-5 | Hủy / trả hàng xuyên kỳ | Không xử lý; MVP chỉ đối soát |
| Q-6 | Số dòng tối đa, thời gian chạy | Không giới hạn số dòng; backend phải xử lý để không chậm. Số đo hiện tại ở §6 |
| Q-7 | Xuất Excel trong MVP | Có |
| Q-8 | Tệp trả hàng trong MVP | Có |

## 5. Tác động lên tài liệu nguồn (chủ dự án sửa hoặc duyệt, agent không tự sửa)

- `spec.md`: SCOPE-01/02/12, FR-SESSION-001, FR-IMPORT-001…003 còn mô tả luồng nhập / phiên cũ; thêm tiêu chí nghiệm thu "một kỳ trong một tệp"; §14.
- `plan.md`: bảng `workflow_run` (§2.1) có kỳ; Phase 5/6, §11 đồng bộ, ADR-006…010 ghi "sau MVP".
- `tasks.md` §15 (mô tả BC01–BC05, tab "04 Đối soát", `run_audit`) cần viết lại theo ứng dụng quy trình.
- `audit-workflow-spec.md` WF-FR-015 còn "Dùng bản này".
- `AGENTS.md` §5 còn trạng thái Approved / Active, lệch CR-005 (G-4).

## 6. Số đo hiệu năng (WF-146, 09/12/2026)

`crates/audit-core/tests/perf_test.rs`, bản release, máy phát triển, cơ sở dữ liệu tệp với đúng pragma của ứng dụng. Quy trình mẫu: hai tệp Excel → Đối soát theo Mã → hai bước Kiểm tra → lưu lần chạy. Máy dao động giữa các lần đo nên ghi khoảng.

| Dòng tệp chi tiết + dòng báo cáo | Dung lượng 2 tệp | Kết quả | Trước sửa | Sau sửa |
| --- | --- | --- | --- | --- |
| 50 000 + 25 000 | 1,0 MB | 1 250 | 5,6 s | 3,7–4,6 s |
| 100 000 + 50 000 | 1,9 MB | 2 500 | 15,4 s | 8,6–10,3 s |
| 200 000 + 100 000 | 3,8 MB | 5 000 | 60,3 s | 16–24 s |

Nguyên nhân: bước lưu lần chạy ghi mỗi dòng một kết quả (`record_outcome`, `criterion_result`); mỗi lệnh INSERT dịch lại câu SQL, và SQLite ghi nhật ký tạm ra đĩa. Sửa: câu lệnh chuẩn bị một lần mỗi giao dịch (`prepare_cached`), `PRAGMA temp_store = MEMORY` khi mở cơ sở dữ liệu. Thời gian giờ tăng tuyến tính.

Bước lưu vẫn chiếm khoảng một nửa thời gian. Muốn nhanh hơn nữa phải đổi cách lưu kết quả từng dòng (ví dụ chỉ lưu dòng có kết quả cần xem, hoặc lưu gộp như `reconcile_result`): đổi dữ liệu truy vết của ADR-012 §5, cần CR riêng.
