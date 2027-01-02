//! Word module adapter for NexOffice (`WordCraft` embedded UI inside a host tab).

use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex, OnceLock};

use craft::dialogs::service::{FilePanels, FileService};
use craft::host::{Host, Wake};
use craft::print::spool::Spool;
use craft::settings::{Location, OpenOptions, SettingsStore, SharedSettings};
use nexoffice_host::{ModuleKind, NexDocumentModule, SaveOutcome};
use wordcraft_engine::Session;
use wordcraft_ui_egui::i18n::{self, Lang};
use wordcraft_ui_egui::prefs::Prefs;
use wordcraft_ui_egui::{Services, WordApp};

mod ole_text;

type SettingsCache = Mutex<Vec<(PathBuf, SharedSettings<Prefs>)>>;
static SETTINGS_CACHE: OnceLock<SettingsCache> = OnceLock::new();
static LOADED_USER_FONT_DIR: OnceLock<Mutex<Option<PathBuf>>> = OnceLock::new();

/// Configuration for creating an embedded [`WordModule`] tab inside NexOffice.
#[derive(Clone, Debug, Default)]
pub struct WordConfig {
    /// Preferred UI language (`"auto"`, `"en"`, `"vi"`, ...). `None` keeps the saved preference.
    pub language: Option<String>,
    /// Optional app data directory for settings, recovery, Normal template, user fonts, templates,
    /// and custom dictionary. `None` uses NexOffice's default data directory when persistence is on.
    pub data_dir: Option<PathBuf>,
    /// Per-tab recovery directory supplied by the host. `None` falls back to `<data_dir>/recovery`
    /// (the shared directory used before per-tab recovery).
    pub recovery_dir: Option<PathBuf>,
    /// Explicit override for whether disk persistence/recovery are enabled.
    pub load_prefs: Option<bool>,
}

impl WordConfig {
    /// Override the initial interface language (`"auto"`, `"en"`, `"vi"`, ...).
    pub fn with_language(mut self, language: impl Into<String>) -> Self {
        self.language = Some(language.into());
        self
    }

    /// Use `dir` as the module's data directory and enable disk persistence/recovery there.
    pub fn with_data_dir(mut self, dir: impl Into<PathBuf>) -> Self {
        self.data_dir = Some(dir.into());
        self.load_prefs = Some(true);
        self
    }

    /// Write this tab's recovery snapshots into `dir` instead of the shared `<data_dir>/recovery`.
    pub fn with_recovery_dir(mut self, dir: impl Into<PathBuf>) -> Self {
        self.recovery_dir = Some(dir.into());
        self
    }

    /// Run strictly in memory without reading or writing disk preferences or recovery files.
    pub fn without_persistence(mut self) -> Self {
        self.data_dir = None;
        self.recovery_dir = None;
        self.load_prefs = Some(false);
        self
    }
}

/// Default NexOffice Word data directory (`%LOCALAPPDATA%\NexOffice\word` on Windows).
pub fn default_data_dir() -> Option<PathBuf> {
    #[cfg(target_os = "windows")]
    {
        std::env::var_os("LOCALAPPDATA")
            .or_else(|| std::env::var_os("APPDATA"))
            .filter(|v| !v.is_empty())
            .map(|base| PathBuf::from(base).join("NexOffice").join("word"))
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
            .map(|base| base.join("nexoffice").join("word"))
    }
}

fn env_disables_prefs(name: &str) -> bool {
    std::env::var_os(name).is_some_and(|v| {
        let s = v.to_string_lossy();
        let trimmed = s.trim();
        !trimmed.is_empty() && trimmed != "0" && !trimmed.eq_ignore_ascii_case("false")
    })
}

fn resolve_data_dir(config: &WordConfig) -> Option<PathBuf> {
    let enabled = config.load_prefs.unwrap_or_else(|| {
        !cfg!(test)
            && !env_disables_prefs("NEXOFFICE_NO_PREFS")
            && !env_disables_prefs("WORDCRAFT_NO_PREFS")
    });
    if !enabled {
        return None;
    }
    config.data_dir.clone().or_else(default_data_dir)
}

