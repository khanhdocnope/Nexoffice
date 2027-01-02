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

mod ai;
mod command_palette;
mod components;
mod fonts;
mod home_view;
mod host_ui;
mod modals;
mod motion;
mod recovery;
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
    /// Xuất tài liệu hiện tại ra PDF tới `path` (một chạm từ host; đường dẫn do host suy từ
    /// tệp hiện tại của tab). Mặc định: module chưa hỗ trợ.
    fn export_pdf(&mut self, _ctx: &egui::Context, _path: &Path) -> SaveOutcome {
        SaveOutcome::Failed("Module này chưa hỗ trợ xuất PDF từ host".to_string())
    }
    /// Gợi ý văn bản rút gọn của tài liệu đang mở để agent ngoài đọc ngữ cảnh
    /// (adapter tự giới hạn độ dài). Mặc định: không hỗ trợ.
    fn document_text_hint(&self) -> Option<String> {
        None
    }
    /// Toàn bộ văn bản, cho panel AI đọc theo từng đoạn.
    fn document_full_text(&self) -> Option<String> {
        self.document_text_hint()
    }
    /// Thay một đoạn chữ xuất hiện đúng một lần; phải hoàn tác được và không tự lưu.
    fn replace_text(&mut self, _find: &str, _with: &str) -> Result<(), String> {
        Err("Loại tài liệu này chưa hỗ trợ sửa".to_string())
    }
    /// Chèn chữ ngay trước hoặc sau một mốc xuất hiện đúng một lần; `\n` tạo đoạn mới.
    fn insert_text(&mut self, _anchor: &str, _before: bool, _text: &str) -> Result<(), String> {
        Err("Loại tài liệu này chưa hỗ trợ chèn".to_string())
    }
    /// Phác thảo cấu trúc tài liệu đang mở (tiêu đề đầu mục/đoạn đầu/slide đầu/trang) để agent
    /// định hướng trước khi đọc sâu. Mặc định: rỗng (chưa hỗ trợ).
    fn document_outline(&self) -> String {
        String::new()
    }
    /// Tìm theo từ khóa trong nội dung có cấu trúc của tài liệu đang mở; trả về các dòng kết
    /// quả đã giới hạn (vị trí + trích đoạn). Mặc định: rỗng (chưa hỗ trợ hoặc không có hit).
    fn search_active(&self, _query: &str) -> String {
        String::new()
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

/// Thông tin tài liệu đang mở để agent ngoài truy vấn qua pipe (`host.active_document`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ActiveDocumentInfo {
    pub kind: ModuleKind,
    pub title: String,
    pub path: Option<PathBuf>,
    pub dirty: bool,
}

