//! Core Engine (lib thuần, tách khỏi UI). Pipeline B0→B4.
//! Nguồn chân lý logic: `reference/reference_engine.py`.

pub mod config;
pub mod diff_class;
pub mod lot_report;
pub mod map_health;
pub mod model;
pub mod normalize;
pub mod packing;
pub mod pdf_invoice;
pub mod pipeline;
pub mod reader;
pub mod writer;

use serde::Serialize;

pub use config::RuleConfig;
pub use model::{Confidence, Finding, FindingCode, FileKind};
pub use reader::FileProbe;

/// Lỗi engine — Serialize thành chuỗi để trả về frontend.
#[derive(Debug, thiserror::Error)]
pub enum EngineError {
    #[error("Không đọc được file: {0}")]
    Read(String),
    #[error("Không tìm thấy sheet: {0}")]
    SheetNotFound(String),
    #[error("Lỗi cấu hình: {0}")]
    Config(String),
    #[error("Không nhận diện được loại file: {0}")]
    FileKind(String),
    #[error("Lỗi ghi file kết quả: {0}")]
    Write(String),
    #[error("{0}")]
    Other(String),
}

impl Serialize for EngineError {
    fn serialize<S: serde::Serializer>(&self, s: S) -> Result<S::Ok, S::Error> {
        s.serialize_str(&self.to_string())
    }
}

/// Kết quả đối chiếu trả về UI.
#[derive(Debug, Clone, Serialize)]
pub struct CheckOutcome {
    pub findings: Vec<Finding>,
    /// Số dòng tờ khai đọc được.
    pub decl_rows: usize,
    /// Số dòng có finding cần chú ý (không tính INFO / cấp hồ sơ).
    pub attention_rows: usize,
    /// Số dòng khớp hoàn toàn.
    pub ok_rows: usize,
    /// Số finding tham khảo (INV_UNCLAIMED…).
    pub info_count: usize,
    pub map_count: usize,
    pub map_dups: usize,
    pub invoice_count: usize,
}

fn is_info(f: &Finding) -> bool {
    matches!(f.confidence, Confidence::Info)
}

/// Kết quả một tờ khai trong lô (V2.2).
#[derive(Debug, Clone, Serialize)]
pub struct LotDeclaration {
    pub path: String,
    pub findings: Vec<Finding>,
    pub decl_rows: usize,
    pub attention_rows: usize,
    pub ok_rows: usize,
}

/// Kết quả đối chiếu cả lô: nhiều tờ khai dùng CHUNG pool hóa đơn (V2.2).
#[derive(Debug, Clone, Serialize)]
pub struct LotOutcome {
    pub declarations: Vec<LotDeclaration>,
    /// Findings cấp lô: Map health (dup/mismatch) + INV_UNCLAIMED (chắc chắn).
    pub lot_findings: Vec<Finding>,
    pub map_count: usize,
    pub map_dups: usize,
    pub invoice_count: usize,
    pub info_count: usize,
}

fn attention_rows_of(findings: &[Finding]) -> usize {
    let mut set: std::collections::BTreeSet<usize> = std::collections::BTreeSet::new();
    for f in findings {
        if !is_info(f) {
            if let Some(r) = f.excel_row {
                set.insert(r);
            }
        }
    }
    set.len()
}

/// Đối chiếu cả lô: đọc Map + toàn bộ hóa đơn MỘT lần → pool dùng chung; chạy từng
/// tờ khai tuần tự trên cùng pool (consume xuyên tờ khai). INV_UNCLAIMED tính MỘT lần
/// sau cùng nên trở thành kết luận chắc chắn (không còn "có thể thuộc tờ khai khác").
pub fn check_lot(
    decl_paths: &[String],
    map_path: &str,
    invoice_paths: &[String],
    cfg: &RuleConfig,
) -> Result<LotOutcome, EngineError> {
    let (map_idx, map_dups, map_mismatches) = reader::read_map(map_path, cfg)?;
    let mut pool = reader::read_invoices(invoice_paths, cfg)?;
    let invoice_count: usize = pool.values().map(|v| v.len()).sum();
    let invoice_total: f64 = pool.values().flatten().filter_map(|c| c.amount).sum();

    let mut lot_findings = pipeline::map_dossier_findings(&map_dups, &map_mismatches);

    let mut declarations = Vec::new();
    let mut decl_total = 0.0f64;
    for path in decl_paths {
        let decl_rows = reader::read_declaration(path, cfg)?;
        decl_total += decl_rows.iter().filter_map(|r| r.tri_gia).sum::<f64>();
        // V2.2: chỉ bật rescue nếu tờ khai thẳng hàng với hóa đơn còn lại trong pool.
        let allow_rescue = pipeline::lot_alignment(&decl_rows, &pool) >= cfg.rescue_min_alignment;
        let findings = pipeline::run(&decl_rows, &map_idx, &mut pool, allow_rescue, cfg);
        let decl_n = decl_rows.len();
        let attention_rows = attention_rows_of(&findings);
        declarations.push(LotDeclaration {
            path: path.clone(),
            findings,
            decl_rows: decl_n,
            attention_rows,
            ok_rows: decl_n.saturating_sub(attention_rows),
        });
    }

    lot_findings.extend(pipeline::reverse_check(&pool));
    // V2.7: đối chiếu packing list 箱单 (chỉ khi bật trong config).
    lot_findings.extend(packing::check_packing(invoice_paths, &pool, cfg)?);

    // V2.2: checksum cấp lô — chỉ khi ≥2 tờ khai (lô thực sự) để không lệch parity
    // của chế độ 1-tờ-khai (reference_engine.py không có checksum).
    if decl_paths.len() >= 2
        && invoice_count > 0
        && (decl_total - invoice_total).abs() > cfg.math_tolerance
    {
        lot_findings.push(Finding::dossier(
            FindingCode::LotChecksum,
            format!(
                "Checksum lô lệch: Σ Trị giá tờ khai = {decl_total:.2} ≠ Σ Amount hóa đơn = {invoice_total:.2}"
            ),
            Confidence::Exact,
            None,
        ));
    }
    let info_count = lot_findings
        .iter()
        .filter(|f| matches!(f.confidence, Confidence::Info))
        .count();

    Ok(LotOutcome {
        declarations,
        lot_findings,
        map_count: map_idx.len(),
        map_dups: map_dups.len(),
        invoice_count,
        info_count,
    })
}

/// Đối chiếu 1 tờ khai — wrapper trên `check_lot` (giữ tương thích Phase 1).
pub fn check(
    decl_path: &str,
    map_path: &str,
    invoice_paths: &[String],
    cfg: &RuleConfig,
) -> Result<CheckOutcome, EngineError> {
    let lot = check_lot(&[decl_path.to_string()], map_path, invoice_paths, cfg)?;
    let (decl_rows, attention_rows, ok_rows, mut findings) = match lot.declarations.into_iter().next()
    {
        Some(d) => (d.decl_rows, d.attention_rows, d.ok_rows, d.findings),
        None => (0, 0, 0, Vec::new()),
    };
    findings.extend(lot.lot_findings);
    Ok(CheckOutcome {
        findings,
        decl_rows,
        attention_rows,
        ok_rows,
        info_count: lot.info_count,
        map_count: lot.map_count,
        map_dups: lot.map_dups,
        invoice_count: lot.invoice_count,
    })
}

/// Nhận diện + đọc nhanh một file (cho màn hình import).
pub fn probe_file(path: &str, cfg: &RuleConfig) -> Result<FileProbe, EngineError> {
    reader::probe(path, cfg)
}
