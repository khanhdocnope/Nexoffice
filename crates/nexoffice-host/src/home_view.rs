//! Màn hình Home Hub 2 cột của NexOffice: thanh bên (Gần đây + Thư mục ghim),
//! 4 thẻ tạo nhanh tài liệu, bộ lọc loại tệp, tìm kiếm và lưới/danh sách xem trước.

use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::sync::mpsc::{self, Receiver, Sender};
use std::time::{Instant, SystemTime};

use egui::{
    Align2, Color32, ColorImage, CornerRadius, FontId, Rect, Response, Sense, Stroke,
    TextureHandle, TextureOptions, pos2, vec2,
};

use crate::persistence::{HomeStart, HomeViewPref};
use crate::{ModuleKind, NexHostState, tab_strip};

const SIDEBAR_WIDTH: f32 = 204.0;
const CACHE_TTL_SECS: u64 = 2;

/// Hàm sinh ảnh xem trước cho tệp (chạy trên luồng nền để không làm khựng giao diện).
pub type ThumbnailProviderFn = Arc<dyn Fn(&Path) -> Option<ColorImage> + Send + Sync + 'static>;

enum ThumbState {
    Pending,
    Ready(TextureHandle),
    Unavailable,
}

struct ThumbWorker {
    tx: Sender<PathBuf>,
    rx: Receiver<(PathBuf, Option<ColorImage>)>,
}

