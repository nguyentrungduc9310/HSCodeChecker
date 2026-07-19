<#
  build-windows.ps1 — Build bo cai Windows (.exe NSIS + .msi WiX) cho HS Code Checker.
  Chay tren may Windows 10/11 (64-bit). Xem huong dan day du: docs/BUILD_WINDOWS.md
  Cach chay:
    - Double-click scripts\build-windows.bat, HOAC
    - Mo PowerShell trong thu muc du an va chay:
        powershell -ExecutionPolicy Bypass -File scripts\build-windows.ps1
#>
$ErrorActionPreference = "Stop"
$root = Split-Path -Parent $PSScriptRoot   # scripts\ nam duoi thu muc goc du an
Set-Location $root

Write-Host "==> HS Code Checker - build Windows installer" -ForegroundColor Cyan
Write-Host "    Thu muc du an: $root"

function Have($cmd) { return [bool](Get-Command $cmd -ErrorAction SilentlyContinue) }

# 1) Node.js -----------------------------------------------------------------
if (-not (Have "node")) {
  Write-Host "[X] Chua co Node.js." -ForegroundColor Red
  Write-Host "    Cai bang:  winget install OpenJS.NodeJS.LTS"
  Write-Host "    (hoac tai tai https://nodejs.org) -> mo lai cua so -> chay lai script."
  exit 1
}
Write-Host "[OK] Node $(node --version)"

# 2) Rust (cargo) - tu cai neu thieu ----------------------------------------
if (-not (Have "cargo")) {
  Write-Host "[!] Chua co Rust - dang cai rustup..." -ForegroundColor Yellow
  if (Have "winget") {
    winget install --id Rustlang.Rustup -e --accept-source-agreements --accept-package-agreements
  } else {
    $ri = Join-Path $env:TEMP "rustup-init.exe"
    Invoke-WebRequest -Uri "https://win.rustup.rs/x86_64" -OutFile $ri
    & $ri -y --default-toolchain stable
  }
  $env:Path = "$env:USERPROFILE\.cargo\bin;$env:Path"
}
if (-not (Have "cargo")) {
  Write-Host "[X] Van chua thay 'cargo'. Dong cua so nay, mo PowerShell moi roi chay lai." -ForegroundColor Red
  exit 1
}
Write-Host "[OK] $(cargo --version)"

# 3) MSVC C++ Build Tools (BAT BUOC cho Tauri tren Windows) -----------------
$hasMsvc = $false
$vswhere = "${env:ProgramFiles(x86)}\Microsoft Visual Studio\Installer\vswhere.exe"
if (Test-Path $vswhere) {
  $vc = & $vswhere -latest -products * -requires Microsoft.VisualStudio.Component.VC.Tools.x86.x64 -property installationPath
  if ($vc) { $hasMsvc = $true }
}
if (-not $hasMsvc -and (Have "cl.exe")) { $hasMsvc = $true }
if (-not $hasMsvc) {
  Write-Host "[X] Chua co 'Microsoft C++ Build Tools' (BAT BUOC)." -ForegroundColor Red
  Write-Host "    Cai bang lenh sau (mo PowerShell 'Run as Administrator'):"
  Write-Host '    winget install --id Microsoft.VisualStudio.2022.BuildTools -e --override "--quiet --wait --add Microsoft.VisualStudio.Workload.VCTools --includeRecommended"' -ForegroundColor Gray
  Write-Host "    Hoac tai 'Visual Studio Build Tools' va chon workload 'Desktop development with C++'."
  Write-Host "    Cai xong -> khoi dong lai may -> chay lai script."
  exit 1
}
Write-Host "[OK] MSVC C++ Build Tools"

# 4) Cai dependencies frontend ----------------------------------------------
Write-Host "==> Cai dependencies (npm)..." -ForegroundColor Cyan
if (Test-Path "package-lock.json") { npm ci } else { npm install }

# 5) Build + dong goi --------------------------------------------------------
Write-Host "==> Build release + dong goi (tauri build)... (co the mat vai phut)" -ForegroundColor Cyan
npm run tauri build

# 6) Bao cao ket qua ---------------------------------------------------------
$nsis = Join-Path $root "src-tauri\target\release\bundle\nsis"
$msi  = Join-Path $root "src-tauri\target\release\bundle\msi"
Write-Host ""
Write-Host "==================== XONG ====================" -ForegroundColor Green
Write-Host "Bo cai da tao o:" -ForegroundColor Green
if (Test-Path $nsis) { Get-ChildItem "$nsis\*.exe" -ErrorAction SilentlyContinue | ForEach-Object { Write-Host "   [.exe] $($_.FullName)" } }
if (Test-Path $msi)  { Get-ChildItem "$msi\*.msi"  -ErrorAction SilentlyContinue | ForEach-Object { Write-Host "   [.msi] $($_.FullName)" } }
Write-Host ""
Write-Host "Gui file .exe (khuyen nghi) hoac .msi cho nguoi dung -> chay de cai." -ForegroundColor Green
