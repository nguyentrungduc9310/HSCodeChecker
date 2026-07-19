//! Readers (B0). calamine đọc .xls/.xlsx; detect loại file theo tên header (SPECS §2.6-V).
//! Dùng toạ độ TUYỆT ĐỐI (get_value) để khớp chỉ số cột 0-based như pandas (từ A1).

use std::collections::HashMap;

use calamine::{open_workbook_auto, Data, Range, Reader};
use regex::Regex;
use serde::Serialize;

use super::config::RuleConfig;
use super::model::{DeclarationRow, FileKind, InvoiceRow, MapRow};
use super::normalize::{extract_ma_lieu, norm, parse_num};
use super::EngineError;

/// Pool hóa đơn: material_code → các dòng (giữ thứ tự đọc).
pub type InvoicePool = HashMap<String, Vec<InvoiceRow>>;

/// Kết quả đọc Map: (index theo mã liệu, mã trùng nội bộ, mã lệch đuôi Tên khai báo).
pub type MapData = (HashMap<String, MapRow>, Vec<String>, Vec<(String, String)>);

/// Kết quả nhận diện + đọc nhanh một file (cho UI import).
#[derive(Debug, Clone, Serialize)]
pub struct FileProbe {
    pub kind: FileKind,
    pub rows: usize,
    pub detail: String,
}

// ---- chuyển đổi ô ----

fn cell_string(d: &Data) -> String {
    match d {
        Data::Empty => String::new(),
        Data::String(s) => s.clone(),
        Data::Int(i) => i.to_string(),
        Data::Float(f) => {
            if f.is_finite() && f.fract() == 0.0 {
                format!("{}", *f as i64)
            } else {
                format!("{f}")
            }
        }
        Data::Bool(b) => b.to_string(),
        Data::DateTime(dt) => {
            // HS đôi khi bị format "date" — đọc giá trị số nền, không crash (T16).
            let v = dt.as_f64();
            if v.fract() == 0.0 {
                format!("{}", v as i64)
            } else {
                format!("{v}")
            }
        }
        Data::DateTimeIso(s) => s.clone(),
        Data::DurationIso(s) => s.clone(),
        Data::Error(_) => String::new(),
    }
}

fn cell_num(d: &Data, prec: u32) -> Option<f64> {
    match d {
        Data::Int(i) => Some(super::normalize::round_prec(*i as f64, prec)),
        Data::Float(f) => Some(super::normalize::round_prec(*f, prec)),
        Data::DateTime(dt) => Some(super::normalize::round_prec(dt.as_f64(), prec)),
        Data::String(s) => parse_num(s, prec),
        _ => None,
    }
}

fn is_na(d: Option<&Data>) -> bool {
    matches!(d, None | Some(Data::Empty))
}

fn s(range: &Range<Data>, r: u32, c: u32) -> String {
    range.get_value((r, c)).map(cell_string).unwrap_or_default()
}
fn sn(range: &Range<Data>, r: u32, c: u32) -> String {
    norm(&s(range, r, c))
}
fn n(range: &Range<Data>, r: u32, c: u32, prec: u32) -> Option<f64> {
    range.get_value((r, c)).and_then(|d| cell_num(d, prec))
}

fn last_row(range: &Range<Data>) -> Option<u32> {
    range.end().map(|(r, _)| r)
}

fn header_text(range: &Range<Data>, hdr_row: u32) -> String {
    let Some((_, last_col)) = range.end() else {
        return String::new();
    };
    let mut parts = Vec::new();
    for c in 0..=last_col {
        parts.push(s(range, hdr_row, c));
    }
    norm(&parts.join(" ")).to_lowercase()
}

fn map_err(e: calamine::Error) -> EngineError {
    EngineError::Read(e.to_string())
}

// ---- nhận diện file (auto-classify) ----

