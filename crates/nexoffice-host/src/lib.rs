//! Khung Host Shell Mức C cho NexOffice (P4).
//! Không sử dụng unwrap/expect/panic trong mã non-test (Luật 13).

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

pub enum CloseDecision {
    Allow,
    HoldForPrompt,
}

/// Trait chuẩn để mỗi module (sheet, deck, word, pdf) gắn vào một egui::Context duy nhất.
pub trait NexDocumentModule {
    fn kind(&self) -> ModuleKind;
    fn title(&self) -> &str;
    fn is_dirty(&self) -> bool;
    fn file_path(&self) -> Option<&Path>;
    fn logic(&mut self, ctx: &egui::Context);
    fn ui(&mut self, ui: &mut egui::Ui);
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

pub struct NexHostState {
    next_id: u64,
    tabs: Vec<TabEntry>,
    active_index: usize,
    pending_close: Option<TabId>,
}

impl Default for NexHostState {
    fn default() -> Self {
        Self {
            next_id: 1,
            tabs: Vec::new(),
            active_index: 0,
            pending_close: None,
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

    pub fn active_tab(&self) -> Option<&TabEntry> {
        self.tabs.get(self.active_index)
    }

    pub fn tab_count(&self) -> usize {
        self.tabs.len()
    }

    pub fn route_extension(path: &Path) -> Option<ModuleKind> {
        let ext = path.extension()?.to_str()?.to_ascii_lowercase();
        match ext.as_str() {
            "xlsx" | "xls" | "ods" | "csv" => Some(ModuleKind::Sheet),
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

    pub fn render_ui(&mut self, ctx: &egui::Context) {
        egui::TopBottomPanel::top("nexoffice_tab_bar").show(ctx, |ui| {
            ui.horizontal_wrapped(|ui| {
                for (idx, tab) in self.tabs.iter().enumerate() {
                    let selected = idx == self.active_index;
                    let dirty_mark = if tab.module.is_dirty() { " *" } else { "" };
                    let label = format!("{}{}", tab.module.title(), dirty_mark);
                    if ui.selectable_label(selected, label).clicked() {
                        self.active_index = idx;
                    }
                }
            });
        });

        egui::CentralPanel::default().show(ctx, |ui| {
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
    }

    pub fn request_close_tab(&mut self, id: TabId) -> bool {
        let Some(pos) = self.tabs.iter().position(|t| t.id == id) else {
            return false;
        };
        match self.tabs[pos].module.request_close() {
            CloseDecision::Allow => {
                self.tabs.remove(pos);
                if self.active_index >= self.tabs.len() && !self.tabs.is_empty() {
                    self.active_index = self.tabs.len() - 1;
                }
                true
            }
            CloseDecision::HoldForPrompt => {
                self.pending_close = Some(id);
                false
            }
        }
    }

    pub fn pending_close_id(&self) -> Option<TabId> {
        self.pending_close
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
    }

    impl NexDocumentModule for DummyMod {
        fn kind(&self) -> ModuleKind { ModuleKind::Word }
        fn title(&self) -> &str { "Dummy" }
        fn is_dirty(&self) -> bool { self.dirty }
        fn file_path(&self) -> Option<&Path> { None }
        fn logic(&mut self, _ctx: &egui::Context) {}
        fn ui(&mut self, _ui: &mut egui::Ui) {}
    }

    #[test]
    fn route_extensions_work() {
        assert_eq!(NexHostState::route_extension(Path::new("a.xlsx")), Some(ModuleKind::Sheet));
        assert_eq!(NexHostState::route_extension(Path::new("b.pptx")), Some(ModuleKind::Deck));
        assert_eq!(NexHostState::route_extension(Path::new("c.docx")), Some(ModuleKind::Word));
        assert_eq!(NexHostState::route_extension(Path::new("d.pdf")), Some(ModuleKind::Pdf));
        assert_eq!(NexHostState::route_extension(Path::new("e.exe")), None);
    }

    #[test]
    fn dirty_tab_holds_close() {
        let mut host = NexHostState::default();
        let id = host.open_tab(Box::new(DummyMod { dirty: true }));
        assert!(!host.request_close_tab(id));
        assert_eq!(host.pending_close_id(), Some(id));
        assert_eq!(host.tab_count(), 1);
    }
}
