# CR-012 — Chọn bộ thư viện giao diện: Tailwind CSS 4 + shadcn/ui + Radix UI

| Thuộc tính | Giá trị |
|---|---|
| Mã | CR-012 |
| Ngày | 2026-12-08 |
| Người yêu cầu | Chủ dự án: "Trước tiên thì migrate dùng cái này nha để tối ưu về màu sắc, hình ảnh, thiết kế đơn giản và tránh nhiều code" (08/12/2026) |
| Người phê duyệt | Chủ dự án, **đã duyệt** 08/12/2026 (§10) |
| Trạng thái | `APPROVED` 08/12/2026; triển khai theo W16 (WF-116…122) |
| Hiện trạng 08/12/2026 | W16 đã code (`IN_REVIEW`). Còn thiếu: file **ADR-013** (lựa chọn thư viện giao diện) chưa viết — cần chủ dự án duyệt nội dung. |
| Sửa đổi (nếu duyệt) | `apps/desktop` (package.json, vite.config.ts, tsconfig.json, `src/styles.css`, `src/components/*`, `src/components/ui/*` mới, `e2e/*` nếu cần); ADR mới **ADR-013** ghi lựa chọn thư viện giao diện (ADR-003 để "chọn trong spike"); `docs/workflow/audit-workflow-plan.md` (W16) |
| Không thay đổi | `spec.md`, `business-rules.md`, `plan.md`, ADR-001…012, golden fixtures; lõi Rust, IPC, `src/api.ts`, `src/lib/*` (logic hiển thị), mock; mọi phép tính tiền vẫn ở Rust |

## 1. Bối cảnh

- `plan.md` §3 (dòng "UI styling"): **Tailwind CSS + component library được chọn trong spike**. ADR-003: "Styling library will be selected during the UI prototype spike". Chưa có ADR nào chốt thư viện, nên CR này là quyết định đó; không trái `plan.md`.
- Hiện tại (đọc code 08/12/2026):
  - `src/styles.css` **3 716 dòng**, ~510 khối CSS viết tay; bảng màu là 21 biến CSS (`--paper`, `--ink`, `--accent` đỏ son, `--teal`, `--amber`, `--danger`…), có `@media` cho 980/720/520 px và `prefers-reduced-motion`.
  - `Select.tsx` (259 dòng): giữ `<select>` gốc làm nút, tự vẽ danh sách `role=listbox` / `role=option`, tối đa 5 dòng rồi cuộn (chủ dự án 06/12/2026), xử lý phím, cuộn, đổi cỡ cửa sổ. Dùng ở 13 tệp.
  - 7 hộp thoại tự viết (`role="dialog"` + `aria-modal`): `CriteriaModal`, `SourceSchemaModal`, `TableReconcileModal`, `SettingsModal`, `RunWorkflowModal`, `FileDetailModal`, `FindingPanel`; cộng popover "Giải thích", badge "Lần chạy", thanh bên trong `WorkflowEditor` / `WorkflowTab`. Mỗi cái tự làm Esc, trả con trỏ, khóa phím.
  - `ResultTable.tsx`: `<table>` tự vẽ, **chỉ vẽ 500 dòng đầu** (`MAX_ROWS`, ghi `shortcut:`), có nhóm tiêu đề và ký hiệu kết quả.
  - `WorkflowCanvas.tsx` / `WorkflowDiagram.tsx`: sơ đồ SVG tự vẽ (kéo, nối, phím mũi tên, hoàn tác).
  - Biểu tượng: SVG viết tay trong `Masthead`, `TechnicalToggle`.
  - Dữ liệu: `src/api.ts` (34 lệnh `invoke`, mỗi hàm chọn Tauri IPC hoặc mock trình duyệt); thành phần tự gọi trong `useEffect` (44 chỗ) và giữ trạng thái bằng `useState`. Không có `<form>`, không có biểu đồ.
  - Bundle hiện tại: `dist/assets` 516 KB (chưa nén).
  - Tauri CSP: `style-src 'self' 'unsafe-inline'` — đủ cho Radix (dùng thuộc tính `style`) và CSS tĩnh của Tailwind; không cần nới CSP.

## 2. Đề xuất: dùng gì, bỏ gì

