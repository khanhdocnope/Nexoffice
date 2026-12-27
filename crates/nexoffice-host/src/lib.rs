//! Khung Host Shell Mức C cho NexOffice (P4).
//! Không sử dụng unwrap/expect/panic trong mã non-test (Luật 13).

pub mod persistence;

use std::cell::Cell;
use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::ptr::NonNull;

pub use home_view::ThumbnailProviderFn;
pub use persistence::{
    HomeStart, HomeViewPref, HostLanguage, HostSettings, HostTheme, HostUiFont, HostUiScale,
    ModuleThemePref, SessionSnapshot, default_data_dir,
};
pub use settings_modal::ShellIntegration;

/// Re-export `eframe::Frame` so module adapters (e.g. Sheet) can name the parent frame type
/// without adding `eframe` to their own `Cargo.toml` / `Cargo.lock`.
pub type HostFrame = eframe::Frame;

thread_local! {
    static CURRENT_FRAME: Cell<Option<NonNull<eframe::Frame>>> = const { Cell::new(None) };
}

struct FrameGuard(Option<NonNull<eframe::Frame>>);

impl Drop for FrameGuard {
    fn drop(&mut self) {
        CURRENT_FRAME.with(|cell| cell.set(self.0));
    }
}

/// Chạy `f` trong phạm vi có tay cầm `&eframe::Frame` của cửa sổ chính.
/// Cho phép các hộp thoại hệ điều hành (`rfd::FileDialog::set_parent`, `FilePanels::pump_with`)
/// gắn cửa sổ cha mà không cần giữ con trỏ vượt quá vòng đời frame hay thêm phụ thuộc vào `Cargo.lock`.
pub fn scope_parent_frame<R>(frame: Option<&eframe::Frame>, f: impl FnOnce() -> R) -> R {
    let next = frame.map(NonNull::from);
    let prev = CURRENT_FRAME.with(|cell| cell.replace(next));
    let _guard = FrameGuard(prev);
    f()
}

/// Đọc `&eframe::Frame` hiện tại trên stack (khi đang ở trong lượt gọi từ `eframe::App`).
pub fn with_parent_frame<R>(f: impl FnOnce(Option<&eframe::Frame>) -> R) -> R {
    CURRENT_FRAME.with(|cell| {
        let ptr = cell.get();
        // SAFETY: `CURRENT_FRAME` chỉ được đặt bởi `scope_parent_frame` từ một `&eframe::Frame`
        // đang sống trên stack và luôn được `FrameGuard::drop` khôi phục khi thoát scope.
        // Bên trong `f` chỉ tạo tham chiếu bất biến `&eframe::Frame`, không bao giờ tạo `&mut`.
        #[allow(unsafe_code)]
        let frame_ref = ptr.map(|p| unsafe { p.as_ref() });
        f(frame_ref)
    })
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum ModuleKind {
    Sheet,
    Deck,
    Word,
    Pdf,
}

impl ModuleKind {
    pub fn new_label(self) -> &'static str {
        self.new_label_for("vi")
    }

    pub fn new_label_for(self, lang: &str) -> &'static str {
        if lang == "en" {
            match self {
                Self::Sheet => "New Spreadsheet (.xlsx)",
                Self::Deck => "New Presentation (.pptx)",
                Self::Word => "New Document (.docx)",
                Self::Pdf => "New PDF Document (.pdf)",
            }
        } else {
            match self {
                Self::Sheet => "Bảng tính mới (.xlsx)",
                Self::Deck => "Trình chiếu mới (.pptx)",
                Self::Word => "Văn bản mới (.docx)",
                Self::Pdf => "Tài liệu PDF mới (.pdf)",
            }
        }
    }
}

mod command_palette;
mod fonts;
mod home_view;
mod modals;
mod motion;
mod settings_modal;
mod tab_strip;
mod theme;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct TabId(pub u64);

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CloseDecision {
    Allow,
    HoldForPrompt,
}

/// Hàm mở một tệp thành module (do app đăng ký cho từng `ModuleKind`).
/// Tham số cuối là thư mục recovery riêng của tab do host cấp (`None` khi host không có
/// `data_dir`, module tự dùng mặc định của mình).
pub type OpenerFn =
    Box<dyn Fn(&egui::Context, &Path, Option<&Path>) -> Result<Box<dyn NexDocumentModule>, String>>;

/// Hàm tạo tài liệu trống mới (do app đăng ký cho từng `ModuleKind`); tham số cuối như [`OpenerFn`].
pub type BlankCreatorFn =
    Box<dyn Fn(&egui::Context, Option<&Path>) -> Result<Box<dyn NexDocumentModule>, String>>;

/// Kết quả một lần lưu. `Pending`: đang chờ hộp thoại (Save As) của module; host theo dõi `save_pending`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum SaveOutcome {
    Saved,
    Pending,
    Failed(String),
}

/// Hộp thoại chọn tệp do app cung cấp (host không phụ thuộc `rfd`).
pub type PickerFn = Box<dyn Fn() -> Option<PathBuf>>;

/// Hộp thoại chọn tệp có truyền `&eframe::Frame` làm cửa sổ cha.
pub type PickerWithFrameFn = Box<dyn Fn(Option<&eframe::Frame>) -> Option<PathBuf>>;

/// Hộp thoại chọn thư mục có truyền `&eframe::Frame` làm cửa sổ cha.
pub type FolderPickerWithFrameFn = Box<dyn Fn(Option<&eframe::Frame>) -> Option<PathBuf>>;

/// Hành động cài mô hình OCR (do người dùng bấm xác nhận rõ ràng).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum OcrInstallAction {
    DownloadOnline,
    InstallLocalDir,
}

/// Callback cài mô hình OCR do tầng app (`nexoffice`) đăng ký.
pub type OcrInstallerFn =
    Box<dyn Fn(OcrInstallAction, Option<&eframe::Frame>) -> Result<String, String>>;

/// Callback tải mô hình OCR trực tuyến trên luồng nền (không treo giao diện).
pub type OcrDownloadFn = std::sync::Arc<dyn Fn() -> Result<String, String> + Send + Sync>;

/// Trait chuẩn để mỗi module (sheet, deck, word, pdf) gắn vào một egui::Context duy nhất.
pub trait NexDocumentModule {
    fn kind(&self) -> ModuleKind;
    fn title(&self) -> &str;
    fn is_dirty(&self) -> bool;
    fn file_path(&self) -> Option<&Path>;
    fn logic(&mut self, ctx: &egui::Context);
    fn ui(&mut self, ui: &mut egui::Ui);
    /// Lưu tài liệu vào tệp hiện tại. Mặc định: module chưa hỗ trợ.
    fn save(&mut self, _ctx: &egui::Context) -> SaveOutcome {
        SaveOutcome::Failed("Module này chưa hỗ trợ lưu từ host".to_string())
    }
    /// Lưu tài liệu sang tệp mới (Lưu thành...).
    /// Mặc định: nếu tài liệu chưa có đường dẫn thì chuyển sang `save`, ngược lại báo chưa hỗ trợ.
    fn save_as(&mut self, ctx: &egui::Context) -> SaveOutcome {
        if self.file_path().is_none() {
            self.save(ctx)
        } else {
            SaveOutcome::Failed("Module này chưa hỗ trợ Lưu thành...".to_string())
        }
    }
    /// Module còn hộp thoại chọn tệp (Save As) đang mở hay chưa trả lời.
    fn save_pending(&self) -> bool {
        false
    }
    /// Tab không hiển thị có cần chạy `logic` ở mỗi khung hình hay không.
    /// Mặc định `true` để tương thích với các module cần xử lý nền (như PdfCraft mở tệp async).
    fn needs_background_logic(&self) -> bool {
        true
    }
    /// Module đang hiển thị có tự nhận tệp kéo-thả vào vùng tài liệu hay không (ví dụ chèn ảnh/trang).
    /// Mặc định `false`: host lấy `raw.dropped_files` để mở thành tab mới.
    fn accepts_dropped_files(&self) -> bool {
        false
    }
    /// Thông báo khung cửa sổ cha của host trong khung hình hiện tại (hoặc `None` ngoài frame).
    /// Module cũng có thể dùng `nexoffice_host::with_parent_frame` trong `logic`/`ui`/`save`.
    fn set_parent_frame(&mut self, _frame: Option<&eframe::Frame>) {}
    /// Chuyển tiếp `raw_input_hook` của eframe tới module đang hiển thị.
    fn raw_input_hook(&mut self, _ctx: &egui::Context, _raw: &mut egui::RawInput) {}
    /// Cập nhật ngôn ngữ giao diện (`"auto"`, `"en"`, `"vi"`).
    fn set_language(&mut self, _pref: &str) {}
    /// Cập nhật chế độ màu Sáng/Tối (`pref`: `"system" | "light" | "dark"`, `dark`: màu đã phân giải).
    fn set_theme(&mut self, _pref: &str, _dark: bool) {}
    fn request_close(&mut self) -> CloseDecision {
        if self.is_dirty() {
            CloseDecision::HoldForPrompt
        } else {
            CloseDecision::Allow
        }
    }
}

pub struct TabEntry {
    pub id: TabId,
    pub module: Box<dyn NexDocumentModule>,
    /// Thư mục recovery riêng của tab (host cấp khi tạo tab qua opener/blank creator);
    /// `None` với tab tạo trực tiếp bằng `open_tab` (test/preview).
    pub recovery_dir: Option<PathBuf>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum CloseAnswer {
    Save,
    DontSave,
    Cancel,
}

/// Tạo tiêu đề cửa sổ chính theo tab đang hiển thị: `Tên — NexOffice` (có `*` khi chưa lưu).
pub fn format_window_title(active: Option<(&str, bool)>) -> String {
    match active {
        None => "NexOffice".to_string(),
        Some((title, dirty)) => {
            let clean = title.trim();
            let name = if clean.is_empty() {
                "Chưa đặt tên"
            } else {
                clean
            };
            if dirty {
                format!("*{name} — NexOffice")
            } else {
                format!("{name} — NexOffice")
            }
        }
    }
}

pub struct NexHostState {
    next_id: u64,
    tabs: Vec<TabEntry>,
    active_index: usize,
    pending_close: Option<TabId>,
    /// Tab mà hộp "Lưu thay đổi?" đã phát âm thanh thông báo rồi (phát 1 lần khi prompt hiện lên).
    close_prompt_sound_for: Option<TabId>,
    openers: HashMap<ModuleKind, OpenerFn>,
    blank_creators: HashMap<ModuleKind, BlankCreatorFn>,
    picker: Option<PickerWithFrameFn>,
    folder_picker: Option<FolderPickerWithFrameFn>,
    notice: Option<String>,
    /// Đang hiển thị màn hình Home Hub (ngay cả khi đã có tab mở).
    home_active: bool,
    home: home_view::HomeState,
    /// Tab đang chờ Save As xong để đóng, và số khung hình liên tiếp không còn hộp thoại.
    saving: Option<TabId>,
    saving_idle: u8,
    /// Tab đang chờ Save As xong (không đóng) để cập nhật danh sách gần đây và phiên làm việc.
    pending_save_recent: Option<TabId>,
    /// Đang hỏi lưu lần lượt các tab dirty để thoát app.
    quit_pending: bool,
    quit_allowed: bool,
    /// Tệp kéo-thả lấy khỏi `RawInput` để host mở thành tab mới.
    pending_drops: Vec<PathBuf>,
    /// Vùng hình chữ nhật của thanh tab trên cùng (dùng để định tuyến kéo-thả).
    tab_bar_rect: Option<egui::Rect>,
    /// Thư mục lưu tệp gần đây & phiên làm việc (`None` trong test mặc định).
    data_dir: Option<PathBuf>,
    recent_files: Vec<PathBuf>,
    /// Danh sách tệp được ghim lên đầu Trang chủ (`pinned_files.txt`).
    pinned_files: Vec<PathBuf>,
    /// Ngăn xếp LIFO các tab vừa đóng có đường dẫn tệp (tối đa 10) phục vụ `Ctrl+Shift+T`.
    closed_tabs: Vec<PathBuf>,
    /// Trạng thái Command Palette (`Ctrl+K` / `Ctrl+P`).
    command_palette: command_palette::CommandPaletteState,
    /// Tab đang được kéo để đổi thứ tự trên thanh tab.
    dragging_tab: Option<TabId>,
    suppress_session_save: bool,
    /// Tiêu đề cửa sổ đã gửi lần cuối để tránh gửi `ViewportCommand::Title` lặp mỗi khung hình.
    last_window_title: Option<String>,
    /// Cấu hình toàn cục của NexOffice (`settings.json`).
    settings: HostSettings,
    /// Theo dõi theme đã áp lần gần nhất để tránh gửi lặp mỗi khung hình.
    applied_theme: Option<(HostTheme, ModuleThemePref, bool)>,
    /// Trạng thái cửa sổ Cài đặt chi tiết dạng nổi.
    settings_modal: settings_modal::SettingsModalState,
    /// Tích hợp menu Open with của Windows (tùy chọn, do tầng app cung cấp).
    shell_integration: Option<Box<dyn ShellIntegration>>,
    /// Callback cài đặt mô hình OCR (PDF) khi người dùng bấm đồng ý.
    ocr_installer: Option<OcrInstallerFn>,
    /// Callback tải mô hình OCR ở luồng nền.
    ocr_downloader: Option<OcrDownloadFn>,
    /// Kênh nhận kết quả tải mô hình OCR từ luồng nền.
    ocr_rx: Option<std::sync::mpsc::Receiver<Result<String, String>>>,
    /// Thư mục chứa mô hình OCR (dùng kiểm tra trạng thái đã tải và mở bằng Explorer).
    ocr_models_dir: Option<PathBuf>,
    ocr_modal_open: bool,
    /// Bật chế độ cửa sổ không viền OS (tự vẽ nút `— □ ×`, vùng kéo & đổi kích thước).
    frameless: bool,
    /// Hộp thoại thông báo khi tệp trong danh sách Gần đây đã bị xóa/đổi tên/di chuyển.
    missing_file_modal: Option<PathBuf>,
}

impl Default for NexHostState {
    fn default() -> Self {
        Self {
            next_id: 1,
            tabs: Vec::new(),
            active_index: 0,
            pending_close: None,
            close_prompt_sound_for: None,
            openers: HashMap::new(),
            blank_creators: HashMap::new(),
            picker: None,
            folder_picker: None,
            notice: None,
            home_active: true,
            home: home_view::HomeState::default(),
            saving: None,
            saving_idle: 0,
            pending_save_recent: None,
            quit_pending: false,
            quit_allowed: false,
            pending_drops: Vec::new(),
            tab_bar_rect: None,
            data_dir: None,
            recent_files: Vec::new(),
            pinned_files: Vec::new(),
            closed_tabs: Vec::new(),
            command_palette: command_palette::CommandPaletteState::default(),
            dragging_tab: None,
            suppress_session_save: false,
            last_window_title: None,
            settings: HostSettings::default(),
            applied_theme: None,
            settings_modal: settings_modal::SettingsModalState::default(),
            shell_integration: None,
            ocr_installer: None,
            ocr_downloader: None,
            ocr_rx: None,
            ocr_models_dir: None,
            ocr_modal_open: false,
            frameless: false,
            missing_file_modal: None,
        }
    }
}

impl NexHostState {
    pub fn set_frameless(&mut self, enabled: bool) {
        self.frameless = enabled;
    }
}

impl NexHostState {
    fn alloc_tab_id(&mut self) -> TabId {
        let id = TabId(self.next_id);
        self.next_id = self.next_id.saturating_add(1);
        id
    }

