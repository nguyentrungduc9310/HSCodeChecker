//! V2.4: Feedback loop — "Bỏ qua lần sau" (suppression) + "Báo nhầm" (feedback).
//!
//!
//! - Suppression: khóa (mã liệu + code + giá trị). Lần sau tự ẩn. KHÔNG áp dụng cho số liệu tiền (INV_QTY/PRICE/AMOUNT).
//! - Feedback: append-only `feedback.jsonl` làm nguyên liệu bảo trì (không tự đổi rule).
//!
//! Dữ liệu ở lại máy người dùng (app data dir), deterministic.

use std::fs::{self, OpenOptions};
use std::io::Write;
use std::path::PathBuf;
use std::sync::OnceLock;

use serde::{Deserialize, Serialize};

static DATA_DIR: OnceLock<PathBuf> = OnceLock::new();

pub fn set_data_dir(dir: PathBuf) {
    let _ = DATA_DIR.set(dir);
}

fn suppress_file() -> Option<PathBuf> {
    DATA_DIR.get().map(|d| d.join("suppress.json"))
}
fn feedback_file() -> Option<PathBuf> {
    DATA_DIR.get().map(|d| d.join("feedback.jsonl"))
}

/// Không bao giờ ẩn số liệu tiền.
const MONEY_CODES: &[&str] = &["INV_QTY", "INV_PRICE", "INV_AMOUNT"];

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct SuppressKey {
    pub ma_lieu: String,
    pub code: String,
    pub actual: String,
}

pub fn list() -> Vec<SuppressKey> {
    let Some(p) = suppress_file() else {
        return Vec::new();
    };
    fs::read_to_string(&p)
        .ok()
        .and_then(|s| serde_json::from_str(&s).ok())
        .unwrap_or_default()
}

fn write_all(keys: &[SuppressKey]) {
    let Some(p) = suppress_file() else { return };
    if let Some(dir) = p.parent() {
        let _ = fs::create_dir_all(dir);
    }
    if let Ok(s) = serde_json::to_string_pretty(keys) {
        let _ = fs::write(&p, s);
    }
}

pub fn add(key: SuppressKey) {
    if MONEY_CODES.contains(&key.code.as_str()) {
        return; // tiền không được ẩn
    }
    let mut keys = list();
    if !keys.contains(&key) {
        keys.push(key);
        write_all(&keys);
    }
}

pub fn remove(key: &SuppressKey) {
    let keys: Vec<SuppressKey> = list().into_iter().filter(|k| k != key).collect();
    write_all(&keys);
}

/// Ghi một dòng feedback (JSON) — nguyên liệu bảo trì.
pub fn record_feedback(entry: serde_json::Value) {
    append_jsonl(feedback_file(), entry);
}

fn history_file() -> Option<PathBuf> {
    DATA_DIR.get().map(|d| d.join("history.jsonl"))
}

fn append_jsonl(path: Option<PathBuf>, entry: serde_json::Value) {
    let Some(p) = path else { return };
    if let Some(dir) = p.parent() {
        let _ = fs::create_dir_all(dir);
    }
    if let Ok(mut f) = OpenOptions::new().create(true).append(true).open(&p) {
        if let Ok(line) = serde_json::to_string(&entry) {
            let _ = writeln!(f, "{line}");
        }
    }
}

/// V2.8: lưu tóm tắt một lần chạy (lịch sử/thống kê).
pub fn record_run(entry: serde_json::Value) {
    append_jsonl(history_file(), entry);
}

/// V2.8: đọc `max` bản ghi lịch sử gần nhất (mới trước).
pub fn list_history(max: usize) -> Vec<serde_json::Value> {
    let Some(p) = history_file() else {
        return Vec::new();
    };
    let content = fs::read_to_string(&p).unwrap_or_default();
    let mut items: Vec<serde_json::Value> = content
        .lines()
        .filter_map(|l| serde_json::from_str(l).ok())
        .collect();
    items.reverse();
    items.truncate(max);
    items
}
