#Requires -Version 7.0
# Phát hành acc-soft: build bộ cài NSIS, ký manifest.json bằng khóa phát hành (LIC-008).
# Dùng: pwsh scripts/release.ps1 -ReleaseKey <đường dẫn khóa> -Keytool <keytool.exe>
# Không đọc/in nội dung khóa; không push, không tạo release (chỉ in lệnh cho owner).
param(
  [Parameter(Mandatory)][string]$ReleaseKey,
  [Parameter(Mandatory)][string]$Keytool
)
$ErrorActionPreference = 'Stop'
[Console]::OutputEncoding = [Text.Encoding]::UTF8
$root = Split-Path $PSScriptRoot -Parent
$desktop = Join-Path $root 'apps/desktop'
$conf = Get-Content (Join-Path $desktop 'src-tauri/tauri.conf.json') -Raw -Encoding utf8 | ConvertFrom-Json
$v = $conf.version
if ($v -notmatch '^\d+\.\d+\.\d+$') { throw "version không hợp lệ: $v" }
if (-not (Test-Path -LiteralPath $ReleaseKey -PathType Leaf)) { throw "Không thấy tệp khóa: $ReleaseKey" }
if (-not (Test-Path -LiteralPath $Keytool -PathType Leaf)) { throw "Không thấy keytool: $Keytool" }

Push-Location $desktop
try {
  npm run tauri build -- --bundles nsis
  if ($LASTEXITCODE -ne 0) { throw "tauri build lỗi ($LASTEXITCODE)" }
} finally { Pop-Location }

# Tauri đặt đầu ra ở target/ của workspace (gốc repo) hoặc src-tauri/target.
$dirs = @('target', 'apps/desktop/src-tauri/target') | ForEach-Object { Join-Path $root "$_/release/bundle/nsis" } | Where-Object { Test-Path $_ }
$found = @($dirs | ForEach-Object { Get-ChildItem $_ -Filter "$($conf.productName)_${v}_x64-setup.exe" -File })
if ($found.Count -eq 0) { throw "Không thấy bộ cài cho bản $v" }
# Cùng tên có thể có ở cả hai thư mục target: lấy tệp mới nhất.
$built = $found | Sort-Object LastWriteTime -Descending | Select-Object -First 1
Write-Host "Dùng bộ cài: $($built.FullName)"

# Tên tệp phát hành thuần ASCII: GitHub đổi khoảng trắng/ký tự Unicode trong tên tài sản,
# nên URL tải phải dựa trên tên ta tự đặt. Hậu tố -setup.exe là điều PSH yêu cầu.
$assetName = "so-cai_${v}_x64-setup.exe"
$exe = Join-Path $built.DirectoryName $assetName
Copy-Item -LiteralPath $built.FullName -Destination $exe -Force
$url = "https://github.com/Glannt/acc-soft/releases/download/v$v/$assetName"
$manifestPath = Join-Path $built.DirectoryName 'manifest.json'

$json = & $Keytool sign-manifest --key $ReleaseKey --product acc-soft --version $v --channel stable --asset "$exe=$url"
if ($LASTEXITCODE -ne 0) { throw "keytool sign-manifest lỗi ($LASTEXITCODE)" }
[IO.File]::WriteAllText($manifestPath, (($json -join "`n") + "`n"), (New-Object Text.UTF8Encoding $false))

Write-Host "Bộ cài:   $exe"
Write-Host "Manifest: $manifestPath"
Write-Host "Owner chạy lệnh sau để phát hành (script không tự chạy):"
Write-Host "  gh release create v$v `"$exe`" `"$manifestPath`" --repo Glannt/acc-soft --title `"Sổ Cái v$v`" --notes `"Phát hành $v`""