    pub fn open_tab(&mut self, module: Box<dyn NexDocumentModule>) -> TabId {
        let id = self.alloc_tab_id();
        self.open_tab_with_id(id, module, None)
    }

    fn open_tab_with_id(
        &mut self,
        id: TabId,
        mut module: Box<dyn NexDocumentModule>,
        recovery_dir: Option<PathBuf>,
    ) -> TabId {
        module.set_language(self.settings.language.as_pref());
        if let Some((_, _, dark)) = self.applied_theme
            && let Some((pref, mod_dark)) = self.resolve_module_theme(dark)
        {
            module.set_theme(pref, mod_dark);
        }
        if let Some(path) = module.file_path() {
            persistence::record_recent_path(&mut self.recent_files, path);
        }
        self.tabs.push(TabEntry {
            id,
            module,
            recovery_dir,
        });
        self.active_index = self.tabs.len().saturating_sub(1);
        self.home_active = false;
        self.persist_recent_and_session();
        id
    }

    pub fn register_opener(&mut self, kind: ModuleKind, opener: OpenerFn) {
        self.openers.insert(kind, opener);
    }

    pub fn register_blank_creator(&mut self, kind: ModuleKind, creator: BlankCreatorFn) {
        self.blank_creators.insert(kind, creator);
    }

    pub fn has_blank_creator(&self, kind: ModuleKind) -> bool {
        self.blank_creators.contains_key(&kind)
    }

    /// Thư mục recovery riêng cho một tab sắp tạo (`<data_dir>/recovery/<kind>/tab-<id>`),
    /// tạo sẵn trên đĩa. `None` khi host không có `data_dir` hoặc tạo thư mục thất bại —
    /// module khi đó tự dùng thư mục mặc định của mình.
    fn prepare_recovery_dir(&self, kind: ModuleKind, id: TabId) -> Option<PathBuf> {
        let kind_slug = match kind {
            ModuleKind::Sheet => "sheet",
            ModuleKind::Deck => "deck",
            ModuleKind::Word => "word",
            ModuleKind::Pdf => "pdf",
        };
        let dir = self
            .data_dir
            .as_ref()?
            .join("recovery")
            .join(kind_slug)
            .join(format!("tab-{}", id.0));
        std::fs::create_dir_all(&dir).ok()?;
        Some(dir)
    }

    /// Tạo tài liệu trống mới theo `ModuleKind` đã đăng ký.
    pub fn new_blank(&mut self, ctx: &egui::Context, kind: ModuleKind) -> Result<TabId, String> {
        if !self.blank_creators.contains_key(&kind) {
            return Err(format!("Chưa hỗ trợ tạo mới cho module {kind:?}"));
        }
        let id = self.alloc_tab_id();
        let recovery_dir = self.prepare_recovery_dir(kind, id);
        let result = {
            let creator = self
                .blank_creators
                .get(&kind)
                .ok_or_else(|| format!("Chưa hỗ trợ tạo mới cho module {kind:?}"))?;
            creator(ctx, recovery_dir.as_deref())
        };
        let module = match result {
            Ok(module) => module,
            Err(err) => {
                if let Some(dir) = recovery_dir.as_ref() {
                    let _ = std::fs::remove_dir_all(dir);
                }
                return Err(err);
            }
        };
        Ok(self.open_tab_with_id(id, module, recovery_dir))
    }

    pub fn set_picker(&mut self, picker: PickerFn) {
        self.picker = Some(Box::new(move |_frame| picker()));
    }

    pub fn set_picker_with_frame(&mut self, picker: PickerWithFrameFn) {
        self.picker = Some(picker);
    }

    pub fn set_folder_picker_with_frame(&mut self, picker: FolderPickerWithFrameFn) {
        self.folder_picker = Some(picker);
    }

    pub fn set_home_active(&mut self, active: bool) {
        self.home_active = active || self.tabs.is_empty();
    }

    pub fn set_ocr_installer(&mut self, installer: OcrInstallerFn) {
        self.ocr_installer = Some(installer);
    }

    pub fn set_ocr_downloader(&mut self, downloader: OcrDownloadFn) {
        self.ocr_downloader = Some(downloader);
    }

    pub fn set_ocr_models_dir(&mut self, dir: Option<PathBuf>) {
        self.ocr_models_dir = dir;
        self.refresh_ocr_installed();
    }

    fn refresh_ocr_installed(&mut self) {
        self.settings_modal.ocr_installed = self.ocr_models_dir.as_ref().is_some_and(|dir| {
            dir.join("text-detection.onnx").is_file() && dir.join("text-recognition.onnx").is_file()
        });
    }

    fn poll_ocr_download(&mut self, ctx: &egui::Context) {
        let Some(rx) = self.ocr_rx.as_ref() else {
            return;
        };
        match rx.try_recv() {
            Ok(res) => {
                self.ocr_rx = None;
                let ok = res.is_ok();
                let msg = match &res {
                    Ok(m) | Err(m) => m.clone(),
                };
                self.notice = Some(msg);
                self.settings_modal.ocr_status = Some(res);
                if ok {
                    self.settings_modal.ocr_installed = true;
                    self.refresh_ocr_installed();
                }
                ctx.request_repaint();
            }
            Err(std::sync::mpsc::TryRecvError::Empty) => {
                ctx.request_repaint();
            }
            Err(std::sync::mpsc::TryRecvError::Disconnected) => {
                self.ocr_rx = None;
                let msg = if self.effective_language() == "en" {
                    "OCR download task ended unexpectedly.".to_string()
                } else {
                    "Tác vụ tải mô hình OCR đã kết thúc bất thường.".to_string()
                };
                self.notice = Some(msg.clone());
                self.settings_modal.ocr_status = Some(Err(msg));
            }
        }
    }

    fn trigger_ocr_action(
        &mut self,
        ctx: &egui::Context,
        action: OcrInstallAction,
        frame: Option<&eframe::Frame>,
    ) {
        if self.ocr_rx.is_some() {
            return;
        }
        if action == OcrInstallAction::DownloadOnline
            && let Some(downloader) = self.ocr_downloader.clone()
        {
            self.settings_modal.ocr_status = None;
            let (tx, rx) = std::sync::mpsc::channel();
            let repaint_ctx = ctx.clone();
            std::thread::spawn(move || {
                let res = downloader();
                let _ = tx.send(res);
                repaint_ctx.request_repaint();
            });
            self.ocr_rx = Some(rx);
            ctx.request_repaint();
            return;
        }
        if let Some(installer) = self.ocr_installer.as_ref() {
            let res = installer(action, frame);
            let ok = res.is_ok();
            let msg = match &res {
                Ok(m) | Err(m) => m.clone(),
            };
            self.notice = Some(msg);
            self.settings_modal.ocr_status = Some(res);
            if ok {
                self.settings_modal.ocr_installed = true;
                self.refresh_ocr_installed();
            }
        }
    }

    pub fn set_notice(&mut self, notice: impl Into<String>) {
        self.notice = Some(notice.into());
    }

    pub fn clear_notice(&mut self) {
        self.notice = None;
    }

    pub fn set_shell_integration(&mut self, integration: Box<dyn ShellIntegration>) {
        self.settings_modal.open_with_registered = Some(integration.is_open_with_registered());
        self.shell_integration = Some(integration);
    }

    pub fn set_thumbnail_provider(&mut self, provider: ThumbnailProviderFn) {
        self.home.set_thumbnail_provider(provider);
    }

    pub fn open_settings_modal(&mut self) {
        self.settings_modal.open = true;
        self.refresh_ocr_installed();
        if let Some(shell) = self.shell_integration.as_ref() {
            self.settings_modal.open_with_registered = Some(shell.is_open_with_registered());
        }
    }

    pub fn open_appearance_settings(&mut self) {
        self.open_settings_modal();
        self.settings_modal.tab = settings_modal::SettingsTab::Appearance;
    }

    pub fn settings(&self) -> &HostSettings {
        &self.settings
    }

    /// Bật/đổi thư mục lưu trữ JSON (`recent_files.json`, `session.json`, `settings.json`, `folders.txt`) và nạp cấu hình.
    pub fn set_data_dir(&mut self, dir: Option<PathBuf>) {
        self.data_dir = dir;
        if let Some(ref dir) = self.data_dir {
            self.recent_files = persistence::load_recent_from(dir);
            self.pinned_files = persistence::load_pinned_files(dir);
            self.settings = persistence::load_settings_from(dir);
            self.applied_theme = None;
            self.home
                .set_folders(persistence::load_folders(dir), self.settings.home_start);
            self.home
                .apply_preferences(self.settings.home_start, self.settings.home_view);
        }
    }

    /// Lựa chọn ngôn ngữ hiện tại của host (`Auto`, `En`, `Vi`).
    pub fn language(&self) -> HostLanguage {
        self.settings.language
    }

    /// Mã ngôn ngữ đang áp dụng (`"vi"` hoặc `"en"`).
    pub fn effective_language(&self) -> &'static str {
        self.settings.language.effective()
    }

    /// Cập nhật toàn bộ `HostSettings`, áp dụng ngay lập tức và lưu xuống `settings.json`.
    pub fn apply_settings(&mut self, ctx: &egui::Context, next: HostSettings) {
        let lang_changed = next.language != self.settings.language;
        let home_pref_changed = next.home_start != self.settings.home_start
            || next.home_view != self.settings.home_view;
        self.settings = next;
        if lang_changed {
            let pref = self.settings.language.as_pref();
            for tab in &mut self.tabs {
                tab.module.set_language(pref);
            }
        }
        if home_pref_changed {
            self.home
                .apply_preferences(self.settings.home_start, self.settings.home_view);
        }
        self.sync_theme(ctx);
        if let Some(ref dir) = self.data_dir {
            let _ = persistence::save_settings_to(dir, &self.settings);
        }
        ctx.request_repaint();
    }

    /// Đổi ngôn ngữ giao diện cho cả host lẫn mọi tab đang mở và lưu lại cấu hình.
    pub fn set_language(&mut self, ctx: &egui::Context, choice: HostLanguage) {
        let mut next = self.settings.clone();
        next.language = choice;
        self.apply_settings(ctx, next);
    }

    fn resolve_module_theme(&self, host_dark: bool) -> Option<(&'static str, bool)> {
        match self.settings.module_theme {
            ModuleThemePref::SyncHost => Some((self.settings.theme.as_pref(), host_dark)),
            ModuleThemePref::Light => Some(("light", false)),
            ModuleThemePref::Dark => Some(("dark", true)),
            ModuleThemePref::Independent => None,
        }
    }

    fn sync_theme(&mut self, ctx: &egui::Context) {
        let host_dark = match self.settings.theme {
            HostTheme::Dark => true,
            HostTheme::Light => false,
            HostTheme::System => ctx.system_theme() == Some(egui::Theme::Dark),
        };
        let key = (self.settings.theme, self.settings.module_theme, host_dark);
        if self.applied_theme == Some(key) {
            return;
        }
        match self.settings.theme {
            HostTheme::System => {
                ctx.set_theme(egui::ThemePreference::System);
            }
            HostTheme::Light => {
                ctx.set_theme(egui::ThemePreference::Light);
                ctx.set_visuals_of(egui::Theme::Light, egui::Visuals::light());
            }
            HostTheme::Dark => {
                ctx.set_theme(egui::ThemePreference::Dark);
                ctx.set_visuals_of(egui::Theme::Dark, egui::Visuals::dark());
            }
        }
        if let Some((pref, mod_dark)) = self.resolve_module_theme(host_dark) {
            for tab in &mut self.tabs {
                tab.module.set_theme(pref, mod_dark);
            }
        }
        self.applied_theme = Some(key);
    }