fn open_shared_settings(data_dir: Option<&Path>) -> SharedSettings<Prefs> {
    let Some(dir) = data_dir else {
        let (store, _report) = SettingsStore::<Prefs>::open(Location::Memory);
        return SharedSettings::new(store);
    };
    let cache = SETTINGS_CACHE.get_or_init(|| Mutex::new(Vec::new()));
    let mut guard = cache
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner);
    if let Some((_, existing)) = guard
        .iter()
        .find(|(cached_dir, _)| cached_dir.as_path() == dir)
    {
        return existing.clone();
    }
    let (store, _report) =
        SettingsStore::<Prefs>::open_with(OpenOptions::new(Location::Dir(dir.to_path_buf())));
    let shared = SharedSettings::new(store);
    guard.push((dir.to_path_buf(), shared.clone()));
    shared
}

fn load_user_fonts_once(fonts_dir: &Path) {
    let cache = LOADED_USER_FONT_DIR.get_or_init(|| Mutex::new(None));
    let mut guard = cache
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner);
    if guard.as_deref() == Some(fonts_dir) {
        return;
    }
    WordApp::load_user_fonts(fonts_dir);
    *guard = Some(fonts_dir.to_path_buf());
}

/// Render a page-1 RGBA8 thumbnail (unmultiplied) for a Word document at `path` for Home Hub.
#[cfg(not(target_arch = "wasm32"))]
pub fn render_word_thumbnail(path: &Path, max_height: u32) -> Option<(u32, u32, Vec<u8>)> {
    let png = wordcraft_engine::io::render_page_thumbnail_png(path, max_height).ok()?;
    let icon = eframe::icon_data::from_png_bytes(&png).ok()?;
    Some((icon.width, icon.height, icon.rgba))
}

/// One Word document tab hosted inside NexOffice.
pub struct WordModule {
    app: WordApp,
    panels: FilePanels,
    settings: SharedSettings<Prefs>,
    spool: Option<Spool>,
    title: String,
    path: Option<PathBuf>,
}

impl WordModule {
    /// Create a blank Word document tab using [`WordConfig::default`].
    pub fn new_blank(ctx: &egui::Context) -> Self {
        Self::new_blank_with_config(ctx, WordConfig::default())
    }

    /// Create a blank Word document tab with explicit [`WordConfig`].
    pub fn new_blank_with_config(ctx: &egui::Context, config: WordConfig) -> Self {
        Self::build_module(ctx, config, true)
    }

    /// Open a Word document from `path` (`.docx`, `.doc`, `.rtf`, `.md`, `.odt`, ...).
    pub fn open(ctx: &egui::Context, path: &Path) -> Result<Self, String> {
        Self::open_with_config(ctx, path, WordConfig::default())
    }

    /// Open a Word document from `path` with explicit [`WordConfig`].
    pub fn open_with_config(
        ctx: &egui::Context,
        path: &Path,
        config: WordConfig,
    ) -> Result<Self, String> {
        let ext = path
            .extension()
            .and_then(std::ffi::OsStr::to_str)
            .map(|s| s.to_ascii_lowercase())
            .unwrap_or_default();
        if !matches!(
            ext.as_str(),
            "docx"
                | "doc"
                | "dotx"
                | "dotm"
                | "dot"
                | "rtf"
                | "md"
                | "odt"
                | "txt"
                | "html"
                | "htm"
        ) {
            return Err(format!(
                "Định dạng tệp không được hỗ trợ: {}",
                path.display()
            ));
        }
        let mut module = Self::build_module(ctx, config, false);
        let path_text = path
            .to_str()
            .ok_or_else(|| "Đường dẫn tệp không phải UTF-8 hợp lệ".to_string())?;
        module.app.open_file(path_text, None)?;
        module.sync_metadata();
        if module.path.is_none() {
            module.path = Some(path.to_path_buf());
        }
        if module.title.is_empty() {
            module.title = path
                .file_stem()
                .map(|s| s.to_string_lossy().into_owned())
                .unwrap_or_else(|| "Document".to_string());
        }
        Ok(module)
    }