| Nhóm | Thư viện trong danh sách | Đề xuất | Lý do ngắn |
|---|---|---|---|
| Style | Tailwind CSS 4 (+ `@tailwindcss/vite`) | **Dùng** | `plan.md` đã chọn Tailwind; thay dần 3 716 dòng CSS bằng lớp tiện ích theo một bảng màu |
| Thành phần | shadcn/ui | **Dùng** | Không phải gói npm: chép mã thành phần vào `src/components/ui/`, sửa được, không khóa phiên bản |
| Hành vi truy cập | Radix UI (`radix-ui`) | **Dùng** | Dialog, Popover, Select, Tooltip, Tabs có sẵn bàn phím / focus / ARIA; bỏ phần tự viết ở 7 hộp thoại + Select |
| Biểu tượng | Lucide React | **Dùng** | Thay SVG viết tay; chỉ đóng gói biểu tượng được import |
| Tiện ích của shadcn | `clsx`, `tailwind-merge`, `class-variance-authority` | **Dùng** (đi kèm shadcn) | Hàm `cn()` gộp lớp, biến thể nút / badge |
| Bảng dữ liệu | AG Grid Community **hoặc** TanStack Table | **TanStack Table + TanStack Virtual** | Headless → dùng chung màu Tailwind; bỏ được giới hạn 500 dòng nhờ Virtual. AG Grid có theme riêng (khó đồng màu), nặng hơn nhiều, nhiều tính năng mạnh nằm ở bản Enterprise trả phí |
| Trạng thái | Zustand | **Chưa dùng** | Trạng thái hiện là cục bộ từng màn; chưa thấy chỗ phải chia sẻ xuyên cây. Xem lại khi có nhu cầu thật |
| Đọc dữ liệu | TanStack Query | **Để sau, bước tùy chọn** (WF-123) | Gọn được 44 `useEffect` tải dữ liệu, nhưng đổi luồng dữ liệu là việc riêng, không liên quan màu sắc. Chỉ làm khi chủ dự án chọn |
| Biểu mẫu | React Hook Form + Zod | **Không dùng** | App không có biểu mẫu thường; các trình sửa (tiêu chí, bảng quyết định, nguồn) là cấu trúc lồng. Kiểm tra hợp lệ nằm ở Rust (`AGENTS.md` §10); Zod sẽ là bản kiểm tra thứ hai dễ lệch với lõi |
| Biểu đồ | Recharts **hoặc** ECharts | **Không dùng** | Không có biểu đồ nào trong app hay `spec.md` hiện tại. Nếu sau này cần: Recharts (nhẹ hơn, SVG, dễ đồng màu) |
| Sơ đồ quy trình | — | **Giữ SVG tự vẽ** | Chỉ đổi màu sang token chung; thay thư viện sơ đồ là việc khác, rủi ro cao |

## 3. Lý do cho từng phụ thuộc mới (`AGENTS.md` §2)

Số phiên bản / ngày cập nhật lấy bằng `npm view` ngày 08/12/2026. Tất cả chạy trong webview Tauri, không gọi mạng lúc chạy, không đọc tệp, không đụng dữ liệu kế toán.