    pub fn recent_files(&self) -> &[PathBuf] {
        &self.recent_files
    }

    pub fn pinned_files(&self) -> &[PathBuf] {
        &self.pinned_files
    }

    pub fn toggle_pin_recent(&mut self, path: &Path) {
        if let Some(pos) = self.pinned_files.iter().position(|p| p == path) {
            self.pinned_files.remove(pos);
        } else {
            self.pinned_files.insert(0, path.to_path_buf());
        }
        if let Some(ref dir) = self.data_dir {
            let _ = persistence::save_pinned_files(dir, &self.pinned_files);
        }
    }

    /// Đổi vị trí tab `from` sang `to` nhưng vẫn giữ nguyên tab đang hoạt động.
    pub fn move_tab(&mut self, from: usize, to: usize) {
        let len = self.tabs.len();
        if from >= len || to >= len || from == to {
            return;
        }
        let active_id = self.tabs.get(self.active_index).map(|t| t.id);
        let tab = self.tabs.remove(from);
        self.tabs.insert(to, tab);
        if let Some(id) = active_id
            && let Some(pos) = self.tabs.iter().position(|t| t.id == id)
        {
            self.active_index = pos;
        }
        let _ = self.save_session();
    }

    /// Mở lại tab có đường dẫn tệp vừa đóng gần nhất (`Ctrl+Shift+T`).
    pub fn reopen_last_closed_tab(&mut self, ctx: &egui::Context) -> Result<Option<TabId>, String> {
        let Some(path) = self.closed_tabs.pop() else {
            return Ok(None);
        };
        let id = self.open_path(ctx, &path)?;
        Ok(Some(id))
    }

    pub fn remove_recent_paths(&mut self, paths: &[PathBuf]) {
        if paths.is_empty() {
            return;
        }
        let prev = self.recent_files.len();
        self.recent_files.retain(|p| !paths.contains(p));
        if self.recent_files.len() != prev
            && let Some(ref dir) = self.data_dir
        {
            let _ = persistence::save_recent_to(dir, &self.recent_files);
        }
    }

    pub fn clear_recent_files(&mut self) {
        self.recent_files.clear();
        if let Some(ref dir) = self.data_dir {
            let _ = persistence::save_recent_to(dir, &self.recent_files);
        }
    }

    /// Ảnh chụp phiên làm việc hiện tại (các tab đã có đường dẫn và vị trí tab đang chọn).
    pub fn session_snapshot(&self) -> SessionSnapshot {
        let mut tabs = Vec::new();
        let mut active_index = 0;
        for (idx, tab) in self.tabs.iter().enumerate() {
            if let Some(path) = tab.module.file_path() {
                if idx == self.active_index {
                    active_index = tabs.len();
                }
                tabs.push(path.to_path_buf());
            }
        }
        if active_index >= tabs.len() {
            active_index = tabs.len().saturating_sub(1);
        }
        SessionSnapshot { tabs, active_index }
    }

    pub fn save_session(&self) -> Result<(), String> {
        let Some(ref dir) = self.data_dir else {
            return Ok(());
        };
        persistence::save_session_to(dir, &self.session_snapshot())
    }

    /// Khôi phục các tab từ `session.json` trong `data_dir`, trả về danh sách lỗi nếu có tệp hỏng/thiếu.
    pub fn restore_session(&mut self, ctx: &egui::Context) -> Vec<String> {
        if !self.settings.restore_session {
            return Vec::new();
        }
        let Some(dir) = self.data_dir.clone() else {
            return Vec::new();
        };
        let snapshot = persistence::load_session_from(&dir);
        if snapshot.tabs.is_empty() {
            return Vec::new();
        }
        let prev_suppress = self.suppress_session_save;
        self.suppress_session_save = true;
        let mut errors = Vec::new();
        for path in &snapshot.tabs {
            if !path.is_file() {
                continue;
            }
            if let Err(err) = self.open_path(ctx, path) {
                errors.push(err);
            }
        }
        if !self.tabs.is_empty() {
            self.active_index = snapshot.active_index.min(self.tabs.len().saturating_sub(1));
        }
        self.suppress_session_save = prev_suppress;
        self.persist_recent_and_session();
        errors
    }

    /// Mở tệp: định tuyến theo phần mở rộng, kích hoạt lại tab nếu tệp đã mở.
    pub fn open_path(&mut self, ctx: &egui::Context, path: &Path) -> Result<TabId, String> {
        let kind = Self::route_extension(path)
            .ok_or_else(|| format!("Không hỗ trợ định dạng tệp: {}", path.display()))?;
        if let Some(pos) = self
            .tabs
            .iter()
            .position(|t| t.module.file_path() == Some(path))
        {
            self.active_index = pos;
            self.home_active = false;
            persistence::record_recent_path(&mut self.recent_files, path);
            self.persist_recent_and_session();
            if let Some(tab) = self.tabs.get(pos) {
                return Ok(tab.id);
            }
        }
        let id = self.alloc_tab_id();
        let recovery_dir = self.prepare_recovery_dir(kind, id);
        let module = {
            let opener = self
                .openers
                .get(&kind)
                .ok_or_else(|| format!("Chưa gắn module {kind:?} vào host"))?;
            match opener(ctx, path, recovery_dir.as_deref()) {
                Ok(module) => module,
                Err(err) => {
                    if let Some(dir) = recovery_dir.as_ref() {
                        let _ = std::fs::remove_dir_all(dir);
                    }
                    return Err(err);
                }
            }
        };
        persistence::record_recent_path(&mut self.recent_files, path);
        Ok(self.open_tab_with_id(id, module, recovery_dir))
    }

    /// Mở tệp và ghi lỗi vào thanh thông báo của host thay vì nuốt lỗi.
    pub fn open_path_or_notice(&mut self, ctx: &egui::Context, path: &Path) -> Option<TabId> {
        match self.open_path(ctx, path) {
            Ok(id) => Some(id),
            Err(err) => {
                if !path.exists() && self.recent_files.iter().any(|p| p == path) {
                    self.remove_recent_paths(&[path.to_path_buf()]);
                    self.home.invalidate_thumbnail(path);
                    self.missing_file_modal = Some(path.to_path_buf());
                } else {
                    self.notice = Some(err);
                }
                None
            }
        }
    }

    pub fn active_tab(&self) -> Option<&TabEntry> {
        self.tabs.get(self.active_index)
    }

    pub fn active_index(&self) -> usize {
        self.active_index
    }

    pub fn tab_count(&self) -> usize {
        self.tabs.len()
    }

    pub fn select_tab(&mut self, idx: usize) {
        if idx < self.tabs.len() {
            self.home_active = false;
            if self.active_index != idx {
                self.active_index = idx;
                let _ = self.save_session();
            }
        }
    }

    /// Chuyển tab kế tiếp (`forward = true`, Ctrl+Tab) hoặc trước đó (`forward = false`, Ctrl+Shift+Tab).
    pub fn cycle_tab(&mut self, forward: bool) {
        let count = self.tabs.len();
        if count == 0 {
            return;
        }
        self.home_active = false;
        if count == 1 {
            return;
        }
        self.active_index = if forward {
            (self.active_index + 1) % count
        } else if self.active_index == 0 {
            count - 1
        } else {
            self.active_index - 1
        };
        let _ = self.save_session();
    }

    pub fn route_extension(path: &Path) -> Option<ModuleKind> {
        let ext = path.extension()?.to_str()?.to_ascii_lowercase();
        match ext.as_str() {
            "xlsx" | "xlsm" | "xls" | "ods" | "csv" => Some(ModuleKind::Sheet),
            "pptx" | "ppt" | "odp" => Some(ModuleKind::Deck),
            "docx" | "doc" | "rtf" | "md" | "odt" => Some(ModuleKind::Word),
            "pdf" => Some(ModuleKind::Pdf),
            _ => None,
        }
    }

    /// Chạy `logic` cho tab đang hiển thị ở mọi khung hình; với tab nền chỉ chạy khi
    /// `needs_background_logic()` hoặc đang chờ hộp thoại lưu (`save_pending()`).
    pub fn run_logic_all(&mut self, ctx: &egui::Context) {
        self.run_logic_with_frame(ctx, None);
    }

    /// Như `run_logic_all`, đồng thời gắn `frame` làm cửa sổ cha trong suốt lượt `logic`.
    pub fn run_logic_with_frame(&mut self, ctx: &egui::Context, frame: Option<&eframe::Frame>) {
        let active = self.active_index;
        scope_parent_frame(frame, || {
            for (idx, tab) in self.tabs.iter_mut().enumerate() {
                if idx == active || tab.module.needs_background_logic() || tab.module.save_pending()
                {
                    tab.module.set_parent_frame(frame);
                    tab.module.logic(ctx);
                }
            }
        });
    }

    /// Quy tắc định tuyến kéo-thả tệp:
    /// Host chỉ tiêu thụ `raw.dropped_files` để mở tab mới khi:
    /// 1) chưa có tab nào mở, HOẶC
    /// 2) con trỏ nằm trên vùng thanh tab (`tab_bar_rect`), HOẶC
    /// 3) tab đang hiển thị trả về `accepts_dropped_files() == false`.
    /// Ngược lại, `raw.dropped_files` được giữ nguyên để `active_tab.module.raw_input_hook` xử lý.
    pub fn raw_input_hook(&mut self, ctx: &egui::Context, raw: &mut egui::RawInput) {
        let pointer_pos = raw
            .events
            .iter()
            .rev()
            .find_map(|event| match event {
                egui::Event::PointerMoved(pos) => Some(*pos),
                _ => None,
            })
            .or_else(|| ctx.pointer_latest_pos());
        let over_tab_bar = match (self.tab_bar_rect, pointer_pos) {
            (Some(rect), Some(pos)) => rect.contains(pos),
            _ => false,
        };
        let active_accepts = self
            .tabs
            .get(self.active_index)
            .is_some_and(|t| t.module.accepts_dropped_files());
        if self.tabs.is_empty() || over_tab_bar || !active_accepts {
            for file in std::mem::take(&mut raw.dropped_files) {
                let path = file.path();
                if !path.as_os_str().is_empty() {
                    self.pending_drops.push(path.to_path_buf());
                }
            }
        }
        if let Some(tab) = self.tabs.get_mut(self.active_index) {
            tab.module.raw_input_hook(ctx, raw);
        }
    }

    /// Lưu tab đang hiển thị (Ctrl+S). Nếu chưa có đường dẫn tệp thì gọi `save_as`.
    pub fn save_active(&mut self, ctx: &egui::Context) {
        let Some(tab) = self.tabs.get_mut(self.active_index) else {
            return;
        };
        let id = tab.id;
        let outcome = if tab.module.file_path().is_none() {
            tab.module.save_as(ctx)
        } else {
            tab.module.save(ctx)
        };
        self.handle_active_save_outcome(id, outcome);
    }

    /// Lưu tab đang hiển thị sang một tệp mới (Lưu thành... / Ctrl+Shift+S).
    pub fn save_as_active(&mut self, ctx: &egui::Context) {
        let Some(tab) = self.tabs.get_mut(self.active_index) else {
            return;
        };
        let id = tab.id;
        let outcome = tab.module.save_as(ctx);
        self.handle_active_save_outcome(id, outcome);
    }

    fn handle_active_save_outcome(&mut self, id: TabId, outcome: SaveOutcome) {
        match outcome {
            SaveOutcome::Saved => {
                if let Some(path) = self
                    .tabs
                    .iter()
                    .find(|t| t.id == id)
                    .and_then(|t| t.module.file_path())
                    .map(Path::to_path_buf)
                {
                    persistence::record_recent_path(&mut self.recent_files, &path);
                    self.persist_recent_and_session();
                }
            }
            SaveOutcome::Pending => {
                self.pending_save_recent = Some(id);
            }
            SaveOutcome::Failed(e) => {
                self.notice = Some(e);
            }
        }
    }

    fn trigger_open_picker(&mut self, ctx: &egui::Context, frame: Option<&eframe::Frame>) {
        let picked = self.picker.as_ref().and_then(|pick| pick(frame));
        if let Some(path) = picked {
            self.open_path_or_notice(ctx, &path);
        }
    }

    fn trigger_add_folder(&mut self, frame: Option<&eframe::Frame>) {
        let picked = self.folder_picker.as_ref().and_then(|pick| pick(frame));
        if let Some(dir) = picked
            && self.home.add_folder(dir)
            && let Some(ref data_dir) = self.data_dir
        {
            let _ = persistence::save_folders(data_dir, &self.home.folders);
        }
    }