impl ThumbWorker {
    fn new(provider: ThumbnailProviderFn, ctx: egui::Context) -> Self {
        let (job_tx, job_rx) = mpsc::channel::<PathBuf>();
        let (res_tx, res_rx) = mpsc::channel::<(PathBuf, Option<ColorImage>)>();
        let _ = std::thread::Builder::new()
            .name("nexoffice-thumbs".into())
            .spawn(move || {
                while let Ok(path) = job_rx.recv() {
                    let img = provider(&path);
                    if res_tx.send((path, img)).is_err() {
                        break;
                    }
                    ctx.request_repaint();
                }
            });
        Self {
            tx: job_tx,
            rx: res_rx,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum HomeSource {
    Recent,
    Folder(usize),
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum HomeFilter {
    All,
    Kind(ModuleKind),
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum HomeViewMode {
    Grid,
    List,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct HomeEntry {
    pub path: PathBuf,
    pub name: String,
    pub kind: ModuleKind,
    pub source_label: String,
    pub modified: Option<SystemTime>,
}

pub(crate) struct HomeState {
    pub source: HomeSource,
    pub folders: Vec<PathBuf>,
    pub search: String,
    pub filter: HomeFilter,
    pub view_mode: HomeViewMode,
    cached_folder: Option<(PathBuf, Instant, Vec<HomeEntry>)>,
    thumb_provider: Option<ThumbnailProviderFn>,
    thumb_worker: Option<ThumbWorker>,
    thumbs: HashMap<PathBuf, ThumbState>,
}

impl Default for HomeState {
    fn default() -> Self {
        let mut folders = Vec::new();
        if let Some(docs) = default_documents_dir() {
            folders.push(docs);
        }
        Self {
            // Mặc định mở tab "Gần đây" khi mới vào Trang chủ.
            source: HomeSource::Recent,
            folders,
            search: String::new(),
            filter: HomeFilter::All,
            view_mode: HomeViewMode::Grid,
            cached_folder: None,
            thumb_provider: None,
            thumb_worker: None,
            thumbs: HashMap::new(),
        }
    }
}

impl HomeState {
    pub fn set_thumbnail_provider(&mut self, provider: ThumbnailProviderFn) {
        self.thumb_provider = Some(provider);
        self.thumb_worker = None;
        self.thumbs.clear();
    }

    pub fn apply_preferences(&mut self, start: HomeStart, view: HomeViewPref) {
        self.source = match start {
            HomeStart::Recent => HomeSource::Recent,
            HomeStart::FirstFolder if !self.folders.is_empty() => HomeSource::Folder(0),
            HomeStart::FirstFolder => HomeSource::Recent,
        };
        self.view_mode = match view {
            HomeViewPref::Grid => HomeViewMode::Grid,
            HomeViewPref::List => HomeViewMode::List,
        };
    }

    pub fn set_folders(&mut self, folders: Vec<PathBuf>, start: HomeStart) {
        self.folders = folders;
        if self.folders.is_empty()
            && let Some(docs) = default_documents_dir()
        {
            self.folders.push(docs);
        }
        self.source = match start {
            HomeStart::Recent => HomeSource::Recent,
            HomeStart::FirstFolder if !self.folders.is_empty() => HomeSource::Folder(0),
            HomeStart::FirstFolder => HomeSource::Recent,
        };
        self.cached_folder = None;
    }

    pub fn add_folder(&mut self, dir: PathBuf) -> bool {
        if let Some(existing) = self.folders.iter().position(|p| p == &dir) {
            self.source = HomeSource::Folder(existing);
            return false;
        }
        self.folders.push(dir);
        self.source = HomeSource::Folder(self.folders.len().saturating_sub(1));
        self.cached_folder = None;
        true
    }

    pub fn remove_folder(&mut self, idx: usize) -> bool {
        if idx >= self.folders.len() {
            return false;
        }
        self.folders.remove(idx);
        self.source = match self.source {
            HomeSource::Folder(cur) if cur == idx => HomeSource::Recent,
            HomeSource::Folder(cur) if cur > idx => HomeSource::Folder(cur - 1),
            other => other,
        };
        self.cached_folder = None;
        true
    }

    fn poll_thumbnails(&mut self, ctx: &egui::Context) {
        let Some(worker) = self.thumb_worker.as_ref() else {
            return;
        };
        while let Ok((path, maybe_img)) = worker.rx.try_recv() {
            match maybe_img {
                Some(img) => {
                    let key = format!("nexoffice-thumb-{}", path.display());
                    let handle = ctx.load_texture(key, img, TextureOptions::LINEAR);
                    self.thumbs.insert(path, ThumbState::Ready(handle));
                }
                None => {
                    self.thumbs.insert(path, ThumbState::Unavailable);
                }
            }
        }
    }

    fn request_thumbnail(&mut self, ctx: &egui::Context, path: &Path) -> Option<&TextureHandle> {
        if !self.thumbs.contains_key(path) {
            if let Some(provider) = self.thumb_provider.clone() {
                if self.thumb_worker.is_none() {
                    self.thumb_worker = Some(ThumbWorker::new(provider, ctx.clone()));
                }
                if let Some(worker) = self.thumb_worker.as_ref()
                    && worker.tx.send(path.to_path_buf()).is_ok()
                {
                    self.thumbs.insert(path.to_path_buf(), ThumbState::Pending);
                } else {
                    self.thumbs
                        .insert(path.to_path_buf(), ThumbState::Unavailable);
                }
            } else {
                return None;
            }
        }
        match self.thumbs.get(path) {
            Some(ThumbState::Ready(tex)) => Some(tex),
            _ => None,
        }
    }

    fn folder_entries(&mut self, dir: &Path) -> Vec<HomeEntry> {
        if let Some((cached_dir, scanned_at, entries)) = &self.cached_folder
            && cached_dir == dir
            && scanned_at.elapsed().as_secs() < CACHE_TTL_SECS
        {
            return entries.clone();
        }
        let entries = scan_folder(dir);
        self.cached_folder = Some((dir.to_path_buf(), Instant::now(), entries.clone()));
        entries
    }
}

#[derive(Default)]
pub(crate) struct HomeActions {
    pub open_path: Option<PathBuf>,
    pub open_picker: bool,
    pub new_kind: Option<ModuleKind>,
    pub add_folder: bool,
}

/// Tìm thư mục Documents mặc định của hệ điều hành nếu tồn tại.
pub(crate) fn default_documents_dir() -> Option<PathBuf> {
    #[cfg(target_os = "windows")]
    let home = std::env::var_os("USERPROFILE");
    #[cfg(not(target_os = "windows"))]
    let home = std::env::var_os("HOME");

    home.filter(|v| !v.is_empty())
        .map(|base| PathBuf::from(base).join("Documents"))
        .filter(|dir| dir.is_dir())
}

fn folder_display_name(dir: &Path) -> String {
    dir.file_name()
        .and_then(std::ffi::OsStr::to_str)
        .filter(|s| !s.is_empty())
        .map(str::to_string)
        .unwrap_or_else(|| dir.display().to_string())
}

/// Quét non-recursive các tệp tài liệu hợp lệ trong `dir`, sắp xếp mới nhất lên trước.
pub(crate) fn scan_folder(dir: &Path) -> Vec<HomeEntry> {
    let Ok(read_dir) = std::fs::read_dir(dir) else {
        return Vec::new();
    };
    let source_label = folder_display_name(dir);
    let mut entries = Vec::new();
    for item in read_dir.flatten() {
        let path = item.path();
        if !path.is_file() {
            continue;
        }
        let Some(kind) = NexHostState::route_extension(&path) else {
            continue;
        };
        let Some(name) = path
            .file_name()
            .and_then(std::ffi::OsStr::to_str)
            .map(str::to_string)
        else {
            continue;
        };
        let modified = item.metadata().ok().and_then(|m| m.modified().ok());
        entries.push(HomeEntry {
            path,
            name,
            kind,
            source_label: source_label.clone(),
            modified,
        });
    }
    entries.sort_by(|a, b| {
        b.modified
            .cmp(&a.modified)
            .then_with(|| a.name.cmp(&b.name))
    });
    entries
}

fn recent_entries(recent_files: &[PathBuf]) -> Vec<HomeEntry> {
    let mut out = Vec::new();
    for path in recent_files {
        let Some(kind) = NexHostState::route_extension(path) else {
            continue;
        };
        let name = path
            .file_name()
            .and_then(std::ffi::OsStr::to_str)
            .map(str::to_string)
            .unwrap_or_else(|| path.display().to_string());
        let source_label = path
            .parent()
            .map(folder_display_name)
            .unwrap_or_else(|| String::from("Recent"));
        let modified = std::fs::metadata(path).ok().and_then(|m| m.modified().ok());
        out.push(HomeEntry {
            path: path.clone(),
            name,
            kind,
            source_label,
            modified,
        });
    }
    out
}

pub(crate) fn format_relative_time(modified: Option<SystemTime>, is_en: bool) -> String {
    format_relative_time_from(SystemTime::now(), modified, is_en)
}

pub(crate) fn format_relative_time_from(
    now: SystemTime,
    modified: Option<SystemTime>,
    is_en: bool,
) -> String {
    let Some(modified) = modified else {
        return String::new();
    };
    let secs = now
        .duration_since(modified)
        .map(|d| d.as_secs())
        .unwrap_or(0);
    if secs < 60 {
        return if is_en { "Just now" } else { "Vừa xong" }.to_string();
    }
    let mins = secs / 60;
    if mins < 60 {
        return if is_en {
            format!("{mins} m ago")
        } else {
            format!("{mins} phút trước")
        };
    }
    let hours = mins / 60;
    if hours < 24 {
        return if is_en {
            format!("{hours} h ago")
        } else {
            format!("{hours} giờ trước")
        };
    }
    let days = hours / 24;
    if is_en {
        format!("{days} d ago")
    } else {
        format!("{days} ngày trước")
    }
}

pub(crate) fn filter_entries<'a>(
    entries: &'a [HomeEntry],
    search: &str,
    filter: HomeFilter,
) -> Vec<&'a HomeEntry> {
    let q = search.trim().to_ascii_lowercase();
    entries
        .iter()
        .filter(|e| match filter {
            HomeFilter::All => true,
            HomeFilter::Kind(k) => e.kind == k,
        })
        .filter(|e| q.is_empty() || e.name.to_ascii_lowercase().contains(&q))
        .collect()
}

struct HomePalette {
    dark: bool,
    sidebar_bg: Color32,
    canvas_bg: Color32,
    card_bg: Color32,
    card_hover: Color32,
    border: Color32,
    text_strong: Color32,
    text: Color32,
    text_muted: Color32,
    teal: Color32,
    teal_hover: Color32,
    teal_soft: Color32,
    teal_text: Color32,
    seg_active_bg: Color32,
    seg_active_text: Color32,
}

impl HomePalette {
    fn of(dark: bool) -> Self {
        if dark {
            Self {
                dark: true,
                sidebar_bg: Color32::from_rgb(0x1E, 0x23, 0x2B),
                canvas_bg: Color32::from_rgb(0x16, 0x1A, 0x20),
                card_bg: Color32::from_rgb(0x22, 0x28, 0x31),
                card_hover: Color32::from_rgb(0x2A, 0x31, 0x3C),
                border: Color32::from_rgb(0x30, 0x37, 0x44),
                text_strong: Color32::from_rgb(0xF1, 0xF5, 0xF9),
                text: Color32::from_rgb(0xCB, 0xD5, 0xE1),
                text_muted: Color32::from_rgb(0x94, 0xA3, 0xB8),
                teal: Color32::from_rgb(0x0F, 0x76, 0x6E),
                teal_hover: Color32::from_rgb(0x11, 0x8A, 0x80),
                teal_soft: Color32::from_rgb(0x18, 0x3A, 0x37),
                teal_text: Color32::from_rgb(0x5E, 0xEA, 0xD4),
                seg_active_bg: Color32::from_rgb(0xF1, 0xF5, 0xF9),
                seg_active_text: Color32::from_rgb(0x0F, 0x17, 0x2A),
            }
        } else {
            Self {
                dark: false,
                sidebar_bg: Color32::WHITE,
                canvas_bg: Color32::from_rgb(0xF1, 0xF5, 0xF8),
                card_bg: Color32::WHITE,
                card_hover: Color32::from_rgb(0xF8, 0xFA, 0xFC),
                border: Color32::from_rgb(0xE1, 0xE7, 0xED),
                text_strong: Color32::from_rgb(0x0F, 0x17, 0x2A),
                text: Color32::from_rgb(0x33, 0x41, 0x55),
                text_muted: Color32::from_rgb(0x64, 0x74, 0x8B),
                teal: Color32::from_rgb(0x0F, 0x76, 0x6E),
                teal_hover: Color32::from_rgb(0x0D, 0x64, 0x5D),
                teal_soft: Color32::from_rgb(0xDC, 0xEF, 0xE9),
                teal_text: Color32::from_rgb(0x0F, 0x76, 0x6E),
                seg_active_bg: Color32::from_rgb(0x18, 0x21, 0x2C),
                seg_active_text: Color32::WHITE,
            }
        }
    }
}

pub(crate) fn render_home_view(
    ui: &mut egui::Ui,
    state: &mut HomeState,
    recent_files: &[PathBuf],
    has_picker: bool,
    has_folder_picker: bool,
    blank_available: impl Fn(ModuleKind) -> bool,
    is_en: bool,
) -> HomeActions {
    let mut actions = HomeActions::default();
    let pal = HomePalette::of(ui.visuals().dark_mode);
    let txt = |vi: &'static str, en: &'static str| if is_en { en } else { vi };
    state.poll_thumbnails(ui.ctx());

    // Nạp trước số lượng/danh sách của các thư mục ghim để sidebar và tiêu đề luôn khớp.
    let active_folder_idx = match state.source {
        HomeSource::Folder(idx) if idx < state.folders.len() => Some(idx),
        _ => None,
    };
    let entries: Vec<HomeEntry> = match active_folder_idx {
        Some(idx) => {
            let dir = state.folders[idx].clone();
            state.folder_entries(&dir)
        }
        None => recent_entries(recent_files),
    };
    let source_title = match active_folder_idx {
        Some(idx) => folder_display_name(&state.folders[idx]),
        None => txt("Gần đây", "Recent").to_string(),
    };

    let full = ui.available_rect_before_wrap();
    let sidebar_rect = Rect::from_min_size(
        full.min,
        vec2(SIDEBAR_WIDTH.min(full.width()), full.height()),
    );
    let main_rect = Rect::from_min_max(pos2(sidebar_rect.right(), full.top()), full.max);

    // Nền sidebar + viền phải 1px
    let painter = ui.painter();
    painter.rect_filled(sidebar_rect, 0.0, pal.sidebar_bg);
    painter.rect_filled(main_rect, 0.0, pal.canvas_bg);
    painter.line_segment(
        [
            pos2(sidebar_rect.right(), sidebar_rect.top()),
            pos2(sidebar_rect.right(), sidebar_rect.bottom()),
        ],
        Stroke::new(1.0, pal.border),
    );

    // Cột trái: Sidebar
    let sidebar_inner = sidebar_rect.shrink2(vec2(14.0, 20.0));
    ui.scope_builder(
        egui::UiBuilder::new()
            .max_rect(sidebar_inner)
            .layout(egui::Layout::top_down(egui::Align::Min)),
        |ui| {
            ui.set_width(sidebar_inner.width());
            ui.label(
                egui::RichText::new("NexOffice")
                    .size(18.0)
                    .strong()
                    .color(pal.text_strong),
            );
            ui.add_space(18.0);

            let recent_selected =
                matches!(state.source, HomeSource::Recent) || active_folder_idx.is_none();
            if sidebar_item(
                ui,
                &pal,
                txt("Gần đây", "Recent"),
                recent_files.len(),
                recent_selected,
                false,
            ) {
                state.source = HomeSource::Recent;
            }

            ui.add_space(18.0);
            ui.horizontal(|ui| {
                ui.label(
                    egui::RichText::new(txt("THƯ MỤC", "FOLDERS"))
                        .size(11.0)
                        .strong()
                        .color(pal.text_muted),
                );
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    if has_folder_picker
                        && sidebar_plus_button(ui, &pal, txt("Thêm thư mục", "Add folder"))
                            .clicked()
                    {
                        actions.add_folder = true;
                    }
                });
            });
            ui.add_space(6.0);

            let folders_snapshot = state.folders.clone();
            for (idx, dir) in folders_snapshot.iter().enumerate() {
                let count = if active_folder_idx == Some(idx) {
                    entries.len()
                } else {
                    count_folder_docs(dir)
                };
                let selected = active_folder_idx == Some(idx);
                if sidebar_item(ui, &pal, &folder_display_name(dir), count, selected, true) {
                    state.source = HomeSource::Folder(idx);
                }
            }

            if has_folder_picker {
                ui.add_space(8.0);
                if sidebar_add_folder_link(ui, &pal, txt("+ Thêm thư mục", "+ Add folder")) {
                    actions.add_folder = true;
                }
            }
        },
    );

    // Cột phải: Nội dung chính
    let main_inner = main_rect.shrink2(vec2(28.0, 22.0));
    ui.scope_builder(
        egui::UiBuilder::new()
            .max_rect(main_inner)
            .layout(egui::Layout::top_down(egui::Align::Min)),
        |ui| {
            ui.set_width(main_inner.width());

            // 1. Header row: Tiêu đề nguồn bên trái, Search + Open file + New file bên phải
            ui.horizontal(|ui| {
                ui.label(
                    egui::RichText::new(&source_title)
                        .size(21.0)
                        .strong()
                        .color(pal.text_strong),
                );
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    ui.spacing_mut().item_spacing.x = 8.0;
                    let new_resp = solid_teal_button(ui, &pal, txt("Tạo mới", "New file"));
                    egui::Popup::menu(&new_resp).show(|ui| {
                        ui.set_min_width(210.0);
                        for kind in [
                            ModuleKind::Word,
                            ModuleKind::Sheet,
                            ModuleKind::Deck,
                            ModuleKind::Pdf,
                        ] {
                            let label = kind.new_label_for(if is_en { "en" } else { "vi" });
                            if ui
                                .add_enabled(blank_available(kind), egui::Button::new(label))
                                .clicked()
                            {
                                actions.new_kind = Some(kind);
                                ui.close();
                            }
                        }
                    });

                    if has_picker && outlined_button(ui, &pal, txt("Mở tệp", "Open file")).clicked()
                    {
                        actions.open_picker = true;
                    }

                    search_box(ui, &pal, &mut state.search, txt("Tìm kiếm", "Search"));
                });
            });

            ui.add_space(18.0);

            // 2. Hàng 4 thẻ tạo nhanh tài liệu
            let avail_w = ui.available_width();
            let gap = 12.0;
            let card_w = ((avail_w - 3.0 * gap) / 4.0).max(120.0);
            ui.horizontal(|ui| {
                ui.spacing_mut().item_spacing.x = gap;
                for (kind, title_vi, title_en, sub_vi, sub_en) in [
                    (
                        ModuleKind::Word,
                        "Tạo file Word",
                        "New Word file",
                        "Văn bản (.docx)",
                        "Document (.docx)",
                    ),
                    (
                        ModuleKind::Sheet,
                        "Tạo file Excel",
                        "New Excel file",
                        "Bảng tính (.xlsx)",
                        "Spreadsheet (.xlsx)",
                    ),
                    (
                        ModuleKind::Deck,
                        "Tạo file PowerPoint",
                        "New PowerPoint file",
                        "Trình chiếu (.pptx)",
                        "Slides (.pptx)",
                    ),
                    (
                        ModuleKind::Pdf,
                        "Tạo file PDF",
                        "New PDF file",
                        "Tài liệu (.pdf)",
                        "PDF document",
                    ),
                ] {
                    let enabled = blank_available(kind);
                    if quick_create_card(
                        ui,
                        &pal,
                        kind,
                        if is_en { title_en } else { title_vi },
                        if is_en { sub_en } else { sub_vi },
                        card_w,
                        enabled,
                    ) {
                        actions.new_kind = Some(kind);
                    }
                }
            });

            ui.add_space(18.0);

            // 3. Hàng bộ lọc loại tệp + chuyển đổi Grid/List
            ui.horizontal(|ui| {
                filter_segmented_bar(ui, &pal, &mut state.filter, is_en);
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    ui.spacing_mut().item_spacing.x = 10.0;
                    view_mode_toggle(ui, &pal, &mut state.view_mode, is_en);
                    ui.label(
                        egui::RichText::new(txt("Sửa gần đây", "Last modified"))
                            .size(12.5)
                            .color(pal.text_muted),
                    );
                });
            });