| Gói | Vì sao cần | Giấy phép | Bảo trì (08/12/2026) | Ảnh hưởng bảo mật |
|---|---|---|---|---|
| `tailwindcss` 4.3.x, `@tailwindcss/vite` | Sinh CSS tiện ích từ token màu chung, thay CSS viết tay | MIT | Bản mới 07/12/2026; Tailwind Labs | Chỉ lúc build (có binary native của trình biên dịch); kết quả là CSS tĩnh, không chạy mã lúc dùng |
| `radix-ui` 1.8.x | Hành vi hộp thoại, popover, select, tooltip đúng chuẩn truy cập | MIT | Bản mới 07/12/2026; WorkOS | Mã chạy trong UI; không mạng; dùng `style` nội tuyến (CSP đã cho phép) |
| `lucide-react` 1.88.x | Biểu tượng thống nhất | ISC | Bản mới 05/12/2026 | Chỉ là SVG tĩnh |
| `clsx` 2.1.x | Ghép tên lớp (shadcn) | MIT | Ổn định, cập nhật 09/2026 | Hàm thuần, ~0,5 KB |
| `tailwind-merge` 3.7.x | Gộp lớp Tailwind trùng (shadcn `cn()`) | MIT | Bản mới 02/12/2026 | Hàm thuần |
| `class-variance-authority` 0.7.1 | Biến thể thành phần (shadcn) | Apache-2.0 | **Ít cập nhật** (bản cuối 11/2024), nhưng nhỏ, ổn định, shadcn vẫn dùng | Hàm thuần; nếu bỏ rơi có thể thay bằng vài dòng tự viết |
| `@tanstack/react-table` 9.3.x | Bảng kết quả: cột, nhóm tiêu đề, lọc (bước WF-120) | MIT | Bản mới 10/2026; TanStack | Headless, hàm thuần |
| `@tanstack/react-virtual` 3.14.x | Chỉ vẽ dòng đang thấy → bỏ giới hạn 500 dòng | MIT | Bản mới 03/12/2026 | Hàm thuần |
| shadcn/ui (mã chép vào repo) | Mẫu Button, Dialog, Select, Popover, Badge, Tooltip | MIT | — | Mã nằm trong repo, review như code mình. CLI `shadcn` chỉ dùng lúc dev qua `npx` (tải mã từ registry) hoặc chép tay; **không** thêm vào `package.json` |

Không thêm (theo đề xuất §2): `ag-grid-*` (MIT bản Community, ~nặng nhất danh sách), `zustand` (MIT), `@tanstack/react-query` (MIT, để sau), `react-hook-form` (MIT), `zod` (MIT), `recharts` (MIT), `echarts` (Apache-2.0).

## 4. Cách làm để app luôn chạy sau mỗi bước

1. **Không đổi màu.** Đưa 21 biến hiện có vào `@theme` của Tailwind và ánh xạ token shadcn (`--background`, `--foreground`, `--primary`, `--border`, `--ring`, `--destructive`…) về đúng biến đó. Giao diện mới dùng cùng giấy / mực / đỏ son; không đổi phong cách nếu chủ dự án không yêu cầu.
2. **Tồn tại song song.** Bước đầu chỉ import `tailwindcss/theme` + `tailwindcss/utilities`, **không** import preflight (reset CSS) — nếu không, preflight đổi lề / cỡ chữ của mọi màn chưa chuyển. Preflight bật ở bước dọn cuối (WF-122).
3. **Mỗi bước một nhóm thành phần, một commit**, chạy đủ `tsc`, `vitest`, `playwright`. Xóa khối CSS cũ của thành phần ngay trong commit chuyển nó.
4. **Giữ tên truy cập.** Hộp thoại giữ `aria-labelledby` cùng tiêu đề (e2e tìm `getByRole("dialog", { name: "Bộ tiêu chí kiểm tra" })`), nút giữ chữ hiện tại.
5. Alias `@/` → `src/` trong `tsconfig.json` + `vite.config.ts` (mã shadcn dùng alias này).

## 5. Các bước (task W16)

| Task | Nội dung | Phụ thuộc |
|---|---|---|
| WF-116 | Cài Tailwind 4 + `@tailwindcss/vite`, `radix-ui`, `lucide-react`, `clsx`, `tailwind-merge`, `class-variance-authority`; `components.json`, `src/lib/utils.ts` (`cn`), alias `@/`; token §4.1, không preflight; chuyển **một** thành phần (đề xuất: `SettingsModal` → shadcn `Dialog` — thử ngay phần khó nhất: portal, khóa focus, Esc, trả focus) | Duyệt CR-012 |
| WF-117 | `Button`, `Badge`, `Tooltip`; thay SVG biểu tượng viết tay (`Masthead`, `TechnicalToggle`, nút ×, hamburger) bằng Lucide. Không đụng SVG sơ đồ | WF-116 |
| WF-118 | Các hộp thoại còn lại → `Dialog`, mỗi commit một cái: `FileDetailModal`, `RunWorkflowModal`, `FindingPanel`, `SourceSchemaModal`, `TableReconcileModal`, `CriteriaModal` (có chế độ `embedded`, làm cuối) | WF-116 |
| WF-119 | `Select` → Radix Select, **giữ nguyên API** (`value`, `onChange({ target: { value } })`, con `<option>`) để 13 chỗ gọi không đổi; giữ tối đa 5 dòng rồi cuộn; giữ `role=combobox` / `listbox` / `option` và tên qua `<label>`; sửa hàm `pick` trong `e2e/*.e2e.ts` nếu cách mở khác | WF-116 |
| WF-120 | `ResultTable` → TanStack Table + Virtual; bỏ `MAX_ROWS = 500`; giữ ký hiệu kết quả có chữ cho trình đọc màn hình; logic lọc / nhóm vẫn ở `lib/resultTable.ts` | WF-116 |
| WF-121 | Popover "Giải thích", badge "Lần chạy" → `Popover`; thanh bên chi tiết bước / danh mục bước → `Sheet` không lớp mờ (giữ hành vi WF-042, WF-045: không làm mờ sơ đồ, vẫn thao tác được) | WF-116 |
| WF-122 | Bật preflight, xóa CSS không còn dùng, đo bundle trước / sau, ghi vào CR này | WF-117…121 |
| WF-123 | *(Tùy chọn, chỉ khi chủ dự án chọn Q-3)* TanStack Query cho các hàm đọc của `api.ts` | WF-122 |

