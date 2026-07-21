# Kế hoạch cải thiện logic & đặt tên các nút Sửa/Xuất file

> **TRẠNG THÁI: ĐÃ TRIỂN KHAI XONG (Phần A + B)** — 2026-07-20. Gate xanh: 26 lib tests (+4 mới) · 5 golden · 2 e2e · clippy `-D warnings` sạch · `npm run lint`/`build` sạch.
>
> **Cập nhật 2026-07-21 (vị trí chèn Model):** Theo BUSINESS_RULES §43 (Tên hàng = `Mã hải quan#&Tên khai báo`) và cấu trúc `Tên hàng + Model + Mô tả + . + Mã liệu`, `insert_model` giờ chèn Model **ngay TRƯỚC cụm "Mô tả"** (marker mặc định `"hàng mới"`, hằng `DESC_MARKERS` trong pipeline.rs) → đúng vị trí sau Tên hàng. Fallback: trước Mã liệu → nối cuối. **Cần mẫu thật** để xác nhận marker "hàng mới" có phổ quát không; nếu Mô tả khác thì bổ sung marker.
>
> Còn lại: xác nhận marker "Mô tả" trên hồ sơ thật; edge case (MAP_TEN_HANG fires + Map thiếu model → fix Map thắng dedup nên chưa bổ sung model) — xử lý sau khi có dữ liệu; đồng bộ `reference_engine.py`.

> **Cho người thực thi:** Dùng superpowers:executing-plans hoặc subagent-driven-development để làm từng task. Bước có checkbox (`- [ ]`) để theo dõi.

**Mục tiêu:** Sửa logic chọn-để-fix cho nhất quán (mọi lỗi sửa được đều chọn/áp dụng được, kể cả "cần xem lại"), cho phép sửa lỗi Thiếu Model (replace/insert), và đặt lại tên nút + tên file xuất cho rõ ràng, không gây hiểu nhầm.

**Kiến trúc:** Frontend React/Zustand quyết định danh sách fix (`fixplan.ts`) và hiển thị (`ResultScreen.tsx`); Rust engine tính giá trị đúng và ghi file (`pipeline.rs`, `writer.rs`). Fix cho Model phải tính ở **engine** (nơi có `extract_codes`/`normkey`/ten_hang gốc), rồi đính kèm vào Finding để frontend dùng lại.

**Tech Stack:** Rust (calamine, umya-spreadsheet, rust_xlsxwriter, regex, serde) · React 18 + TS + Zustand · Vite.

## Global Constraints (bất di bất dịch — SPECS/CLAUDE.md)

- Engine KHÔNG đoán: fix không chắc → confidence thấp + luôn hiện diff để người dùng tự duyệt; không auto-áp dụng.
- KHÔNG ghi đè file gốc — luôn xuất file mới.
- Số liệu hóa đơn (INV_QTY/PRICE/AMOUNT) KHÔNG auto-fix.
- Deterministic: cùng input → cùng output; sort trước khi emit.
- So sánh Tên hàng với Map = exact match toàn chuỗi (sau norm whitespace).
- Chuỗi UI tập trung ở `src/i18n/vi.ts`.
- Sau mỗi task chạy đủ: `cargo test` · `cargo clippy -- -D warnings` · `npm run lint` · `npm run build`.
- Golden tests là gate — không sửa expected cho qua.

---

## Chẩn đoán hiện trạng (vì sao có vấn đề)

