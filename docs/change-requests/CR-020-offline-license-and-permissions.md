# CR-020 — Giấy phép offline, phân quyền theo permission, cài đặt qua PortableSoftwareHub

| Thuộc tính          | Giá trị                                                                                                                                                                                                                                             |
| ------------------- | --------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------- |
| Mã                  | CR-020                                                                                                                                                                                                                                              |
| Ngày                | 2026-12-09                                                                                                                                                                                                                                          |
| Người yêu cầu       | Chủ dự án (09/12/2026)                                                                                                                                                                                                                              |
| Người phê duyệt     | Chủ dự án — **chưa duyệt**                                                                                                                                                                                                                          |
| Trạng thái          | `PROPOSED` — owner đã trả lời Q-20.1…Q-20.12 (09–10/12/2026); chờ duyệt để bắt đầu LIC-001                                                                                                                                                                                                            |
| Sửa đổi (khi duyệt) | `spec.md` §11.4 "Có phân quyền theo vai trò" → "phân quyền theo permission; vai trò chỉ là mẫu gán sẵn"; trả lời Q-017; ADR-013 mới (khóa, định dạng giấy phép, thu hồi); repo PortableSoftwareHub (PSH) thêm mô-đun phát hành và quản lý giấy phép |
| Không thay đổi      | Ngữ nghĩa đối soát, tiền, tiêu chí, golden fixtures; dữ liệu workbook không rời máy                                                                                                                                                                 |

## 1. Yêu cầu (tóm tắt)

1. Kết nối acc-soft với **PortableSoftwareHub**; tải và cài acc-soft **từ PSH**.
2. Một **khóa bí mật chính** và các **khóa công khai** để tạo và kiểm tra giấy phép.
3. Giấy phép gắn với **tài khoản do admin tự nhập**; admin quản lý các khóa công khai và giấy phép để **mở hoặc chặn quyền**.
4. **Offline hoàn toàn** — không có máy chủ.
5. Người dùng: owner, admin, account, sale, online_sale. **Phân quyền theo permission, không theo role.**

## 2. Hiện trạng (đã đọc, 09/12/2026)

| Nơi                                                                                   | Có gì                                                                                                                                                                                                                                                | Thiếu gì                                                                                                                                          |
| ------------------------------------------------------------------------------------- | ---------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------- | ------------------------------------------------------------------------------------------------------------------------------------------------- |
| acc-soft                                                                              | Không đăng nhập; menu ghi "Người dùng cục bộ" (CR-006). `spec.md` §11.4 ghi "phân quyền theo vai trò"; Q-017 còn mở                                                                                                                                  | Tài khoản, quyền, giấy phép, chữ ký số                                                                                                            |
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
- Admin không cầm khóa gốc: owner **cấp sẵn tài khoản admin** kèm một **chứng chỉ người cấp** (khóa công khai của admin + phạm vi permission được phép cấp). Khóa bí mật của admin nằm trong **kho khóa mã hóa** trên máy admin (mật khẩu admin → Argon2id → XChaCha20-Poly1305), cùng token tải lên Cloudflare (§3.6); mô-đun quản lý **ẩn hẳn** khi kho chưa mở (Q-20.11). Không khóa bí mật nào nằm trong bản cài, repo, sổ đăng ký công khai hay log. Mất máy admin → owner thu hồi chứng chỉ đó trong sổ đăng ký, không phải đổi khóa gốc.
- acc-soft chỉ cần khóa công khai gốc; chuỗi "gốc → admin → giấy phép" đi kèm trong tệp giấy phép nên **"đống khóa công khai" không phải phân phát riêng**.
- Đổi khóa gốc (khi lộ): bản acc-soft mới nhúng khóa gốc mới, có thể nhúng song song khóa cũ trong một thời gian chuyển tiếp.

### 3.2. Tệp giấy phép

