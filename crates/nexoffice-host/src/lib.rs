//! Khung Host Shell Mức C cho NexOffice (P4).
//! Không sử dụng unwrap/expect/panic trong mã non-test (Luật 13).

use std::collections::HashMap;
use std::path::{Path, PathBuf};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum ModuleKind {
    Sheet,
    Deck,
    Word,
    Pdf,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct TabId(pub u64);

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CloseDecision {
    Allow,
    HoldForPrompt,
}

/// Hàm mở một tệp thành module (do app đăng ký cho từng `ModuleKind`).
pub type OpenerFn =
    Box<dyn Fn(&egui::Context, &Path) -> Result<Box<dyn NexDocumentModule>, String>>;

/// Kết quả một lần lưu. `Pending`: đang chờ hộp thoại (Save As) của module; host theo dõi `save_pending`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum SaveOutcome {
    Saved,
    Pending,
    Failed(String),
}
/// Hộp thoại chọn tệp do app cung cấp (host không phụ thuộc `rfd`).
pub type PickerFn = Box<dyn Fn() -> Option<PathBuf>>;

/// Trait chuẩn để mỗi module (sheet, deck, word, pdf) gắn vào một egui::Context duy nhất.
pub trait NexDocumentModule {
    fn kind(&self) -> ModuleKind;
    fn title(&self) -> &str;
    fn is_dirty(&self) -> bool;
    fn file_path(&self) -> Option<&Path>;
    fn logic(&mut self, ctx: &egui::Context);
    fn ui(&mut self, ui: &mut egui::Ui);
    /// Lưu tài liệu vào tệp hiện tại. Mặc định: module chưa hỗ trợ.
    fn save(&mut self, _ctx: &egui::Context) -> SaveOutcome {
        SaveOutcome::Failed("Module này chưa hỗ trợ lưu từ host".to_string())
    }
    /// Module còn hộp thoại chọn tệp (Save As) đang mở hay chưa trả lời.
    fn save_pending(&self) -> bool {
        false
    }
    /// Chuyển tiếp `raw_input_hook` của eframe tới module đang hiển thị.
    fn raw_input_hook(&mut self, _ctx: &egui::Context, _raw: &mut egui::RawInput) {}
    fn request_close(&mut self) -> CloseDecision {
        if self.is_dirty() {
            CloseDecision::HoldForPrompt
        } else {
            CloseDecision::Allow
        }
    }
}

pub struct TabEntry {
    pub id: TabId,
    pub module: Box<dyn NexDocumentModule>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum CloseAnswer {
    Save,
    DontSave,
    Cancel,
}

pub struct NexHostState {
    next_id: u64,
    tabs: Vec<TabEntry>,
    active_index: usize,
    pending_close: Option<TabId>,
    openers: HashMap<ModuleKind, OpenerFn>,
    picker: Option<PickerFn>,
    notice: Option<String>,
    /// Tab đang chờ Save As xong để đóng, và số khung hình liên tiếp không còn hộp thoại.
    saving: Option<TabId>,
    saving_idle: u8,
    /// Đang hỏi lưu lần lượt các tab dirty để thoát app.
    quit_pending: bool,
    quit_allowed: bool,
    /// Tệp kéo-thả lấy khỏi `RawInput` trước khi module thấy (module nhận kéo-thả riêng sẽ mở ngoài host).
    pending_drops: Vec<PathBuf>,
}

impl Default for NexHostState {
    fn default() -> Self {
        Self {
            next_id: 1,
            tabs: Vec::new(),
            active_index: 0,
            pending_close: None,
            openers: HashMap::new(),
            picker: None,
            notice: None,
            saving: None,
            saving_idle: 0,
            quit_pending: false,
            quit_allowed: false,
            pending_drops: Vec::new(),
        }
    }
}

impl NexHostState {
    pub fn open_tab(&mut self, module: Box<dyn NexDocumentModule>) -> TabId {
        let id = TabId(self.next_id);
        self.next_id = self.next_id.saturating_add(1);
        self.tabs.push(TabEntry { id, module });
        self.active_index = self.tabs.len().saturating_sub(1);
        id
    }

