//! Adapter cho GridCraft (`SheetApp`): một `SheetApp` = một tab = một workbook.
//! Host sở hữu tệp (mở/lưu/đóng), nên tắt title bar và File tab của GridCraft.
mod prefs;
mod print;

use std::cell::RefCell;
use std::collections::BTreeMap;
use std::path::{Path, PathBuf};
use std::rc::Rc;

use gridcraft_engine::Session;
use gridcraft_engine::io::FileKind;
use gridcraft_ui_egui::{Chrome, Services, SheetApp};
use nexoffice_host::{ModuleKind, NexDocumentModule, SaveOutcome};

pub use print::finish_pending_jobs as finish_pending_print_jobs;

/// Xuất trang 1 của bảng tính tại `path` ra PDF trong bộ nhớ để host dựng ảnh xem trước Trang chủ.
#[cfg(not(target_arch = "wasm32"))]
pub fn render_sheet_preview_pdf(path: &Path) -> Option<Vec<u8>> {
    const MAX_FILE_BYTES: u64 = 64 * 1024 * 1024;
    let meta = std::fs::metadata(path).ok()?;
    if !meta.is_file() || meta.len() == 0 || meta.len() > MAX_FILE_BYTES {
        return None;
    }
    let name = path.file_name()?.to_string_lossy();
    let bytes = std::fs::read(path).ok()?;
    let (wb, _) = gridcraft_engine::io::open_bytes(&name, &bytes).ok()?;
    let opts = gridcraft_engine::cmd::print::PrintOptions::default();
    let lays = gridcraft_engine::cmd::print::layouts(&wb, &opts);
    let pdf = gridcraft_engine::cmd::print::render_pdf(&wb, &lays, &name, "").ok()?;
    (pdf.pages > 0).then_some(pdf.bytes)
}

pub struct SheetModule {
    app: SheetApp,
    title: String,
    path: Option<PathBuf>,
    shared_ctx_bound: bool,
}

/// Đọc clipboard hệ thống qua handle dùng chung (khởi tạo lười khi sử dụng lần đầu).
fn read_clipboard<T>(
    handle: &RefCell<Option<arboard::Clipboard>>,
    read: impl FnOnce(&mut arboard::Clipboard) -> Result<T, arboard::Error>,
) -> Option<T> {
    let mut clipboard = handle.try_borrow_mut().ok()?;
    if clipboard.is_none() {
        *clipboard = arboard::Clipboard::new().ok();
    }
    read(clipboard.as_mut()?).ok()
}

