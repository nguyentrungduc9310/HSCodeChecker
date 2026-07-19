//! Tauri app entry + commands. Core logic ở `engine`.

mod applog;
mod suppress;
pub mod engine;

use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Mutex;

use serde::Serialize;
use tauri::{AppHandle, Emitter, Manager, State};

use engine::model::{FileKind, Finding};
use engine::{CheckOutcome, EngineError, LotOutcome, RuleConfig};

/// Trạng thái phiên: cờ hủy + kết quả gần nhất (để xuất file).
#[derive(Default)]
struct AppState {
    cancel: AtomicBool,
    last_lot: Mutex<Option<LotOutcome>>,
    last_map: Mutex<Option<Vec<Finding>>>,
}

/// Thông tin một file sau khi nhận diện (màn hình import).
#[derive(Debug, Clone, Serialize)]
struct FileInfo {
    path: String,
    name: String,
    kind: FileKind,
    rows: usize,
    detail: String,
    error: Option<String>,
}

/// Sự kiện tiến trình đối chiếu.
#[derive(Debug, Clone, Serialize)]
struct Progress {
    step: u32,
    total: u32,
    label: String,
}

fn file_name(path: &str) -> String {
    std::path::Path::new(path)
        .file_name()
        .and_then(|s| s.to_str())
        .unwrap_or(path)
        .to_string()
}

/// Ghi lỗi vào nhật ký (kèm ngữ cảnh) rồi trả lại chính lỗi đó để propagate.
fn log_err(ctx: &str, e: EngineError) -> EngineError {
    applog::logger().write("ERROR", &format!("{ctx}: {e}"));
    e
}

/// Nhận diện + đọc nhanh từng file (auto-classify).
#[tauri::command]
fn validate_files(paths: Vec<String>) -> Vec<FileInfo> {
    let cfg = RuleConfig::default_embedded();
    paths
        .into_iter()
        .map(|path| match engine::probe_file(&path, &cfg) {
            Ok(p) => FileInfo {
                name: file_name(&path),
                path,
                kind: p.kind,
                rows: p.rows,
                detail: p.detail,
                error: None,
            },
            Err(e) => FileInfo {
                name: file_name(&path),
                path,
                kind: FileKind::Unknown,
                rows: 0,
                detail: String::new(),
                error: Some(e.to_string()),
            },
        })
        .collect()
}

fn emit(app: &AppHandle, step: u32, label: &str) {
    let _ = app.emit(
        "check://progress",
        Progress {
            step,
            total: 5,
            label: label.to_string(),
        },
    );
}

/// Đối chiếu 3 nguồn → findings + tổng hợp. Chạy trên worker thread (command sync).
#[tauri::command]
fn run_check(
    app: AppHandle,
    state: State<'_, AppState>,
    decl_path: String,
    map_path: String,
    invoice_paths: Vec<String>,
) -> Result<CheckOutcome, EngineError> {
    state.cancel.store(false, Ordering::SeqCst);
    let cfg = RuleConfig::default_embedded();
    let cancelled = || state.cancel.load(Ordering::SeqCst);
    let stop = || EngineError::Other("Đã hủy".to_string());

    emit(&app, 1, "Đọc tờ khai…");
    let decl_rows = engine::reader::read_declaration(&decl_path, &cfg)
        .map_err(|e| log_err("run_check/đọc tờ khai", e))?;
    if cancelled() {
        return Err(stop());
    }

    emit(&app, 2, "Lập chỉ mục Map…");
    let (map_idx, map_dups, map_mismatches) =
        engine::reader::read_map(&map_path, &cfg).map_err(|e| log_err("run_check/đọc Map", e))?;
    if cancelled() {
        return Err(stop());
    }

    emit(&app, 3, "Đối chiếu hóa đơn…");
    let mut pool = engine::reader::read_invoices(&invoice_paths, &cfg)
        .map_err(|e| log_err("run_check/đọc hóa đơn", e))?;
    let invoice_count: usize = pool.values().map(|v| v.len()).sum();
    if cancelled() {
        return Err(stop());
    }

    emit(&app, 4, "Kiểm tra Model…");
    let allow_rescue =
        engine::pipeline::lot_alignment(&decl_rows, &pool) >= cfg.rescue_min_alignment;
    let mut findings = engine::pipeline::map_dossier_findings(&map_dups, &map_mismatches);
    findings.extend(engine::pipeline::run(&decl_rows, &map_idx, &mut pool, allow_rescue, &cfg));
    findings.extend(engine::pipeline::reverse_check(&pool));
    if cancelled() {
        return Err(stop());
    }

    emit(&app, 5, "Dựng kết quả…");
    let mut attention: std::collections::BTreeSet<usize> = std::collections::BTreeSet::new();
    let mut info_count = 0usize;
    for f in &findings {
        if matches!(f.confidence, engine::Confidence::Info) {
            info_count += 1;
        } else if let Some(r) = f.excel_row {
            attention.insert(r);
        }
    }
    let decl_n = decl_rows.len();
    let attention_rows = attention.len();

    Ok(CheckOutcome {
        findings,
        decl_rows: decl_n,
        attention_rows,
        ok_rows: decl_n.saturating_sub(attention_rows),
        info_count,
        map_count: map_idx.len(),
        map_dups: map_dups.len(),
        invoice_count,
    })
}

