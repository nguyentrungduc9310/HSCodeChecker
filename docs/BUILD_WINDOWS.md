# Tạo bộ cài Windows cho HS Code Checker

> **Điểm mấu chốt:** Bộ cài Windows (`.exe` / `.msi`) **phải được build trên máy Windows**.
> Không thể build từ macOS (giới hạn của Tauri: dùng WebView2 + bộ đóng gói WiX/NSIS chỉ chạy trên Windows).
> Bản `.app`/`.dmg` chỉ chạy trên Mac; Windows cần bộ cài riêng.

Sau khi build xong bạn sẽ có **2 loại bộ cài** trong `src-tauri\target\release\bundle\`:

| File | Vị trí | Ghi chú |
|---|---|---|
| `HS Code Checker_0.1.0_x64-setup.exe` | `...\bundle\nsis\` | **Khuyến nghị** — trình cài NSIS, gọn, dễ dùng |
| `HS Code Checker_0.1.0_x64_en-US.msi` | `...\bundle\msi\` | Bản MSI (WiX) — hợp cho cài qua Group Policy/IT |

Gửi 1 trong 2 file này cho người dùng → chạy để cài. Cài xong app **chạy hoàn toàn offline**.

---

## Cách nhanh nhất (1 chạm)

### Bước 1 — Chuẩn bị máy Windows 10/11 (64-bit)
Cần 3 thứ (script sẽ tự kiểm tra và cài giúp Rust nếu thiếu):

1. **Node.js LTS** — `winget install OpenJS.NodeJS.LTS` (hoặc tải tại https://nodejs.org)
2. **Rust** — script tự cài, hoặc `winget install Rustlang.Rustup`
3. **Microsoft C++ Build Tools** (BẮT BUỘC) — mở PowerShell **Run as Administrator**:
   ```powershell
   winget install --id Microsoft.VisualStudio.2022.BuildTools -e --override "--quiet --wait --add Microsoft.VisualStudio.Workload.VCTools --includeRecommended"
   ```
   Hoặc tải **Visual Studio Build Tools** rồi chọn workload **"Desktop development with C++"**.

> **WebView2:** Windows 11 và đa số Windows 10 đã có sẵn. Nếu máy đích không có internet, xem mục **"Cài đặt hoàn toàn offline"** bên dưới.

### Bước 2 — Chép mã nguồn qua máy Windows
Chép **cả thư mục dự án**, NHƯNG **bỏ 3 thư mục nặng** này (không cần, sẽ tự tạo lại):
`node_modules\`, `src-tauri\target\`, `dist\`

Cách gọn nhất: dùng file zip mã nguồn (xem mục "Tạo gói mã nguồn để chuyển" cuối tài liệu), giải nén trên Windows.

### Bước 3 — Chạy build
- **Double-click** `scripts\build-windows.bat`, hoặc
- Mở PowerShell trong thư mục dự án và chạy:
  ```powershell
  powershell -ExecutionPolicy Bypass -File scripts\build-windows.ps1
  ```

Script sẽ: kiểm tra công cụ → `npm ci` → `npm run tauri build` → in ra đường dẫn file `.exe`/`.msi`.
Lần đầu mất vài phút (biên dịch Rust). Xong là có bộ cài.

---

## Cách thủ công (từng lệnh)

Trong thư mục dự án trên Windows:
```powershell
npm ci
npm run tauri build
```
Kết quả:
- `src-tauri\target\release\bundle\nsis\*.exe`
- `src-tauri\target\release\bundle\msi\*.msi`

---

## Cài đặt hoàn toàn offline (máy đích không có internet)

Mặc định, trình cài dùng chế độ `downloadBootstrapper`: nếu máy đích **chưa có WebView2** thì lúc cài sẽ tải WebView2 từ Internet (~2MB). Với môi trường hải quan bị khóa mạng, hãy nhúng luôn WebView2 vào bộ cài để **cài offline 100%**:

Mở `src-tauri/tauri.conf.json`, trong `bundle` thêm khối `windows`:
```json
"bundle": {
  "active": true,
  "targets": "all",
  "windows": {
    "webviewInstallMode": { "type": "offlineInstaller" }
  },
  ...
}
```
- `offlineInstaller`: nhúng trọn bộ cài WebView2 → bộ cài offline hoàn toàn, nhưng **file cài tăng ~130–180MB**.
- Muốn bộ cài nhỏ lại (máy đích có internet): bỏ khối trên hoặc để `{ "type": "downloadBootstrapper" }` (mặc định).

Sửa xong chạy lại build. (Cần internet lúc **build** để tải gói WebView2 nhúng vào.)

---

## Dùng GitHub Actions (build trên cloud) ✅ — cả Windows + macOS

Đã có sẵn workflow: **`.github/workflows/build.yml`** — build song song trên runner Windows **và** macOS của GitHub rồi cho tải bộ cài về (matrix). **Dùng được với tài khoản GitHub Free.**

Sản phẩm sau mỗi lần chạy (mục **Artifacts**):
- `hs-code-checker-windows` → `.exe` (NSIS) + `.msi` (WiX)
- `hs-code-checker-macos-arm64` → `.dmg` (Apple Silicon)

> **macOS chưa ký số:** bản `.dmg` từ CI (và bản build tại máy) chưa có chữ ký Apple → mở lần đầu phải **chuột phải → Open** (hoặc gỡ cờ cách ly: `xattr -dr com.apple.quarantine "/Applications/HS Code Checker.app"`). Muốn ký hợp lệ cần tài khoản Apple Developer (99$/năm) — chi phí của Apple, không phải GitHub. Runner `macos-latest` là Apple Silicon (arm64); nếu cần bản Intel phải thêm target `x86_64-apple-darwin`.

**Chi phí (tài khoản Free):**
- Repo **public**: Actions **miễn phí không giới hạn phút**.
- Repo **private**: **2.000 phút/tháng miễn phí**. Runner Windows tính hệ số **×2**, một lần build ≈ 8–15 phút thực → ≈ 16–30 phút bị trừ. Tức khoảng **60–100 lần build/tháng** trong hạn free — quá đủ.
- Lưu trữ artifact free 500MB (bộ cài mặc định ~3MB; nếu bật `offlineInstaller` ~180MB thì giữ ít bản, tự hết hạn sau 30 ngày).

> **Khuyến nghị dùng repo PRIVATE** (đây là công cụ nội bộ). `.gitignore` đã chặn `testdata/` (dữ liệu thật), `customs-checker-docs/` (tài liệu nội bộ) — **không bị đẩy lên**.

**Các bước:**
```bash
# 1) Tạo git repo cục bộ (chạy trên Mac, trong thư mục dự án)
git init && git add -A && git commit -m "chore: initial commit"