1. **STT Thiếu Model không có checkbox:** `planFixes` (fixplan.ts) chỉ tạo FixOp cho `FIXABLE = [MAP_MA_HANG, MAP_TEN_HANG, MAP_HS, MAP_DVT]`; `MODEL_MISSING` không nằm trong đó và có `actual = null` (bị loại ở dòng 64). → không FixOp → không checkbox.
2. **Chọn "tất cả" chỉ sửa dòng chắc chắn:** nút "Chọn tất cả (chắc chắn)" chỉ `filter(o => o.confidence === "HIGH")` (ResultScreen.tsx:333). Dòng MEDIUM (nhãn "Sửa được ?") bị bỏ. Không có nút chọn HẾT. (Tick tay dòng MEDIUM thì vẫn áp dụng đúng — Rust `write_export` Clean áp dụng mọi op, không lọc.)
3. **Tên nút/file gây nhầm:** 3 file `_ketqua`/`_fixed`/`_final` với nhãn "kết quả"/"sạch"/"hoàn chỉnh" mơ hồ, hậu tố lẫn Việt–Anh.

## Quyết định đã chốt (người dùng xác nhận)

- **Model:** cho sửa; phân biệt **replace** (đã có model nhưng sai) vs **insert** (chưa có → chèn sau tên hàng); đánh dấu "cần xem lại".
- **Chọn để sửa:** một nút **"Chọn tất cả sửa được"** (chọn mọi op) + mỗi dòng hiện nhãn tin cậy (**chắc chắn** / **cần xem lại**); giữ phụ trợ "Chỉ loại chắc chắn" và "Bỏ chọn".
- **File:** giữ 3 file, đổi tên rõ ràng (bảng bên dưới).

### Bảng đặt lại tên (nút + file)

| Hiện tại (nút / file) | MỚI — nút | MỚI — hậu tố file | Ý nghĩa |
|---|---|---|---|
| "Xuất file kết quả" / `_ketqua` | **Xuất bản rà soát** | `_ra_soat.xlsx` | Tô VÀNG mọi ô lệch + cột chú thích, KHÔNG sửa. Để đọc/kiểm tra. |
| "Áp dụng & Xuất file sạch" / `_fixed` | **Áp dụng & Xuất bản đã sửa** | `_da_sua.xlsx` | Sửa dòng đã chọn, tô XANH + sheet ChangeLog. Để xác nhận sửa đúng. |
| "Xuất file hoàn chỉnh" / `_final` | **Xuất bản nộp (sạch)** | `_ban_nop.xlsx` | Sửa dòng đã chọn, KHÔNG màu/chú thích. Để nộp. |
| "Chọn tất cả (chắc chắn)" | **Chọn tất cả sửa được** | — | Chọn MỌI op (HIGH + MEDIUM). |
| "Fix hết typo ký tự" | (bỏ; thay bằng "Chỉ loại chắc chắn") | — | Phụ trợ: chỉ chọn op chắc chắn. |

---

## Cấu trúc file thay đổi

- `src/i18n/vi.ts` — đổi label nút + thông báo; thêm nhãn tin cậy fix.
- `src/lib/fixplan.ts` — thêm `MODEL_MISSING` vào nguồn fix; nhận FixOp do engine tính (field `fix` trên Finding); đổi `FixConfidence` hiển thị.
- `src/screens/ResultScreen.tsx` — nút "Chọn tất cả sửa được" + phụ trợ; badge tin cậy mỗi dòng; nút xuất đổi tên.
- `src/state/store.ts` — đổi hậu tố tên file mặc định (`_ra_soat`/`_da_sua`/`_ban_nop`).
- `src/lib/types.ts` — thêm field `fix?: FixSuggestion | null` vào `Finding`.
- `src-tauri/src/engine/model.rs` — thêm `Finding.fix: Option<FixSuggestion>` + struct `FixSuggestion`.
- `src-tauri/src/engine/pipeline.rs` — khi emit `MODEL_MISSING`, tính fix (replace/insert) và gắn vào Finding.
- `src-tauri/src/engine/normalize.rs` — helper `find_model_token` (phát hiện token model trong ten_hang).

---

# PHẦN A — UX nút & tên file (không đụng engine, rủi ro thấp)

### Task A1: Đổi tên nút & thông báo trong i18n

**Files:**
- Modify: `src/i18n/vi.ts`