/// Nhận diện loại file + đếm số dòng, không parse chi tiết.
pub fn probe(path: &str, cfg: &RuleConfig) -> Result<FileProbe, EngineError> {
    // V2.6: PDF → coi là hóa đơn (trích khi đối chiếu; scan sẽ báo lỗi lúc đọc).
    if path.to_lowercase().ends_with(".pdf") {
        let rows = super::pdf_invoice::read_one_pdf(path, cfg)
            .map(|r| r.len())
            .unwrap_or(0);
        return Ok(FileProbe {
            kind: FileKind::Invoice,
            rows,
            detail: "PDF (text-layer)".to_string(),
        });
    }
    let mut wb = open_workbook_auto(path).map_err(map_err)?;
    let names: Vec<String> = wb.sheet_names().to_vec();

    // 1) Invoice: đặc trưng nhất — sheet tên "发票".
    if let Some(name) = names
        .iter()
        .find(|nm| nm.as_str() == cfg.invoice.sheet || nm.contains("发票"))
        .cloned()
    {
        if let Ok(range) = wb.worksheet_range(&name) {
            let rows = count_invoice_rows(&range, cfg);
            return Ok(FileProbe {
                kind: FileKind::Invoice,
                rows,
                detail: format!("sheet {name}"),
            });
        }
    }

    // 2) Map: header có "Mã liệu/物料号" + "Mã hải quan/Tên khai báo".
    for name in &names {
        if let Ok(range) = wb.worksheet_range(name) {
            let hdr = header_text(&range, cfg.map.header_index());
            let has_key = hdr.contains("mã liệu") || hdr.contains("物料号") || hdr.contains("materialcode");
            let has_hq = hdr.contains("hải quan") || hdr.contains("khai báo");
            if has_key && has_hq {
                let rows = count_map_rows(&range, cfg);
                return Ok(FileProbe {
                    kind: FileKind::Map,
                    rows,
                    detail: format!("sheet {name}"),
                });
            }
        }
    }

    // 3) Declaration: sheet đầu, header có "Tên hàng" + "Mã hàng".
    if let Some(Ok(range)) = wb.worksheet_range_at(cfg.declaration.sheet) {
        let hdr = header_text(&range, cfg.declaration.header_index());
        let looks_decl =
            (hdr.contains("tên hàng") && hdr.contains("mã hàng")) || hdr.contains("mô tả chi tiết");
        if looks_decl {
            let rows = count_decl_rows(&range, cfg);
            return Ok(FileProbe {
                kind: FileKind::Declaration,
                rows,
                detail: format!("sheet #{}", cfg.declaration.sheet + 1),
            });
        }
    }

    // Không nhận diện được → báo header đọc được để người dùng kiểm tra.
    let hint = wb
        .worksheet_range_at(0)
        .and_then(|r| r.ok())
        .map(|r| header_text(&r, 0))
        .unwrap_or_default();
    Ok(FileProbe {
        kind: FileKind::Unknown,
        rows: 0,
        detail: format!("sheets: [{}]; header: {}", names.join(", "), hint),
    })
}

fn count_decl_rows(range: &Range<Data>, cfg: &RuleConfig) -> usize {
    let Some(end) = last_row(range) else { return 0 };
    let mut c = 0;
    for r in cfg.declaration.data_start()..=end {
        if !is_na(range.get_value((r, cfg.declaration.cols.stt))) {
            c += 1;
        }
    }
    c
}
fn count_map_rows(range: &Range<Data>, cfg: &RuleConfig) -> usize {
    let Some(end) = last_row(range) else { return 0 };
    let mut c = 0;
    for r in cfg.map.data_start()..=end {
        if !is_na(range.get_value((r, cfg.map.cols.ma_lieu))) {
            c += 1;
        }
    }
    c
}
fn count_invoice_rows(range: &Range<Data>, cfg: &RuleConfig) -> usize {
    let Some(end) = last_row(range) else { return 0 };
    let mut c = 0;
    for r in cfg.invoice.data_start()..=end {
        let mc = range.get_value((r, cfg.invoice.cols.material_code));
        if !is_na(mc) && !norm(&mc.map(cell_string).unwrap_or_default()).is_empty() {
            c += 1;
        }
    }
    c
}

// ---- đọc chi tiết ----

/// Đọc tờ khai → Vec<DeclarationRow> (SPECS B0).
pub fn read_declaration(path: &str, cfg: &RuleConfig) -> Result<Vec<DeclarationRow>, EngineError> {
    let mut wb = open_workbook_auto(path).map_err(map_err)?;
    let range = wb
        .worksheet_range_at(cfg.declaration.sheet)
        .ok_or_else(|| EngineError::SheetNotFound(format!("#{}", cfg.declaration.sheet)))?
        .map_err(map_err)?;
    let ml_re = Regex::new(&cfg.declaration.ma_lieu_regex)
        .map_err(|e| EngineError::Config(format!("maLieuRegex: {e}")))?;
    let prec = cfg.numeric_precision;
    let cols = &cfg.declaration.cols;

    let mut rows = Vec::new();
    let Some(end) = last_row(&range) else {
        return Ok(rows);
    };
    for r in cfg.declaration.data_start()..=end {
        if is_na(range.get_value((r, cols.stt))) {
            continue;
        }
        let ten_hang = sn(&range, r, cols.ten_hang);
        rows.push(DeclarationRow {
            excel_row: (r + 1) as usize,
            stt: sn(&range, r, cols.stt),
            ma_hang: sn(&range, r, cols.ma_hang),
            ma_hs: sn(&range, r, cols.ma_hs),
            dvt: sn(&range, r, cols.dvt),
            luong: n(&range, r, cols.luong, prec),
            don_gia: n(&range, r, cols.don_gia, prec),
            tri_gia: n(&range, r, cols.tri_gia, prec),
            ma_lieu: extract_ma_lieu(&ten_hang, &ml_re),
            ten_hang,
        });
    }
    Ok(rows)
}