# 2) Tạo repo PRIVATE trên GitHub rồi đẩy lên
#    - Cách A (có gh CLI):
gh repo create HSCodeChecker --private --source=. --push
#    - Cách B (thủ công): tạo repo rỗng trên github.com rồi:
git remote add origin https://github.com/<tên-bạn>/HSCodeChecker.git
git branch -M main && git push -u origin main
```
```
# 3) Trên GitHub: tab "Actions" -> chọn "Build Windows Installer"
#    -> bấm "Run workflow" -> chờ ~10 phút
# 4) Mở lần chạy đó -> mục "Artifacts" -> tải "hs-code-checker-windows" (chứa .exe + .msi)
```

Muốn build tự động khi phát hành: đẩy tag `git tag v0.1.0 && git push --tags` — workflow tự chạy.

---

## Xử lý lỗi thường gặp

| Triệu chứng | Nguyên nhân / cách sửa |
|---|---|
| `cargo` / `npm` "not recognized" sau khi vừa cài | Đóng cửa sổ terminal, **mở cái mới** (PATH chưa nạp lại), chạy lại. |
| `error: linker 'link.exe' not found` | Thiếu **MSVC C++ Build Tools** — cài theo Bước 1 mục 3, khởi động lại máy. |
| `error: Microsoft Visual C++ ... required` | Như trên. |
| Build treo/chậm lần đầu | Bình thường — Rust biên dịch từ đầu (release + LTO). Lần sau nhanh hơn. |
| App cài xong mở lên trắng màn / báo thiếu WebView2 | Máy đích thiếu WebView2 và không có mạng → dùng chế độ `offlineInstaller` ở trên. |
| Script bị chặn bởi ExecutionPolicy | Chạy: `powershell -ExecutionPolicy Bypass -File scripts\build-windows.ps1` |

---

## Tạo gói mã nguồn để chuyển (chạy trên Mac)

Trên Mac, tạo 1 file zip mã nguồn gọn (bỏ node_modules/target/dist và dữ liệu nhạy cảm) để mang qua Windows:
```bash
cd /Users/nguyentrungduc/Projects/HSCodeChecker
zip -r HSCodeChecker-src.zip . \
  -x 'node_modules/*' 'src-tauri/target/*' 'dist/*' 'testdata/*' \
     'customs-checker-docs/*' '.git/*' '.harness-mem/*' '.claude/*' '.DS_Store'
```
Chép `HSCodeChecker-src.zip` qua Windows → giải nén → làm theo **Cách nhanh nhất** ở trên.
