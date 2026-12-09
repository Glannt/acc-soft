# CR-020 — Giấy phép offline, phân quyền theo permission, cài đặt qua PortableSoftwareHub

| Thuộc tính | Giá trị |
|---|---|
| Mã | CR-020 |
| Ngày | 2026-12-09 |
| Người yêu cầu | Chủ dự án (09/12/2026) |
| Người phê duyệt | Chủ dự án — **chưa duyệt** |
| Trạng thái | `PROPOSED` — kế hoạch và task, chưa code |
| Sửa đổi (khi duyệt) | `spec.md` §11.4 "Có phân quyền theo vai trò" → "phân quyền theo permission; vai trò chỉ là mẫu gán sẵn"; trả lời Q-017; ADR-013 mới (khóa, định dạng giấy phép, thu hồi); repo PortableSoftwareHub (PSH) thêm mô-đun phát hành và quản lý giấy phép |
| Không thay đổi | Ngữ nghĩa đối soát, tiền, tiêu chí, golden fixtures; dữ liệu workbook không rời máy |

## 1. Yêu cầu (tóm tắt)

1. Kết nối acc-soft với **PortableSoftwareHub**; tải và cài acc-soft **từ PSH**.
2. Một **khóa bí mật chính** và các **khóa công khai** để tạo và kiểm tra giấy phép.
3. Giấy phép gắn với **tài khoản do admin tự nhập**; admin quản lý các khóa công khai và giấy phép để **mở hoặc chặn quyền**.
4. **Offline hoàn toàn** — không có máy chủ.
5. Người dùng: owner, admin, account, sale, online_sale. **Phân quyền theo permission, không theo role.**

## 2. Hiện trạng (đã đọc, 09/12/2026)

| Nơi | Có gì | Thiếu gì |
|---|---|---|
| acc-soft | Không đăng nhập; menu ghi "Người dùng cục bộ" (CR-006). `spec.md` §11.4 ghi "phân quyền theo vai trò"; Q-017 còn mở | Tài khoản, quyền, giấy phép, chữ ký số |
| PortableSoftwareHub (`Glannt/PortableSoftwareHub`, Tauri 2 + **Vue 3** + Rust + SQLx) | Danh mục phần mềm, provider (winget, choco, scoop, GitHub, URL), băm SHA-256 và kiểm Authenticode bản cài (`infrastructure/security.rs`), bảng cấp quyền theo từng khả năng cho provider (`0006_provider_grants.sql`), bảng nhật ký (`audit_events`) | Giấy phép, khóa ký, tài khoản/vai trò (README ghi multi-user ngoài phạm vi), bất kỳ giao tiếp nào với app khác. Cài/cập nhật mới ở kế hoạch M4–M7 |

PSH đang có thay đổi chưa commit trên nhánh `feature/software-intelligence-engine`; CR này **không sửa** repo đó — các task PSH-xxx dưới đây làm trong repo PSH sau khi duyệt.

## 3. Thiết kế đề xuất

### 3.1. Ai giữ khóa nào

```
Khóa gốc (owner)  ── chỉ ở máy owner, mã hóa bằng mật khẩu, có bản sao lưu ngoại tuyến
   │ ký
   ▼
Chứng chỉ người cấp (admin)  ── khóa của từng admin: ai, được cấp quyền nào, hạn đến khi nào
   │ ký
   ▼
Giấy phép (.lic)  ── tài khoản + danh sách permission + hạn + (tùy chọn) máy
   │ kiểm bằng
   ▼
acc-soft  ── chỉ chứa KHÓA CÔNG KHAI GỐC, nhúng lúc build
```

- Thuật toán: **Ed25519** (chữ ký ngắn, nhanh, không cần tham số). Rust: crate `ed25519-dalek` (MIT/Apache-2.0, bảo trì tích cực, đã audit) — cần ghi lý do vào ADR-013 theo AGENTS.md §2.
- **Khóa bí mật gốc không bao giờ nằm trên máy người dùng** và không nằm trong repo. Lưu trong PSH của owner dưới dạng tệp mã hóa (mật khẩu → Argon2id → XChaCha20-Poly1305); owner giữ một bản sao trên USB/giấy.
- Admin không cầm khóa gốc: owner cấp cho mỗi admin một **chứng chỉ người cấp** (khóa công khai của admin + phạm vi permission được phép cấp + hạn). Mất máy admin → owner thu hồi chứng chỉ đó, không phải đổi khóa gốc.
- acc-soft chỉ cần khóa công khai gốc; chuỗi "gốc → admin → giấy phép" đi kèm trong tệp giấy phép nên **"đống khóa công khai" không phải phân phát riêng**.
- Đổi khóa gốc (khi lộ): bản acc-soft mới nhúng khóa gốc mới, có thể nhúng song song khóa cũ trong một thời gian chuyển tiếp.

