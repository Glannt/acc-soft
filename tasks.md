# TASKS — PHẦN MỀM RÀ SOÁT HÓA ĐƠN KIOTVIET

| Thuộc tính | Giá trị |
|---|---|
| Phiên bản | 1.0.0 — chỉ việc còn mở |
| Ngày | 17/12/2026 |
| Thay thế | `tasks.md` 0.1.0 (backlog Phase 0–7). Việc đã xong: `docs/history.md` |
| Đầu vào | `spec.md` 1.0.0, `plan.md` 1.0.0 |

---

## 1. Quy ước

**Trạng thái:** `TODO` · `READY` · `IN_PROGRESS` · `BLOCKED` (thiếu quyết định / dữ liệu) · `IN_REVIEW` (đã code, chờ chủ dự án thử) · `DONE`.
**Ưu tiên:** `P0` chặn phát hành · `P1` cần cho MVP · `P2` sau MVP · `P3` tương lai.

Trước khi code: đọc `AGENTS.md`, `spec.md`, `plan.md`, task này; nêu điểm mơ hồ; nêu tệp sẽ sửa và cách test. Thiếu quyết định kế toán → `BLOCKED`, không đoán.

**Xong (`DONE`)** khi: đạt tiêu chí của task; có test tự động; `cargo fmt --check`, clippy `-D warnings`, `cargo test --workspace`, `npm run build`, `npm test`, e2e liên quan đều qua; không phá golden / regression; tài liệu cập nhật (`spec.md` nếu đổi hành vi, `docs/history.md` khi xong).

Việc đổi hành vi, công thức, phạm vi, quyền, dữ liệu → CR mới trong `docs/change-requests/`, ghi vào `docs/history.md` khi duyệt.

## 2. Chờ kế toán / chủ dự án

| ID | Việc | Ưu tiên | Trạng thái | Nguồn |
|---|---|---|---|---|
| G-2 | Kế toán xác nhận luật mẫu và golden data (BC, DG, SALE R1–R3; DISC-008/009/011/012). Chưa xong thì không production-ready | P0 | `BLOCKED` | `business-rules.md`, CR-004, CR-014 |
| WF-175 | Fixture một tháng / một năm với kết quả kỳ vọng được duyệt | P0 | `BLOCKED` (G-2) | CR-018 |
| TOT-008 | Golden fixture Tính tổng | P1 | `BLOCKED` (Q-34.5) | CR-034 |
| WF-195 | Phép so tự báo dùng chính thức sau golden test | P1 | `BLOCKED` | CR-022 |
| WF-212 | Chia nhóm phép so đúng nghiệp vụ cho bộ `hdct_bc_theo_don` | P2 | `BLOCKED` (Q-29.4) | CR-029 |
| CR-037 | Đối soát đọc theo dòng, "tổng theo mã" trong phép so, bỏ mục "Chỉ có ở một tệp" (REC-001…005) | P1 | `BLOCKED` (Q-37.1…4) | CR-037 |
| CR-031 | Đồng bộ cấu hình lên cloud | P3 | `BLOCKED` (Q-31.1…6) | CR-031 |

Câu hỏi còn mở khác: `docs/history.md` §11.1.

## 3. Đang làm / chờ thử