**Interfaces:**
- Produces: khóa i18n mới: `actions.exportReview`, `actions.applyFixes`, `actions.exportSubmit`, `actions.selectAllFixable`, `actions.selectHighOnly`, `actions.clearFixSel`; `result.fixConfHigh`, `result.fixConfMaybe`; thông báo `result.exportedReview/exportedFixed/exportedSubmit`.

- [ ] **Bước 1:** Trong `vi.actions`, đổi/`thêm`:
  - `export: "Xuất file kết quả"` → `exportReview: "Xuất bản rà soát"`
  - giữ `applyFixes` nhưng đổi giá trị → `"Áp dụng & Xuất bản đã sửa"`
  - `exportFinal: "Xuất file hoàn chỉnh"` → `exportSubmit: "Xuất bản nộp (sạch)"`
  - `selectAllHigh` → `selectAllFixable: "Chọn tất cả sửa được"`
  - thêm `selectHighOnly: "Chỉ loại chắc chắn"`, `clearFixSel: "Bỏ chọn"`
  - bỏ `fixAllTypo`
- [ ] **Bước 2:** Trong `vi.result`, thêm nhãn tin cậy: `fixConfHigh: "chắc chắn"`, `fixConfMaybe: "cần xem lại"`; đổi text: `exported → "Đã xuất bản rà soát"`, `exportedFixed → "Đã xuất bản đã sửa"`, `exportedFinal → "Đã xuất bản nộp"`. Cập nhật tooltip.
- [ ] **Bước 3:** `npm run lint` — sửa mọi tham chiếu khóa cũ (sẽ đỏ ở ResultScreen/store; sửa ở A2/A3).

### Task A2: Nút chọn "tất cả sửa được" + phụ trợ + badge tin cậy

**Files:**
- Modify: `src/screens/ResultScreen.tsx`

**Interfaces:**
- Consumes: `fixPlan: FixOp[]`, `selectedFixes: Set<string>`, `setSelectedFixes`, `toggleFixes`.

- [ ] **Bước 1:** Thay cụm nút hành động (dòng ~325–345). Thứ tự:
  - `Chọn tất cả sửa được` → `setSelectedFixes(fixPlan.map(fixKey))`
  - `Chỉ loại chắc chắn` → `setSelectedFixes(fixPlan.filter(o => o.confidence === "HIGH").map(fixKey))`
  - `Bỏ chọn` → `setSelectedFixes([])`
- [ ] **Bước 2:** Trong `Row`, đổi nhãn "Sửa được"/"Sửa được ?" → badge tin cậy: HIGH = `vi.result.fixConfHigh` (class `map`), MEDIUM = `vi.result.fixConfMaybe` (class `model`). Không đổi điều kiện hiện checkbox (`fixConf` non-null ⇔ có op).
- [ ] **Bước 3:** Đổi 3 nút xuất: `vi.actions.exportReview` (nút thường), `vi.actions.applyFixes` (primary), `vi.actions.exportSubmit`. Bỏ tham chiếu `fixAllTypo`/`selectAllHigh`.
- [ ] **Bước 4:** `npm run lint && npm run build` — phải sạch.

### Task A3: Đổi hậu tố tên file mặc định

**Files:**
- Modify: `src/state/store.ts`

- [ ] **Bước 1:** `doExport` defaultPath `_ketqua` → `_ra_soat`; thông báo `vi.result.exported`.
- [ ] **Bước 2:** `doExportFixed` `_fixed` → `_da_sua`.
- [ ] **Bước 3:** `doExportFinal` `_final` → `_ban_nop`.
- [ ] **Bước 4:** `npm run lint && npm run build`.

**Kiểm thử Phần A (thủ công):** chạy 1 hồ sơ → thấy 1 nút "Chọn tất cả sửa được" chọn cả dòng "cần xem lại"; xuất "bản đã sửa" thấy MỌI dòng đã chọn tô xanh (kể cả MEDIUM); tên file `_ra_soat/_da_sua/_ban_nop`.

---

# PHẦN B — Cho phép sửa lỗi Thiếu Model (engine, rủi ro cao hơn)