JSON chuẩn hóa (khóa sắp xếp, UTF-8) + chữ ký base64url; người dùng nhận nó dưới dạng **key** (chuỗi dán vào ô kích hoạt) hoặc tệp `.lic`. Không gắn máy: một tài khoản dùng được nhiều máy (Q-20.3). Trường:

| Trường                                  | Ý nghĩa                                                                                                       |
| --------------------------------------- | ------------------------------------------------------------------------------------------------------------- |
| `format`                                | `"acc-soft.license/1"`                                                                                        |
| `license_id`                            | UUID; dùng để thu hồi                                                                                         |
| `product`                               | `"com.accsoft.kiotviet-audit"`                                                                                |
| `account`                               | `{ id, display_name }` — admin tự nhập; **không** ghi SĐT, địa chỉ, MST (AGENTS.md §6.3)                      |
| `permissions`                           | Danh sách permission tường minh (§3.4). Vai trò **không** nằm trong giấy phép, chỉ dùng làm mẫu khi admin tạo |
| `issued_at`, `expires_at`               | Ngày cấp; hết hạn **tùy chọn, mặc định không có = vô hạn** (Q-20.2). Một tài khoản = một key                  |
| `issuer`                                | Chứng chỉ người cấp (khóa công khai admin, phạm vi, hạn, chữ ký của khóa gốc)                                 |
| `signature`                             | Chữ ký của admin trên toàn bộ phần trên                                                                       |

acc-soft kiểm: chữ ký gốc trên chứng chỉ → chữ ký admin trên giấy phép → permission nằm trong phạm vi admin được cấp → còn hạn (nếu có hạn) → sổ đăng ký (§3.3) không chặn tài khoản. Sai một bước → từ chối, ghi lý do bằng lời (không lộ khóa).

### 3.3. Đổi quyền và chặn tài khoản: sổ đăng ký ký số trên Cloudflare

Key mặc định vô hạn (Q-20.2), nên muốn chặn hoặc đổi quyền sau khi cấp cần một nơi app đọc được thay đổi. Không dựng máy chủ, không dùng GitHub (Q-20.8): một **tệp tĩnh đã ký** trên **Cloudflare Pages** (miễn phí, băng thông không giới hạn, URL `https://<tên>.pages.dev/registry.json`).

`registry.json` (ký bằng khóa gốc hoặc khóa admin có chứng chỉ):

| Trường | Ý nghĩa |
|---|---|
| `seq` | Số thứ tự tăng dần; app từ chối sổ có `seq` nhỏ hơn sổ đã thấy (chống quay lui) |
| `accounts[]` | `{ account_id, status: ACTIVE / BLOCKED, permissions, key_version }` — đè quyền trong key; `key_version` lớn hơn key đang dùng → key cũ hết hiệu lực |
| `issuers[]` | Chứng chỉ admin bị thu hồi |

- **Không chứa bí mật:** không mật khẩu, không bản băm mật khẩu, không SĐT/địa chỉ/MST; chỉ mã tài khoản, tên hiển thị, quyền, trạng thái. URL công khai cũng không sao vì không ai sửa được nội dung đã ký.
- **App đọc sổ:** lúc mở và mỗi giờ khi có mạng; mất mạng thì dùng bản tải gần nhất, **không giới hạn thời gian offline**. Lần kích hoạt đầu không cần mạng (key tự kiểm được).
- **Admin sửa:** sửa tài khoản trong PSH, hoặc sửa một **tệp Excel mẫu** rồi nhập vào PSH (Q-20.2). PSH kiểm (mã tài khoản trùng, permission lạ, admin cấp quá phạm vi) → ký → tải lên Cloudflare Pages bằng token trong kho khóa. App **không** tin tệp Excel trực tiếp.
- **Chống lùi đồng hồ:** app lưu thời điểm lớn nhất từng thấy (SQLite); chỉ dùng cho key có hạn.