### 3.2. Tệp giấy phép

JSON chuẩn hóa (khóa sắp xếp, UTF-8) + chữ ký base64url. Trường đề xuất:

| Trường | Ý nghĩa |
|---|---|
| `format` | `"acc-soft.license/1"` |
| `license_id` | UUID; dùng để thu hồi |
| `product` | `"com.accsoft.kiotviet-audit"` |
| `account` | `{ id, display_name }` — admin tự nhập; **không** ghi SĐT, địa chỉ, MST (AGENTS.md §6.3) |
| `permissions` | Danh sách permission tường minh (§3.4). Vai trò **không** nằm trong giấy phép, chỉ dùng làm mẫu khi admin tạo |
| `issued_at`, `not_before`, `expires_at` | Ngày cấp, hiệu lực từ, hết hạn (bắt buộc có hạn — xem §3.3) |
| `machine` | Tùy chọn: dấu vân tay máy (băm của MachineGuid Windows + tên máy), để trống = dùng mọi máy |
| `issuer` | Chứng chỉ người cấp (khóa công khai admin, phạm vi, hạn, chữ ký của khóa gốc) |
| `signature` | Chữ ký của admin trên toàn bộ phần trên |

acc-soft kiểm: chữ ký gốc trên chứng chỉ → chữ ký admin trên giấy phép → permission nằm trong phạm vi admin được cấp → còn hạn → đúng máy (nếu có) → không nằm trong danh sách thu hồi. Sai một bước → từ chối, ghi lý do bằng lời (không lộ khóa).

### 3.3. Thu hồi khi không có máy chủ

Offline thì không thể chặn ngay một máy đang không nhận tệp nào. Kết hợp ba cách:

1. **Hạn ngắn** (đề xuất 30–90 ngày, **chờ owner chốt**): hết hạn thì app khóa các permission, chỉ còn xem kết quả cũ; gia hạn = admin cấp tệp mới.
2. **Danh sách thu hồi** (`revocations.json`, có số thứ tự tăng dần, do owner/admin ký): đi kèm mỗi bản cài/cập nhật qua PSH, hoặc nhập tay. acc-soft nhớ số thứ tự lớn nhất đã thấy và **từ chối danh sách cũ hơn** (chống quay lui).
3. **Chống lùi đồng hồ:** acc-soft lưu thời điểm lớn nhất từng thấy (SQLite); đồng hồ máy lùi quá ngưỡng → coi giấy phép không kiểm được, yêu cầu tệp mới.

Giới hạn cần ghi rõ cho owner: người có quyền quản trị Windows và sửa được bản cài vẫn có thể vượt kiểm tra cục bộ; giấy phép offline chỉ chặn được người dùng thông thường.

### 3.4. Permission, không phải role

- acc-soft định nghĩa **danh mục permission đóng** (mã ổn định, tiếng Anh). Mỗi lệnh Tauri kiểm permission ở **Rust** (UI chỉ ẩn/khóa nút, không phải nơi chặn).
- Giấy phép mang danh sách permission. Vai trò (owner, admin, account, sale, online_sale) chỉ là **mẫu** trong công cụ của admin để tick sẵn; admin bỏ/thêm từng quyền tùy người.

Danh mục permission đề xuất (theo màn hình hiện có):

| Permission | Mở |
|---|---|
| `workflow.view` | Xem danh sách, sơ đồ quy trình |
| `workflow.edit` | Tạo, sửa, lưu nháp, lưu phiên bản quy trình; khai báo cột |
| `workflow.run` | Chạy quy trình (kể cả chạy thử) |
| `run.view` | Xem lịch sử và kết quả lần chạy |
| `run.export` | Xuất Excel kết quả |
| `config.reconcile.edit` | Sửa cấu hình đối soát |
| `config.criteria.edit` | Sửa bộ tiêu chí kiểm tra |
| `settings.edit` | Sửa cài đặt chung (múi giờ, …) |
| `license.view` | Xem giấy phép đang dùng |

Mẫu vai trò → permission: **chờ owner chốt** (AGENTS.md §1.2 — không tự quyết ai được làm gì). Bảng nháp để owner sửa:

| Permission | owner | admin | account | sale | online_sale |
|---|---|---|---|---|---|
| `workflow.view` | ✓ | ✓ | ✓ | ? | ? |
| `workflow.edit` | ✓ | ✓ | ? | — | — |
| `workflow.run` | ✓ | ✓ | ✓ | ? | ? |
| `run.view` | ✓ | ✓ | ✓ | ? | ? |
| `run.export` | ✓ | ✓ | ✓ | — | — |
| `config.*.edit` | ✓ | ✓ | ? | — | — |
| `settings.edit` | ✓ | ✓ | — | — | — |