## 6. Rủi ro

1. **e2e của Select.** 7/10 tệp e2e có hàm `pick` bấm `getByRole("combobox", { name })` rồi `getByRole("listbox").getByRole("option", …)`. Radix Select có cả ba vai trò, nhưng nút là `<button>` chứ không phải `<select>` gốc, và cách mở / gõ tìm khác. WF-119 phải giữ vai trò + tên, hoặc sửa `pick` trong cùng commit. Test không được nới để qua.
2. **Bàn phím / truy cập.** Hành vi tự viết đã được chủ dự án chỉnh (5 dòng rồi cuộn; danh sách không đóng khi ô chữ tự cuộn — WF-091; trả focus về nút mở; phím trong modal không lan ra sơ đồ — WF-048). Radix có hành vi mặc định khác (vd. Select gõ chữ để nhảy; Dialog khóa cuộn trang). Mỗi bước kiểm lại bằng tay các hành vi này và ghi vào báo cáo.
3. **Hộp thoại không chặn.** Popover "Giải thích" và thanh bên cố ý không làm mờ, vẫn bấm được sơ đồ. Radix Dialog mặc định là modal → phải dùng `modal={false}` / Popover, không dùng Dialog cho các chỗ này.
4. **Preflight.** Bật sớm làm đổi giao diện các màn chưa chuyển → để đến WF-122.
5. **Bundle.** Thêm Radix + Tailwind + TanStack làm bundle lớn lên (app desktop, tải từ đĩa, ảnh hưởng nhỏ). Bỏ CSS cũ bù lại một phần. Đo ở WF-116 và WF-122; không có ngưỡng được duyệt → chỉ báo số, không chặn.
6. **Hai hệ style cùng lúc** trong thời gian chuyển: dễ lẫn. Quy ước: thành phần đã chuyển không dùng lớp CSS cũ; CSS cũ của nó bị xóa cùng commit.
7. **Chuỗi cung ứng.** Thêm ~8 gói trực tiếp (Radix kéo theo nhiều gói con). Khóa bằng `package-lock.json`, chạy `npm audit` mỗi bước thêm gói.

## 7. Câu hỏi cho chủ dự án

| # | Câu hỏi | Phương án | Đề xuất của agent |
|---|---|---|---|
| Q-1 | Duyệt dùng Tailwind 4 + shadcn/ui + Radix + Lucide (§2)? | Có / Không / Sửa | Có |
| Q-2 | Bảng dữ liệu | **A.** TanStack Table + Virtual. **B.** AG Grid Community | A |
| Q-3 | Zustand, TanStack Query, React Hook Form, Zod, biểu đồ | **A.** Không dùng bây giờ; TanStack Query là bước tùy chọn WF-123. **B.** Dùng cả bộ như danh sách ban đầu | A |
| Q-4 | Màu sắc | **A.** Giữ bảng màu giấy / mực / đỏ son hiện tại, chỉ thống nhất cách dùng. **B.** Đổi sang bảng màu mặc định của shadcn (xám trung tính) | A — app đã có nhận diện riêng; đổi màu là quyết định thiết kế riêng |
| Q-5 | Thành phần chuyển ở bước đầu (WF-116) | `SettingsModal` → Dialog / `Badge` (rủi ro thấp nhất) / khác | `SettingsModal` |

