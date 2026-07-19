//! V2.6: trích hóa đơn từ PDF text-layer → InvoiceRow (vào cùng pool/pipeline).
//!
//! ⚠️ Cần mẫu PDF thật để hiệu chỉnh; ở đây dùng heuristic **tự kiểm chứng**: mỗi dòng
//! có Mã liệu → lấy các số còn lại, chỉ nhận khi tìm được bộ (Lượng, Đơn giá, Trị giá)
//! thỏa Lượng×Đơn giá ≈ Trị giá (INV_MATH). Dòng trích sai không lập được bộ → BỎ (an
//! toàn cho số liệu tiền, đúng thiết kế doc 07 §V2.6). PDF scan (không có text) → TỪ CHỐI.

use std::path::Path;
use std::sync::OnceLock;

use regex::Regex;

use super::config::RuleConfig;
use super::model::InvoiceRow;
use super::normalize::round_prec;
use super::reader::InvoicePool;
use super::EngineError;

fn ml_re() -> &'static Regex {
    static R: OnceLock<Regex> = OnceLock::new();
    R.get_or_init(|| Regex::new(r"08(?:\.\d+)+").unwrap())
}
fn num_re() -> &'static Regex {
    static R: OnceLock<Regex> = OnceLock::new();
    R.get_or_init(|| Regex::new(r"-?\d+(?:\.\d+)?").unwrap())
}
fn inv_no_re() -> &'static Regex {
    static R: OnceLock<Regex> = OnceLock::new();
    R.get_or_init(|| Regex::new(r"(?i)invoice\s*no\.?\s*:?\s*([A-Za-z0-9\-_/]+)").unwrap())
}

/// Tìm bộ (Lượng, Đơn giá, Trị giá) trong danh sách số sao cho L×ĐG ≈ TG.
fn find_math_triple(nums: &[f64]) -> Option<(f64, f64, f64)> {
    let n = nums.len();
    for x in 0..n {
        for y in 0..n {
            for z in 0..n {
                if x == y || y == z || x == z {
                    continue;
                }
                let (q, p, a) = (nums[x], nums[y], nums[z]);
                if q > 0.0 && a > 0.0 && (q * p - a).abs() <= 0.01 + a.abs() * 1e-6 {
                    return Some((q, p, a));
                }
            }
        }
    }
    None
}

/// Parse text (đã trích từ PDF) → các InvoiceRow tự-kiểm-chứng.
pub fn parse_invoice_text(text: &str, invoice_no: &str, cfg: &RuleConfig) -> Vec<InvoiceRow> {
    let prec = cfg.numeric_precision;
    let mut rows = Vec::new();
    for line in text.lines() {
        let Some(m) = ml_re().find(line) else { continue };
        let code = m.as_str().to_string();
        // Bỏ chuỗi Mã liệu khỏi dòng trước khi lấy số (Mã liệu chứa chữ số).
        let rest = line.replacen(&code, " ", 1);
        let nums: Vec<f64> = num_re()
            .find_iter(&rest)
            .filter_map(|t| t.as_str().parse::<f64>().ok())
            .map(|v| round_prec(v, prec))
            .collect();
        if let Some((q, p, a)) = find_math_triple(&nums) {
            rows.push(InvoiceRow {
                invoice: invoice_no.to_string(),
                excel_row: 0,
                no: None,
                mc: code.clone(),
                qty: Some(q),
                unit: String::new(),
                unit_price: Some(p),
                amount: Some(a),
                model: String::new(),
                consumed: false,
            });
        }
    }
    rows
}

/// Đọc 1 file PDF hóa đơn → rows. PDF scan (không có text-layer) → lỗi rõ ràng.
pub fn read_one_pdf(path: &str, cfg: &RuleConfig) -> Result<Vec<InvoiceRow>, EngineError> {
    let text = pdf_extract::extract_text(Path::new(path))
        .map_err(|e| EngineError::Read(format!("PDF: {e}")))?;
    if text.trim().len() < 8 {
        return Err(EngineError::Read(format!(
            "PDF không có text-layer (có thể là bản scan): {path} — cần file Excel hoặc nhập tay"
        )));
    }
    let invoice_no = inv_no_re()
        .captures(&text)
        .and_then(|c| c.get(1))
        .map(|m| m.as_str().to_string())
        .unwrap_or_else(|| {
            Path::new(path)
                .file_stem()
                .and_then(|s| s.to_str())
                .unwrap_or("PDF")
                .to_string()
        });
    Ok(parse_invoice_text(&text, &invoice_no, cfg))
}

/// Gộp các PDF vào pool.
pub fn read_pdf_invoices(paths: &[String], cfg: &RuleConfig) -> Result<InvoicePool, EngineError> {
    let mut pool: InvoicePool = InvoicePool::new();
    for p in paths {
        for row in read_one_pdf(p, cfg)? {
            pool.entry(row.mc.clone()).or_default().push(row);
        }
    }
    Ok(pool)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_valid_math_rows_only() {
        let cfg = RuleConfig::default_embedded();
        let text = "\
STT NO Material Code Model Qty Price Amount Unit
1 08.02.04.3674 MD-X 10 2.5 25.0 PCS
2 08.02.04.3675 MD-Y bang loi khong co so hop le abc
3 08.02.04.3680 MD-Z 4 3 12 SET";
        let rows = parse_invoice_text(text, "JSGJ-PDF-1", &cfg);
        // Dòng 1 và 3 hợp lệ (10×2.5=25; 4×3=12); dòng 2 không có bộ số hợp lệ → bỏ.
        assert_eq!(rows.len(), 2, "chỉ nhận dòng thỏa INV_MATH; rows={rows:?}");
        let r1 = rows.iter().find(|r| r.mc == "08.02.04.3674").unwrap();
        assert_eq!(r1.qty, Some(10.0));
        assert_eq!(r1.amount, Some(25.0));
        assert!(rows.iter().all(|r| r.mc != "08.02.04.3675"));
    }
}
