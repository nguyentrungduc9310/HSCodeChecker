# Customs Checker

Ứng dụng desktop (Tauri 2 · Rust · React) đối chiếu **tờ khai hải quan** (`N.xls/.xlsx`) với **file Map mã** (master data) và **các file hóa đơn JSGJ**, phát hiện sai lệch và xuất `.xlsx` giữ định dạng gốc — bôi vàng ô lệch + cột "Chú thích (đối chiếu)". Offline hoàn toàn, UI tiếng Việt.

**Trạng thái:** Phase 1 + RULE_UPDATE_01 + Phase 2 Auto-fix + logging + **toàn bộ V2 (Đợt 1→5)**. Kế hoạch: `docs/08_V2_IMPLEMENTATION_PLAN.md`.

Tài liệu nghiệp vụ & thiết kế: `customs-checker-docs/` (đọc theo thứ tự `docs/01…05`). Logic engine là port 1:1 của `customs-checker-docs/reference/reference_engine.py` (nguồn chân lý).

## Yêu cầu

- **Rust** (stable, ≥ 1.77) — `rustup`
- **Node** ≥ 18 (đã test trên 25) + npm
- macOS: Xcode Command Line Tools · Windows: WebView2 (có sẵn Win10+)

## Cài đặt & chạy

```bash
npm install
npm run tauri dev        # chạy app dev (mở cửa sổ)
```

## Build & kiểm thử

```bash
# Engine (Rust)
cargo test    --manifest-path src-tauri/Cargo.toml            # unit + golden + e2e
cargo clippy  --manifest-path src-tauri/Cargo.toml --all-targets -- -D warnings

# Frontend
npm run lint                                                  # tsc --noEmit + eslint
npm run build                                                 # bundle frontend

# Đóng gói installer (.app/.dmg trên macOS, .msi/NSIS trên Windows)
npm run tauri build
```

## Cấu trúc

```
src-tauri/src/
  lib.rs                # Tauri commands: validate_files / run_check / cancel_check / export_result
  engine/
    model.rs            # DeclarationRow, MapRow, InvoiceRow, Finding, Confidence, FindingCode
    config.rs           # RuleConfig (SPECS §5) — default_config.json nhúng sẵn
    normalize.rs        # norm/num/normkey/unit_eq/extract_codes/extract_ma_lieu (+ unit test)
    reader.rs           # calamine: đọc .xls/.xlsx + detect loại file theo header (§2.6-V)
    pipeline.rs         # B0→B3 + strict rules §2.6 (port run() của reference)
    writer.rs           # B4: .xlsx (umya edit-in-place) / .xls (rust_xlsxwriter tái tạo)
src/                    # React UI (03_UI_DESIGN): ImportScreen / ProcessScreen / ResultScreen
```

## Golden tests & dữ liệu test

⚠️ **5 bộ hồ sơ hải quan thật bị gitignore và KHÔNG có trong repo.** `tests/golden.rs` tự **SKIP** khi chưa có dữ liệu (nên `cargo test` vẫn xanh) và **bật gate** khi bạn đặt hồ sơ vào (TEST_PLAN §1):

```
testdata/
  dossier1/  1.xls · Map...xlsx · JSGJ-*.xlsx
  …
  dossier5/  5.xls · Map...xlsx · JSGJ-*.xlsx
  expected/  dossier{1..5}.findings.json   (đã có sẵn — kết quả chuẩn)
```

Đặt xong, chạy `cargo test --manifest-path src-tauri/Cargo.toml --test golden` để đối chiếu output engine với kết quả chuẩn.