Giới hạn cần ghi rõ: máy không bao giờ có mạng thì không nhận lệnh chặn; người có quyền quản trị Windows và sửa được bản cài vẫn có thể vượt kiểm tra cục bộ — đây là kiểm soát truy cập thông thường, không phải chống bẻ khóa.

### 3.4. Permission, không phải role

- acc-soft định nghĩa **danh mục permission đóng** (mã ổn định, tiếng Anh). Mỗi lệnh Tauri kiểm permission ở **Rust** (UI chỉ ẩn/khóa nút, không phải nơi chặn).
- Giấy phép mang danh sách permission. Vai trò (owner, admin, account, sale, online_sale) chỉ là **mẫu** trong công cụ của admin để tick sẵn; admin bỏ/thêm từng quyền tùy người.

Danh mục permission đề xuất (theo màn hình hiện có):

| Permission              | Mở                                                        |
| ----------------------- | --------------------------------------------------------- |
| `workflow.view`         | Xem danh sách, sơ đồ quy trình                            |
| `workflow.edit`         | Tạo, sửa, lưu nháp, lưu phiên bản quy trình; khai báo cột |
| `workflow.run`          | Chạy quy trình (kể cả chạy thử)                           |
| `run.view`              | Xem lịch sử và kết quả lần chạy                           |
| `run.export`            | Xuất Excel kết quả                                        |
| `config.reconcile.edit` | Sửa cấu hình đối soát                                     |
| `config.criteria.edit`  | Sửa bộ tiêu chí kiểm tra                                  |
| `settings.edit`         | Sửa cài đặt chung (múi giờ, …)                            |
| `license.view`          | Xem giấy phép đang dùng                                   |

Mẫu vai trò → permission (owner chốt 10/12/2026, Q-20.1; admin vẫn tick thêm/bỏ từng quyền cho từng người khi cấp key):

| Permission      | owner | admin | account | sale | online_sale |
| --------------- | ----- | ----- | ------- | ---- | ----------- |
| `workflow.view` | ✓     | ✓     | ✓       | ✓    | ✓           |
| `workflow.edit` | ✓     | ✓     | —       | —    | —           |
| `workflow.run`  | ✓     | ✓     | ✓       | —    | —           |
| `run.view`      | ✓     | ✓     | ✓       | ✓    | ✓           |
| `run.export`    | ✓     | ✓     | ✓       | —    | —           |
| `config.*.edit` | ✓     | ✓     | —       | —    | —           |
| `settings.edit` | ✓     | ✓     | —       | —    | —           |

Các ô `?` cũ của account (sửa quy trình, sửa cấu hình) để mặc định **không**; admin tick khi cần.

Quyền **cấp key, chặn tài khoản** không nằm trong acc-soft — nó là chứng chỉ người cấp trong kho khóa của PSH (§3.1).

### 3.5. Đăng nhập: tài khoản + mật khẩu đặt trên máy (Q-20.4, Q-20.9 = cách a)

1. **Kích hoạt** (lần đầu trên một máy): nhập mã tài khoản + key → app kiểm key → người dùng **tự đặt mật khẩu** cho máy này.
2. **Đăng nhập** các lần sau: tài khoản + mật khẩu; có ô **"Ghi nhớ đăng nhập trên máy này"**.
3. Mật khẩu chỉ lưu dạng băm Argon2id trong SQLite của máy; không bao giờ rời máy, không nằm trong key hay sổ đăng ký.
4. "Ghi nhớ" lưu một mã phiên trong Windows Credential Manager (DPAPI), không lưu mật khẩu; đăng xuất hoặc tài khoản bị chặn → xóa.
5. Quên mật khẩu → kích hoạt lại bằng key. Đổi máy → kích hoạt lại bằng key.
6. Một máy giữ được nhiều tài khoản; menu tài khoản hiện tên hiển thị thay cho "Người dùng cục bộ".

Mỗi lần chạy, sửa, xuất ghi tài khoản vào nhật ký (bảng audit trail đã có trong `audit-infrastructure`).