    pub fn register_opener(&mut self, kind: ModuleKind, opener: OpenerFn) {
        self.openers.insert(kind, opener);
    }

    pub fn set_picker(&mut self, picker: PickerFn) {
        self.picker = Some(picker);
    }

    /// Mở tệp: định tuyến theo phần mở rộng, kích hoạt lại tab nếu tệp đã mở.
    pub fn open_path(&mut self, ctx: &egui::Context, path: &Path) -> Result<TabId, String> {
        let kind = Self::route_extension(path)
            .ok_or_else(|| format!("Không hỗ trợ định dạng tệp: {}", path.display()))?;
        if let Some(pos) = self
            .tabs
            .iter()
            .position(|t| t.module.file_path() == Some(path))
        {
            self.active_index = pos;
            if let Some(tab) = self.tabs.get(pos) {
                return Ok(tab.id);
            }
        }
        let module = {
            let opener = self
                .openers
                .get(&kind)
                .ok_or_else(|| format!("Chưa gắn module {kind:?} vào host"))?;
            opener(ctx, path)?
        };
        Ok(self.open_tab(module))
    }

    pub fn active_tab(&self) -> Option<&TabEntry> {
        self.tabs.get(self.active_index)
    }

    pub fn tab_count(&self) -> usize {
        self.tabs.len()
    }

    pub fn route_extension(path: &Path) -> Option<ModuleKind> {
        let ext = path.extension()?.to_str()?.to_ascii_lowercase();
        match ext.as_str() {
            "xlsx" | "xlsm" | "xls" | "ods" | "csv" => Some(ModuleKind::Sheet),
            "pptx" | "ppt" | "odp" => Some(ModuleKind::Deck),
            "docx" | "doc" | "rtf" | "md" | "odt" => Some(ModuleKind::Word),
            "pdf" => Some(ModuleKind::Pdf),
            _ => None,
        }
    }

    pub fn run_logic_all(&mut self, ctx: &egui::Context) {
        for tab in &mut self.tabs {
            tab.module.logic(ctx);
        }
    }

    pub fn raw_input_hook(&mut self, ctx: &egui::Context, raw: &mut egui::RawInput) {
        for file in std::mem::take(&mut raw.dropped_files) {
            let path = file.path();
            if !path.as_os_str().is_empty() {
                self.pending_drops.push(path.to_path_buf());
            }
        }
        if let Some(tab) = self.tabs.get_mut(self.active_index) {
            tab.module.raw_input_hook(ctx, raw);
        }
    }

    /// Lưu tab đang hiển thị (Ctrl+S).
    pub fn save_active(&mut self, ctx: &egui::Context) {
        let Some(tab) = self.tabs.get_mut(self.active_index) else {
            return;
        };
        if let SaveOutcome::Failed(e) = tab.module.save(ctx) {
            self.notice = Some(e);
        }
    }

    fn handle_drops_and_shortcuts(&mut self, ctx: &egui::Context) {
        for path in std::mem::take(&mut self.pending_drops) {
            if let Err(e) = self.open_path(ctx, &path) {
                self.notice = Some(e);
            }
        }
        let save = egui::KeyboardShortcut::new(egui::Modifiers::COMMAND, egui::Key::S);
        if ctx.input_mut(|i| i.consume_shortcut(&save)) {
            self.save_active(ctx);
        }
    }

