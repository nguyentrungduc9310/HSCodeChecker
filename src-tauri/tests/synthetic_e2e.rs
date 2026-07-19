//! End-to-end test trên fixture .xlsx tổng hợp (không cần dữ liệu hải quan thật).
//! Bao phủ: reader (toạ độ tuyệt đối), detect_file_kind, pipeline, writer.

use std::path::PathBuf;

use customs_checker_lib::engine::model::FileKind;
use customs_checker_lib::engine::{check, check_lot, probe_file, writer, RuleConfig};
use umya_spreadsheet::{new_file, writer as uxl_writer, Spreadsheet};

const ML1: &str = "08.02.04.3674";
const ML2: &str = "08.02.04.3675";

fn tmp(name: &str) -> PathBuf {
    std::env::temp_dir().join(format!("cc_e2e_{name}"))
}

fn save(book: &Spreadsheet, path: &PathBuf) {
    uxl_writer::xlsx::write(book, path).unwrap();
}

/// Tờ khai: dòng 2 lệch Tên hàng (mất '×'); dòng 3 khớp hoàn toàn.
fn build_declaration(tag: &str) -> PathBuf {
    let mut b = new_file();
    let ws = b.get_sheet_mut(&0).unwrap();
    // header (row 1)
    ws.get_cell_mut((1u32, 1u32)).set_value("STT");
    ws.get_cell_mut((2u32, 1u32)).set_value("Mã hàng");
    ws.get_cell_mut((3u32, 1u32)).set_value("Tên hàng (mô tả chi tiết)");
    ws.get_cell_mut((4u32, 1u32)).set_value("Mã HS");
    ws.get_cell_mut((7u32, 1u32)).set_value("ĐVT");
    // row 2 — typo tên hàng
    ws.get_cell_mut((1u32, 2u32)).set_value("1");
    ws.get_cell_mut((2u32, 2u32)).set_value("JL-NL42");
    ws.get_cell_mut((3u32, 2u32))
        .set_value(format!("JL-NL42#&Vòng đệm phi 2925.3 hàng mới 100%.{ML1}"));
    ws.get_cell_mut((4u32, 2u32)).set_value("8514900000");
    ws.get_cell_mut((6u32, 2u32)).set_value_number(5.0);
    ws.get_cell_mut((7u32, 2u32)).set_value("PCE");
    ws.get_cell_mut((10u32, 2u32)).set_value_number(1.0);
    ws.get_cell_mut((13u32, 2u32)).set_value_number(5.0);
    // row 3 — khớp hoàn toàn
    ws.get_cell_mut((1u32, 3u32)).set_value("2");
    ws.get_cell_mut((2u32, 3u32)).set_value("JL-NL43");
    ws.get_cell_mut((3u32, 3u32))
        .set_value(format!("JL-NL43#&Chi tiết B hàng mới 100%.{ML2}"));
    ws.get_cell_mut((4u32, 3u32)).set_value("8514900000");
    ws.get_cell_mut((6u32, 3u32)).set_value_number(10.0);
    ws.get_cell_mut((7u32, 3u32)).set_value("PCE");
    ws.get_cell_mut((10u32, 3u32)).set_value_number(2.0);
    ws.get_cell_mut((13u32, 3u32)).set_value_number(20.0);

    let p = tmp(&format!("declaration_{tag}.xlsx"));
    save(&b, &p);
    p
}