            ui.add_space(16.0);

            // 4. Lưới hoặc danh sách tài liệu
            let filtered = filter_entries(&entries, &state.search, state.filter);
            egui::ScrollArea::vertical()
                .id_salt("nexoffice_home_docs_scroll")
                .auto_shrink([false, false])
                .show(ui, |ui| {
                    if filtered.is_empty() {
                        ui.add_space(36.0);
                        ui.vertical_centered(|ui| {
                            ui.label(
                                egui::RichText::new(txt(
                                    "Chưa có tài liệu nào khớp bộ lọc hiện tại.",
                                    "No documents match the current filter.",
                                ))
                                .size(14.0)
                                .color(pal.text_muted),
                            );
                            if has_picker {
                                ui.add_space(12.0);
                                if outlined_button(
                                    ui,
                                    &pal,
                                    txt("Mở tệp từ máy...", "Open file..."),
                                )
                                .clicked()
                                {
                                    actions.open_picker = true;
                                }
                            }
                        });
                        return;
                    }

                    match state.view_mode {
                        HomeViewMode::Grid => {
                            let grid_w = ui.available_width();
                            let card_gap = 14.0_f32;
                            let cols = ((grid_w + card_gap) / (205.0 + card_gap)).floor().max(1.0)
                                as usize;
                            let col_w = ((grid_w - card_gap * (cols.saturating_sub(1) as f32))
                                / (cols as f32))
                                .max(160.0);
                            let ctx = ui.ctx().clone();
                            for chunk in filtered.chunks(cols) {
                                ui.horizontal(|ui| {
                                    ui.spacing_mut().item_spacing.x = card_gap;
                                    for entry in chunk {
                                        let thumb = if entry.kind == ModuleKind::Pdf {
                                            state.request_thumbnail(&ctx, &entry.path).cloned()
                                        } else {
                                            None
                                        };
                                        if document_grid_card(
                                            ui,
                                            &pal,
                                            entry,
                                            thumb.as_ref(),
                                            col_w,
                                            is_en,
                                        ) {
                                            actions.open_path = Some(entry.path.clone());
                                        }
                                    }
                                });
                                ui.add_space(card_gap);
                            }
                        }
                        HomeViewMode::List => {
                            let row_w = ui.available_width();
                            for entry in filtered {
                                if document_list_row(ui, &pal, entry, row_w, is_en) {
                                    actions.open_path = Some(entry.path.clone());
                                }
                                ui.add_space(6.0);
                            }
                        }
                    }
                });
        },
    );

    actions
}