pub struct TabEntry {
    pub id: TabId,
    pub module: Box<dyn NexDocumentModule>,
    /// Thư mục recovery riêng của tab (host cấp khi tạo tab qua opener/blank creator);
    /// `None` với tab tạo trực tiếp bằng `open_tab` (test/preview).
    pub recovery_dir: Option<PathBuf>,
    /// Khóa giữ `recovery_dir` trong suốt đời tab.
    recovery_lock: Option<std::fs::File>,
    /// Thư mục nhận lại từ lần chạy trước: không xóa khi còn bản chưa xử lý.
    recovery_adopted: bool,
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
    ai: ai::AiPanel,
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
            ai: ai::AiPanel::default(),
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
            recovery_lock: None,
            recovery_adopted: false,
            recovery_dir,
        });
        if let Some(tab) = self.tabs.last_mut() {
            tab.recovery_lock = tab.recovery_dir.as_deref().and_then(recovery::claim);
        }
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

    /// `<data_dir>/recovery/<kind>`.
    fn recovery_root(&self, kind: ModuleKind) -> Option<PathBuf> {
        let kind_slug = match kind {
            ModuleKind::Sheet => "sheet",
            ModuleKind::Deck => "deck",
            ModuleKind::Word => "word",
            ModuleKind::Pdf => "pdf",
        };
        Some(self.data_dir.as_ref()?.join("recovery").join(kind_slug))
    }

    /// Thư mục recovery riêng cho một tab sắp tạo, tạo sẵn trên đĩa. `None` khi host không có
    /// `data_dir` hoặc tạo thư mục thất bại.
    fn prepare_recovery_dir(&self, kind: ModuleKind, id: TabId) -> Option<PathBuf> {
        let dir = self.recovery_root(kind)?.join(recovery::unique_name(id.0));
        std::fs::create_dir_all(&dir).ok()?;
        Some(dir)
    }

    /// Mở một tab trống cho mỗi bản khôi phục còn sót của lần chạy trước. Trả về số tab đã mở.
    /// Loại chưa có blank creator hoặc mở lỗi thì giữ nguyên dữ liệu trên đĩa.
    pub fn open_recovery_tabs(&mut self, ctx: &egui::Context) -> usize {
        let mut opened = 0;
        for kind in [
            ModuleKind::Word,
            ModuleKind::Pdf,
            ModuleKind::Deck,
            ModuleKind::Sheet,
        ] {
            let Some(root) = self.recovery_root(kind) else {
                continue;
            };
            if !self.blank_creators.contains_key(&kind) {
                continue;
            }
            for (dir, lock) in recovery::orphans(&root) {
                let id = self.alloc_tab_id();
                let Some(creator) = self.blank_creators.get(&kind) else {
                    continue;
                };
                let Ok(module) = creator(ctx, Some(&dir)) else {
                    continue;
                };
                self.open_tab_with_id(id, module, None);
                if let Some(tab) = self.tabs.last_mut() {
                    tab.recovery_dir = Some(dir);
                    tab.recovery_lock = Some(lock);
                    tab.recovery_adopted = true;
                    opened += 1;
                }
            }
        }
        if opened > 0 {
            self.notice = Some(
                "Có bản chưa lưu từ lần trước. Word và PowerPoint: mở File › Recover trong tab vừa tạo."
                    .to_string(),
            );
        }
        opened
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

    pub fn open_ai_settings(&mut self) {
        self.open_settings_modal();
        self.settings_modal.tab = settings_modal::SettingsTab::Ai;
    }

    pub fn open_tools_settings(&mut self) {
        self.open_settings_modal();
        self.settings_modal.tab = settings_modal::SettingsTab::Tools;
    }

    pub fn settings(&self) -> &HostSettings {
        &self.settings
    }

    /// Thông tin tài liệu của tab đang hoạt động (cho agent ngoài qua pipe), nếu có tab.
    pub fn active_document_info(&self) -> Option<ActiveDocumentInfo> {
        let tab = self.tabs.get(self.active_index)?;
        Some(ActiveDocumentInfo {
            kind: tab.module.kind(),
            title: tab.module.title().to_string(),
            path: tab.module.file_path().map(|p| p.to_path_buf()),
            dirty: tab.module.is_dirty(),
        })
    }

    /// Văn bản rút gọn của tài liệu đang hoạt động (cho agent ngoài qua pipe), nếu module hỗ trợ.
    pub fn read_active_text(&self) -> Option<String> {
        self.tabs
            .get(self.active_index)?
            .module
            .document_text_hint()
    }

    /// Phác thảo cấu trúc của tài liệu đang hoạt động (cho agent ngoài qua pipe).
    pub fn active_outline(&self) -> String {
        self.tabs
            .get(self.active_index)
            .map(|t| t.module.document_outline())
            .unwrap_or_default()
    }

    /// Tìm theo từ khóa trong tài liệu đang hoạt động; trả về các dòng kết quả đã giới hạn.
    pub fn search_active_text(&self, query: &str) -> String {
        self.tabs
            .get(self.active_index)
            .map(|t| t.module.search_active(query))
            .unwrap_or_default()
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
    ///    Ngược lại, `raw.dropped_files` được giữ nguyên để `active_tab.module.raw_input_hook` xử lý.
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
}

#[cfg(test)]
mod tests;
