//! Session, recent files and pinned files block of NexHostState, split from lib.rs.
use super::*;

impl NexHostState {
    /// Bật/đổi thư mục lưu trữ JSON (`recent_files.json`, `session.json`, `settings.json`, `folders.txt`) và nạp cấu hình.
    pub fn set_data_dir(&mut self, dir: Option<PathBuf>) {
        self.data_dir = dir;
        if let Some(ref dir) = self.data_dir {
            self.recent_files = persistence::load_recent_from(dir);
            self.pinned_files = persistence::load_pinned_files(dir);
            self.settings = persistence::load_settings_from(dir);
            self.applied_theme = None;
            self.home
                .set_folders(persistence::load_folders(dir), self.settings.home_start);
            self.home
                .apply_preferences(self.settings.home_start, self.settings.home_view);
        }
    }

    pub fn recent_files(&self) -> &[PathBuf] {
        &self.recent_files
    }

    pub fn pinned_files(&self) -> &[PathBuf] {
        &self.pinned_files
    }

    pub fn toggle_pin_recent(&mut self, path: &Path) {
        if let Some(pos) = self.pinned_files.iter().position(|p| p == path) {
            self.pinned_files.remove(pos);
        } else {
            self.pinned_files.insert(0, path.to_path_buf());
        }
        if let Some(ref dir) = self.data_dir {
            let _ = persistence::save_pinned_files(dir, &self.pinned_files);
        }
    }

    pub fn remove_recent_paths(&mut self, paths: &[PathBuf]) {
        if paths.is_empty() {
            return;
        }
        let prev = self.recent_files.len();
        self.recent_files.retain(|p| !paths.contains(p));
        if self.recent_files.len() != prev
            && let Some(ref dir) = self.data_dir
        {
            let _ = persistence::save_recent_to(dir, &self.recent_files);
        }
    }

    pub fn clear_recent_files(&mut self) {
        self.recent_files.clear();
        if let Some(ref dir) = self.data_dir {
            let _ = persistence::save_recent_to(dir, &self.recent_files);
        }
    }

    /// Ảnh chụp phiên làm việc hiện tại (các tab đã có đường dẫn và vị trí tab đang chọn).
    pub fn session_snapshot(&self) -> SessionSnapshot {
        let mut tabs = Vec::new();
        let mut active_index = 0;
        for (idx, tab) in self.tabs.iter().enumerate() {
            if let Some(path) = tab.module.file_path() {
                if idx == self.active_index {
                    active_index = tabs.len();
                }
                tabs.push(path.to_path_buf());
            }
        }
        if active_index >= tabs.len() {
            active_index = tabs.len().saturating_sub(1);
        }
        SessionSnapshot { tabs, active_index }
    }

    pub fn save_session(&self) -> Result<(), String> {
        let Some(ref dir) = self.data_dir else {
            return Ok(());
        };
        persistence::save_session_to(dir, &self.session_snapshot())
    }

    /// Khôi phục các tab từ `session.json` trong `data_dir`, trả về danh sách lỗi nếu có tệp hỏng/thiếu.
    pub fn restore_session(&mut self, ctx: &egui::Context) -> Vec<String> {
        if !self.settings.restore_session {
            return Vec::new();
        }
        let Some(dir) = self.data_dir.clone() else {
            return Vec::new();
        };
        let snapshot = persistence::load_session_from(&dir);
        if snapshot.tabs.is_empty() {
            return Vec::new();
        }
        let prev_suppress = self.suppress_session_save;
        self.suppress_session_save = true;
        let mut errors = Vec::new();
        for path in &snapshot.tabs {
            if !path.is_file() {
                continue;
            }
            if let Err(err) = self.open_path(ctx, path) {
                errors.push(err);
            }
        }
        if !self.tabs.is_empty() {
            self.active_index = snapshot.active_index.min(self.tabs.len().saturating_sub(1));
        }
        self.suppress_session_save = prev_suppress;
        self.persist_recent_and_session();
        errors
    }
}