/// Dịch vụ nền tảng cho GridCraft trong NexOffice: hộp thoại tệp, clipboard hệ thống (HTML/text/ảnh),
/// và tìm kiếm/in ấn cục bộ (ngoại tuyến, không mạng).
pub fn default_services() -> Services {
    // Giữ handle clipboard sống để X11/Wayland phục vụ dữ liệu sau khi copy.
    let clipboard: Rc<RefCell<Option<arboard::Clipboard>>> = Rc::default();
    let (html_clipboard, text_clipboard, image_clipboard) =
        (clipboard.clone(), clipboard.clone(), clipboard.clone());
    Services {
        copy_html: Some(Box::new(move |html, text| {
            let mut clipboard = clipboard
                .try_borrow_mut()
                .map_err(|_| "clipboard đang bận".to_string())?;
            if clipboard.is_none() {
                *clipboard = Some(arboard::Clipboard::new().map_err(|e| e.to_string())?);
            }
            clipboard
                .as_mut()
                .ok_or_else(|| "clipboard không khả dụng".to_string())?
                .set_html(html, Some(text))
                .map_err(|e| e.to_string())
        })),
        paste_html: Some(Box::new(move || {
            read_clipboard(&html_clipboard, |clipboard| clipboard.get().html())
        })),
        paste_text: Some(Box::new(move || {
            read_clipboard(&text_clipboard, |clipboard| clipboard.get_text())
        })),
        paste_image: Some(Box::new(move || {
            let image = read_clipboard(&image_clipboard, |clipboard| clipboard.get_image())?;
            image::RgbaImage::from_raw(
                u32::try_from(image.width).ok()?,
                u32::try_from(image.height).ok()?,
                image.bytes.into_owned(),
            )
        })),
        pick_open: Some(Box::new(|| {
            nexoffice_host::with_parent_frame(|frame| {
                let mut dialog = rfd::FileDialog::new()
                    .add_filter(
                        "Bảng tính",
                        &[
                            "xlsx", "xlsm", "xls", "xlsb", "ods", "csv", "tsv", "txt", "slk",
                            "json",
                        ],
                    )
                    .add_filter("Excel Workbook", &["xlsx", "xlsm"])
                    .add_filter("Excel 97-2003 (.xls)", &["xls"])
                    .add_filter("OpenDocument Spreadsheet (.ods)", &["ods"])
                    .add_filter("CSV", &["csv"]);
                if let Some(parent) = frame {
                    dialog = dialog.set_parent(parent);
                }
                dialog
                    .pick_file()
                    .and_then(|p| p.to_str().map(str::to_string))
            })
        })),
        pick_picture: Some(Box::new(|| {
            nexoffice_host::with_parent_frame(|frame| {
                let mut dialog =
                    rfd::FileDialog::new().add_filter("Ảnh (PNG, JPEG)", &["png", "jpg", "jpeg"]);
                if let Some(parent) = frame {
                    dialog = dialog.set_parent(parent);
                }
                dialog
                    .pick_file()
                    .and_then(|p| p.to_str().map(str::to_string))
            })
        })),
        pick_save: Some(Box::new(|suggested: &str| {
            let path = Path::new(suggested);
            let stem = path
                .file_stem()
                .and_then(std::ffi::OsStr::to_str)
                .unwrap_or("Book1")
                .to_string();
            const TYPES: [(&str, &str); 5] = [
                ("Excel Workbook (.xlsx)", "xlsx"),
                ("CSV UTF-8 (.csv)", "csv"),
                ("Web Page (.html)", "html"),
                ("PDF (.pdf)", "pdf"),
                ("GridCraft Workbook (.json)", "json"),
            ];
            let ext = path
                .extension()
                .and_then(std::ffi::OsStr::to_str)
                .map(str::to_ascii_lowercase)
                .filter(|e| TYPES.iter().any(|(_, x)| x == e))
                .unwrap_or_else(|| "xlsx".to_string());
            nexoffice_host::with_parent_frame(|frame| {
                let mut dialog = rfd::FileDialog::new().set_file_name(format!("{stem}.{ext}"));
                for (label, x) in TYPES
                    .iter()
                    .filter(|(_, x)| *x == ext)
                    .chain(TYPES.iter().filter(|(_, x)| *x != ext))
                {
                    dialog = dialog.add_filter(*label, &[*x]);
                }
                if let Some(parent) = frame {
                    dialog = dialog.set_parent(parent);
                }
                dialog
                    .save_file()
                    .and_then(|p| p.to_str().map(str::to_string))
            })
        })),
        printers: Some(print::discover()),
        print_native: Some(print::submit()),
        ..Services::default()
    }
}

impl SheetModule {
    pub fn from_app(app: SheetApp, title: String, path: Option<PathBuf>) -> Self {
        Self {
            app,
            title,
            path,
            shared_ctx_bound: false,
        }
    }

    fn embedded_app(services: Services) -> SheetApp {
        let mut app = SheetApp::new(Session::new(), services);
        // Host làm chủ tệp: không vẽ title bar và File tab (Backstage) của GridCraft.
        app.chrome = Chrome {
            title_bar: false,
            file_tab: false,
        };
        prefs::load_prefs(&mut app);
        if let Some(discover) = &app.services.printers {
            app.printing.refresh(discover);
        }
        app
    }

