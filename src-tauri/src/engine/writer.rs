//! B4: xuất file kết quả GIỮ ĐỊNH DẠNG (BUSINESS_RULES §5, SPECS §2.3-B4, §7).
//!
//! - Input .xlsx  → umya-spreadsheet edit-in-place (giữ 100% định dạng gốc).
//! - Input .xls   → rust_xlsxwriter tái tạo (tương đương thị giác, SPECS §4.1).
//!
//! Hai chế độ xuất:
//!
//! - **Annotated** ("file kết quả"): tô VÀNG ô lệch + cột "Chú thích", KHÔNG sửa dữ liệu.
//! - **Clean** ("file sạch"): áp dụng fix (giá trị đúng, tô XANH LÁ); không cột chú thích, không ô vàng; kèm sheet ChangeLog.
//!
//! KHÔNG BAO GIỜ ghi đè file gốc — luôn xuất file mới.

use std::collections::{BTreeMap, HashMap};
use std::path::Path;

use calamine::{open_workbook_auto, Data, Reader};
use rust_xlsxwriter::{Color, Format, Workbook};

use super::config::RuleConfig;
use super::model::{DiffSeverity, Finding, FixOp};
use super::EngineError;

#[derive(Clone, Copy, PartialEq)]
enum ExportMode {
    /// File kết quả: vàng + cột chú thích, không sửa.
    Annotated,
    /// File sạch: áp dụng fix (tô xanh), không chú thích, có ChangeLog.
    Clean,
    /// File hoàn chỉnh: áp dụng fix, KHÔNG màu, KHÔNG chú thích, có ChangeLog — để nộp.
    Final,
}

fn field_col(cfg: &RuleConfig, key: &str) -> Option<u32> {
    let c = &cfg.declaration.cols;
    Some(match key {
        "stt" => c.stt,
        "ma_hang" => c.ma_hang,
        "ten_hang" => c.ten_hang,
        "ma_hs" => c.ma_hs,
        "luong" => c.luong,
        "dvt" => c.dvt,
        "don_gia" => c.don_gia,
        "tri_gia" => c.tri_gia,
        _ => return None,
    })
}

fn argb(hex6: &str) -> String {
    format!("FF{}", hex6.trim_start_matches('#'))
}
fn rgb(hex6: &str) -> u32 {
    u32::from_str_radix(hex6.trim_start_matches('#'), 16).unwrap_or(0)
}
fn col_letter(mut n: u32) -> String {
    let mut s = String::new();
    while n > 0 {
        let r = ((n - 1) % 26) as u8;
        s.insert(0, (b'A' + r) as char);
        n = (n - 1) / 26;
    }
    s
}

/// Kế hoạch cho một dòng.
#[derive(Default)]
struct RowPlan {
    /// (cột 0-based, giá trị mới) — ô đã sửa (tô xanh) — chỉ ở Clean.
    sets: Vec<(u32, String)>,
    /// cột 0-based tô vàng — chỉ ở Annotated.
    yellow: Vec<u32>,
    /// dòng chú thích — chỉ ở Annotated.
    notes: Vec<String>,
}

fn build_plan(
    cfg: &RuleConfig,
    findings: &[Finding],
    fixes: &[FixOp],
    mode: ExportMode,
) -> BTreeMap<usize, RowPlan> {
    let mut plan: BTreeMap<usize, RowPlan> = BTreeMap::new();
    match mode {
        ExportMode::Clean | ExportMode::Final => {
            for fx in fixes {
                if let Some(col) = field_col(cfg, &fx.cell) {
                    plan.entry(fx.excel_row)
                        .or_default()
                        .sets
                        .push((col, fx.new_value.clone()));
                }
            }
        }
        ExportMode::Annotated => {
            for f in findings {
                let Some(r) = f.excel_row else { continue };
                let e = plan.entry(r).or_default();
                for cell in &f.cells {
                    if let Some(col) = field_col(cfg, cell) {
                        if !e.yellow.contains(&col) {
                            e.yellow.push(col);
                        }
                    }
                }
                let mark = match f.severity {
                    Some(DiffSeverity::TypoKytu) => " [typo ký tự]",
                    Some(DiffSeverity::KhacNoiDung) => " [khác nội dung]",
                    None => "",
                };
                e.notes.push(format!("• {}{}", f.message, mark));
            }
        }
    }
    plan
}