> Nguyên tắc: engine TÍNH giá trị đề xuất (nơi có ten_hang gốc + helper), gắn vào Finding; fix Model luôn confidence **MEDIUM ("cần xem lại")** và luôn hiện diff. Cần kiểm chứng trên hồ sơ thật trước khi tin.

### Task B1: Model dữ liệu — thêm `FixSuggestion` vào Finding

**Files:**
- Modify: `src-tauri/src/engine/model.rs`
- Modify: `src/lib/types.ts`

**Interfaces:**
- Produces (Rust): 
  ```rust
  #[derive(Debug, Clone, Serialize, Deserialize)]
  #[serde(rename_all = "camelCase")]
  pub struct FixSuggestion {
      pub cell: String,          // "ten_hang"
      pub old_value: String,     // ten_hang gốc
      pub new_value: String,     // ten_hang sau sửa
      pub kind: FixKind,         // Replace | Insert
  }
  #[derive(Debug, Clone, Serialize, Deserialize)]
  #[serde(rename_all = "SCREAMING_SNAKE_CASE")]
  pub enum FixKind { Replace, Insert }
  ```
  và `Finding { …, #[serde(default, skip_serializing_if="Option::is_none")] pub fix: Option<FixSuggestion> }`.
- Produces (TS): `Finding.fix?: { cell: string; oldValue: string; newValue: string; kind: "REPLACE" | "INSERT" } | null`.

- [ ] **Bước 1 (test đỏ):** thêm test serde ở `model.rs`: một `Finding` có `fix: Some(FixSuggestion{ kind: Replace, .. })` serialize ra JSON chứa `"fix":{"kind":"REPLACE"...}` và `newValue`.
- [ ] **Bước 2:** thêm struct + field; các nơi tạo `Finding` hiện dùng constructor `Finding::row`/`dossier` → thêm mặc định `fix: None` (hoặc để `#[serde(default)]` + `..Default`). Kiểm tra `Finding::row` set `fix: None`.
- [ ] **Bước 3:** `cargo test model::` xanh; cập nhật `src/lib/types.ts` thêm field.
- [ ] **Bước 4:** `cargo clippy -- -D warnings` sạch.

### Task B2: Helper phát hiện token Model trong ten_hang

**Files:**
- Modify: `src-tauri/src/engine/normalize.rs`

**Interfaces:**
- Produces: `pub fn find_model_token(ten_hang: &str, expected: &str, unit_words: &[String]) -> Option<String>` — trả về token trong ten_hang "cùng họ" với `expected` (cùng tiền tố chữ cái, vd cùng "JL-CZ-") nhưng KHÁC `expected`; `None` nếu không có (⇒ case insert).

- [ ] **Bước 1 (test đỏ):** `normalize.rs` tests:
  - `find_model_token("... JL-CZ-30301 ... 08.02.04.241", "JL-CZ-30201", &u) == Some("JL-CZ-30301")` (case replace)
  - `find_model_token("Vòng đệm ... 08.02.04.241", "JL-CZ-30201", &u) == None` (case insert)
  - không nhầm mã liệu `08.x` thành model.
- [ ] **Bước 2:** cài đặt: `extract_codes(ten_hang, unit_words)` → loại token khớp regex mã liệu (`cfg`); lấy tiền tố chữ-cái của `expected` (ký tự tới số/gạch đầu tiên, vd "JL-CZ-"); chọn token đầu tiên cùng tiền tố mà `normkey(token) != normkey(expected)`.
- [ ] **Bước 3:** `cargo test normalize::` xanh.

### Task B3: Sinh fix cho MODEL_MISSING trong pipeline

**Files:**
- Modify: `src-tauri/src/engine/pipeline.rs` (khối B3 model check ~502–521)

**Interfaces:**
- Consumes: `find_model_token` (B2), `FixSuggestion`/`FixKind` (B1).

