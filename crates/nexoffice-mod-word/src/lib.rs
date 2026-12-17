//! Adapter cho WordCraft (`WordApp::new(session, services)`, `logic`, `ui`): một `WordApp` = một tab.
//! Chế độ nhúng: mọi tài liệu dùng chung cửa sổ của host (`WordApp::embedded`), không cửa sổ gốc
//! "windowless". Hộp thoại tệp (Mở, Lưu thành) chạy qua dịch vụ tệp riêng của từng tab.
use std::path::{Path, PathBuf};
use std::sync::Arc;

use craft::dialogs::service::{FilePanels, FileService};
use craft::host::{Host, Wake};
use nexoffice_host::{ModuleKind, NexDocumentModule, SaveOutcome};
use wordcraft_doc::Document;
use wordcraft_engine::Session;
use wordcraft_ui_egui::{Services, WordApp};

pub struct WordModule {
    app: WordApp,
    panels: FilePanels,
    title: String,
    path: Option<PathBuf>,
}

impl WordModule {
    fn build(ctx: &egui::Context) -> (WordApp, FilePanels) {
        let wake_ctx = ctx.clone();
        let (file_service, panels) =
            FileService::new(Wake::new(move || wake_ctx.request_repaint()));
        let host = Arc::new(
            Host::builder(wordcraft_ui_egui::APP)
                .i18n(wordcraft_ui_egui::i18n::catalogs())
                .files(Arc::new(file_service))
                .lang(wordcraft_ui_egui::i18n::Lang::EN.craft_lang())
                .build(),
        );
        let app = WordApp::new(Session::new(Document::new()), Services::default())
            .with_host(host)
            .embedded();
        (app, panels)
    }

    /// Tài liệu trống mới.
    pub fn new_blank(ctx: &egui::Context) -> Self {
        let (app, panels) = Self::build(ctx);
        let mut module = Self {
            app,
            panels,
            title: String::new(),
            path: None,
        };
        module.sync();
        module
    }

    /// Mở một tệp (.docx, .doc, .rtf, .md, .odt...). Lỗi trả về chuỗi của engine.
    pub fn open(ctx: &egui::Context, path: &Path) -> Result<Self, String> {
        let path_str = path.to_str().ok_or("Đường dẫn tệp không phải UTF-8")?;
        let (mut app, panels) = Self::build(ctx);
        app.open_file(path_str, None)?;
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

    /// Đẩy các hộp thoại tệp đang chờ ra hệ điều hành. Chưa có cửa sổ cha (xem ghi chú trong patches/003).
    fn pump_file_panels(&mut self) {
        self.panels
            .pump_with(self.app.dialog_host_mut(), None::<&eframe::Frame>);
    }
}

impl NexDocumentModule for WordModule {
    fn kind(&self) -> ModuleKind {
        ModuleKind::Word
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
        let result = self.app.save_active();
        self.pump_file_panels();
        self.sync();
        match result {
            Ok(true) => SaveOutcome::Saved,
            Ok(false) => SaveOutcome::Pending,
            Err(e) => SaveOutcome::Failed(e),
        }
    }
    fn save_pending(&self) -> bool {
        self.app.is_picking_file()
    }
    fn raw_input_hook(&mut self, ctx: &egui::Context, _raw: &mut egui::RawInput) {
        // Runtime craft-ui đã cài một lần cho Context; mỗi khung hình tab đang hiển thị đưa giá trị gốc của nó.
        craft::ui::shell::embed::before_input(ctx, |out| self.app.frame_input(out));
    }
}