Quyền **cấp giấy phép** không nằm trong acc-soft — nó là chứng chỉ người cấp trong PSH (§3.1).

### 3.5. Nhiều tài khoản trên một máy

Một máy có thể giữ nhiều giấy phép (nhiều người dùng chung máy). Lúc mở app, chọn tài khoản; menu tài khoản hiện `display_name` thay cho "Người dùng cục bộ". Vì không có máy chủ, **ai đang ngồi trước máy** chỉ xác thực được bằng mật khẩu/PIN cục bộ đặt lúc kích hoạt (băm Argon2id, lưu SQLite) — **chờ owner chốt có cần PIN không**.

Mỗi lần chạy, sửa, xuất ghi tài khoản vào nhật ký (bảng audit trail đã có trong `audit-infrastructure`).

### 3.6. PortableSoftwareHub: tải, cài và quản lý giấy phép

PSH đã có sẵn khung provider, kiểm SHA-256/Authenticode và kho `~\PortableHub\Apps`. Thiết kế lại theo hướng **PSH là cửa hàng + bàn quản trị của owner/admin**:

```
GitHub Releases (Glannt/acc-soft)
  ├─ acc-soft_<ver>_x64.zip / .msi
  ├─ manifest.json   (phiên bản, SHA-256, kích thước, kênh)  ── ký Ed25519 bằng khóa phát hành
  └─ revocations.json (thu hồi giấy phép, số thứ tự)          ── ký bằng khóa gốc/admin
        │  provider "first-party" trong PSH
        ▼
PSH (máy người dùng)
  ├─ Danh mục: thẻ "Rà soát hóa đơn KiotViet" → Cài / Cập nhật / Gỡ
  ├─ Kiểm manifest (chữ ký) → SHA-256 → Authenticode → giải nén vào ~\PortableHub\Apps\acc-soft\<ver>
  ├─ Thả revocations.json mới vào thư mục acc-soft (§3.7)
  └─ Mô-đun "Giấy phép" (chỉ hiện khi máy có khóa người cấp):
       – Owner: tạo/sao lưu khóa gốc, cấp/thu hồi chứng chỉ admin
       – Admin: danh sách tài khoản, tạo giấy phép từ mẫu vai trò + tick permission, gia hạn, thu hồi
       – Sổ cấp phát (SQLite của PSH, mã hóa) + xuất/nhập sao lưu để chuyển máy
       – Xuất tệp .lic (gửi qua USB/Zalo/email) hoặc "Cài cho máy này"
```

- **Kênh tải phải chốt:** repo `Glannt/acc-soft` riêng tư thì PSH cần token GitHub hoặc nơi chứa bản phát hành công khai khác — **chờ owner**.
- Khóa ký bản phát hành tách khỏi khóa gốc giấy phép (lộ một khóa không kéo theo khóa kia).
- PSH hiện là Vue, acc-soft là React: không chia sẻ UI; chỉ chia sẻ **crate Rust** định dạng giấy phép (`license-format`, kiểm + ký) để hai bên không lệch định dạng.

### 3.7. Hợp đồng giữa PSH và acc-soft

Chỉ qua **tệp**, không IPC/HTTP (đơn giản, chạy được khi PSH không mở):

| Tệp | Ai ghi | Ai đọc |
|---|---|---|
| `%APPDATA%\com.accsoft.kiotviet-audit\licenses\inbox\*.lic` | PSH ("Cài cho máy này") hoặc người dùng | acc-soft: kiểm, chuyển vào kho giấy phép, xóa khỏi inbox |
| `...\licenses\revocations.json` | PSH khi cài/cập nhật | acc-soft lúc khởi động |
| `<thư mục cài>\install.json` | PSH | acc-soft (biết được cài từ PSH, phiên bản, kênh) — chỉ để hiển thị |

acc-soft vẫn có nút "Nhập giấy phép…" để dùng không cần PSH.

## 4. Task (sau khi duyệt)

### acc-soft

