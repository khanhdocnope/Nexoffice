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

mod paint;

use paint::*;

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
    teal_soft: Color32,
    teal_text: Color32,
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
            teal_soft: p.teal_soft,
            teal_text: p.teal_text,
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
                bg: Color32::from_rgb(0x1E, 0x22, 0x2A),
                border: Color32::from_rgb(0x31, 0x3A, 0x47),
                brand_name: Color32::from_rgb(0xF1, 0xF5, 0xF9),
                item_text: Color32::from_rgb(0xCB, 0xD5, 0xE1),
                item_text_hover: Color32::from_rgb(0xF8, 0xFA, 0xFC),
                item_hover_bg: Color32::from_rgba_unmultiplied(255, 255, 255, 15),
                item_active_bg: Color32::from_rgb(0x12, 0x3B, 0x36),
                item_active_text: Color32::from_rgb(0x6E, 0xE7, 0xB7),
                count: Color32::from_rgb(0x94, 0xA3, 0xB8),
                section_title: Color32::from_rgb(0x94, 0xA3, 0xB8),
                icon_add: Color32::from_rgb(0x34, 0xD3, 0x99),
                icon_add_hover_bg: Color32::from_rgb(0x1B, 0x3A, 0x35),
                folder_icon: Color32::from_rgb(0x94, 0xA3, 0xB8),
                folder_icon_active: Color32::from_rgb(0x34, 0xD3, 0x99),
                add_folder_text: Color32::from_rgb(0x34, 0xD3, 0x99),
                add_folder_hover_bg: Color32::from_rgba_unmultiplied(52, 211, 153, 26),
                settings_text: Color32::from_rgb(0x94, 0xA3, 0xB8),
                settings_hover_text: Color32::from_rgb(0xF1, 0xF5, 0xF9),
                settings_hover_bg: Color32::from_rgba_unmultiplied(255, 255, 255, 16),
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
                            Color32::from_rgb(0xF8, 0x71, 0x71)
                        } else {
                            Color32::from_rgb(0xB9, 0x1C, 0x1C)
                        };
                        let danger_border = if pal.dark {
                            Color32::from_rgb(0x7F, 0x1D, 0x1D)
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

#[cfg(test)]
mod tests;
