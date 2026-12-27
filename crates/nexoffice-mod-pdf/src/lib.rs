//! Adapter cho PdfCraft (`PdfCraftApp::new_embedded`, `embedded_logic`, `embedded_ui_with_frame`):
//! một `PdfCraftApp` = một tab host, ẩn thanh tab nội bộ và nút Home để host quản lý tab thống nhất.
//! PdfCraft mở tệp ở nền (`OpenOutcome::Pending`), nên tên và đường dẫn lấy từ tệp được yêu cầu
//! cho đến khi tài liệu hoàn tất mở trong phiên.

pub mod ocr_models;

use std::path::{Path, PathBuf};

use nexoffice_host::{ModuleKind, NexDocumentModule, SaveOutcome};
use pdfcraft_ui_egui::{OpenOutcome, PdfCraftApp, SaveTarget};

/// Cấu hình khởi tạo cho một tab [`PdfModule`] nhúng trong NexOffice.
#[derive(Clone, Debug, Default)]
pub struct PdfConfig {
    /// Ngôn ngữ giao diện ưu tiên (`"auto"`, `"en"`, `"vi"`, ...). `None` giữ cấu hình đã lưu.
    pub language: Option<String>,
    /// Thư mục lưu cấu hình của PdfCraft. `None` dùng thư mục mặc định của NexOffice.
    pub data_dir: Option<PathBuf>,
    /// Thư mục recovery riêng của tab này (host cấp). `None` giữ hành vi cũ: tắt recovery khi nhúng.
    pub recovery_dir: Option<PathBuf>,
    /// Bật/tắt đọc và ghi cấu hình ra đĩa (`None`: tự động, tắt trong test và khi đặt `NEXOFFICE_NO_PREFS`).
    pub load_prefs: Option<bool>,
}

impl PdfConfig {
    /// Chỉ định ngôn ngữ giao diện ban đầu (`"auto"`, `"en"`, `"vi"`, ...).
    pub fn with_language(mut self, language: impl Into<String>) -> Self {
        self.language = Some(language.into());
        self
    }

    /// Lưu cấu hình và recovery tại `dir`.
    pub fn with_data_dir(mut self, dir: impl Into<PathBuf>) -> Self {
        self.data_dir = Some(dir.into());
        self.load_prefs = Some(true);
        self
    }

    /// Bật recovery của tab này vào `dir` (thư mục riêng do host cấp, thay vì tắt như trước).
    pub fn with_recovery_dir(mut self, dir: impl Into<PathBuf>) -> Self {
        self.recovery_dir = Some(dir.into());
        self
    }

    /// Chạy hoàn toàn trong bộ nhớ, không đọc/ghi cấu hình hay recovery ra đĩa.
    pub fn without_persistence(mut self) -> Self {
        self.data_dir = None;
        self.recovery_dir = None;
        self.load_prefs = Some(false);
        self
    }
}

/// Thư mục dữ liệu mặc định của Pdf trong NexOffice (`%LOCALAPPDATA%\NexOffice\pdf` trên Windows).
pub fn default_data_dir() -> Option<PathBuf> {
    #[cfg(target_os = "windows")]
    {
        std::env::var_os("LOCALAPPDATA")
            .or_else(|| std::env::var_os("APPDATA"))
            .filter(|v| !v.is_empty())
            .map(|base| PathBuf::from(base).join("NexOffice").join("pdf"))
    }
    #[cfg(not(target_os = "windows"))]
    {
        std::env::var_os("XDG_DATA_HOME")
            .filter(|v| !v.is_empty())
            .map(PathBuf::from)
            .or_else(|| {
                std::env::var_os("HOME")
                    .filter(|v| !v.is_empty())
                    .map(|home| PathBuf::from(home).join(".local").join("share"))
            })
            .map(|base| base.join("nexoffice").join("pdf"))
    }
}

fn env_disables_prefs(name: &str) -> bool {
    std::env::var_os(name).is_some_and(|v| {
        let s = v.to_string_lossy();
        let trimmed = s.trim();
        !trimmed.is_empty() && trimmed != "0" && !trimmed.eq_ignore_ascii_case("false")
    })
}