## 8. Kiểm thử

- Mỗi bước: `npx tsc --noEmit`, `npx vitest run`, `npx playwright test` (cổng 1440) đều xanh; không sửa kỳ vọng e2e trừ hàm `pick` ở WF-119 (ghi rõ lý do).
- Kiểm tra tay trên bản trình duyệt ở 1280 px và 375 px: mở / đóng bằng Esc và ×, focus trả về nút mở, Tab không thoát khỏi hộp thoại, danh sách 5 dòng rồi cuộn.
- Không đụng Rust → không cần `cargo` trừ khi bước nào chạm `src-tauri`.

## 9. Ảnh hưởng

- Kế toán / thuế: **không** — không đổi phép tính, quy tắc, ngưỡng, dữ liệu.
- Tương thích ngược: dữ liệu, IPC, cấu hình đã lưu không đổi.
- Di chuyển dữ liệu: không.
- Quyết định kiến trúc: sau khi duyệt, viết ADR-013 (thư viện giao diện) trỏ về CR này.

## 10. Quyết định của chủ dự án (08/12/2026)

| # | Quyết định |
|---|---|
| Q-1 | **Duyệt** Tailwind 4 + shadcn/ui + Radix + Lucide |
| Q-2 | **A.** TanStack Table + TanStack Virtual (không dùng AG Grid) |
| Q-3 | **A.** Chưa dùng Zustand, TanStack Query, React Hook Form, Zod, thư viện biểu đồ; WF-123 vẫn là bước tùy chọn |
| Q-4 | **A.** Giữ bảng màu hiện tại (giấy / mực / đỏ son) |
| Q-5 | `SettingsModal` → `Dialog` ở WF-116 |

## 11. WF-116 đã làm (08/12/2026)

- **Gói thêm:** `radix-ui`, `lucide-react`, `clsx`, `tailwind-merge` (chạy); `tailwindcss`, `@tailwindcss/vite` (chỉ lúc build). `class-variance-authority` **chưa thêm**: chưa có thành phần nào cần biến thể, dời sang WF-117 (`Button`). `npm audit`: 0 lỗ hổng.
- **Cấu hình:** `vite.config.ts` (plugin Tailwind, alias `@` → `/src`), `tsconfig.json` (`paths`), `components.json` (shadcn), `src/lib/utils.ts` (`cn`).
- **`src/app.css`** thay `styles.css` làm điểm vào: `@layer theme, legacy, utilities`; `styles.css` nằm trong lớp `legacy` nên lớp tiện ích luôn thắng ở thành phần đã chuyển; không preflight. `@theme inline` đưa 17 màu hiện có + tên shadcn (`background`, `foreground`, `card`, `muted`, `border`, `input`, `ring`, `primary`, `destructive`) về đúng biến cũ. `accent` giữ nghĩa đỏ son của app (không phải "accent" của shadcn).
- **`src/components/ui/dialog.tsx`** (shadcn Dialog trên Radix): `DialogContent` (lớp phủ + khung giữa trang), `DialogHeader`, `DialogTitle`, `DialogCloseButton` (Lucide `X`, tên truy cập do nơi gọi đặt). Bấm ra ngoài **không** đóng (trình sửa bên trong có thể chưa lưu; danh sách Select nằm ngoài khung). Esc đóng hộp thoại, trừ khi danh sách Select đang mở.
- **`SettingsModal`** dùng `Dialog`: bỏ `createPortal`, `role` / `aria-modal` / xử lý Esc / focus tự viết; bố cục bằng lớp Tailwind; xóa 7 khối CSS `.settings-modal|layout|nav|content|pickers|reads` khỏi `styles.css` (`.settings-embed*` còn dùng ở `CriteriaModal`, `TableReconcileModal`).
- **`Select`** (sửa kèm, lỗi thật tìm thấy khi thử tay): Radix nghe Esc ở pha capture trên `document` và gọi `preventDefault`, nên Select bỏ qua phím → danh sách không đóng, hộp thoại cũng không đóng. Nay Esc khi danh sách mở luôn chỉ đóng danh sách. `.select-list` thêm `pointer-events: auto` (Radix đặt `pointer-events: none` cho `body` khi mở hộp thoại).
- **Bundle** (`vite build`): CSS 46,54 → 53,69 kB (gzip 9,70 → 11,31); JS 475,71 → 551,69 kB (gzip 135,33 → 161,97). Vite cảnh báo khối > 500 kB (chỉ cảnh báo).
- **Kiểm thử:** `tsc --noEmit` sạch; vitest 166/166; Playwright 28/28 (thêm `e2e/settings-dialog.e2e.ts`, 2 test: focus vào ×, Esc đóng danh sách rồi mới đóng hộp thoại, bấm ra ngoài không đóng; test Esc **hỏng** khi chạy với `Select.tsx` cũ). Thử tay trên bản trình duyệt (1280 px): giao diện như cũ, focus vào "Đóng cài đặt" khi mở.
- **Chưa làm / chưa kiểm:** chưa chạy trong app desktop Tauri; chưa thử 375 px (CSS cũ cũng không có quy tắc hẹp cho hộp thoại này); chưa viết ADR-013.

