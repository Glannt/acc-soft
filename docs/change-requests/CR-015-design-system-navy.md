# CR-015 — Hệ thiết kế mới (Navy / Blue) cho mọi màn hình

| Thuộc tính     | Giá trị |
| -------------- | ------- |
| Ngày           | 09/12/2026 |
| Người yêu cầu  | Chủ dự án |
| Trạng thái     | `APPROVED` 09/12/2026 (chủ dự án: "Duyệt, làm WF-130") → W18 (WF-130…137) |
| Thay thế       | Bảng màu "giấy / mực / đỏ rượu" của `styles.css` (giữ ở CR-012 Q-4) |
| Không thay đổi | `spec.md`, `business-rules.md`, ADR, lõi Rust, hợp đồng IPC, dữ liệu đã lưu. Tailwind 4 + Radix (CR-012) giữ nguyên |

## 1. Yêu cầu

Chủ dự án (09/12/2026): mọi màn hình đang "toàn màu vàng khè"; đổi sang bảng màu dưới đây, thiết kế lại cho chuẩn và đẹp hơn, sửa luôn màn xem lần chạy.

| Vai trò | Màu |
| --- | --- |
| Navy | `#172B4D` |
| Blue | `#2563EB` |
| Background | `#F8FAFC` |
| Surface | `#FFFFFF` |
| Thu / Có (tiền vào) | `#16A34A` |
| Chi / Nợ (tiền ra) | `#DC2626` |
| Cảnh báo | `#D97706` |
| Trung tính | `#64748B` |

**Nghĩa Nợ / Có (chủ dự án chốt 09/12/2026):** cặp "Có = tiền vào, Nợ = tiền ra" là **cách đọc sao kê ngân hàng** (phía ngân hàng). Chỉ dùng nhãn Nợ / Có ở dữ liệu ngân hàng (CR-017). Dữ liệu của chính doanh nghiệp (KiotViet) dùng nhãn **Thu / Chi**, không dùng Nợ / Có.

## 2. Hướng thiết kế

Đây là công cụ rà soát sổ sách, người dùng ngồi lâu trước bảng số. Mục tiêu: **bình tĩnh, rõ, số dễ dò**. Màu chỉ để mang nghĩa, không để trang trí.

- **Một điểm nhấn duy nhất:** thanh bên trái màu Navy (danh sách quy trình, menu tài khoản). Mọi thứ còn lại là nền `#F8FAFC` + mặt trắng.
- **Blue chỉ cho hành động và lựa chọn:** nút chính, ô đang chọn, viền focus, cạnh nối trên sơ đồ đang chọn. Không dùng Blue cho chữ thường hay nền lớn.
- **Màu nghĩa chỉ ở chỗ có nghĩa:** số tiền vào / ra, kết quả kiểm tra. Không bao giờ chỉ dựa vào màu: luôn kèm dấu (+ / −), nhãn chữ hoặc biểu tượng.
- **Bỏ:** nền vân giấy, gradient tròn, font serif tiêu đề, bóng đổ dày, viền đôi.

### 2.1. Token

Thay `:root` trong `styles.css`, map lại `@theme inline` trong `app.css`. Tên token mới theo vai trò; tên cũ (`--paper`, `--ink`, `--accent`…) giữ tạm làm bí danh trỏ sang token mới để không phải sửa hết CSS cũ trong một commit, xóa ở WF-137.

| Token | Giá trị | Dùng cho |
| --- | --- | --- |
| `--bg` | `#F8FAFC` | Nền ứng dụng, nền canvas sơ đồ |
| `--surface` | `#FFFFFF` | Bảng, hộp thoại, thẻ bước |
| `--surface-sunken` | `#F1F5F9` | Đầu bảng, ô chỉ đọc, dòng chẵn khi bật kẻ sọc |
| `--navy` | `#172B4D` | Thanh bên, tiêu đề màn, chữ chính |
| `--navy-soft` | `#334766` | Chữ phụ trên nền trắng |
| `--blue` | `#2563EB` | Nút chính, lựa chọn, focus |
| `--blue-wash` | `#EFF4FF` | Nền dòng / bước đang chọn |
| `--line` | `#E2E8F0` | Viền, kẻ bảng |
| `--line-strong` | `#CBD5E1` | Viền ô nhập |
| `--neutral` | `#64748B` | Chữ mờ, trạng thái "Không xác định", "Bỏ qua" |
| `--in` | `#16A34A` / nền `#ECFDF3` | Thu / Có, kết quả Đạt |
| `--out` | `#DC2626` / nền `#FEF2F2` | Chi / Nợ, lỗi chặn |
| `--warn` | `#D97706` / nền `#FFFBEB` | Chênh lệch cần kiểm tra, cảnh báo nhập |