/// "File kết quả" — vàng + cột chú thích, không sửa dữ liệu.
pub fn write_report(
    decl_path: &str,
    out_path: &str,
    findings: &[Finding],
    cfg: &RuleConfig,
) -> Result<(), EngineError> {
    write_export(decl_path, out_path, findings, &[], ExportMode::Annotated, None, cfg)
}

/// "File sạch" — áp dụng `fixes` (xanh) + ChangeLog, không cột chú thích.
pub fn write_report_with_fixes(
    decl_path: &str,
    out_path: &str,
    findings: &[Finding],
    fixes: &[FixOp],
    timestamp: &str,
    cfg: &RuleConfig,
) -> Result<(), EngineError> {
    write_export(decl_path, out_path, findings, fixes, ExportMode::Clean, Some(timestamp), cfg)
}

/// V2.5: xuất "file hoàn chỉnh" (pristine, không màu/không chú thích) + ChangeLog.
pub fn write_report_final(
    decl_path: &str,
    out_path: &str,
    findings: &[Finding],
    fixes: &[FixOp],
    timestamp: &str,
    cfg: &RuleConfig,
) -> Result<(), EngineError> {
    write_export(decl_path, out_path, findings, fixes, ExportMode::Final, Some(timestamp), cfg)
}

fn write_export(
    decl_path: &str,
    out_path: &str,
    findings: &[Finding],
    fixes: &[FixOp],
    mode: ExportMode,
    change_log_ts: Option<&str>,
    cfg: &RuleConfig,
) -> Result<(), EngineError> {
    let plan = build_plan(cfg, findings, fixes, mode);
    let is_xlsx = Path::new(decl_path)
        .extension()
        .map(|e| e.eq_ignore_ascii_case("xlsx"))
        .unwrap_or(false);
    if is_xlsx {
        write_xlsx_inplace(decl_path, out_path, &plan, fixes, mode, change_log_ts, cfg)
    } else {
        write_reconstruct(decl_path, out_path, &plan, fixes, mode, change_log_ts, cfg)
    }
}

fn source_name(decl_path: &str) -> String {
    Path::new(decl_path)
        .file_name()
        .and_then(|s| s.to_str())
        .unwrap_or(decl_path)
        .to_string()
}

const CHANGELOG_HEADERS: [&str; 7] =
    ["Thời điểm", "STT", "Ô", "Giá trị cũ", "Giá trị mới", "Rule", "File nguồn"];

/// Nhánh .xlsx — giữ nguyên định dạng gốc.
fn write_xlsx_inplace(
    decl_path: &str,
    out_path: &str,
    plan: &BTreeMap<usize, RowPlan>,
    fixes: &[FixOp],
    mode: ExportMode,
    change_log_ts: Option<&str>,
    cfg: &RuleConfig,
) -> Result<(), EngineError> {
    let mut book = umya_spreadsheet::reader::xlsx::read(Path::new(decl_path))
        .map_err(|e| EngineError::Write(format!("mở tờ khai .xlsx: {e:?}")))?;
    let fill = argb(&cfg.output.note_column.fill);
    let font = argb(&cfg.output.note_column.font_color);
    let highlight = argb(&cfg.output.highlight_color);
    let green = argb(&cfg.output.fix_color);
    {
        let sheet_idx = cfg.declaration.sheet;
        let ws = book
            .get_sheet_mut(&sheet_idx)
            .ok_or_else(|| EngineError::Write("không tìm thấy sheet tờ khai".into()))?;

        if mode == ExportMode::Annotated {
            let note_col = ws.get_highest_column() + cfg.output.note_column.gap_cols + 1;
            let header_row = cfg.declaration.header_row;
            ws.get_cell_mut((note_col, header_row))
                .set_value(cfg.output.note_column.header.clone());
            {
                let st = ws.get_style_mut((note_col, header_row));
                st.set_background_color(fill.clone());
                st.get_font_mut().set_bold(true);
                st.get_font_mut().get_color_mut().set_argb(font.clone());
                st.get_alignment_mut().set_wrap_text(true);
            }
            for (r, rp) in plan {
                let row_u = *r as u32;
                for col0 in &rp.yellow {
                    ws.get_style_mut((col0 + 1, row_u))
                        .set_background_color(highlight.clone());
                }
                ws.get_cell_mut((note_col, row_u)).set_value(rp.notes.join("\n"));
                let st = ws.get_style_mut((note_col, row_u));
                st.set_background_color(fill.clone());
                st.get_font_mut().get_color_mut().set_argb(font.clone());
                st.get_alignment_mut().set_wrap_text(true);
            }
            ws.get_column_dimension_mut(&col_letter(note_col))
                .set_width(cfg.output.note_column.width);
        } else {
            // Clean/Final: ghi giá trị đúng, không cột chú thích. Clean tô xanh; Final pristine.
            let paint = mode == ExportMode::Clean;
            for (r, rp) in plan {
                let row_u = *r as u32;
                for (col0, val) in &rp.sets {
                    ws.get_cell_mut((col0 + 1, row_u)).set_value(val.clone());
                    if paint {
                        ws.get_style_mut((col0 + 1, row_u))
                            .set_background_color(green.clone());
                    }
                }
            }
        }
    }

    if let Some(ts) = change_log_ts {
        write_changelog_umya(&mut book, ts, fixes, &source_name(decl_path))?;
    }

    umya_spreadsheet::writer::xlsx::write(&book, Path::new(out_path))
        .map_err(|e| EngineError::Write(format!("ghi file kết quả: {e:?}")))?;
    Ok(())
}