    /// Mở một tệp bảng tính (`.xlsx`, `.xlsm`, `.xls`, `.ods`, `.csv`...).
    /// Tệp không hỗ trợ, hỏng hoặc cần mật khẩu trả về `Err(String)` rõ ràng mà không panic.
    pub fn open(path: &Path, services: Services) -> Result<Self, String> {
        let path_str = path.to_str().ok_or("Đường dẫn tệp không phải UTF-8")?;
        if FileKind::from_path(path_str).is_none() {
            return Err(format!(
                "Định dạng bảng tính không được hỗ trợ: {}",
                path.display()
            ));
        }
        let mut app = Self::embedded_app(services);
        app.open_path(path_str);
        if app.session.documents().is_empty() {
            if app
                .dialog
                .as_ref()
                .is_some_and(|d| d.name() == "openPassword")
            {
                return Err(format!("Tệp được bảo vệ bằng mật khẩu: {}", path.display()));
            }
            let reason = app.message.take().map(|(_, text)| text);
            return Err(reason.unwrap_or_else(|| format!("Không mở được tệp: {}", path.display())));
        }
        let mut module = Self {
            app,
            title: String::new(),
            path: None,
            shared_ctx_bound: false,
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
            shared_ctx_bound: false,
        };
        module.sync();
        module
    }

    fn sync(&mut self) {
        self.title = self.app.current_title();
        self.path = self.app.current_path().map(PathBuf::from);
    }

    fn active_workbook(&self) -> Option<std::sync::Arc<gridcraft_engine::model::Workbook>> {
        self.app.session.active().map(|doc| doc.wb.clone())
    }

    /// Ô không rỗng của một sheet theo thứ tự hàng-cột, kèm giá trị hiển thị đã gộp
    /// khoảng trắng trong ô thành một dòng để một ô luôn nằm trọn trong một dòng đọc.
    fn sheet_entries(
        sheet: &gridcraft_engine::model::Sheet,
    ) -> BTreeMap<gridcraft_engine::core::CellRef, String> {
        let mut entries = BTreeMap::new();
        for (addr, _) in sheet.cells.iter() {
            let text = sheet.value(addr).display().replace(['\n', '\r', '\t'], " ");
            if !text.is_empty() {
                entries.insert(addr, text);
            }
        }
        for (addr, value) in &sheet.spill {
            entries
                .entry(*addr)
                .or_insert_with(|| value.display().replace(['\n', '\r', '\t'], " "));
        }
        entries.retain(|_, text| !text.is_empty());
        entries
    }

    /// Mỗi dòng một hàng: các ô `A1=giá trị` nối bằng tab, giữ nguyên địa chỉ ô thưa.
    fn sheet_lines(
        entries: &BTreeMap<gridcraft_engine::core::CellRef, String>,
    ) -> Vec<String> {
        let mut lines = Vec::new();
        let mut row: Option<u32> = None;
        let mut parts: Vec<String> = Vec::new();
        for (addr, text) in entries {
            if row != Some(addr.row) {
                if !parts.is_empty() {
                    lines.push(parts.join("\t"));
                    parts.clear();
                }
                row = Some(addr.row);
            }
            parts.push(format!("{}={text}", addr.a1()));
        }
        if !parts.is_empty() {
            lines.push(parts.join("\t"));
        }
        lines
    }

    /// Toàn bộ workbook dạng văn bản: mỗi sheet có dữ liệu mở đầu bằng `[Sheet: tên]`.
    fn workbook_text(&self) -> String {
        let Some(wb) = self.active_workbook() else {
            return String::new();
        };
        let mut sections = Vec::new();
        for sheet in &wb.sheets {
            let entries = Self::sheet_entries(sheet);
            if entries.is_empty() {
                continue;
            }
            let mut section = format!("[Sheet: {}]", sheet.name);
            for line in Self::sheet_lines(&entries) {
                section.push('\n');
                section.push_str(&line);
            }
            sections.push(section);
        }
        sections.join("\n")
    }
}

fn map_save_result(result: Result<bool, String>) -> SaveOutcome {
    match result {
        Ok(true) => SaveOutcome::Saved,
        Ok(false) => SaveOutcome::Pending,
        Err(e) => SaveOutcome::Failed(e),
    }
}

