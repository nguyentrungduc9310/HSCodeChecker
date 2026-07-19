//! Golden tests (TEST_PLAN §3) — gate nghiệm thu engine.
//!
//! Đọc 5 bộ hồ sơ thật trong `testdata/dossierN/` và so findings với
//! `testdata/expected/dossierN.findings.json` (do reference_engine.py sinh).
//!
//! ⚠️ Dữ liệu hải quan thật bị gitignore. Khi `testdata/dossierN/` CHƯA có,
//! test tự SKIP (in cảnh báo) để CI vẫn xanh. Đặt hồ sơ vào theo TEST_PLAN §1
//! rồi chạy lại `cargo test --test golden` để bật gate.

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

use customs_checker_lib::engine::model::Finding;
use customs_checker_lib::engine::{check, RuleConfig};

fn testdata_dir() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../testdata")
}

/// Tìm file theo tiêu chí trong một thư mục.
fn find_in(dir: &Path, pred: impl Fn(&str) -> bool) -> Vec<String> {
    let mut out = Vec::new();
    if let Ok(rd) = std::fs::read_dir(dir) {
        for e in rd.flatten() {
            let name = e.file_name().to_string_lossy().to_string();
            if pred(&name) {
                out.push(e.path().to_string_lossy().to_string());
            }
        }
    }
    out.sort();
    out
}

/// (decl, map, invoices) nếu đủ file; None nếu thư mục chưa có / thiếu file.
fn locate(dossier: usize) -> Option<(String, String, Vec<String>)> {
    let dir = testdata_dir().join(format!("dossier{dossier}"));
    if !dir.is_dir() {
        return None;
    }
    let is_excel = |n: &str| n.ends_with(".xls") || n.ends_with(".xlsx");
    let decl = find_in(&dir, |n| {
        is_excel(n) && n.starts_with(&dossier.to_string()) && !n.contains("Map") && !n.contains("JSGJ")
    })
    .into_iter()
    .next()?;
    let map = find_in(&dir, |n| is_excel(n) && n.contains("Map")).into_iter().next()?;
    let invoices = find_in(&dir, |n| is_excel(n) && n.contains("JSGJ"));
    if invoices.is_empty() {
        return None;
    }
    Some((decl, map, invoices))
}

fn load_expected(dossier: usize) -> Vec<Finding> {
    let p = testdata_dir().join(format!("expected/dossier{dossier}.findings.json"));
    let txt = std::fs::read_to_string(&p).expect("expected json phải tồn tại");
    serde_json::from_str(&txt).expect("expected json hợp lệ (khớp schema Finding)")
}

/// Multiset (stt, code, confidence) — bất biến thứ tự (TEST_PLAN §3).
fn key_multiset(f: &[Finding]) -> BTreeMap<String, usize> {
    let mut m = BTreeMap::new();
    for x in f {
        let k = format!(
            "{}|{}|{}",
            x.stt.clone().unwrap_or_else(|| "-".into()),
            serde_json::to_string(&x.code).unwrap(),
            serde_json::to_string(&x.confidence).unwrap(),
        );
        *m.entry(k).or_insert(0) += 1;
    }
    m
}

fn run_dossier(dossier: usize) {
    let Some((decl, map, invoices)) = locate(dossier) else {
        eprintln!(
            "[golden] SKIP dossier{dossier}: chưa có testdata/dossier{dossier}/ (đặt hồ sơ theo TEST_PLAN §1)."
        );
        return;
    };
    let cfg = RuleConfig::default_embedded();
    let outcome = check(&decl, &map, &invoices, &cfg).expect("check chạy được");
    let expected = load_expected(dossier);

    let got = key_multiset(&outcome.findings);
    let want = key_multiset(&expected);
    assert_eq!(
        got, want,
        "dossier{dossier}: findings (stt,code,confidence) khác golden.\nGOT={got:#?}\nWANT={want:#?}"
    );

    // Kiểm thêm: mỗi expected có `expected` non-null → tồn tại actual cùng (stt,code) chứa substring đó.
    for e in &expected {
        if let Some(exp) = &e.expected {
            let ok = outcome.findings.iter().any(|a| {
                a.stt == e.stt
                    && a.code == e.code
                    && (a.expected.as_deref().map(|s| s.contains(exp.as_str())).unwrap_or(false)
                        || a.message.contains(exp.as_str()))
            });
            assert!(ok, "dossier{dossier}: thiếu giá trị đúng '{exp}' cho {:?} STT {:?}", e.code, e.stt);
        }
    }
    eprintln!("[golden] OK dossier{dossier}: {} findings khớp.", outcome.findings.len());
}

#[test]
fn dossier1() {
    run_dossier(1);
}
#[test]
fn dossier2() {
    run_dossier(2);
}
#[test]
fn dossier3() {
    run_dossier(3);
}
#[test]
fn dossier4() {
    run_dossier(4);
}
#[test]
fn dossier5() {
    run_dossier(5);
}
