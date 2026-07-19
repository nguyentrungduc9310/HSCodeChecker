//! V2.3: phân loại mức nghiêm trọng của lệch Tên hàng (MAP_TEN_HANG).
//! - TYPO_KYTU: mọi ký tự khác biệt chỉ là ký hiệu/khoảng trắng (×→*, mất ℃/′/°/¼…).
//! - KHAC_NOI_DUNG: có khác biệt về chữ/số → nghi khác bản chất hàng (KF40 vs KF16).

use std::collections::HashMap;

use super::model::DiffSeverity;

/// Ký hiệu "an toàn" — chênh lệch chỉ gồm các ký tự này (hoặc whitespace) ⇒ typo.
const SAFE: &[char] = &['×', '*', 'x', 'X', '′', '°', '℃', '¼', '½', '¾'];

/// So sánh đa tập ký tự: ký tự nào có tần suất khác nhau giữa 2 chuỗi là "khác biệt".
/// Nếu MỌI ký tự khác biệt đều an toàn/khoảng trắng ⇒ TYPO_KYTU, ngược lại KHAC_NOI_DUNG.
pub fn classify_diff(actual: &str, expected: &str) -> DiffSeverity {
    let mut freq: HashMap<char, i32> = HashMap::new();
    for c in actual.chars() {
        *freq.entry(c).or_insert(0) += 1;
    }
    for c in expected.chars() {
        *freq.entry(c).or_insert(0) -= 1;
    }
    for (c, n) in freq {
        if n != 0 && !(SAFE.contains(&c) || c.is_whitespace()) {
            return DiffSeverity::KhacNoiDung;
        }
    }
    DiffSeverity::TypoKytu
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn typo_cases() {
        assert_eq!(classify_diff("phi 2925.3", "phi 292×5.3"), DiffSeverity::TypoKytu);
        assert_eq!(classify_diff("3/8*3420", "3/8′x3420"), DiffSeverity::TypoKytu);
        assert_eq!(classify_diff("260", "260℃"), DiffSeverity::TypoKytu);
        assert_eq!(classify_diff("a b c", "abc"), DiffSeverity::TypoKytu);
    }

    #[test]
    fn content_cases() {
        assert_eq!(classify_diff("KF40", "KF16"), DiffSeverity::KhacNoiDung);
        assert_eq!(classify_diff("XCJ102C", "XCJ110C"), DiffSeverity::KhacNoiDung);
        assert_eq!(classify_diff("JL-NL30", "JL-NL32"), DiffSeverity::KhacNoiDung);
    }
}