    fn build_module(ctx: &egui::Context, config: WordConfig, apply_normal_blank: bool) -> Self {
        let data_dir = resolve_data_dir(&config);
        if let Some(dir) = data_dir.as_deref() {
            load_user_fonts_once(&dir.join("fonts"));
        }

        let settings = open_shared_settings(data_dir.as_deref());
        let initial_pref = config
            .language
            .as_deref()
            .map(ToOwned::to_owned)
            .unwrap_or_else(|| settings.lock().get().language.clone());
        let lang = Lang::from_pref(&initial_pref);
        i18n::apply_language(lang);

        let wake_ctx = ctx.clone();
        let (file_service, panels) =
            FileService::new(Wake::new(move || wake_ctx.request_repaint()));
        let host = Arc::new(
            Host::builder(wordcraft_ui_egui::APP)
                .i18n(i18n::catalogs())
                .files(Arc::new(file_service))
                .settings(Arc::new(settings.clone()))
                .lang(lang.craft_lang())
                .build(),
        );

        let mut session = Session::new(wordcraft_doc::Document::new());
        session.system_region = i18n::system_region();
        if let Some(dir) = data_dir.as_deref() {
            session.normal_store = Some(wordcraft_engine::normal_template::FileStore::in_dir(dir));
            let dict_path = dir.join(Session::USER_DICT_FILE);
            session.default_user_dict_path = Some(dict_path.clone());
            session.user_dict_path = Some(dict_path.clone());
            if dict_path.exists() {
                let _ = wordcraft_engine::custom_dict::load_custom_dictionary_replacing(&dict_path);
            }
        } else {
            session.normal_store = Some(wordcraft_engine::normal_template::MemoryStore::new());
        }

        let spool = Spool::new(host.jobs_shared().clone());
        let services = Services {
            print: Some(spool.clone()),
            templates_dir: data_dir.as_deref().map(|d| d.join("Templates")),
            ..Services::default()
        };

        let mut app = WordApp::new(session, services)
            .with_host(host)
            .with_settings(settings.clone())
            .embedded();

        // Hide upstream community link in embedded NexOffice tabs (offline-first, no ArtCraft branding).
        app.ui.show_discord = false;

        if let Some(explicit_lang) = config.language.as_deref() {
            let _ = app.set_language(explicit_lang);
        }

        if apply_normal_blank {
            let doc = app.session.normal_document();
            app.replace_startup_document(doc);
        }

        if let Some(dir) = data_dir.as_deref() {
            let recovery_root = config
                .recovery_dir
                .clone()
                .unwrap_or_else(|| dir.join("recovery"));
            let recovery_ctx = ctx.clone();
            let _ = app.session.enable_recovery(
                recovery_root,
                Arc::new(move || recovery_ctx.request_repaint()),
            );
        }

        let mut module = Self {
            app,
            panels,
            settings,
            spool: Some(spool),
            title: "Document1".to_string(),
            path: None,
        };
        module.sync_metadata();
        module
    }

    /// Update this tab's interface language preference (`"auto"`, `"en"`, `"vi"`, ...).
    pub fn set_language(&mut self, pref: &str) -> Result<&'static str, String> {
        let resolved = self.app.set_language(pref)?;
        self.sync_metadata();
        Ok(resolved)
    }

    /// Configured UI language preference (`"auto"`, `"en"`, `"vi"`, ...).
    pub fn language(&self) -> &str {
        self.app.language()
    }

    /// Effective resolved UI language code (`"en"`, `"vi"`, ...).
    pub fn effective_language(&self) -> &'static str {
        self.app.effective_language()
    }

    /// Trigger Save As on the active document.
    pub fn save_as(&mut self) -> SaveOutcome {
        let result = self.app.save_as_active();
        self.settle_save_outcome(result)
    }

    /// Pump pending native file panels with an optional parent OS window handle.
    pub fn pump_file_panels_with_parent(&mut self, parent: Option<&eframe::Frame>) {
        self.panels.pump_with(self.app.dialog_host_mut(), parent);
    }

    /// Build a `SystemClipboard` configured with WordCraft's bounded PNG decoder for host
    /// `craft::ui::InstallSpec` wiring.
    #[cfg(not(target_arch = "wasm32"))]
    pub fn system_clipboard() -> craft::platform::clipboard::Clipboard {
        WordApp::system_clipboard()
    }

    /// Immutable access to the underlying [`WordApp`].
    pub fn app(&self) -> &WordApp {
        &self.app
    }

    /// Mutable access to the underlying [`WordApp`].
    pub fn app_mut(&mut self) -> &mut WordApp {
        &mut self.app
    }

    fn settle_save_outcome(&mut self, result: Result<bool, String>) -> SaveOutcome {
        self.sync_metadata();
        match result {
            Ok(true) => SaveOutcome::Saved,
            Ok(false) => SaveOutcome::Pending,
            Err(reason) => SaveOutcome::Failed(reason),
        }
    }

    fn sync_metadata(&mut self) {
        let current = self.app.current_title();
        if !current.is_empty() {
            self.title = current;
        }
        if let Some(path) = self.app.current_path() {
            self.path = Some(path);
        }
    }
}

