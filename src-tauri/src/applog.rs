//! Logger lỗi cấp ứng dụng — phục vụ điều tra/khắc phục về sau.
//!
//! Nguyên tắc: **chỉ ghi lỗi + vài sự kiện quan trọng** (khởi động, lệnh thất bại,
//! panic) — KHÔNG ghi mọi thao tác/nội dung để tránh đầy bộ nhớ. Cap ~512KB, giữ
//! thêm 1 file xoay vòng (`.log.1`) → tổng tối đa ~1MB. Không ghi nội dung dữ liệu
//! hải quan, chỉ ghi thông điệp lỗi/ngữ cảnh ngắn.

use std::fs;
use std::io::Write;
use std::path::PathBuf;
use std::sync::{Mutex, OnceLock};
use std::time::{SystemTime, UNIX_EPOCH};

const MAX_BYTES: u64 = 512 * 1024;

pub struct AppLog {
    path: Mutex<Option<PathBuf>>,
}

impl AppLog {
    fn new() -> Self {
        AppLog {
            path: Mutex::new(None),
        }
    }

    pub fn set_path(&self, p: PathBuf) {
        *self.path.lock().unwrap() = Some(p);
    }

    pub fn path(&self) -> Option<PathBuf> {
        self.path.lock().unwrap().clone()
    }

    /// Ghi một dòng log. Chỉ dùng cho lỗi + sự kiện quan trọng.
    pub fn write(&self, level: &str, msg: &str) {
        let Some(path) = self.path() else { return };
        if let Ok(meta) = fs::metadata(&path) {
            if meta.len() > MAX_BYTES {
                let _ = fs::rename(&path, path.with_extension("log.1"));
            }
        }
        if let Some(dir) = path.parent() {
            let _ = fs::create_dir_all(dir);
        }
        if let Ok(mut f) = fs::OpenOptions::new().create(true).append(true).open(&path) {
            // Thông điệp 1 dòng (thay xuống dòng bằng khoảng trắng).
            let one_line = msg.replace(['\n', '\r'], " ");
            let _ = writeln!(f, "{} [{}] {}", now_utc(), level, one_line);
        }
    }

    /// Đọc `max_lines` dòng cuối (cho màn Cài đặt).
    pub fn tail(&self, max_lines: usize) -> String {
        let Some(path) = self.path() else {
            return String::new();
        };
        let content = fs::read_to_string(&path).unwrap_or_default();
        let lines: Vec<&str> = content.lines().collect();
        let start = lines.len().saturating_sub(max_lines);
        lines[start..].join("\n")
    }

    pub fn clear(&self) {
        if let Some(path) = self.path() {
            let _ = fs::write(&path, "");
            let _ = fs::remove_file(path.with_extension("log.1"));
        }
    }
}

/// Logger toàn cục (dùng được cả trong panic hook).
pub fn logger() -> &'static AppLog {
    static LOG: OnceLock<AppLog> = OnceLock::new();
    LOG.get_or_init(AppLog::new)
}

fn now_utc() -> String {
    let secs = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_secs())
        .unwrap_or(0);
    let days = (secs / 86_400) as i64;
    let rem = secs % 86_400;
    let (y, m, d) = civil_from_days(days);
    format!(
        "{:04}-{:02}-{:02} {:02}:{:02}:{:02}Z",
        y,
        m,
        d,
        rem / 3600,
        (rem % 3600) / 60,
        rem % 60
    )
}

/// Chuyển số ngày kể từ 1970-01-01 → (năm, tháng, ngày). Thuật toán Howard Hinnant,
/// không cần thư viện thời gian.
fn civil_from_days(z: i64) -> (i64, u32, u32) {
    let z = z + 719_468;
    let era = if z >= 0 { z } else { z - 146_096 } / 146_097;
    let doe = z - era * 146_097;
    let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365;
    let y = yoe + era * 400;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let d = (doy - (153 * mp + 2) / 5 + 1) as u32;
    let m = if mp < 10 { mp + 3 } else { mp - 9 } as u32;
    (if m <= 2 { y + 1 } else { y }, m, d)
}
