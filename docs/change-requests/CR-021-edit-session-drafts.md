# CR-021 — Phiên sửa: lưu tạm tại chỗ, Hủy bỏ hết, chỉ tạo phiên bản khi lưu thành phiên bản, sao lưu trong phiên

| Thuộc tính     | Giá trị |
| -------------- | ------- |
| Ngày           | 10/12/2026 |
| Người yêu cầu  | Chủ dự án |
| Trạng thái     | `PROPOSED` 10/12/2026: chờ chủ dự án trả lời Q-21.1…Q-21.5 và duyệt; chưa code |
| Thay đổi       | Cách lưu khai báo cột, cấu hình đối soát, bộ tiêu chí trong lúc sửa quy trình (WF-083, WF-104, CR-007); nhãn nút Tạo / Lưu |
| Không thay đổi | Phiên bản đã tạo vẫn không sửa, không xóa (AGENTS.md §5, §10); lần chạy thật chỉ dùng phiên bản đã tạo; lần chạy cũ tái lập được như trước |

## 1. Yêu cầu

Chủ dự án (10/12/2026), tóm tắt:

1. Bước trong quy trình chỉ tạo bản ghi mới lúc tạo lần đầu. Sửa rồi lưu thì ghi đè đúng một bản ghi tạm. Chỉ khi tạo phiên bản mới của quy trình mới tạo bản ghi mới. Hiện cứ mỗi lần lưu là thêm một bản, làm nặng cơ sở dữ liệu.
2. (Đã sửa trong CR-019 §3.14, không thuộc CR này) Gõ chữ bị giật.
3. Mọi thứ trong bản nháp đều là tạm:
   - Bấm **Hủy** thì bỏ hết thay đổi.
   - Lưu thành phiên bản mới thì giữ lại.
   - Nút nào tạo bản ghi mới thì ghi **Tạo**, còn lại ghi **Lưu**.
   - Có **sao lưu** trong phiên sửa, để quay lại đúng bản đã sao lưu khi sửa không thấy hiệu quả.

## 2. Hiện trạng (đọc từ mã, 10/12/2026)

| Phần | Lưu thế nào | Ghi chú |
| ---- | ----------- | ------- |
| Sơ đồ đang sửa | `workflow_draft`: một dòng cho mỗi (quy trình, phiên bản gốc), ghi đè khi lưu nháp (CR-007) | Đã đúng ý 1 |
| Khai báo cột, cấu hình đối soát, bộ tiêu chí | `config_definition` chỉ thêm, không cho sửa hay xóa (trigger). **Mỗi lần bấm Lưu trong hộp thoại thêm một phiên bản**, chứa toàn bộ JSON. Lưu trùng nội dung bị chặn bằng sha256 | Đây là chỗ phình cơ sở dữ liệu |
| Lần chạy | Chạy thật: phiên bản `ACTIVE`. Chạy thử: phiên bản mới nhất (`resolve_for_run`) | Lần chạy cũ ghi lại phiên bản đã dùng |

## 3. Đề xuất

### 3.1 Cấu hình nháp, mỗi thứ một dòng, ghi đè

- Thêm bảng `config_draft` (migration 0015). Mỗi dòng có:
  - `workflow_id`, `base_version`, `kind`, `def_key`, `definition_json`, `updated_at`;
  - khóa chính (`workflow_id`, `base_version`, `kind`, `def_key`);
  - được UPDATE (bảng tạm, không phải lịch sử).
- Trong lúc **Sửa** một quy trình, nút Lưu của hộp Khai báo cột / Cấu hình đối soát / Bộ tiêu chí ghi vào `config_draft` (upsert), không thêm phiên bản `config_definition`. Kiểm tra hợp lệ giữ nguyên như hiện nay.
- Hộp thoại và **Chạy thử bản đang sửa** đọc bản nháp nếu có, không có thì đọc phiên bản mới nhất.
- Lần chạy thật không bao giờ đọc `config_draft`.

### 3.2 Tạo phiên bản quy trình (một giao dịch)

1. Với mỗi dòng `config_draft` của phiên sửa:
   - nội dung khác phiên bản mới nhất (so sha256) → thêm **một** phiên bản `config_definition`;
   - trùng → dùng lại phiên bản cũ.
2. Tạo `workflow_version` mới như hiện nay (WF-020).
3. Xóa `workflow_draft`, `config_draft` và các bản sao lưu (§3.4) của phiên sửa.

Sửa mười lần rồi tạo một phiên bản thì chỉ thêm tối đa một phiên bản cho mỗi cấu hình đã đổi.

### 3.3 Hủy

- **Hủy** trên thanh trình sửa hỏi lại một lần ("Bỏ mọi thay đổi chưa tạo phiên bản?").
- Sau đó xóa `workflow_draft`, `config_draft` và các bản sao lưu của phiên sửa, rồi quay về màn xem với phiên bản đang có.
- Thoát trình sửa mà không bấm Hủy thì bản nháp vẫn còn, lần sau mở lại tiếp tục (giữ CR-007), trừ khi Q-21.3 nói khác.