| Task | Nội dung | Phụ thuộc | Tiêu chí xong |
|---|---|---|---|
| LIC-001 | ADR-013: Ed25519, chuỗi gốc → admin → giấy phép, định dạng `.lic`, thu hồi, chống lùi đồng hồ, lý do thêm `ed25519-dalek` + `argon2` | Duyệt CR | ADR `Accepted` bởi owner |
| LIC-002 | Crate `license-format`: kiểu dữ liệu, chuẩn hóa JSON, ký, kiểm chuỗi, lỗi có mã ổn định | LIC-001 | Unit + property test: chữ ký sai/thiếu, hết hạn, sai máy, permission ngoài phạm vi admin, thu hồi, danh sách thu hồi cũ hơn |
| LIC-003 | Danh mục permission (enum đóng) + mẫu vai trò sau khi owner chốt bảng §3.4 | Owner chốt bảng | Test: mỗi mẫu ra đúng danh sách |
| LIC-004 | Migration: `license`, `account`, `revocation_state`, `clock_watermark`; nhật ký ghi tài khoản | LIC-002 | Migration test, backup/restore giữ nguyên |
| LIC-005 | Kiểm permission trong mọi Tauri command (một chỗ chặn chung) | LIC-003, LIC-004 | Test: lệnh bị từ chối trả mã `PERMISSION_DENIED`; smoke test liệt kê đủ lệnh |
| LIC-006 | UI: nhập giấy phép, chọn tài khoản (+ PIN nếu owner chốt), tên trên menu, khóa nút theo permission, màn "Giấy phép" | LIC-005 | e2e: không giấy phép → chỉ màn nhập; hết hạn → chỉ xem |
| LIC-007 | Đọc `inbox/`, `revocations.json`, `install.json` (§3.7) | LIC-002 | Test tệp hỏng/độc hại không làm sập app |
| LIC-008 | Phát hành: build ký, `manifest.json` ký, đưa lên GitHub Releases (CI chỉ chạy ở `main`) | Owner chốt kênh tải | Bản phát hành tải và kiểm được bằng PSH |

### PortableSoftwareHub (repo riêng)

| Task | Nội dung | Phụ thuộc | Tiêu chí xong |
|---|---|---|---|
| PSH-101 | Provider "first-party": đọc `manifest.json` ký, kiểm chữ ký + SHA-256 + Authenticode, cài vào `~\PortableHub\Apps\acc-soft\<ver>`, ghi `install.json` | LIC-008 | Cài/cập nhật/gỡ trên máy sạch |
| PSH-102 | Dùng crate `license-format` (submodule hoặc git dependency) | LIC-002 | Ký ở PSH, kiểm ở acc-soft qua |
| PSH-103 | Kho khóa: tạo khóa gốc, mã hóa bằng mật khẩu, sao lưu/khôi phục; cấp/thu hồi chứng chỉ admin | PSH-102 | Mất mật khẩu = không mở được khóa (có cảnh báo); test khôi phục |
| PSH-104 | Mô-đun Giấy phép: tài khoản, tạo từ mẫu vai trò + tick permission, gia hạn, thu hồi, sổ cấp phát mã hóa, xuất `.lic` / "Cài cho máy này", xuất `revocations.json` | PSH-103, LIC-003 | e2e luồng cấp → nhập vào acc-soft → thu hồi → acc-soft khóa |
| PSH-105 | Tài liệu vận hành: giữ khóa gốc, quy trình khi lộ khóa, gia hạn định kỳ | PSH-104 | Owner đọc và duyệt |

Thứ tự: LIC-001 → LIC-002 → (LIC-003, LIC-004, LIC-007, PSH-102, PSH-103 song song) → LIC-005 → LIC-006 / PSH-104 → LIC-008 → PSH-101 → PSH-105.

## 5. Owner cần chốt trước khi code

| # | Câu hỏi |
|---|---|
| Q-20.1 | Bảng vai trò → permission ở §3.4 (các ô `?`). sale / online_sale dùng acc-soft để làm gì? |
| Q-20.2 | Hạn giấy phép mặc định (30 / 60 / 90 ngày / vô hạn)? Hết hạn thì còn được xem kết quả cũ không? |
| Q-20.3 | Có gắn giấy phép với máy không, hay một tài khoản dùng nhiều máy? |
| Q-20.4 | Có cần PIN/mật khẩu cục bộ khi chọn tài khoản? |
| Q-20.5 | Kênh tải bản cài: repo `Glannt/acc-soft` công khai, repo phát hành công khai riêng, hay PSH dùng token? |
| Q-20.6 | Ai giữ khóa gốc (chỉ owner?) và có bao nhiêu admin được cấp giấy phép? |
| Q-20.7 | Cập nhật `spec.md` §11.4 và đóng Q-017 theo CR này? |

## 6. Rủi ro

- Lộ khóa gốc = ai cũng tự cấp được giấy phép → khóa gốc chỉ ở máy owner, mã hóa, có quy trình thay khóa (PSH-105).
- Thu hồi offline chậm → hạn ngắn + danh sách thu hồi đi theo bản cập nhật.
- Kiểm tra cục bộ vượt được bởi người sửa bản cài → giấy phép là kiểm soát truy cập thông thường, không phải bảo vệ chống bẻ khóa.
