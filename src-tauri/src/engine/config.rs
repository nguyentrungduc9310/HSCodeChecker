//! RuleConfig (SPECS §5) — mọi mapping "cứng" đưa vào config để đổi không cần build lại.
//! Default nhúng sẵn qua `include_str!`; có thể override từ file JSON.

use serde::Deserialize;

#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct RuleConfig {
    pub declaration: DeclarationCfg,
    pub map: MapCfg,
    pub invoice: InvoiceCfg,
    pub unit_groups: Vec<Vec<String>>,
    pub model_unit_words: Vec<String>,
    /// V2.1: ĐVT hợp lệ bổ sung cho Map health (ngoài các nhóm unit_groups).
    #[serde(default)]
    pub map_dvt_allowed: Vec<String>,
    #[serde(default)]
    pub packing: PackingCfg,
    pub numeric_precision: u32,
    #[serde(default = "default_math_tol")]
    pub math_tolerance: f64,
    /// V2.2: ngưỡng tỷ lệ dòng khớp NO↔STT+số liệu để coi cặp tờ-khai↔hóa-đơn là
    /// "thẳng hàng" và bật positional rescue (tránh rescue nhầm khi dùng chung hóa đơn).
    #[serde(default = "default_rescue_align")]
    pub rescue_min_alignment: f64,
    pub output: OutputCfg,
}

fn default_math_tol() -> f64 {
    0.01
}

fn default_rescue_align() -> f64 {
    0.9
}

#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct DeclarationCfg {
    pub sheet: usize,
    /// Số dòng tiêu đề (1-based). Dữ liệu bắt đầu ngay sau đó.
    pub header_row: u32,
    pub cols: DeclCols,
    pub ma_lieu_regex: String,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct DeclCols {
    pub stt: u32,
    pub ma_hang: u32,
    pub ten_hang: u32,
    pub ma_hs: u32,
    pub luong: u32,
    pub dvt: u32,
    pub don_gia: u32,
    pub tri_gia: u32,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct MapCfg {
    pub sheet: String,
    pub header_row: u32,
    pub cols: MapCols,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct MapCols {
    pub ma_lieu: u32,
    pub ma_hai_quan: u32,
    pub ten_khai_bao: u32,
    pub dvt: u32,
    pub hs_code: u32,
    pub model: u32,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct InvoiceCfg {
    pub sheet: String,
    pub header_row: u32,
    pub invoice_no_cell: String,
    pub cols: InvCols,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct InvCols {
    /// Cột NO (RULE_UPDATE_01) — mặc định A (0).
    #[serde(default)]
    pub no: u32,
    pub material_code: u32,
    pub model: u32,
    pub quantity: u32,
    pub unit: u32,
    pub unit_price: u32,
    pub amount: u32,
}

/// V2.7: cấu hình đối chiếu packing list 箱单. Mặc định TẮT — cột chốt sau khi có mẫu thật.
#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct PackingCfg {
    #[serde(default)]
    pub enabled: bool,
    #[serde(default = "default_packing_sheet")]
    pub sheet: String,
    #[serde(default = "default_packing_header")]
    pub header_row: u32,
    #[serde(default)]
    pub cols: PackingCols,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct PackingCols {
    #[serde(default = "default_packing_code")]
    pub material_code: u32,
    #[serde(default = "default_packing_qty")]
    pub quantity: u32,
}

fn default_packing_sheet() -> String {
    "箱单".to_string()
}
fn default_packing_header() -> u32 {
    1
}
fn default_packing_code() -> u32 {
    1
}
fn default_packing_qty() -> u32 {
    4
}

impl Default for PackingCfg {
    fn default() -> Self {
        PackingCfg {
            enabled: false,
            sheet: default_packing_sheet(),
            header_row: default_packing_header(),
            cols: PackingCols::default(),
        }
    }
}
impl Default for PackingCols {
    fn default() -> Self {
        PackingCols {
            material_code: default_packing_code(),
            quantity: default_packing_qty(),
        }
    }
}
impl PackingCfg {
    pub fn data_start(&self) -> u32 {
        self.header_row
    }
}

#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct OutputCfg {
    pub highlight_color: String,
    /// Màu ô đã auto-fix (Phase 2, SPECS §7.2) — xanh lá nhạt.
    #[serde(default = "default_fix_color")]
    pub fix_color: String,
    pub note_column: NoteColumnCfg,
}

fn default_fix_color() -> String {
    "C6EFCE".to_string()
}

#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct NoteColumnCfg {
    pub gap_cols: u32,
    pub header: String,
    pub fill: String,
    pub font_color: String,
    pub width: f64,
}

impl DeclarationCfg {
    /// Index 0-based của dòng dữ liệu đầu tiên.
    pub fn data_start(&self) -> u32 {
        self.header_row
    }
    /// Index 0-based của dòng tiêu đề.
    pub fn header_index(&self) -> u32 {
        self.header_row.saturating_sub(1)
    }
}
impl MapCfg {
    pub fn data_start(&self) -> u32 {
        self.header_row
    }
    pub fn header_index(&self) -> u32 {
        self.header_row.saturating_sub(1)
    }
}
impl InvoiceCfg {
    pub fn data_start(&self) -> u32 {
        self.header_row
    }
    pub fn header_index(&self) -> u32 {
        self.header_row.saturating_sub(1)
    }
}

impl RuleConfig {
    /// Config mặc định nhúng sẵn trong binary.
    pub fn default_embedded() -> Self {
        Self::from_json_str(include_str!("default_config.json"))
            .expect("default_config.json phải hợp lệ")
    }

    pub fn from_json_str(s: &str) -> Result<Self, serde_json::Error> {
        serde_json::from_str(s)
    }
}

impl Default for RuleConfig {
    fn default() -> Self {
        Self::default_embedded()
    }
}

/// Parse A1 cell ref (vd "E6") → (row_0based, col_0based).
pub fn parse_a1(cell: &str) -> Option<(u32, u32)> {
    let cell = cell.trim();
    let split = cell.find(|c: char| c.is_ascii_digit())?;
    let (letters, digits) = cell.split_at(split);
    if letters.is_empty() || digits.is_empty() {
        return None;
    }
    let mut col: u32 = 0;
    for ch in letters.chars() {
        if !ch.is_ascii_alphabetic() {
            return None;
        }
        col = col * 26 + (ch.to_ascii_uppercase() as u32 - 'A' as u32 + 1);
    }
    let row: u32 = digits.parse().ok()?;
    Some((row.checked_sub(1)?, col.checked_sub(1)?))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn default_config_loads() {
        let c = RuleConfig::default_embedded();
        assert_eq!(c.declaration.cols.ten_hang, 2);
        assert_eq!(c.invoice.sheet, "发票");
        assert_eq!(c.numeric_precision, 4);
        assert_eq!(c.invoice.data_start(), 18);
        assert_eq!(c.invoice.header_index(), 17);
        assert_eq!(c.declaration.data_start(), 1);
    }

    #[test]
    fn parse_a1_cases() {
        assert_eq!(parse_a1("E6"), Some((5, 4)));
        assert_eq!(parse_a1("A1"), Some((0, 0)));
        assert_eq!(parse_a1("AA1"), Some((0, 26)));
        assert_eq!(parse_a1("BI2"), Some((1, 60)));
    }
}