fn resolve_settings_dir(config: &PdfConfig) -> Option<PathBuf> {
    let enabled = config.load_prefs.unwrap_or_else(|| {
        !cfg!(test)
            && !env_disables_prefs("NEXOFFICE_NO_PREFS")
            && !env_disables_prefs("PDFCRAFT_NO_PREFS")
    });
    if !enabled {
        return None;
    }
    config.data_dir.clone().or_else(default_data_dir)
}

fn build_embedded_app(ctx: &egui::Context, config: &PdfConfig) -> PdfCraftApp {
    let settings_dir = resolve_settings_dir(config);
    if let Some(dir) = settings_dir.as_ref() {
        ocr_models::register_models_dir(&dir.join("models"));
    }
    let recovery_dir = if settings_dir.is_some() {
        config.recovery_dir.clone()
    } else {
        None
    };
    let mut app = PdfCraftApp::new_embedded(ctx, settings_dir, recovery_dir);
    if let Some(lang) = config.language.as_deref() {
        app.set_language_for_host(lang);
    }
    app
}

/// Tạo ảnh thu nhỏ trang 1 (RGBA8 premultiplied) cho tệp PDF tại `path` để hiển thị trên Trang chủ.
#[cfg(not(target_arch = "wasm32"))]
pub fn render_pdf_thumbnail(path: &Path, max_height: u32) -> Option<(u32, u32, Vec<u8>)> {
    pdfcraft_ui_egui::render_pdf_thumbnail_rgba(path, max_height)
}

/// Tạo ảnh thu nhỏ trang 1 (RGBA8 premultiplied) từ dữ liệu PDF trong bộ nhớ (dùng cho preview Excel).
#[cfg(not(target_arch = "wasm32"))]
pub fn render_pdf_bytes_thumbnail(bytes: Vec<u8>, max_height: u32) -> Option<(u32, u32, Vec<u8>)> {
    pdfcraft_ui_egui::render_pdf_bytes_thumbnail_rgba(bytes, max_height)
}

/// Module adapter cho PdfCraft chạy nhúng trong một tab của NexOffice.
pub struct PdfModule {
    app: PdfCraftApp,
    requested: Option<PathBuf>,
    title: String,
    path: Option<PathBuf>,
}

impl PdfModule {
    /// Mở một tệp PDF (hoặc ảnh/văn bản mà PdfCraft chuyển thành PDF). Lỗi trả về thông báo của PdfCraft.
    pub fn open(ctx: &egui::Context, path: &Path) -> Result<Self, String> {
        Self::open_with_config(ctx, path, &PdfConfig::default())
    }