impl Drop for SheetModule {
    fn drop(&mut self) {
        prefs::save_prefs(&self.app);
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
        if !self.shared_ctx_bound {
            self.app.use_shared_context(ctx);
            self.shared_ctx_bound = true;
        }
        self.app.logic(ctx);
        self.sync();
    }
    fn ui(&mut self, ui: &mut egui::Ui) {
        self.app.ui(ui);
    }
    fn save(&mut self, _ctx: &egui::Context) -> SaveOutcome {
        let result = self.app.save_active();
        self.sync();
        map_save_result(result)
    }
    fn save_as(&mut self, _ctx: &egui::Context) -> SaveOutcome {
        let result = self.app.save_as_active();
        self.sync();
        map_save_result(result)
    }
    fn export_pdf(&mut self, _ctx: &egui::Context, path: &std::path::Path) -> SaveOutcome {
        match self
            .app
            .run("file.exportPdf", serde_json::json!({"path": path}))
        {
            Ok(_) => SaveOutcome::Saved,
            Err(e) => SaveOutcome::Failed(e),
        }
    }
    fn document_text_hint(&self) -> Option<String> {
        let text = self.workbook_text();
        if text.is_empty() {
            None
        } else {
            Some(text.chars().take(8000).collect())
        }
    }
    fn document_full_text(&self) -> Option<String> {
        let text = self.workbook_text();
        (!text.is_empty()).then_some(text)
    }
    fn document_outline(&self) -> String {
        let Some(wb) = self.active_workbook() else {
            return String::new();
        };
        let active = wb.active_sheet();
        let mut lines = Vec::new();
        for (idx, sheet) in wb.sheets.iter().enumerate() {
            if lines.len() >= 60 {
                break;
            }
            let mut line = format!("S{idx}: {}", sheet.name);
            if idx == active {
                line.push_str(" *");
            }
            if let Some(range) = sheet.used_range() {
                line.push_str(&format!(" [{}]", range.a1()));
            }
            let entries = Self::sheet_entries(sheet);
            if let Some(first) = Self::sheet_lines(&entries).into_iter().next() {
                line.push(' ');
                line.push_str(&first);
            }
            lines.push(line);
        }
        lines.join("\n")
    }
    fn search_active(&self, query: &str) -> String {
        let needle: Vec<char> = query.trim().to_lowercase().chars().collect();
        if needle.is_empty() {
            return String::new();
        }
        let Some(wb) = self.active_workbook() else {
            return String::new();
        };
        let mut hits = Vec::new();
        let mut total = 0usize;
        'outer: for sheet in &wb.sheets {
            for (addr, text) in Self::sheet_entries(sheet) {
                let lower: Vec<char> = text.chars().flat_map(|c| c.to_lowercase()).collect();
                let Some(pos) = lower
                    .windows(needle.len())
                    .position(|w| w == needle.as_slice())
                else {
                    continue;
                };
                let start = pos.saturating_sub(60);
                let excerpt: String = text.chars().skip(start).take(200).collect();
                let line = format!("{}!{}: {}", sheet.name, addr.a1(), excerpt);
                total += line.chars().count();
                hits.push(line);
                if hits.len() >= 20 || total >= 8000 {
                    break 'outer;
                }
            }
        }
        hits.join("\n")
    }
    fn save_pending(&self) -> bool {
        self.app.save_pending()
    }
    fn needs_background_logic(&self) -> bool {
        self.app.ui.autosave
            || self.app.printing.busy()
            || self.app.printing.discovering()
            || self.app.save_pending()
            || !self.app.fonts_ready
    }
    fn raw_input_hook(&mut self, ctx: &egui::Context, raw: &mut egui::RawInput) {
        self.app.raw_input_hook(ctx, raw);
    }
    fn set_language(&mut self, pref: &str) {
        let trimmed = pref.trim();
        let lang = if trimmed.is_empty() || trimmed.eq_ignore_ascii_case("auto") {
            gridcraft_ui_egui::i18n::Language::system()
        } else {
            gridcraft_ui_egui::i18n::Language::parse(trimmed)
                .unwrap_or(gridcraft_ui_egui::i18n::Language::En)
        };
        self.app.ui.language = lang;
        prefs::save_prefs(&self.app);
    }
    fn set_theme(&mut self, pref: &str, dark: bool) {
        match pref {
            "system" => {
                self.app.ui.system_theme = true;
                self.app.ui.dark = dark;
            }
            "dark" => {
                self.app.ui.system_theme = false;
                self.app.ui.dark = true;
            }
            "light" => {
                self.app.ui.system_theme = false;
                self.app.ui.dark = false;
            }
            _ => {}
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::atomic::{AtomicU64, Ordering};

    struct TempDir(PathBuf);

    impl TempDir {
        fn new(prefix: &str) -> Result<Self, String> {
            static SEQ: AtomicU64 = AtomicU64::new(0);
            let id = SEQ.fetch_add(1, Ordering::Relaxed);
            let path = std::env::temp_dir().join(format!("{prefix}-{}-{id}", std::process::id()));
            let _ = std::fs::remove_dir_all(&path);
            std::fs::create_dir_all(&path).map_err(|e| e.to_string())?;
            Ok(Self(path))
        }

        fn join(&self, name: &str) -> PathBuf {
            self.0.join(name)
        }
    }

    impl Drop for TempDir {
        fn drop(&mut self) {
            let _ = std::fs::remove_dir_all(&self.0);
        }
    }

    fn test_services(pick_result: Option<PathBuf>) -> Services {
        Services {
            pick_save: Some(Box::new(move |_| {
                pick_result
                    .as_ref()
                    .and_then(|p| p.to_str().map(str::to_string))
            })),
            ..Services::default()
        }
    }

    #[test]
    fn open_csv_succeeds_and_reads_cells() -> Result<(), String> {
        let dir = TempDir::new("nexoffice-sheet-csv")?;
        let csv_path = dir.join("sales.csv");
        std::fs::write(&csv_path, "Item,Amount\nApples,42\n").map_err(|e| e.to_string())?;

        let module = SheetModule::open(&csv_path, Services::default())?;
        assert_eq!(module.kind(), ModuleKind::Sheet);
        assert_eq!(module.file_path(), Some(csv_path.as_path()));
        assert!(!module.is_dirty());
        let doc = module
            .app
            .session
            .active()
            .ok_or_else(|| "missing active workbook".to_string())?;
        let sheet = doc
            .wb
            .active()
            .ok_or_else(|| "missing active sheet".to_string())?;
        assert_eq!(
            sheet
                .value(gridcraft_engine::core::CellRef::new(0, 0))
                .display(),
            "Item"
        );
        assert_eq!(
            sheet
                .value(gridcraft_engine::core::CellRef::new(1, 1))
                .display(),
            "42"
        );
        Ok(())
    }

    #[test]
    fn document_text_outline_and_search_cover_csv_cells() -> Result<(), String> {
        let dir = TempDir::new("nexoffice-sheet-ai-read")?;
        let csv_path = dir.join("sales.csv");
        std::fs::write(&csv_path, "Item,Amount\nApples,42\nBananas,7\n")
            .map_err(|e| e.to_string())?;

        let module = SheetModule::open(&csv_path, Services::default())?;
        let hint = module
            .document_text_hint()
            .ok_or_else(|| "missing text hint".to_string())?;
        assert!(hint.contains("Apples") && hint.contains("Amount"), "{hint}");
        let full = module
            .document_full_text()
            .ok_or_else(|| "missing full text".to_string())?;
        assert!(full.contains("B2=42"), "{full}");
        let outline = module.document_outline();
        assert!(
            outline.contains("S0:") && outline.contains("A1:B3"),
            "{outline}"
        );
        let hits = module.search_active("apples");
        assert!(hits.contains("A2") && hits.contains("Apples"), "{hits}");
        assert!(module.search_active("").is_empty());

        let blank = SheetModule::new_blank(Services::default());
        assert!(blank.document_text_hint().is_none());
        assert!(blank.document_full_text().is_none());
        assert!(blank.document_outline().contains("S0:"));
        assert!(blank.search_active("x").is_empty());
        Ok(())
    }

    #[test]
    fn new_blank_save_as_and_reopen_xlsx_roundtrip() -> Result<(), String> {
        let dir = TempDir::new("nexoffice-sheet-xlsx")?;
        let target = dir.join("budget.xlsx");
        let ctx = egui::Context::default();

        let mut module = SheetModule::new_blank(test_services(Some(target.clone())));
        assert_eq!(module.file_path(), None);
        module
            .app
            .run(
                "cell.set",
                serde_json::json!({"cell": "A1", "input": "NexOffice"}),
            )
            .map_err(|e| e.to_string())?;
        assert!(module.is_dirty());

        // Untitled workbook triggers Save As via Services::pick_save on save().
        assert_eq!(module.save(&ctx), SaveOutcome::Saved);
        assert_eq!(module.file_path(), Some(target.as_path()));
        assert!(!module.is_dirty());
        assert!(target.exists());

        // Reopen the saved .xlsx and verify contents.
        let reopened = SheetModule::open(&target, Services::default())?;
        let doc = reopened
            .app
            .session
            .active()
            .ok_or_else(|| "missing reopened workbook".to_string())?;
        let sheet = doc
            .wb
            .active()
            .ok_or_else(|| "missing reopened sheet".to_string())?;
        assert_eq!(
            sheet
                .value(gridcraft_engine::core::CellRef::new(0, 0))
                .display(),
            "NexOffice"
        );

        // Explicit save_as() writes to a new path.
        let copy_path = dir.join("budget_copy.xlsx");
        let mut module = SheetModule::open(&target, test_services(Some(copy_path.clone())))?;
        assert_eq!(module.save_as(&ctx), SaveOutcome::Saved);
        assert_eq!(module.file_path(), Some(copy_path.as_path()));
        assert!(copy_path.exists());
        Ok(())
    }

    #[test]
    fn save_outcomes_cover_missing_picker_cancel_and_save_loss_pending() -> Result<(), String> {
        let dir = TempDir::new("nexoffice-sheet-pending")?;
        let ctx = egui::Context::default();

        // No pick_save service -> Failed cleanly.
        let mut no_picker = SheetModule::new_blank(Services::default());
        assert!(matches!(no_picker.save(&ctx), SaveOutcome::Failed(_)));

        // Cancelled pick_save -> Pending (not Failed) without polluting error state.
        let mut cancelled = SheetModule::new_blank(test_services(None));
        cancelled
            .app
            .run("cell.set", serde_json::json!({"cell": "A1", "input": "1"}))
            .map_err(|e| e.to_string())?;
        assert_eq!(cancelled.save(&ctx), SaveOutcome::Pending);
        assert!(!cancelled.save_pending());
        assert!(cancelled.is_dirty());

        // Save held by in-tab saveLoss confirmation -> Pending and save_pending() == true.
        let target = dir.join("excluded.xlsx");
        let mut held = SheetModule::new_blank(test_services(Some(target.clone())));
        held.app
            .run("file.save", serde_json::json!({"path": target}))
            .map_err(|e| e.to_string())?;
        held.app
            .run(
                "pageLayout.pageSetup",
                serde_json::json!({"excluded": true}),
            )
            .map_err(|e| e.to_string())?;
        assert!(held.is_dirty());
        assert_eq!(held.save(&ctx), SaveOutcome::Pending);
        assert!(held.save_pending());
        Ok(())
    }

    #[test]
    fn invalid_missing_and_corrupt_files_return_clear_errors() -> Result<(), String> {
        let dir = TempDir::new("nexoffice-sheet-err")?;

        // Missing file
        let missing = dir.join("does_not_exist.xlsx");
        assert!(SheetModule::open(&missing, Services::default()).is_err());

        // Unsupported extension
        let exe = dir.join("program.exe");
        std::fs::write(&exe, b"MZ\x90\x00").map_err(|e| e.to_string())?;
        assert!(SheetModule::open(&exe, Services::default()).is_err());

        // Corrupt binary .xlsx (ZIP magic + garbage)
        let bad_xlsx = dir.join("corrupt.xlsx");
        std::fs::write(&bad_xlsx, b"PK\x03\x04corrupt_zip_payload").map_err(|e| e.to_string())?;
        assert!(SheetModule::open(&bad_xlsx, Services::default()).is_err());

        // Corrupt .ods
        let bad_ods = dir.join("corrupt.ods");
        std::fs::write(&bad_ods, b"not an ods zip").map_err(|e| e.to_string())?;
        assert!(SheetModule::open(&bad_ods, Services::default()).is_err());

        // Corrupt .xls (CFB signature without Workbook stream)
        let bad_xls = dir.join("corrupt.xls");
        std::fs::write(&bad_xls, b"\xD0\xCF\x11\xE0\xA1\xB1\x1A\xE1not_a_workbook")
            .map_err(|e| e.to_string())?;
        assert!(SheetModule::open(&bad_xls, Services::default()).is_err());
        Ok(())
    }

    #[test]
    fn prefs_roundtrip_and_platform_config_dir() -> Result<(), String> {
        let dir = TempDir::new("nexoffice-sheet-prefs")?;
        // `SheetModule` implements `Drop`, so `app` cannot be moved out: borrow it from a live module.
        let mut module = SheetModule::new_blank(Services::default());
        let app = &mut module.app;
        app.ui.autosave = true;
        app.ui.highlight_active_row = true;
        app.session.prefs.formula_bar = false;
        prefs::save_prefs_to(app, &dir.0);

        let mut loaded_module = SheetModule::new_blank(Services::default());
        let loaded = &mut loaded_module.app;
        prefs::load_prefs_from(loaded, &dir.0);
        assert!(loaded.ui.autosave);
        assert!(loaded.ui.highlight_active_row);
        assert!(!loaded.session.prefs.formula_bar);

        let env = |key: &str| match key {
            "LOCALAPPDATA" => Some(std::ffi::OsString::from(r"C:\Users\Test\AppData\Local")),
            _ => None,
        };
        assert_eq!(
            prefs::config_dir_for("windows", &env),
            Some(PathBuf::from(
                r"C:\Users\Test\AppData\Local\NexOffice\sheet"
            ))
        );
        Ok(())
    }

    #[test]
    fn shared_context_preserves_sibling_tab_fonts() {
        let ctx = egui::Context::default();
        gridcraft_ui_egui::framework::install_headless(&ctx);
        gridcraft_ui_egui::SheetApp::setup_context(&ctx, false);
        // egui 0.37 initializes fonts on the first pass before `ctx.fonts(...)` can be read.
        let mut init_out = ctx.run_ui(egui::RawInput::default(), |_ui| {});
        init_out.textures_delta.clear();

        // Simulate a sibling module (e.g. WordCraft) registering a custom `semibold` family.
        let mut defs = ctx.fonts(|f| f.definitions().clone());
        let semibold_family = egui::FontFamily::Name("semibold".into());
        let prop_chain = defs
            .families
            .get(&egui::FontFamily::Proportional)
            .cloned()
            .unwrap_or_default();
        defs.families.insert(semibold_family.clone(), prop_chain);
        ctx.set_fonts(defs);

        let mut sheet = SheetModule::new_blank(Services::default());
        let _ = ctx.run_logic(&egui::RawInput::default(), |c| sheet.logic(c));

        assert!(
            ctx.fonts(|f| f.definitions().families.contains_key(&semibold_family)),
            "SheetModule::logic must not clobber sibling tab font families on shared Context"
        );
        assert!(
            sheet.app.fonts_ready,
            "shared Context with pre-installed fonts should be immediately ready"
        );
    }
}