fn count_folder_docs(dir: &Path) -> usize {
    let Ok(rd) = std::fs::read_dir(dir) else {
        return 0;
    };
    rd.flatten()
        .filter(|e| {
            let p = e.path();
            p.is_file() && NexHostState::route_extension(&p).is_some()
        })
        .count()
}

fn sidebar_item(
    ui: &mut egui::Ui,
    pal: &HomePalette,
    label: &str,
    count: usize,
    selected: bool,
    with_folder_icon: bool,
) -> bool {
    let w = ui.available_width();
    let (rect, resp) = ui.allocate_exact_size(vec2(w, 30.0), Sense::click());
    if ui.is_rect_visible(rect) {
        let painter = ui.painter();
        let fill = if selected {
            pal.teal_soft
        } else if resp.hovered() {
            pal.canvas_bg
        } else {
            Color32::TRANSPARENT
        };
        if fill != Color32::TRANSPARENT {
            painter.rect_filled(rect, CornerRadius::same(7), fill);
        }
        let fg = if selected { pal.teal_text } else { pal.text };
        let mut x = rect.left() + 10.0;
        if with_folder_icon {
            paint_folder_icon(painter, pos2(x + 7.0, rect.center().y), fg);
            x += 20.0;
        }
        let count_str = count.to_string();
        let count_galley = painter.layout_no_wrap(
            count_str,
            FontId::proportional(12.0),
            if selected {
                pal.teal_text
            } else {
                pal.text_muted
            },
        );
        let max_label_w = (rect.right() - 12.0 - count_galley.size().x - x).max(20.0);
        let mut job = egui::text::LayoutJob::simple_singleline(
            label.to_owned(),
            FontId::proportional(13.5),
            fg,
        );
        job.wrap.max_width = max_label_w;
        job.wrap.max_rows = 1;
        job.wrap.overflow_character = Some('…');
        let label_galley = painter.layout_job(job);
        painter.galley(
            pos2(x, rect.center().y - label_galley.size().y / 2.0),
            label_galley,
            fg,
        );
        painter.galley(
            pos2(
                rect.right() - 10.0 - count_galley.size().x,
                rect.center().y - count_galley.size().y / 2.0,
            ),
            count_galley,
            if selected {
                pal.teal_text
            } else {
                pal.text_muted
            },
        );
    }
    resp.clicked()
}

fn paint_folder_icon(painter: &egui::Painter, center: egui::Pos2, color: Color32) {
    let body = Rect::from_center_size(center + vec2(0.0, 1.0), vec2(13.0, 9.0));
    let tab = Rect::from_min_size(pos2(body.left(), body.top() - 2.2), vec2(6.0, 3.0));
    let stroke = Stroke::new(1.3, color);
    painter.rect_stroke(tab, CornerRadius::same(1), stroke, egui::StrokeKind::Middle);
    painter.rect_stroke(
        body,
        CornerRadius::same(2),
        stroke,
        egui::StrokeKind::Middle,
    );
}

fn sidebar_plus_button(ui: &mut egui::Ui, pal: &HomePalette, tooltip: &str) -> Response {
    let (rect, resp) = ui.allocate_exact_size(vec2(20.0, 20.0), Sense::click());
    if ui.is_rect_visible(rect) {
        if resp.hovered() {
            ui.painter()
                .rect_filled(rect, CornerRadius::same(5), pal.canvas_bg);
        }
        let c = rect.center();
        let stroke = Stroke::new(1.5, pal.teal_text);
        ui.painter()
            .line_segment([c - vec2(4.0, 0.0), c + vec2(4.0, 0.0)], stroke);
        ui.painter()
            .line_segment([c - vec2(0.0, 4.0), c + vec2(0.0, 4.0)], stroke);
    }
    resp.on_hover_text(tooltip)
}

fn sidebar_add_folder_link(ui: &mut egui::Ui, pal: &HomePalette, label: &str) -> bool {
    let w = ui.available_width();
    let (rect, resp) = ui.allocate_exact_size(vec2(w, 28.0), Sense::click());
    if ui.is_rect_visible(rect) {
        if resp.hovered() {
            ui.painter()
                .rect_filled(rect, CornerRadius::same(7), pal.canvas_bg);
        }
        ui.painter().text(
            pos2(rect.left() + 10.0, rect.center().y),
            Align2::LEFT_CENTER,
            label,
            FontId::proportional(13.0),
            pal.teal_text,
        );
    }
    resp.clicked()
}

