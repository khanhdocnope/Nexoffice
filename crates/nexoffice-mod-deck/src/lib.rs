//! Adapter cho DeckCraft (`SlideApp::new_embedded_in`, `logic`, `ui`): một `SlideApp` = một tab.
//! Runtime craft-ui do host cài một lần; SlideApp nhúng không cài lại và không có close path riêng.
//! Khi trình chiếu (`Show` toàn màn hình, khác Reading View), host viewport được bật toàn màn hình.

use std::path::{Path, PathBuf};
use std::sync::Arc;

use craft::dialogs::service::{FilePanels, FileService};
use craft::host::{AppInfo, Host, Wake};
use craft::settings::Location;
use deckcraft_ui_egui::SlideApp;
use nexoffice_host::{ModuleKind, NexDocumentModule, SaveOutcome};

/// Cấu hình khởi tạo cho một tab [`DeckModule`] nhúng trong NexOffice.
#[derive(Clone, Debug, Default)]
pub struct DeckConfig {
    /// Ngôn ngữ giao diện ưu tiên (`"auto"`, `"en"`, `"vi"`, ...). `None` giữ cấu hình đã lưu.
    pub language: Option<String>,
    /// Thư mục lưu cấu hình DeckCraft (`config.toml`). `None` dùng thư mục mặc định của NexOffice khi bật lưu.
    pub data_dir: Option<PathBuf>,
    /// Thư mục recovery riêng của tab này (host cấp). `None` giữ nguyên mặc định engine (tắt recovery).
    pub recovery_dir: Option<PathBuf>,
    /// Bật/tắt đọc và ghi cấu hình ra đĩa (`None`: tự động, tắt trong test và khi đặt `NEXOFFICE_NO_PREFS`).
    pub load_prefs: Option<bool>,
}

impl DeckConfig {
    /// Chỉ định ngôn ngữ giao diện ban đầu (`"auto"`, `"en"`, `"vi"`, ...).
    pub fn with_language(mut self, language: impl Into<String>) -> Self {
        self.language = Some(language.into());
        self
    }

    /// Lưu cấu hình Deck tại `dir` và bật ghi cấu hình ra đĩa.
    pub fn with_data_dir(mut self, dir: impl Into<PathBuf>) -> Self {
        self.data_dir = Some(dir.into());
        self.load_prefs = Some(true);
        self
    }

    /// Ghi recovery của tab này vào `dir` (thay vì tắt recovery như mặc định engine).
    pub fn with_recovery_dir(mut self, dir: impl Into<PathBuf>) -> Self {
        self.recovery_dir = Some(dir.into());
        self
    }

    /// Chạy hoàn toàn trong bộ nhớ, không đọc/ghi cấu hình ra đĩa.
    pub fn without_persistence(mut self) -> Self {
        self.data_dir = None;
        self.recovery_dir = None;
        self.load_prefs = Some(false);
        self
    }
}

/// Thư mục dữ liệu mặc định của Deck trong NexOffice (`%LOCALAPPDATA%\NexOffice\deck` trên Windows).
pub fn default_data_dir() -> Option<PathBuf> {
    #[cfg(target_os = "windows")]
    {
        std::env::var_os("LOCALAPPDATA")
            .or_else(|| std::env::var_os("APPDATA"))
            .filter(|v| !v.is_empty())
            .map(|base| PathBuf::from(base).join("NexOffice").join("deck"))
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
            .map(|base| base.join("nexoffice").join("deck"))
    }
}

fn env_disables_prefs(name: &str) -> bool {
    std::env::var_os(name).is_some_and(|v| {
        let s = v.to_string_lossy();
        let trimmed = s.trim();
        !trimmed.is_empty() && trimmed != "0" && !trimmed.eq_ignore_ascii_case("false")
    })
}

fn resolve_settings_location(config: &DeckConfig) -> Location {
    let enabled = config.load_prefs.unwrap_or_else(|| {
        !cfg!(test)
            && !env_disables_prefs("NEXOFFICE_NO_PREFS")
            && !env_disables_prefs("DECKCRAFT_NO_PREFS")
    });
    if !enabled {
        return Location::Memory;
    }
    match config.data_dir.clone().or_else(default_data_dir) {
        Some(dir) => Location::Dir(dir),
        None => Location::Memory,
    }
}

fn build_embedded_app(
    ctx: &egui::Context,
    config: &DeckConfig,
) -> Result<(SlideApp, FilePanels), String> {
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
    let location = resolve_settings_location(config);
    let persistence_on = matches!(location, Location::Dir(_));
    let mut app = SlideApp::new_embedded_in(ctx, host, location).map_err(|e| e.to_string())?;
    if persistence_on && let Some(dir) = config.recovery_dir.clone() {
        app.session.recovery_dir = Some(dir);
    }
    if let Some(lang) = config.language.as_deref() {
        apply_language_pref(&mut app, lang);
    }
    Ok((app, panels))
}

