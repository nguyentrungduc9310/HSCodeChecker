//! V2.7: đối chiếu Packing list 箱单 với 发票 (tổng Lượng theo mã).
//!
//! ⚠️ Mặc định TẮT (`config.packing.enabled = false`) — cột 箱单 cần khảo sát trên mẫu
//! thật trước khi bật (đúng quy trình dự án). Logic so khớp bên dưới deterministic và
//! có test synthetic; chỉ cần chỉnh `config.packing.cols` theo mẫu rồi bật.

use std::collections::{BTreeSet, HashMap};

use calamine::{open_workbook_auto, Data, Reader};

use super::config::RuleConfig;
use super::model::{Confidence, Finding, FindingCode};
use super::normalize::{norm, parse_num, round_prec};
use super::reader::InvoicePool;
use super::EngineError;

fn cell_s(range: &calamine::Range<Data>, r: u32, c: u32) -> String {
    match range.get_value((r, c)) {
        Some(Data::String(s)) => norm(s),
        Some(Data::Int(i)) => i.to_string(),
        Some(Data::Float(f)) => {
            if f.fract() == 0.0 {
                format!("{}", *f as i64)
            } else {
                format!("{f}")
            }
        }
        _ => String::new(),
    }
}

fn cell_n(range: &calamine::Range<Data>, r: u32, c: u32, prec: u32) -> Option<f64> {
    match range.get_value((r, c)) {
        Some(Data::Int(i)) => Some(round_prec(*i as f64, prec)),
        Some(Data::Float(f)) => Some(round_prec(*f, prec)),
        Some(Data::String(s)) => parse_num(s, prec),
        _ => None,
    }
}

/// Tổng Lượng theo mã: 发票 (từ pool) vs 箱单 (đọc trực tiếp). Lệch → PackingMismatch.
pub fn check_packing(
    invoice_paths: &[String],
    pool: &InvoicePool,
    cfg: &RuleConfig,
) -> Result<Vec<Finding>, EngineError> {
    if !cfg.packing.enabled {
        return Ok(Vec::new());
    }
    let prec = cfg.numeric_precision;

    // Tổng Lượng 发票 theo mã (từ pool đã đọc).
    let mut inv_totals: HashMap<String, f64> = HashMap::new();
    for (code, rows) in pool {
        let sum: f64 = rows.iter().filter_map(|r| r.qty).sum();
        inv_totals.insert(code.clone(), round_prec(sum, prec));
    }

    // Tổng Lượng 箱单 theo mã.
    let mut pk_totals: HashMap<String, f64> = HashMap::new();
    let pcols = &cfg.packing.cols;
    for path in invoice_paths {
        let mut wb =
            open_workbook_auto(path).map_err(|e| EngineError::Read(e.to_string()))?;
        let Ok(range) = wb.worksheet_range(&cfg.packing.sheet) else {
            continue; // file này không có sheet 箱单 → bỏ qua
        };
        let Some((last_row, _)) = range.end() else { continue };
        for r in cfg.packing.data_start()..=last_row {
            let code = cell_s(&range, r, pcols.material_code);
            if code.is_empty() {
                continue;
            }
            if let Some(q) = cell_n(&range, r, pcols.quantity, prec) {
                *pk_totals.entry(code).or_insert(0.0) += q;
            }
        }
    }

    // So khớp theo hợp mã (deterministic: sort).
    let codes: BTreeSet<&String> = inv_totals.keys().chain(pk_totals.keys()).collect();
    let mut findings = Vec::new();
    for code in codes {
        let a = round_prec(*inv_totals.get(code).unwrap_or(&0.0), prec);
        let b = round_prec(*pk_totals.get(code).unwrap_or(&0.0), prec);
        if (a - b).abs() > cfg.math_tolerance {
            findings.push(Finding::dossier(
                FindingCode::PackingMismatch,
                format!("Mã {code}: tổng Lượng 发票 = {a} ≠ 箱单 = {b}"),
                Confidence::Exact,
                Some(code.clone()),
            ));
        }
    }
    Ok(findings)
}

#[cfg(test)]
mod tests {
    use super::*;
    use umya_spreadsheet::new_file;

    #[test]
    fn packing_mismatch_detected_when_enabled() {
        let mut cfg = RuleConfig::default_embedded();
        cfg.packing.enabled = true;
        cfg.packing.sheet = "箱单".into();
        cfg.packing.header_row = 1;
        cfg.packing.cols.material_code = 1; // cột B
        cfg.packing.cols.quantity = 4; // cột E

        // File có sheet 箱单: mã ML1 tổng 100 (nhưng 发票 pool có 90) → lệch.
        let p = std::env::temp_dir().join("cc_packing.xlsx");
        let mut b = new_file();
        b.new_sheet("箱单").unwrap();
        let ws = b.get_sheet_by_name_mut("箱单").unwrap();
        ws.get_cell_mut((2u32, 1u32)).set_value("Material Code");
        ws.get_cell_mut((5u32, 1u32)).set_value("Quantity");
        ws.get_cell_mut((2u32, 2u32)).set_value("08.02.04.3674");
        ws.get_cell_mut((5u32, 2u32)).set_value_number(100.0);
        umya_spreadsheet::writer::xlsx::write(&b, &p).unwrap();

        // pool 发票: ML1 = 90.
        let mut pool: InvoicePool = HashMap::new();
        pool.insert(
            "08.02.04.3674".into(),
            vec![crate::engine::model::InvoiceRow {
                invoice: "JSGJ-T".into(),
                excel_row: 19,
                no: None,
                mc: "08.02.04.3674".into(),
                qty: Some(90.0),
                unit: "PCS".into(),
                unit_price: Some(1.0),
                amount: Some(90.0),
                model: String::new(),
                consumed: false,
            }],
        );

        let f = check_packing(&[p.to_str().unwrap().to_string()], &pool, &cfg).unwrap();
        assert!(
            f.iter().any(|x| x.code == FindingCode::PackingMismatch),
            "phải phát hiện lệch 90 vs 100; findings={f:?}"
        );

        // Khi TẮT → không finding.
        let mut off = RuleConfig::default_embedded();
        off.packing.enabled = false;
        assert!(check_packing(&[p.to_str().unwrap().to_string()], &pool, &off).unwrap().is_empty());

        let _ = std::fs::remove_file(&p);
    }
}