- [ ] **Bước 1 (test đỏ):** thêm test pipeline:
  - Case replace: decl ten_hang có model sai cùng họ + invoice model đúng ⇒ finding MODEL_MISSING có `fix.kind == Replace`, `new_value` = ten_hang với token sai được thay bằng đúng.
  - Case insert: decl ten_hang không có model ⇒ `fix.kind == Insert`, `new_value` = ten_hang + " " + model (chèn SAU phần mô tả, TRƯỚC mã liệu nếu mã liệu ở cuối; nếu không xác định được vị trí mã liệu thì append cuối).
- [ ] **Bước 2:** khi `!miss.is_empty()`: với `expected = joined` (một hoặc nhiều code — xử lý từng code, chọn code đầu để đề xuất, ghi chú nếu >1):
  - `Some(tok) = find_model_token(ten_hang, code, words)` ⇒ `new = ten_hang.replace(tok, code)`, `kind=Replace`.
  - `None` ⇒ chèn: nếu ten_hang chứa mã liệu ở cuối → chèn `code` ngay trước mã liệu; else append. `kind=Insert`.
  - set `finding.actual = Some(ten_hang gốc)` (để UI hiện diff), `finding.fix = Some(FixSuggestion{cell:"ten_hang", old_value: ten_hang, new_value: new, kind})`.
  - Giữ `confidence = Heuristic`.
- [ ] **Bước 3:** `cargo test pipeline::` xanh; đảm bảo test cũ `model_paren_no_false_positive` vẫn xanh (không tạo fix khi không có miss).
- [ ] **Bước 4:** `cargo clippy -- -D warnings` sạch.

### Task B4: fixplan nhận fix từ engine (Model + tổng quát)

**Files:**
- Modify: `src/lib/fixplan.ts`

**Interfaces:**
- Consumes: `Finding.fix` (B1).

- [ ] **Bước 1:** trong `planFixes`, sau vòng FIXABLE, với mỗi finding có `f.fix`: push FixOp từ `f.fix` (`cell`, `oldValue`, `newValue`, `rule = f.code`, `confidence = "MEDIUM"`, `severity = null`, `stt`). Vẫn áp dụng chặn "master bẩn" (dirty) cho dòng đó.
- [ ] **Bước 2:** không đổi `FIXABLE` (Map fixes giữ nguyên); Model đến qua `f.fix`. Tránh nhân đôi (Model không nằm trong FIXABLE nên không trùng).
- [ ] **Bước 3:** `npm run lint && npm run build`.

**Kiểm thử Phần B (thủ công + golden):** chạy hồ sơ thật có Thiếu Model → dòng Model có checkbox (nhãn "cần xem lại"), diff hiện `ten_hang cũ → ten_hang mới`; chọn + "Xuất bản đã sửa" → ô ten_hang tô xanh với giá trị mới đúng (replace hoặc insert). Chạy `cargo test` (golden) — nếu expected đổi vì có thêm `fix`, cập nhật expected bằng chính reference (không sửa tay cho qua).

---

## Thứ tự thực thi đề xuất
Phần A trước (giá trị cao, rủi ro thấp, nghiệm thu được ngay) → rồi Phần B (cần hồ sơ thật để chỉnh heuristic model). B1→B2→B3→B4 theo đúng thứ tự (phụ thuộc kiểu dữ liệu).

## Self-review (đã rà theo spec)
- Bao phủ cả 3 vấn đề người dùng nêu (checkbox Model, chọn-tất-cả, tên nút/file). ✅
- Không đổi hành vi số liệu hóa đơn, không auto-fix; Model luôn MEDIUM + hiện diff. ✅
- Kiểu dữ liệu nhất quán: `FixSuggestion.newValue`/`kind` dùng thống nhất Rust↔TS (camelCase/SCREAMING_SNAKE). ✅
- Rủi ro còn lại: heuristic `find_model_token` (tiền tố "cùng họ") và vị trí chèn — cần calibrate trên 5 hồ sơ thật; đã đánh dấu MEDIUM để người dùng duyệt.
