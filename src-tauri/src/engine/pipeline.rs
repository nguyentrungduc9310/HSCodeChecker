//! Pipeline đối chiếu B0→B3 + strict rules §2.6 (V/S/R/M/C).
//! Port 1:1 từ `run()` trong `reference/reference_engine.py`.

use std::collections::HashMap;

use super::config::RuleConfig;
use super::model::{
    Confidence, DeclarationRow, Finding, FindingCode, FixKind, FixSuggestion, InvoiceRow, MapRow,
};
use super::normalize::{extract_codes, find_model_token, normkey, unit_eq};
use super::reader::InvoicePool;

/// Định dạng số kiểu Python `str(float)`: số nguyên → "986.0".
fn fmt_num(x: f64) -> String {
    if x.fract() == 0.0 {
        format!("{x:.1}")
    } else {
        format!("{x}")
    }
}
fn opt_num(o: Option<f64>) -> String {
    match o {
        Some(x) => fmt_num(x),
        None => "None".to_string(),
    }
}
fn opt_num_field(o: Option<f64>) -> Option<String> {
    o.map(fmt_num)
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum MatchFlag {
    Ambiguous,
    Uncertain,
}

#[derive(Debug, Clone)]
struct InvoiceMatch {
    invoice: String,
    no: Option<i64>,
    mc: String,
    qty: Option<f64>,
    unit: String,
    unit_price: Option<f64>,
    amount: Option<f64>,
    model: String,
}

fn to_match(r: &InvoiceRow) -> InvoiceMatch {
    InvoiceMatch {
        invoice: r.invoice.clone(),
        no: r.no,
        mc: r.mc.clone(),
        qty: r.qty,
        unit: r.unit.clone(),
        unit_price: r.unit_price,
        amount: r.amount,
        model: r.model.clone(),
    }
}

/// Positional rescue (RULE_UPDATE_01 §3.2): khi ghép theo Mã liệu thất bại, tìm
/// TOÀN pool dòng invoice chưa dùng có NO == int(STT) **và** khớp CẢ Lượng+Đơn giá+Trị giá.
/// Chỉ nhận khi ĐÚNG 1 ứng viên (chốt an toàn — hồ sơ không thẳng hàng sẽ không rescue nhầm).
fn positional_rescue(
    pool: &mut InvoicePool,
    stt: &str,
    luong: Option<f64>,
    don_gia: Option<f64>,
    tri_gia: Option<f64>,
) -> Option<InvoiceMatch> {
    let stt_no: i64 = stt.parse().ok()?;
    let mut keys: Vec<String> = pool.keys().cloned().collect();
    keys.sort();
    let mut hits: Vec<(String, usize)> = Vec::new();
    for k in &keys {
        for (i, c) in pool[k].iter().enumerate() {
            if !c.consumed
                && c.no == Some(stt_no)
                && c.qty == luong
                && c.unit_price == don_gia
                && c.amount == tri_gia
            {
                hits.push((k.clone(), i));
            }
        }
    }
    if hits.len() != 1 {
        return None;
    }
    let (k, i) = hits.into_iter().next().unwrap();
    let rows = pool.get_mut(&k).unwrap();
    rows[i].consumed = true;
    Some(to_match(&rows[i]))
}

/// B1b: ứng viên = mã mà một bên là TIỀN TỐ của bên kia; strong = khớp cả Lượng & Trị giá.
fn suggest_ma_lieu(
    ml: &str,
    luong: Option<f64>,
    tri_gia: Option<f64>,
    all_codes: &[String],
    pool: &InvoicePool,
) -> (Vec<String>, Vec<String>) {
    let cands: Vec<String> = all_codes
        .iter()
        .filter(|k| k.as_str() != ml && (k.starts_with(ml) || ml.starts_with(k.as_str())))
        .cloned()
        .collect();
    let strong: Vec<String> = cands
        .iter()
        .filter(|k| {
            pool.get(k.as_str()).is_some_and(|rows| {
                rows.iter().any(|c| c.qty == luong && c.amount == tri_gia)
            })
        })
        .cloned()
        .collect();
    (cands, strong)
}

/// B2 matcher (§2.6-M). Mutate `consumed`. Trả (dòng khớp, cờ).
fn match_invoice(
    rows: Option<&mut Vec<InvoiceRow>>,
    luong: Option<f64>,
    don_gia: Option<f64>,
) -> (Option<InvoiceMatch>, Option<MatchFlag>) {
    let rows = match rows {
        Some(r) => r,
        None => return (None, None),
    };
    let cand: Vec<usize> = (0..rows.len()).filter(|&i| !rows[i].consumed).collect();
    if cand.is_empty() {
        return (None, None);
    }
    let by_qty: Vec<usize> = cand.iter().copied().filter(|&i| rows[i].qty == luong).collect();

    if by_qty.len() == 1 {
        let i = by_qty[0];
        rows[i].consumed = true;
        return (Some(to_match(&rows[i])), None);
    }
    if by_qty.len() > 1 {
        let by_price: Vec<usize> = by_qty
            .iter()
            .copied()
            .filter(|&i| rows[i].unit_price == don_gia)
            .collect();
        let group = if !by_price.is_empty() { by_price } else { by_qty };
        let first = (
            rows[group[0]].qty,
            rows[group[0]].unit_price,
            rows[group[0]].amount,
        );
        let identical = group
            .iter()
            .all(|&i| (rows[i].qty, rows[i].unit_price, rows[i].amount) == first);
        let chosen = group[0];
        rows[chosen].consumed = true;
        let flag = if group.len() == 1 || identical {
            None
        } else {
            Some(MatchFlag::Ambiguous)
        };
        return (Some(to_match(&rows[chosen])), flag);
    }
    if cand.len() == 1 {
        let i = cand[0];
        rows[i].consumed = true;
        return (Some(to_match(&rows[i])), Some(MatchFlag::Uncertain));
    }
    (None, Some(MatchFlag::Ambiguous))
}

/// Chạy toàn bộ pipeline. `pool` bị mutate (consume tracking).
/// Tỷ lệ dòng tờ khai "thẳng hàng" với hóa đơn (NO==STT và khớp cả 3 số liệu).
/// Dùng để quyết định có bật positional rescue cho tờ khai này không (V2.2).
pub fn lot_alignment(decl_rows: &[DeclarationRow], pool: &InvoicePool) -> f64 {
    if decl_rows.is_empty() {
        return 1.0;
    }
    let mut aligned = 0usize;
    for row in decl_rows {
        let Ok(stt) = row.stt.parse::<i64>() else {
            continue;
        };
        let hit = pool.values().flatten().any(|c| {
            c.no == Some(stt)
                && c.qty == row.luong
                && c.unit_price == row.don_gia
                && c.amount == row.tri_gia
        });
        if hit {
            aligned += 1;
        }
    }
    aligned as f64 / decl_rows.len() as f64
}

/// Cụm mở đầu "Mô tả" chuẩn trong Tên hàng (BUSINESS_RULES §cấu trúc:
/// `Tên hàng + Model + Mô tả + . + Mã liệu`). Model nằm NGAY TRƯỚC cụm này.
/// Nếu Mô tả thực tế khác, bổ sung marker ở đây (giữ chữ thường như trong file).
const DESC_MARKERS: [&str; 1] = ["hàng mới"];

/// Token trông giống MÃ MODEL: có ≥2 chữ cái ASCII và ≥1 chữ số (loại từ tiếng Việt,
/// số thuần, ký tự lẻ). Vd "JL-30201", "XCJ110C" = model; "thép", "C", "55" = không.
fn is_model_like(t: &str) -> bool {
    t.chars().filter(|c| c.is_ascii_alphabetic()).count() >= 2
        && t.chars().any(|c| c.is_ascii_digit())
}

/// Hai mã "cùng họ" nếu normkey chung tiền tố ≥2 ký tự (vd "JL-30201" ~ "JL-CZ-30201").
fn related_code(a: &str, b: &str) -> bool {
    normkey(a).chars().zip(normkey(b).chars()).take_while(|(x, y)| x == y).count() >= 2
}

/// Đặt model đúng `code` vào `ten` — trả `(chuỗi_mới, đã_replace)`.
///
/// Định vị theo CẤU TRÚC: model nằm ngay TRƯỚC cụm "Mô tả" (marker). Token cuối
/// trước marker nếu là mã model cùng họ nhưng khác `code` → REPLACE; ngược lại INSERT
/// trước marker. Không có marker → fallback: replace theo tiền tố, chèn trước Mã liệu, nối cuối.
fn place_model(ten: &str, ml: Option<&str>, code: &str) -> (String, bool) {
    if let Some(mp) = DESC_MARKERS.iter().filter_map(|m| ten.find(m)).min() {
        let before = ten[..mp].trim_end();
        let tok_start = before
            .char_indices()
            .rev()
            .find(|(_, c)| c.is_whitespace())
            .map(|(i, c)| i + c.len_utf8())
            .unwrap_or(0);
        let last_tok = &before[tok_start..];
        let core = last_tok.trim_matches(|c: char| ",.;:()（）、".contains(c));
        if !core.is_empty()
            && is_model_like(core)
            && related_code(core, code)
            && normkey(core) != normkey(code)
        {
            // REPLACE: thay đúng token model sai (giữ nguyên dấu câu/khoảng trắng quanh nó).
            let a = tok_start + last_tok.find(core).unwrap_or(0);
            let b = a + core.len();
            return (format!("{}{}{}", &ten[..a], code, &ten[b..]), true);
        }
        // INSERT ngay trước cụm Mô tả.
        return (format!("{} {} {}", ten[..mp].trim_end(), code, &ten[mp..]), false);
    }
    // Không có marker Mô tả.
    if let Some(tok) = find_model_token(ten, code) {
        return (ten.replacen(&tok, code, 1), true);
    }
    if let Some(ml) = ml {
        if let Some(pos) = ten.rfind(ml) {
            return (format!("{} {} {}", ten[..pos].trim_end(), code, &ten[pos..]), false);
        }
    }
    (format!("{} {}", ten.trim_end(), code), false)
}

pub fn run(
    decl_rows: &[DeclarationRow],
    map_idx: &HashMap<String, MapRow>,
    pool: &mut InvoicePool,
    allow_rescue: bool,
    cfg: &RuleConfig,
) -> Vec<Finding> {
    let mut findings: Vec<Finding> = Vec::new();
    let groups = &cfg.unit_groups;
    let words = &cfg.model_unit_words;
    let tol = cfg.math_tolerance;

    let mut all_codes: Vec<String> = map_idx
        .keys()
        .cloned()
        .chain(pool.keys().cloned())
        .collect();
    all_codes.sort();
    all_codes.dedup();

    for row in decl_rows {
        let ml = match &row.ma_lieu {
            Some(m) => m.clone(),
            None => {
                findings.push(Finding::row(
                    row,
                    FindingCode::MlParseFail,
                    "Không trích được Mã liệu từ Tên hàng",
                    &["ten_hang"],
                    Confidence::Exact,
                    None,
                    None,
                ));
                continue;
            }
        };
        let mut eff_ml = ml.clone();

        // §2.6-S: sanity nội bộ tờ khai.
        if let (Some(l), Some(d), Some(t)) = (row.luong, row.don_gia, row.tri_gia) {
            if (l * d - t).abs() > tol {
                findings.push(Finding::row(
                    row,
                    FindingCode::DeclMath,
                    format!(
                        "Lượng×Đơn giá ({}×{}) ≠ Trị giá {}",
                        fmt_num(l),
                        fmt_num(d),
                        fmt_num(t)
                    ),
                    &["luong", "don_gia", "tri_gia"],
                    Confidence::Exact,
                    None,
                    None,
                ));
            }
        }

        // B2-match TRƯỚC B1 (RULE_UPDATE_01 §3.2): ghép hóa đơn theo Mã liệu.
        let (mut inv, mut flag) = match_invoice(pool.get_mut(&eff_ml), row.luong, row.don_gia);
        let mut rescued = false;
        if inv.is_none() && allow_rescue {
            if let Some(m) =
                positional_rescue(pool, &row.stt, row.luong, row.don_gia, row.tri_gia)
            {
                if m.mc != ml {
                    findings.push(Finding::row(
                        row,
                        FindingCode::MlWrong,
                        format!(
                            "Mã liệu \"{ml}\" trong Tên hàng SAI — mã đúng: {} (dòng NO={} hóa đơn [{}] khớp cả Lượng, Đơn giá, Trị giá)",
                            m.mc,
                            m.no.map(|n| n.to_string()).unwrap_or_else(|| "?".into()),
                            m.invoice
                        ),
                        &["ten_hang"],
                        Confidence::Inferred,
                        Some(m.mc.clone()),
                        Some(ml.clone()),
                    ));
                    eff_ml = m.mc.clone();
                    rescued = true;
                }
                inv = Some(m);
            }
        }

        // B1: so Map theo eff_ml.
        if let Some(mrow) = map_idx.get(&eff_ml) {
            let expected_ten = format!("{}#&{}", mrow.ma_hai_quan, mrow.ten_khai_bao);
            if row.ma_hang != mrow.ma_hai_quan {
                findings.push(Finding::row(
                    row,
                    FindingCode::MapMaHang,
                    "Mã hàng lệch Map",
                    &["ma_hang"],
                    Confidence::Exact,
                    Some(mrow.ma_hai_quan.clone()),
                    Some(row.ma_hang.clone()),
                ));
            }
            if row.ten_hang != expected_ten {
                let mut f = Finding::row(
                    row,
                    FindingCode::MapTenHang,
                    "Tên hàng lệch Map",
                    &["ten_hang"],
                    Confidence::Exact,
                    Some(expected_ten.clone()),
                    Some(row.ten_hang.clone()),
                );
                f.severity = Some(super::diff_class::classify_diff(&row.ten_hang, &expected_ten));
                findings.push(f);
            }
            if row.ma_hs != mrow.hs_code {
                findings.push(Finding::row(
                    row,
                    FindingCode::MapHs,
                    "Mã HS lệch Map",
                    &["ma_hs"],
                    Confidence::Exact,
                    Some(mrow.hs_code.clone()),
                    Some(row.ma_hs.clone()),
                ));
            }
            if !unit_eq(&row.dvt, &mrow.dvt, groups) {
                findings.push(Finding::row(
                    row,
                    FindingCode::MapDvt,
                    "ĐVT lệch Map",
                    &["dvt"],
                    Confidence::Exact,
                    Some(mrow.dvt.clone()),
                    Some(row.dvt.clone()),
                ));
            }
        } else if !rescued {
            // B1b: nghi gõ thiếu số (fallback khi positional rescue không áp dụng).
            let (cands, strong) =
                suggest_ma_lieu(&ml, row.luong, row.tri_gia, &all_codes, pool);
            if strong.len() == 1 {
                findings.push(Finding::row(
                    row,
                    FindingCode::MlNotFound,
                    format!(
                        "Mã liệu \"{ml}\" không có trong Map. Rất có thể gõ thiếu số — mã đúng: {} (khớp Lượng & Trị giá)",
                        strong[0]
                    ),
                    &["ten_hang"],
                    Confidence::Inferred,
                    Some(strong[0].clone()),
                    Some(ml.clone()),
                ));
                eff_ml = strong[0].clone();
                if inv.is_none() {
                    let (i, f) = match_invoice(pool.get_mut(&eff_ml), row.luong, row.don_gia);
                    inv = i;
                    flag = f;
                }
            } else if !cands.is_empty() {
                findings.push(Finding::row(
                    row,
                    FindingCode::MlNotFound,
                    format!(
                        "Mã liệu \"{ml}\" không có trong Map. Mã gần đúng: {}",
                        cands.join(", ")
                    ),
                    &["ten_hang"],
                    Confidence::Inferred,
                    None,
                    Some(ml.clone()),
                ));
            } else {
                findings.push(Finding::row(
                    row,
                    FindingCode::MlNotFound,
                    format!("Mã liệu \"{ml}\" không có trong Map"),
                    &["ten_hang"],
                    Confidence::Exact,
                    None,
                    Some(ml.clone()),
                ));
            }
        }

        // B2: findings số liệu theo dòng đã ghép ở trên.
        let mut model_j = String::new();
        match &inv {
            None => {
                let info = match pool.get(&eff_ml) {
                    Some(have) if !have.is_empty() => have
                        .iter()
                        .map(|c| {
                            format!(
                                "[{}] Lượng={}, Trị giá={}",
                                c.invoice,
                                opt_num(c.qty),
                                opt_num(c.amount)
                            )
                        })
                        .collect::<Vec<_>>()
                        .join("; "),
                    _ => "không có mã liệu này".to_string(),
                };
                findings.push(Finding::row(
                    row,
                    FindingCode::InvNoMatch,
                    format!(
                        "Không có dòng hóa đơn khớp Lượng {}. Hóa đơn hiện có: {}",
                        opt_num(row.luong),
                        info
                    ),
                    &["luong", "don_gia", "tri_gia"],
                    Confidence::Exact,
                    None,
                    None,
                ));
            }
            Some(inv) => {
                model_j = inv.model.clone();
                match flag {
                    Some(MatchFlag::Ambiguous) => findings.push(Finding::row(
                        row,
                        FindingCode::InvAmbiguous,
                        "Nhiều dòng hóa đơn ứng viên, không phân giải chắc chắn",
                        &[],
                        Confidence::Inferred,
                        None,
                        None,
                    )),
                    Some(MatchFlag::Uncertain) => findings.push(Finding::row(
                        row,
                        FindingCode::MatchUncertain,
                        format!(
                            "Ghép fallback với dòng hóa đơn Lượng={} (không khớp qty)",
                            opt_num(inv.qty)
                        ),
                        &[],
                        Confidence::Inferred,
                        None,
                        None,
                    )),
                    None => {}
                }
                if row.luong != inv.qty {
                    findings.push(Finding::row(
                        row,
                        FindingCode::InvQty,
                        "Lượng lệch hóa đơn",
                        &["luong"],
                        Confidence::Exact,
                        opt_num_field(inv.qty),
                        opt_num_field(row.luong),
                    ));
                }
                if !unit_eq(&row.dvt, &inv.unit, groups) {
                    findings.push(Finding::row(
                        row,
                        FindingCode::InvUnit,
                        "ĐVT lệch hóa đơn",
                        &["dvt"],
                        Confidence::Exact,
                        Some(inv.unit.clone()),
                        Some(row.dvt.clone()),
                    ));
                }
                if row.don_gia != inv.unit_price {
                    findings.push(Finding::row(
                        row,
                        FindingCode::InvPrice,
                        "Đơn giá lệch hóa đơn",
                        &["don_gia"],
                        Confidence::Exact,
                        opt_num_field(inv.unit_price),
                        opt_num_field(row.don_gia),
                    ));
                }
                if row.tri_gia != inv.amount {
                    findings.push(Finding::row(
                        row,
                        FindingCode::InvAmount,
                        "Trị giá lệch hóa đơn",
                        &["tri_gia"],
                        Confidence::Exact,
                        opt_num_field(inv.amount),
                        opt_num_field(row.tri_gia),
                    ));
                }
                if let (Some(q), Some(p), Some(a)) = (inv.qty, inv.unit_price, inv.amount) {
                    if (q * p - a).abs() > tol {
                        findings.push(Finding::row(
                            row,
                            FindingCode::InvMath,
                            format!("Hóa đơn [{}]: Qty×UnitPrice ≠ Amount", inv.invoice),
                            &[],
                            Confidence::Exact,
                            None,
                            None,
                        ));
                    }
                }
            }
        }

        // B3: model check (HEURISTIC).
        if !model_j.is_empty() {
            let tk = normkey(&row.ten_hang);
            let miss: Vec<String> = extract_codes(&model_j, words)
                .into_iter()
                .filter(|c| !tk.contains(&normkey(c)))
                .collect();
            if !miss.is_empty() {
                let joined = miss.join(", ");
                let orig = row.ten_hang.clone();
                // Tính ten_hang sau sửa: mỗi code thiếu → thay token cùng họ (REPLACE) nếu có,
                // ngược lại chèn model (INSERT). Luôn để người dùng duyệt (fix = MEDIUM ở FE).
                let mut new_ten = orig.clone();
                let mut any_replace = false;
                for code in &miss {
                    let (nt, rep) = place_model(&new_ten, row.ma_lieu.as_deref(), code);
                    new_ten = nt;
                    any_replace |= rep;
                }
                let has_fix = new_ten != orig;
                let kind = if any_replace { FixKind::Replace } else { FixKind::Insert };
                let mut f = Finding::row(
                    row,
                    FindingCode::ModelMissing,
                    format!("Thiếu Model: {joined} (hóa đơn ghi: \"{model_j}\")"),
                    &["ten_hang"],
                    Confidence::Heuristic,
                    // Có fix: hiện diff ten_hang cũ→mới; không thì giữ như cũ (chỉ liệt kê code).
                    if has_fix { Some(new_ten.clone()) } else { Some(joined) },
                    if has_fix { Some(orig.clone()) } else { None },
                );
                if has_fix {
                    f.fix = Some(FixSuggestion {
                        cell: "ten_hang".into(),
                        old_value: orig,
                        new_value: new_ten,
                        kind,
                    });
                }
                findings.push(f);
            }
        }
    }

    findings
}

/// Findings cấp hồ sơ về file Map (trùng nội bộ + lệch đuôi Tên khai báo).
/// Emit MỘT lần cho cả lô — không lặp theo từng tờ khai (RULE §2.6-V, §3.3).
pub fn map_dossier_findings(map_dups: &[String], map_mismatches: &[(String, String)]) -> Vec<Finding> {
    let mut findings = Vec::new();
    for k in map_dups {
        findings.push(Finding::dossier(
            FindingCode::MapInternalDup,
            format!("Map có mã liệu trùng nội bộ: {k}"),
            Confidence::Exact,
            None,
        ));
    }
    for (k, tail) in map_mismatches {
        findings.push(Finding::dossier(
            FindingCode::MapInternalMismatch,
            format!(
                "Map mã liệu {k}: đuôi Mã liệu trong Tên khai báo là \"{tail}\" (khác {k}) — cần sửa file Map"
            ),
            Confidence::Exact,
            Some(k.clone()),
        ));
    }
    findings
}

/// §2.6-R: dòng hóa đơn chưa tiêu thụ → INV_UNCLAIMED (INFO). Gọi MỘT lần sau khi
/// MỌI tờ khai của lô đã chạy trên cùng pool → kết luận chắc chắn (V2.2).
pub fn reverse_check(pool: &InvoicePool) -> Vec<Finding> {
    let mut findings = Vec::new();
    let mut codes: Vec<&String> = pool.keys().collect();
    codes.sort();
    for code in codes {
        for c in &pool[code] {
            if !c.consumed {
                findings.push(Finding::dossier(
                    FindingCode::InvUnclaimed,
                    format!(
                        "[{}] mã {} Lượng={} Trị giá={} có trong hóa đơn nhưng không thuộc tờ khai này (có thể thuộc tờ khai khác)",
                        c.invoice,
                        code,
                        opt_num(c.qty),
                        opt_num(c.amount)
                    ),
                    Confidence::Info,
                    Some(code.clone()),
                ));
            }
        }
    }
    findings
}

#[cfg(test)]
mod tests {
    use super::*;

    fn cfg() -> RuleConfig {
        RuleConfig::default_embedded()
    }

    fn decl(stt: &str, ml: &str, ten: &str, luong: f64, gia: f64, tri: f64) -> DeclarationRow {
        DeclarationRow {
            excel_row: stt.parse::<usize>().unwrap_or(0) + 1,
            stt: stt.into(),
            ma_hang: "JL-NL01".into(),
            ten_hang: ten.into(),
            ma_hs: "8514900000".into(),
            dvt: "PCE".into(),
            luong: Some(luong),
            don_gia: Some(gia),
            tri_gia: Some(tri),
            ma_lieu: Some(ml.into()),
        }
    }
    fn inv(code_qty: f64, price: f64, amount: f64, model: &str) -> InvoiceRow {
        InvoiceRow {
            invoice: "JSGJ-T".into(),
            excel_row: 19,
            no: None,
            mc: String::new(),
            qty: Some(code_qty),
            unit: "PCS".into(),
            unit_price: Some(price),
            amount: Some(amount),
            model: model.into(),
            consumed: false,
        }
    }

    fn inv_full(no: i64, mc: &str, qty: f64, price: f64, amount: f64, model: &str) -> InvoiceRow {
        InvoiceRow {
            invoice: "JSGJ-4".into(),
            excel_row: (no as usize) + 18,
            no: Some(no),
            mc: mc.into(),
            qty: Some(qty),
            unit: "PCS".into(),
            unit_price: Some(price),
            amount: Some(amount),
            model: model.into(),
            consumed: false,
        }
    }

    /// T4/§2.6-M: mã liệu trùng, ghép theo qty, mỗi dòng invoice consume tối đa 1 lần.
    #[test]
    fn duplicate_ml_matched_by_qty_no_finding() {
        let cfg = cfg();
        let mut map: HashMap<String, MapRow> = HashMap::new();
        let ml = "08.02.04.2794";
        // Map row khớp hoàn toàn tên/mã.
        let ma_hai_quan = "JL-NL01";
        let ten = format!("{ma_hai_quan}#&Chi tiết A hàng mới 100%.{ml}");
        map.insert(
            ml.into(),
            MapRow {
                ma_hai_quan: ma_hai_quan.into(),
                ten_khai_bao: format!("Chi tiết A hàng mới 100%.{ml}"),
                dvt: "PCE".into(),
                hs_code: "8514900000".into(),
                model: String::new(),
            },
        );
        let d1 = decl("1", ml, &ten, 30.0, 2.0, 60.0);
        let d2 = decl("2", ml, &ten, 45.0, 2.0, 90.0);
        let mut pool: InvoicePool = HashMap::new();
        pool.insert(ml.into(), vec![inv(30.0, 2.0, 60.0, ""), inv(45.0, 2.0, 90.0, "")]);

        let f = run(&[d1, d2], &map, &mut pool, true, &cfg);
        assert!(f.is_empty(), "kỳ vọng 0 finding, có: {f:?}");
        // cả hai dòng invoice đã consume → không có INV_UNCLAIMED
        assert!(pool[ml].iter().all(|c| c.consumed));
    }

    /// T9: mã gõ thiếu số, strong candidate khớp qty+amount → INFERRED.
    #[test]
    fn ml_not_found_strong_candidate() {
        let cfg = cfg();
        let map: HashMap<String, MapRow> = HashMap::new();
        let typo = "08.02.04.278";
        let correct = "08.02.04.2782";
        let d = decl("21", typo, "x hàng mới 100%.08.02.04.278", 10.0, 5.0, 50.0);
        let mut pool: InvoicePool = HashMap::new();
        pool.insert(correct.into(), vec![inv(10.0, 5.0, 50.0, "")]);

        let f = run(&[d], &map, &mut pool, true, &cfg);
        let ml_f = f.iter().find(|x| x.code == FindingCode::MlNotFound).unwrap();
        assert_eq!(ml_f.confidence, Confidence::Inferred);
        assert_eq!(ml_f.expected.as_deref(), Some(correct));
        // eff_ml chuyển sang mã đúng → dòng invoice consume, không INV_NO_MATCH
        assert!(!f.iter().any(|x| x.code == FindingCode::InvNoMatch));
    }

    /// T10: normkey bỏ ngoặc → "M10 (GB806-1988)" khớp model "M10GB806-1988", KHÔNG finding.
    #[test]
    fn model_paren_no_false_positive() {
        let cfg = cfg();
        let ml = "08.02.04.3750";
        let ma = "JL-NL32";
        let ten = format!("{ma}#&Bu lông M10 (GB806-1988) hàng mới 100%.{ml}");
        let mut map: HashMap<String, MapRow> = HashMap::new();
        map.insert(
            ml.into(),
            MapRow {
                ma_hai_quan: ma.into(),
                ten_khai_bao: format!("Bu lông M10 (GB806-1988) hàng mới 100%.{ml}"),
                dvt: "PCE".into(),
                hs_code: "8514900000".into(),
                model: String::new(),
            },
        );
        let mut d = decl("26", ml, &ten, 100.0, 1.0, 100.0);
        d.ma_hang = ma.into(); // khớp Mã hải quan để hồ sơ sạch
        let mut pool: InvoicePool = HashMap::new();
        pool.insert(ml.into(), vec![inv(100.0, 1.0, 100.0, "M10GB806-1988")]);

        let f = run(&[d], &map, &mut pool, true, &cfg);
        assert!(
            !f.iter().any(|x| x.code == FindingCode::ModelMissing),
            "không được báo MODEL_MISSING: {f:?}"
        );
        assert!(f.is_empty(), "kỳ vọng sạch: {f:?}");
    }

    /// PHẦN B: Thiếu Model — có model SAI cùng họ trong ten_hang → fix REPLACE.
    #[test]
    fn model_missing_replace_fix() {
        let cfg = cfg();
        let ml = "08.02.04.2794";
        let ma = "JL-NL01";
        let correct_model = "JL-CZ-30201";
        // Tên hàng đang có model SAI "JL-CZ-30301"; Map khớp đúng chuỗi này (cô lập MODEL_MISSING).
        let body = format!("Vòng đệm JL-CZ-30301 hàng mới 100%.{ml}");
        let ten = format!("{ma}#&{body}");
        let mut map: HashMap<String, MapRow> = HashMap::new();
        map.insert(
            ml.into(),
            MapRow {
                ma_hai_quan: ma.into(),
                ten_khai_bao: body.clone(),
                dvt: "PCE".into(),
                hs_code: "8514900000".into(),
                model: String::new(),
            },
        );
        let mut d = decl("6", ml, &ten, 10.0, 1.0, 10.0);
        d.ma_hang = ma.into();
        let mut pool: InvoicePool = HashMap::new();
        pool.insert(ml.into(), vec![inv(10.0, 1.0, 10.0, correct_model)]);

        let f = run(&[d], &map, &mut pool, true, &cfg);
        let m = f
            .iter()
            .find(|x| x.code == FindingCode::ModelMissing)
            .expect("phải có MODEL_MISSING");
        let fx = m.fix.as_ref().expect("phải có fix");
        assert!(matches!(fx.kind, FixKind::Replace), "kind: {:?}", fx.kind);
        assert!(fx.new_value.contains(correct_model), "new: {}", fx.new_value);
        assert!(!fx.new_value.contains("JL-CZ-30301"), "còn model sai: {}", fx.new_value);
        assert_eq!(fx.cell, "ten_hang");
    }

    /// PHẦN B (bug thực tế): model sai "JL-30201" (thiếu "CZ") → phải REPLACE, KHÔNG insert.
    #[test]
    fn model_missing_replace_short_prefix() {
        let cfg = cfg();
        let ml = "08.02.04.2014";
        let ma = "JL-NL45";
        let correct_model = "JL-CZ-30201";
        let body = "Công tắc quá nhiệt, 55 độ C, JL-30201 hàng mới 100%.08.02.04.2014";
        let ten = format!("{ma}#&{body}");
        let mut map: HashMap<String, MapRow> = HashMap::new();
        map.insert(
            ml.into(),
            MapRow {
                ma_hai_quan: ma.into(),
                ten_khai_bao: body.into(),
                dvt: "PCE".into(),
                hs_code: "8514900000".into(),
                model: String::new(),
            },
        );
        let mut d = decl("6", ml, &ten, 10.0, 1.0, 10.0);
        d.ma_hang = ma.into();
        let mut pool: InvoicePool = HashMap::new();
        pool.insert(ml.into(), vec![inv(10.0, 1.0, 10.0, correct_model)]);

        let f = run(&[d], &map, &mut pool, true, &cfg);
        let fx = f
            .iter()
            .find(|x| x.code == FindingCode::ModelMissing)
            .expect("có MODEL_MISSING")
            .fix
            .as_ref()
            .expect("có fix");
        assert!(matches!(fx.kind, FixKind::Replace), "phải REPLACE, kind: {:?}", fx.kind);
        assert_eq!(
            fx.new_value,
            format!("{ma}#&Công tắc quá nhiệt, 55 độ C, {correct_model} hàng mới 100%.08.02.04.2014"),
            "phải thay đúng model, không chèn thêm"
        );
        assert!(!fx.new_value.contains("JL-30201 "), "còn model sai: {}", fx.new_value);
    }

    /// PHẦN B: Thiếu Model — ten_hang CHƯA có model → fix INSERT (trước mã liệu).
    #[test]
    fn model_missing_insert_fix() {
        let cfg = cfg();
        let ml = "08.02.04.2794";
        let ma = "JL-NL01";
        let model = "JL-CZ-30201";
        let body = format!("Vòng đệm chữ O hàng mới 100%.{ml}");
        let ten = format!("{ma}#&{body}");
        let mut map: HashMap<String, MapRow> = HashMap::new();
        map.insert(
            ml.into(),
            MapRow {
                ma_hai_quan: ma.into(),
                ten_khai_bao: body.clone(),
                dvt: "PCE".into(),
                hs_code: "8514900000".into(),
                model: String::new(),
            },
        );
        let mut d = decl("7", ml, &ten, 10.0, 1.0, 10.0);
        d.ma_hang = ma.into();
        let mut pool: InvoicePool = HashMap::new();
        pool.insert(ml.into(), vec![inv(10.0, 1.0, 10.0, model)]);

        let f = run(&[d], &map, &mut pool, true, &cfg);
        let m = f
            .iter()
            .find(|x| x.code == FindingCode::ModelMissing)
            .expect("phải có MODEL_MISSING");
        let fx = m.fix.as_ref().expect("phải có fix");
        assert!(matches!(fx.kind, FixKind::Insert), "kind: {:?}", fx.kind);
        assert!(fx.new_value.contains(model), "new: {}", fx.new_value);
        // Model chèn ĐÚNG VỊ TRÍ: sau Tên hàng, TRƯỚC cụm "Mô tả" ("hàng mới") và trước Mã liệu.
        let mp = fx.new_value.find(model).unwrap();
        let dp = fx.new_value.find("hàng mới").unwrap();
        let lp = fx.new_value.rfind(ml).unwrap();
        assert!(mp < dp, "model phải nằm trước 'hàng mới': {}", fx.new_value);
        assert!(dp < lp, "cấu trúc sai: {}", fx.new_value);
    }

    /// Mismatch tên hàng 1 ký tự → MAP_TEN_HANG (exact toàn chuỗi).
    #[test]
    fn ten_hang_one_char_diff_flags() {
        let cfg = cfg();
        let ml = "08.02.04.3674";
        let ma = "JL-NL42";
        let correct = format!("{ma}#&Vòng đệm phi 292×5.3 hàng mới 100%.{ml}");
        let typo = format!("{ma}#&Vòng đệm phi 2925.3 hàng mới 100%.{ml}");
        let mut map: HashMap<String, MapRow> = HashMap::new();
        map.insert(
            ml.into(),
            MapRow {
                ma_hai_quan: ma.into(),
                ten_khai_bao: format!("Vòng đệm phi 292×5.3 hàng mới 100%.{ml}"),
                dvt: "PCE".into(),
                hs_code: "8514900000".into(),
                model: String::new(),
            },
        );
        let d = decl("4", ml, &typo, 5.0, 1.0, 5.0);
        let mut pool: InvoicePool = HashMap::new();
        pool.insert(ml.into(), vec![inv(5.0, 1.0, 5.0, "")]);

        let f = run(&[d], &map, &mut pool, true, &cfg);
        let t = f.iter().find(|x| x.code == FindingCode::MapTenHang).unwrap();
        assert_eq!(t.expected.as_ref(), Some(&correct));
        assert_eq!(t.stt.as_deref(), Some("4"));
    }

    /// RULE_UPDATE_01 (dossier3 STT18): positional rescue → ML_WRONG, hết MAP_MA_HANG sai hướng.
    #[test]
    fn positional_rescue_emits_ml_wrong() {
        let cfg = cfg();
        let wrong = "08.02.04.3750";
        let correct = "08.02.04.2882";
        let mut map: HashMap<String, MapRow> = HashMap::new();
        map.insert(
            wrong.into(),
            MapRow {
                ma_hai_quan: "JL-NL32".into(),
                ten_khai_bao: format!("Tấm chắn số 2, JL-CZ-50508A.{wrong}"),
                dvt: "PCE".into(),
                hs_code: "8514900000".into(),
                model: String::new(),
            },
        );
        map.insert(
            correct.into(),
            MapRow {
                ma_hai_quan: "JL-NL30".into(),
                ten_khai_bao: format!("Tấm chắn số 2, JL-CZ-102001A.{correct}"),
                dvt: "PCE".into(),
                hs_code: "8514900000".into(),
                model: String::new(),
            },
        );
        // Tờ khai STT18: Mã hàng JL-NL30 (đúng), nhưng Mã liệu + Model trong Tên hàng SAI.
        let mut d = decl(
            "18",
            wrong,
            &format!("JL-NL30#&Tấm chắn số 2, JL-CZ-50508A.{wrong}"),
            20.0,
            21.73,
            434.6,
        );
        d.ma_hang = "JL-NL30".into();
        let mut pool: InvoicePool = HashMap::new();
        pool.insert(
            correct.into(),
            vec![inv_full(18, correct, 20.0, 21.73, 434.6, "JL-CZ-102001A")],
        );

        let f = run(&[d], &map, &mut pool, true, &cfg);
        let mlw = f.iter().find(|x| x.code == FindingCode::MlWrong).unwrap();
        assert_eq!(mlw.expected.as_deref(), Some(correct));
        assert_eq!(mlw.actual.as_deref(), Some(wrong));
        assert!(!f.iter().any(|x| x.code == FindingCode::MapMaHang), "hết MAP_MA_HANG sai hướng");
        assert!(f.iter().any(|x| x.code == FindingCode::MapTenHang), "MAP_TEN_HANG theo mã đúng");
        assert!(f.iter().any(|x| x.code == FindingCode::ModelMissing));
        assert!(!f.iter().any(|x| x.code == FindingCode::InvNoMatch));
    }

    /// §3.3: MAP_INTERNAL_MISMATCH cấp hồ sơ khi Map lệch đuôi Mã liệu.
    #[test]
    fn map_internal_mismatch_emitted() {
        let f = map_dossier_findings(&[], &[("08.02.04.2782".into(), "08.02.04.278".into())]);
        let m = f
            .iter()
            .find(|x| x.code == FindingCode::MapInternalMismatch)
            .unwrap();
        assert_eq!(m.confidence, Confidence::Exact);
        assert!(m.message.contains("08.02.04.278"));
        assert!(m.excel_row.is_none());
    }

    /// V2.2: lot_alignment đo tỷ lệ NO==STT + khớp số liệu.
    #[test]
    fn lot_alignment_computes() {
        let correct = "08.02.04.2882";
        let d = decl("18", "08.02.04.3750", "x hàng mới 100%.08.02.04.3750", 20.0, 21.73, 434.6);
        let mut pool: InvoicePool = HashMap::new();
        pool.insert(correct.into(), vec![inv_full(18, correct, 20.0, 21.73, 434.6, "")]);
        assert_eq!(lot_alignment(std::slice::from_ref(&d), &pool), 1.0);

        let d2 = decl("99", "08.02.04.9999", "x hàng mới 100%.08.02.04.9999", 1.0, 1.0, 1.0);
        assert_eq!(lot_alignment(&[d2], &pool), 0.0);
    }

    /// V2.2: khi rescue bị tắt (không thẳng hàng) → không ML_WRONG, giữ INV_NO_MATCH.
    #[test]
    fn rescue_disabled_no_ml_wrong() {
        let cfg = cfg();
        let map: HashMap<String, MapRow> = HashMap::new();
        let correct = "08.02.04.2882";
        let d = decl("18", "08.02.04.3750", "x hàng mới 100%.08.02.04.3750", 20.0, 21.73, 434.6);
        let mut pool: InvoicePool = HashMap::new();
        pool.insert(correct.into(), vec![inv_full(18, correct, 20.0, 21.73, 434.6, "")]);

        let f = run(&[d], &map, &mut pool, false, &cfg);
        assert!(!f.iter().any(|x| x.code == FindingCode::MlWrong), "rescue tắt → không ML_WRONG");
        assert!(f.iter().any(|x| x.code == FindingCode::InvNoMatch), "phải INV_NO_MATCH");
    }
}