    /// Mở một tệp PDF với [`PdfConfig`] chỉ định rõ.
    pub fn open_with_config(
        ctx: &egui::Context,
        path: &Path,
        config: &PdfConfig,
    ) -> Result<Self, String> {
        let path_str = path.to_str().ok_or("Đường dẫn tệp không phải UTF-8")?;
        // PdfCraft mở tệp ở luồng nền nên không báo lỗi ngay; tệp không tồn tại thì báo rõ ràng trước.
        if !path.is_file() {
            return Err(format!("Không tìm thấy tệp: {}", path.display()));
        }
        let mut app = build_embedded_app(ctx, config);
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

    /// Tạo một tài liệu PDF trắng mới (Untitled.pdf) trong tab mới của host.
    pub fn new_blank(ctx: &egui::Context) -> Result<Self, String> {
        Self::new_blank_with_config(ctx, &PdfConfig::default())
    }

    /// Tạo một tài liệu PDF trắng mới với [`PdfConfig`] chỉ định rõ.
    pub fn new_blank_with_config(ctx: &egui::Context, config: &PdfConfig) -> Result<Self, String> {
        let mut app = build_embedded_app(ctx, config);
        app.create_blank_for_host()?;
        let mut module = Self {
            app,
            requested: None,
            title: String::new(),
            path: None,
        };
        module.sync();
        Ok(module)
    }

    /// Đổi ngôn ngữ giao diện của tab (`"auto"`, `"en"`, `"vi"`, ...).
    pub fn set_language(&mut self, pref: &str) {
        self.app.set_language_for_host(pref);
        self.sync();
    }

    /// Ngôn ngữ cấu hình hiện tại của PdfCraft.
    pub fn language(&self) -> &str {
        &self.app.language
    }

    /// Truy cập bất biến tới [`PdfCraftApp`] bên dưới.
    pub fn app(&self) -> &PdfCraftApp {
        &self.app
    }

    /// Truy cập khả biến tới [`PdfCraftApp`] bên dưới.
    pub fn app_mut(&mut self) -> &mut PdfCraftApp {
        &mut self.app
    }

    fn sync(&mut self) {
        let opened = self.app.current_path();
        if opened.is_some() {
            self.requested = None;
        }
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

    /// Đang có một lần lưu chờ (hộp thoại chọn tệp / ghi nền): từ chối lần lưu mới, giữ nguyên cờ bận.
    fn busy_saving_outcome(&self) -> Option<SaveOutcome> {
        self.app
            .is_busy_saving()
            .then(|| SaveOutcome::Failed("Đang có thao tác lưu khác, vui lòng chờ".to_string()))
    }

    fn map_save_result(&mut self, written: bool) -> SaveOutcome {
        self.sync();
        if written {
            SaveOutcome::Saved
        } else if self.app.is_busy_saving() {
            SaveOutcome::Pending
        } else {
            SaveOutcome::Failed("Chưa lưu được PDF (xem thông báo trong tab)".to_string())
        }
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
        nexoffice_host::with_parent_frame(|frame| self.app.pump_file_panels_with(frame));
        self.sync();
    }
    fn ui(&mut self, ui: &mut egui::Ui) {
        nexoffice_host::with_parent_frame(|frame| self.app.embedded_ui_with_frame(ui, frame));
    }
    fn save(&mut self, ctx: &egui::Context) -> SaveOutcome {
        if let Some(busy) = self.busy_saving_outcome() {
            return busy;
        }
        let written = self.app.save_active(ctx, SaveTarget::InPlace);
        nexoffice_host::with_parent_frame(|frame| self.app.pump_file_panels_with(frame));
        self.map_save_result(written)
    }
    fn save_as(&mut self, ctx: &egui::Context) -> SaveOutcome {
        if let Some(busy) = self.busy_saving_outcome() {
            return busy;
        }
        let written = self.app.save_active(ctx, SaveTarget::As);
        nexoffice_host::with_parent_frame(|frame| self.app.pump_file_panels_with(frame));
        self.map_save_result(written)
    }
    fn save_pending(&self) -> bool {
        self.app.is_busy_saving()
    }
    fn accepts_dropped_files(&self) -> bool {
        self.app.accepts_dropped_files()
    }
    fn raw_input_hook(&mut self, ctx: &egui::Context, raw: &mut egui::RawInput) {
        // `eframe::App::raw_input_hook` của PdfCraft: lệnh phím/chuột đã xếp hàng và giá trị gốc của khung hình.
        eframe::App::raw_input_hook(&mut self.app, ctx, raw);
    }
    fn set_language(&mut self, pref: &str) {
        PdfModule::set_language(self, pref);
    }
    fn set_theme(&mut self, pref: &str, _dark: bool) {
        self.app.set_theme_pref_for_host(pref);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use nexoffice_host::CloseDecision;
    use std::sync::Arc;
    use std::sync::atomic::{AtomicU64, Ordering};

    struct TestDir(PathBuf);

    impl TestDir {
        fn new(prefix: &str) -> Result<Self, String> {
            static SEQ: AtomicU64 = AtomicU64::new(0);
            let id = SEQ.fetch_add(1, Ordering::Relaxed);
            let path = std::env::temp_dir().join(format!("{prefix}-{}-{id}", std::process::id()));
            let _ = std::fs::remove_dir_all(&path);
            std::fs::create_dir_all(&path).map_err(|e| e.to_string())?;
            Ok(Self(path))
        }

        fn path(&self) -> &Path {
            &self.0
        }
    }

    impl Drop for TestDir {
        fn drop(&mut self) {
            let _ = std::fs::remove_dir_all(&self.0);
        }
    }

    fn installed_test_ctx() -> egui::Context {
        let ctx = egui::Context::default();
        let spec = craft::ui::InstallSpec::new(
            craft::host::target::ShellInfo::default(),
            Arc::new(craft::window::system::NoWindows),
        );
        let fonts = craft::ui::fonts::UiFonts::new(&craft::ui::fonts::I18nScripts);
        let _ = craft::ui::shell::embed::install(&ctx, spec, &fonts);
        ctx
    }

    #[test]
    fn new_blank_creates_untitled_pdf_and_saves_through_scripted_dialog() -> Result<(), String> {
        let ctx = installed_test_ctx();
        let dir = TestDir::new("nexoffice-pdf-blank-save")?;
        let target = dir.path().join("moi.pdf");
        // Hộp thoại Lưu trả lời theo kịch bản: KHÔNG mở cửa sổ hệ điều hành (hộp thoại thật làm tiến trình
        // test không thoát được trên CI).
        let mut app = PdfCraftApp::new_embedded_scripted(&ctx, None, vec![target.clone()]);
        app.create_blank_for_host()?;
        let mut module = PdfModule {
            app,
            requested: None,
            title: String::new(),
            path: None,
        };
        module.sync();
        assert_eq!(module.kind(), ModuleKind::Pdf);
        assert!(module.app().embedded);
        assert!(module.file_path().is_none());
        assert!(!module.title().is_empty());
        // PdfCraft coi tệp mới tạo chưa từng lưu là "chưa lưu": đóng tab phải hỏi trước.
        assert!(module.is_dirty());
        assert_eq!(module.request_close(), CloseDecision::HoldForPrompt);

        // Lưu tài liệu chưa đặt tên phải đi qua hộp thoại Lưu (kịch bản trả về `target`).
        let first = module.save(&ctx);
        // Đang chờ lưu mà lưu lần nữa thì phải `Failed` (không phải `Pending`), không đụng cờ bận.
        if matches!(first, SaveOutcome::Pending) {
            assert!(module.save_pending());
            assert!(matches!(module.save_as(&ctx), SaveOutcome::Failed(_)));
        }
        for _ in 0..400 {
            if !module.save_pending() && target.is_file() {
                break;
            }
            module.logic(&ctx);
            module.app.pump_file_panels_with(None);
            module.sync();
            std::thread::sleep(std::time::Duration::from_millis(10));
        }
        let bytes = std::fs::read(&target).map_err(|e| format!("Không thấy tệp đã lưu: {e}"))?;
        assert!(bytes.starts_with(b"%PDF"));
        assert!(!module.is_dirty());
        assert_eq!(module.file_path(), Some(target.as_path()));
        Ok(())
    }

    #[test]
    fn save_without_active_document_returns_failed_not_pending() {
        let ctx = installed_test_ctx();
        let app = build_embedded_app(&ctx, &PdfConfig::default().without_persistence());
        let mut module = PdfModule {
            app,
            requested: None,
            title: String::new(),
            path: None,
        };
        assert!(!module.save_pending());
        assert!(matches!(module.save(&ctx), SaveOutcome::Failed(_)));
        assert!(!module.save_pending());
    }

    #[test]
    fn open_valid_pdf_fixture_and_save_in_place() -> Result<(), String> {
        let dir = TestDir::new("nexoffice-pdf-open")?;
        let pdf_path = dir.path().join("sample.pdf");
        let bytes = pdfcraft_engine::Session::new()
            .create_blank(595.0, 842.0, 1)
            .map_err(|e| e.to_string())?;
        std::fs::write(&pdf_path, bytes.as_slice()).map_err(|e| e.to_string())?;

        let ctx = installed_test_ctx();
        let mut module = PdfModule::open(&ctx, &pdf_path)?;
        assert_eq!(module.file_path(), Some(pdf_path.as_path()));
        for _ in 0..40 {
            module.logic(&ctx);
            if module.app().current_path().is_some() {
                break;
            }
            std::thread::sleep(std::time::Duration::from_millis(10));
        }
        if module.app().current_path().is_some() {
            assert_eq!(module.save(&ctx), SaveOutcome::Saved);
            assert!(matches!(module.save_as(&ctx), SaveOutcome::Pending));
        }
        Ok(())
    }

    #[test]
    fn open_missing_file_returns_clear_error() -> Result<(), String> {
        let dir = TestDir::new("nexoffice-pdf-missing")?;
        let ctx = installed_test_ctx();
        let missing = dir.path().join("does-not-exist.pdf");
        let err = PdfModule::open(&ctx, &missing);
        assert!(err.is_err());
        Ok(())
    }
}
