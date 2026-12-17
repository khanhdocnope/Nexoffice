//! Adapter cho GridCraft (`SheetApp`): một `SheetApp` = một tab = một workbook.
//! Host sở hữu tệp (mở/lưu/đóng), nên tắt title bar và File tab của GridCraft.
use std::path::{Path, PathBuf};

use gridcraft_engine::Session;
use gridcraft_ui_egui::{Chrome, Services, SheetApp};
use nexoffice_host::{ModuleKind, NexDocumentModule, SaveOutcome};

pub struct SheetModule {
    app: SheetApp,
    title: String,
    path: Option<PathBuf>,
}

/// Dịch vụ nền tảng tối thiểu cho GridCraft trong host: hộp thoại chọn tệp.
/// Clipboard (HTML/ảnh) chưa gắn; ô dán dùng clipboard nội bộ của GridCraft.
pub fn default_services() -> Services {
    Services {
        pick_open: Some(Box::new(|| {
            rfd::FileDialog::new()
                .add_filter("Bảng tính", &["xlsx", "xlsm", "xls", "ods", "csv"])
                .pick_file()
                .and_then(|p| p.to_str().map(str::to_string))
        })),
        pick_picture: Some(Box::new(|| {
            rfd::FileDialog::new()
                .add_filter("Ảnh (PNG, JPEG)", &["png", "jpg", "jpeg"])
                .pick_file()
                .and_then(|p| p.to_str().map(str::to_string))
        })),
        pick_save: Some(Box::new(|suggested: &str| {
            let name = Path::new(suggested)
                .file_name()
                .and_then(std::ffi::OsStr::to_str)
                .unwrap_or("Book1.xlsx")
                .to_string();
            rfd::FileDialog::new()
                .set_file_name(name)
                .save_file()
                .and_then(|p| p.to_str().map(str::to_string))
        })),
        ..Services::default()
    }
}

impl SheetModule {
    pub fn from_app(app: SheetApp, title: String, path: Option<PathBuf>) -> Self {
        Self { app, title, path }
    }

    fn embedded_app(services: Services) -> SheetApp {
        let mut app = SheetApp::new(Session::new(), services);
        // Host làm chủ tệp: không vẽ title bar và File tab (Backstage) của GridCraft.
        app.chrome = Chrome {
            title_bar: false,
            file_tab: false,
        };
        app
    }

    /// Mở một tệp bảng tính. Lỗi (sai định dạng, cần mật khẩu...) trả về chuỗi tiếng Việt/Anh của engine.
    pub fn open(path: &Path, services: Services) -> Result<Self, String> {
        let path_str = path.to_str().ok_or("Đường dẫn tệp không phải UTF-8")?;
        let mut app = Self::embedded_app(services);
        app.open_path(path_str);
        if app.session.documents().is_empty() {
            let reason = app.message.take().map(|(_, text)| text);
            return Err(reason.unwrap_or_else(|| format!("Không mở được tệp: {}", path.display())));
        }
        let mut module = Self {
            app,
            title: String::new(),
            path: None,
        };
        module.sync();
        Ok(module)
    }

    /// Workbook trống mới (Book1...).
    pub fn new_blank(services: Services) -> Self {
        let mut app = Self::embedded_app(services);
        app.session.new_workbook();
        let mut module = Self {
            app,
            title: String::new(),
            path: None,
        };
        module.sync();
        module
    }

    fn sync(&mut self) {
        self.title = self.app.current_title();
        self.path = self.app.current_path().map(PathBuf::from);
    }
}

impl NexDocumentModule for SheetModule {
    fn kind(&self) -> ModuleKind {
        ModuleKind::Sheet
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
        self.sync();
    }
    fn ui(&mut self, ui: &mut egui::Ui) {
        self.app.ui(ui);
    }
    fn save(&mut self, _ctx: &egui::Context) -> SaveOutcome {
        let result = self.app.save_active();
        self.sync();
        match result {
            Ok(()) => SaveOutcome::Saved,
            Err(e) => SaveOutcome::Failed(e),
        }
    }
    fn raw_input_hook(&mut self, ctx: &egui::Context, raw: &mut egui::RawInput) {
        self.app.raw_input_hook(ctx, raw);
    }
}