impl Drop for WordModule {
    fn drop(&mut self) {
        self.app.session.finish_recovery();
        if let Some(spool) = self.spool.take() {
            spool.shutdown();
        }
        let _ = self.settings.lock().flush();
    }
}

impl NexDocumentModule for WordModule {
    fn kind(&self) -> ModuleKind {
        ModuleKind::Word
    }

    fn raw_input_hook(&mut self, ctx: &egui::Context, _raw: &mut egui::RawInput) {
        craft::ui::shell::embed::before_input(ctx, |out| self.app.frame_input(out));
    }

    fn logic(&mut self, ctx: &egui::Context) {
        nexoffice_host::with_parent_frame(|frame| {
            self.pump_file_panels_with_parent(frame);
        });
        self.app.logic(ctx);
        self.sync_metadata();
    }

    fn ui(&mut self, ui: &mut egui::Ui) {
        self.app.ui(ui);
        self.sync_metadata();
    }

    fn title(&self) -> &str {
        &self.title
    }

    fn file_path(&self) -> Option<&Path> {
        self.path.as_deref()
    }

    fn is_dirty(&self) -> bool {
        self.app.is_dirty()
    }

    fn save(&mut self, _ctx: &egui::Context) -> SaveOutcome {
        let result = self.app.save_active();
        self.settle_save_outcome(result)
    }

    fn save_as(&mut self, _ctx: &egui::Context) -> SaveOutcome {
        WordModule::save_as(self)
    }

    fn export_pdf(&mut self, _ctx: &egui::Context, path: &std::path::Path) -> SaveOutcome {
        match self.app.run(
            "file.exportPdf",
            wordcraft_ui_egui::serde_json::json!({"path": path}),
        ) {
            Ok(_) => SaveOutcome::Saved,
            Err(e) => SaveOutcome::Failed(e),
        }
    }

    fn document_text_hint(&self) -> Option<String> {
        let text = ole_text::plain_text_with_ole(&self.app.session.doc);
        if text.is_empty() {
            None
        } else {
            Some(text.chars().take(8000).collect())
        }
    }

    fn document_full_text(&self) -> Option<String> {
        let text = ole_text::plain_text_with_ole(&self.app.session.doc);
        (!text.is_empty()).then_some(text)
    }

    fn replace_text(&mut self, find: &str, with: &str) -> Result<(), String> {
        use wordcraft_ui_egui::serde_json::{json, to_value};
        let mut params = json!({
            "text": find, "matchCase": true, "wholeWord": false,
            "regex": false, "wildcards": false, "special": false,
        });
        let count = self.app.run("edit.find", params.clone())?["count"].as_u64();
        if count != Some(1) {
            return Err("Đoạn cần sửa không còn khớp đúng một chỗ".to_string());
        }
        let segments = split_math_segments(with);
        if segments
            .iter()
            .any(|s| matches!(s, MathSegment::Latex { .. }))
        {
            let caret = to_value(self.app.session.sel.ordered().0).map_err(|e| e.to_string())?;
            self.app.run("caret.set", json!({"pos": caret}))?;
            self.app.run("edit.findNext", params)?;
            let (start, end) = self.app.session.sel.ordered();
            if start == end {
                return Err("Không chọn được đoạn cần sửa".to_string());
            }
            return self.insert_rich_segments(&segments);
        }
        params["with"] = json!(with);
        let replaced = self.app.run("edit.replaceAll", params)?["replaced"].as_u64();
        match replaced {
            Some(1) => Ok(()),
            Some(0) | None => Err("Không thay được đoạn này".to_string()),
            // Khớp thêm ở đầu trang, chân trang…: trả lại như cũ.
            Some(_) => {
                self.app.run("edit.undo", json!({}))?;
                Err("Đoạn này còn xuất hiện ở đầu/chân trang hoặc chú thích".to_string())
            }
        }
    }

