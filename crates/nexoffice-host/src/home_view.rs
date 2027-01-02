//! Màn hình Home Hub 2 cột của NexOffice: thanh bên (Gần đây + Thư mục ghim),
//! 4 thẻ tạo nhanh tài liệu, bộ lọc loại tệp, tìm kiếm và lưới/danh sách xem trước.

use std::collections::{HashMap, HashSet};
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::sync::mpsc::{self, Receiver, Sender};
use std::time::{Instant, SystemTime};

use egui::{
    Align2, Color32, ColorImage, CornerRadius, FontId, Rect, Response, Sense, Stroke,
    TextureHandle, TextureId, TextureOptions, pos2, vec2,
};

use crate::persistence::{HomeStart, HomeViewPref};
use crate::theme::{Palette, ui_scale_of};
use crate::{ModuleKind, NexHostState, tab_strip};

mod main_content;
mod paint;
mod sidebar;

use sidebar::SidebarPalette;

const SIDEBAR_WIDTH: f32 = 245.0;

/// Logo thương hiệu chính thức của ứng dụng (dùng lại icon app, không vẽ lại theo SVG demo).
const BRAND_LOGO_PNG: &[u8] =
    include_bytes!("../../../assets/app-icon/hicolor/64x64/apps/nexoffice.png");

/// Xấp xỉ `cubic-bezier(0.34, 1.56, 0.64, 1)`: vượt nhẹ quá đích rồi trở về.
fn ease_out_back(t: f32) -> f32 {
    const C1: f32 = 1.70158;
    const C3: f32 = C1 + 1.0;
    let x = t - 1.0;
    1.0 + C3 * x * x * x + C1 * x * x
}

fn lerp_f32(a: f32, b: f32, t: f32) -> f32 {
    a + (b - a) * t
}