### 3.6. PortableSoftwareHub: tải, cài và quản lý giấy phép

PSH đã có sẵn khung provider, kiểm SHA-256/Authenticode và kho `~\PortableHub\Apps`. Thiết kế lại theo hướng **PSH là cửa hàng + bàn quản trị của owner/admin**:

```
GitHub Releases (Glannt/acc-soft)
  ├─ acc-soft_<ver>_x64.zip / .msi
  ├─ manifest.json   (phiên bản, SHA-256, kích thước, kênh)  ── ký Ed25519 bằng khóa phát hành
        │  provider "first-party" trong PSH
        ▼
PSH (máy người dùng)
  ├─ Danh mục: thẻ "Rà soát hóa đơn KiotViet" → Cài / Cập nhật / Gỡ
  ├─ Kiểm manifest (chữ ký) → SHA-256 → Authenticode → giải nén vào ~\PortableHub\Apps\acc-soft\<ver>
  └─ Mô-đun "Giấy phép" (chỉ hiện khi máy có khóa người cấp):
       – Owner: tạo/sao lưu khóa gốc, cấp/thu hồi chứng chỉ admin
       – Admin: danh sách tài khoản, tạo giấy phép từ mẫu vai trò + tick permission, gia hạn, thu hồi
       – Sổ cấp phát (SQLite của PSH, mã hóa) + xuất/nhập sao lưu để chuyển máy
       – Nhập/xuất tệp Excel tài khoản; ký và tải registry.json lên Cloudflare Pages
       – Xuất key / tệp .lic (gửi qua USB/Zalo/email) hoặc "Cài cho máy này"

Cloudflare Pages (miễn phí)
  └─ registry.json  (trạng thái, quyền từng tài khoản; ký số; §3.3)
```

- **Kênh tải (Q-20.5, Q-20.10):** lúc repo còn riêng tư, chỉ máy owner có token GitHub và owner tự cài cho từng máy; khi repo công khai, mọi máy tải qua PSH. Sổ đăng ký (§3.3) nằm trên Cloudflare Pages, không trên GitHub.
- Khóa ký bản phát hành tách khỏi khóa gốc giấy phép (lộ một khóa không kéo theo khóa kia).
- PSH hiện là Vue, acc-soft là React: không chia sẻ UI; chỉ chia sẻ **crate Rust** định dạng giấy phép (`license-format`, kiểm + ký) để hai bên không lệch định dạng.

### 3.7. Hợp đồng giữa PSH và acc-soft

Chỉ qua **tệp**, không IPC/HTTP (đơn giản, chạy được khi PSH không mở):

| Tệp                                                         | Ai ghi                                  | Ai đọc                                                             |
| ----------------------------------------------------------- | --------------------------------------- | ------------------------------------------------------------------ |
| `%APPDATA%\com.accsoft.kiotviet-audit\licenses\inbox\*.lic` | PSH ("Cài cho máy này") hoặc người dùng | acc-soft: kiểm, chuyển vào kho giấy phép, xóa khỏi inbox           |
| `<thư mục cài>\install.json`                                | PSH                                     | acc-soft (biết được cài từ PSH, phiên bản, kênh) — chỉ để hiển thị |

acc-soft vẫn có nút "Nhập giấy phép…" để dùng không cần PSH.

## 4. Task (sau khi duyệt)

### acc-soft

