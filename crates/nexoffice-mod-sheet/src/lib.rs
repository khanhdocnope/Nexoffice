//! Adapter cho GridCraft (`SheetApp::new(session, services)`, `logic`, `ui`).
use std::path::{Path, PathBuf};
use gridcraft_ui_egui::SheetApp;
use nexoffice_host::{ModuleKind, NexDocumentModule};

pub struct SheetModule {
    app: SheetApp,
    title: String,
    path: Option<PathBuf>,
}

impl SheetModule {
    pub fn from_app(app: SheetApp, title: String, path: Option<PathBuf>) -> Self {
        Self { app, title, path }
    }
}

impl NexDocumentModule for SheetModule {
    fn kind(&self) -> ModuleKind { ModuleKind::Sheet }
    fn title(&self) -> &str { &self.title }
    fn is_dirty(&self) -> bool { false }
    fn file_path(&self) -> Option<&Path> { self.path.as_deref() }
    fn logic(&mut self, ctx: &egui::Context) { self.app.logic(ctx); }
    fn ui(&mut self, ui: &mut egui::Ui) { self.app.ui(ui); }
}