/// Map (sheet Sheet1): 2 mã liệu, tên khai báo chuẩn.
fn build_map(tag: &str) -> PathBuf {
    let mut b = new_file();
    let ws = b.get_sheet_mut(&0).unwrap(); // "Sheet1"
    ws.get_cell_mut((2u32, 1u32)).set_value("Mã liệu/物料号");
    ws.get_cell_mut((3u32, 1u32)).set_value("Mã hải quan");
    ws.get_cell_mut((7u32, 1u32)).set_value("Tên khai báo");
    ws.get_cell_mut((8u32, 1u32)).set_value("ĐVT");
    ws.get_cell_mut((9u32, 1u32)).set_value("HS code");
    // ML1
    ws.get_cell_mut((2u32, 2u32)).set_value(ML1);
    ws.get_cell_mut((3u32, 2u32)).set_value("JL-NL42");
    ws.get_cell_mut((7u32, 2u32))
        .set_value(format!("Vòng đệm phi 292×5.3 hàng mới 100%.{ML1}"));
    ws.get_cell_mut((8u32, 2u32)).set_value("PCE");
    ws.get_cell_mut((9u32, 2u32)).set_value("8514900000");
    // ML2
    ws.get_cell_mut((2u32, 3u32)).set_value(ML2);
    ws.get_cell_mut((3u32, 3u32)).set_value("JL-NL43");
    ws.get_cell_mut((7u32, 3u32))
        .set_value(format!("Chi tiết B hàng mới 100%.{ML2}"));
    ws.get_cell_mut((8u32, 3u32)).set_value("PCE");
    ws.get_cell_mut((9u32, 3u32)).set_value("8514900000");
    // Dòng Map bẩn: đuôi Tên khai báo (.9998) khác cột Mã liệu (.9999) → MAP_INTERNAL_MISMATCH.
    ws.get_cell_mut((2u32, 4u32)).set_value("08.02.04.9999");
    ws.get_cell_mut((3u32, 4u32)).set_value("JL-NL99");
    ws.get_cell_mut((7u32, 4u32))
        .set_value("Linh kiện lạ hàng mới 100%.08.02.04.9998");
    ws.get_cell_mut((8u32, 4u32)).set_value("PCE");
    ws.get_cell_mut((9u32, 4u32)).set_value("8514900000");

    let p = tmp(&format!("map_{tag}.xlsx"));
    save(&b, &p);
    p
}

/// Hóa đơn JSGJ (sheet 发票): header dòng 18, dữ liệu từ dòng 19.
fn build_invoice(tag: &str) -> PathBuf {
    let mut b = new_file();
    b.new_sheet("发票").unwrap();
    let ws = b.get_sheet_by_name_mut("发票").unwrap();
    ws.get_cell_mut((5u32, 6u32)).set_value("Invoice No: JSGJ-E2E-1"); // E6
    // header (row 18)
    ws.get_cell_mut((2u32, 18u32)).set_value("Material Code");
    ws.get_cell_mut((4u32, 18u32)).set_value("Model");
    ws.get_cell_mut((5u32, 18u32)).set_value("Quantity");
    ws.get_cell_mut((6u32, 18u32)).set_value("Unit");
    // row 19 — ML1
    ws.get_cell_mut((2u32, 19u32)).set_value(ML1);
    ws.get_cell_mut((5u32, 19u32)).set_value_number(5.0);
    ws.get_cell_mut((6u32, 19u32)).set_value("PCS");
    ws.get_cell_mut((7u32, 19u32)).set_value_number(1.0);
    ws.get_cell_mut((8u32, 19u32)).set_value_number(5.0);
    // row 20 — ML2
    ws.get_cell_mut((2u32, 20u32)).set_value(ML2);
    ws.get_cell_mut((5u32, 20u32)).set_value_number(10.0);
    ws.get_cell_mut((6u32, 20u32)).set_value("PCS");
    ws.get_cell_mut((7u32, 20u32)).set_value_number(2.0);
    ws.get_cell_mut((8u32, 20u32)).set_value_number(20.0);

    let p = tmp(&format!("invoice_{tag}.xlsx"));
    save(&b, &p);
    p
}