> ⚠️ **`testdata/expected/*.json` hiện là bản CŨ (trước RULE_UPDATE_01)** — chưa phản ánh `ML_WRONG` / `MAP_INTERNAL_MISMATCH`. Chạy golden bây giờ sẽ báo lệch ở đúng các dòng doc `06 §4` mô tả (vd STT18 giờ ra `ML_WRONG` thay vì `MAP_MA_HANG`).
>
> `reference_engine.py` **đã được cập nhật** theo RULE_UPDATE_01 (khớp bản Rust). Khi có dữ liệu thật, regenerate expected cho từng hồ sơ rồi bật golden gate:
> ```bash
> # deps: pip install pandas xlrd openpyxl   (đã có trên máy dev)
> python customs-checker-docs/reference/reference_engine.py \
>   testdata/dossier3/3.xls testdata/dossier3/Map*.xlsx testdata/dossier3/JSGJ*.xlsx \
>   --json testdata/expected/dossier3.findings.json
> # …lặp cho dossier1..5, sau đó:
> cargo test --manifest-path src-tauri/Cargo.toml --test golden
> ```

Trong khi chưa có dữ liệu thật, engine được kiểm bằng: unit test normalizer (TEST_PLAN §2), pipeline test in-memory (T4/T9/T10…), và **`tests/synthetic_e2e.rs`** — sinh fixture `.xlsx` thật rồi chạy đủ detect → check → xuất file.

## Cập nhật rule

**RULE_UPDATE_01** (`docs/06_RULE_UPDATE_01.md`) — đã implement trong bản Rust:
- Đọc thêm cột **NO** của hóa đơn; `InvoiceRow` có `no` + `mc`.
- **Positional rescue**: khi ghép theo Mã liệu thất bại, tìm toàn pool dòng invoice `NO == STT` **và** khớp cả Lượng+Đơn giá+Trị giá; nếu duy nhất → ghép và (nếu mã khác) phát `ML_WRONG` (mã đúng lấy từ hóa đơn), redirect `eff_ml` sang mã đúng trước khi so Map ⇒ hết kết luận "sai Mã hàng" sai hướng (dossier3 STT18).
- Matching hóa đơn chạy **trước** B1; B1 so Map theo `eff_ml`.
- `MAP_INTERNAL_MISMATCH`: cảnh báo cấp hồ sơ khi đuôi Mã liệu trong "Tên khai báo" của Map lệch cột Mã liệu.
- 2 finding code mới + i18n + UI: `ML_WRONG` (tag nổi bật), `MAP_INTERNAL_MISMATCH` (banner cảnh báo file Map).

> **Ghi chú:** doc 06 ghi "đã implement trong reference_engine.py và regenerate expected", nhưng khi nhận bàn giao **cả hai file trên đĩa vẫn là bản cũ**. Bản Rust được port trực tiếp từ **spec §3 của doc 06**, và `reference_engine.py` **đã được sync lại** cho khớp (cùng logic, cùng thông điệp). Việc còn lại: **regenerate `expected/*.json`** trên dữ liệu thật (lệnh ở mục golden trên) — chưa làm được vì repo không có 5 hồ sơ thật.

## Phase 2 — Auto-fix (SPECS §7, doc 06 §5)

Trên màn hình Kết quả, các dòng có "giá trị đúng" từ Map hiện **checkbox** + nhãn "Sửa được":
- **Chỉ fix lỗi so với Map** (`MAP_MA_HANG` / `MAP_TEN_HANG` / `MAP_HS` / `MAP_DVT`) — nguồn đúng là master. Số liệu hóa đơn (`INV_*`) KHÔNG auto-fix.
- Độ tin cậy: **HIGH** (Mã liệu khớp trực tiếp) / **MEDIUM** (dòng có `ML_WRONG`/`ML_NOT_FOUND` — mã suy luận, hiện dấu `?`). Nút "Chọn tất cả (chắc chắn)" chỉ chọn HIGH.
- **Không đề xuất fix** nếu dòng Map liên quan đang `MAP_INTERNAL_MISMATCH` (master bẩn — doc 06 §5).
- Undo trong phiên: bỏ tick trước khi xuất.

