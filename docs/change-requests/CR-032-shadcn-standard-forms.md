# CR-032 — Chuẩn hóa toàn bộ giao diện về mẫu shadcn/ui; form dùng Field + React Hook Form + Zod

| Thuộc tính      | Giá trị |
| --------------- | ------- |
| Mã              | CR-032 |
| Ngày            | 2026-12-14 |
| Người yêu cầu   | Chủ dự án |
| Người phê duyệt | Chủ dự án — chọn phương án ở §2 ngày 14/12/2026 |
| Trạng thái      | `APPROVED` 14/12/2026 (lựa chọn §2); 4 đợt (§4) đã triển khai 14/12/2026 — xem §6 |
| Sửa đổi         | CR-012 §2 dòng "Biểu mẫu: React Hook Form + Zod — Không dùng" và §3 "Không thêm … react-hook-form, zod, recharts"; CR-012 "CLI shadcn không thêm vào package.json"; CR-023 §3.1 (Select tự viết) chuyển thành ghép trên Combobox của shadcn |
| Không thay đổi  | CR-015 (bảng màu Navy/Blue), `spec.md`, `business-rules.md`, ADR, lõi Rust, hợp đồng IPC, dữ liệu đã lưu, golden fixtures. Mọi phép tính tiền và quy tắc nghiệp vụ vẫn ở Rust |

## 1. Yêu cầu (lời owner, 14/12/2026, tóm tắt)

- Migrate không chỉ đổi thẻ `<input>`: mọi ô có nhãn phải theo mẫu shadcn `Field` / `FieldLabel` / `FieldDescription`.
- Chuẩn hóa, đồng bộ hoàn toàn về thiết kế chuẩn của shadcn/ui.
- Dùng `zod` + `react-hook-form` để giảm code kiểm tra hợp lệ và xử lý request / response; `cn` (gói của shadcn) để gộp lớp CSS. `recharts` để sẵn, chưa dùng.

## 2. Owner đã chọn (14/12/2026)

| Câu hỏi | Lựa chọn |
| ------- | -------- |
| Màu | **Giữ CR-015.** Component để đúng bản shadcn; chỉ gán token ngữ nghĩa (`primary`, `foreground`, `muted`, `border`…) vào màu Navy/Blue của CR-015 trong `app.css` |
| Phạm vi Zod | **Chỉ kiểm tra hình thức** ở form: bắt buộc nhập, độ dài, định dạng số / ngày. Quy tắc nghiệp vụ, tiền, tiêu chí vẫn do Rust kiểm và trả lỗi; form hiện lỗi đó lên `Field` (`data-invalid` + `FieldError`). Không parse response IPC bằng Zod |
| Component nhà trong `ui/` | **Về bản shadcn gốc.** Sửa chỗ gọi (`variant="default"/"outline"`, `Tooltip` + `TooltipTrigger` + `TooltipContent`…). Phần riêng của app (khung chia đôi xem trước, hộp thoại không đóng khi bấm ra ngoài, danh sách chọn có tìm kiếm tối đa 5 dòng) thành component ghép đặt ngoài `ui/` |
| Giao hàng | **Nhiều commit theo đợt** (§4); mỗi đợt qua `tsc`, `vitest`, e2e |

## 3. Phụ thuộc (`AGENTS.md` §2)

Lấy bằng `npm view` ngày 14/12/2026. Tất cả MIT, chạy trong webview, không gọi mạng, không đọc tệp, không đụng dữ liệu kế toán.

| Gói | Vì sao | Bảo trì | Ghi chú bảo mật |
| --- | ------ | ------- | --------------- |
| `zod` 4.6 | Schema kiểm tra hình thức form | 12/2026 | Hàm thuần |
| `react-hook-form` 7.93 | Trạng thái form, lỗi theo ô | 12/2026 | Hàm thuần |
| `@hookform/resolvers` 7.0 | Nối Zod vào React Hook Form | 12/2026 | Hàm thuần |
| `cn` 0.5 | `cn()` của shadcn, thay `clsx` + `tailwind-merge` | 11/2026, repo shadcn-ui | Hàm thuần |
| `@base-ui/react` 1.9 | Nền của `ui/combobox` (registry shadcn) | 10/2026 | Như Radix |
| `@shadcn/react`, `cmdk`, `date-fns`, `embla-carousel-react`, `input-otp`, `next-themes`, `react-day-picker`, `react-resizable-panels`, `sonner`, `vaul`, `recharts` | Do CLI thêm cùng bộ `ui/*`; chỉ vào bundle khi được import | `vaul` 12/2024 và `next-themes` 03/2025 ít cập nhật | Chưa dùng thì tree-shaking bỏ; xóa khi dọn ở đợt 4 nếu vẫn không dùng |