fn search_box(ui: &mut egui::Ui, pal: &HomePalette, query: &mut String, hint: &str) {
    let box_w = 210.0_f32;
    let box_h = 32.0_f32;
    let (rect, _) = ui.allocate_exact_size(vec2(box_w, box_h), Sense::hover());
    ui.painter().rect(
        rect,
        CornerRadius::same(8),
        pal.card_bg,
        Stroke::new(1.0, pal.border),
        egui::StrokeKind::Inside,
    );
    let inner = rect.shrink2(vec2(10.0, 4.0));
    ui.scope_builder(egui::UiBuilder::new().max_rect(inner), |ui| {
        ui.horizontal_centered(|ui| {
            ui.add(
                egui::TextEdit::singleline(query)
                    .hint_text(hint)
                    .frame(egui::Frame::NONE)
                    .desired_width(inner.width() - 22.0),
            );
            // Vector magnifying glass on right
            let (icon_rect, _) = ui.allocate_exact_size(vec2(16.0, 16.0), Sense::hover());
            let c = icon_rect.center() - vec2(1.5, 1.5);
            let stroke = Stroke::new(1.4, pal.text_muted);
            ui.painter().circle_stroke(c, 4.2, stroke);
            ui.painter()
                .line_segment([c + vec2(3.0, 3.0), c + vec2(6.2, 6.2)], stroke);
        });
    });
}

fn outlined_button(ui: &mut egui::Ui, pal: &HomePalette, label: &str) -> Response {
    let font_id = FontId::proportional(13.0);
    let galley = ui
        .painter()
        .layout_no_wrap(label.to_owned(), font_id, pal.text_strong);
    let w = (galley.size().x + 24.0).max(78.0);
    let (rect, resp) = ui.allocate_exact_size(vec2(w, 32.0), Sense::click());
    if ui.is_rect_visible(rect) {
        let fill = if resp.hovered() {
            pal.card_hover
        } else {
            pal.card_bg
        };
        ui.painter().rect(
            rect,
            CornerRadius::same(8),
            fill,
            Stroke::new(1.0, pal.border),
            egui::StrokeKind::Inside,
        );
        ui.painter().galley(
            pos2(
                rect.center().x - galley.size().x / 2.0,
                rect.center().y - galley.size().y / 2.0,
            ),
            galley,
            pal.text_strong,
        );
    }
    resp
}

fn solid_teal_button(ui: &mut egui::Ui, pal: &HomePalette, label: &str) -> Response {
    let font_id = FontId::proportional(13.0);
    let galley = ui
        .painter()
        .layout_no_wrap(label.to_owned(), font_id, Color32::WHITE);
    let w = (galley.size().x + 28.0).max(86.0);
    let (rect, resp) = ui.allocate_exact_size(vec2(w, 32.0), Sense::click());
    if ui.is_rect_visible(rect) {
        let fill = if resp.hovered() {
            pal.teal_hover
        } else {
            pal.teal
        };
        ui.painter().rect_filled(rect, CornerRadius::same(8), fill);
        ui.painter().galley(
            pos2(
                rect.center().x - galley.size().x / 2.0,
                rect.center().y - galley.size().y / 2.0,
            ),
            galley,
            Color32::WHITE,
        );
    }
    resp
}

fn quick_create_card(
    ui: &mut egui::Ui,
    pal: &HomePalette,
    kind: ModuleKind,
    title: &str,
    subtitle: &str,
    width: f32,
    enabled: bool,
) -> bool {
    let (rect, resp) = ui.allocate_exact_size(
        vec2(width, 58.0),
        if enabled {
            Sense::click()
        } else {
            Sense::hover()
        },
    );
    if ui.is_rect_visible(rect) {
        let painter = ui.painter();
        let fill = if enabled && resp.hovered() {
            pal.card_hover
        } else {
            pal.card_bg
        };
        painter.rect(
            rect,
            CornerRadius::same(10),
            fill,
            Stroke::new(1.0, pal.border),
            egui::StrokeKind::Inside,
        );
        let icon_rect = Rect::from_min_size(
            pos2(rect.left() + 14.0, rect.center().y - 16.0),
            vec2(26.0, 32.0),
        );
        paint_doc_icon(painter, icon_rect, kind, enabled);
        let text_x = icon_rect.right() + 12.0;
        let title_color = if enabled {
            pal.text_strong
        } else {
            pal.text_muted
        };
        painter.text(
            pos2(text_x, rect.center().y - 8.0),
            Align2::LEFT_CENTER,
            title,
            FontId::proportional(13.5),
            title_color,
        );
        painter.text(
            pos2(text_x, rect.center().y + 9.0),
            Align2::LEFT_CENTER,
            subtitle,
            FontId::proportional(12.0),
            pal.text_muted,
        );
    }
    enabled && resp.clicked()
}

fn filter_segmented_bar(
    ui: &mut egui::Ui,
    pal: &HomePalette,
    filter: &mut HomeFilter,
    is_en: bool,
) {
    let items = [
        (HomeFilter::All, if is_en { "All" } else { "Tất cả" }),
        (
            HomeFilter::Kind(ModuleKind::Word),
            tab_strip::short_name(ModuleKind::Word, is_en),
        ),
        (
            HomeFilter::Kind(ModuleKind::Sheet),
            tab_strip::short_name(ModuleKind::Sheet, is_en),
        ),
        (
            HomeFilter::Kind(ModuleKind::Deck),
            tab_strip::short_name(ModuleKind::Deck, is_en),
        ),
        (
            HomeFilter::Kind(ModuleKind::Pdf),
            tab_strip::short_name(ModuleKind::Pdf, is_en),
        ),
    ];
    egui::Frame::NONE
        .fill(pal.card_bg)
        .stroke(Stroke::new(1.0, pal.border))
        .corner_radius(CornerRadius::same(8))
        .inner_margin(egui::Margin::same(3))
        .show(ui, |ui| {
            ui.horizontal(|ui| {
                ui.spacing_mut().item_spacing.x = 2.0;
                for (val, label) in items {
                    let active = *filter == val;
                    let fg = if active {
                        pal.seg_active_text
                    } else {
                        pal.text
                    };
                    let galley = ui.painter().layout_no_wrap(
                        label.to_owned(),
                        FontId::proportional(12.5),
                        fg,
                    );
                    let w = (galley.size().x + 20.0).max(40.0);
                    let (rect, resp) = ui.allocate_exact_size(vec2(w, 26.0), Sense::click());
                    if ui.is_rect_visible(rect) {
                        let fill = if active {
                            pal.seg_active_bg
                        } else if resp.hovered() {
                            pal.canvas_bg
                        } else {
                            Color32::TRANSPARENT
                        };
                        if fill != Color32::TRANSPARENT {
                            ui.painter().rect_filled(rect, CornerRadius::same(6), fill);
                        }
                        ui.painter().galley(
                            pos2(
                                rect.center().x - galley.size().x / 2.0,
                                rect.center().y - galley.size().y / 2.0,
                            ),
                            galley,
                            fg,
                        );
                    }
                    if resp.clicked() {
                        *filter = val;
                    }
                }
            });
        });
}