fn apply_language_pref(app: &mut SlideApp, pref: &str) {
    let trimmed = pref.trim();
    let normalized = deckcraft_ui_egui::i18n::Lang::from_pref(trimmed);
    let stored =
        if trimmed.is_empty() || trimmed.eq_ignore_ascii_case(deckcraft_ui_egui::i18n::AUTO) {
            deckcraft_ui_egui::i18n::AUTO.to_string()
        } else if deckcraft_ui_egui::i18n::well_formed_code(trimmed) {
            trimmed.to_ascii_lowercase()
        } else {
            normalized.code().to_string()
        };
    app.ui.language = stored;
    deckcraft_ui_egui::i18n::set_current(normalized);
}

fn map_save_result(result: Result<bool, String>) -> SaveOutcome {
    match result {
        Ok(true) => SaveOutcome::Saved,
        Ok(false) => SaveOutcome::Pending,
        Err(e) => SaveOutcome::Failed(e),
    }
}

/// Tạo ảnh thu nhỏ slide 1 (RGBA8 premultiplied) cho tệp PowerPoint tại `path` để hiển thị trên Trang chủ.
#[cfg(not(target_arch = "wasm32"))]
pub fn render_deck_thumbnail(path: &Path, max_height: u32) -> Option<(u32, u32, Vec<u8>)> {
    deckcraft_ui_egui::render_slide_thumbnail_rgba(path, max_height)
}

/// Module adapter cho DeckCraft chạy nhúng trong một tab của NexOffice.
pub struct DeckModule {
    app: SlideApp,
    panels: FilePanels,
    title: String,
    path: Option<PathBuf>,
    was_fullscreen_show: bool,
}

impl DeckModule {
    /// Mở một bản trình bày (`.pptx`, `.ppt`, `.odp`, `.deckcraft`, ...). Lỗi trả về chuỗi của engine.
    pub fn open(ctx: &egui::Context, path: &Path) -> Result<Self, String> {
        Self::open_with_config(ctx, path, &DeckConfig::default())
    }

    /// Mở một bản trình bày với [`DeckConfig`] chỉ định rõ.
    pub fn open_with_config(
        ctx: &egui::Context,
        path: &Path,
        config: &DeckConfig,
    ) -> Result<Self, String> {
        let path_str = path.to_str().ok_or("Đường dẫn tệp không phải UTF-8")?;
        let (mut app, panels) = build_embedded_app(ctx, config)?;
        app.open_path(path_str)?;
        let mut module = Self {
            app,
            panels,
            title: String::new(),
            path: None,
            was_fullscreen_show: false,
        };
        module.sync();
        Ok(module)
    }

    /// Tạo một bản trình bày mới (trống / chưa đặt tên) trong tab mới của host.
    pub fn new_blank(ctx: &egui::Context) -> Result<Self, String> {
        Self::new_blank_with_config(ctx, &DeckConfig::default())
    }

    /// Tạo một bản trình bày mới với [`DeckConfig`] chỉ định rõ.
    pub fn new_blank_with_config(ctx: &egui::Context, config: &DeckConfig) -> Result<Self, String> {
        let (mut app, panels) = build_embedded_app(ctx, config)?;
        app.start_for_host()?;
        let mut module = Self {
            app,
            panels,
            title: String::new(),
            path: None,
            was_fullscreen_show: false,
        };
        module.sync();
        Ok(module)
    }

    /// Đổi ngôn ngữ giao diện của tab (`"auto"`, `"en"`, `"vi"`, ...).
    pub fn set_language(&mut self, pref: &str) {
        apply_language_pref(&mut self.app, pref);
        self.app.flush_settings_for_host();
        self.sync();
    }

    /// Ngôn ngữ cấu hình hiện tại (`"auto"`, `"en"`, `"vi"`, ...).
    pub fn language(&self) -> &str {
        &self.app.ui.language
    }

    /// Truy cập bất biến tới [`SlideApp`] bên dưới.
    pub fn app(&self) -> &SlideApp {
        &self.app
    }

    /// Truy cập khả biến tới [`SlideApp`] bên dưới.
    pub fn app_mut(&mut self) -> &mut SlideApp {
        &mut self.app
    }

    fn sync(&mut self) {
        self.title = self.app.current_title();
        self.path = self.app.current_path();
    }

    fn sync_show_fullscreen(&mut self, ctx: &egui::Context) {
        let fullscreen_show = self.app.show.as_ref().is_some_and(|s| !s.reading);
        if fullscreen_show != self.was_fullscreen_show {
            ctx.send_viewport_cmd(egui::ViewportCommand::Fullscreen(fullscreen_show));
            self.was_fullscreen_show = fullscreen_show;
        }
    }

    /// Đẩy hộp thoại tệp (Mở, Lưu thành) ra hệ điều hành với cửa sổ cha của host (nếu có).
    fn pump_file_panels(&mut self) {
        nexoffice_host::with_parent_frame(|frame| {
            self.panels.pump(frame);
        });
    }
}