| Task    | Nội dung                                                                                                                             | Phụ thuộc           | Tiêu chí xong                                                                                                               |
| ------- | ------------------------------------------------------------------------------------------------------------------------------------ | ------------------- | --------------------------------------------------------------------------------------------------------------------------- |
| LIC-001 | ADR-013: Ed25519, chuỗi gốc → admin → key, định dạng key, sổ đăng ký trên Cloudflare Pages, mật khẩu cục bộ, lý do thêm `ed25519-dalek`, `argon2`, `keyring` | Duyệt CR            | ADR `Accepted` bởi owner                                                                                                    |
| LIC-002 | Crate `license-format`: key, sổ đăng ký, chuẩn hóa JSON, ký, kiểm chuỗi, lỗi có mã ổn định                                           | LIC-001             | Unit + property test: chữ ký sai/thiếu, hết hạn, permission ngoài phạm vi admin, tài khoản bị chặn, `key_version` cũ, sổ `seq` cũ hơn |
| LIC-003 | Danh mục permission (enum đóng) + mẫu vai trò sau khi owner chốt bảng §3.4                                                           | Owner chốt bảng     | Test: mỗi mẫu ra đúng danh sách                                                                                             |
| LIC-004 | Migration: `account` (băm mật khẩu), `license`, `registry_state`, `clock_watermark`; nhật ký ghi tài khoản                          | LIC-002             | Migration test, backup/restore giữ nguyên                                                                                   |
| LIC-005 | Kiểm permission trong mọi Tauri command (một chỗ chặn chung)                                                                         | LIC-003, LIC-004    | Test: lệnh bị từ chối trả mã `PERMISSION_DENIED`; smoke test liệt kê đủ lệnh                                                |
| LIC-006 | UI: kích hoạt (tài khoản + key + đặt mật khẩu), đăng nhập + ghi nhớ, tên trên menu, khóa nút theo permission, màn "Giấy phép"     | LIC-005             | e2e: không giấy phép → chỉ màn nhập; hết hạn → chỉ xem                                                                      |
| LIC-007 | Đọc `inbox/`, `install.json` (§3.7); tải `registry.json` từ Cloudflare khi có mạng, giữ bản cuối khi mất mạng                      | LIC-002             | Test tệp hỏng/độc hại không làm sập app                                                                                     |
| LIC-008 | Phát hành: build ký, `manifest.json` ký, đưa lên GitHub Releases (CI chỉ chạy ở `main`)                                              | Owner chốt kênh tải | Bản phát hành tải và kiểm được bằng PSH                                                                                     |

### PortableSoftwareHub (repo riêng)

| Task    | Nội dung                                                                                                                                                          | Phụ thuộc        | Tiêu chí xong                                                   |
| ------- | ----------------------------------------------------------------------------------------------------------------------------------------------------------------- | ---------------- | --------------------------------------------------------------- |
| PSH-101 | Provider "first-party": đọc `manifest.json` ký, kiểm chữ ký + SHA-256 + Authenticode, cài vào `~\PortableHub\Apps\acc-soft\<ver>`, ghi `install.json`             | LIC-008          | Cài/cập nhật/gỡ trên máy sạch                                   |
| PSH-102 | Dùng crate `license-format` (submodule hoặc git dependency)                                                                                                       | LIC-002          | Ký ở PSH, kiểm ở acc-soft qua                                   |
| PSH-103 | Kho khóa: tạo khóa gốc, mã hóa bằng mật khẩu, sao lưu/khôi phục; cấp/thu hồi chứng chỉ admin                                                                      | PSH-102          | Mất mật khẩu = không mở được khóa (có cảnh báo); test khôi phục |
| PSH-104 | Mô-đun Giấy phép (ẩn khi kho khóa chưa mở): tài khoản, tạo từ mẫu vai trò + tick permission, chặn/mở, nhập/xuất Excel, ký và tải `registry.json` lên Cloudflare Pages, xuất key / `.lic` | PSH-103, LIC-003 | e2e luồng cấp → nhập vào acc-soft → thu hồi → acc-soft khóa     |
| PSH-105 | Tài liệu vận hành: giữ khóa gốc, quy trình khi lộ khóa, gia hạn định kỳ                                                                                           | PSH-104          | Owner đọc và duyệt                                              |