    pub fn render_ui(&mut self, ui: &mut egui::Ui) {
        let ctx = ui.ctx().clone();
        self.poll_saving(&ctx);
        self.handle_close_request(&ctx);
        self.handle_drops_and_shortcuts(&ctx);

        let mut select: Option<usize> = None;
        let mut close: Option<TabId> = None;
        let mut open_clicked = false;
        egui::Panel::top("nexoffice_tab_bar").show(ui, |ui| {
            ui.horizontal_wrapped(|ui| {
                if self.picker.is_some() && ui.button("Mở tệp...").clicked() {
                    open_clicked = true;
                }
                for (idx, tab) in self.tabs.iter().enumerate() {
                    let selected = idx == self.active_index;
                    let dirty_mark = if tab.module.is_dirty() { " *" } else { "" };
                    let label = format!("{}{}", tab.module.title(), dirty_mark);
                    if ui.selectable_label(selected, label).clicked() {
                        select = Some(idx);
                    }
                    if ui.small_button("x").on_hover_text("Đóng tab").clicked() {
                        close = Some(tab.id);
                    }
                    ui.separator();
                }
            });
        });

        let mut notice_dismissed = false;
        if let Some(text) = &self.notice {
            egui::Panel::bottom("nexoffice_notice").show(ui, |ui| {
                ui.horizontal(|ui| {
                    ui.label(text.as_str());
                    if ui.button("Đóng").clicked() {
                        notice_dismissed = true;
                    }
                });
            });
        }
        if notice_dismissed {
            self.notice = None;
        }

        egui::CentralPanel::default().show(ui, |ui| {
            if let Some(tab) = self.tabs.get_mut(self.active_index) {
                // Phân vùng egui::Id theo TabId để tránh đụng Id giữa các module
                ui.push_id(tab.id.0, |ui| {
                    tab.module.ui(ui);
                });
            } else {
                ui.centered_and_justified(|ui| {
                    ui.heading("NexOffice — Mở tệp (.xlsx, .docx, .pptx, .pdf) để bắt đầu");
                });
            }
        });

        if let Some(idx) = select {
            self.active_index = idx;
        }
        if let Some(id) = close {
            self.request_close_tab(id);
        }
        if open_clicked {
            let picked = self.picker.as_ref().and_then(|pick| pick());
            if let Some(path) = picked
                && let Err(e) = self.open_path(&ctx, &path)
            {
                self.notice = Some(e);
            }
        }
        self.show_close_prompt(&ctx);
    }

    pub fn request_close_tab(&mut self, id: TabId) -> bool {
        let Some(pos) = self.tabs.iter().position(|t| t.id == id) else {
            return false;
        };
        let decision = match self.tabs.get_mut(pos) {
            Some(tab) => tab.module.request_close(),
            None => return false,
        };
        match decision {
            CloseDecision::Allow => {
                self.remove_tab_at(pos);
                true
            }
            CloseDecision::HoldForPrompt => {
                self.pending_close = Some(id);
                false
            }
        }
    }

    /// Đóng tab không hỏi (sau khi đã lưu, hoặc người dùng chọn "Không lưu").
    pub fn force_close_tab(&mut self, id: TabId) {
        if let Some(pos) = self.tabs.iter().position(|t| t.id == id) {
            self.remove_tab_at(pos);
        }
    }

    fn remove_tab_at(&mut self, pos: usize) {
        let removed = self.tabs.remove(pos).id;
        if self.pending_close == Some(removed) {
            self.pending_close = None;
        }
        if self.active_index >= self.tabs.len() {
            self.active_index = self.tabs.len().saturating_sub(1);
        }
    }

    fn show_close_prompt(&mut self, ctx: &egui::Context) {
        let Some(id) = self.pending_close else { return };
        let Some(title) = self
            .tabs
            .iter()
            .find(|t| t.id == id)
            .map(|t| t.module.title().to_string())
        else {
            self.pending_close = None;
            return;
        };
        let mut answer: Option<CloseAnswer> = None;
        egui::Window::new("Lưu thay đổi?")
            .collapsible(false)
            .resizable(false)
            .anchor(egui::Align2::CENTER_CENTER, egui::vec2(0.0, 0.0))
            .show(ctx, |ui| {
                ui.label(format!("\"{title}\" có thay đổi chưa lưu."));
                ui.horizontal(|ui| {
                    if ui.button("Lưu").clicked() {
                        answer = Some(CloseAnswer::Save);
                    }
                    if ui.button("Không lưu").clicked() {
                        answer = Some(CloseAnswer::DontSave);
                    }
                    if ui.button("Hủy").clicked() {
                        answer = Some(CloseAnswer::Cancel);
                    }
                });
            });
        match answer {
            Some(CloseAnswer::Save) => self.save_then_close(id, ctx),
            Some(CloseAnswer::DontSave) => {
                self.force_close_tab(id);
                self.advance_quit(ctx);
            }
            Some(CloseAnswer::Cancel) => {
                self.pending_close = None;
                self.quit_pending = false;
            }
            None => {}
        }
    }