impl Drop for DeckModule {
    fn drop(&mut self) {
        // Không gọi `leave()`: tránh kích hoạt bản cập nhật đang chờ; chỉ dọn tệp xem trước khi in.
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
        self.sync_show_fullscreen(ctx);
        self.sync();
    }
    fn ui(&mut self, ui: &mut egui::Ui) {
        self.app.ui(ui);
        self.pump_file_panels();
        self.sync_show_fullscreen(ui.ctx());
    }
    fn save(&mut self, _ctx: &egui::Context) -> SaveOutcome {
        let result = self.app.save_active_for_host();
        self.app.flush_settings_for_host();
        self.pump_file_panels();
        self.sync();
        map_save_result(result)
    }
    fn save_as(&mut self, _ctx: &egui::Context) -> SaveOutcome {
        let result = self.app.save_as_for_host();
        self.app.flush_settings_for_host();
        self.pump_file_panels();
        self.sync();
        map_save_result(result)
    }
    fn export_pdf(&mut self, _ctx: &egui::Context, path: &std::path::Path) -> SaveOutcome {
        match self
            .app
            .run("file.export", serde_json::json!({"path": path}))
        {
            Ok(_) => SaveOutcome::Saved,
            Err(e) => SaveOutcome::Failed(e),
        }
    }
    fn save_pending(&self) -> bool {
        self.app.is_saving()
    }
    fn needs_background_logic(&self) -> bool {
        self.app.is_saving() || self.app.opening.is_some()
    }
    fn raw_input_hook(&mut self, ctx: &egui::Context, raw: &mut egui::RawInput) {
        self.app.raw_input_hook(ctx, raw);
    }
    fn set_language(&mut self, pref: &str) {
        DeckModule::set_language(self, pref);
    }
    fn set_theme(&mut self, _pref: &str, dark: bool) {
        self.app.ui.brightness = if dark {
            deckcraft_ui_egui::Brightness::Dark
        } else {
            deckcraft_ui_egui::Brightness::Light
        };
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use nexoffice_host::CloseDecision;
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
    fn new_blank_starts_clean_and_untitled() -> Result<(), String> {
        let ctx = installed_test_ctx();
        let mut module = DeckModule::new_blank(&ctx)?;
        assert_eq!(module.kind(), ModuleKind::Deck);
        assert!(!module.is_dirty());
        assert!(module.file_path().is_none());
        assert!(!module.title().is_empty());
        assert!(!module.save_pending());
        assert_eq!(module.request_close(), CloseDecision::Allow);

        // Saving an untitled presentation waits on FileService save picker.
        assert!(matches!(module.save(&ctx), SaveOutcome::Pending));
        assert!(module.save_pending());
        Ok(())
    }

    #[test]
    fn open_supports_pptx_and_saves_in_place() -> Result<(), String> {
        let dir = TestDir::new("nexoffice-deck-pptx")?;
        let pptx_path = dir.path().join("sample.pptx");

        let mut session = deckcraft_engine::Session::default();
        session
            .execute("file.new", &serde_json::json!({}))
            .map_err(|e| e.to_string())?;
        // nex: API cũ `save_bytes`/`io::export_pptx_bytes` không tồn tại; xuất PPTX bằng lệnh `file.export`.
        session
            .execute(
                "file.export",
                &serde_json::json!({"path": pptx_path.to_string_lossy(), "format": "pptx"}),
            )
            .map_err(|e| e.to_string())?;

        let ctx = installed_test_ctx();
        let mut module = DeckModule::open(&ctx, &pptx_path)?;
        assert_eq!(module.file_path(), Some(pptx_path.as_path()));
        assert!(!module.is_dirty());
        assert_eq!(module.request_close(), CloseDecision::Allow);

        module.app_mut().run("slide.new", serde_json::json!({}))?;
        assert!(module.is_dirty());
        assert_eq!(module.request_close(), CloseDecision::HoldForPrompt);
        assert_eq!(module.save(&ctx), SaveOutcome::Saved);
        assert!(!module.is_dirty());
        assert!(matches!(module.save_as(&ctx), SaveOutcome::Pending));
        Ok(())
    }

    #[test]
    fn open_invalid_and_missing_files_return_clear_errors() -> Result<(), String> {
        let dir = TestDir::new("nexoffice-deck-invalid")?;
        let ctx = installed_test_ctx();

        let missing = dir.path().join("missing.pptx");
        assert!(DeckModule::open(&ctx, &missing).is_err());

        for name in ["corrupt.pptx", "corrupt.ppt", "corrupt.odp", "bad.xyz"] {
            let path = dir.path().join(name);
            std::fs::write(&path, b"not a presentation").map_err(|e| e.to_string())?;
            let err = DeckModule::open(&ctx, &path);
            assert!(err.is_err(), "expected error opening {name}");
        }
        Ok(())
    }

    #[test]
    fn config_persists_settings_in_custom_dir() -> Result<(), String> {
        let dir = TestDir::new("nexoffice-deck-settings")?;
        let ctx = installed_test_ctx();
        let config = DeckConfig::default()
            .with_data_dir(dir.path().to_path_buf())
            .with_language("en");
        let mut module = DeckModule::new_blank_with_config(&ctx, &config)?;
        module.app_mut().flush_settings_for_host();
        assert!(dir.path().exists());
        Ok(())
    }
}