| ID | Việc | Ưu tiên | Trạng thái | Nguồn |
|---|---|---|---|---|
| CR-038 | Báo cáo cuối ngày: nhận 2 mẫu, nhiều bảng tự gom, chọn bảng ở các bước, giao diện cột (DRT-001…007). Còn thiếu so với §3.3: cột "Cột Excel" (khác theo mẫu) và vài dòng đầu khi đọc thử | P1 | `IN_REVIEW` | CR-038 |
| TOT-004 | Lần chạy đã lưu giữ bảng Tính tổng | P1 | `TODO` | CR-034 |
| TOT-007 | Bản xem trước trên trình duyệt tính tổng khi chạy thử; tóm tắt bước "n tổng" | P2 | `TODO` | CR-034 |
| TOT-001 | Chốt Q-34.2 (bảng rỗng), Q-34.3 (cơ sở VAT), Q-34.4 | P1 | `BLOCKED` | CR-034 |
| CR-033 | Thư viện tiêu chí, quy tắc lồng (thẻ phẳng, kéo thả) | P1 | `IN_REVIEW` | ADR-016 |
| CR-036 | Hộp Đối soát theo bước, toast | P2 | `IN_REVIEW` | history §4, §8 |
| LIC-002…007 | Giấy phép offline trong app | P0 | `IN_REVIEW` | CR-020, ADR-015 |
| LIC-008, PSH-100/101 | Phát hành qua PSH, manifest ký (trừ ghim app) | P0 | `IN_REVIEW` | CR-020 §4, ADR-015; PSH: PortableSoftwareHub#1 |
| CR-039 | Đăng nhập một lần qua launcher; quản trị tài khoản, key kích hoạt, khóa phát hành trong PSH (PK-10…13, PSH-104, PSH-110…116, LIC-020…024) | P0 | `IN_PROGRESS` (CR `APPROVED` 17/12/2026); từng phần ở các dòng dưới | CR-039 |
| PK-10…13 | Worker: `portal:products`, `/v1/admin/products`, key kích hoạt + `/v1/activate`, tạo tài khoản kèm vai trò mẫu, test, README | P0 | `DONE` (portal-kit#2; deploy Cloudflare 17/12/2026, migration 0002) | CR-039 §5 |
| PSH-110…112, PSH-114 | Đăng nhập bắt buộc ở launcher, kích hoạt bằng key, giao vé / đăng xuất cả app, thông báo lỗi tiếng Việt | P0 | `IN_REVIEW` (PortableSoftwareHub#6, chưa thử giao diện thật) | CR-039 §5 |
| PSH-104, PSH-113 | Trang Quản trị: Tài khoản, Sản phẩm, khóa phát hành | P0 | `IN_REVIEW` (PortableSoftwareHub#7, chưa thử với Worker thật) | CR-039 §5 |
| PSH-115 | Bộ cài và trang tải launcher (GitHub Release); phải phát hành trước bản acc-soft có LIC-020 | P0 | `TODO` | CR-039 §5 |
| PSH-105 | Hướng dẫn vận hành (giữ khóa gốc, đổi khóa Worker, thêm app; theo CR-039) | P0 | `TODO` | CR-020 §4, CR-039 §5 |
| PSH-116 | Ký manifest trong launcher | P2 | `TODO` | CR-039 §4.3 |
| LIC-020…022 | acc-soft: bỏ LoginScreen, màn hình chờ, theo dõi hộp thư, `psh-portal.signout`, bỏ Đăng xuất | P0 | `IN_REVIEW` (#41) | CR-039 §5 |
| LIC-023 | Thẻ Tổng quan hiện đúng người tạo quy trình | P0 | `IN_REVIEW` (#42) | CR-039 §5 |
| LIC-024 | CR-020 bản 4, ADR-015 sửa đổi 3; hướng dẫn người dùng ở `glannt-docs` còn mở | P0 | `DONE` phần tài liệu acc-soft; hướng dẫn người dùng `TODO` | CR-039 §5 |
| PK-20 | Worker: migration `0003`, sáu endpoint `/v1/transfers/*`, test trên `MemStore` và D1 local | P1 | `DONE` (portal-kit#3; migration `0003` và deploy Cloudflare 22/12/2026) | CR-040 §7 |
| CPY-001…003 | Gửi và nhận bản sao quy trình: lõi `workflow_copy.rs`, lệnh `transfers.rs`, hộp gửi, màn Được gửi, công tắc | P1 | `DONE` (#45) | CR-040 §7 |
| CPY-004 | Chạy thử đủ quy trình với Worker và D1 local, hai cơ sở dữ liệu app | P1 | `DONE` 22/12/2026: hai app bản demo, Worker và D1 local, ra cùng phát hiện | CR-040 §7 |
| CPY-005 | Nhận quy trình trùng tên: hỏi Ghi đè hoặc Tạo quy trình mới; migration `0022` | P1 | `IN_REVIEW` | CR-045 |
| SHF-001 | Người tạo sửa quy trình của mình; chạy tới đâu hay tới đó; bước Thư mục Excel, Xuất Excel; ẩn Kỹ thuật với tài khoản thường | P1 | `IN_REVIEW` (nhánh `feature/cr-042-share-folder-output`) | CR-042 |
| SHF-002 | Sao lưu và nâng cấp database an toàn (máy, D1); hộp chạy: lịch, lọc bảng, sao chép mã | P1 | `IN_REVIEW` (nhánh `feature/cr-042-share-folder-output`) | CR-043 |
| HIS-001 | Lịch sử tự giữ sơ đồ và cấu hình, bỏ khóa ngoại tới quy trình; Lưu không tạo phiên bản; kết quả từng bước khi chạy bản đã lưu | P1 | `IN_REVIEW` (nhánh `chore/release-0.3.1`) | CR-041 |
| WIN-001 | Lưu / khôi phục cỡ, vị trí, phóng to cửa sổ (`tauri-plugin-window-state`); chưa thử trên Windows thật | P1 | `IN_REVIEW` | spec §7 |
| WF-211 | Ô chọn cột chia ngăn Chung / Nhóm / Từng phép so | P2 | `IN_REVIEW` | CR-029 |

## 4. Chưa làm

| ID | Việc | Ưu tiên | Ghi chú |
|---|---|---|---|
| WF-052 | Xuất Excel kết quả, chống formula injection; lệnh gắn `run.export` | P1 | spec §5.10 |
| WF-060 / WF-062 | Tệp trả hàng trong quy trình mẫu | P1 | CR-018 Q-8 |
| WF-170…174 | Tệp nhiều ngày: mã lặp ở hai ngày báo "Cần kiểm tra" (Q-4 CR-018) | P1 | trạng thái chưa xác nhận |
| LNK-001…008 | Nhiều ngày trong một lần chạy, Ghép bảng, Phân loại có nhánh ra, Kiểm tra theo nhóm dòng | P1 | CR-044 `APPROVED` 24/12/2026, spec §5.11–5.14, §6.2; code LNK-002…008 đưa vào bản 0.4.0; LNK-005, 006, 007, 008 vẫn `IN_REVIEW`; LNK-007 còn chờ tệp thật của hai ngày khác nhau |
| CMB-001…011 | Gộp các tệp, ngày từ dữ liệu, đơn trùng, Gom dòng học từ Pivot, tốc độ, tên bước, link hướng dẫn | P1 | CR-046 `APPROVED` 28/12/2026; spec 1.2.0 đã sửa. CMB-001 xong trừ cách lưu đơn trùng; CMB-002, 006, 009, 010, 011 và lát nền (chạy nền, tệp không đọc) `IN_REVIEW`; CMB-003 `IN_REVIEW` trừ phần thêm cột vào khai báo (Q-47.2); phần đầu CMB-005 (lọc khoảng ngày) `IN_REVIEW`; tiếp theo CMB-004, thứ tự ở CR-047 §6. Việc còn lại và hướng làm: `docs/change-requests/CR-046-con-lai.md`. Thay WF-170…174 |
| UX-047 | Vẽ lại giao diện quy trình với BA, designer, reviewer vai kế toán, Dev | P1 | CR-047: `APPROVED` 28/12/2026, bản vẽ ở `docs/design/cr-047/`; giao diện làm theo từng lát ở CR-047 §6 |
| UX-048 | Khóa hộp chạy khi đang chạy, giữ hộp chạy khi xem kết quả | P1 | CR-048 `IN_REVIEW` 28/12/2026; bàn giữa BA, designer, dev ở `docs/design/cr-048/` |
| UX-049 | Tên quy tắc lồng dài nằm gọn trong ô **Thì** / **Ngược lại**, xuống dòng và đọc được hết, nút ✕ luôn bấm được | P1 | `IN_REVIEW` 30/12/2026; test ở 4 bề rộng trong `conditional-rules.e2e.ts` |
| UX-050 | Thẻ tiêu chí: rê chuột hoặc focus bàn phím hiện tên và điều kiện đầy đủ; phép cũ `GT` hiện "lớn hơn · 3000000" | P1 | `IN_REVIEW` 30/12/2026 |
| UX-051 | Kết quả lần chạy tách hai cột **Mã chứng từ** và **Dòng** (chỉ các dòng sai; "Tất cả" khi cả đơn), trên màn hình và ở tệp Excel xuất ra; cột STT hẹp ở các bảng kết quả | P1 | `IN_REVIEW` 30/12/2026; chủ dự án yêu cầu cùng ngày. Lần chạy lưu trước đó không có mã ở lỗi xét từng dòng |
| WF-200 | Bảng đối soát vào được Lọc bảng | P2 | CR-023 §5 |
| WF-196 | Trang hướng dẫn sử dụng | P1 | cần cho phát hành |
| LIC-Q | Trả lời Q-20.19…Q-20.24 (quyền chỉ xem, `set_finding_status`, actor trong sự kiện, `settings.edit`, hạn chuỗi làm mới, `expires_at` của Grant) | P1 | CR-020 |
| E2E-001 | E2e chạy trên app thật + SQLite (hiện chỉ mock) | P2 | plan §8 |
| REL-001 | Sao lưu / khôi phục `audit.sqlite`, thử quay lui | P0 | AGENTS §13 |

## 5. Dọn kỹ thuật

| ID | Việc | Ưu tiên |
|---|---|---|
| DEBT-001 | Gỡ code chỉ còn test dùng: `audit-core/src/rules.rs` (trừ `sort_findings`), `reconcile_profile.rs`, `input.rs`, `workflow::rule_codes`, parser KiotViet cũ, `DataType` / `PortType::ByFile` không dùng | P3 |
| DEBT-002 | ADR-011 vẫn ghi `Proposed` dù đã chạy; ADR-016 `Proposed`; ADR-012 cần ghi chú phần bị thay (history §10) — chủ dự án duyệt | P2 |
| DEBT-003 | Lưu thư viện tiêu chí và các bộ dùng nó trong một transaction | P2 |
| DEBT-004 | Mock trình duyệt chép logic Rust (`shortcut:` trong `mockWorkflowEdit.ts`): giảm hoặc kiểm bằng test đối chiếu | P3 |