    fn insert_text(&mut self, anchor: &str, before: bool, text: &str) -> Result<(), String> {
        use wordcraft_ui_egui::serde_json::{json, to_value};
        let params = json!({
            "text": anchor, "matchCase": true, "wholeWord": false,
            "regex": false, "wildcards": false, "special": false,
        });
        let count = self.app.run("edit.find", params.clone())?["count"].as_u64();
        if count != Some(1) {
            return Err("Mốc chèn không còn khớp đúng một chỗ".to_string());
        }
        // Bỏ vùng đang chọn trước, để không nhầm nó là mốc vừa tìm.
        let caret = to_value(self.app.session.sel.ordered().0).map_err(|e| e.to_string())?;
        self.app.run("caret.set", json!({"pos": caret}))?;
        self.app.run("edit.findNext", params)?;
        let (start, end) = self.app.session.sel.ordered();
        if start == end {
            return Err("Không đặt được con trỏ vào mốc chèn".to_string());
        }
        let pos = to_value(if before { start } else { end }).map_err(|e| e.to_string())?;
        self.app.run("caret.set", json!({"pos": pos}))?;
        let segments = split_math_segments(text);
        self.insert_rich_segments(&segments)
    }

    fn insert_rich_segments(&mut self, segments: &[MathSegment<'_>]) -> Result<(), String> {
        use wordcraft_ui_egui::serde_json::json;
        for seg in segments {
            match seg {
                MathSegment::Text(s) if !s.is_empty() => {
                    self.app.run(
                        "text.insert",
                        json!({"text": *s, "paragraphs": true, "raw": true}),
                    )?;
                }
                MathSegment::Latex { tex, display, raw } => {
                    if self
                        .app
                        .run(
                            "insert.equation",
                            json!({"latex": *tex, "display": *display, "edit": false}),
                        )
                        .is_err()
                    {
                        self.app.run(
                            "text.insert",
                            json!({"text": *raw, "paragraphs": false, "raw": true}),
                        )?;
                    }
                }
                MathSegment::Text(_) => {}
            }
        }
        Ok(())
    }

    fn document_outline(&self) -> String {
        let doc = &self.app.session.doc;
        let mut lines = Vec::new();
        for (idx, block) in doc.body.iter().enumerate() {
            let Some(para) = block.as_para() else {
                continue;
            };
            let text = para.plain_text();
            let text = text.trim();
            if text.is_empty() {
                continue;
            }
            let preview: String = text.chars().take(100).collect();
            lines.push(format!("P{idx}: {preview}"));
            if lines.len() >= 60 {
                break;
            }
        }
        lines.join("\n")
    }

    fn search_active(&self, query: &str) -> String {
        let needle: Vec<char> = query.trim().to_lowercase().chars().collect();
        if needle.is_empty() {
            return String::new();
        }
        let doc = &self.app.session.doc;
        let mut hits = Vec::new();
        let mut total = 0usize;
        for (idx, block) in doc.body.iter().enumerate() {
            let Some(para) = block.as_para() else {
                continue;
            };
            let text = para.plain_text();
            let lower: Vec<char> = text.chars().flat_map(|c| c.to_lowercase()).collect();
            let Some(pos) = lower
                .windows(needle.len())
                .position(|w| w == needle.as_slice())
            else {
                continue;
            };
            let start = pos.saturating_sub(60);
            let excerpt: String = text
                .chars()
                .skip(start)
                .take(200)
                .collect::<String>()
                .replace(['\n', '\r', '\t'], " ");
            let line = format!("P{idx}: {excerpt}");
            total += line.chars().count();
            hits.push(line);
            if hits.len() >= 20 || total >= 8000 {
                break;
            }
        }
        hits.join("\n")
    }

    fn save_pending(&self) -> bool {
        self.app.is_picking_file()
    }

    fn needs_background_logic(&self) -> bool {
        true
    }

    fn accepts_dropped_files(&self) -> bool {
        false
    }

    fn set_language(&mut self, pref: &str) {
        let _ = WordModule::set_language(self, pref);
    }

    fn set_theme(&mut self, pref: &str, _dark: bool) {
        let value = match pref {
            "light" | "dark" | "system" => pref,
            _ => "system",
        };
        let _ = self.app.run(
            "ui.theme",
            wordcraft_ui_egui::serde_json::json!({ "value": value }),
        );
    }
}

#[cfg(test)]
mod tests {
    use std::sync::atomic::{AtomicU64, Ordering};

