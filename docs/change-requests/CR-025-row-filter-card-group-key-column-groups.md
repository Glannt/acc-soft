# CR-025 — Bộ lọc dòng rõ ràng, bỏ “Cột nhóm” trùng lặp, bỏ “Nhóm cột”

| Mục            | Nội dung |
| -------------- | -------- |
| Ngày           | 11/12/2026 |
| Trạng thái     | `IN_REVIEW` — chủ dự án chọn hướng làm (11/12/2026), đã code, chờ chủ dự án test tay |
| Liên quan      | WF-088 (lọc dòng), WF-090 (nhóm cột), CR-014 (bộ tiêu chí Nếu – thì), CR-024 |

## 1. Yêu cầu (chủ dự án, 11/12/2026)

- “Chỉ giữ dòng” không thấy chỗ bỏ; phải rõ chỗ bật, áp dụng, tắt bộ lọc, và “chỉ giữ dòng” là gì.
- “Nhóm cột” và “Cột nhóm (để xét quy tắc theo nhóm)” trùng nhau, giao diện xấu, không thấy tác dụng.
- Chữ trong bộ tiêu chí và khai báo tệp phải để khách, quản trị, chủ và kế toán đọc hiểu.

Chủ dự án chọn: thẻ bộ lọc có Bật/Tắt và số dòng; bỏ danh sách “Cột nhóm” trong bộ tiêu chí, dùng cột “Nhóm theo” của tệp; **bỏ “Nhóm cột”**.

## 2. Thay đổi

### 2.1 Bộ lọc dòng (khai báo cột của tệp)

- Một thẻ có khung, ghi trạng thái **Đang bật / Đang tắt**, nút **Bật bộ lọc** / **Tắt bộ lọc** (đỏ).
- Khi bật, điều kiện đọc thành một câu: “Chỉ giữ những dòng có [cột] [bắt đầu bằng / có giá trị] [HD, CHHD]”, kèm ví dụ và câu: dòng bị bỏ không được kiểm tra tiêu chí và không vào đối soát ở mọi quy trình dùng khai báo này.
- Nút **Thử trên tệp mẫu**: đọc tệp mẫu đã chọn với bộ lọc đang sửa (lệnh `preview_source_table` có sẵn), báo số dòng bị bỏ và vị trí dòng; không hiện giá trị ô (WF-088).
- Lõi không đổi: `row_filter` vẫn hai dạng `PREFIX_IN`, `HAS_VALUE`.

### 2.2 Bộ tiêu chí dùng “Nhóm theo” của tệp

- Bỏ danh sách tick “Cột nhóm”. Bộ tiêu chí lấy cột “Nhóm theo” của khai báo tệp và chỉ ghi một câu: “Các dòng cùng [Mã hóa đơn] là một đơn…; đổi ở Khai báo cột của tệp”.
- Bộ đã lưu không có cột nhóm: khi mở lấy cột của tệp. Kết quả quy tắc “từng dòng” không đổi: lõi chỉ dùng nhóm cho quy tắc “theo đơn” (`conditional::parts`).
- Bộ cũ nhóm theo cột khác với tệp: giữ như cũ, có câu báo.
- Lựa chọn “Xét theo” của quy tắc: “Từng dòng” / “Theo đơn” (trước là “Từng nhóm”).

### 2.3 Bỏ “Nhóm cột” (WF-090)

- Không còn nút “Thêm nhóm cột”. Khai báo đã lưu có nhóm cột: hiện “Nhóm cột (không còn dùng)” với nút **Bỏ nhóm**.
- Ô “Cột” của tiêu chí không còn đưa ra nhóm cột, trừ nhóm tiêu chí đó đang dùng (để mở được bộ cũ).
- Lõi vẫn đọc `column_groups` để bộ cũ chạy được. Dữ liệu hiện có (11/12/2026): khai báo `hdth` có “Nhóm cột 1”; không bộ tiêu chí nào dùng nhóm cột.
- **Mất khả năng**: một tiêu chí “ít nhất một trong vài cột có giá trị” (ví dụ Giảm giá % hoặc Giảm giá). Muốn kiểm tra như vậy phải dùng hai tiêu chí riêng.

### 2.4 Chữ trong bộ tiêu chí

- Viết lại phần giải thích: tiêu chí là câu hỏi đúng / sai; quy tắc là câu “Nếu – thì – ngược lại thì”, “phải đúng” / “phải sai”, kèm ví dụ ONLINE / trả hàng. Bỏ các câu cũ sai (“quy tắc nằm trong tiêu chí”, “kéo thẻ tiêu chí”, “Bắt buộc có / Cấm có”).

## 3. Kiểm thử

- `tsc`, vitest 191/191.
- e2e: `row-filter` (Bật/Tắt, Thử trên tệp mẫu), `conditional-rules` (SALE dùng cột thay cho nhóm cột, R2 theo “Nhóm theo” của tệp). Bỏ `column-groups.e2e.ts` vì không còn tạo nhóm cột.

## 4. Còn mở

- Q-25.1: có cần khôi phục kiểm tra “một trong vài cột có giá trị” dưới dạng khác không.
