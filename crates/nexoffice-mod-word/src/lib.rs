//! Adapter cho WordCraft (`WordApp::new(session, services)`, `logic`, `ui`).
use std::path::{Path, PathBuf};
use nexoffice_host::{ModuleKind, NexDocumentModule};
use wordcraft_ui_egui::WordApp;

pub struct WordModule {
    app: WordApp,
    title: String,
    path: Option<PathBuf>,
}

impl WordModule {
    pub fn from_app(app: WordApp, title: String, path: Option<PathBuf>) -> Self {
        Self { app, title, path }
    }
}

impl NexDocumentModule for WordModule {
    fn kind(&self) -> ModuleKind { ModuleKind::Word }
    fn title(&self) -> &str { &self.title }
    fn is_dirty(&self) -> bool { false }
    fn file_path(&self) -> Option<&Path> { self.path.as_deref() }
    fn logic(&mut self, ctx: &egui::Context) { self.app.logic(ctx); }
    fn ui(&mut self, ui: &mut egui::Ui) { self.app.ui(ui); }
}
