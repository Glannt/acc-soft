#Requires -Version 7.0
# Kiểm bộ cài trên máy chưa có WebView2: mất mạng thì dừng và báo lỗi, có mạng thì tự tải.
# Gỡ WebView2 và sửa tệp hosts của máy, nên chỉ chạy trên máy CI dùng một lần.
$ErrorActionPreference = 'Stop'
if ($env:GITHUB_ACTIONS -ne 'true') { throw 'Chỉ chạy trên GitHub Actions: script gỡ WebView2 của máy.' }

$root = Split-Path $PSScriptRoot -Parent
$setup = Get-ChildItem (Join-Path $root 'target/release/bundle/nsis') -Filter '*-setup.exe' | Select-Object -First 1
if (-not $setup) { throw 'Không thấy bộ cài NSIS.' }
$appDir = Join-Path $env:RUNNER_TEMP 'so-cai-test'
$exe = Join-Path $appDir 'so-cai.exe'
$client = 'Microsoft\EdgeUpdate\Clients\{F3017226-FE2A-4295-8BDF-00C3A9A7E4C5}'

function Get-WebView2Version {
  foreach ($key in "HKLM:\SOFTWARE\WOW6432Node\$client", "HKCU:\SOFTWARE\$client") {
    $v = (Get-ItemProperty $key -ErrorAction SilentlyContinue)?.pv
    if ($v) { return $v }
  }
}
function Install-App {
  $p = Start-Process $setup.FullName -ArgumentList '/S', "/D=$appDir" -PassThru
  if (-not $p.WaitForExit(300000)) { $p.Kill($true); throw 'Bộ cài chạy quá 5 phút.' }
  $p.ExitCode
}

$old = Get-ChildItem "${env:ProgramFiles(x86)}\Microsoft\EdgeWebView\Application\*\Installer\setup.exe" | Select-Object -First 1
if ($old) {
  Start-Process $old.FullName -ArgumentList '--uninstall', '--msedgewebview', '--system-level', '--force-uninstall' -Wait
}
Write-Host "WebView2 sau khi gỡ: '$(Get-WebView2Version)'"
if (Get-WebView2Version) { throw 'Chưa gỡ được WebView2 nên không kiểm được gì.' }

$hosts = "$env:SystemRoot\System32\drivers\etc\hosts"
$before = [IO.File]::ReadAllText($hosts)
try {
  [IO.File]::WriteAllText($hosts, "$before`r`n127.0.0.1 go.microsoft.com`r`n")
  Clear-DnsClientCache
  $code = Install-App
  Write-Host "Mất mạng: mã thoát $code"
  if ($code -eq 0 -or (Test-Path $exe)) { throw 'Thiếu WebView2 và mất mạng mà bộ cài vẫn báo xong.' }
} finally {
  [IO.File]::WriteAllText($hosts, $before)
  Clear-DnsClientCache
}

$code = Install-App
Write-Host "Có mạng: mã thoát $code, WebView2 '$(Get-WebView2Version)'"
if ($code -ne 0) { throw "Bộ cài lỗi ($code)." }
if (-not (Get-WebView2Version)) { throw 'Bộ cài không cài WebView2.' }
if (-not (Test-Path $exe)) { throw 'Không thấy so-cai.exe sau khi cài.' }