    fn handle_drops_and_shortcuts(&mut self, ctx: &egui::Context, frame: Option<&eframe::Frame>) {
        for path in std::mem::take(&mut self.pending_drops) {
            self.open_path_or_notice(ctx, &path);
        }
        let open = egui::KeyboardShortcut::new(egui::Modifiers::COMMAND, egui::Key::O);
        let close = egui::KeyboardShortcut::new(egui::Modifiers::COMMAND, egui::Key::W);
        let save_as = egui::KeyboardShortcut::new(
            egui::Modifiers::COMMAND | egui::Modifiers::SHIFT,
            egui::Key::S,
        );
        let save = egui::KeyboardShortcut::new(egui::Modifiers::COMMAND, egui::Key::S);
        let prev_tab = egui::KeyboardShortcut::new(
            egui::Modifiers::COMMAND | egui::Modifiers::SHIFT,
            egui::Key::Tab,
        );
        let next_tab = egui::KeyboardShortcut::new(egui::Modifiers::COMMAND, egui::Key::Tab);

        let settings_key = egui::KeyboardShortcut::new(egui::Modifiers::COMMAND, egui::Key::Comma);
        let cmd_k = egui::KeyboardShortcut::new(egui::Modifiers::COMMAND, egui::Key::K);
        let cmd_p = egui::KeyboardShortcut::new(egui::Modifiers::COMMAND, egui::Key::P);
        let reopen_key = egui::KeyboardShortcut::new(
            egui::Modifiers::COMMAND | egui::Modifiers::SHIFT,
            egui::Key::T,
        );
        if ctx.input_mut(|i| i.consume_shortcut(&settings_key)) {
            self.command_palette.close();
            if self.settings_modal.open {
                self.settings_modal.open = false;
            } else {
                self.open_settings_modal();
            }
        }
        if !self.settings_modal.open
            && ctx.input_mut(|i| i.consume_shortcut(&cmd_k) || i.consume_shortcut(&cmd_p))
        {
            self.command_palette.toggle();
        }
        if self.settings_modal.open || self.command_palette.open {
            return;
        }
        if ctx.input_mut(|i| i.consume_shortcut(&reopen_key))
            && let Err(e) = self.reopen_last_closed_tab(ctx)
        {
            self.notice = Some(e);
        }
        if ctx.input_mut(|i| i.consume_shortcut(&open)) {
            self.trigger_open_picker(ctx, frame);
        }
        if ctx.input_mut(|i| i.consume_shortcut(&close))
            && !self.home_active
            && let Some(id) = self.active_tab().map(|t| t.id)
        {
            self.request_close_tab(id);
        }
        if ctx.input_mut(|i| i.consume_shortcut(&prev_tab)) {
            self.cycle_tab(false);
        } else if ctx.input_mut(|i| i.consume_shortcut(&next_tab)) {
            self.cycle_tab(true);
        }
        if !self.home_active {
            if ctx.input_mut(|i| i.consume_shortcut(&save_as)) {
                self.save_as_active(ctx);
            } else if ctx.input_mut(|i| i.consume_shortcut(&save)) {
                self.save_active(ctx);
            }
        }
    }

    fn sync_window_title(&mut self, ctx: &egui::Context) {
        let active = if self.home_active {
            None
        } else {
            self.active_tab()
                .map(|t| (t.module.title(), t.module.is_dirty()))
        };
        let title = format_window_title(active);
        if self.last_window_title.as_deref() != Some(&title) {
            ctx.send_viewport_cmd(egui::ViewportCommand::Title(title.clone()));
            self.last_window_title = Some(title);
        }
    }

    pub fn render_ui(&mut self, ui: &mut egui::Ui) {
        self.render_ui_with_frame(ui, None);
    }