Chữ trên nền màu nghĩa dùng bản đậm hơn để đạt tương phản 4.5:1 (`#15803D`, `#B91C1C`, `#B45309`); bản gốc dùng cho biểu tượng, chấm, viền.

**Đỏ của "Chi / Nợ" trùng đỏ của lỗi:** chấp nhận, vì hai thứ không đứng cùng chỗ — số tiền ra chỉ tô màu **chữ số**, lỗi luôn là **nhãn có biểu tượng** (vòng tròn chéo) và nền `#FEF2F2`.

### 2.2. Chữ

App offline, CSP chặn tải font ngoài: dùng font hệ thống.

- Giao diện: `"Segoe UI Variable Text", "Segoe UI", system-ui, sans-serif`. Tiêu đề màn: `"Segoe UI Variable Display"` 600.
- Số: cùng font, `font-variant-numeric: tabular-nums`, căn phải. Bỏ font mono cho số tiền; mono chỉ còn cho mã kỹ thuật (chế độ "Kỹ thuật").
- Thang cỡ: 12 (chú thích) · 13 (bảng) · 14 (nội dung) · 16 (tiêu đề khối) · 20 (tiêu đề màn). Không viết hoa toàn bộ nhãn.

### 2.3. Hình khối

- Bo góc theo cấp: ô nhập / nút 6px, thẻ bước sơ đồ 8px, hộp thoại 12px. Bảng không bo.
- Bóng: chỉ hộp thoại và menu nổi (`0 8px 24px -8px rgb(23 43 77 / .18)`). Bảng và thẻ dùng viền `--line`.
- Mật độ: dòng bảng 32px (mặc định), 28px (gọn, khi cửa sổ thấp — APP-017).

## 3. Bố cục màn hình

### 3.1. Khung chung

```
┌────────────┬──────────────────────────────────────────────┐
│ NAVY RAIL  │ Tiêu đề quy trình · v3        [Sửa] [Chạy ▶] │  ← thanh công cụ trắng, viền dưới
│            ├──────────────────────────────────────────────┤
│ Quy trình  │                                              │
│  ▸ Đối soát│        Sơ đồ (nền #F8FAFC, lưới chấm nhạt)    │
│    ngày    │                                              │
│  ▸ Kiểm tra│                                              │
│    SALE    │                                              │
│            ├──────────────────────────────────────────────┤
│ + Tạo mới  │ Lần chạy gần đây (5 dòng, bấm mở)             │
│ ────────── │                                              │
│ Tài khoản  │                                              │
└────────────┴──────────────────────────────────────────────┘
```

Masthead hiện tại gộp vào thanh bên: tên app + danh sách quy trình + menu tài khoản / Cài đặt ở chân. Tab "Quy trình" thành nội dung chính.

### 3.2. Màn xem lần chạy (thay WF-107)

```
┌────────────────────────────────────────────────────────────────┐
│ ← Sơ đồ   Lần chạy 09/12/2026 14:32 · Đối soát ngày v3          │
│           [Đạt 1 204] [Chênh lệch 12] [Không xác định 3] [Lỗi 0] │ ← chip = bộ lọc
├──────────────┬─────────────────────────────────────────────────┤
│ Các bước     │ Bảng kết quả (TanStack, cố định cột mã + đầu)   │
│ ✓ Tệp HDCT   │ Mã HĐ   | Trái    | Phải    | Chênh   | Kết quả  │
│   1 240 dòng │ HD0012  | 120 000 | 118 000 | −2 000  | ◆ Chênh  │
│ ✓ Tệp BC     │ ...                                             │
│ ✓ Đối soát   │                                                 │
│ ■ Kiểm tra   ├─────────────────────────────────────────────────┤
│   dừng: 3 KXĐ│ Chi tiết dòng chọn (ngăn dưới, kéo cao được):   │
│              │ giải thích, tệp / sheet / dòng nguồn, xác minh   │
└──────────────┴─────────────────────────────────────────────────┘
```

