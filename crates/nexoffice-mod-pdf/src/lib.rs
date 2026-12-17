//! Adapter cho PdfCraft (`PdfCraftApp::new(ctx)`, `embedded_logic`, `embedded_ui`): một app = một tab host.
//! PdfCraft mở tệp ở nền (`OpenOutcome::Pending`), nên tên và đường dẫn lấy từ tệp được yêu cầu cho đến
//! khi tab của PdfCraft xuất hiện.
use std::path::{Path, PathBuf};

use nexoffice_host::{ModuleKind, NexDocumentModule, SaveOutcome};
use pdfcraft_ui_egui::{OpenOutcome, PdfCraftApp, SaveTarget};

pub struct PdfModule {
    app: PdfCraftApp,
    requested: Option<PathBuf>,
    title: String,
    path: Option<PathBuf>,
}

impl PdfModule {
    /// Mở một tệp PDF (hoặc ảnh/văn bản mà PdfCraft đổi thành PDF). Lỗi: câu thông báo của PdfCraft.
    pub fn open(ctx: &egui::Context, path: &Path) -> Result<Self, String> {
        let path_str = path.to_str().ok_or("Đường dẫn tệp không phải UTF-8")?;
        let mut app = PdfCraftApp::new(ctx);
        match app.open_path(path_str) {
            OpenOutcome::Failed(reason) => return Err(reason),
            OpenOutcome::Opened | OpenOutcome::Focused | OpenOutcome::Pending => {}
        }
        let mut module = Self {
            app,
            requested: Some(path.to_path_buf()),
            title: String::new(),
            path: None,
        };
        module.sync();
        Ok(module)
    }

    fn sync(&mut self) {
        let opened = self.app.current_path();
        self.title = match (self.app.current_title(), &self.requested) {
            (title, _) if !title.is_empty() => title,
            (_, Some(requested)) => requested
                .file_name()
                .map(|n| n.to_string_lossy().into_owned())
                .unwrap_or_default(),
            _ => String::new(),
        };
        self.path = opened.or_else(|| self.requested.clone());
    }
}

impl NexDocumentModule for PdfModule {
    fn kind(&self) -> ModuleKind {
        ModuleKind::Pdf
    }
    fn title(&self) -> &str {
        &self.title
    }
    fn is_dirty(&self) -> bool {
        self.app.is_dirty()
    }
    fn file_path(&self) -> Option<&Path> {
        self.path.as_deref()
    }
    fn logic(&mut self, ctx: &egui::Context) {
        self.app.embedded_logic(ctx);
        self.sync();
    }
    fn ui(&mut self, ui: &mut egui::Ui) {
        self.app.embedded_ui(ui);
    }
    fn save(&mut self, ctx: &egui::Context) -> SaveOutcome {
        let written = self.app.save_active(ctx, SaveTarget::InPlace);
        self.sync();
        if written {
            SaveOutcome::Saved
        } else if self.app.is_busy_saving() {
            SaveOutcome::Pending
        } else {
            SaveOutcome::Failed("Chưa lưu được PDF (xem thông báo trong tab)".to_string())
        }
    }
    fn save_pending(&self) -> bool {
        self.app.is_busy_saving()
    }
    fn raw_input_hook(&mut self, ctx: &egui::Context, raw: &mut egui::RawInput) {
        // `eframe::App::raw_input_hook` của PdfCraft: lệnh phím/chuột đã xếp hàng và giá trị gốc của khung hình.
        eframe::App::raw_input_hook(&mut self.app, ctx, raw);
    }
}