fn view_mode_toggle(ui: &mut egui::Ui, pal: &HomePalette, mode: &mut HomeViewMode, is_en: bool) {
    egui::Frame::NONE
        .fill(pal.card_bg)
        .stroke(Stroke::new(1.0, pal.border))
        .corner_radius(CornerRadius::same(8))
        .inner_margin(egui::Margin::same(3))
        .show(ui, |ui| {
            ui.horizontal(|ui| {
                ui.spacing_mut().item_spacing.x = 2.0;
                // List icon (right-to-left order means List is drawn first)
                let (list_rect, list_resp) =
                    ui.allocate_exact_size(vec2(26.0, 24.0), Sense::click());
                let list_active = *mode == HomeViewMode::List;
                if ui.is_rect_visible(list_rect) {
                    if list_active {
                        ui.painter().rect_filled(
                            list_rect,
                            CornerRadius::same(5),
                            pal.seg_active_bg,
                        );
                    }
                    let c = if list_active {
                        pal.seg_active_text
                    } else {
                        pal.text_muted
                    };
                    let stroke = Stroke::new(1.4, c);
                    for dy in [-3.5_f32, 0.0, 3.5] {
                        let y = list_rect.center().y + dy;
                        ui.painter().line_segment(
                            [
                                pos2(list_rect.center().x - 5.0, y),
                                pos2(list_rect.center().x + 5.0, y),
                            ],
                            stroke,
                        );
                    }
                }
                if list_resp
                    .on_hover_text(if is_en {
                        "List view"
                    } else {
                        "Dạng danh sách"
                    })
                    .clicked()
                {
                    *mode = HomeViewMode::List;
                }

                // Grid icon (4 squares)
                let (grid_rect, grid_resp) =
                    ui.allocate_exact_size(vec2(26.0, 24.0), Sense::click());
                let grid_active = *mode == HomeViewMode::Grid;
                if ui.is_rect_visible(grid_rect) {
                    if grid_active {
                        ui.painter().rect_filled(
                            grid_rect,
                            CornerRadius::same(5),
                            pal.seg_active_bg,
                        );
                    }
                    let c = if grid_active {
                        pal.seg_active_text
                    } else {
                        pal.text_muted
                    };
                    let stroke = Stroke::new(1.2, c);
                    let cx = grid_rect.center().x;
                    let cy = grid_rect.center().y;
                    for (dx, dy) in [(-4.5, -4.5), (1.0, -4.5), (-4.5, 1.0), (1.0, 1.0)] {
                        ui.painter().rect_stroke(
                            Rect::from_min_size(pos2(cx + dx, cy + dy), vec2(3.5, 3.5)),
                            CornerRadius::same(1),
                            stroke,
                            egui::StrokeKind::Middle,
                        );
                    }
                }
                if grid_resp
                    .on_hover_text(if is_en { "Grid view" } else { "Dạng lưới" })
                    .clicked()
                {
                    *mode = HomeViewMode::Grid;
                }
            });
        });
}

fn preview_tint(kind: ModuleKind, dark: bool) -> Color32 {
    if dark {
        let base = Color32::from_rgb(0x23, 0x29, 0x33);
        return base.lerp_to_gamma(tab_strip::accent(kind), 0.20);
    }
    match kind {
        ModuleKind::Word => Color32::from_rgb(0xE0, 0xE7, 0xFB),
        ModuleKind::Sheet => Color32::from_rgb(0xD7, 0xEB, 0xDF),
        ModuleKind::Deck => Color32::from_rgb(0xFB, 0xE5, 0xD8),
        ModuleKind::Pdf => Color32::from_rgb(0xFA, 0xDE, 0xDF),
    }
}

/// Vẽ icon tài liệu vector có góc gấp và chữ/biểu tượng đặc trưng (`W`, `X`, `P`, `PDF`).
pub(crate) fn paint_doc_icon(painter: &egui::Painter, rect: Rect, kind: ModuleKind, enabled: bool) {
    let base = tab_strip::accent(kind);
    let fill = if enabled {
        base
    } else {
        base.gamma_multiply(0.4)
    };
    let fold = (rect.width() * 0.28).clamp(4.0, 8.0);
    let top_right_outer = pos2(rect.right(), rect.top());
    let fold_pts = vec![
        pos2(rect.right() - fold, rect.top()),
        pos2(rect.right() - fold, rect.top() + fold),
        pos2(rect.right(), rect.top() + fold),
    ];
    let body = vec![
        pos2(rect.left() + 2.0, rect.top()),
        pos2(rect.right() - fold, rect.top()),
        pos2(rect.right(), rect.top() + fold),
        pos2(rect.right(), rect.bottom() - 2.0),
        pos2(rect.right() - 2.0, rect.bottom()),
        pos2(rect.left() + 2.0, rect.bottom()),
        pos2(rect.left(), rect.bottom() - 2.0),
        pos2(rect.left(), rect.top() + 2.0),
    ];
    painter.add(egui::Shape::convex_polygon(body, fill, Stroke::NONE));
    painter.add(egui::Shape::convex_polygon(
        fold_pts,
        Color32::from_white_alpha(if enabled { 90 } else { 40 }),
        Stroke::NONE,
    ));
    // Tiny triangle cutout effect isn't needed on solid pastel background; draw subtle top-right stroke
    let _ = top_right_outer;

    let white = Color32::WHITE;
    let cx = rect.center().x - fold * 0.08;
    let cy = rect.center().y + fold * 0.14;
    match kind {
        ModuleKind::Word => {
            painter.text(
                pos2(cx, cy - 1.0),
                Align2::CENTER_CENTER,
                "W",
                FontId::proportional((rect.height() * 0.44).max(9.0)),
                white,
            );
            // Hai dòng văn bản nhỏ phía dưới nếu icon đủ lớn
            if rect.height() >= 24.0 {
                let y = rect.bottom() - 5.5;
                painter.line_segment(
                    [pos2(rect.left() + 5.0, y), pos2(rect.right() - 5.0, y)],
                    Stroke::new(1.2, Color32::from_white_alpha(180)),
                );
            }
        }
        ModuleKind::Sheet => {
            painter.text(
                pos2(cx, cy - 1.5),
                Align2::CENTER_CENTER,
                "X",
                FontId::proportional((rect.height() * 0.42).max(9.0)),
                white,
            );
            if rect.height() >= 24.0 {
                let g = Rect::from_min_size(
                    pos2(rect.left() + 5.0, rect.bottom() - 8.0),
                    vec2(rect.width() - 10.0, 4.0),
                );
                painter.rect_stroke(
                    g,
                    CornerRadius::same(1),
                    Stroke::new(0.8, Color32::from_white_alpha(190)),
                    egui::StrokeKind::Middle,
                );
                painter.line_segment(
                    [pos2(g.center().x, g.top()), pos2(g.center().x, g.bottom())],
                    Stroke::new(0.8, Color32::from_white_alpha(190)),
                );
            }
        }
        ModuleKind::Deck => {
            painter.text(
                pos2(cx, cy - 1.5),
                Align2::CENTER_CENTER,
                "P",
                FontId::proportional((rect.height() * 0.44).max(9.0)),
                white,
            );
            if rect.height() >= 24.0 {
                painter.circle_filled(
                    pos2(rect.right() - 7.0, rect.bottom() - 6.0),
                    2.6,
                    Color32::from_white_alpha(190),
                );
            }
        }
        ModuleKind::Pdf => {
            let label = if rect.width() >= 22.0 { "PDF" } else { "P" };
            painter.text(
                pos2(cx, cy + 3.2),
                Align2::CENTER_CENTER,
                label,
                FontId::proportional((rect.width() * 0.34).max(7.5)),
                white,
            );
            if rect.height() >= 24.0 {
                let c = pos2(cx, rect.top() + 8.5);
                painter.circle_stroke(c, 3.0, Stroke::new(1.2, Color32::from_white_alpha(220)));
            }
        }
    }
}

