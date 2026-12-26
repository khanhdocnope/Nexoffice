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
use crate::{ModuleKind, NexHostState, tab_strip};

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

/// Tỉ lệ giao diện hiện tại (HostUiScale: Nhỏ 0.94 / Chuẩn 1.0 / Lớn 1.12).
fn ui_scale_of(ui: &egui::Ui) -> f32 {
    ui.style()
        .text_styles
        .get(&egui::TextStyle::Body)
        .map_or(1.0, |f| f.size / 13.0)
        .clamp(0.5, 2.0)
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

struct HomePalette {
    dark: bool,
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
    on_teal: Color32,
    seg_active_bg: Color32,
    seg_active_text: Color32,
}

impl HomePalette {
    fn of(dark: bool) -> Self {
        let p = crate::theme::Palette::of(dark);
        Self {
            dark: p.dark,
            canvas_bg: p.canvas_bg,
            card_bg: p.card_bg,
            card_hover: p.card_hover,
            border: p.border,
            text_strong: p.text_strong,
            text: p.text,
            text_muted: p.text_muted,
            teal: p.teal,
            teal_hover: p.teal_hover,
            teal_soft: p.teal_soft,
            teal_text: p.teal_text,
            on_teal: p.on_teal,
            seg_active_bg: p.seg_active_bg,
            seg_active_text: p.seg_active_text,
        }
    }
}

/// Bảng màu `.nex-sidebar` (light lấy đúng token HTML, dark tương đương có độ tương phản tương ứng).
struct SidebarPalette {
    bg: Color32,
    border: Color32,
    brand_name: Color32,
    item_text: Color32,
    item_text_hover: Color32,
    item_hover_bg: Color32,
    item_active_bg: Color32,
    item_active_text: Color32,
    count: Color32,
    section_title: Color32,
    icon_add: Color32,
    icon_add_hover_bg: Color32,
    folder_icon: Color32,
    folder_icon_active: Color32,
    add_folder_text: Color32,
    add_folder_hover_bg: Color32,
    settings_text: Color32,
    settings_hover_text: Color32,
    settings_hover_bg: Color32,
}

impl SidebarPalette {
    fn of(dark: bool) -> Self {
        if dark {
            Self {
                bg: Color32::from_rgb(0x20, 0x23, 0x29),
                border: Color32::from_rgb(0x3B, 0x42, 0x4C),
                brand_name: Color32::from_rgb(0xE8, 0xEA, 0xED),
                item_text: Color32::from_rgb(0xA5, 0xAC, 0xB5),
                item_text_hover: Color32::from_rgb(0xE8, 0xEA, 0xED),
                item_hover_bg: Color32::from_rgba_unmultiplied(255, 255, 255, 14),
                item_active_bg: Color32::from_rgb(0x29, 0x44, 0x3F),
                item_active_text: Color32::from_rgb(0x65, 0xB9, 0xA5),
                count: Color32::from_rgb(0xA5, 0xAC, 0xB5),
                section_title: Color32::from_rgb(0xA5, 0xAC, 0xB5),
                icon_add: Color32::from_rgb(0xA5, 0xAC, 0xB5),
                icon_add_hover_bg: Color32::from_rgb(0x34, 0x3A, 0x43),
                folder_icon: Color32::from_rgb(0xA5, 0xAC, 0xB5),
                folder_icon_active: Color32::from_rgb(0x65, 0xB9, 0xA5),
                add_folder_text: Color32::from_rgb(0xA5, 0xAC, 0xB5),
                add_folder_hover_bg: Color32::from_rgba_unmultiplied(255, 255, 255, 14),
                settings_text: Color32::from_rgb(0xA5, 0xAC, 0xB5),
                settings_hover_text: Color32::from_rgb(0xE8, 0xEA, 0xED),
                settings_hover_bg: Color32::from_rgba_unmultiplied(255, 255, 255, 14),
            }
        } else {
            Self {
                bg: Color32::from_rgb(0xF8, 0xFA, 0xF9),
                border: Color32::from_rgb(0xE5, 0xEB, 0xE8),
                brand_name: Color32::from_rgb(0x1E, 0x29, 0x3B),
                item_text: Color32::from_rgb(0x33, 0x41, 0x55),
                item_text_hover: Color32::from_rgb(0x0F, 0x17, 0x2A),
                item_hover_bg: Color32::from_rgba_unmultiplied(15, 118, 110, 15),
                item_active_bg: Color32::from_rgb(0xE1, 0xF3, 0xED),
                item_active_text: Color32::from_rgb(0x0F, 0x76, 0x6E),
                count: Color32::from_rgb(0x64, 0x74, 0x8B),
                section_title: Color32::from_rgb(0x64, 0x74, 0x8B),
                icon_add: Color32::from_rgb(0x0F, 0x76, 0x6E),
                icon_add_hover_bg: Color32::from_rgb(0xE1, 0xF3, 0xED),
                folder_icon: Color32::from_rgb(0x47, 0x55, 0x69),
                folder_icon_active: Color32::from_rgb(0x0F, 0x76, 0x6E),
                add_folder_text: Color32::from_rgb(0x0F, 0x76, 0x6E),
                add_folder_hover_bg: Color32::from_rgba_unmultiplied(15, 118, 110, 20),
                settings_text: Color32::from_rgb(0x64, 0x74, 0x8B),
                settings_hover_text: Color32::from_rgb(0x1E, 0x29, 0x3B),
                settings_hover_bg: Color32::from_rgba_unmultiplied(15, 23, 42, 13),
            }
        }
    }
}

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
        None => recent_entries(recent_files, pinned_files),
    };
    let source_title = match active_folder_idx {
        Some(idx) => folder_display_name(&state.folders[idx]),
        None => txt("Gần đây", "Recent").to_string(),
    };

    let full = ui.available_rect_before_wrap();
    let ui_scale = ui_scale_of(ui);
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

    // Cột trái: Sidebar `.nex-sidebar` (rộng 245px, padding 18px 14px, co theo tỉ lệ UI)
    let sidebar_inner = sidebar_rect.shrink2(vec2(14.0 * ui_scale, 18.0 * ui_scale));
    let logo_tex_id = state.brand_logo(ui.ctx()).map(TextureHandle::id);
    ui.scope_builder(
        egui::UiBuilder::new()
            .max_rect(sidebar_inner)
            .layout(egui::Layout::top_down(egui::Align::Min)),
        |ui| {
            ui.set_width(sidebar_inner.width());

            // 1. Brand header: padding 4px 10px 20px, logo 22px + chữ 16.5px, logo xoay -10° & phóng 1.1
            let brand_pad_top = 4.0 * ui_scale;
            let brand_pad_bottom = 20.0 * ui_scale;
            let logo_size = 22.0 * ui_scale;
            let (brand_rect, brand_resp) = ui.allocate_exact_size(
                vec2(
                    ui.available_width(),
                    brand_pad_top + logo_size + brand_pad_bottom,
                ),
                Sense::click(),
            );
            let brand_resp = brand_resp.on_hover_cursor(egui::CursorIcon::PointingHand);
            let brand_center_y = brand_rect.top() + brand_pad_top + logo_size * 0.5;
            if ui.is_rect_visible(brand_rect) {
                let ctx = ui.ctx().clone();
                let logo_t = ctx.animate_bool_with_time_and_easing(
                    brand_resp.id.with("logo"),
                    brand_resp.hovered(),
                    anim_secs(&ctx, 0.35),
                    ease_out_back,
                );
                let painter = ui.painter();
                let logo_center = pos2(
                    brand_rect.left() + 10.0 * ui_scale + logo_size * 0.5,
                    brand_center_y,
                );
                if let Some(tex_id) = logo_tex_id {
                    paint_brand_logo(
                        painter,
                        tex_id,
                        logo_center,
                        logo_size * (1.0 + 0.10 * logo_t),
                        (-10.0_f32).to_radians() * logo_t,
                    );
                }
                painter.text(
                    pos2(
                        brand_rect.left() + (10.0 + 22.0 + 10.0) * ui_scale,
                        brand_center_y,
                    ),
                    Align2::LEFT_CENTER,
                    "NexOffice",
                    FontId::proportional(16.5 * ui_scale),
                    sp.brand_name,
                );
            }
            if brand_resp.clicked() {
                state.source = HomeSource::Recent;
            }

            // 2. Mục Gần đây
            let recent_selected =
                matches!(state.source, HomeSource::Recent) || active_folder_idx.is_none();
            if sidebar_item(
                ui,
                &pal,
                &sp,
                ui_scale,
                txt("Gần đây", "Recent"),
                recent_files.len(),
                recent_selected,
                false,
                None,
                is_en,
            )
            .0
            {
                state.source = HomeSource::Recent;
            }
            ui.add_space(3.0 * ui_scale);

            // 3. Nhóm THƯ MỤC (margin-top 16px)
            ui.add_space(16.0 * ui_scale);
            if sidebar_section_header(
                ui,
                &sp,
                ui_scale,
                txt("THƯ MỤC", "FOLDERS"),
                if has_folder_picker {
                    Some(txt("Thêm thư mục mới", "Add folder"))
                } else {
                    None
                },
            ) {
                actions.add_folder = true;
            }
            ui.add_space(6.0 * ui_scale);

            let folders_snapshot = state.folders.clone();
            for (idx, dir) in folders_snapshot.iter().enumerate() {
                let count = if active_folder_idx == Some(idx) {
                    entries.len()
                } else {
                    count_folder_docs(dir)
                };
                let selected = active_folder_idx == Some(idx);
                let (clicked, removed) = sidebar_item(
                    ui,
                    &pal,
                    &sp,
                    ui_scale,
                    &folder_display_name(dir),
                    count,
                    selected,
                    true,
                    Some(dir),
                    is_en,
                );
                ui.add_space(3.0 * ui_scale);
                if removed {
                    actions.remove_folder = Some(idx);
                } else if clicked {
                    state.source = HomeSource::Folder(idx);
                }
            }

            if has_folder_picker {
                if folders_snapshot.is_empty() {
                    ui.add_space(6.0 * ui_scale);
                } else {
                    // margin-bottom 3px của folder-item + margin-top 6px của nút
                    ui.add_space(6.0 * ui_scale);
                }
                if sidebar_add_folder_link(ui, &sp, ui_scale, txt("Thêm thư mục", "Add folder"))
                {
                    actions.add_folder = true;
                }
            }

            // 4. Đáy sidebar: nút Cài đặt (full width, padding 9px 12px, gap 10px, icon 17px)
            ui.with_layout(egui::Layout::bottom_up(egui::Align::Min), |ui| {
                let ctx = ui.ctx().clone();
                let font_size = 14.0 * ui_scale;
                let icon_box = 17.0 * ui_scale;
                let gap = 10.0 * ui_scale;
                let pad_x = 12.0 * ui_scale;
                let pad_y = 9.0 * ui_scale;

                let label = txt("Cài đặt", "Settings");
                let galley = ui.painter().layout_no_wrap(
                    label.to_owned(),
                    FontId::proportional(font_size),
                    sp.settings_text,
                );
                let w = ui.available_width();
                let h = (galley.size().y + pad_y * 2.0).max(34.0 * ui_scale);
                let (rect, resp) = ui.allocate_exact_size(vec2(w, h), Sense::click());
                let resp = resp.on_hover_cursor(egui::CursorIcon::PointingHand);
                if ui.is_rect_visible(rect) {
                    let hov_t = ctx.animate_bool_with_time_and_easing(
                        resp.id.with("hov"),
                        resp.hovered(),
                        anim_secs(&ctx, 0.2),
                        egui::emath::easing::cubic_out,
                    );
                    let gear_t = ctx.animate_bool_with_time_and_easing(
                        resp.id.with("gear"),
                        resp.hovered(),
                        anim_secs(&ctx, 0.5),
                        ease_out_back,
                    );
                    let press_t = ctx.animate_bool_with_time_and_easing(
                        resp.id.with("press"),
                        resp.is_pointer_button_down_on(),
                        anim_secs(&ctx, 0.15),
                        egui::emath::easing::cubic_out,
                    );
                    let press_scale = 1.0 - 0.02 * press_t;
                    let btn_rect = Rect::from_center_size(rect.center(), rect.size() * press_scale);
                    let fg = sp
                        .settings_text
                        .lerp_to_gamma(sp.settings_hover_text, hov_t);
                    let radius =
                        CornerRadius::same((9.0 * ui_scale).round().clamp(1.0, 255.0) as u8);
                    let painter = ui.painter();
                    if hov_t > 0.01 {
                        painter.rect_filled(
                            btn_rect,
                            radius,
                            sp.settings_hover_bg.gamma_multiply(hov_t),
                        );
                    }
                    let left = btn_rect.left() + pad_x * press_scale;
                    let icon_center =
                        pos2(left + icon_box * press_scale / 2.0, btn_rect.center().y);
                    let rotation = std::f32::consts::FRAC_PI_2 * gear_t;
                    tab_strip::paint_gear_icon_rotated(
                        painter,
                        icon_center,
                        fg,
                        1.14 * ui_scale * press_scale,
                        rotation,
                    );
                    let text_pos = pos2(
                        left + (icon_box + gap) * press_scale,
                        btn_rect.center().y - galley.size().y / 2.0,
                    );
                    painter.galley(text_pos, galley, fg);
                }
                if resp
                    .on_hover_text(txt("Cài đặt (Ctrl+,)", "Settings (Ctrl+,)"))
                    .clicked()
                {
                    actions.open_settings = true;
                }
            });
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
                    // `.toolbar-actions { gap: 10px }`, co theo tỉ lệ UI.
                    ui.spacing_mut().item_spacing.x = 10.0 * ui_scale_of(ui);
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

            // 3. Hàng bộ lọc loại tệp + xóa lịch sử gần đây (lẻ/hàng loạt) + chuyển đổi Grid/List
            let is_recent_view = active_folder_idx.is_none();
            if !is_recent_view && state.select_mode {
                state.select_mode = false;
                state.selected_recent.clear();
            }
            let filtered = filter_entries(&entries, &state.search, state.filter);
            ui.horizontal(|ui| {
                filter_segmented_bar(ui, &pal, &mut state.filter, is_en);
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    ui.spacing_mut().item_spacing.x = 8.0;
                    let prev_view = state.view_mode;
                    view_mode_toggle(ui, &pal, &mut state.view_mode, is_en);
                    if state.view_mode != prev_view {
                        actions.view_mode_changed = Some(match state.view_mode {
                            HomeViewMode::Grid => HomeViewPref::Grid,
                            HomeViewMode::List => HomeViewPref::List,
                        });
                    }
                    if is_recent_view && !entries.is_empty() {
                        let danger_fg = if pal.dark {
                            Color32::from_rgb(0xE6, 0x8A, 0x8A)
                        } else {
                            Color32::from_rgb(0xB9, 0x1C, 0x1C)
                        };
                        let danger_border = if pal.dark {
                            Color32::from_rgb(0x6E, 0x3B, 0x3F)
                        } else {
                            Color32::from_rgb(0xF5, 0xC2, 0xC2)
                        };
                        if state.select_mode {
                            if compact_action_btn(
                                ui,
                                &pal,
                                txt("Hủy", "Cancel"),
                                pal.text,
                                pal.border,
                                true,
                            ) {
                                state.select_mode = false;
                                state.selected_recent.clear();
                            }
                            let selected_count = state.selected_recent.len();
                            let del_label = if is_en {
                                format!("Remove ({selected_count})")
                            } else {
                                format!("Xóa ({selected_count})")
                            };
                            if compact_action_btn(
                                ui,
                                &pal,
                                &del_label,
                                danger_fg,
                                danger_border,
                                selected_count > 0,
                            ) {
                                actions.remove_recent = state.selected_recent.drain().collect();
                                state.select_mode = false;
                            }
                            let all_selected = !filtered.is_empty()
                                && filtered
                                    .iter()
                                    .all(|e| state.selected_recent.contains(&e.path));
                            let sel_all_lbl = if all_selected {
                                txt("Bỏ chọn hết", "Deselect all")
                            } else {
                                txt("Chọn tất cả", "Select all")
                            };
                            if compact_action_btn(
                                ui,
                                &pal,
                                sel_all_lbl,
                                pal.text_strong,
                                pal.border,
                                !filtered.is_empty(),
                            ) {
                                if all_selected {
                                    for e in &filtered {
                                        state.selected_recent.remove(&e.path);
                                    }
                                } else {
                                    for e in &filtered {
                                        state.selected_recent.insert(e.path.clone());
                                    }
                                }
                            }
                        } else {
                            if compact_action_btn(
                                ui,
                                &pal,
                                txt("Xóa tất cả", "Clear all"),
                                danger_fg,
                                danger_border,
                                true,
                            ) {
                                actions.clear_recent = true;
                                state.selected_recent.clear();
                            }
                            if compact_action_btn(
                                ui,
                                &pal,
                                txt("Chọn nhiều", "Select"),
                                pal.text_strong,
                                pal.border,
                                true,
                            ) {
                                state.select_mode = true;
                                state.selected_recent.clear();
                            }
                        }
                    } else {
                        ui.label(
                            egui::RichText::new(txt("Sửa gần đây", "Last modified"))
                                .size(12.5)
                                .color(pal.text_muted),
                        );
                    }
                });
            });

            ui.add_space(16.0);

            // 4. Lưới hoặc danh sách tài liệu (mờ dần khi đổi nguồn, bộ lọc hay kiểu hiển thị)
            let docs_key = match state.source {
                HomeSource::Recent => 0_u64,
                HomeSource::Folder(i) => 1 + i as u64,
            } * 100
                + match state.filter {
                    HomeFilter::All => 0_u64,
                    HomeFilter::Kind(kind) => 1 + kind as u64,
                } * 10
                + state.view_mode as u64;
            let docs_fade = crate::motion::fade_progress(ui.ctx(), "home_docs", docs_key);
            egui::ScrollArea::vertical()
                .id_salt("nexoffice_home_docs_scroll")
                .auto_shrink([false, false])
                .show(ui, |ui| {
                    ui.set_opacity(crate::motion::content_opacity(docs_fade));
                    let slide = crate::motion::slide_y(docs_fade, 10.0);
                    if slide > 0.1 {
                        ui.add_space(slide);
                    }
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
                                        let thumb = state
                                            .request_thumbnail(&ctx, &entry.path, entry.modified)
                                            .cloned();
                                        let is_selected =
                                            state.selected_recent.contains(&entry.path);
                                        let is_pinned =
                                            is_recent_view && pinned_files.contains(&entry.path);
                                        let card_act = document_grid_card(
                                            ui,
                                            &pal,
                                            entry,
                                            thumb.as_ref(),
                                            col_w,
                                            is_en,
                                            is_recent_view,
                                            is_pinned,
                                            state.select_mode,
                                            is_selected,
                                            show_file_path,
                                        );
                                        if card_act.toggle_pin {
                                            actions.toggle_pin = Some(entry.path.clone());
                                        } else if card_act.remove {
                                            state.selected_recent.remove(&entry.path);
                                            actions.remove_recent.push(entry.path.clone());
                                        } else if card_act.toggle_select {
                                            if is_selected {
                                                state.selected_recent.remove(&entry.path);
                                            } else {
                                                state.selected_recent.insert(entry.path.clone());
                                            }
                                        } else if card_act.open {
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
                                let is_selected = state.selected_recent.contains(&entry.path);
                                let is_pinned =
                                    is_recent_view && pinned_files.contains(&entry.path);
                                let row_act = document_list_row(
                                    ui,
                                    &pal,
                                    entry,
                                    row_w,
                                    is_en,
                                    is_recent_view,
                                    is_pinned,
                                    state.select_mode,
                                    is_selected,
                                    show_file_path,
                                );
                                if row_act.toggle_pin {
                                    actions.toggle_pin = Some(entry.path.clone());
                                } else if row_act.remove {
                                    state.selected_recent.remove(&entry.path);
                                    actions.remove_recent.push(entry.path.clone());
                                } else if row_act.toggle_select {
                                    if is_selected {
                                        state.selected_recent.remove(&entry.path);
                                    } else {
                                        state.selected_recent.insert(entry.path.clone());
                                    }
                                } else if row_act.open {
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

#[allow(clippy::too_many_arguments)]
fn sidebar_item(
    ui: &mut egui::Ui,
    pal: &HomePalette,
    sp: &SidebarPalette,
    scale: f32,
    label: &str,
    count: usize,
    selected: bool,
    with_folder_icon: bool,
    removable_key: Option<&Path>,
    is_en: bool,
) -> (bool, bool) {
    let ctx = ui.ctx().clone();
    let w = ui.available_width();
    let pad_x = 12.0 * scale;
    let pad_y = 9.0 * scale;
    let radius_px = 9.0 * scale;
    let font_size = 14.0 * scale;
    let count_size = 13.0 * scale;
    let icon_size = 17.0 * scale;
    let icon_gap = 10.0 * scale;

    let count_galley = ui.painter().layout_no_wrap(
        count.to_string(),
        FontId::proportional(count_size),
        sp.count,
    );
    let text_x_offset = pad_x
        + if with_folder_icon {
            icon_size + icon_gap
        } else {
            0.0
        };
    let right_reserve = count_galley.size().x.max(22.0 * scale);
    let max_label_w = (w - text_x_offset - pad_x - right_reserve).max(20.0 * scale);
    let mut job = egui::text::LayoutJob::simple_singleline(
        label.to_owned(),
        FontId::proportional(font_size),
        sp.item_text,
    );
    job.wrap.max_width = max_label_w;
    job.wrap.max_rows = 1;
    job.wrap.overflow_character = Some('…');
    let label_galley = ui.painter().layout_job(job);
    let row_h = label_galley.size().y.max(count_galley.size().y) + pad_y * 2.0;
    let (rect, resp) = ui.allocate_exact_size(vec2(w, row_h), Sense::click());
    let resp = resp.on_hover_cursor(egui::CursorIcon::PointingHand);

    let rm_size = 22.0 * scale;
    let rm_rect = Rect::from_min_size(
        pos2(
            rect.right() - pad_x - rm_size,
            rect.center().y - rm_size * 0.5,
        ),
        vec2(rm_size, rm_size),
    );
    let pointer_in_row = resp.hovered()
        || ui
            .input(|i| i.pointer.hover_pos())
            .is_some_and(|p| rect.contains(p));
    let mut removed = false;
    let mut rm_hovered = false;
    let show_rm = removable_key.is_some() && pointer_in_row;
    if let Some(key) = removable_key
        && show_rm
    {
        let rm_resp = ui.interact(
            rm_rect,
            ui.make_persistent_id(("nex_sidebar_rm_folder", key)),
            Sense::click(),
        );
        rm_hovered = rm_resp.hovered();
        if rm_resp
            .on_hover_text(if is_en {
                "Unpin folder"
            } else {
                "Bỏ ghim thư mục"
            })
            .clicked()
        {
            removed = true;
        }
    }
    if ui.is_rect_visible(rect) {
        let hov_t = ctx.animate_bool_with_time_and_easing(
            resp.id.with("hov"),
            pointer_in_row,
            anim_secs(&ctx, 0.2),
            egui::emath::easing::cubic_out,
        );
        let press_t = ctx.animate_bool_with_time_and_easing(
            resp.id.with("press"),
            resp.is_pointer_button_down_on(),
            anim_secs(&ctx, 0.15),
            egui::emath::easing::cubic_out,
        );
        let icon_t = ctx.animate_bool_with_time_and_easing(
            resp.id.with("icon"),
            pointer_in_row,
            anim_secs(&ctx, 0.25),
            ease_out_back,
        );
        let press_scale = 1.0 - 0.02 * press_t;
        let btn_rect = Rect::from_center_size(rect.center(), rect.size() * press_scale);
        let radius = CornerRadius::same(radius_px.round().clamp(1.0, 255.0) as u8);
        let painter = ui.painter();
        if selected {
            painter.rect_filled(btn_rect, radius, sp.item_active_bg);
        } else if hov_t > 0.01 {
            painter.rect_filled(btn_rect, radius, sp.item_hover_bg.gamma_multiply(hov_t));
        }

        let left = btn_rect.left() + pad_x * press_scale;
        let mut x = left;
        if with_folder_icon {
            let icon_base = if selected {
                sp.folder_icon_active
            } else {
                sp.folder_icon
            };
            let icon_color = icon_base.lerp_to_gamma(sp.folder_icon_active, hov_t);
            let icon_center = pos2(left + icon_size * press_scale * 0.5, btn_rect.center().y);
            paint_sidebar_folder_icon(
                painter,
                icon_center,
                icon_size * press_scale,
                icon_color,
                -1.5 * scale * icon_t,
            );
            x += (icon_size + icon_gap) * press_scale;
        }

        let fg = if selected {
            sp.item_active_text
        } else {
            sp.item_text.lerp_to_gamma(sp.item_text_hover, hov_t)
        };
        painter.galley(
            pos2(x, btn_rect.center().y - label_galley.size().y / 2.0),
            label_galley,
            fg,
        );
        if show_rm {
            paint_remove_button(painter, rm_rect, rm_hovered, pal.dark, sp.count);
        } else {
            let count_fg = if selected {
                sp.item_active_text
            } else {
                sp.count
            };
            painter.galley(
                pos2(
                    btn_rect.right() - pad_x * press_scale - count_galley.size().x,
                    btn_rect.center().y - count_galley.size().y / 2.0,
                ),
                count_galley,
                count_fg,
            );
        }
    }
    (!removed && !rm_hovered && resp.clicked(), removed)
}

/// Vẽ logo PNG chính thức của NexOffice (`.brand-logo`) có thể xoay/phóng quanh tâm khi hover.
fn paint_brand_logo(
    painter: &egui::Painter,
    tex_id: TextureId,
    center: egui::Pos2,
    size: f32,
    rotation: f32,
) {
    let h = size * 0.5;
    let (sin, cos) = rotation.sin_cos();
    let mut mesh = egui::Mesh::with_texture(tex_id);
    let corners = [
        (-h, -h, 0.0, 0.0),
        (h, -h, 1.0, 0.0),
        (h, h, 1.0, 1.0),
        (-h, h, 0.0, 1.0),
    ];
    for (dx, dy, u, v) in corners {
        mesh.vertices.push(egui::epaint::Vertex {
            pos: pos2(
                center.x + dx * cos - dy * sin,
                center.y + dx * sin + dy * cos,
            ),
            uv: pos2(u, v),
            color: Color32::WHITE,
        });
    }
    mesh.add_triangle(0, 1, 2);
    mesh.add_triangle(0, 2, 3);
    painter.add(egui::Shape::mesh(mesh));
}

/// Icon thư mục `.icon-folder` (viewBox 24, stroke 2) có thể nhấc lên khi hover.
fn paint_sidebar_folder_icon(
    painter: &egui::Painter,
    center: egui::Pos2,
    size: f32,
    color: Color32,
    offset_y: f32,
) {
    let tr = |x: f32, y: f32| {
        pos2(
            center.x + (x - 12.0) / 24.0 * size,
            center.y + offset_y + (y - 12.0) / 24.0 * size,
        )
    };
    let stroke = Stroke::new(2.0 * size / 24.0, color);
    let arc = |cx: f32, cy: f32, a0: f32, a1: f32, out: &mut Vec<egui::Pos2>| {
        for i in 0..=4 {
            let t = i as f32 / 4.0;
            let a = a0 + (a1 - a0) * t;
            out.push(tr(cx + 2.0 * a.cos(), cy + 2.0 * a.sin()));
        }
    };
    let mut pts = Vec::with_capacity(32);
    pts.push(tr(4.0, 20.0));
    pts.push(tr(20.0, 20.0));
    arc(20.0, 18.0, std::f32::consts::FRAC_PI_2, 0.0, &mut pts);
    pts.push(tr(22.0, 8.0));
    arc(20.0, 8.0, 0.0, -std::f32::consts::FRAC_PI_2, &mut pts);
    pts.push(tr(12.07, 6.0));
    pts.push(tr(11.67, 5.92));
    pts.push(tr(11.15, 5.55));
    pts.push(tr(10.41, 5.1));
    pts.push(tr(9.59, 3.9));
    pts.push(tr(9.0, 3.3));
    pts.push(tr(7.93, 3.0));
    pts.push(tr(4.0, 3.0));
    arc(
        4.0,
        5.0,
        -std::f32::consts::FRAC_PI_2,
        -std::f32::consts::PI,
        &mut pts,
    );
    pts.push(tr(2.0, 18.0));
    pts.push(tr(2.2, 19.0));
    pts.push(tr(2.7, 19.7));
    pts.push(tr(4.0, 20.0));
    painter.add(egui::Shape::line(pts, stroke));
}

/// Dấu cộng nét mảnh (viewBox 24) dùng cho nút thêm thư mục.
fn paint_stroke_plus(
    painter: &egui::Painter,
    center: egui::Pos2,
    size: f32,
    color: Color32,
    svg_stroke: f32,
) {
    let tr = |x: f32, y: f32| {
        pos2(
            center.x + (x - 12.0) / 24.0 * size,
            center.y + (y - 12.0) / 24.0 * size,
        )
    };
    let stroke = Stroke::new(svg_stroke * size / 24.0, color);
    painter.line_segment([tr(12.0, 5.0), tr(12.0, 19.0)], stroke);
    painter.line_segment([tr(5.0, 12.0), tr(19.0, 12.0)], stroke);
}

/// Hàng tiêu đề nhóm `.section-header` (padding 0 8px 6px 12px) kèm nút `.btn-icon-add` 24×24.
fn sidebar_section_header(
    ui: &mut egui::Ui,
    sp: &SidebarPalette,
    scale: f32,
    title: &str,
    add_tooltip: Option<&str>,
) -> bool {
    let h = 24.0 * scale;
    let (rect, _) = ui.allocate_exact_size(vec2(ui.available_width(), h), Sense::hover());
    if ui.is_rect_visible(rect) {
        let mut job = egui::text::LayoutJob::default();
        job.append(
            title,
            0.0,
            egui::TextFormat {
                font_id: FontId::proportional(11.0 * scale),
                extra_letter_spacing: 0.44 * scale,
                color: sp.section_title,
                ..Default::default()
            },
        );
        let galley = ui.painter().layout_job(job);
        ui.painter().galley(
            pos2(
                rect.left() + 12.0 * scale,
                rect.center().y - galley.size().y * 0.5,
            ),
            galley,
            sp.section_title,
        );
    }
    let Some(tooltip) = add_tooltip else {
        return false;
    };
    let btn_size = 24.0 * scale;
    let btn_rect = Rect::from_min_size(
        pos2(
            rect.right() - 8.0 * scale - btn_size,
            rect.center().y - btn_size * 0.5,
        ),
        vec2(btn_size, btn_size),
    );
    let resp = ui
        .interact(
            btn_rect,
            ui.make_persistent_id("nex_sidebar_add_folder_btn"),
            Sense::click(),
        )
        .on_hover_cursor(egui::CursorIcon::PointingHand);
    if ui.is_rect_visible(btn_rect) {
        let ctx = ui.ctx().clone();
        let hov_t = ctx.animate_bool_with_time_and_easing(
            resp.id.with("hov"),
            resp.hovered(),
            anim_secs(&ctx, 0.2),
            egui::emath::easing::cubic_out,
        );
        let press_t = ctx.animate_bool_with_time_and_easing(
            resp.id.with("press"),
            resp.is_pointer_button_down_on(),
            anim_secs(&ctx, 0.15),
            egui::emath::easing::cubic_out,
        );
        let press_scale = 1.0 - 0.06 * press_t;
        let r = Rect::from_center_size(btn_rect.center(), btn_rect.size() * press_scale);
        let radius = CornerRadius::same((6.0 * scale).round().clamp(1.0, 255.0) as u8);
        let painter = ui.painter();
        if hov_t > 0.01 {
            painter.rect_filled(r, radius, sp.icon_add_hover_bg.gamma_multiply(hov_t));
        }
        paint_stroke_plus(
            painter,
            r.center(),
            15.0 * scale * press_scale,
            sp.icon_add,
            2.4,
        );
    }
    resp.on_hover_text(tooltip).clicked()
}

/// Nút `.btn-add-folder`: full width, padding 8px 12px, gap 8px, icon + 15px, chữ 13.5px teal.
fn sidebar_add_folder_link(
    ui: &mut egui::Ui,
    sp: &SidebarPalette,
    scale: f32,
    label: &str,
) -> bool {
    let ctx = ui.ctx().clone();
    let font_size = 13.5 * scale;
    let icon_size = 15.0 * scale;
    let gap = 8.0 * scale;
    let pad_x = 12.0 * scale;
    let pad_y = 8.0 * scale;
    let w = ui.available_width();
    let galley = ui.painter().layout_no_wrap(
        label.to_owned(),
        FontId::proportional(font_size),
        sp.add_folder_text,
    );
    let h = galley.size().y + pad_y * 2.0;
    let (rect, resp) = ui.allocate_exact_size(vec2(w, h), Sense::click());
    let resp = resp.on_hover_cursor(egui::CursorIcon::PointingHand);
    if ui.is_rect_visible(rect) {
        let hov_t = ctx.animate_bool_with_time_and_easing(
            resp.id.with("hov"),
            resp.hovered(),
            anim_secs(&ctx, 0.2),
            egui::emath::easing::cubic_out,
        );
        let press_t = ctx.animate_bool_with_time_and_easing(
            resp.id.with("press"),
            resp.is_pointer_button_down_on(),
            anim_secs(&ctx, 0.15),
            egui::emath::easing::cubic_out,
        );
        let press_scale = 1.0 - 0.02 * press_t;
        let btn_rect = Rect::from_center_size(rect.center(), rect.size() * press_scale);
        let radius = CornerRadius::same((9.0 * scale).round().clamp(1.0, 255.0) as u8);
        let painter = ui.painter();
        if hov_t > 0.01 {
            painter.rect_filled(
                btn_rect,
                radius,
                sp.add_folder_hover_bg.gamma_multiply(hov_t),
            );
        }
        let left = btn_rect.left() + pad_x * press_scale;
        let icon_center = pos2(left + icon_size * press_scale * 0.5, btn_rect.center().y);
        paint_stroke_plus(
            painter,
            icon_center,
            icon_size * press_scale,
            sp.add_folder_text,
            2.2,
        );
        let text_pos = pos2(
            left + (icon_size + gap) * press_scale,
            btn_rect.center().y - galley.size().y / 2.0,
        );
        painter.galley(text_pos, galley, sp.add_folder_text);
    }
    resp.clicked()
}

/// Ô tìm kiếm `.toolbar-search`: rộng 220px giãn lên 245px khi focus, icon kính lúp bên trái
/// phóng nhẹ khi focus, viền chuyển xám → teal kèm ring focus 3px; hỗ trợ Sáng/Tối và tỉ lệ UI.
fn search_box(ui: &mut egui::Ui, pal: &HomePalette, query: &mut String, hint: &str) {
    let scale = ui_scale_of(ui);
    let ctx = ui.ctx().clone();
    let box_id = ui.make_persistent_id("nexoffice_home_search_box");
    let input_id = ui.make_persistent_id("nexoffice_home_search_input");
    let focused = ctx.memory(|m| m.has_focus(input_id));
    let focus_t = ctx.animate_bool_with_time_and_easing(
        box_id.with("focus"),
        focused,
        0.25,
        egui::emath::easing::cubic_out,
    );
    let box_w = lerp_f32(220.0, 245.0, focus_t.clamp(0.0, 1.0)) * scale;
    let box_h = 36.0 * scale;
    let (rect, resp) = ui.allocate_exact_size(vec2(box_w, box_h), Sense::click());
    let resp = resp.on_hover_cursor(egui::CursorIcon::Text);
    if resp.clicked() {
        ctx.memory_mut(|m| m.request_focus(input_id));
    }
    let hovered = ui.rect_contains_pointer(rect);
    let hover_t = ctx.animate_bool_with_time_and_easing(
        box_id.with("hov"),
        hovered,
        0.2,
        egui::emath::easing::cubic_out,
    );
    let icon_t =
        ctx.animate_bool_with_time_and_easing(box_id.with("icon"), focused, 0.25, ease_out_back);
    if ui.is_rect_visible(rect) {
        let pad_x = 12.0 * scale;
        let icon_size = 16.0 * scale;
        let gap = 8.0 * scale;
        let radius_px = 9.0 * scale;
        let radius = CornerRadius::same(radius_px.round().clamp(1.0, 255.0) as u8);

        let (bg, base_border, hover_border, focus_border, icon_color, text_color, hint_color) =
            if pal.dark {
                (
                    Color32::from_rgb(0x2B, 0x30, 0x38),
                    Color32::from_rgb(0x3B, 0x42, 0x4C),
                    Color32::from_rgb(0x4C, 0x53, 0x5D),
                    Color32::from_rgb(0x65, 0xB9, 0xA5),
                    Color32::from_rgb(0xA5, 0xAC, 0xB5),
                    Color32::from_rgb(0xE8, 0xEA, 0xED),
                    Color32::from_rgb(0xA5, 0xAC, 0xB5),
                )
            } else {
                (
                    Color32::WHITE,
                    Color32::from_rgb(0xE2, 0xE8, 0xF0),
                    Color32::from_rgb(0xCB, 0xD5, 0xE1),
                    Color32::from_rgb(0x0F, 0x76, 0x6E),
                    Color32::from_rgb(0x64, 0x74, 0x8B),
                    Color32::from_rgb(0x1E, 0x29, 0x3B),
                    Color32::from_rgb(0x94, 0xA3, 0xB8),
                )
            };
        let focus_ring = if pal.dark {
            Color32::from_rgba_unmultiplied(101, 185, 165, 44)
        } else {
            Color32::from_rgba_unmultiplied(15, 118, 110, 31)
        };
        let border = base_border
            .lerp_to_gamma(hover_border, hover_t * (1.0 - focus_t))
            .lerp_to_gamma(focus_border, focus_t);
        let icon_fg = icon_color.lerp_to_gamma(focus_border, focus_t);

        {
            let painter = ui.painter();
            if focus_t > 0.01 {
                let ring_w = 3.0 * scale;
                painter.rect_stroke(
                    rect.expand(ring_w * 0.5),
                    CornerRadius::same((radius_px + ring_w * 0.5).round().clamp(1.0, 255.0) as u8),
                    Stroke::new(ring_w, focus_ring.gamma_multiply(focus_t)),
                    egui::StrokeKind::Middle,
                );
            }
            // viền ngoài cùng vẽ trước, nền phủ trong để viền nằm trọn 1px bên trong.
            painter.rect_filled(rect, radius, bg);
            painter.rect_stroke(
                rect,
                radius,
                Stroke::new(1.0, border),
                egui::StrokeKind::Inside,
            );
        }

        let inner = rect.shrink2(vec2(pad_x, 0.0));
        ui.scope_builder(
            egui::UiBuilder::new()
                .max_rect(inner)
                .layout(egui::Layout::left_to_right(egui::Align::Center)),
            |ui| {
                ui.spacing_mut().item_spacing.x = gap;
                let (icon_rect, _) =
                    ui.allocate_exact_size(vec2(icon_size, icon_size), Sense::hover());
                paint_magnifier_icon(
                    ui.painter(),
                    icon_rect.center(),
                    icon_size,
                    icon_fg,
                    1.0 + 0.10 * icon_t,
                    0.0,
                );
                let input_w = (inner.width() - icon_size - gap).max(24.0);
                ui.add(
                    egui::TextEdit::singleline(query)
                        .id(input_id)
                        .hint_text(egui::RichText::new(hint).color(hint_color))
                        .font(FontId::proportional(14.0 * scale))
                        .text_color(text_color)
                        .frame(egui::Frame::NONE)
                        .margin(egui::Margin::symmetric(0, 0))
                        .desired_width(input_w),
                );
            },
        );
    }
}

/// Icon kính lúp Lucide `search` (viewBox 24) có thể co/xoay quanh tâm.
fn paint_magnifier_icon(
    painter: &egui::Painter,
    center: egui::Pos2,
    size: f32,
    color: Color32,
    icon_scale: f32,
    rotation: f32,
) {
    let tr = |x: f32, y: f32| {
        let dx = (x - 12.0) * icon_scale;
        let dy = (y - 12.0) * icon_scale;
        let rx = dx * rotation.cos() - dy * rotation.sin();
        let ry = dx * rotation.sin() + dy * rotation.cos();
        pos2(center.x + rx / 24.0 * size, center.y + ry / 24.0 * size)
    };
    let stroke_w = 2.0 * size / 24.0 * icon_scale;
    let stroke = Stroke::new(stroke_w, color);
    painter.circle_stroke(tr(11.0, 11.0), 8.0 * size * icon_scale / 24.0, stroke);
    painter.line_segment([tr(21.0, 21.0), tr(16.7, 16.7)], stroke);
    painter.circle_filled(tr(21.0, 21.0), stroke_w * 0.5, color);
    painter.circle_filled(tr(16.7, 16.7), stroke_w * 0.5, color);
}

/// Icon tài liệu `.icon-doc` (viewBox 24): tờ giấy gấp góc kèm 2 dòng chữ, viền 2px.
fn paint_doc_file_svg_icon(
    painter: &egui::Painter,
    center: egui::Pos2,
    size: f32,
    color: Color32,
    offset_y: f32,
) {
    let w = size;
    let tr = |x: f32, y: f32| {
        pos2(
            center.x + (x - 12.0) / 24.0 * w,
            center.y + offset_y + (y - 12.0) / 24.0 * w,
        )
    };
    let stroke_w = 2.0 * w / 24.0;
    let stroke = Stroke::new(stroke_w, color);
    let arc = |cx: f32, cy: f32, a0: f32, a1: f32, out: &mut Vec<egui::Pos2>| {
        for i in 0..=4 {
            let t = i as f32 / 4.0;
            let a = a0 + (a1 - a0) * t;
            out.push(tr(cx + 2.0 * a.cos(), cy + 2.0 * a.sin()));
        }
    };
    let mut outline = Vec::with_capacity(24);
    outline.push(tr(14.5, 2.0));
    outline.push(tr(6.0, 2.0));
    arc(
        6.0,
        4.0,
        -std::f32::consts::FRAC_PI_2,
        -std::f32::consts::PI,
        &mut outline,
    );
    outline.push(tr(4.0, 20.0));
    arc(
        6.0,
        20.0,
        std::f32::consts::PI,
        std::f32::consts::FRAC_PI_2,
        &mut outline,
    );
    outline.push(tr(18.0, 22.0));
    arc(18.0, 20.0, std::f32::consts::FRAC_PI_2, 0.0, &mut outline);
    outline.push(tr(20.0, 7.5));
    outline.push(tr(14.5, 2.0));
    painter.add(egui::Shape::line(outline, stroke));
    // Góc giấy gấp: polyline 14 2 14 8 20 8.
    painter.add(egui::Shape::line(
        vec![tr(14.0, 2.0), tr(14.0, 8.0), tr(20.0, 8.0)],
        stroke,
    ));
    // Hai dòng chữ: (8,13)-(16,13) và (8,17)-(13,17).
    painter.line_segment([tr(8.0, 13.0), tr(16.0, 13.0)], stroke);
    painter.line_segment([tr(8.0, 17.0), tr(13.0, 17.0)], stroke);
}

/// Icon dấu cộng `.icon-plus` (viewBox 24, stroke-width 2.2) có thể xoay quanh tâm.
fn paint_plus_icon(
    painter: &egui::Painter,
    center: egui::Pos2,
    size: f32,
    color: Color32,
    rotation: f32,
) {
    let tr = |x: f32, y: f32| {
        let dx = x - 12.0;
        let dy = y - 12.0;
        let rx = dx * rotation.cos() - dy * rotation.sin();
        let ry = dx * rotation.sin() + dy * rotation.cos();
        pos2(center.x + rx / 24.0 * size, center.y + ry / 24.0 * size)
    };
    let stroke = Stroke::new(2.2 * size / 24.0, color);
    painter.line_segment([tr(12.0, 5.0), tr(12.0, 19.0)], stroke);
    painter.line_segment([tr(5.0, 12.0), tr(19.0, 12.0)], stroke);
}

/// Nút `.btn-open-doc`: nền trắng, viền slate, icon tờ tài liệu + chữ 14px,
/// hover nền xám nhạt + đổ bóng nhẹ, icon nhấc lên 1.5px & đổi teal, nhấn co còn 97%.
fn outlined_button(ui: &mut egui::Ui, pal: &HomePalette, label: &str) -> Response {
    let scale = ui_scale_of(ui);
    let ctx = ui.ctx().clone();
    let font_size = 14.0 * scale;
    let pad_x = 14.0 * scale;
    let gap = 7.0 * scale;
    let icon_size = 16.0 * scale;
    let h = 36.0 * scale;

    let (text_color, icon_base, icon_hover, bg, bg_hover, border, border_hover) = if pal.dark {
        (
            Color32::from_rgb(0xE8, 0xEA, 0xED),
            Color32::from_rgb(0xA5, 0xAC, 0xB5),
            Color32::from_rgb(0xE8, 0xEA, 0xED),
            Color32::from_rgb(0x2B, 0x30, 0x38),
            Color32::from_rgb(0x34, 0x3A, 0x43),
            Color32::from_rgb(0x3B, 0x42, 0x4C),
            Color32::from_rgb(0x4C, 0x53, 0x5D),
        )
    } else {
        (
            Color32::from_rgb(0x1E, 0x29, 0x3B),
            Color32::from_rgb(0x47, 0x55, 0x69),
            Color32::from_rgb(0x0F, 0x76, 0x6E),
            Color32::WHITE,
            Color32::from_rgb(0xF8, 0xFA, 0xFC),
            Color32::from_rgb(0xE2, 0xE8, 0xF0),
            Color32::from_rgb(0xCB, 0xD5, 0xE1),
        )
    };
    let galley = ui.painter().layout_no_wrap(
        label.to_owned(),
        FontId::proportional(font_size),
        text_color,
    );
    let w = pad_x * 2.0 + icon_size + gap + galley.size().x;
    let (rect, resp) = ui.allocate_exact_size(vec2(w, h), Sense::click());
    let resp = resp.on_hover_cursor(egui::CursorIcon::PointingHand);
    if ui.is_rect_visible(rect) {
        let anim_id = ui.make_persistent_id(("nexoffice_home_open_btn", ui.scope_id()));
        let hov_t = ctx.animate_bool_with_time_and_easing(
            anim_id.with("hov"),
            resp.hovered(),
            0.2,
            egui::emath::easing::cubic_out,
        );
        let icon_t = ctx.animate_bool_with_time_and_easing(
            anim_id.with("icon"),
            resp.hovered(),
            0.25,
            ease_out_back,
        );
        let press_t = ctx.animate_bool_with_time_and_easing(
            anim_id.with("press"),
            resp.is_pointer_button_down_on(),
            0.15,
            egui::emath::easing::cubic_out,
        );
        let press_scale = 1.0 - 0.03 * press_t;
        let btn_rect = Rect::from_center_size(rect.center(), rect.size() * press_scale);
        let radius_px = 9.0 * scale;
        let radius = CornerRadius::same(radius_px.round().clamp(1.0, 255.0) as u8);

        let painter = ui.painter();
        // Chế độ Sáng giữ box-shadow nhẹ khi hover; chế độ Tối phân lớp bằng nền + viền.
        if !pal.dark && hov_t > 0.01 {
            let shadow_alpha = 0.04 * 255.0 * hov_t;
            painter.add(
                egui::epaint::Shadow {
                    offset: [0, (2.0 * scale).round().clamp(0.0, 127.0) as i8],
                    blur: (6.0 * scale).round().clamp(0.0, 255.0) as u8,
                    spread: 0,
                    color: Color32::from_black_alpha(shadow_alpha.round().clamp(0.0, 255.0) as u8),
                }
                .as_shape(btn_rect, radius),
            );
        }
        painter.rect_filled(btn_rect, radius, bg.lerp_to_gamma(bg_hover, hov_t));
        painter.rect_stroke(
            btn_rect,
            radius,
            Stroke::new(1.0, border.lerp_to_gamma(border_hover, hov_t)),
            egui::StrokeKind::Inside,
        );

        let icon_color = icon_base.lerp_to_gamma(icon_hover, hov_t);
        let content_w = icon_size * press_scale + gap * press_scale + galley.size().x;
        let left = btn_rect.center().x - content_w / 2.0;
        let icon_center = pos2(left + icon_size * press_scale / 2.0, btn_rect.center().y);
        paint_doc_file_svg_icon(
            painter,
            icon_center,
            icon_size * press_scale,
            icon_color,
            -1.5 * scale * icon_t,
        );
        let text_pos = pos2(
            left + icon_size * press_scale + gap * press_scale,
            btn_rect.center().y - galley.size().y / 2.0,
        );
        painter.galley(text_pos, galley, text_color);
    }
    resp
}

/// Nút `.btn-create-new`: chế độ Tối dùng teal chính, hover teal sáng hơn, không đổ bóng;
/// chế độ Sáng giữ nền teal đậm #0f766e + bóng mềm như cũ; icon cộng xoay 90°, nhấn co còn 97%.
fn solid_teal_button(ui: &mut egui::Ui, pal: &HomePalette, label: &str) -> Response {
    let scale = ui_scale_of(ui);
    let ctx = ui.ctx().clone();
    let font_size = 14.0 * scale;
    let pad_x = 16.0 * scale;
    let gap = 7.0 * scale;
    let icon_size = 16.0 * scale;
    let h = 36.0 * scale;
    let (fg, bg_base, bg_hover, border) = if pal.dark {
        (pal.on_teal, pal.teal, pal.teal_hover, pal.teal)
    } else {
        (
            Color32::WHITE,
            Color32::from_rgb(0x0F, 0x76, 0x6E),
            Color32::from_rgb(0x0D, 0x69, 0x62),
            Color32::from_rgb(0x0F, 0x76, 0x6E),
        )
    };
    let galley = ui.painter().layout_no_wrap(
        label.to_owned(),
        FontId::proportional(font_size),
        fg,
    );
    let w = pad_x * 2.0 + icon_size + gap + galley.size().x;
    let (rect, resp) = ui.allocate_exact_size(vec2(w, h), Sense::click());
    let resp = resp.on_hover_cursor(egui::CursorIcon::PointingHand);
    if ui.is_rect_visible(rect) {
        let anim_id = ui.make_persistent_id(("nexoffice_home_new_btn", ui.scope_id()));
        let hov_t = ctx.animate_bool_with_time_and_easing(
            anim_id.with("hov"),
            resp.hovered(),
            0.2,
            egui::emath::easing::cubic_out,
        );
        let press_t = ctx.animate_bool_with_time_and_easing(
            anim_id.with("press"),
            resp.is_pointer_button_down_on(),
            0.15,
            egui::emath::easing::cubic_out,
        );
        let plus_t = ctx.animate_bool_with_time_and_easing(
            anim_id.with("plus"),
            resp.hovered(),
            0.3,
            ease_out_back,
        );
        let sheen_t = ctx.animate_bool_with_time_and_easing(
            anim_id.with("sheen"),
            resp.hovered(),
            0.45,
            egui::emath::easing::cubic_out,
        );
        let press_scale = 1.0 - 0.03 * press_t;
        let btn_rect = Rect::from_center_size(rect.center(), rect.size() * press_scale);
        let radius_px = 9.0 * scale;
        let radius = CornerRadius::same(radius_px.round().clamp(1.0, 255.0) as u8);

        // Nền teal chính → teal hover; viền cùng tông, bản Tối không đổ bóng.
        let bg = bg_base.lerp_to_gamma(bg_hover, hov_t);

        let painter = ui.painter();
        if !pal.dark && hov_t > 0.01 {
            painter.add(
                egui::epaint::Shadow {
                    offset: [0, (3.0 * scale).round().clamp(0.0, 127.0) as i8],
                    blur: (8.0 * scale).round().clamp(0.0, 255.0) as u8,
                    spread: 0,
                    color: Color32::from_rgba_unmultiplied(
                        15,
                        118,
                        110,
                        (0.22 * 255.0 * hov_t).round().clamp(0.0, 255.0) as u8,
                    ),
                }
                .as_shape(btn_rect, radius),
            );
        }
        painter.rect_filled(btn_rect, radius, bg);
        painter.rect_stroke(
            btn_rect,
            radius,
            Stroke::new(1.0, border),
            egui::StrokeKind::Inside,
        );
        // Vệt sáng ::before rộng 50%, lướt -100% → 160% trong 0.45s khi hover.
        if sheen_t > 0.001 && sheen_t < 0.999 {
            paint_hover_sheen(painter, btn_rect, radius_px, sheen_t, 0.18 * 255.0);
        }

        let content_w = icon_size * press_scale + gap * press_scale + galley.size().x;
        let left = btn_rect.center().x - content_w / 2.0;
        let icon_center = pos2(left + icon_size * press_scale / 2.0, btn_rect.center().y);
        paint_plus_icon(
            painter,
            icon_center,
            icon_size * press_scale,
            fg,
            std::f32::consts::FRAC_PI_2 * plus_t,
        );
        let text_pos = pos2(
            left + icon_size * press_scale + gap * press_scale,
            btn_rect.center().y - galley.size().y / 2.0,
        );
        painter.galley(text_pos, galley, fg);
    }
    resp
}

/// Biên trên/dưới của hình chữ nhật bo góc tại hoành độ `x`.
fn rounded_rect_y_bounds(rect: Rect, radius: f32, x: f32) -> (f32, f32) {
    let r = radius
        .min(rect.width() * 0.5)
        .min(rect.height() * 0.5)
        .max(0.0);
    if r <= 0.01 {
        return (rect.top(), rect.bottom());
    }
    let cx = if x < rect.left() + r {
        rect.left() + r
    } else if x > rect.right() - r {
        rect.right() - r
    } else {
        return (rect.top(), rect.bottom());
    };
    let dx = x - cx;
    let inside = (r * r - dx * dx).max(0.0).sqrt();
    (rect.top() + r - inside, rect.bottom() - r + inside)
}

/// Vệt sáng trắng mờ chạy ngang qua nút (`::before`, rộng 50% nút, alpha 0.18 ở giữa),
/// được cắt gọn theo 4 góc bo tròn bằng lưới tam giác.
fn paint_hover_sheen(
    painter: &egui::Painter,
    rect: Rect,
    radius: f32,
    progress: f32,
    peak_alpha: f32,
) {
    let w = rect.width();
    if w <= 1.0 {
        return;
    }
    let band_w = 0.50 * w;
    let band_left = rect.left() + (-1.0 + 2.6 * progress) * w;
    let center_x = band_left + band_w * 0.5;
    let half = (band_w * 0.5).max(1.0);
    const STEPS: u32 = 28;
    let mut mesh = egui::Mesh::default();
    let mut prev: Option<(u32, u32)> = None;
    for i in 0..=STEPS {
        let x = rect.left() + w * (i as f32 / STEPS as f32);
        let v = ((x - center_x) / half).abs();
        let alpha = if v < 1.0 {
            (peak_alpha * (1.0 - v)).clamp(0.0, 255.0)
        } else {
            0.0
        };
        let (y_top, y_bottom) = rounded_rect_y_bounds(rect, radius, x);
        if y_top >= y_bottom {
            prev = None;
            continue;
        }
        let color = Color32::from_rgba_unmultiplied(255, 255, 255, alpha.round() as u8);
        let idx_top = mesh.vertices.len() as u32;
        mesh.colored_vertex(pos2(x, y_top), color);
        let idx_bottom = mesh.vertices.len() as u32;
        mesh.colored_vertex(pos2(x, y_bottom), color);
        if let Some((pt, pb)) = prev {
            mesh.add_triangle(pt, idx_top, pb);
            mesh.add_triangle(idx_top, idx_bottom, pb);
        }
        prev = Some((idx_top, idx_bottom));
    }
    if mesh.vertices.len() >= 4 {
        painter.add(egui::Shape::mesh(mesh));
    }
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
        let hov_t = crate::motion::hover_t(
            ui.ctx(),
            ui.scope_id().with(("nex_qc_hov", kind as u8)),
            enabled && resp.hovered(),
        );
        let draw_rect = rect.translate(vec2(0.0, -1.5 * hov_t));
        let painter = ui.painter();
        let fill = pal.card_bg.lerp_to_gamma(pal.card_hover, hov_t);
        let border = if enabled {
            pal.border.lerp_to_gamma(pal.teal, 0.35 * hov_t)
        } else {
            pal.border
        };
        if !pal.dark && hov_t > 0.01 {
            painter.add(
                egui::epaint::Shadow {
                    offset: [0, 3],
                    blur: 10,
                    spread: 0,
                    color: Color32::from_black_alpha((24.0 * hov_t) as u8),
                }
                .as_shape(draw_rect, CornerRadius::same(10)),
            );
        }
        painter.rect(
            draw_rect,
            CornerRadius::same(10),
            fill,
            Stroke::new(1.0, border),
            egui::StrokeKind::Inside,
        );
        let icon_rect = Rect::from_min_size(
            pos2(draw_rect.left() + 14.0, draw_rect.center().y - 16.0),
            vec2(26.0, 32.0),
        );
        paint_doc_icon(painter, icon_rect, kind, enabled, pal.dark);
        let text_x = icon_rect.right() + 12.0;
        let title_color = if enabled {
            pal.text_strong
        } else {
            pal.text_muted
        };
        painter.text(
            pos2(text_x, draw_rect.center().y - 8.0),
            Align2::LEFT_CENTER,
            title,
            FontId::proportional(13.5),
            title_color,
        );
        painter.text(
            pos2(text_x, draw_rect.center().y + 9.0),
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
            let pill_slot = ui.painter().add(egui::Shape::Noop);
            let mut active_rect: Option<Rect> = None;
            ui.horizontal(|ui| {
                ui.spacing_mut().item_spacing.x = 2.0;
                for (val, label) in items {
                    let active = *filter == val;
                    let sel_t = crate::motion::hover_t(
                        ui.ctx(),
                        ui.scope_id().with(("nex_filter_txt", label)),
                        active,
                    );
                    let fg = pal.text.lerp_to_gamma(pal.seg_active_text, sel_t);
                    let galley = ui.painter().layout_no_wrap(
                        label.to_owned(),
                        FontId::proportional(12.5),
                        fg,
                    );
                    let w = (galley.size().x + 20.0).max(40.0);
                    let (rect, resp) = ui.allocate_exact_size(vec2(w, 26.0), Sense::click());
                    if active {
                        active_rect = Some(rect);
                    }
                    if ui.is_rect_visible(rect) {
                        if !active && resp.hovered() {
                            ui.painter()
                                .rect_filled(rect, CornerRadius::same(6), pal.canvas_bg);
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
            if let Some(target) = active_rect {
                let drawn = crate::motion::smooth_rect(
                    ui.ctx(),
                    ui.scope_id().with("nex_filter_pill"),
                    target,
                );
                ui.painter().set(
                    pill_slot,
                    egui::Shape::rect_filled(drawn, CornerRadius::same(6), pal.seg_active_bg),
                );
            }
        });
}

fn view_mode_toggle(ui: &mut egui::Ui, pal: &HomePalette, mode: &mut HomeViewMode, is_en: bool) {
    egui::Frame::NONE
        .fill(pal.card_bg)
        .stroke(Stroke::new(1.0, pal.border))
        .corner_radius(CornerRadius::same(8))
        .inner_margin(egui::Margin::same(3))
        .show(ui, |ui| {
            let pill_slot = ui.painter().add(egui::Shape::Noop);
            let mut active_rect: Option<Rect> = None;
            ui.horizontal(|ui| {
                ui.spacing_mut().item_spacing.x = 2.0;
                // List icon (right-to-left order means List is drawn first)
                let (list_rect, list_resp) =
                    ui.allocate_exact_size(vec2(26.0, 24.0), Sense::click());
                let list_active = *mode == HomeViewMode::List;
                if list_active {
                    active_rect = Some(list_rect);
                }
                let list_t = crate::motion::hover_t(
                    ui.ctx(),
                    ui.scope_id().with("nex_view_list_t"),
                    list_active,
                );
                if ui.is_rect_visible(list_rect) {
                    let c = pal.text_muted.lerp_to_gamma(pal.seg_active_text, list_t);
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
                if grid_active {
                    active_rect = Some(grid_rect);
                }
                let grid_t = crate::motion::hover_t(
                    ui.ctx(),
                    ui.scope_id().with("nex_view_grid_t"),
                    grid_active,
                );
                if ui.is_rect_visible(grid_rect) {
                    let c = pal.text_muted.lerp_to_gamma(pal.seg_active_text, grid_t);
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
            if let Some(target) = active_rect {
                let drawn = crate::motion::smooth_rect(
                    ui.ctx(),
                    ui.scope_id().with("nex_view_pill"),
                    target,
                );
                ui.painter().set(
                    pill_slot,
                    egui::Shape::rect_filled(drawn, CornerRadius::same(5), pal.seg_active_bg),
                );
            }
        });
}

fn preview_tint(kind: ModuleKind, dark: bool) -> Color32 {
    if dark {
        // Nền thumbnail trung tính theo Soft Graphite, không dùng tông nâu/tím.
        return Color32::from_rgb(0x24, 0x27, 0x2D);
    }
    match kind {
        ModuleKind::Word => Color32::from_rgb(0xE3, 0xEA, 0xFB),
        ModuleKind::Sheet => Color32::from_rgb(0xDD, 0xEF, 0xE5),
        ModuleKind::Deck => Color32::from_rgb(0xF9, 0xE8, 0xDC),
        ModuleKind::Pdf => Color32::from_rgb(0xF5, 0xE2, 0xE5),
    }
}

/// Vẽ icon tài liệu vector có góc gấp và chữ/biểu tượng đặc trưng (`W`, `X`, `P`, `PDF`).
pub(crate) fn paint_doc_icon(
    painter: &egui::Painter,
    rect: Rect,
    kind: ModuleKind,
    enabled: bool,
    dark: bool,
) {
    let base = tab_strip::accent_for(kind, dark);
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

#[allow(clippy::too_many_arguments)]
fn document_grid_card(
    ui: &mut egui::Ui,
    pal: &HomePalette,
    entry: &HomeEntry,
    thumb: Option<&TextureHandle>,
    width: f32,
    is_en: bool,
    allow_remove: bool,
    pinned: bool,
    select_mode: bool,
    selected: bool,
    show_file_path: bool,
) -> CardAction {
    let mut act = CardAction::default();
    let height = 186.0_f32;
    let (rect, resp) = ui.allocate_exact_size(vec2(width, height), Sense::click());
    let close_rect = Rect::from_center_size(
        pos2(rect.right() - 18.0, rect.top() + 18.0),
        vec2(22.0, 22.0),
    );
    let pointer_in_card = resp.hovered()
        || ui
            .input(|i| i.pointer.hover_pos())
            .is_some_and(|p| rect.contains(p));
    let mut close_hovered = false;
    if allow_remove && !select_mode && pointer_in_card {
        let close_resp = ui.interact(
            close_rect,
            ui.make_persistent_id(("nex_recent_grid_rm", &entry.path)),
            Sense::click(),
        );
        close_hovered = close_resp.hovered();
        if close_resp
            .on_hover_text(if is_en {
                "Remove from recent"
            } else {
                "Xóa khỏi Gần đây"
            })
            .clicked()
        {
            act.remove = true;
        }
    }
    if ui.is_rect_visible(rect) {
        let hov_t = crate::motion::hover_t(
            ui.ctx(),
            ui.scope_id().with(("nex_grid_hov", &entry.path)),
            resp.hovered() || close_hovered,
        );
        let painter = ui.painter();
        if !pal.dark && hov_t > 0.01 {
            painter.add(
                egui::epaint::Shadow {
                    offset: [0, 4],
                    blur: 14,
                    spread: 0,
                    color: Color32::from_black_alpha((28.0 * hov_t) as u8),
                }
                .as_shape(rect, CornerRadius::same(10)),
            );
        }
        let stroke_color = if selected {
            pal.teal
        } else {
            pal.border.lerp_to_gamma(pal.text_muted, 0.45 * hov_t)
        };
        painter.rect(
            rect,
            CornerRadius::same(10),
            if selected {
                pal.card_bg
                    .lerp_to_gamma(pal.teal_soft, if pal.dark { 1.0 } else { 0.35 })
            } else {
                pal.card_bg.lerp_to_gamma(pal.card_hover, 0.35 * hov_t)
            },
            Stroke::new(if selected { 1.4 } else { 1.0 + 0.2 * hov_t }, stroke_color),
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
            paint_thumbnail_image(painter, top_rect, tex, entry.kind, pal.dark);
        } else {
            paint_mini_preview(painter, top_rect, entry.kind, pal.dark);
        }

        if select_mode {
            paint_checkbox(
                painter,
                Rect::from_min_size(rect.min + vec2(10.0, 10.0), vec2(18.0, 18.0)),
                selected,
                pal,
            );
        } else if allow_remove && pointer_in_card {
            paint_remove_circle(painter, close_rect, close_hovered, pal.dark);
        }

        // Vùng thông tin phía dưới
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

        let meta = entry_meta(entry, is_en, pinned);
        let mut meta_job = egui::text::LayoutJob::simple_singleline(
            meta,
            FontId::proportional(12.0),
            if pinned {
                pal.teal_text
            } else {
                pal.text_muted
            },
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
    let resp = if show_file_path {
        resp.on_hover_text(entry.path.display().to_string())
    } else {
        resp
    };
    if allow_remove {
        resp.context_menu(|ui| {
            let label = if pinned {
                if is_en { "Unpin" } else { "Bỏ ghim" }
            } else if is_en {
                "Pin to top"
            } else {
                "Ghim lên đầu"
            };
            if ui.button(label).clicked() {
                act.toggle_pin = true;
                ui.close();
            }
        });
    }
    if !act.remove && !act.toggle_pin && !close_hovered && resp.clicked() {
        if select_mode {
            act.toggle_select = true;
        } else {
            act.open = true;
        }
    }
    act
}

fn paint_thumbnail_image(
    painter: &egui::Painter,
    area: Rect,
    tex: &TextureHandle,
    kind: ModuleKind,
    dark: bool,
) {
    let size = tex.size_vec2();
    if size.x <= 0.0 || size.y <= 0.0 {
        paint_mini_preview(painter, area, kind, dark);
        return;
    }
    let avail = area.shrink2(vec2(14.0, 9.0));
    let scale = (avail.width() / size.x).min(avail.height() / size.y);
    let draw_size = vec2(size.x * scale, size.y * scale);
    let img_rect = Rect::from_center_size(area.center(), draw_size);
    // Bản Sáng giữ bóng mềm dưới tờ giấy; bản Tối phân lớp bằng tờ giấy sáng trên nền thumbnail.
    if !dark {
        painter.rect_filled(
            img_rect.translate(vec2(0.0, 2.0)),
            CornerRadius::same(3),
            Color32::from_black_alpha(28),
        );
    }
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

fn paint_mini_preview(painter: &egui::Painter, area: Rect, kind: ModuleKind, dark: bool) {
    let accent = tab_strip::accent_for(kind, dark);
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

#[allow(clippy::too_many_arguments)]
fn document_list_row(
    ui: &mut egui::Ui,
    pal: &HomePalette,
    entry: &HomeEntry,
    width: f32,
    is_en: bool,
    allow_remove: bool,
    pinned: bool,
    select_mode: bool,
    selected: bool,
    show_file_path: bool,
) -> CardAction {
    let mut act = CardAction::default();
    let (rect, resp) = ui.allocate_exact_size(vec2(width, 44.0), Sense::click());
    let rm_rect =
        Rect::from_center_size(pos2(rect.right() - 20.0, rect.center().y), vec2(24.0, 24.0));
    let mut rm_hovered = false;
    if allow_remove && !select_mode {
        let rm_resp = ui.interact(
            rm_rect,
            ui.make_persistent_id(("nex_recent_list_rm", &entry.path)),
            Sense::click(),
        );
        rm_hovered = rm_resp.hovered();
        if rm_resp
            .on_hover_text(if is_en {
                "Remove from recent"
            } else {
                "Xóa khỏi Gần đây"
            })
            .clicked()
        {
            act.remove = true;
        }
    }
    if ui.is_rect_visible(rect) {
        let hov_t = crate::motion::hover_t(
            ui.ctx(),
            ui.scope_id().with(("nex_list_hov", &entry.path)),
            resp.hovered() || rm_hovered,
        );
        let painter = ui.painter();
        let fill = if selected {
            pal.teal_soft
        } else {
            pal.card_bg.lerp_to_gamma(pal.card_hover, hov_t)
        };
        let border_col = if selected {
            pal.teal
        } else {
            pal.border.lerp_to_gamma(pal.text_muted, 0.4 * hov_t)
        };
        painter.rect(
            rect,
            CornerRadius::same(8),
            fill,
            Stroke::new(if selected { 1.3 } else { 1.0 }, border_col),
            egui::StrokeKind::Inside,
        );
        let mut x = rect.left() + 14.0;
        if select_mode {
            paint_checkbox(
                painter,
                Rect::from_center_size(pos2(x + 8.0, rect.center().y), vec2(17.0, 17.0)),
                selected,
                pal,
            );
            x += 26.0;
        }
        let badge = Rect::from_center_size(pos2(x + 8.0, rect.center().y), vec2(18.0, 22.0));
        paint_doc_icon(painter, badge, entry.kind, true, pal.dark);

        let meta = entry_meta(entry, is_en, pinned);
        let meta_galley = painter.layout_no_wrap(
            meta,
            FontId::proportional(12.0),
            if pinned {
                pal.teal_text
            } else {
                pal.text_muted
            },
        );

        let right_reserve = if allow_remove && !select_mode {
            38.0
        } else {
            14.0
        };
        let meta_x = rect.right() - right_reserve - meta_galley.size().x;
        let name_x = badge.right() + 12.0;
        let max_name_w = (meta_x - 14.0 - name_x).max(40.0);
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
            pos2(meta_x, rect.center().y - meta_galley.size().y / 2.0),
            meta_galley,
            pal.text_muted,
        );
        if allow_remove && !select_mode {
            paint_remove_button(painter, rm_rect, rm_hovered, pal.dark, pal.text_muted);
        }
    }
    let resp = if show_file_path {
        resp.on_hover_text(entry.path.display().to_string())
    } else {
        resp
    };
    if allow_remove {
        resp.context_menu(|ui| {
            let label = if pinned {
                if is_en { "Unpin" } else { "Bỏ ghim" }
            } else if is_en {
                "Pin to top"
            } else {
                "Ghim lên đầu"
            };
            if ui.button(label).clicked() {
                act.toggle_pin = true;
                ui.close();
            }
        });
    }
    if !act.remove && !act.toggle_pin && !rm_hovered && resp.clicked() {
        if select_mode {
            act.toggle_select = true;
        } else {
            act.open = true;
        }
    }
    act
}

fn compact_action_btn(
    ui: &mut egui::Ui,
    pal: &HomePalette,
    label: &str,
    fg: Color32,
    border: Color32,
    enabled: bool,
) -> bool {
    let text_color = if enabled { fg } else { pal.text_muted };
    let galley =
        ui.painter()
            .layout_no_wrap(label.to_owned(), FontId::proportional(12.0), text_color);
    let w = (galley.size().x + 18.0).max(52.0);
    let (rect, resp) = ui.allocate_exact_size(
        vec2(w, 28.0),
        if enabled {
            Sense::click()
        } else {
            Sense::hover()
        },
    );
    if ui.is_rect_visible(rect) {
        let fill = if enabled && resp.hovered() {
            pal.card_hover
        } else {
            pal.card_bg
        };
        ui.painter().rect(
            rect,
            CornerRadius::same(7),
            fill,
            Stroke::new(1.0, if enabled { border } else { pal.border }),
            egui::StrokeKind::Inside,
        );
        ui.painter().galley(
            pos2(
                rect.center().x - galley.size().x / 2.0,
                rect.center().y - galley.size().y / 2.0,
            ),
            galley,
            text_color,
        );
    }
    enabled && resp.clicked()
}

fn paint_checkbox(painter: &egui::Painter, rect: Rect, checked: bool, pal: &HomePalette) {
    let fill = if checked { pal.teal } else { pal.card_bg };
    let stroke = if checked { pal.teal } else { pal.text_muted };
    painter.rect(
        rect,
        CornerRadius::same(4),
        fill,
        Stroke::new(1.2, stroke),
        egui::StrokeKind::Inside,
    );
    if checked {
        let s = Stroke::new(1.8, pal.on_teal);
        let c = rect.center();
        painter.line_segment([c + vec2(-3.8, 0.2), c + vec2(-1.0, 3.0)], s);
        painter.line_segment([c + vec2(-1.0, 3.0), c + vec2(4.2, -3.0)], s);
    }
}

fn paint_remove_button(
    painter: &egui::Painter,
    rect: Rect,
    hovered: bool,
    dark: bool,
    muted: Color32,
) {
    let fg = if hovered {
        if dark {
            Color32::from_rgb(0xE6, 0x8A, 0x8A)
        } else {
            Color32::from_rgb(0xDC, 0x26, 0x26)
        }
    } else {
        muted
    };
    if hovered {
        let bg = if dark {
            Color32::from_rgba_unmultiplied(0xE6, 0x8A, 0x8A, 38)
        } else {
            Color32::from_rgba_unmultiplied(0xDC, 0x26, 0x26, 26)
        };
        painter.rect_filled(rect, CornerRadius::same(6), bg);
    }
    let c = rect.center();
    let d = 4.0;
    let stroke = Stroke::new(1.4, fg);
    painter.line_segment([c + vec2(-d, -d), c + vec2(d, d)], stroke);
    painter.line_segment([c + vec2(d, -d), c + vec2(-d, d)], stroke);
}

fn paint_remove_circle(painter: &egui::Painter, rect: Rect, hovered: bool, dark: bool) {
    let bg = if hovered {
        if dark {
            Color32::from_rgb(0xA3, 0x4F, 0x4F)
        } else {
            Color32::from_rgb(0xDC, 0x26, 0x26)
        }
    } else if dark {
        Color32::from_rgba_unmultiplied(0x20, 0x23, 0x29, 220)
    } else {
        Color32::from_rgba_unmultiplied(0xFF, 0xFF, 0xFF, 235)
    };
    let fg = if hovered {
        Color32::WHITE
    } else if dark {
        Color32::from_rgb(0xA5, 0xAC, 0xB5)
    } else {
        Color32::from_rgb(0x47, 0x55, 0x69)
    };
    painter.circle(
        rect.center(),
        rect.width() * 0.5,
        bg,
        Stroke::new(1.0, Color32::from_black_alpha(30)),
    );
    let c = rect.center();
    let d = 3.5;
    let s = Stroke::new(1.4, fg);
    painter.line_segment([c + vec2(-d, -d), c + vec2(d, d)], s);
    painter.line_segment([c + vec2(d, -d), c + vec2(-d, d)], s);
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

    #[test]
    fn thumbnail_cache_invalidates_on_mtime_change_and_manual_clear() {
        let path = PathBuf::from("C:/docs/a.pdf");
        let t1 = SystemTime::UNIX_EPOCH + Duration::from_secs(100);
        let t2 = SystemTime::UNIX_EPOCH + Duration::from_secs(200);
        let mut state = HomeState::default();
        state
            .thumbs
            .insert(path.clone(), (Some(t1), ThumbState::Unavailable));
        assert!(state.thumbs.contains_key(&path));
        let ctx = egui::Context::default();
        assert!(state.request_thumbnail(&ctx, &path, Some(t1)).is_none());
        state.thumb_provider = Some(Arc::new(|_| None));
        let _ = state.request_thumbnail(&ctx, &path, Some(t2));
        assert!(matches!(
            state.thumbs.get(&path),
            Some((Some(m), ThumbState::Pending)) if *m == t2
        ));

        state
            .thumbs
            .insert(path.clone(), (Some(t2), ThumbState::Unavailable));
        state.invalidate_thumbnail(&path);
        assert!(!state.thumbs.contains_key(&path));
    }

    #[test]
    fn recent_entries_pin_to_top_without_duplicates() {
        let a = PathBuf::from("C:/docs/a.docx");
        let b = PathBuf::from("C:/docs/b.xlsx");
        let entries = recent_entries(&[a.clone(), b.clone()], &[b.clone()]);
        assert_eq!(entries.len(), 2);
        assert_eq!(entries[0].path, b);
        assert_eq!(entries[1].path, a);
    }
}