#[test]
fn end_to_end_synthetic() {
    let cfg = RuleConfig::default_embedded();
    let decl = build_declaration("e2e");
    let map = build_map("e2e");
    let inv = build_invoice("e2e");

    // 1) Nhận diện loại file.
    assert_eq!(probe_file(decl.to_str().unwrap(), &cfg).unwrap().kind, FileKind::Declaration);
    assert_eq!(probe_file(map.to_str().unwrap(), &cfg).unwrap().kind, FileKind::Map);
    assert_eq!(probe_file(inv.to_str().unwrap(), &cfg).unwrap().kind, FileKind::Invoice);

    // 2) Đối chiếu: đúng 2 dòng đọc được, 1 finding MAP_TEN_HANG ở STT 1.
    let out = check(
        decl.to_str().unwrap(),
        map.to_str().unwrap(),
        &[inv.to_str().unwrap().to_string()],
        &cfg,
    )
    .unwrap();
    assert_eq!(out.decl_rows, 2, "đọc 2 dòng tờ khai");
    let tenhang: Vec<_> = out
        .findings
        .iter()
        .filter(|f| format!("{:?}", f.code) == "MapTenHang")
        .collect();
    assert_eq!(tenhang.len(), 1, "1 MAP_TEN_HANG; findings={:?}", out.findings);
    assert_eq!(tenhang[0].stt.as_deref(), Some("1"));
    assert!(tenhang[0].expected.as_deref().unwrap().contains("292×5.3"));
    assert_eq!(out.attention_rows, 1);
    assert_eq!(out.info_count, 0, "không có INV_UNCLAIMED (2 dòng invoice đã consume)");
    assert!(
        out.findings.iter().any(|f| format!("{:?}", f.code) == "MapInternalMismatch"),
        "phát hiện Map bẩn (.9999 vs .9998); findings={:?}",
        out.findings
    );

    // 3) Xuất kết quả → mở lại: dữ liệu gốc giữ nguyên + có cột chú thích.
    let result = tmp("result.xlsx");
    writer::write_report(
        decl.to_str().unwrap(),
        result.to_str().unwrap(),
        &out.findings,
        &cfg,
    )
    .unwrap();
    let re = umya_spreadsheet::reader::xlsx::read(&result).unwrap();
    let ws = re.get_sheet(&0).unwrap();
    assert_eq!(ws.get_value((2u32, 3u32)), "JL-NL43"); // dữ liệu gốc giữ nguyên
    let note_col = ws.get_highest_column(); // cột chú thích ở cuối
    assert!(ws.get_value((note_col, 2u32)).contains("Tên hàng lệch Map"));

    for p in [decl, map, inv, result] {
        let _ = std::fs::remove_file(p);
    }
}

/// V2.2: hai tờ khai dùng CHUNG pool hóa đơn — consume xuyên tờ khai; INV_UNCLAIMED
/// tính một lần cuối cùng nên là kết luận chắc chắn.
#[test]
fn lot_shares_pool_across_declarations() {
    let cfg = RuleConfig::default_embedded();
    let decl = build_declaration("lot");
    let map = build_map("lot");
    let inv = build_invoice("lot");
    let d = decl.to_str().unwrap().to_string();

    // Cùng một tờ khai chạy 2 lần trong 1 lô: lần 2 không còn dòng hóa đơn (đã bị lần 1 consume).
    let lot = check_lot(
        &[d.clone(), d.clone()],
        map.to_str().unwrap(),
        &[inv.to_str().unwrap().to_string()],
        &cfg,
    )
    .unwrap();

    assert_eq!(lot.declarations.len(), 2);
    // Pool cạn sau 2 tờ khai → KHÔNG có INV_UNCLAIMED.
    assert_eq!(
        lot.info_count, 0,
        "pool cạn → 0 INV_UNCLAIMED; lot_findings={:?}",
        lot.lot_findings
    );
    // Tờ khai thứ 2 phải INV_NO_MATCH vì hóa đơn đã bị tờ khai 1 tiêu thụ.
    assert!(
        lot.declarations[1]
            .findings
            .iter()
            .any(|f| format!("{:?}", f.code) == "InvNoMatch"),
        "tờ khai 2 phải INV_NO_MATCH; findings={:?}",
        lot.declarations[1].findings
    );
    // Map mismatch (.9999/.9998) chỉ xuất hiện MỘT lần ở cấp lô (không lặp theo tờ khai).
    let mismatch_count = lot
        .lot_findings
        .iter()
        .filter(|f| format!("{:?}", f.code) == "MapInternalMismatch")
        .count();
    assert_eq!(mismatch_count, 1, "Map dossier finding chỉ emit 1 lần cho cả lô");

    // T4: checksum lô — 2 tờ khai (Σ trị giá 50) ≠ Σ amount hóa đơn (25) → LotChecksum.
    assert!(
        lot.lot_findings.iter().any(|f| format!("{:?}", f.code) == "LotChecksum"),
        "checksum lô phải lệch; lot_findings={:?}",
        lot.lot_findings
    );
    // T4: báo cáo lô xuất được, có sheet tổng hợp.
    let rep = tmp("lot_report.xlsx");
    customs_checker_lib::engine::lot_report::write_lot_report(rep.to_str().unwrap(), &lot).unwrap();
    let re = umya_spreadsheet::reader::xlsx::read(&rep).unwrap();
    assert!(re.get_sheet_by_name("Tổng hợp").is_some(), "báo cáo lô có sheet Tổng hợp");
    let _ = std::fs::remove_file(&rep);

    for p in [decl, map, inv] {
        let _ = std::fs::remove_file(p);
    }
}
