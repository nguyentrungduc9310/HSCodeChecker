//! Mô hình dữ liệu đầu vào + Finding (SPECS §2.1, §2.4).
//! Port 1:1 từ `reference/reference_engine.py`.

use serde::{Deserialize, Serialize};

/// Loại file nhận diện được (SPECS §2.6-V).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum FileKind {
    Declaration,
    Map,
    Invoice,
    Unknown,
}

/// Một dòng tờ khai (`N.xls`, sheet đầu, dữ liệu từ hàng 2).
#[derive(Debug, Clone, PartialEq)]
pub struct DeclarationRow {
    /// Số dòng trong Excel (1-based) — để highlight & báo lỗi.
    pub excel_row: usize,
    pub stt: String,
    pub ma_hang: String,
    pub ten_hang: String,
    pub ma_hs: String,
    pub dvt: String,
    pub luong: Option<f64>,
    pub don_gia: Option<f64>,
    pub tri_gia: Option<f64>,
    /// Trích từ ten_hang bằng regex cấu hình được (mặc định đuôi `08.*`).
    pub ma_lieu: Option<String>,
}

/// Một dòng Map mã (master data, sheet `Sheet1`).
#[derive(Debug, Clone, PartialEq)]
pub struct MapRow {
    pub ma_hai_quan: String,
    pub ten_khai_bao: String,
    pub dvt: String,
    pub hs_code: String,
    pub model: String,
}

/// Một dòng hóa đơn JSGJ (sheet `发票`).
#[derive(Debug, Clone, PartialEq)]
pub struct InvoiceRow {
    pub invoice: String,
    pub excel_row: usize,
    /// Cột NO (index 0) — tín hiệu ghép theo vị trí (RULE_UPDATE_01 §3.1).
    pub no: Option<i64>,
    /// Material code của chính dòng này (khóa pool) — tiện cho positional rescue.
    pub mc: String,
    pub qty: Option<f64>,
    pub unit: String,
    pub unit_price: Option<f64>,
    pub amount: Option<f64>,
    pub model: String,
    /// Đã ghép vào một dòng tờ khai chưa (B2 consume).
    pub consumed: bool,
}

/// Mã loại lỗi. Serialize ra đúng chuỗi trong `expected/*.json`
/// (SCREAMING_SNAKE_CASE), khớp `reference_engine.py`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "SCREAMING_SNAKE_CASE")]
pub enum FindingCode {
    MapInternalDup,
    MapInternalMismatch,
    MlParseFail,
    MlWrong,
    DeclMath,
    MapMaHang,
    MapTenHang,
    MapHs,
    MapDvt,
    MlNotFound,
    InvNoMatch,
    InvAmbiguous,
    MatchUncertain,
    InvQty,
    InvUnit,
    InvPrice,
    InvAmount,
    InvMath,
    ModelMissing,
    InvUnclaimed,
    LotChecksum,
    // V2.1 — Map health
    MapMlFormat,
    MapHsBad,
    MapDvtUnknown,
    MapTenBlank,
    MapDupSemantic,
    // V2.7 — packing list 箱单
    PackingMismatch,
}

/// Mức độ tin cậy (SPECS §2.6-C).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "SCREAMING_SNAKE_CASE")]
pub enum Confidence {
    Exact,
    Inferred,
    Heuristic,
    Info,
}

/// V2.3: mức nghiêm trọng của lệch Tên hàng.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "SCREAMING_SNAKE_CASE")]
pub enum DiffSeverity {
    /// Chỉ lệch ký hiệu/khoảng trắng (×→*, mất ℃/′/°/¼…) — an toàn về bản chất hàng.
    TypoKytu,
    /// Khác nội dung thật (KF40 vs KF16…) — nghiêm trọng.
    KhacNoiDung,
}

