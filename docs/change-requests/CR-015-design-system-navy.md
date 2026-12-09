# CR-015 — Hệ thiết kế mới (Navy / Blue) cho mọi màn hình

| Thuộc tính     | Giá trị                                                                                                             |
| -------------- | ------------------------------------------------------------------------------------------------------------------- |
| Ngày           | 09/12/2026                                                                                                          |
| Người yêu cầu  | Chủ dự án                                                                                                           |
| Trạng thái     | `APPROVED` 09/12/2026 (chủ dự án: "Duyệt, làm WF-130") → W18 (WF-130…137)                                           |
| Thay thế       | Bảng màu "giấy / mực / đỏ rượu" của `styles.css` (giữ ở CR-012 Q-4)                                                 |
| Không thay đổi | `spec.md`, `business-rules.md`, ADR, lõi Rust, hợp đồng IPC, dữ liệu đã lưu. Tailwind 4 + Radix (CR-012) giữ nguyên |

## 1. Yêu cầu

Chủ dự án (09/12/2026): mọi màn hình đang "toàn màu vàng khè"; đổi sang bảng màu dưới đây, thiết kế lại cho chuẩn và đẹp hơn, sửa luôn màn xem lần chạy.

| Vai trò             | Màu       |
| ------------------- | --------- |
| Navy                | `#172B4D` |
| Blue                | `#2563EB` |
| Background          | `#F8FAFC` |
| Surface             | `#FFFFFF` |
| Thu / Có (tiền vào) | `#16A34A` |
| Chi / Nợ (tiền ra)  | `#DC2626` |
| Cảnh báo            | `#D97706` |
| Trung tính          | `#64748B` |

**Nghĩa Nợ / Có (chủ dự án chốt 09/12/2026):** cặp "Có = tiền vào, Nợ = tiền ra" là **cách đọc sao kê ngân hàng** (phía ngân hàng). Chỉ dùng nhãn Nợ / Có ở dữ liệu ngân hàng (CR-017). Dữ liệu của chính doanh nghiệp (KiotViet) dùng nhãn **Thu / Chi**, không dùng Nợ / Có.

## 2. Hướng thiết kế

Đây là công cụ rà soát sổ sách, người dùng ngồi lâu trước bảng số. Mục tiêu: **bình tĩnh, rõ, số dễ dò**. Màu chỉ để mang nghĩa, không để trang trí.

- **Một điểm nhấn duy nhất:** thanh bên trái màu Navy (danh sách quy trình, menu tài khoản). Mọi thứ còn lại là nền `#F8FAFC` + mặt trắng.
- **Blue chỉ cho hành động và lựa chọn:** nút chính, ô đang chọn, viền focus, cạnh nối trên sơ đồ đang chọn. Không dùng Blue cho chữ thường hay nền lớn.
- **Màu nghĩa chỉ ở chỗ có nghĩa:** số tiền vào / ra, kết quả kiểm tra. Không bao giờ chỉ dựa vào màu: luôn kèm dấu (+ / −), nhãn chữ hoặc biểu tượng.
- **Bỏ:** nền vân giấy, gradient tròn, font serif tiêu đề, bóng đổ dày, viền đôi.

### 2.1. Token

Thay `:root` trong `styles.css`, map lại `@theme inline` trong `app.css`. Tên token mới theo vai trò; tên cũ (`--paper`, `--ink`, `--accent`…) giữ tạm làm bí danh trỏ sang token mới để không phải sửa hết CSS cũ trong một commit, xóa ở WF-137.

| Token              | Giá trị                   | Dùng cho                                      |
| ------------------ | ------------------------- | --------------------------------------------- |
| `--bg`             | `#F8FAFC`                 | Nền ứng dụng, nền canvas sơ đồ                |
| `--surface`        | `#FFFFFF`                 | Bảng, hộp thoại, thẻ bước                     |
| `--surface-sunken` | `#F1F5F9`                 | Đầu bảng, ô chỉ đọc, dòng chẵn khi bật kẻ sọc |
| `--navy`           | `#172B4D`                 | Thanh bên, tiêu đề màn, chữ chính             |
| `--navy-soft`      | `#334766`                 | Chữ phụ trên nền trắng                        |
| `--blue`           | `#2563EB`                 | Nút chính, lựa chọn, focus                    |
| `--blue-wash`      | `#EFF4FF`                 | Nền dòng / bước đang chọn                     |
| `--line`           | `#E2E8F0`                 | Viền, kẻ bảng                                 |
| `--line-strong`    | `#CBD5E1`                 | Viền ô nhập                                   |
| `--neutral`        | `#64748B`                 | Chữ mờ, trạng thái "Không xác định", "Bỏ qua" |
| `--in`             | `#16A34A` / nền `#ECFDF3` | Thu / Có, kết quả Đạt                         |
| `--out`            | `#DC2626` / nền `#FEF2F2` | Chi / Nợ, lỗi chặn                            |
| `--warn`           | `#D97706` / nền `#FFFBEB` | Chênh lệch cần kiểm tra, cảnh báo nhập        |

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

