//! V2.1: Map Health Check — kiểm tra sức khỏe file Map độc lập (không cần tờ khai/hóa đơn).
//! Map bẩn → mọi kết quả đối chiếu bẩn theo; chặn lỗi ở gốc rẻ hơn sửa từng tờ khai.

use std::collections::HashMap;

use super::config::RuleConfig;
use super::model::{Confidence, Finding, FindingCode};
use super::{pipeline, reader, EngineError};

fn dossier(code: FindingCode, message: String) -> Finding {
    Finding::dossier(code, message, Confidence::Exact, None)
}

/// Đuôi Mã liệu hợp lệ = đúng 3–4 chữ số (vd `...3618`, `...278`).
fn ml_tail_ok(ml: &str) -> bool {
    match ml.rsplit('.').next() {
        Some(tail) => (3..=4).contains(&tail.len()) && tail.chars().all(|c| c.is_ascii_digit()),
        None => false,
    }
}

/// Kiểm tra file Map, trả danh sách vấn đề (finding cấp hồ sơ).
pub fn check_map(map_path: &str, cfg: &RuleConfig) -> Result<Vec<Finding>, EngineError> {
    let (idx, dups, mismatches) = reader::read_map(map_path, cfg)?;

    // Trùng nội bộ + lệch đuôi Tên khai báo (tái dùng logic sẵn có).
    let mut findings = pipeline::map_dossier_findings(&dups, &mismatches);

    // ĐVT hợp lệ = flatten unit_groups ∪ mapDvtAllowed (so sánh uppercase).
    let mut valid_dvt: Vec<String> = Vec::new();
    for g in &cfg.unit_groups {
        valid_dvt.extend(g.iter().map(|u| u.to_uppercase()));
    }
    valid_dvt.extend(cfg.map_dvt_allowed.iter().map(|u| u.to_uppercase()));

    // Duyệt theo thứ tự mã liệu để deterministic.
    let mut keys: Vec<&String> = idx.keys().collect();
    keys.sort();

    // Phát hiện trùng ngữ nghĩa: (Mã hải quan + Model) lặp ở mã liệu khác nhau.
    let mut seen: HashMap<String, String> = HashMap::new();

    for ml in keys {
        let row = &idx[ml];

        if !ml_tail_ok(ml) {
            findings.push(dossier(
                FindingCode::MapMlFormat,
                format!("Mã liệu {ml} có đuôi bất thường (không phải 3–4 chữ số)"),
            ));
        }

        if row.hs_code.is_empty()
            || row.hs_code.len() < 6
            || !row.hs_code.chars().all(|c| c.is_ascii_digit())
        {
            findings.push(dossier(
                FindingCode::MapHsBad,
                format!("Mã liệu {ml}: HS code không hợp lệ (\"{}\")", row.hs_code),
            ));
        }

        if !row.dvt.is_empty() && !valid_dvt.contains(&row.dvt.to_uppercase()) {
            findings.push(dossier(
                FindingCode::MapDvtUnknown,
                format!("Mã liệu {ml}: ĐVT \"{}\" ngoài danh sách đã biết", row.dvt),
            ));
        }

        if row.ten_khai_bao.is_empty() {
            findings.push(dossier(
                FindingCode::MapTenBlank,
                format!("Mã liệu {ml}: Tên khai báo trống"),
            ));
        }

        if !row.model.is_empty() {
            let key = format!("{}|{}", row.ma_hai_quan, row.model);
            if let Some(prev) = seen.get(&key) {
                findings.push(dossier(
                    FindingCode::MapDupSemantic,
                    format!(
                        "Cặp (Mã hải quan {}, Model {}) trùng ở mã liệu {} và {} — nghi ngờ duplicate",
                        row.ma_hai_quan, row.model, prev, ml
                    ),
                ));
            } else {
                seen.insert(key, ml.clone());
            }
        }
    }

    Ok(findings)
}

