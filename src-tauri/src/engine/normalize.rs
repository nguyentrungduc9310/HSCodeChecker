//! Normalizers (SPECS §2.2 + extract_codes §2.3-B3).
//! Port 1:1 từ `reference/reference_engine.py` — output phải y hệt.

use regex::Regex;
use std::sync::OnceLock;

/// `norm`: trim + collapse whitespace. Dùng cho MỌI so sánh chuỗi.
pub fn norm(s: &str) -> String {
    s.split_whitespace().collect::<Vec<_>>().join(" ")
}

/// Làm tròn `prec` chữ số thập phân.
pub fn round_prec(x: f64, prec: u32) -> f64 {
    let f = 10f64.powi(prec as i32);
    (x * f).round() / f
}

/// `num`: parse số + round `prec` (22230.239999999998 == 22230.24).
/// Trả `None` nếu không phải số (tương đương pandas NaN → None).
pub fn parse_num(s: &str, prec: u32) -> Option<f64> {
    let t = s.trim();
    if t.is_empty() {
        return None;
    }
    t.parse::<f64>().ok().map(|v| round_prec(v, prec))
}

/// `unit_eq`: ĐVT tương đương theo nhóm (SPECS §4).
pub fn unit_eq(a: &str, b: &str, groups: &[Vec<String>]) -> bool {
    let a = norm(a).to_uppercase();
    let b = norm(b).to_uppercase();
    if a == b {
        return true;
    }
    groups
        .iter()
        .any(|g| g.iter().any(|x| x == &a) && g.iter().any(|x| x == &b))
}

/// `normkey`: chuẩn hóa cho so khớp Model (B3).
/// lowercase; φ/Φ→"phi"; ×,x→"*"; bỏ ngoặc ()（）[]{}; bỏ whitespace.
pub fn normkey(s: &str) -> String {
    let lowered = s.to_lowercase();
    let replaced = lowered.replace('φ', "phi").replace(['×', 'x'], "*");
    replaced
        .chars()
        .filter(|c| {
            !matches!(c, '(' | ')' | '（' | '）' | '[' | ']' | '{' | '}') && !c.is_whitespace()
        })
        .collect()
}

/// Token là "mã part thật" nếu sau khi bỏ chữ số + ký hiệu kích thước + đơn vị
/// còn >= 2 CHỮ CÁI. Loại model chỉ là kích thước ('330*6', 'φ292×5.3').
pub fn is_part_code(tok: &str, unit_words: &[String]) -> bool {
    let stripped: String = tok
        .chars()
        .filter(|c| {
            !(c.is_ascii_digit()
                || matches!(
                    c,
                    '.' | '-' | '*' | '×' | 'x' | 'X' | '/' | '`' | '(' | ')' | '（' | '）' | '°'
                        | '℃'
                )
                || c.is_whitespace())
        })
        .collect();
    let mut t = stripped.to_lowercase();
    for u in unit_words {
        t = t.replace(u.as_str(), "");
    }
    t.chars().filter(|c| c.is_ascii_alphabetic()).count() >= 2
}

fn re_fw_paren() -> &'static Regex {
    static R: OnceLock<Regex> = OnceLock::new();
    R.get_or_init(|| Regex::new("（[^）]*）").unwrap())
}
fn re_paren() -> &'static Regex {
    static R: OnceLock<Regex> = OnceLock::new();
    R.get_or_init(|| Regex::new(r"\([^)]*\)").unwrap())
}
fn re_cjk() -> &'static Regex {
    static R: OnceLock<Regex> = OnceLock::new();
    R.get_or_init(|| Regex::new(r"[\x{3000}-\x{303F}\x{4E00}-\x{9FFF}\x{FF00}-\x{FFEF}]").unwrap())
}
fn re_split() -> &'static Regex {
    static R: OnceLock<Regex> = OnceLock::new();
    R.get_or_init(|| Regex::new("[,，]").unwrap())
}

/// `extract_codes`: trích mã part từ chuỗi Model của invoice (SPECS §2.3-B3).
pub fn extract_codes(model: &str, unit_words: &[String]) -> Vec<String> {
    let s = re_fw_paren().replace_all(model, "");
    let s = re_paren().replace_all(&s, "");
    let s = re_cjk().replace_all(&s, ",");
    re_split()
        .split(&s)
        .map(|p| p.trim_matches(|c: char| " ,、`*".contains(c)))
        .filter(|p| !p.is_empty() && is_part_code(p, unit_words))
        .map(|p| p.to_string())
        .collect()
}

/// Trích Mã liệu từ ten_hang bằng regex cấu hình được.
pub fn extract_ma_lieu(ten_hang: &str, re: &Regex) -> Option<String> {
    re.captures(&norm(ten_hang))
        .and_then(|c| c.get(1))
        .map(|m| m.as_str().to_string())
}

/// Tiền tố "họ" của mã: phần đầu tới trước chữ số đầu tiên
/// (vd "JL-CZ-30201" → "JL-CZ-", "KF160" → "KF").
fn family_prefix(code: &str) -> String {
    code.chars().take_while(|c| !c.is_ascii_digit()).collect()
}