> Bổ sung 09/12/2026: §5 thay §3.1. Task WF-160…166 ở §5.6.

| ID     | Việc                                                                                                                                   | Nghiệm thu                                                 |
| ------ | -------------------------------------------------------------------------------------------------------------------------------------- | ---------------------------------------------------------- |
| WF-130 | Token mới (§2.1), font (§2.2), bí danh tên cũ; bỏ nền vân giấy                                                                         | Mọi màn đổi màu không vỡ bố cục; vitest + e2e hiện có xanh |
| WF-131 | `Button`, `Badge`, `Tooltip`, `Dialog`, `Select`, `Popover` theo token mới; biến thể Badge theo nghĩa (`in`, `out`, `warn`, `neutral`) | Ảnh chụp từng biến thể; tương phản ≥ 4.5:1                 |
| WF-132 | Thanh công cụ tab Quy trình thành 2 tầng (§5.1, chủ dự án 09/12/2026); thanh bên chuyển sang WF-166                                    | e2e quản lý quy trình, bố cục màn xanh                     |
| WF-133 | Sơ đồ §3.4                                                                                                                             | e2e sơ đồ xanh                                             |
| WF-134 | Màn xem lần chạy §3.2 + WF-129 (chỗ không xác định của bước dừng)                                                                      | Mở lần chạy cũ đúng số liệu; lọc theo chip / bước; e2e mới |
| WF-135 | Hộp thoại §3.3 (5 hộp)                                                                                                                 | e2e các hộp xanh                                           |
| WF-136 | Hàm định dạng số có dấu + màu nghĩa (`formatMoney` mở rộng, không tính toán ở UI)                                                      | vitest dấu / 0 / trống / âm                                |
| WF-137 | Xóa bí danh tên cũ và CSS thừa; đo bundle; tài liệu thử tay `manual-test-WF-130.md`                                                    | Không còn `--paper*`, `--ink*`, `--accent*` trong mã       |

Thứ tự: 130 → 131 → 136 → (132, 133, 135 song song được) → 134 → 137.

Khoảng trống liên quan: không có.

## 5. Bổ sung 09/12/2026 — cấu trúc trang Quy trình

Chủ dự án gửi hai đề xuất trong ngày (kèm ảnh tham khảo một trình dựng quy trình: thanh bên trắng, sơ đồ giữa, thuộc tính bên phải). §5 thay §3.1; §3.2 (màn lần chạy), §3.3, §3.4 giữ nguyên.

### 5.1. Bước trung gian đã làm (WF-132)

Thanh công cụ một hàng thành hai tầng: tầng 1 chọn quy trình + "⋯" + "Quy trình mới"; tầng 2 (nền chìm) chọn phiên bản, nhãn "Đang xem vN", "Có bản nháp", Sửa / Tạo phiên bản mới, Kỹ thuật bên phải. Chạy vN là nút chính duy nhất, ở thanh ngay trên sơ đồ, kèm dòng "Đang chọn phiên bản vN để thực thi". Khi WF-161 xong, tầng 2 thành tab Phiên bản / Sơ đồ.

### 5.2. Ba khái niệm, tách rõ trên giao diện

| Khái niệm | Là gì                                                         | Ở đâu                               |
| --------- | ------------------------------------------------------------- | ----------------------------------- |
| Quy trình | Định danh: tên, mã (`key`), trạng thái Đang dùng / Đã lưu trữ | Trang danh sách, đầu trang chi tiết |
| Phiên bản | Một sơ đồ đã lưu, không sửa được (CR-005, CR-007)             | Tab Phiên bản, tab Sơ đồ            |
| Lần chạy  | Một lần thực thi một phiên bản                                | Tab Lịch sử, màn lần chạy (§3.2)    |

### 5.3. Điều hướng

```
Thanh bên: Quy trình · Cài đặt (· Lần chạy cùng WF-165)   (WF-166)
Quy trình → [tìm / lọc] → thẻ quy trình ─┬─ Chạy (hộp Chạy hiện có)
                                         └─ Mở → trang chi tiết
Trang chi tiết: Quy trình / Tên quy trình            [Chạy vN] [⋯]
  Tổng quan | Sơ đồ | Phiên bản | Lịch sử
  Sơ đồ → Sửa → bản nháp của phiên bản (CR-007) → Lưu → phiên bản mới
  Phiên bản → Tạo phiên bản mới / Khôi phục
  Lịch sử → mở một lần chạy (§3.2)
```

### 5.4. Từng phần

