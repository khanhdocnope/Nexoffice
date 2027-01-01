//! Thư mục recovery của tab: tên không lặp giữa các lần chạy, khóa khi đang dùng,
//! và tìm lại các bản còn sót sau crash.

use std::fs::{File, OpenOptions};
use std::path::{Path, PathBuf};
use std::time::{SystemTime, UNIX_EPOCH};

/// Tên thư mục cho tab mới: thời điểm, tiến trình và số tab.
pub(crate) fn unique_name(tab: u64) -> String {
    let nanos = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_or(0, |d| d.as_nanos());
    format!("tab-{nanos:x}-{:x}-{tab}", std::process::id())
}

/// Khóa nằm cạnh thư mục (không nằm trong) để module không thấy tệp lạ.
fn lock_path(dir: &Path) -> PathBuf {
    dir.with_extension("lock")
}

/// Giữ thư mục cho tiến trình này. `None` khi tiến trình khác đang giữ.
pub(crate) fn claim(dir: &Path) -> Option<File> {
    let file = OpenOptions::new()
        .read(true)
        .write(true)
        .create(true)
        .truncate(false)
        .open(lock_path(dir))
        .ok()?;
    file.try_lock().ok()?;
    Some(file)
}

/// Có tệp dữ liệu nào không. Đọc lỗi thì coi là có, để không xóa nhầm.
fn has_data(dir: &Path) -> bool {
    let Ok(entries) = std::fs::read_dir(dir) else {
        return dir.exists();
    };
    entries.into_iter().any(|entry| {
        let Ok(entry) = entry else {
            return true;
        };
        let path = entry.path();
        if path.is_dir() {
            has_data(&path)
        } else {
            path.extension().is_none_or(|ext| ext != "lock")
        }
    })
}

/// Bỏ thư mục và tệp khóa của nó.
pub(crate) fn remove(dir: &Path, lock: Option<File>) {
    let _ = std::fs::remove_dir_all(dir);
    drop(lock);
    let _ = std::fs::remove_file(lock_path(dir));
}

/// Nhả tab: thư mục nhận lại từ lần trước chỉ bị xóa khi không còn dữ liệu.
pub(crate) fn release(dir: &Path, lock: Option<File>, adopted: bool) {
    if adopted && has_data(dir) {
        drop(lock);
    } else {
        remove(dir, lock);
    }
}

/// Các thư mục còn dữ liệu của lần chạy đã kết thúc, đã được khóa. Thư mục rỗng bị dọn.
pub(crate) fn orphans(kind_root: &Path) -> Vec<(PathBuf, File)> {
    let Ok(entries) = std::fs::read_dir(kind_root) else {
        return Vec::new();
    };
    let mut found = Vec::new();
    for dir in entries.flatten().map(|e| e.path()) {
        let is_tab = dir
            .file_name()
            .and_then(|n| n.to_str())
            .is_some_and(|n| n.starts_with("tab-"));
        if !is_tab || !dir.is_dir() {
            continue;
        }
        let Some(lock) = claim(&dir) else {
            continue;
        };
        if has_data(&dir) {
            found.push((dir, lock));
        } else {
            remove(&dir, Some(lock));
        }
    }
    found.sort_by(|a, b| a.0.cmp(&b.0));
    found
}