## 12. WF-117…122 đã làm (08/12/2026)

| Task | Trạng thái | Đã làm | Lệch so với §5 / ghi chú |
|---|---|---|---|
| WF-117 | IN_REVIEW | `ui/button.tsx` (2 biến thể), `Badge` bằng lớp Tailwind, `ui/tooltip.tsx`; 55 chỗ `button button-*` → `<Button>`; Lucide cho bánh răng, nút ×, hamburger / "fries", nút "Kỹ thuật". Xóa CSS `.button*`, `.badge*` và các lớp đi kèm | Không thêm `class-variance-authority`: 2 biến thể dùng một bảng lớp là đủ (`shortcut:` trong code) |
| WF-118 | IN_REVIEW | `FileDetailModal`, `RunWorkflowModal`, `SourceSchemaModal` → `Dialog`; `FindingPanel` → `SheetContent` (bên phải); `TableReconcileModal`, `CriteriaModal` → `DialogFrame` (có chế độ `embedded`). `DialogContent` chặn phím lan ra sơ đồ (WF-048). Xóa CSS `wf-modal-*`, `settings-embed*`, `finding-*` | e2e: bộ chọn `.wf-modal-foot` → `footer` (đổi bộ chọn, không đổi kỳ vọng) |
| WF-119 | IN_REVIEW | `Select` trên Radix Select, giữ API (`value`, `onChange({ target: { value } })`, con `<option>`): 46 chỗ gọi không đổi. Giá trị rỗng đi qua Radix bằng khóa riêng (`toItem` / `fromItem`, có test). Tối đa 5 dòng rồi cuộn; giá trị hiện tại ở `data-value`. CSS: `select` → `.select-trigger`; xóa `.select-list`; bỏ ngoại lệ Select tự viết trong `dialog.tsx` (Radix đóng lớp trên cùng trước) | Chủ dự án chọn **B** (08/12/2026), cho phép sửa e2e ngoài `pick` — xem dưới |
| WF-120 | IN_REVIEW | `ResultTable` dùng TanStack Virtual (`useVirtualRows`): chỉ vẽ các nhóm dòng đang thấy; bỏ `MAX_ROWS = 500` và dòng "Đang hiện" | **Không** thêm TanStack Table: lọc / nhóm đã nằm ở `lib/resultTable.ts`, bảng chỉ cần ảo hóa. Chưa có test tự động cho > 500 dòng (vitest không có DOM; dữ liệu xem trước chỉ 5 dòng) |
| WF-121 | IN_REVIEW | `ui/popover.tsx`; "Giải thích" và danh sách "Lần chạy" → Radix Popover (không modal, Esc / bấm ngoài đóng, focus trả về nút mở). Xóa CSS `.wf-popover` (khối vị trí), `.wf-runs-popover` | Thanh bên **giữ** `<aside>` hiện có: đã không có lớp mờ và không chặn sơ đồ. Radix Dialog `modal={false}` đóng khi bấm ra ngoài → kéo bước từ danh mục vào sơ đồ sẽ đóng danh mục, trái WF-042 |
| WF-122 | IN_REVIEW | Bật preflight ở lớp `base`, **dưới** `legacy`. So style tính toán từng phần tử khi bật / tắt preflight trên màn chính, danh sách lần chạy, màn lần chạy, trình sửa: chỉ lệch ở `h3`, `h4`, `ul`, `select` gốc → đặt lại mặc định trình duyệt cho 4 thẻ này trong `styles.css` (ghi chú WF-122). Xóa 182 khối CSS không còn lớp nào dùng (màn nhập / đối soát cũ đã gỡ ở CR-011): `styles.css` 3 396 → 2 170 dòng | `select` gốc nay viền `--rule-strong` thay viền xám của trình duyệt; chữ trong `select` theo cỡ chữ app (14 px thay 13,3 px) |
| WF-123 | Không làm | — | Tùy chọn, Q-3 = A |