    pub fn render_ui_with_frame(&mut self, ui: &mut egui::Ui, frame: Option<&eframe::Frame>) {
        self.sync_theme(ui.ctx());
        fonts::ensure_ui_fonts(ui.ctx(), self.settings.ui_font, self.settings.ui_scale);
        scope_parent_frame(frame, || {
            let ctx = ui.ctx().clone();
            self.poll_saving(&ctx);
            self.handle_close_request(&ctx);
            self.handle_drops_and_shortcuts(&ctx, frame);

            self.poll_ocr_download(&ctx);
            let mut go_home = false;
            let mut select: Option<usize> = None;
            let mut close: Option<TabId> = None;
            let mut open_clicked = false;
            let mut add_folder_clicked = false;
            let mut remove_folder_idx: Option<usize> = None;
            let mut new_kind: Option<ModuleKind> = None;
            let mut open_recent: Option<PathBuf> = None;
            let mut remove_recent: Vec<PathBuf> = Vec::new();
            let mut clear_recent = false;
            let mut next_home_view: Option<HomeViewPref> = None;
            let mut next_lang: Option<HostLanguage> = None;
            let mut next_theme: Option<HostTheme> = None;
            let mut open_settings_modal = false;
            let is_en = self.effective_language() == "en";
            let txt = |vi: &'static str, en: &'static str| if is_en { en } else { vi };
            let showing_home = self.home_active || self.tabs.is_empty();

            // Thanh tab trên cùng kiểu pill bo tròn (Home | Tài liệu... + ... ⚙).
            let tab_bar_frame = tab_strip::bar_frame(ui.style());
            let tab_bar_resp = egui::Panel::top("nexoffice_tab_bar")
                .frame(tab_bar_frame)
                .show(ui, |ui| {
                    ui.spacing_mut().interact_size.y = tab_strip::TAB_HEIGHT;
                    ui.spacing_mut().button_padding = egui::vec2(8.0, 4.0);
                    ui.visuals_mut().widgets.inactive.weak_bg_fill = egui::Color32::TRANSPARENT;

                    let labels: Vec<String> = self
                        .tabs
                        .iter()
                        .map(|tab| {
                            let title = tab.module.title();
                            let shown = if title.trim().is_empty() {
                                txt("Chưa đặt tên", "Untitled")
                            } else {
                                title
                            };
                            let dirty = if tab.module.is_dirty() { " •" } else { "" };
                            format!("{shown}{dirty}")
                        })
                        .collect();
                    let naturals: Vec<f32> = labels
                        .iter()
                        .map(|l| tab_strip::natural_width(ui, l))
                        .collect();

                    // Chừa chỗ cho Home, nút "+", cụm nút bên phải và các khoảng cách.
                    let right_reserve = if self.frameless { 295.0 } else { 177.0 };
                    let tabs_max_w = (ui.available_width() - right_reserve).max(120.0);
                    let act = if showing_home {
                        usize::MAX
                    } else {
                        self.active_index
                    };
                    let sel_w = naturals.get(act).copied().unwrap_or(0.0).min(200.0);
                    let others: Vec<f32> = naturals
                        .iter()
                        .enumerate()
                        .filter(|(i, _)| *i != act)
                        .map(|(_, w)| *w)
                        .collect();
                    let mut fitted = tab_strip::fit_widths(
                        &others,
                        (tabs_max_w - 12.0 - sel_w).max(tab_strip::MIN_WIDTH),
                        tab_strip::MIN_WIDTH,
                    )
                    .into_iter();
                    let widths: Vec<f32> = (0..naturals.len())
                        .map(|i| {
                            if i == act {
                                sel_w
                            } else {
                                fitted.next().unwrap_or(tab_strip::MIN_WIDTH)
                            }
                        })
                        .collect();
                    let total_tabs_w: f32 = if widths.is_empty() {
                        0.0
                    } else {
                        widths.iter().sum::<f32>() + (widths.len().saturating_sub(1) as f32) * 4.0
                    };
                    let strip_w = total_tabs_w.min(tabs_max_w);

                    // Chỉ cuộn tới tab đang chọn khi nó (hoặc số tab) thay đổi.
                    let reveal_id = ui.scope_id().with("nexoffice_tabs_reveal");
                    let now = (self.home_active, self.active_index, self.tabs.len());
                    let reveal =
                        ui.data(|d| d.get_temp::<(bool, usize, usize)>(reveal_id)) != Some(now);
                    ui.data_mut(|d| d.insert_temp(reveal_id, now));

                    ui.horizontal(|ui| {
                        ui.spacing_mut().item_spacing.x = 6.0;
                        if tab_strip::home_tab(ui, txt("Trang chủ", "Home"), showing_home) {
                            go_home = true;
                        }

                        if !self.tabs.is_empty() {
                            tab_strip::separator_tick(ui);
                            ui.allocate_ui_with_layout(
                                egui::vec2(strip_w, tab_strip::TAB_HEIGHT),
                                egui::Layout::left_to_right(egui::Align::Center),
                                |ui| {
                                    egui::ScrollArea::horizontal()
                                        .id_salt("nexoffice_tabs_scroll")
                                        .scroll_bar_visibility(
                                            egui::scroll_area::ScrollBarVisibility::AlwaysHidden,
                                        )
                                        .show(ui, |ui| {
                                            ui.horizontal(|ui| {
                                                ui.spacing_mut().item_spacing.x = 4.0;
                                                let pointer_x = ui
                                                    .input(|i| i.pointer.hover_pos())
                                                    .map(|p| p.x);
                                                let mut swap_req: Option<(usize, usize)> = None;
                                                let mut drag_done = false;
                                                for (idx, tab) in self.tabs.iter().enumerate() {
                                                    let selected =
                                                        !showing_home && idx == self.active_index;
                                                    let out = tab_strip::tab(
                                                        ui,
                                                        tab.id.0,
                                                        tab.module.kind(),
                                                        &labels[idx],
                                                        widths[idx],
                                                        selected,
                                                        self.dragging_tab == Some(tab.id),
                                                        selected && reveal,
                                                        txt("Đóng tab", "Close Tab"),
                                                    );
                                                    if out.drag_started {
                                                        self.dragging_tab = Some(tab.id);
                                                    }
                                                    if out.drag_stopped {
                                                        drag_done = true;
                                                    }
                                                    if let (Some(drag_id), Some(px)) =
                                                        (self.dragging_tab, pointer_x)
                                                        && drag_id != tab.id
                                                        && out.rect.x_range().contains(px)
                                                        && let Some(from) = self
                                                            .tabs
                                                            .iter()
                                                            .position(|t| t.id == drag_id)
                                                    {
                                                        let crossing_right =
                                                            from < idx && px > out.rect.center().x;
                                                        let crossing_left =
                                                            from > idx && px < out.rect.center().x;
                                                        if crossing_right || crossing_left {
                                                            swap_req = Some((from, idx));
                                                        }
                                                    }
                                                    if out.clicked {
                                                        select = Some(idx);
                                                    }
                                                    if out.middle_clicked || out.close_clicked {
                                                        close = Some(tab.id);
                                                    }
                                                }
                                                if let Some((from, to)) = swap_req {
                                                    self.move_tab(from, to);
                                                }
                                                if drag_done
                                                    || !ui.input(|i| i.pointer.primary_down())
                                                {
                                                    self.dragging_tab = None;
                                                }
                                            });
                                        });
                                },
                            );
                            tab_strip::separator_tick(ui);
                        }

                        let plus_resp = tab_strip::plus_button(
                            ui,
                            txt(
                                "Mở tệp hoặc tạo tài liệu mới",
                                "Open a file or create a new document",
                            ),
                        );
                        egui::Popup::menu(&plus_resp).show(|ui| {
                            ui.set_min_width(176.0);
                            ui.spacing_mut().button_padding = egui::vec2(12.0, 6.0);
                            ui.spacing_mut().item_spacing.y = 2.0;
                            for kind in [
                                ModuleKind::Word,
                                ModuleKind::Sheet,
                                ModuleKind::Deck,
                                ModuleKind::Pdf,
                            ] {
                                let enabled = self.has_blank_creator(kind);
                                if ui
                                    .add_enabled(
                                        enabled,
                                        egui::Button::new(tab_strip::short_new_label(kind, is_en)),
                                    )
                                    .clicked()
                                {
                                    new_kind = Some(kind);
                                    ui.close();
                                }
                            }
                            if self.picker.is_some() || !self.recent_files.is_empty() {
                                ui.separator();
                            }
                            if self.picker.is_some()
                                && ui
                                    .button(txt("Mở tệp... (Ctrl+O)", "Open file... (Ctrl+O)"))
                                    .clicked()
                            {
                                open_clicked = true;
                                ui.close();
                            }
                            if !self.recent_files.is_empty() {
                                ui.menu_button(txt("Gần đây", "Recent"), |ui| {
                                    for path in &self.recent_files {
                                        let label = path
                                            .file_name()
                                            .and_then(std::ffi::OsStr::to_str)
                                            .map(str::to_string)
                                            .unwrap_or_else(|| path.display().to_string());
                                        let btn = ui.button(label);
                                        let btn = if self.settings.show_file_path {
                                            btn.on_hover_text(path.display().to_string())
                                        } else {
                                            btn
                                        };
                                        if btn.clicked() {
                                            open_recent = Some(path.clone());
                                            ui.close();
                                        }
                                    }
                                });
                            }
                        });

                        let is_maximized = ctx.input(|i| i.viewport().maximized.unwrap_or(false));
                        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                            if self.frameless {
                                tab_strip::window_controls(ui, is_maximized, is_en);
                                tab_strip::separator_tick(ui);
                            }
                            if !showing_home {
                                let gear_resp =
                                    tab_strip::gear_button(ui, txt("Cài đặt", "Settings"));
                                egui::Popup::menu(&gear_resp).show(|ui| {
                                    ui.set_min_width(232.0);
                                    if ui
                                        .button(txt(
                                            "Cài đặt chi tiết... (Ctrl+,)",
                                            "Settings... (Ctrl+,)",
                                        ))
                                        .clicked()
                                    {
                                        open_settings_modal = true;
                                        ui.close();
                                    }
                                    ui.separator();
                                    ui.menu_button(
                                        match self.settings.language {
                                            HostLanguage::Auto => {
                                                txt("Ngôn ngữ: Tự động", "Language: Auto")
                                            }
                                            HostLanguage::Vi => {
                                                txt("Ngôn ngữ: Tiếng Việt", "Language: VI")
                                            }
                                            HostLanguage::En => {
                                                txt("Ngôn ngữ: English", "Language: EN")
                                            }
                                        },
                                        |ui| {
                                            for (choice, vi, en) in [
                                                (
                                                    HostLanguage::Auto,
                                                    "Tự động (Windows)",
                                                    "Auto (System)",
                                                ),
                                                (
                                                    HostLanguage::Vi,
                                                    "Tiếng Việt (VI)",
                                                    "Tiếng Việt (VI)",
                                                ),
                                                (HostLanguage::En, "English (EN)", "English (EN)"),
                                            ] {
                                                if ui
                                                    .selectable_label(
                                                        self.settings.language == choice,
                                                        txt(vi, en),
                                                    )
                                                    .clicked()
                                                {
                                                    next_lang = Some(choice);
                                                    ui.close();
                                                }
                                            }
                                        },
                                    );
                                    ui.menu_button(
                                        match self.settings.theme {
                                            HostTheme::System => {
                                                txt("Giao diện: Theo hệ thống", "Theme: System")
                                            }
                                            HostTheme::Light => {
                                                txt("Giao diện: Sáng", "Theme: Light")
                                            }
                                            HostTheme::Dark => txt("Giao diện: Tối", "Theme: Dark"),
                                        },
                                        |ui| {
                                            for (choice, vi, en) in [
                                                (HostTheme::System, "Theo hệ thống", "System"),
                                                (HostTheme::Light, "Sáng", "Light"),
                                                (HostTheme::Dark, "Tối", "Dark"),
                                            ] {
                                                if ui
                                                    .selectable_label(
                                                        self.settings.theme == choice,
                                                        txt(vi, en),
                                                    )
                                                    .clicked()
                                                {
                                                    next_theme = Some(choice);
                                                    ui.close();
                                                }
                                            }
                                        },
                                    );
                                    if self.ocr_installer.is_some() {
                                        ui.separator();
                                        if ui
                                            .button(txt(
                                                "Cài mô hình OCR (PDF)...",
                                                "Install PDF OCR Models...",
                                            ))
                                            .clicked()
                                        {
                                            self.ocr_modal_open = true;
                                            ui.close();
                                        }
                                    }
                                    if !self.recent_files.is_empty() {
                                        ui.separator();
                                        if ui
                                            .button(txt(
                                                "Xóa danh sách gần đây",
                                                "Clear recent files",
                                            ))
                                            .clicked()
                                        {
                                            clear_recent = true;
                                            ui.close();
                                        }
                                    }
                                });
                            }
                            if self.frameless {
                                let drag_rect = ui.available_rect_before_wrap();
                                if drag_rect.width() > 4.0 {
                                    let drag_resp = ui.interact(
                                        drag_rect,
                                        ui.make_persistent_id("nex_titlebar_drag"),
                                        egui::Sense::click_and_drag(),
                                    );
                                    if drag_resp.drag_started_by(egui::PointerButton::Primary) {
                                        ctx.send_viewport_cmd(egui::ViewportCommand::StartDrag);
                                    } else if drag_resp
                                        .double_clicked_by(egui::PointerButton::Primary)
                                    {
                                        ctx.send_viewport_cmd(egui::ViewportCommand::Maximized(
                                            !is_maximized,
                                        ));
                                    }
                                }
                            }
                        });
                    });
                });
            let bar_rect = tab_bar_resp.response.rect;
            ui.painter().line_segment(
                [bar_rect.left_bottom(), bar_rect.right_bottom()],
                egui::Stroke::new(1.0, tab_strip::bar_border(ui.visuals().dark_mode)),
            );
            self.tab_bar_rect = Some(bar_rect);

            let mut notice_dismissed = false;
            if let Some(text) = &self.notice {
                egui::Panel::bottom("nexoffice_notice").show(ui, |ui| {
                    ui.horizontal(|ui| {
                        ui.label(text.as_str());
                        if ui.button(txt("Đóng", "Close")).clicked() {
                            notice_dismissed = true;
                        }
                    });
                });
            }
            if notice_dismissed {
                self.notice = None;
            }

            // Mờ dần khi đổi giữa Home và các tab (key 0 = Home, còn lại = id tab + 1)
            let view_key = if showing_home {
                0
            } else {
                self.tabs.get(self.active_index).map_or(0, |t| t.id.0 + 1)
            };
            let view_fade = motion::fade_progress(&ctx, "view", view_key);
            egui::CentralPanel::default()
                .frame(egui::Frame::central_panel(ui.style()).inner_margin(egui::Margin::ZERO))
                .show(ui, |ui| {
                    if showing_home {
                        let picker_available = self.picker.is_some();
                        let folder_picker_available = self.folder_picker.is_some();
                        let blank_creators = &self.blank_creators;
                        let home_actions = home_view::render_home_view(
                            ui,
                            &mut self.home,
                            &self.recent_files,
                            &self.pinned_files,
                            picker_available,
                            folder_picker_available,
                            |kind| blank_creators.contains_key(&kind),
                            is_en,
                            self.settings.show_file_path,
                        );
                        if let Some(path) = home_actions.toggle_pin {
                            self.toggle_pin_recent(&path);
                        }
                        if let Some(path) = home_actions.open_path {
                            open_recent = Some(path);
                        }
                        if home_actions.open_picker {
                            open_clicked = true;
                        }
                        if let Some(kind) = home_actions.new_kind {
                            new_kind = Some(kind);
                        }
                        if home_actions.add_folder {
                            add_folder_clicked = true;
                        }
                        if let Some(idx) = home_actions.remove_folder {
                            remove_folder_idx = Some(idx);
                        }
                        if !home_actions.remove_recent.is_empty() {
                            remove_recent = home_actions.remove_recent;
                        }
                        if home_actions.clear_recent {
                            clear_recent = true;
                        }
                        if home_actions.open_settings {
                            open_settings_modal = true;
                        }
                        if let Some(view) = home_actions.view_mode_changed {
                            next_home_view = Some(view);
                        }
                    } else if let Some(tab) = self.tabs.get_mut(self.active_index) {
                        tab.module.set_parent_frame(frame);
                        // Phân vùng egui::Id theo TabId để tránh đụng Id giữa các module
                        ui.push_id(tab.id.0, |ui| {
                            tab.module.ui(ui);
                        });
                    }
                    // Màn che mờ dần phủ lên nội dung (module tự vẽ nên không thể đổi độ mờ trực tiếp)
                    let cover = (1.0 - view_fade) * 0.9;
                    if cover > 0.01 {
                        ui.painter().rect_filled(
                            ui.max_rect(),
                            egui::CornerRadius::ZERO,
                            ui.visuals().panel_fill.gamma_multiply(cover),
                        );
                    }
                });

            if let Some(choice) = next_lang {
                self.set_language(&ctx, choice);
            }
            if let Some(theme) = next_theme {
                let mut next = self.settings.clone();
                next.theme = theme;
                self.apply_settings(&ctx, next);
            }
            if open_settings_modal {
                self.open_settings_modal();
            }

            if go_home {
                self.home_active = true;
            }
            if let Some(idx) = select {
                self.select_tab(idx);
            }
            if let Some(id) = close {
                self.request_close_tab(id);
            }
            if open_clicked {
                self.trigger_open_picker(&ctx, frame);
            }
            if add_folder_clicked {
                self.trigger_add_folder(frame);
            }
            if let Some(idx) = remove_folder_idx
                && self.home.remove_folder(idx)
                && let Some(ref data_dir) = self.data_dir
            {
                let _ = persistence::save_folders(data_dir, &self.home.folders);
            }
            if let Some(kind) = new_kind
                && let Err(e) = self.new_blank(&ctx, kind)
            {
                self.notice = Some(e);
            }
            if let Some(path) = open_recent {
                self.open_path_or_notice(&ctx, &path);
            }
            if !remove_recent.is_empty() {
                self.remove_recent_paths(&remove_recent);
            }
            if clear_recent {
                self.clear_recent_files();
            }
            if let Some(view) = next_home_view {
                self.settings.home_view = view;
                if let Some(ref data_dir) = self.data_dir {
                    let _ = persistence::save_settings_to(data_dir, &self.settings);
                }
            }
            self.show_settings_modal(&ctx, frame);
            self.show_command_palette(&ctx, frame);
            self.show_close_prompt(&ctx);
            self.show_missing_file_modal(&ctx);
            self.show_ocr_install_modal(&ctx, frame);
            if self.frameless && !ctx.input(|i| i.viewport().maximized.unwrap_or(false)) {
                tab_strip::window_resize_handles(&ctx);
            }
            self.sync_window_title(&ctx);
        });
    }

    fn show_settings_modal(&mut self, ctx: &egui::Context, frame: Option<&eframe::Frame>) {
        if !self.settings_modal.open {
            motion::reset(ctx, "settings_open");
            return;
        }
        let is_en = self.effective_language() == "en";
        let ocr_installed = self.settings_modal.ocr_installed;
        let modal_actions = settings_modal::show_settings_modal(
            ctx,
            &mut self.settings_modal,
            settings_modal::SettingsContext {
                settings: &self.settings,
                recent_count: self.recent_files.len(),
                folders: &self.home.folders,
                data_dir: self.data_dir.as_ref(),
                has_folder_picker: self.folder_picker.is_some(),
                has_ocr: self.ocr_installer.is_some() || self.ocr_downloader.is_some(),
                ocr_busy: self.ocr_rx.is_some(),
                ocr_installed,
                has_ocr_models_dir: self.ocr_models_dir.is_some()
                    && self.shell_integration.is_some(),
                has_shell_integration: self.shell_integration.is_some(),
                is_en,
            },
        );
        if modal_actions.close {
            self.settings_modal.open = false;
        }
        if let Some(next) = modal_actions.next_settings {
            self.apply_settings(ctx, next);
        }
        if modal_actions.clear_recent {
            self.clear_recent_files();
        }
        if modal_actions.add_folder {
            self.trigger_add_folder(frame);
        }
        if let Some(idx) = modal_actions.remove_folder
            && self.home.remove_folder(idx)
            && let Some(ref data_dir) = self.data_dir
        {
            let _ = persistence::save_folders(data_dir, &self.home.folders);
        }
        if let Some(action) = modal_actions.ocr_action {
            self.trigger_ocr_action(ctx, action, frame);
        }
        if modal_actions.open_ocr_models_dir
            && let (Some(shell), Some(dir)) = (
                self.shell_integration.as_ref(),
                self.ocr_models_dir.as_ref(),
            )
            && let Err(msg) = shell.open_data_dir(dir)
        {
            self.notice = Some(msg.clone());
            self.settings_modal.ocr_status = Some(Err(msg));
        }
        if modal_actions.refresh_shell_status
            && let Some(shell) = self.shell_integration.as_ref()
        {
            self.settings_modal.open_with_registered = Some(shell.is_open_with_registered());
        }
        if modal_actions.register_open_with
            && let Some(shell) = self.shell_integration.as_ref()
        {
            match shell.register_open_with() {
                Ok(msg) => {
                    self.settings_modal.open_with_registered = Some(true);
                    self.notice = Some(msg);
                }
                Err(msg) => self.notice = Some(msg),
            }
        }
        if modal_actions.unregister_open_with
            && let Some(shell) = self.shell_integration.as_ref()
        {
            match shell.unregister_open_with() {
                Ok(msg) => {
                    self.settings_modal.open_with_registered = Some(false);
                    self.notice = Some(msg);
                }
                Err(msg) => self.notice = Some(msg),
            }
        }
        if modal_actions.open_data_dir
            && let (Some(shell), Some(dir)) =
                (self.shell_integration.as_ref(), self.data_dir.as_ref())
            && let Err(msg) = shell.open_data_dir(dir)
        {
            self.notice = Some(msg);
        }
    }

    fn show_command_palette(&mut self, ctx: &egui::Context, frame: Option<&eframe::Frame>) {
        if !self.command_palette.open {
            motion::reset(ctx, "cmd_palette_open");
            return;
        }
        let open_tabs: Vec<(ModuleKind, String)> = self
            .tabs
            .iter()
            .map(|t| (t.module.kind(), t.module.title().to_string()))
            .collect();
        let is_dark = ctx.global_style().visuals.dark_mode;
        let is_en = self.effective_language() == "en";
        let action = command_palette::show(
            ctx,
            &mut self.command_palette,
            command_palette::PaletteInput {
                open_tabs: &open_tabs,
                pinned_files: &self.pinned_files,
                recent_files: &self.recent_files,
                folders: &self.home.folders,
                can_open_picker: self.picker.is_some(),
                can_reopen_closed: !self.closed_tabs.is_empty(),
                is_dark,
                is_en,
            },
        );
        let Some(action) = action else {
            return;
        };
        match action {
            command_palette::PaletteAction::GoHome => self.home_active = true,
            command_palette::PaletteAction::SelectTab(idx) => self.select_tab(idx),
            command_palette::PaletteAction::OpenFile(path) => {
                self.open_path_or_notice(ctx, &path);
            }
            command_palette::PaletteAction::OpenFolder(idx) => {
                self.home_active = true;
                self.home.source = home_view::HomeSource::Folder(idx);
            }
            command_palette::PaletteAction::OpenPicker => self.trigger_open_picker(ctx, frame),
            command_palette::PaletteAction::NewBlank(kind) => {
                if let Err(e) = self.new_blank(ctx, kind) {
                    self.notice = Some(e);
                }
            }
            command_palette::PaletteAction::ToggleTheme => {
                let mut next = self.settings.clone();
                next.theme = if is_dark {
                    HostTheme::Light
                } else {
                    HostTheme::Dark
                };
                self.apply_settings(ctx, next);
            }
            command_palette::PaletteAction::OpenSettings => self.open_settings_modal(),
            command_palette::PaletteAction::ReopenClosedTab => {
                if let Err(e) = self.reopen_last_closed_tab(ctx) {
                    self.notice = Some(e);
                }
            }
        }
    }

    pub fn request_close_tab(&mut self, id: TabId) -> bool {
        let Some(pos) = self.tabs.iter().position(|t| t.id == id) else {
            return false;
        };
        let decision = match self.tabs.get_mut(pos) {
            Some(tab) => tab.module.request_close(),
            None => return false,
        };
        match decision {
            CloseDecision::Allow => {
                self.remove_tab_at(pos);
                true
            }
            CloseDecision::HoldForPrompt => {
                self.pending_close = Some(id);
                false
            }
        }
    }

    /// Đóng tab không hỏi (sau khi đã lưu, hoặc người dùng chọn "Không lưu").
    pub fn force_close_tab(&mut self, id: TabId) {
        if let Some(pos) = self.tabs.iter().position(|t| t.id == id) {
            self.remove_tab_at(pos);
        }
    }

    fn remove_tab_at(&mut self, pos: usize) {
        let removed_tab = self.tabs.remove(pos);
        let removed = removed_tab.id;
        if let Some(path) = removed_tab.module.file_path() {
            let pb = path.to_path_buf();
            self.closed_tabs.retain(|p| p != &pb);
            self.closed_tabs.push(pb);
            if self.closed_tabs.len() > 10 {
                self.closed_tabs.remove(0);
            }
        }
        if self.pending_close == Some(removed) {
            self.pending_close = None;
        }
        if self.pending_save_recent == Some(removed) {
            self.pending_save_recent = None;
        }
        if self.active_index >= self.tabs.len() {
            self.active_index = self.tabs.len().saturating_sub(1);
        }
        if self.tabs.is_empty() {
            self.home_active = true;
        }
        let _ = self.save_session();
        // Đóng sạch: dọn thư mục recovery riêng của tab đã đóng. Tiến trình đã bị giết
        // (crash) không qua đây nên bản sao chưa khôi phục vẫn còn nguyên trên đĩa.
        let TabEntry {
            module,
            recovery_dir,
            ..
        } = removed_tab;
        drop(module);
        if let Some(dir) = recovery_dir {
            let _ = std::fs::remove_dir_all(dir);
        }
    }

    fn persist_recent_and_session(&self) {
        if self.suppress_session_save {
            return;
        }
        let Some(ref dir) = self.data_dir else {
            return;
        };
        let _ = persistence::save_recent_to(dir, &self.recent_files);
        let _ = persistence::save_session_to(dir, &self.session_snapshot());
    }

    fn save_then_close(&mut self, id: TabId, ctx: &egui::Context) {
        let outcome = match self.tabs.iter_mut().find(|t| t.id == id) {
            Some(tab) => {
                if tab.module.file_path().is_none() {
                    tab.module.save_as(ctx)
                } else {
                    tab.module.save(ctx)
                }
            }
            None => return,
        };
        match outcome {
            SaveOutcome::Saved => {
                if let Some(path) = self
                    .tabs
                    .iter()
                    .find(|t| t.id == id)
                    .and_then(|t| t.module.file_path())
                    .map(Path::to_path_buf)
                {
                    persistence::record_recent_path(&mut self.recent_files, &path);
                }
                self.force_close_tab(id);
                self.advance_quit(ctx);
            }
            SaveOutcome::Pending => {
                self.pending_close = None;
                self.saving = Some(id);
                self.saving_idle = 0;
            }
            SaveOutcome::Failed(e) => {
                self.notice = Some(e);
                self.quit_pending = false;
            }
        }
    }

    /// Theo dõi tab đang chờ Save As: xong thì đóng, người dùng hủy hộp thoại thì thôi.
    fn poll_saving(&mut self, ctx: &egui::Context) {
        if let Some(id) = self.pending_save_recent {
            let done = self.tabs.iter().find(|t| t.id == id).map(|t| {
                (
                    t.module.save_pending(),
                    t.module.file_path().map(Path::to_path_buf),
                )
            });
            match done {
                None => self.pending_save_recent = None,
                Some((true, _)) => {}
                Some((false, maybe_path)) => {
                    self.pending_save_recent = None;
                    if let Some(path) = maybe_path {
                        persistence::record_recent_path(&mut self.recent_files, &path);
                        self.persist_recent_and_session();
                    }
                }
            }
        }

        let Some(id) = self.saving else { return };
        let state = self.tabs.iter().find(|t| t.id == id).map(|t| {
            (
                t.module.is_dirty(),
                t.module.save_pending(),
                t.module.file_path().map(Path::to_path_buf),
            )
        });
        match state {
            None => self.saving = None,
            Some((false, _, maybe_path)) => {
                self.saving = None;
                if let Some(path) = maybe_path {
                    persistence::record_recent_path(&mut self.recent_files, &path);
                }
                self.force_close_tab(id);
                self.advance_quit(ctx);
            }
            Some((true, true, _)) => self.saving_idle = 0,
            Some((true, false, _)) => {
                // Vài khung hình chờ: câu trả lời của hộp thoại có thể chưa kịp thành lệnh lưu.
                self.saving_idle = self.saving_idle.saturating_add(1);
                if self.saving_idle >= 5 {
                    self.saving = None;
                    self.quit_pending = false;
                }
            }
        }
    }

    /// Cửa sổ chính bị yêu cầu đóng: còn tab chưa lưu thì hỏi lần lượt trước khi thoát.
    fn handle_close_request(&mut self, ctx: &egui::Context) {
        if self.quit_allowed || !ctx.input(|i| i.viewport().close_requested()) {
            return;
        }
        if self.tabs.iter().any(|t| t.module.is_dirty()) {
            ctx.send_viewport_cmd(egui::ViewportCommand::CancelClose);
            // Đánh thức và đưa cửa sổ lên trước để hộp thoại "Lưu thay đổi?" luôn hiện rõ
            // kể cả khi người dùng bấm đóng từ taskbar lúc cửa sổ đang thu nhỏ/ẩn.
            ctx.send_viewport_cmd(egui::ViewportCommand::Minimized(false));
            ctx.send_viewport_cmd(egui::ViewportCommand::Focus);
            ctx.send_viewport_cmd(egui::ViewportCommand::RequestUserAttention(
                egui::UserAttentionType::Critical,
            ));
            ctx.request_repaint();
            let prompt_before = self.pending_close;
            self.quit_pending = true;
            self.advance_quit(ctx);
            // Bấm X lần nữa khi hộp thoại đang mở: hộp vẫn là cái cũ nên phát lại tiếng.
            if prompt_before.is_some() && self.pending_close == prompt_before {
                modals::play_close_prompt_sound();
            }
        }
    }

    /// Đang thoát: hỏi tab dirty kế tiếp, hết thì đóng cửa sổ.
    fn advance_quit(&mut self, ctx: &egui::Context) {
        if !self.quit_pending {
            return;
        }
        let next = self.tabs.iter().position(|t| t.module.is_dirty());
        match next.and_then(|pos| self.tabs.get(pos).map(|t| (pos, t.id))) {
            Some((pos, id)) => {
                self.active_index = pos;
                self.home_active = false;
                self.pending_close = Some(id);
            }
            None => {
                self.quit_pending = false;
                self.quit_allowed = true;
                ctx.send_viewport_cmd(egui::ViewportCommand::Close);
            }
        }
    }

    pub fn pending_close_id(&self) -> Option<TabId> {
        self.pending_close
    }

    /// Trả về `true` đúng một lần cho mỗi lần prompt của tab `id` hiện lên (để phát tiếng).
    fn should_play_close_prompt_sound(&mut self, id: TabId) -> bool {
        if self.close_prompt_sound_for == Some(id) {
            return false;
        }
        self.close_prompt_sound_for = Some(id);
        true
    }

    pub fn last_notice(&self) -> Option<&str> {
        self.notice.as_deref()
    }

    pub fn open_paths(&self) -> Vec<PathBuf> {
        self.tabs
            .iter()
            .filter_map(|t| t.module.file_path().map(Path::to_path_buf))
            .collect()
    }
}