#[tauri::command]
fn cancel_check(state: State<'_, AppState>) {
    state.cancel.store(true, Ordering::SeqCst);
}

/// Xuất "file kết quả" (vàng + cột chú thích) cho một tờ khai.
#[tauri::command]
fn export_result(
    out_path: String,
    decl_path: String,
    findings: Vec<Finding>,
) -> Result<String, EngineError> {
    let cfg = RuleConfig::default_embedded();
    engine::writer::write_report(&decl_path, &out_path, &findings, &cfg)
        .map_err(|e| log_err("export_result", e))?;
    Ok(out_path)
}

/// Phase 2: xuất file đã áp dụng các fix được chọn + change log (không đè file gốc).
#[tauri::command]
fn export_fixed(
    out_path: String,
    decl_path: String,
    findings: Vec<Finding>,
    fixes: Vec<engine::model::FixOp>,
    timestamp: String,
) -> Result<String, EngineError> {
    let cfg = RuleConfig::default_embedded();
    engine::writer::write_report_with_fixes(&decl_path, &out_path, &findings, &fixes, &timestamp, &cfg)
        .map_err(|e| log_err("export_fixed", e))?;
    applog::logger().write("INFO", &format!("Đã xuất file sạch: {} fix áp dụng", fixes.len()));
    Ok(out_path)
}

/// V2.5: xuất "file hoàn chỉnh" (pristine) cho một tờ khai.
#[tauri::command]
fn export_final(
    out_path: String,
    decl_path: String,
    findings: Vec<Finding>,
    fixes: Vec<engine::model::FixOp>,
    timestamp: String,
) -> Result<String, EngineError> {
    let cfg = RuleConfig::default_embedded();
    engine::writer::write_report_final(&decl_path, &out_path, &findings, &fixes, &timestamp, &cfg)
        .map_err(|e| log_err("export_final", e))?;
    Ok(out_path)
}

/// V2.2: đối chiếu cả lô (nhiều tờ khai dùng chung pool hóa đơn).
#[tauri::command]
fn run_lot(
    app: AppHandle,
    state: State<'_, AppState>,
    decl_paths: Vec<String>,
    map_path: String,
    invoice_paths: Vec<String>,
) -> Result<LotOutcome, EngineError> {
    let cfg = RuleConfig::default_embedded();
    emit(&app, 2, "Đọc dữ liệu lô…");
    let lot = engine::check_lot(&decl_paths, &map_path, &invoice_paths, &cfg)
        .map_err(|e| log_err("run_lot", e))?;
    emit(&app, 5, "Dựng kết quả lô…");
    *state.last_lot.lock().unwrap() = Some(lot.clone());
    Ok(lot)
}

/// Xuất báo cáo lô từ lần chạy gần nhất.
#[tauri::command]
fn export_lot_report(state: State<'_, AppState>, out_path: String) -> Result<String, EngineError> {
    let guard = state.last_lot.lock().unwrap();
    let lot = guard
        .as_ref()
        .ok_or_else(|| EngineError::Other("Chưa có kết quả lô để xuất".to_string()))?;
    engine::lot_report::write_lot_report(&out_path, lot)
        .map_err(|e| log_err("export_lot_report", e))?;
    Ok(out_path)
}