fn write_changelog_umya(
    book: &mut umya_spreadsheet::Spreadsheet,
    ts: &str,
    fixes: &[FixOp],
    src: &str,
) -> Result<(), EngineError> {
    let log = book
        .new_sheet("ChangeLog")
        .map_err(|e| EngineError::Write(format!("tạo sheet ChangeLog: {e}")))?;
    for (c, h) in CHANGELOG_HEADERS.iter().enumerate() {
        log.get_cell_mut(((c + 1) as u32, 1u32)).set_value(*h);
    }
    for (i, fx) in fixes.iter().enumerate() {
        let row = (i + 2) as u32;
        let vals = changelog_row(ts, fx, src);
        for (c, v) in vals.iter().enumerate() {
            log.get_cell_mut(((c + 1) as u32, row)).set_value(v.clone());
        }
    }
    Ok(())
}

fn changelog_row(ts: &str, fx: &FixOp, src: &str) -> [String; 7] {
    [
        ts.to_string(),
        fx.stt.clone().unwrap_or_default(),
        fx.cell.clone(),
        fx.old_value.clone(),
        fx.new_value.clone(),
        fx.rule.clone(),
        src.to_string(),
    ]
}

/// Nhánh .xls — tái tạo bằng rust_xlsxwriter.
fn write_reconstruct(
    decl_path: &str,
    out_path: &str,
    plan: &BTreeMap<usize, RowPlan>,
    fixes: &[FixOp],
    mode: ExportMode,
    change_log_ts: Option<&str>,
    cfg: &RuleConfig,
) -> Result<(), EngineError> {
    let mut wb_in =
        open_workbook_auto(decl_path).map_err(|e| EngineError::Write(e.to_string()))?;
    let range = wb_in
        .worksheet_range_at(cfg.declaration.sheet)
        .ok_or_else(|| EngineError::Write("không có sheet tờ khai".into()))?
        .map_err(|e| EngineError::Write(e.to_string()))?;
    let (last_row, last_col) = range.end().unwrap_or((0, 0));

    let mut fixed: HashMap<(u32, u32), String> = HashMap::new();
    let mut yellow: std::collections::HashSet<(u32, u32)> = std::collections::HashSet::new();
    for (r, rp) in plan {
        let row0 = (*r as u32).saturating_sub(1);
        for (col0, val) in &rp.sets {
            fixed.insert((row0, *col0), val.clone());
        }
        for col0 in &rp.yellow {
            yellow.insert((row0, *col0));
        }
    }

    let mut out = Workbook::new();
    let yellow_fmt = Format::new().set_background_color(Color::RGB(rgb(&cfg.output.highlight_color)));
    let green_fmt = Format::new().set_background_color(Color::RGB(rgb(&cfg.output.fix_color)));
    let note_fmt = Format::new()
        .set_background_color(Color::RGB(rgb(&cfg.output.note_column.fill)))
        .set_font_color(Color::RGB(rgb(&cfg.output.note_column.font_color)))
        .set_text_wrap();
    let note_hdr_fmt = note_fmt.clone().set_bold();
    let note_col0 = last_col + cfg.output.note_column.gap_cols + 1;

    {
        let ws = out.add_worksheet();
        for r in 0..=last_row {
            for c in 0..=last_col {
                let c16 = c as u16;
                if let Some(v) = fixed.get(&(r, c)) {
                    if mode == ExportMode::Clean {
                        ws.write_with_format(r, c16, v.as_str(), &green_fmt)
                            .map_err(|e| EngineError::Write(e.to_string()))?;
                    } else {
                        // Final: pristine, không màu.
                        ws.write(r, c16, v.as_str())
                            .map_err(|e| EngineError::Write(e.to_string()))?;
                    }
                    continue;
                }
                let is_y = yellow.contains(&(r, c));
                let res: Result<(), rust_xlsxwriter::XlsxError> = match range.get_value((r, c)) {
                    Some(Data::Int(i)) => write_cell(ws, r, c16, *i as f64, is_y, &yellow_fmt),
                    Some(Data::Float(f)) => write_cell(ws, r, c16, *f, is_y, &yellow_fmt),
                    Some(Data::DateTime(dt)) => write_cell(ws, r, c16, dt.as_f64(), is_y, &yellow_fmt),
                    Some(Data::String(s)) => write_cell(ws, r, c16, s.as_str(), is_y, &yellow_fmt),
                    Some(Data::DateTimeIso(s)) | Some(Data::DurationIso(s)) => {
                        write_cell(ws, r, c16, s.as_str(), is_y, &yellow_fmt)
                    }
                    Some(Data::Bool(b)) => {
                        write_cell(ws, r, c16, b.to_string().as_str(), is_y, &yellow_fmt)
                    }
                    _ => {
                        if is_y {
                            ws.write_with_format(r, c16, "", &yellow_fmt).map(|_| ())
                        } else {
                            Ok(())
                        }
                    }
                };
                res.map_err(|e| EngineError::Write(e.to_string()))?;
            }
        }

        if mode == ExportMode::Annotated {
            ws.write_with_format(
                cfg.declaration.header_index(),
                note_col0 as u16,
                cfg.output.note_column.header.as_str(),
                &note_hdr_fmt,
            )
            .map_err(|e| EngineError::Write(e.to_string()))?;
            for (r, rp) in plan {
                ws.write_with_format(
                    (*r as u32).saturating_sub(1),
                    note_col0 as u16,
                    rp.notes.join("\n").as_str(),
                    &note_fmt,
                )
                .map_err(|e| EngineError::Write(e.to_string()))?;
            }
            ws.set_column_width(note_col0 as u16, cfg.output.note_column.width)
                .map_err(|e| EngineError::Write(e.to_string()))?;
        }
    }

    if let Some(ts) = change_log_ts {
        let src = source_name(decl_path);
        let log = out.add_worksheet();
        log.set_name("ChangeLog")
            .map_err(|e| EngineError::Write(e.to_string()))?;
        for (c, h) in CHANGELOG_HEADERS.iter().enumerate() {
            log.write(0, c as u16, *h)
                .map_err(|e| EngineError::Write(e.to_string()))?;
        }
        for (i, fx) in fixes.iter().enumerate() {
            let vals = changelog_row(ts, fx, &src);
            for (c, v) in vals.iter().enumerate() {
                log.write((i + 1) as u32, c as u16, v.as_str())
                    .map_err(|e| EngineError::Write(e.to_string()))?;
            }
        }
    }

    out.save(out_path)
        .map_err(|e| EngineError::Write(e.to_string()))?;
    Ok(())
}

