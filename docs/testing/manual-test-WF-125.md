# Kiểm thử tay — WF-125 (CR-014: bộ tiêu chí "Nếu – thì")

Ngày soạn: 08/12/2026 · Task: WF-128 (tài liệu cho WF-124, WF-125, WF-126) · Đặc tả: [`CR-014`](../change-requests/CR-014-criteria-if-then-rules.md)

Thay [`manual-test-WF-111.md`](manual-test-WF-111.md). Test tự động tương ứng: `apps/desktop/e2e/conditional-rules.e2e.ts`.

## Chuẩn bị

- App desktop (`npm run tauri dev` trong `apps/desktop`) hoặc bản xem trước trình duyệt (dữ liệu giả lập).
- Một tệp Excel hóa đơn có cột Mã hóa đơn, Tên hàng, Giảm giá %, Giảm giá, Giảm giá hóa đơn. Che dữ liệu cá nhân nếu chụp màn hình.

## M1 — Khai báo tệp có hai nhóm cột

1. Quy trình mới → thêm bước **Tệp Excel**, chọn tệp, tích 5 cột trên.
2. Thêm nhóm cột "Giảm giá sản phẩm" (Giảm giá %, Giảm giá) và "Giảm giá hóa đơn" (Giảm giá hóa đơn). Lưu.

**Mong đợi:** "Đã lưu khai báo cột … v1".

## M2 — Dựng R1 (theo dòng)

1. Menu tài khoản → Cài đặt → **Bộ tiêu chí kiểm tra**, chọn tệp vừa khai báo.
2. Phần **1. Tiêu chí**: thêm 3 tiêu chí — "Sản phẩm SALE" (Tên hàng chứa từ khóa SALE), "Có giảm giá sản phẩm" (nhóm Giảm giá sản phẩm, có giá trị), "Có giảm giá hóa đơn" (nhóm Giảm giá hóa đơn, có giá trị).
3. Phần **2. Quy tắc**: thêm quy tắc R1 — Nếu "Sản phẩm SALE" đúng → Thì "Có giảm giá sản phẩm" **Cấm có**, câu báo trung tính, mức Cảnh báo.
4. Mở **Bảng tình huống**.

**Mong đợi:**

- Nhóm cột chỉ có phép "có giá trị" / "trống".
- Chưa nhập câu báo thì chân hộp báo "R1: chưa nhập câu báo." và nút Lưu bị khóa.
- Bảng tình huống 4 dòng; dòng Đúng / Đúng là **Không đạt**, còn lại Đạt.

## M3 — Dựng R2 (theo nhóm)

1. Tích cột nhóm **Mã hóa đơn**. Thêm quy tắc R2, "Xét theo" = Từng nhóm.
2. Nếu "Sản phẩm SALE" đúng **ở ít nhất 1 dòng** → Thì "Có giảm giá hóa đơn" Cấm có, câu báo, mức Cảnh báo.

**Mong đợi:** chọn "Từng nhóm" thì hiện ô "ở ít nhất 1 dòng / ở mọi dòng" cho tiêu chí theo dòng; chân hộp "Mỗi lần lưu là một phiên bản mới."

## M4 — Xem trước, lưu, mở lại

1. Phần **3. Xem trước**: chọn tệp mẫu, bấm **Xem kết quả**.
2. Bấm **Lưu phiên bản mới**, rồi chọn lại bộ vừa lưu ở ô "Bộ tiêu chí".

**Mong đợi:** bảng xem trước hiện kết quả từng dòng / từng đơn, không lưu kết quả; "Đã lưu bộ tiêu chí “…” v1"; mở lại đủ 2 quy tắc, R2 vẫn "Từng nhóm", R1 vẫn "Cấm có".

## M5 — Ô không xác định thì dừng (CR-014 §3.7)

1. Trong tệp mẫu, để một ô Tên hàng trống (tiêu chí "Sản phẩm SALE" có "Ô trống" = không xác định). Xem kết quả.

**Mong đợi:** không có bảng kết quả; báo lỗi liệt kê từng chỗ (trang, dòng, cột, lý do), không in giá trị ô.

## M6 — Bộ kiểu cũ

1. Chọn tệp "Báo cáo cuối ngày (hóa đơn)", chọn bộ "Loại đơn theo mã nhân viên (WF-105)".

**Mong đợi:** hiện tóm tắt chỉ xem, nút Lưu khóa; bấm **Tạo bản mới theo cách mới** thì ra trình soạn "Nếu – thì" trống.

## Kết quả

| Mục | Người thử | Ngày | Đạt / Không đạt | Ghi chú |
| --- | --------- | ---- | --------------- | ------- |
| M1  |           |      |                 |         |
| M2  |           |      |                 |         |
| M3  |           |      |                 |         |
| M4  |           |      |                 |         |
| M5  |           |      |                 |         |
| M6  |           |      |                 |         |