- **Thanh bên trái** trắng, viền phải `--line`; mục đang chọn nền `--blue-wash`, chữ Blue (như ảnh tham khảo). Tên app + biểu tượng Navy ở đầu, menu tài khoản ở chân. Thay Masthead.
- **Trang danh sách:** ô tìm theo tên / mã, lọc "Hiện đã lưu trữ". Mỗi thẻ: tên, mã, phiên bản mới nhất, lần chạy gần nhất (ngày + trạng thái). Chủ dự án 09/12/2026: bấm cả thẻ để vào trang chi tiết, không có nút Chạy / Mở trên thẻ; thanh bên thu gọn được; trang chi tiết không lề, sơ đồ chiếm hết phần còn lại.
- **Đầu trang chi tiết:** đường dẫn "Quy trình / Tên", tên + mã, nhãn trạng thái, nút chính **Chạy vN** (vN = phiên bản đang chọn), menu ⋯: Đổi tên, Nhân bản, Tạo phiên bản mới, Lưu trữ / Đưa lại.
- **Tổng quan:** trái là thông tin chung (mã, mô tả, ngày tạo, người tạo = "Người dùng cục bộ" vì chưa có tài khoản — G-3); phải là thống kê: số lần chạy, tỷ lệ lần chạy xong không lỗi, thời gian chạy trung bình. Số đếm lấy từ lõi, giao diện chỉ hiện.
- **Sơ đồ:** trái danh mục bước (kéo vào sơ đồ), giữa sơ đồ, phải thuộc tính bước đang chọn; thanh trên sơ đồ: phóng to / thu nhỏ / vừa khung, hoàn tác / làm lại (đã có), Lưu. Phiên bản cũ chỉ xem; nút Sửa mở bản nháp.
- **Phiên bản:** bảng Phiên bản / Trạng thái (Mới nhất, Đã lưu, Có bản nháp) / Ngày lưu / Ghi chú / Thao tác. Mới nhất: Xem, Sửa. Bản cũ: Xem, **Khôi phục** = tạo phiên bản mới chép từ bản đó (WF-102), không ghi đè, không xóa.
- **Lịch sử:** danh sách lần chạy của mọi phiên bản (cột phiên bản), lọc theo trạng thái; bấm mở màn §3.2. Thay popover "Chưa có lần chạy" trên sơ đồ.

### 5.5. Câu hỏi cần chốt

| Q   | Câu hỏi                                                                                                           | Đề xuất                                                                                                                                                                              |
| --- | ----------------------------------------------------------------------------------------------------------------- | ------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------ |
| Q-1 | Đề xuất "bản nháp cho phép thử nghiệm trước khi tạo phiên bản" mở lại "chạy thử" đã bỏ ở CR-005 Q-2 (chạy là lưu) | Không mở lại: "thử nghiệm" = **xem trước** trên tệp thật ở từng hộp cấu hình (đã có), không ghi lần chạy. Muốn chạy thử cả sơ đồ thì cần CR riêng — **Chốt 09/12/2026** theo đề xuất |
| Q-2 | "Danh mục" quy trình chưa có trong dữ liệu                                                                        | Bỏ khỏi Tổng quan; thêm sau nếu cần (cần migration) — **Chốt 09/12/2026** theo đề xuất                                                                                               |

### 5.6. Task

| ID     | Việc                                                                                                                              | Nghiệm thu                                    |
| ------ | --------------------------------------------------------------------------------------------------------------------------------- | --------------------------------------------- |
| WF-160 | Lõi: lệnh thống kê một quy trình (số lần chạy theo trạng thái, thời gian trung bình) và lần chạy gần nhất cho danh sách           | Test Rust trên lần chạy mẫu                   |
| WF-161 | Trang chi tiết: đầu trang + 4 tab; giữ đường dẫn quy trình / phiên bản / tab khi quay lại                                         | e2e điều hướng; e2e hiện có viết lại theo tab |
| WF-162 | Tab Tổng quan                                                                                                                     | e2e số liệu khớp dữ liệu mẫu                  |
| WF-163 | Tab Sơ đồ: bố cục 3 vùng, thanh phóng to / hoàn tác / Lưu                                                                         | e2e trình sửa xanh                            |
| WF-164 | Tab Phiên bản + Khôi phục                                                                                                         | e2e: khôi phục v1 tạo v(n+1) giống v1         |
| WF-165 | Tab Lịch sử, giữ popover lần chạy trên sơ đồ nhưng không để ở giữa mà ở top right corner trong canvas có margin top và right 1rem | e2e mở lần chạy cũ                            |
| WF-166 | Thanh bên + trang danh sách (tìm, lọc, thẻ, Chạy / Mở); thay Masthead                                                             | e2e tạo / mở / chạy từ thẻ                    |

Thứ tự: 160 → 166 → 161 → (162, 163, 164, 165). WF-133 (thẻ bước) và WF-134 (màn lần chạy) làm trong 163 / 165 cho khỏi sửa hai lần.
