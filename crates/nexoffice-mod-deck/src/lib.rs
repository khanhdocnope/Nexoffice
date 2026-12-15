//! Adapter cho DeckCraft (`SlideApp::new(ctx, platform)`, `logic`, `ui`).
use std::path::{Path, PathBuf};
use deckcraft_ui_egui::SlideApp;
use nexoffice_host::{ModuleKind, NexDocumentModule};

pub struct DeckModule {
    app: SlideApp,
    title: String,
    path: Option<PathBuf>,
}

impl DeckModule {
    pub fn from_app(app: SlideApp, title: String, path: Option<PathBuf>) -> Self {
        Self { app, title, path }
    }
}

impl NexDocumentModule for DeckModule {
    fn kind(&self) -> ModuleKind { ModuleKind::Deck }
    fn title(&self) -> &str { &self.title }
    fn is_dirty(&self) -> bool { false }
    fn file_path(&self) -> Option<&Path> { self.path.as_deref() }
    fn logic(&mut self, ctx: &egui::Context) { self.app.logic(ctx); }
    fn ui(&mut self, ui: &mut egui::Ui) { self.app.ui(ui); }
}