fn write_cell<T: rust_xlsxwriter::IntoExcelData>(
    ws: &mut rust_xlsxwriter::Worksheet,
    r: u32,
    c: u16,
    v: T,
    is_yellow: bool,
    yellow: &Format,
) -> Result<(), rust_xlsxwriter::XlsxError> {
    if is_yellow {
        ws.write_with_format(r, c, v, yellow).map(|_| ())
    } else {
        ws.write(r, c, v).map(|_| ())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::engine::model::{Confidence, FindingCode};

    fn sample_finding() -> Finding {
        Finding {
            stt: Some("1".into()),
            excel_row: Some(2),
            code: FindingCode::MapTenHang,
            message: "Tên hàng lệch Map".into(),
            cells: vec!["ten_hang".into()],
            confidence: Confidence::Exact,
            expected: Some("gia tri dung".into()),
            actual: Some("noi dung goc".into()),
            severity: None,
            fix: None,
        }
    }

    fn build_src(name: &str) -> std::path::PathBuf {
        let src = std::env::temp_dir().join(format!("cc_fix_src_{name}.xlsx"));
        let mut book = umya_spreadsheet::new_file();
        let ws = book.get_sheet_mut(&0).unwrap();
        ws.get_cell_mut((1u32, 1u32)).set_value("STT");
        ws.get_cell_mut((3u32, 1u32)).set_value("Tên hàng (mô tả chi tiết)");
        ws.get_cell_mut((13u32, 1u32)).set_value("Trị giá");
        ws.get_cell_mut((1u32, 2u32)).set_value("1");
        ws.get_cell_mut((3u32, 2u32)).set_value("noi dung goc");
        ws.get_cell_mut((13u32, 2u32)).set_value("100");
        umya_spreadsheet::writer::xlsx::write(&book, &src).unwrap();
        src
    }

    #[test]
    fn result_file_has_yellow_note_no_change() {
        let cfg = RuleConfig::default_embedded();
        let src = build_src("plain");
        let out = std::env::temp_dir().join("cc_fix_out_plain.xlsx");
        write_report(src.to_str().unwrap(), out.to_str().unwrap(), &[sample_finding()], &cfg).unwrap();
        let re = umya_spreadsheet::reader::xlsx::read(&out).unwrap();
        let ws = re.get_sheet(&0).unwrap();
        assert_eq!(ws.get_value((3u32, 2u32)), "noi dung goc"); // KHÔNG sửa dữ liệu
        let note_col = 13 + cfg.output.note_column.gap_cols + 1;
        assert!(ws.get_value((note_col, 2u32)).contains("Tên hàng lệch Map")); // có cột chú thích
        assert!(re.get_sheet_by_name("ChangeLog").is_none()); // file kết quả: không ChangeLog
        let _ = std::fs::remove_file(&src);
        let _ = std::fs::remove_file(&out);
    }

    #[test]
    fn clean_file_applies_fix_no_note_column() {
        let cfg = RuleConfig::default_embedded();
        let src = build_src("fixed");
        let out = std::env::temp_dir().join("cc_fix_out_fixed.xlsx");
        let fixes = vec![FixOp {
            excel_row: 2,
            cell: "ten_hang".into(),
            old_value: "noi dung goc".into(),
            new_value: "gia tri dung".into(),
            rule: "MAP_TEN_HANG".into(),
            stt: Some("1".into()),
        }];
        write_report_with_fixes(
            src.to_str().unwrap(),
            out.to_str().unwrap(),
            &[sample_finding()],
            &fixes,
            "2026-07-18T10:00:00Z",
            &cfg,
        )
        .unwrap();

        let re = umya_spreadsheet::reader::xlsx::read(&out).unwrap();
        let ws = re.get_sheet(&0).unwrap();
        // Ô ten_hang đã sửa sang giá trị đúng.
        assert_eq!(ws.get_value((3u32, 2u32)), "gia tri dung");
        // File sạch: KHÔNG có cột chú thích.
        let note_col = 13 + cfg.output.note_column.gap_cols + 1;
        assert_eq!(ws.get_value((note_col, 1u32)), "");
        assert_eq!(ws.get_value((note_col, 2u32)), "");
        // Có sheet ChangeLog để truy vết.
        let log = re.get_sheet_by_name("ChangeLog").expect("có ChangeLog");
        assert_eq!(log.get_value((6u32, 2u32)), "MAP_TEN_HANG");
        // File gốc không đổi.
        let orig = umya_spreadsheet::reader::xlsx::read(&src).unwrap();
        assert_eq!(orig.get_sheet(&0).unwrap().get_value((3u32, 2u32)), "noi dung goc");

        let _ = std::fs::remove_file(&src);
        let _ = std::fs::remove_file(&out);
    }
}