    use nexoffice_host::CloseDecision;

    use super::*;

    struct TestDir(PathBuf);

    impl TestDir {
        fn new(prefix: &str) -> Self {
            static COUNTER: AtomicU64 = AtomicU64::new(0);
            let id = COUNTER.fetch_add(1, Ordering::Relaxed);
            let dir = std::env::temp_dir().join(format!(
                "nexoffice-word-test-{prefix}-{}-{id}",
                std::process::id()
            ));
            let _ = std::fs::remove_dir_all(&dir);
            let _ = std::fs::create_dir_all(&dir);
            Self(dir)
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
        let fonts = wordcraft_ui_egui::ui_fonts(Lang::EN);
        let _ = craft::ui::shell::embed::install(&ctx, spec, &fonts);
        ctx
    }

    fn synthetic_doc_with_text(text: &str) -> wordcraft_doc::Document {
        let mut session = Session::new(wordcraft_doc::Document::new());
        let ok = session.run(
            "text.insert",
            &wordcraft_ui_egui::serde_json::json!({ "text": text }),
        );
        assert!(ok.is_ok(), "failed to insert synthetic text: {ok:?}");
        session.doc
    }

    fn write_fixture(path: &Path, doc: &wordcraft_doc::Document) {
        let saved = wordcraft_engine::io::save_path(path, doc);
        assert!(
            saved.is_ok(),
            "failed to save fixture {}: {saved:?}",
            path.display()
        );
    }

    fn step_tab_frame(
        ctx: &egui::Context,
        active: &mut WordModule,
        others: &mut [&mut WordModule],
        tab_id: u64,
    ) {
        let mut raw = egui::RawInput::default();
        active.raw_input_hook(ctx, &mut raw);
        active.logic(ctx);
        for other in others {
            other.logic(ctx);
        }
        let mut out = ctx.run_ui(raw, |ui| {
            ui.push_id(tab_id, |ui| active.ui(ui));
        });
        out.textures_delta.clear();
    }

    #[test]
    fn new_blank_starts_clean_and_untitled() {
        let ctx = installed_test_ctx();
        let mut module = WordModule::new_blank(&ctx);
        assert!(!module.is_dirty());
        assert!(module.file_path().is_none());
        assert!(!module.title().is_empty());
        assert!(!module.save_pending());
        assert_eq!(module.request_close(), CloseDecision::Allow);

        // Saving an untitled clean document triggers Save As and stays Pending.
        assert!(matches!(module.save(&ctx), SaveOutcome::Pending));
        assert!(module.save_pending());
    }

