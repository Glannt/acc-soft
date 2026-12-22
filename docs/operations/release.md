# Phát hành acc-soft kèm manifest ký (CR-020, LIC-008)

Owner là người duy nhất chạy các bước dưới đây: khóa phát hành bí mật nằm ở ổ ngoài của owner, không đưa vào repo, CI hay chat.

## Điều kiện

- PowerShell 7 (`pwsh`) bắt buộc; script từ chối chạy trên Windows PowerShell 5.1. `version` phải dạng `X.Y.Z` (không hậu tố prerelease).
- `keytool.exe` build từ portal-kit: `cargo build -p keytool --release` (trong repo `portal-kit`, nhánh có lệnh `sign-manifest`) -> `target/release/keytool.exe`.
- Tệp khóa phát hành (ví dụ `G:\auth_codes\portal-kit\acc-soft-release.key`). Script chỉ nhận đường dẫn, không đọc hay in nội dung.
- `version` trong `apps/desktop/src-tauri/tauri.conf.json` đã tăng đúng bản cần phát hành; thay đổi đã commit.

## Các bước

1. Chạy script (PowerShell 7):
   `pwsh scripts/release.ps1 -ReleaseKey <đường dẫn khóa> -Keytool <đường dẫn keytool.exe>`
2. Script build NSIS (`npm run tauri build -- --bundles nsis`), tìm đúng một bộ cài của bản đó, rồi sao chép thành `so-cai_<version>_x64-setup.exe` (tên ASCII; GitHub đổi khoảng trắng và ký tự Unicode trong tên tài sản, nên URL trong manifest dựa trên tên này) và ký `manifest.json` cạnh bộ cài (`.../bundle/nsis/`).
3. Chạy lệnh `gh release create v<version> <bộ cài> <manifest.json> --repo Glannt/acc-soft --title ... --notes ...` mà script in ra. Script không tự tạo release, không push.
4. Kiểm `https://github.com/Glannt/acc-soft/releases/latest/download/manifest.json` tải được (HTTP 200, JSON có `product: "acc-soft"` và URL bộ cài tải được). Đây là `manifestUrl` trong D1.

## Ghi chú

- Máy thiếu WebView2: bộ cài tự tải từ Microsoft (cần mạng); không tải được thì dừng với mã lỗi, không cài dở. CI kiểm cả hai trường hợp bằng `scripts/test-installer.ps1`.
- Bộ cài chưa ký Authenticode; PSH chỉ bắt buộc SHA-256 trong manifest khớp (quyết định tạm của kế hoạch 4, chờ owner xác nhận).
- `productName` = `Sổ Cái` để khóa gỡ cài đặt HKCU trùng `displayName` trong danh mục; tệp chạy là `so-cai.exe`.

## Xoay khóa phát hành

1. `keytool gen-key --out <khóa mới>` (không ghi đè tệp có sẵn); `keytool public-key --key <khóa mới>` in khóa công khai.
2. Owner tự cập nhật `products.release_key` của dòng `acc-soft` trong D1 thành khóa công khai mới (wrangler, chạy tay).
3. Phát hành lại bằng khóa mới; manifest ký bằng khóa cũ không còn qua kiểm của PSH sau khi danh mục đổi. Giữ khóa cũ ngoài repo cho tới khi mọi máy nhận danh mục mới.