## 4. Đợt triển khai

1. CR này; token shadcn đầy đủ trong `app.css` theo CR-015; `ui/*` về bản gốc; `lib/utils` dùng `cn`; sửa mọi chỗ gọi.
2. Mọi form / ô có nhãn → `FieldGroup` + `Field` + `FieldLabel` (+ `FieldDescription`, `FieldError`). React Hook Form + Zod cho **form phẳng có nút gửi / lưu** (đăng nhập, đổi tên / mô tả quy trình, tên quy trình mới, ghi chú rà soát…). Các trình sửa lồng nhau (bộ tiêu chí, cấu hình đối soát, khai báo cột, sơ đồ) giữ mô hình state hiện có vì tính hợp lệ do lõi Rust kiểm; chỉ đổi markup sang `Field` và hiện lỗi Rust bằng `FieldError`.
3. Thông báo → `Alert`; nhãn trạng thái → `Badge`; trạng thái trống → `Empty`; thẻ → `Card`; vạch → `Separator`.
4. Xóa CSS cũ trong `styles.css` không còn dùng.

## 5. Rủi ro

- e2e chọn phần tử theo lớp CSS cũ sẽ phải sửa theo vai trò / nhãn.
- Popover bản gốc render qua portal (trước đây không portal để nằm trong khung sơ đồ); kiểm tra trên sơ đồ.
- Zod có thể lệch với kiểm tra ở Rust nếu đặt quy tắc nghiệp vụ vào schema — chỉ đặt quy tắc hình thức.

## 6. Kết quả triển khai (14/12/2026)

- Ngoài `components/ui/` không còn import `radix-ui` trực tiếp: Tabs, Separator, nút đóng Popover dùng bản shadcn.
- Đợt 2: form phẳng (đăng nhập, ghi chú rà soát, tên / mô tả quy trình, tên quy trình mới) dùng React Hook Form + Zod; các ô khác theo `Field`.
- Đợt 3: thông báo → `Alert`; trạng thái trống → `Empty`; thẻ quy trình → `Card`; `Badge` nhà ghép trên `ui/badge` (giữ tone CR-015); nút thu phóng, nút bộ lọc, nút kiểm tra sơ đồ → `Button`.
- Đợt 4: xóa CSS không còn lớp nào dùng; xóa `ui/` calendar, carousel, combobox, drawer, input-otp, message-scroller, resizable, sonner cùng gói `react-day-picker`, `date-fns`, `embla-carousel-react`, `@base-ui/react`, `vaul`, `input-otp`, `@shadcn/react`, `react-resizable-panels`, `sonner`, `next-themes`, `clsx`, `tailwind-merge`. Giữ `recharts` (để sẵn theo §1).
- Owner 14/12/2026: bỏ nút "Tạo phiên bản mới" ở thanh sơ đồ (vẫn có trong menu ⋯); "Sửa" chuyển vào menu ⋯; chọn phiên bản sơ đồ lên thanh đầu, nút Chạy chỉ còn biểu tượng, nằm bên phải ô chọn.
- Thanh bên (owner 14/12/2026): cột biểu tượng hẹp luôn hiện; thanh đầy đủ là `ui/sheet` trượt từ trái, phủ lên trang, đóng khi chọn mục / Esc / bấm ra ngoài. Hiệu ứng trượt giữ cả khi Windows tắt hiệu ứng. Token `sidebar` theo thanh sáng CR-015.
- Chưa đổi: hộp thoại chạy quy trình giữ state hiện có (ngày + tệp chọn qua hộp thoại hệ thống), chưa dùng React Hook Form.