/// Thời lượng animation (giây); trả 0 khi người dùng tắt animation để chuyển trạng thái tức thì.
fn anim_secs(ctx: &egui::Context, secs: f32) -> f32 {
    if ctx.global_style().animation_time > 0.0 {
        secs
    } else {
        0.0
    }
}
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
    pub select_mode: bool,
    pub selected_recent: HashSet<PathBuf>,
    cached_folder: Option<(PathBuf, Instant, Vec<HomeEntry>)>,
    logo_tex: Option<TextureHandle>,
    thumb_provider: Option<ThumbnailProviderFn>,
    thumb_worker: Option<ThumbWorker>,
    thumbs: HashMap<PathBuf, (Option<SystemTime>, ThumbState)>,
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
            select_mode: false,
            selected_recent: HashSet::new(),
            cached_folder: None,
            logo_tex: None,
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

    fn brand_logo(&mut self, ctx: &egui::Context) -> Option<&TextureHandle> {
        if self.logo_tex.is_none()
            && let Ok(icon) = eframe::icon_data::from_png_bytes(BRAND_LOGO_PNG)
        {
            let image = egui::ColorImage::from_rgba_unmultiplied(
                [icon.width as usize, icon.height as usize],
                &icon.rgba,
            );
            self.logo_tex =
                Some(ctx.load_texture("nexoffice_brand_logo", image, TextureOptions::LINEAR));
        }
        self.logo_tex.as_ref()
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

    pub fn invalidate_thumbnail(&mut self, path: &Path) {
        self.thumbs.remove(path);
    }

    fn poll_thumbnails(&mut self, ctx: &egui::Context) {
        let Some(worker) = self.thumb_worker.as_ref() else {
            return;
        };
        while let Ok((path, maybe_img)) = worker.rx.try_recv() {
            let mtime = std::fs::metadata(&path)
                .ok()
                .and_then(|m| m.modified().ok());
            match maybe_img {
                Some(img) => {
                    let key = format!("nexoffice-thumb-{}", path.display());
                    let handle = ctx.load_texture(key, img, TextureOptions::LINEAR);
                    self.thumbs.insert(path, (mtime, ThumbState::Ready(handle)));
                }
                None => {
                    self.thumbs.insert(path, (mtime, ThumbState::Unavailable));
                }
            }
        }
    }

    fn request_thumbnail(
        &mut self,
        ctx: &egui::Context,
        path: &Path,
        modified: Option<SystemTime>,
    ) -> Option<&TextureHandle> {
        let needs_fetch = match self.thumbs.get(path) {
            None => true,
            Some((cached_mtime, _)) => *cached_mtime != modified,
        };
        if needs_fetch {
            if let Some(provider) = self.thumb_provider.clone() {
                if self.thumb_worker.is_none() {
                    self.thumb_worker = Some(ThumbWorker::new(provider, ctx.clone()));
                }
                if let Some(worker) = self.thumb_worker.as_ref()
                    && worker.tx.send(path.to_path_buf()).is_ok()
                {
                    self.thumbs
                        .insert(path.to_path_buf(), (modified, ThumbState::Pending));
                } else {
                    self.thumbs
                        .insert(path.to_path_buf(), (modified, ThumbState::Unavailable));
                }
            } else {
                return None;
            }
        }
        match self.thumbs.get(path) {
            Some((_, ThumbState::Ready(tex))) => Some(tex),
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
    pub remove_folder: Option<usize>,
    pub remove_recent: Vec<PathBuf>,
    pub clear_recent: bool,
    pub toggle_pin: Option<PathBuf>,
    pub open_settings: bool,
    pub view_mode_changed: Option<HomeViewPref>,
}

#[derive(Default)]
struct CardAction {
    open: bool,
    remove: bool,
    toggle_select: bool,
    toggle_pin: bool,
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

fn entry_meta(entry: &HomeEntry, is_en: bool, pinned: bool) -> String {
    let rel = format_relative_time(entry.modified, is_en);
    let base = if rel.is_empty() {
        entry.source_label.clone()
    } else {
        format!("{}, {}", entry.source_label, rel)
    };
    if pinned { format!("★ {base}") } else { base }
}

fn recent_entries(recent_files: &[PathBuf], pinned_files: &[PathBuf]) -> Vec<HomeEntry> {
    let mut out = Vec::new();
    for path in pinned_files.iter().chain(recent_files.iter()) {
        if out.iter().any(|e: &HomeEntry| &e.path == path) {
            continue;
        }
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

#[allow(clippy::too_many_arguments)]
pub(crate) fn render_home_view(
    ui: &mut egui::Ui,
    state: &mut HomeState,
    recent_files: &[PathBuf],
    pinned_files: &[PathBuf],
    has_picker: bool,
    has_folder_picker: bool,
    blank_available: impl Fn(ModuleKind) -> bool,
    is_en: bool,
    show_file_path: bool,
) -> HomeActions {
    let mut actions = HomeActions::default();
    let pal = Palette::of(ui.visuals().dark_mode);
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
        None => recent_entries(recent_files, pinned_files),
    };
    let source_title = match active_folder_idx {
        Some(idx) => folder_display_name(&state.folders[idx]),
        None => txt("Gần đây", "Recent").to_string(),
    };

    let full = ui.available_rect_before_wrap();
    let ui_scale = ui_scale_of(ui.ctx());
    let sp = SidebarPalette::of(pal.dark);
    let sidebar_rect = Rect::from_min_size(
        full.min,
        vec2((SIDEBAR_WIDTH * ui_scale).min(full.width()), full.height()),
    );
    let main_rect = Rect::from_min_max(pos2(sidebar_rect.right(), full.top()), full.max);

    // Nền sidebar + viền phải 1px
    let painter = ui.painter();
    painter.rect_filled(sidebar_rect, 0.0, sp.bg);
    painter.rect_filled(main_rect, 0.0, pal.canvas_bg);
    painter.line_segment(
        [
            pos2(sidebar_rect.right(), sidebar_rect.top()),
            pos2(sidebar_rect.right(), sidebar_rect.bottom()),
        ],
        Stroke::new(1.0, sp.border),
    );

    let sidebar_inner = sidebar_rect.shrink2(vec2(14.0 * ui_scale, 18.0 * ui_scale));
    sidebar::render_sidebar(
        ui,
        state,
        &pal,
        &sp,
        ui_scale,
        sidebar_inner,
        active_folder_idx,
        entries.len(),
        recent_files.len(),
        has_folder_picker,
        is_en,
        &mut actions,
    );

    let main_inner = main_rect.shrink2(vec2(28.0, 22.0));
    main_content::render_main_content(
        ui,
        state,
        &pal,
        main_inner,
        &source_title,
        &entries,
        active_folder_idx,
        pinned_files,
        has_picker,
        &blank_available,
        is_en,
        show_file_path,
        &mut actions,
    );

    actions
}

#[cfg(test)]
mod tests;