    fn save_then_close(&mut self, id: TabId, ctx: &egui::Context) {
        let outcome = match self.tabs.iter_mut().find(|t| t.id == id) {
            Some(tab) => tab.module.save(ctx),
            None => return,
        };
        match outcome {
            SaveOutcome::Saved => {
                self.force_close_tab(id);
                self.advance_quit(ctx);
            }
            SaveOutcome::Pending => {
                self.pending_close = None;
                self.saving = Some(id);
                self.saving_idle = 0;
            }
            SaveOutcome::Failed(e) => {
                self.notice = Some(e);
                self.quit_pending = false;
            }
        }
    }

    /// Theo dõi tab đang chờ Save As: xong thì đóng, người dùng hủy hộp thoại thì thôi.
    fn poll_saving(&mut self, ctx: &egui::Context) {
        let Some(id) = self.saving else { return };
        let state = self
            .tabs
            .iter()
            .find(|t| t.id == id)
            .map(|t| (t.module.is_dirty(), t.module.save_pending()));
        match state {
            None => self.saving = None,
            Some((false, _)) => {
                self.saving = None;
                self.force_close_tab(id);
                self.advance_quit(ctx);
            }
            Some((true, true)) => self.saving_idle = 0,
            Some((true, false)) => {
                // Vài khung hình chờ: câu trả lời của hộp thoại có thể chưa kịp thành lệnh lưu.
                self.saving_idle = self.saving_idle.saturating_add(1);
                if self.saving_idle >= 5 {
                    self.saving = None;
                    self.quit_pending = false;
                }
            }
        }
    }

    /// Cửa sổ chính bị yêu cầu đóng: còn tab chưa lưu thì hỏi lần lượt trước khi thoát.
    fn handle_close_request(&mut self, ctx: &egui::Context) {
        if self.quit_allowed || !ctx.input(|i| i.viewport().close_requested()) {
            return;
        }
        if self.tabs.iter().any(|t| t.module.is_dirty()) {
            ctx.send_viewport_cmd(egui::ViewportCommand::CancelClose);
            self.quit_pending = true;
            self.advance_quit(ctx);
        }
    }

    /// Đang thoát: hỏi tab dirty kế tiếp, hết thì đóng cửa sổ.
    fn advance_quit(&mut self, ctx: &egui::Context) {
        if !self.quit_pending {
            return;
        }
        let next = self.tabs.iter().position(|t| t.module.is_dirty());
        match next.and_then(|pos| self.tabs.get(pos).map(|t| (pos, t.id))) {
            Some((pos, id)) => {
                self.active_index = pos;
                self.pending_close = Some(id);
            }
            None => {
                self.quit_pending = false;
                self.quit_allowed = true;
                ctx.send_viewport_cmd(egui::ViewportCommand::Close);
            }
        }
    }

    pub fn pending_close_id(&self) -> Option<TabId> {
        self.pending_close
    }

    pub fn last_notice(&self) -> Option<&str> {
        self.notice.as_deref()
    }