    #[test]
    fn open_supports_markdown_rtf_docx_and_odt_fixtures() {
        let dir = TestDir::new("formats");
        let ctx = installed_test_ctx();

        let md_path = dir.path().join("sample.md");
        assert!(std::fs::write(&md_path, "# NexOffice Heading\n\nMarkdown body text.\n").is_ok());

        let rtf_path = dir.path().join("sample.rtf");
        assert!(std::fs::write(&rtf_path, "{\\rtf1\\ansi{\\pard RTF fixture text.\\par}}").is_ok());

        let docx_path = dir.path().join("sample.docx");
        write_fixture(&docx_path, &synthetic_doc_with_text("DOCX fixture text"));

        let odt_path = dir.path().join("sample.odt");
        write_fixture(&odt_path, &synthetic_doc_with_text("ODT fixture text"));

        for (path, expected_fragment) in [
            (&md_path, "NexOffice Heading"),
            (&rtf_path, "RTF fixture text."),
            (&docx_path, "DOCX fixture text"),
            (&odt_path, "ODT fixture text"),
        ] {
            let opened = WordModule::open(&ctx, path);
            assert!(
                opened.is_ok(),
                "expected {} to open, got: {:?}",
                path.display(),
                opened.err()
            );
            if let Ok(module) = opened {
                assert_eq!(module.file_path(), Some(path.as_path()));
                assert!(!module.is_dirty());
                let body = module
                    .app()
                    .session
                    .doc
                    .plain_text(wordcraft_doc::StoryRef::Body);
                assert!(
                    body.contains(expected_fragment),
                    "body for {} was {:?}",
                    path.display(),
                    body
                );
            }
        }

        // Saving an already-pathed dirty .docx writes directly and clears dirty.
        if let Ok(mut module) = WordModule::open(&ctx, &docx_path) {
            let edit = module.app_mut().run(
                "text.insert",
                wordcraft_ui_egui::serde_json::json!({ "text": " Edited" }),
            );
            assert!(edit.is_ok(), "edit failed: {edit:?}");
            assert!(module.is_dirty());
            assert_eq!(module.save(&ctx), SaveOutcome::Saved);
            assert!(!module.is_dirty());
        }
    }

    #[test]
    fn open_invalid_and_missing_files_return_clear_errors() {
        let dir = TestDir::new("invalid");
        let ctx = installed_test_ctx();

        let missing = dir.path().join("missing.docx");
        let missing_err = WordModule::open(&ctx, &missing);
        assert!(missing_err.is_err());
        assert!(!missing_err.err().unwrap_or_default().trim().is_empty());

        for name in [
            "corrupt.docx",
            "corrupt.doc",
            "corrupt.odt",
            "unsupported.xyz",
        ] {
            let path = dir.path().join(name);
            assert!(std::fs::write(&path, b"not a valid document payload").is_ok());
            let err = WordModule::open(&ctx, &path);
            assert!(err.is_err(), "expected error opening {name}");
            let msg = err.err().unwrap_or_default();
            assert!(!msg.trim().is_empty(), "empty error message for {name}");
        }
    }

    #[test]
    fn language_configuration_and_dynamic_switch() {
        let ctx = installed_test_ctx();
        let mut module =
            WordModule::new_blank_with_config(&ctx, WordConfig::default().with_language("vi"));
        assert_eq!(module.language(), "vi");
        assert!(!module.effective_language().is_empty());

        let switched_en = module.set_language("en");
        assert_eq!(switched_en.as_deref(), Ok("en"));
        assert_eq!(module.language(), "en");

        let switched_auto = module.set_language(i18n::AUTO);
        assert!(switched_auto.is_ok());
        assert_eq!(module.language(), "auto");

        let bad = module.set_language("not-a-valid-lang");
        assert!(bad.is_err());
        assert_eq!(module.language(), "auto");
    }

    #[test]
    fn settings_and_recovery_wire_with_explicit_data_dir() {
        let dir = TestDir::new("persist");
        let ctx = installed_test_ctx();
        let config = WordConfig::default()
            .with_data_dir(dir.path())
            .with_language("vi");
        {
            let mut module = WordModule::new_blank_with_config(&ctx, config);
            let _ = module.app_mut().run(
                "text.insert",
                wordcraft_ui_egui::serde_json::json!({ "text": "Saved pref check" }),
            );
            module.logic(&ctx);
            assert!(module.app().session.normal_store.is_some());
            assert!(module.app().session.default_user_dict_path.is_some());
        }
        assert!(dir.path().join("recovery").is_dir());
    }