fn document_grid_card(
    ui: &mut egui::Ui,
    pal: &HomePalette,
    entry: &HomeEntry,
    thumb: Option<&TextureHandle>,
    width: f32,
    is_en: bool,
) -> bool {
    let height = 186.0_f32;
    let (rect, resp) = ui.allocate_exact_size(vec2(width, height), Sense::click());
    if ui.is_rect_visible(rect) {
        let painter = ui.painter();
        let stroke_color = if resp.hovered() {
            tab_strip::accent(entry.kind)
        } else {
            pal.border
        };
        painter.rect(
            rect,
            CornerRadius::same(10),
            pal.card_bg,
            Stroke::new(if resp.hovered() { 1.4 } else { 1.0 }, stroke_color),
            egui::StrokeKind::Inside,
        );

        let top_rect =
            Rect::from_min_size(rect.min + vec2(1.0, 1.0), vec2(rect.width() - 2.0, 118.0));
        painter.rect_filled(
            top_rect,
            CornerRadius {
                nw: 9,
                ne: 9,
                sw: 0,
                se: 0,
            },
            preview_tint(entry.kind, pal.dark),
        );
        if let Some(tex) = thumb {
            paint_thumbnail_image(painter, top_rect, tex, entry.kind);
        } else {
            paint_mini_preview(painter, top_rect, entry.kind);
        }

        // Vùng thông tin phía dưới kèm icon loại tệp nhỏ cạnh tên
        let bottom_rect = Rect::from_min_max(pos2(rect.left(), top_rect.bottom()), rect.max);
        let max_text_w = (bottom_rect.width() - 24.0).max(20.0);
        let mut name_job = egui::text::LayoutJob::simple_singleline(
            entry.name.clone(),
            FontId::proportional(13.5),
            pal.text_strong,
        );
        name_job.wrap.max_width = max_text_w;
        name_job.wrap.max_rows = 1;
        name_job.wrap.overflow_character = Some('…');
        let name_galley = painter.layout_job(name_job);
        painter.galley(
            pos2(bottom_rect.left() + 12.0, bottom_rect.top() + 11.0),
            name_galley,
            pal.text_strong,
        );

        let rel = format_relative_time(entry.modified, is_en);
        let meta = if rel.is_empty() {
            entry.source_label.clone()
        } else {
            format!("{}, {}", entry.source_label, rel)
        };
        let mut meta_job = egui::text::LayoutJob::simple_singleline(
            meta,
            FontId::proportional(12.0),
            pal.text_muted,
        );
        meta_job.wrap.max_width = max_text_w;
        meta_job.wrap.max_rows = 1;
        meta_job.wrap.overflow_character = Some('…');
        let meta_galley = painter.layout_job(meta_job);
        painter.galley(
            pos2(bottom_rect.left() + 12.0, bottom_rect.top() + 34.0),
            meta_galley,
            pal.text_muted,
        );
    }
    resp.on_hover_text(entry.path.display().to_string())
        .clicked()
}

fn paint_thumbnail_image(
    painter: &egui::Painter,
    area: Rect,
    tex: &TextureHandle,
    kind: ModuleKind,
) {
    let size = tex.size_vec2();
    if size.x <= 0.0 || size.y <= 0.0 {
        paint_mini_preview(painter, area, kind);
        return;
    }
    let avail = area.shrink2(vec2(14.0, 9.0));
    let scale = (avail.width() / size.x).min(avail.height() / size.y);
    let draw_size = vec2(size.x * scale, size.y * scale);
    let img_rect = Rect::from_center_size(area.center(), draw_size);
    // Đổ bóng mềm nhẹ dưới tờ giấy thu nhỏ
    painter.rect_filled(
        img_rect.translate(vec2(0.0, 2.0)),
        CornerRadius::same(3),
        Color32::from_black_alpha(28),
    );
    painter.rect_filled(img_rect, CornerRadius::same(2), Color32::WHITE);
    painter.image(
        tex.id(),
        img_rect,
        Rect::from_min_max(pos2(0.0, 0.0), pos2(1.0, 1.0)),
        Color32::WHITE,
    );
    painter.rect_stroke(
        img_rect,
        CornerRadius::same(2),
        Stroke::new(0.8, Color32::from_black_alpha(30)),
        egui::StrokeKind::Outside,
    );
}

