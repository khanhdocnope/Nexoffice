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
mod host_files;
mod host_session;
mod host_settings;
mod host_tabs;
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

#[cfg(test)]
mod tests;
