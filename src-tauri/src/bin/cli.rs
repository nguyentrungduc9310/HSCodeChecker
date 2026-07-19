//! V2.8: CLI headless — tái dùng core engine (đã tách UI từ đầu).
//!
//! Ví dụ:
//!   cli --map Map.xlsx --out ./ket_qua --decl 1.xls --jsgj JSGJ-1.xlsx
//!   cli --map Map.xlsx --out ./ket_qua --decl 1.xls --decl 2.xls --jsgj J2.xlsx --jsgj J3.xlsx
//!   cli --batch ./lo07 --out ./ket_qua      # mỗi thư mục con = 1 lô (tự dò file)
//!   cli --map-check Map.xlsx --out ./ket_qua

use std::path::{Path, PathBuf};
use std::process::ExitCode;

use customs_checker_lib::engine::{check_lot, lot_report, map_health, writer, RuleConfig, LotOutcome};

struct Args {
    map: Option<String>,
    out: String,
    decls: Vec<String>,
    jsgj: Vec<String>,
    batch: Option<String>,
    map_check: Option<String>,
}

fn parse_args() -> Args {
    let mut a = Args {
        map: None,
        out: ".".to_string(),
        decls: Vec::new(),
        jsgj: Vec::new(),
        batch: None,
        map_check: None,
    };
    let argv: Vec<String> = std::env::args().skip(1).collect();
    let mut i = 0;
    while i < argv.len() {
        let flag = argv[i].as_str();
        let mut next = || {
            i += 1;
            argv.get(i).cloned().unwrap_or_default()
        };
        match flag {
            "--map" => a.map = Some(next()),
            "--out" => a.out = next(),
            "--decl" => a.decls.push(next()),
            "--jsgj" => a.jsgj.push(next()),
            "--batch" => a.batch = Some(next()),
            "--map-check" => a.map_check = Some(next()),
            _ => {}
        }
        i += 1;
    }
    a
}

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

/// Tự dò 1 lô trong thư mục: Map (chứa "Map"), hóa đơn (chứa "JSGJ"/.pdf), còn lại là tờ khai.
fn locate_lot(dir: &Path) -> Option<(String, Vec<String>, Vec<String>)> {
    let excel = |n: &str| n.ends_with(".xls") || n.ends_with(".xlsx");
    let map = find_in(dir, |n| excel(n) && n.contains("Map")).into_iter().next()?;
    let jsgj = find_in(dir, |n| (excel(n) && n.contains("JSGJ")) || n.to_lowercase().ends_with(".pdf"));
    let decls = find_in(dir, |n| {
        excel(n) && !n.contains("Map") && !n.contains("JSGJ")
    });
    if decls.is_empty() || jsgj.is_empty() {
        return None;
    }
    Some((map, decls, jsgj))
}

fn base(path: &str) -> String {
    Path::new(path)
        .file_stem()
        .and_then(|s| s.to_str())
        .unwrap_or("out")
        .to_string()
}

fn run_lot(map: &str, decls: &[String], jsgj: &[String], out: &Path, cfg: &RuleConfig) -> LotOutcome {
    let lot = match check_lot(decls, map, jsgj, cfg) {
        Ok(l) => l,
        Err(e) => {
            eprintln!("  LỖI: {e}");
            std::process::exit(1);
        }
    };
    let _ = std::fs::create_dir_all(out);
    for d in &lot.declarations {
        let out_file = out.join(format!("{}_ketqua.xlsx", base(&d.path)));
        if let Err(e) = writer::write_report(&d.path, &out_file.to_string_lossy(), &d.findings, cfg) {
            eprintln!("  LỖI ghi {}: {e}", out_file.display());
        }
        println!(
            "  {} · {} dòng · {} cần chú ý → {}",
            base(&d.path),
            d.decl_rows,
            d.attention_rows,
            out_file.display()
        );
    }
    if lot.declarations.len() > 1 {
        let rep = out.join("bao_cao_lo.xlsx");
        let _ = lot_report::write_lot_report(&rep.to_string_lossy(), &lot);
        println!("  Báo cáo lô → {}", rep.display());
    }
    let lot_issues = lot.lot_findings.len();
    println!("  Cấp lô: {lot_issues} finding (unclaimed/checksum/map…)");
    lot
}

fn main() -> ExitCode {
    let a = parse_args();
    let cfg = RuleConfig::default_embedded();
    let out = PathBuf::from(&a.out);

    if let Some(map) = a.map_check {
        match map_health::check_map(&map, &cfg) {
            Ok(f) => {
                let _ = std::fs::create_dir_all(&out);
                let rep = out.join(format!("{}_health.xlsx", base(&map)));
                let _ = map_health::write_map_report(&rep.to_string_lossy(), &f);
                println!("Map health: {} vấn đề → {}", f.len(), rep.display());
            }
            Err(e) => {
                eprintln!("LỖI: {e}");
                return ExitCode::FAILURE;
            }
        }
        return ExitCode::SUCCESS;
    }

    if let Some(batch) = a.batch {
        let root = PathBuf::from(&batch);
        let mut subs: Vec<PathBuf> = std::fs::read_dir(&root)
            .into_iter()
            .flatten()
            .flatten()
            .map(|e| e.path())
            .filter(|p| p.is_dir())
            .collect();
        subs.sort();
        if subs.is_empty() {
            eprintln!("Không có thư mục con trong {batch}");
            return ExitCode::FAILURE;
        }
        for sub in subs {
            let name = sub.file_name().unwrap_or_default().to_string_lossy().to_string();
            match locate_lot(&sub) {
                Some((map, decls, jsgj)) => {
                    println!("== Lô {name} ==");
                    run_lot(&map, &decls, &jsgj, &out.join(&name), &cfg);
                }
                None => eprintln!("== Lô {name}: thiếu Map/tờ khai/hóa đơn — bỏ qua"),
            }
        }
        return ExitCode::SUCCESS;
    }

    let Some(map) = a.map else {
        eprintln!("Thiếu --map. Xem hướng dẫn ở đầu file cli.rs.");
        return ExitCode::FAILURE;
    };
    if a.decls.is_empty() || a.jsgj.is_empty() {
        eprintln!("Cần --decl và --jsgj (hoặc --batch).");
        return ExitCode::FAILURE;
    }
    println!("== Đối chiếu lô {} tờ khai ==", a.decls.len());
    run_lot(&map, &a.decls, &a.jsgj, &out, &cfg);
    ExitCode::SUCCESS
}