**Bundle** (`vite build`, chưa nén / gzip):

| | Sau WF-116 | Trước preflight (sau WF-121) | Sau WF-122 |
|---|---|---|---|
| CSS | 53,69 / 11,31 kB | 55,83 / 11,87 kB | **44,64 / 10,21 kB** |
| JS | 551,69 / 161,97 kB | 657,18 / 195,94 kB | 657,18 / 195,94 kB |

JS tăng chủ yếu do Radix Popover / DropdownMenu / Tooltip và TanStack Virtual. Không có ngưỡng được duyệt → chỉ báo số (§6.5).

**WF-119 — chủ dự án chọn B (08/12/2026).** Lý do cần chọn (giữ để tra lại): Khoảng 40 kiểm tra e2e dựa vào `<select>` gốc (`toHaveValue` theo giá trị option, `locator("option")` khi danh sách đóng). Radix Select: nút mở là `<button>`, và **cấm** mục có giá trị rỗng (app có 28 chỗ `<option value="">`, ví dụ "— chọn —"). §8 chỉ cho sửa hàm `pick` và cấm nới test.

| Phương án | Hệ quả |
|---|---|
| **A. Giữ `Select` hiện tại** (đề xuất) | Đã đủ: 5 dòng rồi cuộn, vai trò `combobox` / `listbox` / `option`, Esc đúng (WF-116). Không đổi test. Đóng WF-119 là "không làm" |
| B. Chuyển Radix Select | Đổi giá trị rỗng thành mã riêng ở 28 chỗ gọi; viết lại ~40 kiểm tra e2e sang `toHaveText` / `aria-*`. Cần chủ dự án cho phép sửa e2e ngoài `pick` |

**WF-119 — e2e đã sửa** (cùng kiểm tra, chỉ đổi cách đọc; không bỏ kiểm tra nào):

- `toHaveValue(x)` trên Select → `toHaveAttribute("data-value", x)` (35 chỗ). `toHaveValue` trên ô nhập chữ giữ nguyên.
- `locator("option", …)` trên `<select>` đóng → `e2e/select.ts`: `expectOption` / `expectNoOption` / `optionTexts` mở danh sách, đọc, đóng bằng Esc. `expectNoOption` chờ danh sách có mục rồi mới kiểm "không có", để không qua dễ dãi.
- `option:checked` → chữ trên nút Select.
- `vitest`: bỏ test `movesTrigger` (hàm đã xóa: Radix khóa cuộn khi danh sách mở, lỗi WF-091 không còn chỗ xảy ra); thêm test `toItem` / `fromItem`.
- Bundle sau WF-119: CSS 45,20 / 10,35 kB; JS 673,50 / 200,32 kB.

**Kiểm thử (sau WF-119):** `tsc --noEmit` sạch; vitest 166/166; Playwright 30/30. Thử tay trên bản trình duyệt: danh sách mở dưới nút, dấu ✓ ở mục đang chọn. Hành vi khác trước: gõ chữ khi danh sách mở thì nhảy tới mục bắt đầu bằng chữ đó (mặc định Radix).

**Kiểm thử (sau WF-122):** `tsc --noEmit` sạch; vitest 166/166; Playwright 30/30. Chưa chạy trong app desktop Tauri; chưa thử 375 px.