Thứ tự: LIC-001 → LIC-002 → (LIC-003, LIC-004, LIC-007, PSH-102, PSH-103 song song) → LIC-005 → LIC-006 / PSH-104 → LIC-008 → PSH-101 → PSH-105.

## 5. Owner cần chốt trước khi code

| #      | Câu hỏi                                                                                                 | Trả lời                                                                                                                                                                                                                                   |
| ------ | ------------------------------------------------------------------------------------------------------- | ----------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------- |
| Q-20.1 | Bảng vai trò → permission ở §3.4 (các ô `?`). sale / online_sale dùng acc-soft để làm gì?               | làm cho đủ role cho công ty                                                                                                                                                                                                               |
| Q-20.2 | Hạn giấy phép mặc định (30 / 60 / 90 ngày / vô hạn)? Hết hạn thì còn được xem kết quả cũ không?         | thường thì sẽ cấp vô hạn nhưng sẽ chỉnh được ở excel hay gì đó(nói chung sẽ làm cho các key rồi lưu trước sau đó điều chỉnh và cập nhật lên github hay gì đó thì sẽ thay đổi - default là vô hạn, coi như active 1 account cần 1 key vậy) |
| Q-20.3 | Có gắn giấy phép với máy không, hay một tài khoản dùng nhiều máy?                                       | Nhiều máy                                                                                                                                                                                                                                 |
| Q-20.4 | Có cần PIN/mật khẩu cục bộ khi chọn tài khoản?                                                          | có acc, pass bình thường và có ghi nhớ đăng nhập trên máy                                                                                                                                                                                 |
| Q-20.5 | Kênh tải bản cài: repo `Glannt/acc-soft` công khai, repo phát hành công khai riêng, hay PSH dùng token? | private repo lúc đầu sau tôi sẽ public                                                                                                                                                                                                    |
| Q-20.6 | Ai giữ khóa gốc (chỉ owner?) và có bao nhiêu admin được cấp giấy phép?                                  | vừa là owner vừa là chủ là tôi                                                                                                                                                                                                            |
| Q-20.7 | Cập nhật `spec.md` §11.4 và đóng Q-017 theo CR này?                                                     | ok                                                                                                                                                                                                                                        |
| Q-20.8 | Không kết nối GitHub thì đưa thay đổi quyền tới app bằng cách nào?                                     | Cloudflare miễn phí (10/12/2026) → Cloudflare Pages, §3.3                                                                                                                                                                                  |
| Q-20.9 | Mật khẩu: (a) tự đặt trên máy lúc kích hoạt, hay (b) đặt trong Excel và đưa lên mạng?                  | (a)                                                                                                                                                                                                                                       |
| Q-20.10 | Lúc repo riêng tư: chỉ máy owner có token, owner tự cài từng máy?                                      | ok                                                                                                                                                                                                                                        |
| Q-20.11 | Chỉ owner cấp key, hay admin cũng chặn/mở được?                                                        | Cấp sẵn tài khoản cho admin, khóa của admin ẩn và mã hóa để không bị lấy (§3.1)                                                                                                                                                           |
| Q-20.12 | sale / online_sale mặc định chỉ xem quy trình và kết quả?                                              | ok                                                                                                                                                                                                                                        |

## 6. Rủi ro

- Lộ khóa gốc = ai cũng tự cấp được giấy phép → khóa gốc chỉ ở máy owner, mã hóa, có quy trình thay khóa (PSH-105).
- Chặn tài khoản chỉ tới máy có mạng → app đọc sổ đăng ký mỗi lần mở và mỗi giờ.
- Lộ token Cloudflare → kẻ lấy được chỉ xóa hoặc thay được tệp, không giả được chữ ký; app giữ bản cũ khi tệp mới sai chữ ký hoặc có `seq` cũ hơn. Token nằm trong kho khóa mã hóa.
- Kiểm tra cục bộ vượt được bởi người sửa bản cài → giấy phép là kiểm soát truy cập thông thường, không phải bảo vệ chống bẻ khóa.