/// Xuất báo cáo Map (.xlsx): mỗi vấn đề một dòng (Loại · Nội dung).
pub fn write_map_report(out_path: &str, findings: &[Finding]) -> Result<(), EngineError> {
    use rust_xlsxwriter::{Format, Workbook};
    let we = |e: rust_xlsxwriter::XlsxError| EngineError::Write(e.to_string());
    let mut wb = Workbook::new();
    let ws = wb.add_worksheet();
    ws.set_name("Vấn đề Map").map_err(we)?;
    let bold = Format::new().set_bold();
    ws.write_with_format(0, 0, "Loại", &bold).map_err(we)?;
    ws.write_with_format(0, 1, "Nội dung", &bold).map_err(we)?;
    for (i, f) in findings.iter().enumerate() {
        let r = (i + 1) as u32;
        ws.write(r, 0, format!("{:?}", f.code).as_str()).map_err(we)?;
        ws.write(r, 1, f.message.as_str()).map_err(we)?;
    }
    ws.set_column_width(0, 22.0).map_err(we)?;
    ws.set_column_width(1, 90.0).map_err(we)?;
    wb.save(out_path).map_err(we)?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use umya_spreadsheet::new_file;

    // Map có chủ đích bẩn: HS rỗng, ĐVT lạ, Tên trống, đuôi ml sai, cặp trùng ngữ nghĩa.
    fn build_bad_map() -> std::path::PathBuf {
        let p = std::env::temp_dir().join("cc_maphealth_bad.xlsx");
        let mut b = new_file();
        let ws = b.get_sheet_mut(&0).unwrap();
        // header
        ws.get_cell_mut((2u32, 1u32)).set_value("Mã liệu");
        ws.get_cell_mut((3u32, 1u32)).set_value("Mã hải quan");
        ws.get_cell_mut((7u32, 1u32)).set_value("Tên khai báo");
        ws.get_cell_mut((8u32, 1u32)).set_value("ĐVT");
        ws.get_cell_mut((9u32, 1u32)).set_value("HS");
        ws.get_cell_mut((11u32, 1u32)).set_value("Model");
        // row2: OK
        ws.get_cell_mut((2u32, 2u32)).set_value("08.02.04.3618");
        ws.get_cell_mut((3u32, 2u32)).set_value("JL-NL01");
        ws.get_cell_mut((7u32, 2u32)).set_value("Chi tiết A.08.02.04.3618");
        ws.get_cell_mut((8u32, 2u32)).set_value("PCE");
        ws.get_cell_mut((9u32, 2u32)).set_value("8514900000");
        ws.get_cell_mut((11u32, 2u32)).set_value("MD-1");
        // row3: HS rỗng + ĐVT lạ + tên trống + đuôi ml sai (2 chữ số)
        ws.get_cell_mut((2u32, 3u32)).set_value("08.02.04.99");
        ws.get_cell_mut((3u32, 3u32)).set_value("JL-NL02");
        ws.get_cell_mut((7u32, 3u32)).set_value("");
        ws.get_cell_mut((8u32, 3u32)).set_value("XYZ");
        ws.get_cell_mut((9u32, 3u32)).set_value("");
        ws.get_cell_mut((11u32, 3u32)).set_value("MD-2");
        // row4: trùng ngữ nghĩa với row2 (cùng Mã hải quan + Model) nhưng mã liệu khác
        ws.get_cell_mut((2u32, 4u32)).set_value("08.02.04.7777");
        ws.get_cell_mut((3u32, 4u32)).set_value("JL-NL01");
        ws.get_cell_mut((7u32, 4u32)).set_value("Chi tiết A.08.02.04.7777");
        ws.get_cell_mut((8u32, 4u32)).set_value("PCE");
        ws.get_cell_mut((9u32, 4u32)).set_value("8514900000");
        ws.get_cell_mut((11u32, 4u32)).set_value("MD-1");
        umya_spreadsheet::writer::xlsx::write(&b, &p).unwrap();
        p
    }

    #[test]
    fn detects_all_map_defects() {
        let cfg = RuleConfig::default_embedded();
        let p = build_bad_map();
        let f = check_map(p.to_str().unwrap(), &cfg).unwrap();
        let has = |c: FindingCode| f.iter().any(|x| x.code == c);
        assert!(has(FindingCode::MapHsBad), "HS rỗng; findings={f:?}");
        assert!(has(FindingCode::MapDvtUnknown), "ĐVT XYZ lạ");
        assert!(has(FindingCode::MapTenBlank), "Tên khai báo trống");
        assert!(has(FindingCode::MapMlFormat), "đuôi ml .99 chỉ 2 chữ số");
        assert!(has(FindingCode::MapDupSemantic), "cặp mã hải quan+model trùng");
        let _ = std::fs::remove_file(&p);
    }
}