    pub fn open_paths(&self) -> Vec<PathBuf> {
        self.tabs
            .iter()
            .filter_map(|t| t.module.file_path().map(Path::to_path_buf))
            .collect()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    struct DummyMod {
        dirty: bool,
        path: Option<PathBuf>,
        save_ok: bool,
    }

    impl DummyMod {
        fn boxed(dirty: bool, path: Option<&str>) -> Box<dyn NexDocumentModule> {
            Box::new(DummyMod {
                dirty,
                path: path.map(PathBuf::from),
                save_ok: true,
            })
        }
    }

    impl NexDocumentModule for DummyMod {
        fn kind(&self) -> ModuleKind {
            ModuleKind::Word
        }
        fn title(&self) -> &str {
            "Dummy"
        }
        fn is_dirty(&self) -> bool {
            self.dirty
        }
        fn file_path(&self) -> Option<&Path> {
            self.path.as_deref()
        }
        fn logic(&mut self, _ctx: &egui::Context) {}
        fn ui(&mut self, _ui: &mut egui::Ui) {}
        fn save(&mut self, _ctx: &egui::Context) -> SaveOutcome {
            if self.save_ok {
                self.dirty = false;
                SaveOutcome::Saved
            } else {
                SaveOutcome::Failed("lỗi".into())
            }
        }
    }

    #[test]
    fn route_extensions_work() {
        assert_eq!(
            NexHostState::route_extension(Path::new("a.xlsx")),
            Some(ModuleKind::Sheet)
        );
        assert_eq!(
            NexHostState::route_extension(Path::new("b.pptx")),
            Some(ModuleKind::Deck)
        );
        assert_eq!(
            NexHostState::route_extension(Path::new("c.docx")),
            Some(ModuleKind::Word)
        );
        assert_eq!(
            NexHostState::route_extension(Path::new("d.pdf")),
            Some(ModuleKind::Pdf)
        );
        assert_eq!(NexHostState::route_extension(Path::new("e.exe")), None);
    }

    #[test]
    fn dirty_tab_holds_close() {
        let mut host = NexHostState::default();
        let id = host.open_tab(DummyMod::boxed(true, None));
        assert!(!host.request_close_tab(id));
        assert_eq!(host.pending_close_id(), Some(id));
        assert_eq!(host.tab_count(), 1);
    }

    #[test]
    fn clean_tab_closes_and_fixes_active_index() {
        let mut host = NexHostState::default();
        let a = host.open_tab(DummyMod::boxed(false, None));
        let _b = host.open_tab(DummyMod::boxed(false, None));
        assert!(host.request_close_tab(a));
        assert_eq!(host.tab_count(), 1);
        assert!(host.active_tab().is_some());
    }

    #[test]
    fn force_close_clears_pending() {
        let mut host = NexHostState::default();
        let id = host.open_tab(DummyMod::boxed(true, None));
        assert!(!host.request_close_tab(id));
        host.force_close_tab(id);
        assert_eq!(host.tab_count(), 0);
        assert_eq!(host.pending_close_id(), None);
    }

    #[test]
    fn quit_asks_dirty_tabs_one_by_one() {
        let mut host = NexHostState::default();
        let ctx = egui::Context::default();
        let a = host.open_tab(DummyMod::boxed(true, None));
        let b = host.open_tab(DummyMod::boxed(true, None));
        host.quit_pending = true;
        host.advance_quit(&ctx);
        assert_eq!(host.pending_close_id(), Some(a));
        host.save_then_close(a, &ctx);
        assert_eq!(host.pending_close_id(), Some(b));
        host.force_close_tab(b);
        host.advance_quit(&ctx);
        assert!(host.quit_allowed);
        assert_eq!(host.tab_count(), 0);
    }

    #[test]
    fn open_path_errors_and_dedupes() {
        let mut host = NexHostState::default();
        let ctx = egui::Context::default();
        assert!(host.open_path(&ctx, Path::new("x.exe")).is_err());
        // Chưa gắn opener cho Sheet.
        assert!(host.open_path(&ctx, Path::new("a.xlsx")).is_err());
        host.register_opener(
            ModuleKind::Sheet,
            Box::new(|_, p| Ok(DummyMod::boxed(false, p.to_str()))),
        );
        let first = host.open_path(&ctx, Path::new("a.xlsx"));
        let second = host.open_path(&ctx, Path::new("a.xlsx"));
        assert!(first.is_ok());
        assert_eq!(first.ok(), second.ok());
        assert_eq!(host.tab_count(), 1);
    }
}
