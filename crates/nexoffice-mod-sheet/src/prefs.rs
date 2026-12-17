//! Lưu và khôi phục tùy chọn cục bộ của SheetModule (`ui.json`, `prefs.json`) trong thư mục dữ liệu NexOffice.
use std::ffi::OsString;
use std::path::{Path, PathBuf};

use gridcraft_ui_egui::{SheetApp, UiState, i18n};

/// Cho phép tắt lưu tùy chọn qua biến môi trường (phục vụ kiểm thử cô lập).
pub fn prefs_enabled() -> bool {
    std::env::var_os("NEXOFFICE_NO_PREFS").is_none()
        && std::env::var_os("GRIDCRAFT_NO_PREFS").is_none()
}

/// Thư mục cấu hình riêng cho mô-đun Sheet của NexOffice (không phụ thuộc hồ sơ độc lập của GridCraft).
pub fn config_dir() -> Option<PathBuf> {
    config_dir_for(std::env::consts::OS, &|key| std::env::var_os(key))
}

pub(crate) fn config_dir_for(
    platform: &str,
    env: &impl Fn(&str) -> Option<OsString>,
) -> Option<PathBuf> {
    let non_empty = |key: &str| env(key).filter(|v| !v.is_empty()).map(PathBuf::from);
    match platform {
        "windows" => non_empty("LOCALAPPDATA")
            .or_else(|| non_empty("APPDATA"))
            .map(|p| p.join("NexOffice").join("sheet")),
        "macos" => non_empty("HOME").map(|p| {
            p.join("Library")
                .join("Application Support")
                .join("NexOffice")
                .join("sheet")
        }),
        _ => non_empty("XDG_CONFIG_HOME")
            .map(|p| p.join("nexoffice").join("sheet"))
            .or_else(|| {
                non_empty("HOME").map(|p| p.join(".config").join("nexoffice").join("sheet"))
            }),
    }
}

/// Nạp tùy chọn từ thư mục cấu hình NexOffice (nếu bật).
pub fn load_prefs(app: &mut SheetApp) {
    if !prefs_enabled() {
        return;
    }
    app.ui.language = i18n::Language::system();
    if let Some(dir) = config_dir() {
        load_prefs_from(app, &dir);
    }
}

pub(crate) fn load_prefs_from(app: &mut SheetApp, dir: &Path) {
    if let Ok(bytes) = std::fs::read(dir.join("ui.json"))
        && let Ok(ui) = serde_json::from_slice::<UiState>(&bytes)
    {
        let saved = serde_json::from_slice(&bytes)
            .ok()
            .and_then(|v| i18n::saved_language(&v));
        let language = saved.unwrap_or(app.ui.language);
        app.ui = ui.at_startup();
        app.ui.language = language;
    }
    if let Ok(bytes) = std::fs::read(dir.join("prefs.json"))
        && let Ok(p) = serde_json::from_slice(&bytes)
    {
        app.session.prefs = p;
    }
}

/// Ghi tùy chọn ra thư mục cấu hình NexOffice (nếu bật).
pub fn save_prefs(app: &SheetApp) {
    if !prefs_enabled() {
        return;
    }
    if let Some(dir) = config_dir() {
        save_prefs_to(app, &dir);
    }
}

pub(crate) fn save_prefs_to(app: &SheetApp, dir: &Path) {
    if std::fs::create_dir_all(dir).is_err() {
        return;
    }
    if let Ok(bytes) = serde_json::to_vec_pretty(&app.ui) {
        let _ = std::fs::write(dir.join("ui.json"), bytes);
    }
    if let Ok(bytes) = serde_json::to_vec_pretty(&app.session.prefs) {
        let _ = std::fs::write(dir.join("prefs.json"), bytes);
    }
}