#[cfg(test)]
mod tests {
    use std::cell::{Cell, RefCell};
    use std::rc::Rc;

    use super::*;

    struct DummyMod {
        kind: ModuleKind,
        title: String,
        dirty: bool,
        path: Option<PathBuf>,
        save_ok: bool,
        save_as_pending: bool,
        pending_flag: Rc<Cell<bool>>,
        needs_bg_logic: bool,
        accepts_drops: bool,
        logic_calls: Rc<Cell<usize>>,
        received_drops: Rc<Cell<usize>>,
        parent_updates: Rc<Cell<usize>>,
    }

    impl DummyMod {
        fn boxed(dirty: bool, path: Option<&str>) -> Box<dyn NexDocumentModule> {
            Box::new(Self::raw(ModuleKind::Word, "Dummy", dirty, path))
        }

        fn raw(kind: ModuleKind, title: &str, dirty: bool, path: Option<&str>) -> Self {
            Self {
                kind,
                title: title.to_string(),
                dirty,
                path: path.map(PathBuf::from),
                save_ok: true,
                save_as_pending: false,
                pending_flag: Rc::new(Cell::new(false)),
                needs_bg_logic: true,
                accepts_drops: false,
                logic_calls: Rc::new(Cell::new(0)),
                received_drops: Rc::new(Cell::new(0)),
                parent_updates: Rc::new(Cell::new(0)),
            }
        }
    }

    impl NexDocumentModule for DummyMod {
        fn kind(&self) -> ModuleKind {
            self.kind
        }
        fn title(&self) -> &str {
            &self.title
        }
        fn is_dirty(&self) -> bool {
            self.dirty
        }
        fn file_path(&self) -> Option<&Path> {
            self.path.as_deref()
        }
        fn logic(&mut self, _ctx: &egui::Context) {
            self.logic_calls.set(self.logic_calls.get() + 1);
            if self.save_as_pending && !self.pending_flag.get() && self.path.is_none() {
                // Giả lập hộp thoại Save As đã xong trong nền.
                self.path = Some(PathBuf::from("saved_as.docx"));
                self.dirty = false;
            }
        }
        fn ui(&mut self, _ui: &mut egui::Ui) {}
        fn save(&mut self, _ctx: &egui::Context) -> SaveOutcome {
            if self.save_ok {
                self.dirty = false;
                SaveOutcome::Saved
            } else {
                SaveOutcome::Failed("lỗi".into())
            }
        }
        fn save_as(&mut self, _ctx: &egui::Context) -> SaveOutcome {
            if self.save_as_pending {
                self.pending_flag.set(true);
                SaveOutcome::Pending
            } else if self.save_ok {
                self.path = Some(PathBuf::from("saved_as.xlsx"));
                self.dirty = false;
                SaveOutcome::Saved
            } else {
                SaveOutcome::Failed("lỗi save_as".into())
            }
        }
        fn save_pending(&self) -> bool {
            self.pending_flag.get()
        }
        fn needs_background_logic(&self) -> bool {
            self.needs_bg_logic
        }
        fn accepts_dropped_files(&self) -> bool {
            self.accepts_drops
        }
        fn set_parent_frame(&mut self, _frame: Option<&eframe::Frame>) {
            self.parent_updates.set(self.parent_updates.get() + 1);
        }
        fn raw_input_hook(&mut self, _ctx: &egui::Context, raw: &mut egui::RawInput) {
            self.received_drops
                .set(self.received_drops.get() + raw.dropped_files.len());
        }
    }

    struct MinimalDefaultMod;

    impl NexDocumentModule for MinimalDefaultMod {
        fn kind(&self) -> ModuleKind {
            ModuleKind::Sheet
        }
        fn title(&self) -> &str {
            "Minimal"
        }
        fn is_dirty(&self) -> bool {
            false
        }
        fn file_path(&self) -> Option<&Path> {
            None
        }
        fn logic(&mut self, _ctx: &egui::Context) {}
        fn ui(&mut self, _ui: &mut egui::Ui) {}
    }

