//! Adapter cho DeckCraft (`SlideApp::new_embedded`, `logic`, `ui`): một `SlideApp` = một tab.
//! Runtime craft-ui do host cài một lần; SlideApp nhúng không cài lại và không có close path riêng.
//! Chế độ trình chiếu toàn màn hình (`PopupApp`) chưa gắn.
use std::path::{Path, PathBuf};
use std::sync::Arc;

use craft::dialogs::service::{FilePanels, FileService};
use craft::host::{AppInfo, Host, Wake};
use deckcraft_ui_egui::SlideApp;
use nexoffice_host::{ModuleKind, NexDocumentModule, SaveOutcome};

pub struct DeckModule {
    app: SlideApp,
    panels: FilePanels,
    title: String,
    path: Option<PathBuf>,
}

impl DeckModule {
    /// Mở một bản trình bày (.pptx, .ppt, .odp...). Lỗi trả về chuỗi của engine.
    pub fn open(ctx: &egui::Context, path: &Path) -> Result<Self, String> {
        let path_str = path.to_str().ok_or("Đường dẫn tệp không phải UTF-8")?;
        let wake_ctx = ctx.clone();
        let (service, panels) = FileService::new(Wake::new(move || wake_ctx.request_repaint()));
        let host = Host::builder(AppInfo {
            id: "deckcraft",
            name: "DeckCraft",
            version: env!("CARGO_PKG_VERSION"),
        })
        .files(Arc::new(service))
        .i18n(deckcraft_ui_egui::i18n::host_i18n())
        .build();
        let mut app = SlideApp::new_embedded(ctx, host).map_err(|e| e.to_string())?;
        app.open_path(path_str)?;
        let mut module = Self {
            app,
            panels,
            title: String::new(),
            path: None,
        };
        module.sync();
        Ok(module)
    }

    fn sync(&mut self) {
        self.title = self.app.current_title();
        self.path = self.app.current_path();
    }

    /// Đẩy hộp thoại tệp (Mở, Lưu thành) ra hệ điều hành; chưa có cửa sổ cha.
    fn pump_file_panels(&mut self) {
        self.panels.pump(None::<&eframe::Frame>);
    }
}

impl Drop for DeckModule {
    fn drop(&mut self) {
        // Không gọi `leave()`: nó khởi động bản cập nhật đang chờ; chỉ dọn tệp xem trước khi in.
        self.app.cleanup_print_previews();
    }
}

impl NexDocumentModule for DeckModule {
    fn kind(&self) -> ModuleKind {
        ModuleKind::Deck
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
        self.app.logic(ctx);
        self.pump_file_panels();
        self.sync();
    }
    fn ui(&mut self, ui: &mut egui::Ui) {
        self.app.ui(ui);
        self.pump_file_panels();
    }
    fn save(&mut self, _ctx: &egui::Context) -> SaveOutcome {
        let result = self.app.save_active_for_host();
        self.pump_file_panels();
        self.sync();
        match result {
            Ok(true) => SaveOutcome::Saved,
            Ok(false) => SaveOutcome::Pending,
            Err(e) => SaveOutcome::Failed(e),
        }
    }
    fn save_pending(&self) -> bool {
        self.app.is_saving()
    }
    fn raw_input_hook(&mut self, ctx: &egui::Context, raw: &mut egui::RawInput) {
        self.app.raw_input_hook(ctx, raw);
    }
}