/// V2.1: kiểm tra sức khỏe file Map (độc lập).
#[tauri::command]
fn check_map_file(
    state: State<'_, AppState>,
    map_path: String,
) -> Result<Vec<Finding>, EngineError> {
    let cfg = RuleConfig::default_embedded();
    let findings =
        engine::map_health::check_map(&map_path, &cfg).map_err(|e| log_err("check_map", e))?;
    *state.last_map.lock().unwrap() = Some(findings.clone());
    Ok(findings)
}

/// Xuất báo cáo Map từ lần kiểm tra gần nhất.
#[tauri::command]
fn export_map_report(state: State<'_, AppState>, out_path: String) -> Result<String, EngineError> {
    let guard = state.last_map.lock().unwrap();
    let findings = guard
        .as_ref()
        .ok_or_else(|| EngineError::Other("Chưa kiểm tra Map".to_string()))?;
    engine::map_health::write_map_report(&out_path, findings)
        .map_err(|e| log_err("export_map_report", e))?;
    Ok(out_path)
}

/// V2.4: quản lý suppression + feedback.
#[tauri::command]
fn list_suppress() -> Vec<suppress::SuppressKey> {
    suppress::list()
}

#[tauri::command]
fn add_suppress(key: suppress::SuppressKey) {
    suppress::add(key);
}

#[tauri::command]
fn remove_suppress(key: suppress::SuppressKey) {
    suppress::remove(&key);
}

#[tauri::command]
fn record_feedback(entry: serde_json::Value) {
    suppress::record_feedback(entry);
}

/// V2.8: lịch sử chạy (lưu tóm tắt + đọc lại).
#[tauri::command]
fn record_run(entry: serde_json::Value) {
    suppress::record_run(entry);
}

#[tauri::command]
fn list_history(max: Option<usize>) -> Vec<serde_json::Value> {
    suppress::list_history(max.unwrap_or(50))
}

/// Đọc phần cuối nhật ký (cho màn Cài đặt).
#[tauri::command]
fn read_log(max_lines: Option<usize>) -> String {
    applog::logger().tail(max_lines.unwrap_or(400))
}

#[tauri::command]
fn clear_log() {
    applog::logger().clear();
    applog::logger().write("INFO", "Đã xóa nhật ký theo yêu cầu người dùng");
}

#[tauri::command]
fn log_path() -> Option<String> {
    applog::logger().path().map(|p| p.to_string_lossy().to_string())
}

/// Frontend báo lỗi/sự kiện quan trọng vào cùng nhật ký (chỉ nên gọi cho lỗi).
#[tauri::command]
fn log_event(level: String, message: String) {
    let lvl = match level.to_uppercase().as_str() {
        "ERROR" => "ERROR",
        "WARN" => "WARN",
        _ => "INFO",
    };
    applog::logger().write(lvl, &format!("ui: {message}"));
}

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    tauri::Builder::default()
        .plugin(tauri_plugin_dialog::init())
        .plugin(tauri_plugin_opener::init())
        .plugin(tauri_plugin_store::Builder::default().build())
        .manage(AppState::default())
        .setup(|app| {
            // Nhật ký lỗi: ghi vào thư mục log chuẩn của OS.
            let log = applog::logger();
            if let Ok(dir) = app.path().app_log_dir() {
                log.set_path(dir.join("customs-checker.log"));
            }
            if let Ok(dir) = app.path().app_data_dir() {
                suppress::set_data_dir(dir);
            }
            log.write(
                "INFO",
                &format!("Khởi động HS Code Checker v{}", env!("CARGO_PKG_VERSION")),
            );
            // Panic → ghi nhật ký (để điều tra crash), vẫn gọi hook mặc định.
            let prev = std::panic::take_hook();
            std::panic::set_hook(Box::new(move |info| {
                applog::logger().write("PANIC", &format!("{info}"));
                prev(info);
            }));
            if let Some(w) = app.get_webview_window("main") {
                let _ = w.show();
            }
            Ok(())
        })
        .invoke_handler(tauri::generate_handler![
            validate_files,
            run_check,
            run_lot,
            export_lot_report,
            check_map_file,
            export_map_report,
            list_suppress,
            add_suppress,
            remove_suppress,
            record_feedback,
            record_run,
            list_history,
            cancel_check,
            export_result,
            export_fixed,
            export_final,
            read_log,
            clear_log,
            log_path,
            log_event
        ])
        .run(tauri::generate_context!())
        .expect("error while running tauri application");
}