/// Một phát hiện sai lệch (SPECS §2.4). Khớp schema `expected/*.json`.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Finding {
    pub stt: Option<String>,
    pub excel_row: Option<usize>,
    pub code: FindingCode,
    pub message: String,
    /// Khóa trường ô lệch: "ma_hang","ten_hang","ma_hs","dvt","luong","don_gia","tri_gia".
    pub cells: Vec<String>,
    pub confidence: Confidence,
    pub expected: Option<String>,
    pub actual: Option<String>,
    /// V2.3: chỉ set cho MAP_TEN_HANG (typo ký tự vs khác nội dung).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub severity: Option<DiffSeverity>,
    /// Đề xuất sửa do engine tính sẵn (vd MODEL_MISSING: replace/insert).
    /// Frontend dùng lại để tạo checkbox + diff. Luôn để người dùng duyệt.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub fix: Option<FixSuggestion>,
}

/// Một thao tác sửa (Phase 2 auto-fix, SPECS §7.1). Frontend gửi xuống (camelCase).
#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct FixOp {
    pub excel_row: usize,
    /// Khóa trường ô cần sửa ("ma_hang" / "ten_hang" / "ma_hs" / "dvt").
    pub cell: String,
    pub old_value: String,
    pub new_value: String,
    /// Mã rule tạo ra fix (vd MAP_TEN_HANG) — ghi vào change log.
    pub rule: String,
    #[serde(default)]
    pub stt: Option<String>,
}

/// Đề xuất sửa do engine tính sẵn (đính vào `Finding.fix`).
/// Dùng cho lỗi mà giá trị đúng cần engine tính (vd Thiếu Model → replace/insert).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct FixSuggestion {
    /// Khóa trường ô cần sửa (hiện dùng "ten_hang").
    pub cell: String,
    pub old_value: String,
    pub new_value: String,
    pub kind: FixKind,
}

/// Loại thao tác sửa Model.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "SCREAMING_SNAKE_CASE")]
pub enum FixKind {
    /// Đã có model nhưng sai → thay token cũ bằng model đúng.
    Replace,
    /// Chưa có model → chèn model vào ten_hang.
    Insert,
}

impl Finding {
    /// Finding gắn với một dòng tờ khai.
    pub fn row(
        row: &DeclarationRow,
        code: FindingCode,
        message: impl Into<String>,
        cells: &[&str],
        confidence: Confidence,
        expected: Option<String>,
        actual: Option<String>,
    ) -> Self {
        Finding {
            stt: Some(row.stt.clone()),
            excel_row: Some(row.excel_row),
            code,
            message: message.into(),
            cells: cells.iter().map(|s| s.to_string()).collect(),
            confidence,
            expected,
            actual,
            severity: None,
            fix: None,
        }
    }

    /// Finding cấp hồ sơ (không gắn dòng cụ thể).
    pub fn dossier(
        code: FindingCode,
        message: impl Into<String>,
        confidence: Confidence,
        actual: Option<String>,
    ) -> Self {
        Finding {
            stt: None,
            excel_row: None,
            code,
            message: message.into(),
            cells: Vec::new(),
            confidence,
            expected: None,
            actual,
            severity: None,
            fix: None,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn fix_suggestion_serializes_camel_and_screaming() {
        let f = Finding {
            stt: Some("6".into()),
            excel_row: Some(7),
            code: FindingCode::ModelMissing,
            message: "Thiếu Model".into(),
            cells: vec!["ten_hang".into()],
            confidence: Confidence::Heuristic,
            expected: Some("new".into()),
            actual: Some("old".into()),
            severity: None,
            fix: Some(FixSuggestion {
                cell: "ten_hang".into(),
                old_value: "old".into(),
                new_value: "new".into(),
                kind: FixKind::Replace,
            }),
        };
        let j = serde_json::to_string(&f).unwrap();
        assert!(j.contains("\"oldValue\":\"old\""), "{j}");
        assert!(j.contains("\"newValue\":\"new\""), "{j}");
        assert!(j.contains("\"kind\":\"REPLACE\""), "{j}");
        assert!(!j.contains("severity"), "severity None phải bị bỏ: {j}");
    }
}