### 3.4 Sao lưu trong phiên sửa

- Nút **Sao lưu** chụp toàn bộ bản nháp lúc đó: sơ đồ và mọi `config_draft` của phiên. Mỗi bản chụp là một dòng trong bảng tạm `draft_backup`: `workflow_id`, `base_version`, `backup_no`, `snapshot_json`, `note`, `created_at`.
- Nút **Khôi phục** liệt kê các bản sao lưu của phiên (giờ, ghi chú). Chọn một bản thì thay bản nháp hiện tại bằng bản đó, có hỏi lại trước.
- Số bản giữ tối đa theo Q-21.1. Quá số đó thì bỏ bản cũ nhất.
- Bản sao lưu bị xóa khi tạo phiên bản hoặc Hủy (§3.2, §3.3). Nó không phải lịch sử kiểm toán.

### 3.5 Nhãn nút

| Tình huống | Nhãn |
| ---------- | ---- |
| Hộp thoại cấu hình mà khóa chưa có (cấu hình mới) | **Tạo** |
| Hộp thoại cấu hình mà khóa đã có | **Lưu** (lưu vào bản nháp) |
| Quy trình mới | **Tạo quy trình** |
| Lưu nháp sơ đồ | **Lưu** |
| Lưu thành phiên bản | **Tạo phiên bản v{n+1}** (Q-21.4) |

### 3.6 Lịch sử đã có

Các phiên bản `config_definition` đã tích lũy vẫn giữ nguyên: append-only, lần chạy cũ đang trỏ tới. CR này không xóa hay gộp chúng (Q-21.5).

## 4. Ảnh hưởng

| Mục | Ảnh hưởng |
| --- | --------- |
| AGENTS.md §5 (cấu hình bất biến, có phiên bản) | Giữ: phiên bản chỉ sinh khi tạo phiên bản quy trình, vẫn bất biến. Nháp và sao lưu là bảng tạm |
| CR-007 / WF-101 (nháp theo phiên bản) | Mở rộng: nháp gồm cả cấu hình |
| CR-019 §3.7 (chạy thử bản đang sửa) | Đọc `config_draft` |
| Dữ liệu | Migration 0015 thêm 2 bảng; không sửa dữ liệu cũ |
| Tương thích | Nháp sơ đồ cũ vẫn đọc được; nháp cũ không có `config_draft` thì dùng phiên bản mới nhất như nay |
| Kế toán / thuế | Không đổi công thức hay kết quả |

## 5. Câu hỏi cho chủ dự án

- **Q-21.1** Giữ tối đa bao nhiêu bản sao lưu mỗi phiên sửa? Đề xuất: 10. Có cần còn sau khi tắt app không? Đề xuất: có, vì đã lưu trong SQLite.
- **Q-21.2** Một cấu hình (ví dụ khai báo cột HDCT) có thể được hai quy trình cùng dùng. Khi quy trình A tạo phiên bản làm cấu hình đó có phiên bản mới, quy trình B nên:
  - **(a)** tự dùng phiên bản mới, như hiện nay; hay
  - **(b)** ghim phiên bản cấu hình vào phiên bản quy trình, B chỉ đổi khi chính B tạo phiên bản mới? Đề xuất (b) để lần chạy tái lập chắc chắn.
- **Q-21.3** Thoát trình sửa không bấm Hủy: giữ bản nháp để lần sau tiếp tục (đề xuất), hay coi như Hủy?
- **Q-21.4** Nút "Lưu thành phiên bản" đổi thành "Tạo phiên bản v{n+1}"?
- **Q-21.5** Có muốn một lệnh dọn các phiên bản cấu hình chưa từng được lần chạy hay phiên bản quy trình nào dùng không? Mặc định là không dọn, vì AGENTS.md cấm xóa lịch sử. Nếu có thì cần CR riêng.

## 6. Công việc (sau khi duyệt)

| Mã | Việc | Phụ thuộc |
| -- | ---- | --------- |
| WF-185 | Migration 0015 `config_draft`, `draft_backup`; store upsert / đọc / xóa; test | — |
| WF-186 | Lệnh Tauri: lưu cấu hình vào nháp khi đang sửa; hộp thoại và chạy thử đọc nháp | WF-185 |
| WF-187 | Tạo phiên bản quy trình gom nháp cấu hình thành phiên bản trong một giao dịch (§3.2); test so sha | WF-185 |
| WF-188 | Hủy bỏ hết nháp của phiên (§3.3), có hỏi lại; e2e | WF-186 |
| WF-189 | Sao lưu / Khôi phục trong phiên (§3.4); e2e | WF-185 |
| WF-190 | Nhãn Tạo / Lưu (§3.5) trên mọi hộp thoại và thanh trình sửa; cập nhật e2e | — |
| WF-191 | Theo Q-21.2: ghim phiên bản cấu hình vào phiên bản quy trình (nếu chọn b) | Q-21.2 |