    fn temp_test_dir(tag: &str) -> PathBuf {
        let dir =
            std::env::temp_dir().join(format!("nexoffice-host-test-{}-{tag}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        dir
    }

    #[test]
    fn extended_settings_roundtrip_and_legacy_compat() {
        let legacy = persistence::parse_settings_json(r#"{"language":"vi"}"#);
        assert_eq!(
            legacy,
            Some(HostSettings {
                language: HostLanguage::Vi,
                ..HostSettings::default()
            })
        );
        let custom = HostSettings {
            language: HostLanguage::En,
            theme: HostTheme::Dark,
            module_theme: ModuleThemePref::Light,
            ui_font: HostUiFont::SegoeUi,
            ui_scale: HostUiScale::Large,
            restore_session: false,
            home_start: HomeStart::FirstFolder,
            home_view: HomeViewPref::List,
            show_file_path: true,
        };
        let encoded = persistence::encode_settings_json(&custom);
        assert_eq!(persistence::parse_settings_json(&encoded), Some(custom));
        let mut default_host = NexHostState::default();
        assert_eq!(default_host.home.source, home_view::HomeSource::Recent);
        default_host.recent_files = vec![
            PathBuf::from("a.pdf"),
            PathBuf::from("b.docx"),
            PathBuf::from("c.xlsx"),
        ];
        default_host.remove_recent_paths(&[PathBuf::from("a.pdf"), PathBuf::from("c.xlsx")]);
        assert_eq!(default_host.recent_files(), &[PathBuf::from("b.docx")]);
    }

    #[test]
    fn route_extensions_work() {
        assert_eq!(
            NexHostState::route_extension(Path::new("a.xlsx")),
            Some(ModuleKind::Sheet)
        );
        assert_eq!(
            NexHostState::route_extension(Path::new("b.pptx")),
            Some(ModuleKind::Deck)
        );
        assert_eq!(
            NexHostState::route_extension(Path::new("c.docx")),
            Some(ModuleKind::Word)
        );
        assert_eq!(
            NexHostState::route_extension(Path::new("d.pdf")),
            Some(ModuleKind::Pdf)
        );
        assert_eq!(NexHostState::route_extension(Path::new("e.exe")), None);
    }

    #[test]
    fn dirty_tab_holds_close() {
        let mut host = NexHostState::default();
        let id = host.open_tab(DummyMod::boxed(true, None));
        assert!(!host.request_close_tab(id));
        assert_eq!(host.pending_close_id(), Some(id));
        assert_eq!(host.tab_count(), 1);
    }

    #[test]
    fn close_prompt_sound_plays_once_per_prompt() {
        let mut host = NexHostState::default();
        let id = host.open_tab(DummyMod::boxed(true, None));
        assert!(host.should_play_close_prompt_sound(id));
        assert!(!host.should_play_close_prompt_sound(id));
        // Prompt đóng/cancel thì lần mở sau của cùng tab phát lại tiếng.
        host.close_prompt_sound_for = None;
        assert!(host.should_play_close_prompt_sound(id));
    }

    #[test]
    fn clean_tab_closes_and_fixes_active_index() {
        let mut host = NexHostState::default();
        let a = host.open_tab(DummyMod::boxed(false, None));
        let _b = host.open_tab(DummyMod::boxed(false, None));
        assert!(host.request_close_tab(a));
        assert_eq!(host.tab_count(), 1);
        assert!(host.active_tab().is_some());
    }

    #[test]
    fn force_close_clears_pending() {
        let mut host = NexHostState::default();
        let id = host.open_tab(DummyMod::boxed(true, None));
        assert!(!host.request_close_tab(id));
        host.force_close_tab(id);
        assert_eq!(host.tab_count(), 0);
        assert_eq!(host.pending_close_id(), None);
    }

    #[test]
    fn quit_asks_dirty_tabs_one_by_one() {
        let mut host = NexHostState::default();
        let ctx = egui::Context::default();
        let a = host.open_tab(DummyMod::boxed(true, None));
        let b = host.open_tab(DummyMod::boxed(true, None));
        host.quit_pending = true;
        host.advance_quit(&ctx);
        assert_eq!(host.pending_close_id(), Some(a));
        host.save_then_close(a, &ctx);
        assert_eq!(host.pending_close_id(), Some(b));
        host.force_close_tab(b);
        host.advance_quit(&ctx);
        assert!(host.quit_allowed);
        assert_eq!(host.tab_count(), 0);
    }

    #[test]
    fn open_path_errors_and_dedupes() {
        let mut host = NexHostState::default();
        let ctx = egui::Context::default();
        assert!(host.open_path(&ctx, Path::new("x.exe")).is_err());
        assert!(host.open_path(&ctx, Path::new("a.xlsx")).is_err());
        host.register_opener(
            ModuleKind::Sheet,
            Box::new(|_, p, _| Ok(DummyMod::boxed(false, p.to_str()))),
        );
        let first = host.open_path(&ctx, Path::new("a.xlsx"));
        let second = host.open_path(&ctx, Path::new("a.xlsx"));
        assert!(first.is_ok());
        assert_eq!(first.ok(), second.ok());
        assert_eq!(host.tab_count(), 1);
    }

    #[test]
    fn open_path_or_notice_stores_error_in_notice_bar() {
        let mut host = NexHostState::default();
        let ctx = egui::Context::default();
        assert!(
            host.open_path_or_notice(&ctx, Path::new("missing.xyz"))
                .is_none()
        );
        let notice = host.last_notice().unwrap_or("");
        assert!(notice.contains("missing.xyz"));
        host.clear_notice();
        assert_eq!(host.last_notice(), None);
    }

    #[test]
    fn blank_creation_works_for_registered_kinds() {
        let mut host = NexHostState::default();
        let ctx = egui::Context::default();
        assert!(host.new_blank(&ctx, ModuleKind::Sheet).is_err());
        host.register_blank_creator(
            ModuleKind::Sheet,
            Box::new(|_, _recovery| {
                Ok(Box::new(DummyMod::raw(
                    ModuleKind::Sheet,
                    "Book1",
                    false,
                    None,
                )))
            }),
        );
        host.register_blank_creator(
            ModuleKind::Word,
            Box::new(|_, _recovery| {
                Ok(Box::new(DummyMod::raw(
                    ModuleKind::Word,
                    "Document 1",
                    false,
                    None,
                )))
            }),
        );
        assert!(host.has_blank_creator(ModuleKind::Sheet));
        assert!(!host.has_blank_creator(ModuleKind::Pdf));
        let sheet_id = host.new_blank(&ctx, ModuleKind::Sheet);
        let word_id = host.new_blank(&ctx, ModuleKind::Word);
        assert!(sheet_id.is_ok() && word_id.is_ok());
        assert_eq!(host.tab_count(), 2);
        assert_eq!(
            host.active_tab().map(|t| t.module.kind()),
            Some(ModuleKind::Word)
        );
    }

    #[test]
    fn save_as_and_pending_flow_work() {
        let mut host = NexHostState::default();
        let ctx = egui::Context::default();
        let mut m = DummyMod::raw(ModuleKind::Word, "Untitled", true, None);
        m.save_as_pending = true;
        let pending_flag = Rc::clone(&m.pending_flag);
        let id = host.open_tab(Box::new(m));

        // Đóng tab dirty chưa có path -> giữ prompt, nhấn Lưu -> vào trạng thái Pending.
        assert!(!host.request_close_tab(id));
        host.save_then_close(id, &ctx);
        assert_eq!(host.tab_count(), 1);
        assert_eq!(host.saving, Some(id));

        // Đang chờ hộp thoại: poll_saving giữ tab lại.
        host.poll_saving(&ctx);
        assert_eq!(host.tab_count(), 1);

        // Hộp thoại trả lời xong: logic cập nhật dirty=false và poll_saving đóng tab.
        pending_flag.set(false);
        host.run_logic_all(&ctx);
        host.poll_saving(&ctx);
        assert_eq!(host.tab_count(), 0);
        assert_eq!(host.saving, None);
    }

    #[test]
    fn save_as_active_triggers_save_as_even_with_existing_path() {
        let mut host = NexHostState::default();
        let ctx = egui::Context::default();
        let dir = temp_test_dir("save-as-recent");
        host.set_data_dir(Some(dir.clone()));

        let mut m = DummyMod::raw(ModuleKind::Sheet, "Old", true, Some("old.xlsx"));
        m.save_ok = true;
        host.open_tab(Box::new(m));
        host.save_as_active(&ctx);
        assert_eq!(
            host.active_tab().and_then(|t| t.module.file_path()),
            Some(Path::new("saved_as.xlsx"))
        );
        assert_eq!(
            host.recent_files().first().map(PathBuf::as_path),
            Some(Path::new("saved_as.xlsx"))
        );
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn json_persistence_escapes_quotes_and_backslashes() {
        let paths = vec![
            PathBuf::from(r#"C:\Users\Khanh\Báo cáo "Q1"\sheet.xlsx"#),
            PathBuf::from("/tmp/plain\tname.docx"),
        ];
        let encoded_recent = persistence::encode_recent_json(&paths);
        let decoded_recent = persistence::parse_recent_json(&encoded_recent);
        assert_eq!(
            decoded_recent,
            Some(persistence::RecentFiles {
                paths: paths.clone()
            })
        );

        let session = SessionSnapshot {
            tabs: paths,
            active_index: 1,
        };
        let encoded_session = persistence::encode_session_json(&session);
        let decoded_session = persistence::parse_session_json(&encoded_session);
        assert_eq!(decoded_session, Some(session));
    }

    #[test]
    fn default_trait_methods_are_backward_compatible() {
        let mut minimal = MinimalDefaultMod;
        let ctx = egui::Context::default();
        assert!(minimal.needs_background_logic());
        assert!(!minimal.accepts_dropped_files());
        assert!(!minimal.save_pending());
        assert!(matches!(minimal.save_as(&ctx), SaveOutcome::Failed(_)));
        minimal.set_parent_frame(None);
        with_parent_frame(|frame| assert!(frame.is_none()));
    }

    #[test]
    fn recent_files_and_session_restore_persist_json() {
        let dir = temp_test_dir("persistence");
        let _ = std::fs::create_dir_all(&dir);
        let file_a = dir.join("one.xlsx");
        let file_b = dir.join("sub dir").join("two 'Q1'.docx");
        assert!(std::fs::write(&file_a, b"a").is_ok());
        if let Some(parent) = file_b.parent() {
            assert!(std::fs::create_dir_all(parent).is_ok());
        }
        assert!(std::fs::write(&file_b, b"b").is_ok());

        {
            let mut host = NexHostState::default();
            host.set_data_dir(Some(dir.clone()));
            host.register_opener(
                ModuleKind::Sheet,
                Box::new(|_, p, _| Ok(DummyMod::boxed(false, p.to_str()))),
            );
            host.register_opener(
                ModuleKind::Word,
                Box::new(|_, p, _| Ok(DummyMod::boxed(false, p.to_str()))),
            );
            let ctx = egui::Context::default();
            assert!(host.open_path(&ctx, &file_a).is_ok());
            assert!(host.open_path(&ctx, &file_b).is_ok());
            host.select_tab(0);
            assert_eq!(host.recent_files(), &[file_b.clone(), file_a.clone()]);
        }

        let mut restored = NexHostState::default();
        restored.set_data_dir(Some(dir.clone()));
        restored.register_opener(
            ModuleKind::Sheet,
            Box::new(|_, p, _| Ok(DummyMod::boxed(false, p.to_str()))),
        );
        restored.register_opener(
            ModuleKind::Word,
            Box::new(|_, p, _| Ok(DummyMod::boxed(false, p.to_str()))),
        );
        let ctx = egui::Context::default();
        let errs = restored.restore_session(&ctx);
        assert!(errs.is_empty());
        assert_eq!(restored.tab_count(), 2);
        assert_eq!(restored.active_index(), 0);
        assert_eq!(restored.open_paths(), vec![file_a, file_b.clone()]);
        assert_eq!(restored.recent_files().first(), Some(&file_b));

        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn tab_cycling_and_shortcuts_work() {
        let mut host = NexHostState::default();
        let _a = host.open_tab(DummyMod::boxed(false, Some("a.docx")));
        let _b = host.open_tab(DummyMod::boxed(false, Some("b.docx")));
        let _c = host.open_tab(DummyMod::boxed(false, Some("c.docx")));
        assert_eq!(host.active_index(), 2);

        host.cycle_tab(true);
        assert_eq!(host.active_index(), 0);
        host.cycle_tab(false);
        assert_eq!(host.active_index(), 2);
        host.cycle_tab(false);
        assert_eq!(host.active_index(), 1);
    }

    #[test]
    fn window_title_reflects_active_tab_and_dirty() {
        assert_eq!(format_window_title(None), "NexOffice");
        assert_eq!(
            format_window_title(Some(("BaoCao.xlsx", false))),
            "BaoCao.xlsx — NexOffice"
        );
        assert_eq!(
            format_window_title(Some(("BaoCao.xlsx", true))),
            "*BaoCao.xlsx — NexOffice"
        );
        assert_eq!(
            format_window_title(Some(("", true))),
            "*Chưa đặt tên — NexOffice"
        );
    }

    #[test]
    fn background_tab_logic_respects_needs_background_logic() {
        let mut host = NexHostState::default();
        let ctx = egui::Context::default();

        let mut bg_skip = DummyMod::raw(ModuleKind::Sheet, "Sheet", false, None);
        bg_skip.needs_bg_logic = false;
        let skip_calls = Rc::clone(&bg_skip.logic_calls);

        let mut bg_keep = DummyMod::raw(ModuleKind::Pdf, "Pdf", false, None);
        bg_keep.needs_bg_logic = true;
        let keep_calls = Rc::clone(&bg_keep.logic_calls);

        let active = DummyMod::raw(ModuleKind::Word, "Active", false, None);
        let active_calls = Rc::clone(&active.logic_calls);

        host.open_tab(Box::new(bg_skip));
        host.open_tab(Box::new(bg_keep));
        host.open_tab(Box::new(active));

        host.run_logic_all(&ctx);
        host.run_logic_all(&ctx);

        assert_eq!(skip_calls.get(), 0);
        assert_eq!(keep_calls.get(), 2);
        assert_eq!(active_calls.get(), 2);
    }

    #[derive(Debug)]
    struct TestDroppedFile(PathBuf);

    impl egui::DroppedFile for TestDroppedFile {
        fn path(&self) -> &Path {
            &self.0
        }

        fn bytes(&self) -> Result<Vec<u8>, String> {
            Ok(Vec::new())
        }
    }

    #[test]
    fn conditional_drag_and_drop_routing() {
        let ctx = egui::Context::default();
        let mut host = NexHostState::default();
        host.tab_bar_rect = Some(egui::Rect::from_min_max(
            egui::pos2(0.0, 0.0),
            egui::pos2(1280.0, 32.0),
        ));

        // Tab đang mở nhận tệp kéo-thả (vd: PdfCraft chèn ảnh/trang).
        let mut accepting = DummyMod::raw(ModuleKind::Pdf, "Doc.pdf", false, Some("doc.pdf"));
        accepting.accepts_drops = true;
        let received = Rc::clone(&accepting.received_drops);
        host.open_tab(Box::new(accepting));

        // 1. Thả vào vùng nội dung -> module nhận, host không lấy.
        let mut raw_body = egui::RawInput::default();
        raw_body
            .events
            .push(egui::Event::PointerMoved(egui::pos2(200.0, 200.0)));
        raw_body
            .dropped_files
            .push(std::sync::Arc::new(TestDroppedFile(PathBuf::from(
                "insert.png",
            ))));
        host.raw_input_hook(&ctx, &mut raw_body);
        assert_eq!(received.get(), 1);
        assert!(host.pending_drops.is_empty());

        // 2. Thả lên thanh tab -> host lấy để mở tab mới, module không nhận.
        let mut raw_tabbar = egui::RawInput::default();
        raw_tabbar
            .events
            .push(egui::Event::PointerMoved(egui::pos2(120.0, 12.0)));
        raw_tabbar
            .dropped_files
            .push(std::sync::Arc::new(TestDroppedFile(PathBuf::from(
                "other.pdf",
            ))));
        host.raw_input_hook(&ctx, &mut raw_tabbar);
        assert_eq!(received.get(), 1);
        assert_eq!(host.pending_drops, vec![PathBuf::from("other.pdf")]);

        // 3. Tab không nhận kéo-thả -> host luôn lấy dù thả ở vùng nội dung.
        host.pending_drops.clear();
        let non_accepting = DummyMod::raw(ModuleKind::Sheet, "Book1", false, None);
        let non_acc_drops = Rc::clone(&non_accepting.received_drops);
        host.open_tab(Box::new(non_accepting));
        let mut raw_sheet = egui::RawInput::default();
        raw_sheet
            .events
            .push(egui::Event::PointerMoved(egui::pos2(400.0, 400.0)));
        raw_sheet
            .dropped_files
            .push(std::sync::Arc::new(TestDroppedFile(PathBuf::from(
                "book2.xlsx",
            ))));
        host.raw_input_hook(&ctx, &mut raw_sheet);
        assert_eq!(non_acc_drops.get(), 0);
        assert_eq!(host.pending_drops, vec![PathBuf::from("book2.xlsx")]);
    }

    #[test]
    fn language_switch_persists_and_propagates_to_tabs() {
        let dir = temp_test_dir("nexoffice-lang");
        let ctx = egui::Context::default();
        let mut host = NexHostState::default();
        host.set_data_dir(Some(dir.clone()));

        let langs = Rc::new(RefCell::new(Vec::<String>::new()));
        struct LangMod(Rc<RefCell<Vec<String>>>);
        impl NexDocumentModule for LangMod {
            fn kind(&self) -> ModuleKind {
                ModuleKind::Word
            }
            fn title(&self) -> &str {
                "Lang"
            }
            fn is_dirty(&self) -> bool {
                false
            }
            fn file_path(&self) -> Option<&Path> {
                None
            }
            fn logic(&mut self, _ctx: &egui::Context) {}
            fn ui(&mut self, _ui: &mut egui::Ui) {}
            fn set_language(&mut self, pref: &str) {
                self.0.borrow_mut().push(pref.to_string());
            }
        }

        host.open_tab(Box::new(LangMod(Rc::clone(&langs))));
        host.set_language(&ctx, HostLanguage::Vi);
        assert_eq!(host.effective_language(), "vi");
        assert_eq!(langs.borrow().as_slice(), &["auto", "vi"]);

        // Tab mở mới cũng kế thừa cấu hình ngôn ngữ hiện hành của host.
        host.open_tab(Box::new(LangMod(Rc::clone(&langs))));
        assert_eq!(langs.borrow().last().map(String::as_str), Some("vi"));

        let mut reloaded = NexHostState::default();
        reloaded.set_data_dir(Some(dir.clone()));
        let _ = std::fs::remove_dir_all(&dir);
        assert_eq!(reloaded.language(), HostLanguage::Vi);
        assert_eq!(
            persistence::resolve_system_language_for_tag(Some("vi-VN")),
            "vi"
        );
        assert_eq!(
            persistence::resolve_system_language_for_tag(Some("en-US")),
            "en"
        );
    }

    #[test]
    fn raw_input_hook_preserves_vietnamese_ime_and_telex_text() {
        let ctx = egui::Context::default();
        let mut host = NexHostState::default();
        let captured = Rc::new(RefCell::new(Vec::<egui::Event>::new()));

        struct ImeMod(Rc<RefCell<Vec<egui::Event>>>);
        impl NexDocumentModule for ImeMod {
            fn kind(&self) -> ModuleKind {
                ModuleKind::Word
            }
            fn title(&self) -> &str {
                "IME"
            }
            fn is_dirty(&self) -> bool {
                false
            }
            fn file_path(&self) -> Option<&Path> {
                None
            }
            fn logic(&mut self, _ctx: &egui::Context) {}
            fn ui(&mut self, _ui: &mut egui::Ui) {}
            fn raw_input_hook(&mut self, _ctx: &egui::Context, raw: &mut egui::RawInput) {
                self.0.borrow_mut().extend(raw.events.iter().cloned());
            }
        }

        host.open_tab(Box::new(ImeMod(Rc::clone(&captured))));
        let mut raw = egui::RawInput::default();
        raw.events.push(egui::Event::Ime(egui::ImeEvent::Preedit {
            text: "a".to_string(),
            active_range_chars: None,
        }));
        raw.events.push(egui::Event::Ime(egui::ImeEvent::Commit(
            "Tiếng Việt".to_string(),
        )));
        raw.events.push(egui::Event::Text("Xin chào".to_string()));
        host.raw_input_hook(&ctx, &mut raw);

        let got = captured.borrow();
        assert_eq!(got.len(), 3);
        assert!(
            matches!(&got[1], egui::Event::Ime(egui::ImeEvent::Commit(s)) if s == "Tiếng Việt")
        );
        assert!(matches!(&got[2], egui::Event::Text(s) if s == "Xin chào"));
    }

    #[test]
    fn missing_file_modal_opens_and_prunes_recent() {
        let dir = temp_test_dir("missing_modal");
        let missing = dir.join("deleted.docx");
        let mut host = NexHostState::default();
        host.set_data_dir(Some(dir.clone()));
        host.recent_files.push(missing.clone());
        let _ = persistence::save_recent_to(&dir, &host.recent_files);
        host.register_opener(
            ModuleKind::Word,
            Box::new(|_ctx, path, _recovery| {
                Err(format!(
                    "{}: The system cannot find the file specified.",
                    path.display()
                ))
            }),
        );

        let ctx = egui::Context::default();
        assert!(host.open_path_or_notice(&ctx, &missing).is_none());
        assert_eq!(host.missing_file_modal.as_deref(), Some(missing.as_path()));
        assert!(host.recent_files().is_empty());
        assert!(persistence::load_recent_from(&dir).is_empty());
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn ocr_download_poll_and_installed_check() {
        let dir = temp_test_dir("ocr_poll");
        std::fs::create_dir_all(&dir).unwrap();
        let mut host = NexHostState::default();
        host.set_ocr_models_dir(Some(dir.clone()));
        assert!(!host.settings_modal.ocr_installed);

        std::fs::write(dir.join("text-detection.onnx"), b"det").unwrap();
        host.refresh_ocr_installed();
        assert!(!host.settings_modal.ocr_installed);

        std::fs::write(dir.join("text-recognition.onnx"), b"rec").unwrap();
        let ctx = egui::Context::default();

        // Ok path
        let (tx, rx) = std::sync::mpsc::channel();
        host.ocr_rx = Some(rx);
        let _ = tx.send(Ok("OK msg".to_string()));
        host.poll_ocr_download(&ctx);
        assert!(host.ocr_rx.is_none());
        assert!(host.settings_modal.ocr_installed);
        assert_eq!(
            host.settings_modal.ocr_status,
            Some(Ok("OK msg".to_string()))
        );

        // Err path
        let (tx, rx) = std::sync::mpsc::channel();
        host.ocr_rx = Some(rx);
        let _ = tx.send(Err("fail".to_string()));
        host.poll_ocr_download(&ctx);
        assert_eq!(
            host.settings_modal.ocr_status,
            Some(Err("fail".to_string()))
        );

        // Disconnected path
        let (tx, rx) = std::sync::mpsc::channel();
        host.ocr_rx = Some(rx);
        drop(tx);
        host.poll_ocr_download(&ctx);
        assert!(host.ocr_rx.is_none());
        assert!(matches!(host.settings_modal.ocr_status, Some(Err(_))));

        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn reopen_closed_tab_and_move_tab_preserve_active() {
        let mut host = NexHostState::default();
        let ctx = egui::Context::default();
        host.register_opener(
            ModuleKind::Word,
            Box::new(|_ctx, path, _recovery| Ok(DummyMod::boxed(false, path.to_str()))),
        );
        let a = host.open_path(&ctx, Path::new("C:/a.docx")).unwrap();
        let b = host.open_path(&ctx, Path::new("C:/b.docx")).unwrap();
        let c = host.open_path(&ctx, Path::new("C:/c.docx")).unwrap();
        host.select_tab(1);
        assert_eq!(host.active_tab().map(|t| t.id), Some(b));

        host.move_tab(1, 0);
        assert_eq!(host.active_tab().map(|t| t.id), Some(b));
        assert_eq!(host.tabs[0].id, b);
        assert_eq!(host.tabs[1].id, a);
        assert_eq!(host.tabs[2].id, c);

        host.force_close_tab(c);
        assert_eq!(host.closed_tabs.len(), 1);
        let reopened = host.reopen_last_closed_tab(&ctx).unwrap();
        assert!(reopened.is_some());
        assert!(host.closed_tabs.is_empty());
    }

    #[test]
    fn recovery_dir_is_per_tab_and_removed_on_clean_close() {
        let dir = temp_test_dir("recovery_tabs");
        let seen = std::sync::Arc::new(std::sync::Mutex::new(Vec::new()));
        let seen_in_opener = seen.clone();
        let mut host = NexHostState::default();
        host.set_data_dir(Some(dir.clone()));
        host.register_opener(
            ModuleKind::Word,
            Box::new(move |_, p, recovery| {
                seen_in_opener
                    .lock()
                    .unwrap_or_else(std::sync::PoisonError::into_inner)
                    .push(recovery.map(Path::to_path_buf));
                Ok(DummyMod::boxed(false, p.to_str()))
            }),
        );
        let ctx = egui::Context::default();
        let a = host.open_path(&ctx, Path::new("C:/a.docx")).unwrap();
        let _b = host.open_path(&ctx, Path::new("C:/b.docx")).unwrap();
        let dirs = seen
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
            .clone();
        assert_eq!(dirs.len(), 2);
        let (dir_a, dir_b) = (dirs[0].clone().unwrap(), dirs[1].clone().unwrap());
        assert_ne!(dir_a, dir_b);
        assert!(dir_a.starts_with(dir.join("recovery").join("word")));
        assert!(dir_a.is_dir() && dir_b.is_dir());

        host.force_close_tab(a);
        assert!(!dir_a.exists());
        assert!(dir_b.is_dir());
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn pinned_files_persist_and_survive_clear_recent() {
        let dir = temp_test_dir("pinned_files");
        let p = dir.join("Important.docx");
        let r = dir.join("Temp.xlsx");
        let mut host = NexHostState::default();
        host.set_data_dir(Some(dir.clone()));
        host.recent_files = vec![p.clone(), r.clone()];
        host.toggle_pin_recent(&p);
        assert_eq!(host.pinned_files(), std::slice::from_ref(&p));

        host.clear_recent_files();
        assert!(host.recent_files().is_empty());
        assert_eq!(host.pinned_files(), std::slice::from_ref(&p));

        let mut reloaded = NexHostState::default();
        reloaded.set_data_dir(Some(dir.clone()));
        assert_eq!(reloaded.pinned_files(), std::slice::from_ref(&p));

        reloaded.toggle_pin_recent(&p);
        assert!(reloaded.pinned_files().is_empty());
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn home_view_mode_persists_in_settings() {
        let dir = temp_test_dir("home_view_persist");
        let settings = HostSettings {
            home_view: HomeViewPref::List,
            ..HostSettings::default()
        };
        persistence::save_settings_to(&dir, &settings).unwrap();
        let loaded = persistence::load_settings_from(&dir);
        assert_eq!(loaded.home_view, HomeViewPref::List);
        let _ = std::fs::remove_dir_all(&dir);
    }
}