fn paint_mini_preview(painter: &egui::Painter, area: Rect, kind: ModuleKind) {
    let accent = tab_strip::accent(kind);
    let sheet_bg = Color32::WHITE;
    let muted_line = Color32::from_rgb(0xCB, 0xD5, 0xE1);
    let light_block = Color32::from_rgb(0xE2, 0xE8, 0xF0);
    let center = area.center();

    match kind {
        ModuleKind::Word => {
            let page = Rect::from_center_size(center, vec2(62.0, 84.0));
            painter.rect_filled(
                page.translate(vec2(0.0, 2.0)),
                CornerRadius::same(4),
                Color32::from_black_alpha(18),
            );
            painter.rect_filled(page, CornerRadius::same(4), sheet_bg);
            painter.rect_filled(
                Rect::from_min_size(page.min + vec2(10.0, 10.0), vec2(26.0, 5.0)),
                CornerRadius::same(1),
                accent,
            );
            for i in 0..6 {
                let y = page.top() + 23.0 + (i as f32) * 8.5;
                let w = match i {
                    2 => 30.0,
                    5 => 22.0,
                    _ => 42.0,
                };
                painter.rect_filled(
                    Rect::from_min_size(pos2(page.left() + 10.0, y), vec2(w, 3.0)),
                    CornerRadius::same(1),
                    muted_line,
                );
            }
            painter.text(
                pos2(page.right() - 8.0, page.bottom() - 10.0),
                Align2::RIGHT_CENTER,
                "W",
                FontId::proportional(10.0),
                accent,
            );
        }
        ModuleKind::Sheet => {
            let sheet = Rect::from_center_size(center, vec2(92.0, 68.0));
            painter.rect_filled(
                sheet.translate(vec2(0.0, 2.0)),
                CornerRadius::same(4),
                Color32::from_black_alpha(18),
            );
            painter.rect_filled(sheet, CornerRadius::same(4), sheet_bg);
            painter.rect_filled(
                Rect::from_min_size(sheet.min, vec2(sheet.width(), 15.0)),
                CornerRadius {
                    nw: 4,
                    ne: 4,
                    sw: 0,
                    se: 0,
                },
                accent,
            );
            let grid_stroke = Stroke::new(1.0, light_block);
            for r in 1..4 {
                let y = sheet.top() + 15.0 + (r as f32) * 13.0;
                painter.line_segment([pos2(sheet.left(), y), pos2(sheet.right(), y)], grid_stroke);
            }
            for x_off in [28.0_f32, 60.0] {
                painter.line_segment(
                    [
                        pos2(sheet.left() + x_off, sheet.top() + 15.0),
                        pos2(sheet.left() + x_off, sheet.bottom()),
                    ],
                    grid_stroke,
                );
            }
            // Highlighted cell tint
            painter.rect_filled(
                Rect::from_min_size(
                    pos2(sheet.left() + 29.0, sheet.top() + 29.0),
                    vec2(30.0, 12.0),
                ),
                CornerRadius::same(1),
                accent.gamma_multiply(0.18),
            );
        }
        ModuleKind::Deck => {
            let slide = Rect::from_center_size(center, vec2(98.0, 60.0));
            painter.rect_filled(
                slide.translate(vec2(0.0, 2.0)),
                CornerRadius::same(5),
                Color32::from_black_alpha(18),
            );
            painter.rect_filled(slide, CornerRadius::same(5), sheet_bg);
            painter.rect_filled(
                Rect::from_min_size(slide.min + vec2(12.0, 15.0), vec2(44.0, 6.0)),
                CornerRadius::same(2),
                accent,
            );
            painter.rect_filled(
                Rect::from_min_size(slide.min + vec2(12.0, 26.0), vec2(32.0, 4.0)),
                CornerRadius::same(1),
                muted_line,
            );
            painter.rect_filled(
                Rect::from_min_size(slide.min + vec2(12.0, 34.0), vec2(26.0, 4.0)),
                CornerRadius::same(1),
                light_block,
            );
            // Mini chart bar on right of slide
            for (i, h) in [12.0_f32, 22.0, 16.0].into_iter().enumerate() {
                let x = slide.right() - 32.0 + (i as f32) * 8.0;
                painter.rect_filled(
                    Rect::from_min_size(pos2(x, slide.bottom() - 12.0 - h), vec2(5.5, h)),
                    CornerRadius::same(1),
                    if i == 1 {
                        accent
                    } else {
                        accent.gamma_multiply(0.45)
                    },
                );
            }
        }
        ModuleKind::Pdf => {
            let page = Rect::from_center_size(center, vec2(62.0, 84.0));
            painter.rect_filled(
                page.translate(vec2(0.0, 2.0)),
                CornerRadius::same(4),
                Color32::from_black_alpha(18),
            );
            painter.rect_filled(page, CornerRadius::same(4), sheet_bg);
            painter.rect_filled(
                Rect::from_min_size(page.min + vec2(10.0, 11.0), vec2(42.0, 24.0)),
                CornerRadius::same(2),
                light_block,
            );
            for i in 0..3 {
                let y = page.top() + 43.0 + (i as f32) * 7.5;
                let w = if i == 2 { 26.0 } else { 42.0 };
                painter.rect_filled(
                    Rect::from_min_size(pos2(page.left() + 10.0, y), vec2(w, 3.0)),
                    CornerRadius::same(1),
                    muted_line,
                );
            }
            let badge = Rect::from_min_size(
                pos2(page.left() + 10.0, page.bottom() - 17.0),
                vec2(26.0, 11.0),
            );
            painter.rect_filled(badge, CornerRadius::same(2), accent);
            painter.text(
                badge.center(),
                Align2::CENTER_CENTER,
                "PDF",
                FontId::proportional(7.5),
                Color32::WHITE,
            );
        }
    }
}

fn document_list_row(
    ui: &mut egui::Ui,
    pal: &HomePalette,
    entry: &HomeEntry,
    width: f32,
    is_en: bool,
) -> bool {
    let (rect, resp) = ui.allocate_exact_size(vec2(width, 44.0), Sense::click());
    if ui.is_rect_visible(rect) {
        let painter = ui.painter();
        let fill = if resp.hovered() {
            pal.card_hover
        } else {
            pal.card_bg
        };
        painter.rect(
            rect,
            CornerRadius::same(8),
            fill,
            Stroke::new(1.0, pal.border),
            egui::StrokeKind::Inside,
        );
        let badge =
            Rect::from_center_size(pos2(rect.left() + 22.0, rect.center().y), vec2(18.0, 22.0));
        paint_doc_icon(painter, badge, entry.kind, true);

        let rel = format_relative_time(entry.modified, is_en);
        let meta = if rel.is_empty() {
            entry.source_label.clone()
        } else {
            format!("{}, {}", entry.source_label, rel)
        };
        let meta_galley = painter.layout_no_wrap(meta, FontId::proportional(12.0), pal.text_muted);

        let name_x = badge.right() + 12.0;
        let max_name_w = (rect.right() - 18.0 - meta_galley.size().x - name_x).max(40.0);
        let mut job = egui::text::LayoutJob::simple_singleline(
            entry.name.clone(),
            FontId::proportional(13.5),
            pal.text_strong,
        );
        job.wrap.max_width = max_name_w;
        job.wrap.max_rows = 1;
        job.wrap.overflow_character = Some('…');
        let name_galley = painter.layout_job(job);
        painter.galley(
            pos2(name_x, rect.center().y - name_galley.size().y / 2.0),
            name_galley,
            pal.text_strong,
        );
        painter.galley(
            pos2(
                rect.right() - 14.0 - meta_galley.size().x,
                rect.center().y - meta_galley.size().y / 2.0,
            ),
            meta_galley,
            pal.text_muted,
        );
    }
    resp.on_hover_text(entry.path.display().to_string())
        .clicked()
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::time::Duration;

    fn temp_dir(label: &str) -> PathBuf {
        let base = std::env::temp_dir().join(format!(
            "nexoffice_home_test_{}_{}_{}",
            label,
            std::process::id(),
            SystemTime::now()
                .duration_since(SystemTime::UNIX_EPOCH)
                .map(|d| d.as_nanos())
                .unwrap_or(0)
        ));
        let _ = std::fs::create_dir_all(&base);
        base
    }

    #[test]
    fn scan_folder_filters_supported_docs_and_search_matches() {
        let dir = temp_dir("scan");
        let _ = std::fs::write(dir.join("Quarterly.docx"), b"a");
        let _ = std::fs::write(dir.join("Sales.xlsx"), b"b");
        let _ = std::fs::write(dir.join("Review.pptx"), b"c");
        let _ = std::fs::write(dir.join("Manual.pdf"), b"d");
        let _ = std::fs::write(dir.join("ignore.png"), b"e");

        let scanned = scan_folder(&dir);
        assert_eq!(scanned.len(), 4);

        let sheets = filter_entries(&scanned, "", HomeFilter::Kind(ModuleKind::Sheet));
        assert_eq!(sheets.len(), 1);
        assert_eq!(sheets[0].name, "Sales.xlsx");

        let by_name = filter_entries(&scanned, "quart", HomeFilter::All);
        assert_eq!(by_name.len(), 1);
        assert_eq!(by_name[0].kind, ModuleKind::Word);

        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn format_relative_time_formats_en_and_vi() {
        let now = SystemTime::UNIX_EPOCH + Duration::from_secs(10 * 86_400);
        assert_eq!(
            format_relative_time_from(now, Some(now - Duration::from_secs(15)), true),
            "Just now"
        );
        assert_eq!(
            format_relative_time_from(now, Some(now - Duration::from_secs(2 * 3600)), true),
            "2 h ago"
        );
        assert_eq!(
            format_relative_time_from(now, Some(now - Duration::from_secs(3 * 86_400)), false),
            "3 ngày trước"
        );
    }
}