**Phân biệt 2 file xuất:**
| Nút | File | Nội dung |
|---|---|---|
| **Xuất file kết quả** | `<tên gốc>.xlsx` | File để **rà soát**: tô VÀNG ô lệch + cột "Chú thích (đối chiếu)". KHÔNG sửa dữ liệu. |
| **Áp dụng & Xuất file sạch** | `<tên gốc>_fixed.xlsx` | File để **dùng ngay**: đã ghi giá trị đúng vào ô sai (tô XANH LÁ), **không cột chú thích, không ô vàng**; kèm sheet `ChangeLog` (thời điểm · STT · ô · cũ · mới · rule · file nguồn) để truy vết. Ô không auto-fix được (số liệu hóa đơn) giữ nguyên giá trị gốc — theo dõi ở file kết quả. |

Không bao giờ đè file gốc. Command backend: `export_fixed(out_path, fixes, timestamp)`. `ML_WRONG` được fix qua chính `MAP_TEN_HANG` đi kèm (thay cả chuỗi Tên hàng theo Map[mã đúng]).

**Thông báo (UI):** toast xuất-file tự ẩn sau vài giây; nút 🔔 ở titlebar mở trung tâm thông báo (kiểu Teams) để xem lại + bấm "Mở file"/"Mở thư mục". Đã sửa quyền `opener:allow-open-path` (thêm scope `**`, `$HOME/**`) — trước đó nút Mở file bị chặn im lặng do thiếu scope.

## Cài đặt & Nhật ký lỗi

Nút **⚙ (Cài đặt)** ở titlebar mở modal Cài đặt — **nhật ký lỗi nằm trong đây**, không đặt ở menu chính để tránh gây rối người dùng thường.

- Backend logger (`src-tauri/src/applog.rs`) ghi vào thư mục log chuẩn của OS (macOS: `~/Library/Logs/com.customschecker.app/customs-checker.log`).
- **Chỉ ghi lỗi + vài sự kiện quan trọng** (khởi động, xuất file, lệnh thất bại, panic, lỗi frontend chưa bắt) — KHÔNG ghi mọi thao tác/nội dung dữ liệu, tránh đầy bộ nhớ.
- Giới hạn **~512KB**, tự **xoay vòng** giữ thêm 1 file `.log.1` (tổng ≤ ~1MB).
- Modal Cài đặt: **Tải lại** (xem 500 dòng cuối), **Mở thư mục log**, **Xóa log**, hiển thị đường dẫn file.
- Lỗi frontend chưa bắt (`window.onerror`, `unhandledrejection`) + lỗi mở file → gửi về cùng nhật ký qua command `log_event`.
- Commands: `read_log` / `clear_log` / `log_path` / `log_event`.

## V2 Đợt 1 (đã làm) — Map Health + Cả lô

- **V2.2 Cả lô:** `engine::check_lot(Vec<tờ khai>, map, hóa đơn)` — pool hóa đơn dùng chung xuyên tờ khai; `INV_UNCLAIMED` tính một lần cuối lô (kết luận chắc chắn); Map dossier emit 1 lần; positional rescue chỉ bật cho tờ khai thẳng hàng (≥90% NO↔STT, config `rescueMinAlignment`); **checksum lô** (`LOT_CHECKSUM`) khi ≥2 tờ khai; **báo cáo lô** `.xlsx`. UI: khay Tờ khai nhận nhiều file, tab chuyển tờ khai, nút "Xuất báo cáo lô". `check` 1-tờ-khai giữ nguyên (wrapper).
- **V2.1 Map Health:** `engine::map_health::check_map` — 6 kiểm tra (trùng nội bộ, lệch đuôi tên, mã liệu sai định dạng, HS xấu, ĐVT lạ, tên trống, trùng ngữ nghĩa) + báo cáo Map `.xlsx`. UI: nút "🔎 Kiểm tra file Map" (chỉ cần file Map) → modal kết quả + xuất báo cáo.
- Commands: `run_lot`, `export_lot_report`, `check_map_file`, `export_map_report`. Export `export_result`/`export_fixed` chuyển stateless (nhận decl_path + findings từ frontend, hỗ trợ chọn tờ khai trong lô).
- Test: 25 (18 lib gồm alignment/map-health, 5 golden-skip, 2 e2e gồm lô + báo cáo + checksum).

