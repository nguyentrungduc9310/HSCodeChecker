//! V2.2: xuất báo cáo tổng hợp cấp lô (.xlsx) — nhiều tờ khai + cảnh báo lô.

use rust_xlsxwriter::{Format, Workbook};

use super::{EngineError, LotOutcome};

fn we(e: rust_xlsxwriter::XlsxError) -> EngineError {
    EngineError::Write(e.to_string())
}

fn base_name(path: &str) -> String {
    std::path::Path::new(path)
        .file_name()
        .and_then(|s| s.to_str())
        .unwrap_or(path)
        .to_string()
}

/// Xuất `.xlsx` báo cáo lô: 1 sheet tổng hợp mỗi tờ khai + 1 sheet cảnh báo lô.
pub fn write_lot_report(out_path: &str, lot: &LotOutcome) -> Result<(), EngineError> {
    let mut wb = Workbook::new();
    let bold = Format::new().set_bold();

    {
        let ws = wb.add_worksheet();
        ws.set_name("Tổng hợp").map_err(we)?;
        for (c, h) in ["Tờ khai", "Số dòng", "Cần chú ý", "Khớp"].iter().enumerate() {
            ws.write_with_format(0, c as u16, *h, &bold).map_err(we)?;
        }
        for (i, d) in lot.declarations.iter().enumerate() {
            let r = (i + 1) as u32;
            ws.write(r, 0, base_name(&d.path).as_str()).map_err(we)?;
            ws.write(r, 1, d.decl_rows as f64).map_err(we)?;
            ws.write(r, 2, d.attention_rows as f64).map_err(we)?;
            ws.write(r, 3, d.ok_rows as f64).map_err(we)?;
        }
        ws.set_column_width(0, 40.0).map_err(we)?;
    }

    {
        let ws = wb.add_worksheet();
        ws.set_name("Cảnh báo lô").map_err(we)?;
        ws.write_with_format(0, 0, "Loại", &bold).map_err(we)?;
        ws.write_with_format(0, 1, "Nội dung", &bold).map_err(we)?;
        for (i, f) in lot.lot_findings.iter().enumerate() {
            let r = (i + 1) as u32;
            ws.write(r, 0, format!("{:?}", f.code).as_str()).map_err(we)?;
            ws.write(r, 1, f.message.as_str()).map_err(we)?;
        }
        ws.set_column_width(0, 22.0).map_err(we)?;
        ws.set_column_width(1, 90.0).map_err(we)?;
    }

    wb.save(out_path).map_err(we)?;
    Ok(())
}