/// Tìm token model "cùng họ" với `expected` đang có trong `ten_hang` (⇒ case REPLACE).
///
/// - Cùng họ = bắt đầu bằng tiền tố họ của `expected` (vd cùng "JL-CZ-"),
///   nhưng KHÁC `expected` (so theo [`normkey`]).
/// - Trả `None` nếu tiền tố họ quá yếu (<2 chữ cái, tránh khớp bừa) hoặc
///   không tìm thấy token cùng họ ⇒ engine sẽ chèn model (case INSERT).
pub fn find_model_token(ten_hang: &str, expected: &str) -> Option<String> {
    let prefix = family_prefix(expected);
    if prefix.chars().filter(|c| c.is_ascii_alphabetic()).count() < 2 {
        return None;
    }
    let pat = format!(r"(?i){}[0-9A-Za-z.\-]*", regex::escape(&prefix));
    let re = Regex::new(&pat).ok()?;
    let want = normkey(expected);
    let cands: Vec<String> = re.find_iter(ten_hang).map(|m| m.as_str().to_string()).collect();
    cands.into_iter().find(|t| normkey(t) != want)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn groups() -> Vec<Vec<String>> {
        vec![
            vec!["PCE".into(), "PCS".into(), "PC".into()],
            vec!["MTR".into(), "M".into()],
            vec!["SET".into(), "SETS".into()],
        ]
    }
    fn unit_words() -> Vec<String> {
        ["mpa", "min", "mtr", "mm", "cm", "nl", "kg", "m"]
            .iter()
            .map(|s| s.to_string())
            .collect()
    }
    fn ml_re() -> Regex {
        Regex::new(r"(08(?:\.\d+)+)\s*$").unwrap()
    }

    #[test]
    fn extract_ma_lieu_cases() {
        let re = ml_re();
        assert_eq!(
            extract_ma_lieu("Điện cực đồng phụ hàng mới 100%.08.02.04.3618", &re).as_deref(),
            Some("08.02.04.3618")
        );
        assert_eq!(
            extract_ma_lieu("... hàng mới 100%.08.03.2761", &re).as_deref(),
            Some("08.03.2761")
        );
        assert_eq!(
            extract_ma_lieu("... hàng mới 100%.08.02.04.278", &re).as_deref(),
            Some("08.02.04.278")
        );
        assert_eq!(extract_ma_lieu("không có đuôi mã liệu", &re), None);
    }

    #[test]
    fn find_model_token_cases() {
        // REPLACE: có model cùng họ nhưng sai đuôi.
        assert_eq!(
            find_model_token("Vòng đệm JL-CZ-30301 chi tiết 08.02.04.241", "JL-CZ-30201")
                .as_deref(),
            Some("JL-CZ-30301")
        );
        // INSERT: không có token cùng họ (chỉ có mã liệu số).
        assert_eq!(
            find_model_token("Vòng đệm chữ O phi 1055.3 08.02.04.241", "JL-CZ-30201"),
            None
        );
        // Không nhầm token khác họ.
        assert_eq!(find_model_token("Ống JL-NL42 08.03.2761", "JL-CZ-30201"), None);
        // Tiền tố họ quá yếu (<2 chữ) ⇒ None (để chèn, không đoán replace).
        assert_eq!(find_model_token("M10 GB806 08.02.04.241", "M10GB806-1988"), None);
    }

    #[test]
    fn num_round4() {
        assert_eq!(parse_num("22230.239999999998", 4), parse_num("22230.24", 4));
        assert_eq!(parse_num("22230.24", 4), Some(22230.24));
        assert_eq!(parse_num("", 4), None);
        assert_eq!(parse_num("abc", 4), None);
    }

    #[test]
    fn unit_eq_cases() {
        let g = groups();
        assert!(unit_eq("PCE", "PCS", &g));
        assert!(unit_eq("MTR", "M", &g));
        assert!(unit_eq("SET", "SETS", &g));
        assert!(unit_eq("pce", "PC", &g)); // case-insensitive
        assert!(!unit_eq("PCE", "MTR", &g));
    }

    #[test]
    fn normkey_cases() {
        assert_eq!(normkey("phi 292×5.3"), normkey("phi 292*5.3"));
        assert!(normkey("M10 (GB806-1988)").contains(&normkey("M10GB806-1988")));
        assert_eq!(normkey("3/8 x 660"), normkey("3/8*660"));
    }

    #[test]
    fn extract_codes_cases() {
        let u = unit_words();
        assert_eq!(extract_codes("DMSG-020,亚德客", &u), vec!["DMSG-020"]);
        assert_eq!(extract_codes("CZ-100417（SG）A", &u), vec!["CZ-100417A"]);
        assert!(extract_codes("330*6", &u).is_empty());
        assert!(extract_codes("φ292×5.3", &u).is_empty());
        assert!(extract_codes("1`-内径Φ25-外径Φ36（耐压...）", &u).is_empty());
        assert_eq!(extract_codes("KF160,KYJY4", &u), vec!["KF160", "KYJY4"]);
        assert_eq!(
            extract_codes("US98A060040100MBK,φ6*φ4黑色", &u),
            vec!["US98A060040100MBK"]
        );
    }
}