    #[test]
    fn multi_tab_word_modules_share_single_egui_context_cleanly() {
        let dir = TestDir::new("multitab");
        let ctx = installed_test_ctx();

        let md_path = dir.path().join("second.md");
        assert!(std::fs::write(&md_path, "Second tab document").is_ok());

        let mut tab_a =
            WordModule::new_blank_with_config(&ctx, WordConfig::default().with_language("en"));
        let edit_a = tab_a.app_mut().run(
            "text.insert",
            wordcraft_ui_egui::serde_json::json!({ "text": "Tab A text" }),
        );
        assert!(edit_a.is_ok());

        let opened_b =
            WordModule::open_with_config(&ctx, &md_path, WordConfig::default().with_language("vi"));
        assert!(
            opened_b.is_ok(),
            "failed to open tab_b: {:?}",
            opened_b.err()
        );
        if let Ok(mut tab_b) = opened_b {
            step_tab_frame(&ctx, &mut tab_a, &mut [&mut tab_b], 1);
            step_tab_frame(&ctx, &mut tab_b, &mut [&mut tab_a], 2);
            step_tab_frame(&ctx, &mut tab_a, &mut [&mut tab_b], 1);

            assert_eq!(tab_a.language(), "en");
            assert_eq!(tab_b.language(), "vi");
            assert!(tab_a.file_path().is_none());
            assert_eq!(tab_b.file_path(), Some(md_path.as_path()));
            assert!(tab_a.is_dirty());
            assert!(!tab_b.is_dirty());
        }
    }

    #[test]
    fn split_math_segments_handles_inline_display_and_plain() {
        assert_eq!(
            split_math_segments("Câu 1: $\\frac{a}{b}$ và $$x^2 = 1$$ xong."),
            vec![
                MathSegment::Text("Câu 1: "),
                MathSegment::Latex {
                    tex: "\\frac{a}{b}",
                    display: false,
                    raw: "$\\frac{a}{b}$",
                },
                MathSegment::Text(" và "),
                MathSegment::Latex {
                    tex: "x^2 = 1",
                    display: true,
                    raw: "$$x^2 = 1$$",
                },
                MathSegment::Text(" xong."),
            ]
        );
        assert_eq!(
            split_math_segments("Chưa đóng $x+1"),
            vec![MathSegment::Text("Chưa đóng $x+1")]
        );
        assert_eq!(
            split_math_segments("Giá 100$"),
            vec![MathSegment::Text("Giá 100$")]
        );
    }
}

#[derive(Debug, PartialEq, Eq)]
enum MathSegment<'a> {
    Text(&'a str),
    Latex {
        tex: &'a str,
        display: bool,
        raw: &'a str,
    },
}

/// Tách văn bản thành đoạn chữ thường và công thức LaTeX (`$...$` cùng dòng, `$$...$$` riêng dòng).
fn split_math_segments(input: &str) -> Vec<MathSegment<'_>> {
    let mut out = Vec::new();
    let mut rest_start = 0;
    let mut i = 0;
    let bytes = input.as_bytes();
    while i < bytes.len() {
        if bytes[i] != b'$' {
            i += 1;
            continue;
        }
        let is_display = i + 1 < bytes.len() && bytes[i + 1] == b'$';
        let delim_len = if is_display { 2 } else { 1 };
        let content_start = i + delim_len;
        let close = if is_display {
            input[content_start..].find("$$")
        } else {
            input[content_start..].find('$')
        };
        if let Some(rel_end) = close {
            let content_end = content_start + rel_end;
            let raw_tex = &input[content_start..content_end];
            let tex = raw_tex.trim();
            let valid = !tex.is_empty() && (is_display || !raw_tex.contains('\n'));
            if valid {
                if i > rest_start {
                    out.push(MathSegment::Text(&input[rest_start..i]));
                }
                let raw_end = content_end + delim_len;
                out.push(MathSegment::Latex {
                    tex,
                    display: is_display,
                    raw: &input[i..raw_end],
                });
                i = raw_end;
                rest_start = i;
                continue;
            }
        }
        i += delim_len;
    }
    if rest_start < input.len() {
        out.push(MathSegment::Text(&input[rest_start..]));
    }
    out
}