## V2 Đợt 2–5 (đã làm)

- **V2.3 diff classifier:** `MAP_TEN_HANG` gắn `severity` TYPO_KYTU / KHAC_NOI_DUNG (multiset ký tự an toàn); UI badge + sort "khác nội dung" lên đầu; cột chú thích file xuất ghi `[typo ký tự]`/`[khác nội dung]`.
- **V2.4 feedback/suppression:** nút "Báo nhầm" (ghi `feedback.jsonl`) + "Bỏ qua lần sau" (suppress theo mã liệu+code+giá trị, lần sau tự ẩn; **không ẩn số liệu tiền**); quản lý trong Cài đặt. Command `list/add/remove_suppress`, `record_feedback`.
- **V2.5 auto-fix nâng cao:** nút "Fix hết typo ký tự" (chỉ TYPO_KYTU, HIGH); ML_WRONG chặn khi Map đích bẩn; **"Xuất file hoàn chỉnh"** `_final.xlsx` (pristine: không màu, không cột chú thích) + ChangeLog. Command `export_final`.
- **V2.6 PDF (config-driven, cần mẫu):** hóa đơn `.pdf` vào cùng pool qua text-layer (`pdf-extract`); parser **tự kiểm chứng** — chỉ nhận dòng thỏa Lượng×Đơn giá≈Trị giá (an toàn tiền), PDF scan → từ chối. Cần mẫu thật để hiệu chỉnh cột.
- **V2.7 packing list 箱单 (config-driven, cần mẫu):** đối chiếu tổng Lượng 发票↔箱单 theo mã (`PACKING_MISMATCH`); **mặc định TẮT** (`config.packing.enabled`) đến khi chốt cột trên mẫu thật.
- **V2.8 batch + lịch sử + CLI:** bin `cli` (headless, tái dùng engine) hỗ trợ 1 lô, `--batch <thư mục>` nhiều lô, `--map-check`; lịch sử chạy lưu `history.jsonl` + xem trong Cài đặt. (Biểu đồ xu hướng: để lại sau.)

**Cần mẫu/dữ liệu thật để nghiệm thu đầy đủ:** golden 5 hồ sơ, mẫu PDF (V2.6), mẫu 箱单 (V2.7). Logic đã có + test synthetic; chỉ cần hiệu chỉnh cột/regenerate golden khi có dữ liệu.

## Ghi chú thiết kế (khác biệt có chủ đích so với docs)

- **`modelUnitWords`**: dùng thứ tự trong `reference_engine.py` (`mpa,min,mtr,mm,cm,nl,kg,m`) vì code Python là nguồn chân lý (khác list ví dụ ở SPECS §5).
- **Checksum tổng** (Σ trị giá vs Σ amount, SPECS §2.6-S) **không** phát sinh finding — `reference_engine.py` không cài, giữ để không lệch golden.
- **Titlebar**: dùng khung cửa sổ gốc của OS + header trong webview (ổn định hơn custom titlebar cho MVP).
- **Số nguyên đọc từ Excel**: stringify không kèm `.0` (mã/HS). Nếu đối chiếu dữ liệu thật cho thấy cần theo pandas (`123.0`), chỉnh ở `reader::cell_string`.
- **CSP**: đặt giá trị cụ thể trong `tauri.conf.json` (không để `null`).

## Nguyên tắc bất di bất dịch (giữ từ docs)

Engine không đoán · golden test là gate · không ghi đè file gốc · deterministic tuyệt đối · so Tên hàng exact toàn chuỗi · số so sánh sau round(4) · HS đọc dạng text.