- Cột trái: các bước theo thứ tự chạy, mỗi bước có trạng thái (biểu tượng + chữ), số dòng vào / ra, thời gian; bấm bước để lọc bảng theo bước đó. Bước dừng hiện số chỗ "không xác định" (gộp WF-129).
- Chip đầu màn vừa là tóm tắt vừa là bộ lọc; số dùng tabular.
- Cột "Chênh lệch": số âm đỏ, dương xanh, 0 trung tính; luôn có dấu.
- Chi tiết dòng ở ngăn dưới thay popover, để đọc được nguồn và ghi chú xác minh mà không che bảng.
- Phiên bản quy trình, SHA-256 rút gọn của tệp, thời gian chạy ở dòng phụ dưới tiêu đề (chế độ Kỹ thuật hiện đủ).

### 3.3. Hộp thoại cấu hình (Tệp Excel, Đối soát, Kiểm tra, Cài đặt, Chạy)

- Hộp rộng 2 cột: trái là cấu hình (form), phải là **xem trước trên tệp thật** luôn hiện. Đầu hộp: tên bước + trạng thái kiểm tra (Hợp lệ / n lỗi). Chân hộp: [Hủy] trái, [Lưu] Blue phải.
- Lỗi chặn đỏ có biểu tượng, ghi chú không chặn màu cảnh báo (`TableIssues` giữ logic, đổi kiểu).

### 3.4. Sơ đồ

- Thẻ bước trắng, viền `--line`, dải màu 3px bên trái theo loại bước (Tệp = Navy, Đối soát = Blue, Kiểm tra = Cảnh báo, Lưu = Trung tính). Chọn: viền Blue 2px. Lỗi kiểm tra: chấm đỏ góc + chữ.
- Cạnh nối xám `--line-strong`, đang chọn Blue.

## 4. Task

| ID | Việc | Nghiệm thu |
| --- | --- | --- |
| WF-130 | Token mới (§2.1), font (§2.2), bí danh tên cũ; bỏ nền vân giấy | Mọi màn đổi màu không vỡ bố cục; vitest + e2e hiện có xanh |
| WF-131 | `Button`, `Badge`, `Tooltip`, `Dialog`, `Select`, `Popover` theo token mới; biến thể Badge theo nghĩa (`in`, `out`, `warn`, `neutral`) | Ảnh chụp từng biến thể; tương phản ≥ 4.5:1 |
| WF-132 | Khung chung §3.1: thanh bên Navy thay Masthead + danh sách quy trình | Tạo / mở / đổi quy trình bằng bàn phím được; e2e quản lý quy trình xanh |
| WF-133 | Sơ đồ §3.4 | e2e sơ đồ xanh |
| WF-134 | Màn xem lần chạy §3.2 + WF-129 (chỗ không xác định của bước dừng) | Mở lần chạy cũ đúng số liệu; lọc theo chip / bước; e2e mới |
| WF-135 | Hộp thoại §3.3 (5 hộp) | e2e các hộp xanh |
| WF-136 | Hàm định dạng số có dấu + màu nghĩa (`formatMoney` mở rộng, không tính toán ở UI) | vitest dấu / 0 / trống / âm |
| WF-137 | Xóa bí danh tên cũ và CSS thừa; đo bundle; tài liệu thử tay `manual-test-WF-130.md` | Không còn `--paper*`, `--ink*`, `--accent*` trong mã |

Thứ tự: 130 → 131 → 136 → (132, 133, 135 song song được) → 134 → 137.

Khoảng trống liên quan: không có.
