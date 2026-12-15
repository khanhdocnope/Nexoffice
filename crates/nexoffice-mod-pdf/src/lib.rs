//! Adapter cho PdfCraft (`PdfCraftApp::new(ctx)`, tách logic/ui khỏi eframe::App).
use std::path::{Path, PathBuf};
use nexoffice_host::{ModuleKind, NexDocumentModule};
use pdfcraft_ui_egui::PdfCraftApp;

pub struct PdfModule {
    app: PdfCraftApp,
    title: String,
    path: Option<PathBuf>,
}

impl PdfModule {
    pub fn from_app(app: PdfCraftApp, title: String, path: Option<PathBuf>) -> Self {
        Self { app, title, path }
    }
}

impl NexDocumentModule for PdfModule {
    fn kind(&self) -> ModuleKind { ModuleKind::Pdf }
    fn title(&self) -> &str { &self.title }
    fn is_dirty(&self) -> bool { false }
    fn file_path(&self) -> Option<&Path> { self.path.as_deref() }
    fn logic(&mut self, ctx: &egui::Context) {
        // Sau patch 003-api: gọi trực tiếp self.app.logic_embedded(ctx)
        let _ = ctx;
    }
    fn ui(&mut self, ui: &mut egui::Ui) {
        // Sau patch 003-api: gọi trực tiếp self.app.ui_embedded(ui)
        let _ = ui;
    }
}