/// Đọc Map → (index, mã trùng nội bộ, mã lệch đuôi Tên khai báo). Giữ dòng ĐẦU khi trùng.
/// mismatches: (mã liệu cột, đuôi trích từ Tên khai báo) khi hai giá trị khác nhau
/// (RULE_UPDATE_01 §3.3 — MAP_INTERNAL_MISMATCH).
// map_entry: hai nhánh khác nhau (ghi dup vs insert), contains_key rõ nghĩa hơn Entry ở đây.
#[allow(clippy::map_entry)]
pub fn read_map(path: &str, cfg: &RuleConfig) -> Result<MapData, EngineError> {
    let mut wb = open_workbook_auto(path).map_err(map_err)?;
    let range = wb
        .worksheet_range(&cfg.map.sheet)
        .map_err(|_| EngineError::SheetNotFound(cfg.map.sheet.clone()))?;
    let cols = &cfg.map.cols;
    let ml_re = Regex::new(&cfg.declaration.ma_lieu_regex)
        .map_err(|e| EngineError::Config(format!("maLieuRegex: {e}")))?;

    let mut idx: HashMap<String, MapRow> = HashMap::new();
    let mut dups: Vec<String> = Vec::new();
    let mut mismatches: Vec<(String, String)> = Vec::new();
    let Some(end) = last_row(&range) else {
        return Ok((idx, dups, mismatches));
    };
    for r in cfg.map.data_start()..=end {
        if is_na(range.get_value((r, cols.ma_lieu))) {
            continue;
        }
        let k = sn(&range, r, cols.ma_lieu);
        if k.is_empty() {
            continue;
        }
        let row = MapRow {
            ma_hai_quan: sn(&range, r, cols.ma_hai_quan),
            ten_khai_bao: sn(&range, r, cols.ten_khai_bao),
            dvt: sn(&range, r, cols.dvt),
            hs_code: sn(&range, r, cols.hs_code),
            model: sn(&range, r, cols.model),
        };
        if idx.contains_key(&k) {
            dups.push(k); // §2.6-V: cảnh báo, giữ dòng đầu
        } else {
            // §3.3: đuôi Mã liệu trong Tên khai báo phải trùng cột Mã liệu.
            if let Some(tail) = extract_ma_lieu(&row.ten_khai_bao, &ml_re) {
                if tail != k {
                    mismatches.push((k.clone(), tail));
                }
            }
            idx.insert(k, row);
        }
    }
    dups.sort();
    dups.dedup();
    Ok((idx, dups, mismatches))
}

/// Gộp POOL tất cả invoice: code → list[row] (SPECS B0, §6).
pub fn read_invoices(paths: &[String], cfg: &RuleConfig) -> Result<InvoicePool, EngineError> {
    let mut pool: InvoicePool = HashMap::new();
    let prec = cfg.numeric_precision;
    let cols = &cfg.invoice.cols;
    let (no_row, no_col) =
        super::config::parse_a1(&cfg.invoice.invoice_no_cell).unwrap_or((5, 4));

    for path in paths {
        // V2.6: hóa đơn PDF → trích qua text-layer (tự kiểm chứng INV_MATH).
        if path.to_lowercase().ends_with(".pdf") {
            for row in super::pdf_invoice::read_one_pdf(path, cfg)? {
                pool.entry(row.mc.clone()).or_default().push(row);
            }
            continue;
        }
        let mut wb = open_workbook_auto(path).map_err(map_err)?;
        let range = wb
            .worksheet_range(&cfg.invoice.sheet)
            .map_err(|_| EngineError::SheetNotFound(cfg.invoice.sheet.clone()))?;
        let inv_no = norm(&s(&range, no_row, no_col))
            .replace("Invoice No:", "")
            .trim()
            .to_string();

        let Some(end) = last_row(&range) else { continue };
        for r in cfg.invoice.data_start()..=end {
            let mc_cell = range.get_value((r, cols.material_code));
            if is_na(mc_cell) {
                continue;
            }
            let code = sn(&range, r, cols.material_code);
            if code.is_empty() {
                continue;
            }
            let no = n(&range, r, cols.no, prec).map(|v| v.round() as i64);
            pool.entry(code.clone()).or_default().push(InvoiceRow {
                invoice: inv_no.clone(),
                excel_row: (r + 1) as usize,
                no,
                mc: code,
                qty: n(&range, r, cols.quantity, prec),
                unit: sn(&range, r, cols.unit),
                unit_price: n(&range, r, cols.unit_price, prec),
                amount: n(&range, r, cols.amount, prec),
                model: sn(&range, r, cols.model),
                consumed: false,
            });
        }
    }
    Ok(pool)
}
