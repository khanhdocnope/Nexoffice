//! Cửa sổ Cài đặt chi tiết dạng nổi (overlay modal) cho NexOffice:
//! sidebar trái có tìm kiếm danh mục, khung phải hiển thị card cài đặt rõ ràng,
//! đồng bộ cả Light và Dark theo bảng màu slate + teal của NexOffice.

use std::path::PathBuf;

use egui::{
    Align2, Area, Color32, CornerRadius, FontId, Id, Order, Rect, Response, Sense, Stroke, pos2,
    vec2,
};

use crate::persistence::{
    HomeStart, HomeViewPref, HostLanguage, HostSettings, HostTheme, HostUiFont, HostUiScale,
    ModuleThemePref,
};
use crate::{OcrInstallAction, fonts};

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub(crate) enum SettingsTab {
    #[default]
    General,
    Appearance,
    Home,
    Windows,
    Tools,
    About,
}

impl SettingsTab {
    fn group_vi_en(self) -> (&'static str, &'static str) {
        match self {
            Self::General | Self::Appearance | Self::Home => ("CÁ NHÂN HÓA", "PERSONALIZE"),
            Self::Windows | Self::Tools | Self::About => ("HỆ THỐNG", "SYSTEM"),
        }
    }

    fn label(self, is_en: bool) -> &'static str {
        match (self, is_en) {
            (Self::General, false) => "Cài đặt chung",
            (Self::General, true) => "General",
            (Self::Appearance, false) => "Giao diện",
            (Self::Appearance, true) => "Appearance",
            (Self::Home, false) => "Trang chủ",
            (Self::Home, true) => "Home",
            (Self::Windows, false) => "Tệp & Windows",
            (Self::Windows, true) => "Files & Windows",
            (Self::Tools, false) => "OCR & Công cụ",
            (Self::Tools, true) => "OCR & Tools",
            (Self::About, false) => "Giới thiệu",
            (Self::About, true) => "About",
        }
    }

    fn keywords(self) -> &'static str {
        match self {
            Self::General => "ngon ngu language session khoi phuc phien gan day recent clear",
            Self::Appearance => {
                "giao dien sang toi dark light system theme font phong chu co chu scale size"
            }
            Self::Home => "trang chu home gan day recent folder thu muc luoi danh sach grid list",
            Self::Windows => "windows explorer open with mo bang lien ket du lieu data folder",
            Self::Tools => "ocr pdf mo hinh model download offline",
            Self::About => "gioi thieu about version phim tat shortcuts nexoffice",
        }
    }
}

#[derive(Default)]
pub(crate) struct SettingsModalState {
    pub open: bool,
    pub tab: SettingsTab,
    pub search: String,
    /// Trạng thái đăng ký Open with (làm mới khi mở tab Windows hoặc bấm nút).
    pub open_with_registered: Option<bool>,
    /// Kết quả gần nhất của thao tác cài/tải mô hình OCR (hiển thị ngay trong modal).
    pub ocr_status: Option<Result<String, String>>,
    /// Trạng thái bộ mô hình OCR đã tồn tại trong thư mục model (làm mới khi mở Cài đặt hoặc sau khi tải/cài).
    pub ocr_installed: bool,
}

/// Các thao tác liên quan tới Windows Explorer ("Mở bằng / Open with") do tầng app đăng ký.
pub trait ShellIntegration {
    fn is_open_with_registered(&self) -> bool;
    fn register_open_with(&self) -> Result<String, String>;
    fn unregister_open_with(&self) -> Result<String, String>;
    fn open_data_dir(&self, dir: &std::path::Path) -> Result<(), String>;
}

pub(crate) struct SettingsContext<'a> {
    pub settings: &'a HostSettings,
    pub recent_count: usize,
    pub folders: &'a [PathBuf],
    pub data_dir: Option<&'a PathBuf>,
    pub has_folder_picker: bool,
    pub has_ocr: bool,
    pub ocr_busy: bool,
    pub ocr_installed: bool,
    pub has_ocr_models_dir: bool,
    pub has_shell_integration: bool,
    pub is_en: bool,
}

#[derive(Default)]
pub(crate) struct SettingsActions {
    pub close: bool,
    pub next_settings: Option<HostSettings>,
    pub clear_recent: bool,
    pub add_folder: bool,
    pub remove_folder: Option<usize>,
    pub ocr_action: Option<OcrInstallAction>,
    pub open_ocr_models_dir: bool,
    pub register_open_with: bool,
    pub unregister_open_with: bool,
    pub open_data_dir: bool,
    pub refresh_shell_status: bool,
}

struct ModalPalette {
    dark: bool,
    backdrop: Color32,
    surface: Color32,
    card: Color32,
    card_hover: Color32,
    border: Color32,
    text_strong: Color32,
    text: Color32,
    text_muted: Color32,
    accent: Color32,
    accent_soft: Color32,
    accent_text: Color32,
    on_teal: Color32,
    danger_text: Color32,
    danger_border: Color32,
    seg_bg: Color32,
    seg_active_bg: Color32,
    seg_active_text: Color32,
    shadow: Color32,
}

impl ModalPalette {
    fn of(dark: bool) -> Self {
        let p = crate::theme::Palette::of(dark);
        Self {
            dark: p.dark,
            backdrop: p.backdrop,
            surface: p.canvas_bg,
            card: p.card_bg,
            card_hover: p.card_hover,
            border: p.border,
            text_strong: p.text_strong,
            text: p.text,
            text_muted: p.text_muted,
            accent: p.teal,
            accent_soft: p.teal_soft,
            accent_text: p.teal_text,
            on_teal: p.on_teal,
            danger_text: p.danger_text,
            danger_border: p.danger_border,
            seg_bg: p.seg_bg,
            seg_active_bg: p.seg_active_bg,
            seg_active_text: p.seg_active_text,
            shadow: p.shadow,
        }
    }
}

/// Bảng màu + tỉ lệ riêng cho sidebar Cài đặt, khớp đúng token của `.settings-sidebar`
/// (Sáng) và bản Tối tương ứng; mọi kích thước nhân theo `scale` (HostUiScale).
#[derive(Clone, Copy)]
struct SidebarPalette {
    scale: f32,
    bg: Color32,
    border: Color32,
    search_bg: Color32,
    search_focus_bg: Color32,
    search_border: Color32,
    search_border_hover: Color32,
    search_focus_border: Color32,
    search_focus_ring: Color32,
    search_icon: Color32,
    input_text: Color32,
    placeholder: Color32,
    group_title: Color32,
    text: Color32,
    text_hover: Color32,
    text_active: Color32,
    icon: Color32,
    icon_active: Color32,
    hover_bg: Color32,
    active_bg: Color32,
    active_bar: Color32,
    knob_fill: Color32,
    knob_fill_hover: Color32,
    knob_fill_active: Color32,
}

impl SidebarPalette {
    fn of(dark: bool, scale: f32) -> Self {
        if dark {
            Self {
                scale,
                bg: Color32::from_rgb(0x20, 0x23, 0x29),
                border: Color32::from_rgb(0x3B, 0x42, 0x4C),
                search_bg: Color32::from_rgb(0x2B, 0x30, 0x38),
                search_focus_bg: Color32::from_rgb(0x34, 0x3A, 0x43),
                search_border: Color32::from_rgb(0x3B, 0x42, 0x4C),
                search_border_hover: Color32::from_rgb(0x4C, 0x53, 0x5D),
                search_focus_border: Color32::from_rgb(0x65, 0xB9, 0xA5),
                search_focus_ring: Color32::from_rgba_unmultiplied(101, 185, 165, 48),
                search_icon: Color32::from_rgb(0xA5, 0xAC, 0xB5),
                input_text: Color32::from_rgb(0xE8, 0xEA, 0xED),
                placeholder: Color32::from_rgb(0xA5, 0xAC, 0xB5),
                group_title: Color32::from_rgb(0xA5, 0xAC, 0xB5),
                text: Color32::from_rgb(0xA5, 0xAC, 0xB5),
                text_hover: Color32::from_rgb(0xE8, 0xEA, 0xED),
                text_active: Color32::from_rgb(0x65, 0xB9, 0xA5),
                icon: Color32::from_rgb(0xA5, 0xAC, 0xB5),
                icon_active: Color32::from_rgb(0x65, 0xB9, 0xA5),
                hover_bg: Color32::from_rgba_unmultiplied(255, 255, 255, 14),
                active_bg: Color32::from_rgb(0x29, 0x44, 0x3F),
                active_bar: Color32::from_rgb(0x65, 0xB9, 0xA5),
                knob_fill: Color32::from_rgb(0x20, 0x23, 0x29),
                knob_fill_hover: Color32::from_rgb(0x2B, 0x30, 0x38),
                knob_fill_active: Color32::from_rgb(0x29, 0x44, 0x3F),
            }
        } else {
            Self {
                scale,
                bg: Color32::from_rgb(0xF8, 0xFA, 0xFC),
                border: Color32::from_rgb(0xE2, 0xE8, 0xF0),
                search_bg: Color32::from_rgb(0xF1, 0xF5, 0xF9),
                search_focus_bg: Color32::WHITE,
                search_border: Color32::from_rgb(0xE2, 0xE8, 0xF0),
                search_border_hover: Color32::from_rgb(0xCB, 0xD5, 0xE1),
                search_focus_border: Color32::from_rgb(0x10, 0xB9, 0x81),
                search_focus_ring: Color32::from_rgba_unmultiplied(16, 185, 129, 31),
                search_icon: Color32::from_rgb(0x64, 0x74, 0x8B),
                input_text: Color32::from_rgb(0x0F, 0x17, 0x2A),
                placeholder: Color32::from_rgb(0x94, 0xA3, 0xB8),
                group_title: Color32::from_rgb(0x64, 0x74, 0x8B),
                text: Color32::from_rgb(0x33, 0x41, 0x55),
                text_hover: Color32::from_rgb(0x0F, 0x17, 0x2A),
                text_active: Color32::from_rgb(0x04, 0x78, 0x57),
                icon: Color32::from_rgb(0x47, 0x55, 0x69),
                icon_active: Color32::from_rgb(0x05, 0x96, 0x69),
                hover_bg: Color32::from_rgba_unmultiplied(15, 23, 42, 10),
                active_bg: Color32::from_rgb(0xD1, 0xFA, 0xE5),
                active_bar: Color32::from_rgb(0x05, 0x96, 0x69),
                knob_fill: Color32::from_rgb(0xF8, 0xFA, 0xFC),
                knob_fill_hover: Color32::from_rgb(0xF1, 0xF5, 0xF9),
                knob_fill_active: Color32::from_rgb(0xD1, 0xFA, 0xE5),
            }
        }
    }
}

fn ui_scale_of(ctx: &egui::Context) -> f32 {
    ctx.global_style()
        .text_styles
        .get(&egui::TextStyle::Body)
        .map_or(1.0, |f| f.size / 13.0)
        .clamp(0.5, 2.0)
}

/// Xấp xỉ `cubic-bezier(0.34, 1.56, 0.64, 1)` — nảy nhẹ quá đích rồi trở về.
fn ease_out_back(t: f32) -> f32 {
    const C1: f32 = 1.70158;
    const C3: f32 = C1 + 1.0;
    let x = t - 1.0;
    1.0 + C3 * x * x * x + C1 * x * x
}

pub(crate) fn show_settings_modal(
    ctx: &egui::Context,
    state: &mut SettingsModalState,
    info: SettingsContext<'_>,
) -> SettingsActions {
    let mut actions = SettingsActions::default();
    if !state.open {
        return actions;
    }

    if ctx.input_mut(|i| i.consume_key(egui::Modifiers::NONE, egui::Key::Escape)) {
        actions.close = true;
        return actions;
    }

    let is_en = info.is_en;
    let txt = |vi: &'static str, en: &'static str| if is_en { en } else { vi };
    let pal = ModalPalette::of(ctx.global_style().visuals.dark_mode);
    let ui_scale = ui_scale_of(ctx);
    let sp = SidebarPalette::of(pal.dark, ui_scale);
    let screen = ctx.content_rect();

    let open_fade = crate::motion::enter_progress(ctx, "settings_open");

    // Backdrop mờ phủ toàn màn hình (bấm ra ngoài để đóng).
    Area::new(Id::unique("nexoffice_settings_backdrop"))
        .order(Order::Middle)
        .fixed_pos(screen.min)
        .show(ctx, |ui| {
            let (rect, resp) = ui.allocate_exact_size(screen.size(), Sense::click());
            ui.painter()
                .rect_filled(rect, 0.0, pal.backdrop.gamma_multiply(open_fade));
            if resp.clicked() {
                actions.close = true;
            }
        });

    let modal_w = (screen.width() - 48.0).clamp(420.0, 860.0);
    let modal_h = (screen.height() - 48.0).clamp(360.0, 590.0);
    let modal_size = vec2(modal_w, modal_h);
    // `.settings-sidebar` rộng 240px, co theo tỉ lệ UI và không chiếm quá 40% modal.
    let sidebar_w = (240.0 * ui_scale).min(modal_w * 0.40);

    let mut updated = info.settings.clone();
    let mut changed = false;

    Area::new(Id::unique("nexoffice_settings_modal"))
        .order(Order::Foreground)
        .anchor(
            Align2::CENTER_CENTER,
            vec2(0.0, crate::motion::slide_y(open_fade, 14.0)),
        )
        .show(ctx, |ui| {
            ui.set_opacity(crate::motion::content_opacity(open_fade));
            let (rect, _bg_resp) = ui.allocate_exact_size(modal_size, Sense::hover());
            let painter = ui.painter();

            // Đổ bóng mềm thật + khung nổi bo tròn 14px
            painter.add(
                egui::epaint::Shadow {
                    offset: [0, 10],
                    blur: 32,
                    spread: 0,
                    color: pal.shadow,
                }
                .as_shape(rect, CornerRadius::same(14)),
            );
            painter.rect_filled(rect, CornerRadius::same(14), pal.surface);

            let sidebar_rect = Rect::from_min_size(rect.min, vec2(sidebar_w, rect.height()));
            painter.rect_filled(
                sidebar_rect,
                CornerRadius {
                    nw: 14,
                    ne: 0,
                    sw: 14,
                    se: 0,
                },
                sp.bg,
            );
            painter.line_segment(
                [sidebar_rect.right_top(), sidebar_rect.right_bottom()],
                Stroke::new(1.0, sp.border),
            );
            painter.rect_stroke(
                rect,
                CornerRadius::same(14),
                Stroke::new(1.0, pal.border),
                egui::StrokeKind::Inside,
            );

            // Cột trái: Tìm kiếm + các mục cài đặt (theo `.settings-sidebar`).
            let side_inner = sidebar_rect.shrink2(vec2(12.0 * ui_scale, 16.0 * ui_scale));
            ui.scope_builder(
                egui::UiBuilder::new()
                    .max_rect(side_inner)
                    .layout(egui::Layout::top_down(egui::Align::Min)),
                |ui| {
                    ui.set_width(side_inner.width());
                    search_input(
                        ui,
                        &sp,
                        &mut state.search,
                        txt("Tìm kiếm cài đặt", "Search settings"),
                    );
                    ui.add_space(18.0 * ui_scale);

                    let q = state.search.trim().to_ascii_lowercase();
                    let all_tabs = [
                        SettingsTab::General,
                        SettingsTab::Appearance,
                        SettingsTab::Home,
                        SettingsTab::Windows,
                        SettingsTab::Tools,
                        SettingsTab::About,
                    ];
                    let mut last_group = "";
                    let nav_pill_slot = ui.painter().add(egui::Shape::Noop);
                    let nav_bar_slot = ui.painter().add(egui::Shape::Noop);
                    let mut active_nav_rect: Option<Rect> = None;
                    for tab in all_tabs {
                        let label = tab.label(is_en);
                        if !q.is_empty()
                            && !label.to_ascii_lowercase().contains(&q)
                            && !tab.keywords().contains(&q)
                        {
                            continue;
                        }
                        let grp = if is_en {
                            tab.group_vi_en().1
                        } else {
                            tab.group_vi_en().0
                        };
                        if grp != last_group {
                            if !last_group.is_empty() {
                                ui.add_space(14.0 * ui_scale);
                            }
                            let mut job = egui::text::LayoutJob::default();
                            job.append(
                                grp,
                                0.0,
                                egui::TextFormat {
                                    font_id: FontId::proportional(11.0 * ui_scale),
                                    extra_letter_spacing: 0.44 * ui_scale,
                                    color: sp.group_title,
                                    ..Default::default()
                                },
                            );
                            let galley = ui.painter().layout_job(job);
                            let title_h = galley.size().y + 6.0 * ui_scale;
                            let (title_rect, _) = ui.allocate_exact_size(
                                vec2(ui.available_width(), title_h),
                                Sense::hover(),
                            );
                            ui.painter().galley(
                                pos2(title_rect.left() + 12.0 * ui_scale, title_rect.top()),
                                galley,
                                sp.group_title,
                            );
                            last_group = grp;
                        }
                        let active = state.tab == tab;
                        let (clicked, row_rect) = nav_row(ui, &sp, tab, label, active);
                        if active {
                            active_nav_rect = Some(row_rect);
                        }
                        if clicked {
                            state.tab = tab;
                            if tab == SettingsTab::Windows {
                                actions.refresh_shell_status = true;
                            }
                        }
                        ui.add_space(2.0 * ui_scale);
                    }
                    if let Some(target) = active_nav_rect {
                        let drawn = if open_fade < 0.99 {
                            target
                        } else {
                            let y0 = crate::motion::smooth_f32(
                                ui.ctx(),
                                Id::unique("nexoffice_settings_nav_pill").with("y0"),
                                target.min.y,
                            );
                            Rect::from_min_size(pos2(target.min.x, y0), target.size())
                        };
                        let pill_radius =
                            CornerRadius::same((10.0 * ui_scale).round().clamp(1.0, 255.0) as u8);
                        ui.painter().set(
                            nav_pill_slot,
                            egui::Shape::rect_filled(drawn, pill_radius, sp.active_bg),
                        );
                        let bar_w = 3.0 * ui_scale;
                        let bar_h = (16.0 * ui_scale).min(drawn.height());
                        let bar_rect = Rect::from_center_size(
                            pos2(
                                drawn.left() + 4.0 * ui_scale + bar_w / 2.0,
                                drawn.center().y,
                            ),
                            vec2(bar_w, bar_h),
                        );
                        let bar_radius =
                            CornerRadius::same((4.0 * ui_scale).round().clamp(1.0, 255.0) as u8);
                        ui.painter().set(
                            nav_bar_slot,
                            egui::Shape::rect_filled(bar_rect, bar_radius, sp.active_bar),
                        );
                    }
                },
            );

            // Cột phải: Nội dung chi tiết + nút đóng tròn góc trên phải
            let content_rect = Rect::from_min_max(
                pos2(sidebar_rect.right(), rect.top()),
                rect.max,
            );
            let close_center = pos2(content_rect.right() - 28.0, content_rect.top() + 28.0);
            if close_circle_button(ui, &pal, close_center, txt("Đóng (Esc)", "Close (Esc)")) {
                actions.close = true;
            }

            let body_inner = Rect::from_min_max(
                pos2(content_rect.left() + 28.0, content_rect.top() + 24.0),
                pos2(content_rect.right() - 28.0, content_rect.bottom() - 22.0),
            );
            ui.scope_builder(
                egui::UiBuilder::new()
                    .max_rect(body_inner)
                    .layout(egui::Layout::top_down(egui::Align::Min)),
                |ui| {
                    ui.set_width(body_inner.width());
                    let body_fade = crate::motion::fade_progress(ui.ctx(), "settings_body", state.tab as u64);
                    ui.set_opacity(crate::motion::content_opacity(body_fade));
                    ui.add_space(crate::motion::slide_y(body_fade, 10.0));
                    let (heading, subtitle) = match state.tab {
                        SettingsTab::General => (
                            txt("Cài đặt chung", "General"),
                            txt(
                                "Ngôn ngữ, khôi phục phiên làm việc và lịch sử mở tệp.",
                                "Language, session restore and recent files history.",
                            ),
                        ),
                        SettingsTab::Appearance => (
                            txt("Giao diện", "Appearance"),
                            txt(
                                "Tùy chỉnh màu sáng/tối, phông chữ tiếng Việt và cỡ chữ ngoài app.",
                                "Customize light/dark theme, UI font family and text scale.",
                            ),
                        ),
                        SettingsTab::Home => (
                            txt("Trang chủ", "Home"),
                            txt(
                                "Chọn mục mở mặc định, kiểu hiển thị và các thư mục đã ghim.",
                                "Choose startup section, default layout and pinned folders.",
                            ),
                        ),
                        SettingsTab::Windows => (
                            txt("Tệp & Windows", "Files & Windows"),
                            txt(
                                "Tích hợp menu Mở bằng (Open with) trong File Explorer và thư mục cấu hình.",
                                "Integrate Windows File Explorer Open with menu and data folder.",
                            ),
                        ),
                        SettingsTab::Tools => (
                            txt("OCR & Công cụ", "OCR & Tools"),
                            txt(
                                "Quản lý mô hình nhận diện văn bản PDF (chạy ngoại tuyến mặc định).",
                                "Manage PDF text recognition models (offline by default).",
                            ),
                        ),
                        SettingsTab::About => (
                            txt("Giới thiệu", "About"),
                            txt(
                                "Thông tin phiên bản NexOffice và danh sách phím tắt nhanh.",
                                "NexOffice version info and keyboard shortcuts.",
                            ),
                        ),
                    };

                    ui.label(
                        egui::RichText::new(heading)
                            .size(21.0)
                            .strong()
                            .color(pal.text_strong),
                    );
                    ui.add_space(2.0);
                    ui.label(egui::RichText::new(subtitle).size(12.5).color(pal.text_muted));
                    ui.add_space(18.0);

                    egui::ScrollArea::vertical()
                        .id_salt("nexoffice_settings_scroll")
                        .auto_shrink([false, false])
                        .show(ui, |ui| match state.tab {
                            SettingsTab::General => {
                                render_general_tab(
                                    ui,
                                    &pal,
                                    &mut updated,
                                    &mut changed,
                                    &info,
                                    &mut actions,
                                );
                            }
                            SettingsTab::Appearance => {
                                render_appearance_tab(
                                    ui,
                                    &pal,
                                    &mut updated,
                                    &mut changed,
                                    is_en,
                                );
                            }
                            SettingsTab::Home => {
                                render_home_tab(
                                    ui,
                                    &pal,
                                    &mut updated,
                                    &mut changed,
                                    &info,
                                    &mut actions,
                                );
                            }
                            SettingsTab::Windows => {
                                render_windows_tab(ui, &pal, state, &info, &mut actions);
                            }
                            SettingsTab::Tools => {
                                render_tools_tab(ui, &pal, &info, state.ocr_status.as_ref(), &mut actions);
                            }
                            SettingsTab::About => {
                                render_about_tab(ui, &pal, is_en);
                            }
                        });
                },
            );
        });

    if changed {
        actions.next_settings = Some(updated);
    }
    actions
}

fn render_general_tab(
    ui: &mut egui::Ui,
    pal: &ModalPalette,
    settings: &mut HostSettings,
    changed: &mut bool,
    info: &SettingsContext<'_>,
    actions: &mut SettingsActions,
) {
    let is_en = info.is_en;
    let txt = |vi: &'static str, en: &'static str| if is_en { en } else { vi };

    setting_card(ui, pal, |ui| {
        setting_row(
            ui,
            pal,
            txt("Ngôn ngữ giao diện", "Interface language"),
            txt(
                "Áp dụng đồng bộ cho thanh tab, Trang chủ và mọi module.",
                "Applied across tab bar, Home Hub and all modules.",
            ),
            |ui| {
                if segmented_choice(
                    ui,
                    pal,
                    settings.language,
                    &[
                        (HostLanguage::Auto, txt("Tự động", "Auto")),
                        (HostLanguage::Vi, "Tiếng Việt"),
                        (HostLanguage::En, "English"),
                    ],
                )
                .map(|v| {
                    settings.language = v;
                    *changed = true;
                })
                .is_some()
                {}
            },
        );
        card_divider(ui, pal);
        setting_row(
            ui,
            pal,
            txt("Khôi phục phiên làm việc", "Restore previous session"),
            txt(
                "Tự mở lại các tab tài liệu đang mở ở lần thoát trước.",
                "Automatically reopen document tabs from your last session.",
            ),
            |ui| {
                let ui_scale = settings.ui_scale.factor();
                if toggle_switch(ui, ui_scale, &mut settings.restore_session).clicked() {
                    *changed = true;
                }
            },
        );
    });

    ui.add_space(14.0);
    setting_card(ui, pal, |ui| {
        let desc = if is_en {
            format!(
                "Currently keeping {} recent file entries.",
                info.recent_count
            )
        } else {
            format!("Hiện đang lưu {} tệp trong mục Gần đây.", info.recent_count)
        };
        setting_row(
            ui,
            pal,
            txt("Danh sách tệp gần đây", "Recent files history"),
            &desc,
            |ui| {
                let enabled = info.recent_count > 0;
                if action_button(ui, pal, txt("Xóa lịch sử", "Clear history"), enabled, true) {
                    actions.clear_recent = true;
                }
            },
        );
    });
}

fn render_appearance_tab(
    ui: &mut egui::Ui,
    pal: &ModalPalette,
    settings: &mut HostSettings,
    changed: &mut bool,
    is_en: bool,
) {
    let txt = |vi: &'static str, en: &'static str| if is_en { en } else { vi };

    ui.label(
        egui::RichText::new(txt("Chủ đề màu sắc", "Color theme"))
            .size(13.0)
            .strong()
            .color(pal.text_strong),
    );
    ui.add_space(8.0);
    let gap = 10.0;
    let card_w = ((ui.available_width() - 2.0 * gap) / 3.0).max(110.0);
    ui.horizontal(|ui| {
        ui.spacing_mut().item_spacing.x = gap;
        for (theme, title, desc) in [
            (
                HostTheme::System,
                txt("Theo hệ thống", "System"),
                txt("Đồng bộ Windows", "Match OS"),
            ),
            (
                HostTheme::Light,
                txt("Sáng", "Light"),
                txt("Nền sáng dịu mắt", "Crisp bright"),
            ),
            (
                HostTheme::Dark,
                txt("Tối", "Dark"),
                txt("Giảm mỏi mắt ban đêm", "Low-glare dark"),
            ),
        ] {
            if theme_option_card(ui, pal, theme, title, desc, card_w, settings.theme == theme) {
                settings.theme = theme;
                *changed = true;
            }
        }
    });

    ui.add_space(16.0);
    setting_card(ui, pal, |ui| {
        setting_row(
            ui,
            pal,
            txt("Màu sắc bên trong các app con", "Inner document apps theme"),
            txt(
                "Đồng bộ Word/Excel/PowerPoint/PDF với vỏ ngoài, cố định Sáng/Tối, hoặc để từng app tự chỉnh.",
                "Sync Word/Excel/PowerPoint/PDF with shell, force Light/Dark, or customize per app.",
            ),
            |ui| {
                if let Some(val) = segmented_choice(
                    ui,
                    pal,
                    settings.module_theme,
                    &[
                        (ModuleThemePref::SyncHost, txt("Đồng bộ", "Sync")),
                        (ModuleThemePref::Light, txt("Sáng", "Light")),
                        (ModuleThemePref::Dark, txt("Tối", "Dark")),
                        (ModuleThemePref::Independent, txt("Riêng", "Custom")),
                    ],
                ) {
                    settings.module_theme = val;
                    *changed = true;
                }
            },
        );
    });

    ui.add_space(16.0);
    setting_card(ui, pal, |ui| {
        setting_row(
            ui,
            pal,
            txt("Phông chữ giao diện", "UI font family"),
            txt(
                "Áp dụng cho thanh tab, Trang chủ, menu và cài đặt.",
                "Applied to tab bar, Home Hub, menus and settings.",
            ),
            |ui| {
                egui::ComboBox::from_id_salt("nexoffice_ui_font_combo")
                    .width(235.0)
                    .selected_text(settings.ui_font.label(is_en))
                    .show_ui(ui, |ui| {
                        for choice in HostUiFont::ALL {
                            let avail = fonts::is_font_available(choice);
                            let label = if avail {
                                choice.label(is_en).to_owned()
                            } else {
                                format!("{} ({})", choice.label(is_en), txt("không có", "missing"))
                            };
                            if ui
                                .add_enabled(
                                    avail,
                                    egui::Button::selectable(settings.ui_font == choice, label),
                                )
                                .clicked()
                            {
                                settings.ui_font = choice;
                                *changed = true;
                            }
                        }
                    });
            },
        );
        ui.add_space(8.0);
        // Khung xem trước tiếng Việt trực tiếp
        let preview_frame = egui::Frame::NONE
            .fill(pal.surface)
            .stroke(Stroke::new(1.0, pal.border))
            .corner_radius(CornerRadius::same(8))
            .inner_margin(egui::Margin::symmetric(12, 9));
        preview_frame.show(ui, |ui| {
            ui.set_width(ui.available_width());
            ui.label(
                egui::RichText::new(txt("Xem trước tiếng Việt:", "Sample preview:"))
                    .size(11.0)
                    .color(pal.text_muted),
            );
            ui.label(
                egui::RichText::new(txt(
                    "Trăm năm trong cõi người ta — Hợp chất chứa Nitrogen (Sửa gần đây • 123.456)",
                    "The quick brown fox jumps over the lazy dog — Q3 Report (Recent • 123,456)",
                ))
                .size(13.5 * settings.ui_scale.factor())
                .color(pal.text_strong),
            );
        });
        card_divider(ui, pal);
        setting_row(
            ui,
            pal,
            txt("Cỡ chữ giao diện", "Interface text size"),
            txt(
                "Điều chỉnh kích thước chữ hiển thị ở vùng điều khiển ngoài.",
                "Adjust text scale for outer chrome and Home Hub.",
            ),
            |ui| {
                if let Some(scale) = segmented_choice(
                    ui,
                    pal,
                    settings.ui_scale,
                    &[
                        (HostUiScale::Small, txt("Nhỏ", "Small")),
                        (HostUiScale::Normal, txt("Chuẩn", "Default")),
                        (HostUiScale::Large, txt("Lớn", "Large")),
                    ],
                ) {
                    settings.ui_scale = scale;
                    *changed = true;
                }
            },
        );
    });

    ui.add_space(12.0);
    ui.horizontal(|ui| {
        if action_button(
            ui,
            pal,
            txt("Khôi phục giao diện mặc định", "Reset appearance defaults"),
            settings.theme != HostTheme::System
                || settings.module_theme != ModuleThemePref::SyncHost
                || settings.ui_font != HostUiFont::Inter
                || settings.ui_scale != HostUiScale::Normal,
            false,
        ) {
            settings.theme = HostTheme::System;
            settings.module_theme = ModuleThemePref::SyncHost;
            settings.ui_font = HostUiFont::Inter;
            settings.ui_scale = HostUiScale::Normal;
            *changed = true;
        }
    });
}

fn render_home_tab(
    ui: &mut egui::Ui,
    pal: &ModalPalette,
    settings: &mut HostSettings,
    changed: &mut bool,
    info: &SettingsContext<'_>,
    actions: &mut SettingsActions,
) {
    let is_en = info.is_en;
    let txt = |vi: &'static str, en: &'static str| if is_en { en } else { vi };

    setting_card(ui, pal, |ui| {
        setting_row(
            ui,
            pal,
            txt("Mục mở mặc định", "Default startup section"),
            txt(
                "Trang được chọn sẵn mỗi khi mở Trang chủ.",
                "Section shown first whenever you enter Home.",
            ),
            |ui| {
                if let Some(start) = segmented_choice(
                    ui,
                    pal,
                    settings.home_start,
                    &[
                        (HomeStart::Recent, txt("Gần đây", "Recent")),
                        (HomeStart::FirstFolder, txt("Thư mục đầu", "First folder")),
                    ],
                ) {
                    settings.home_start = start;
                    *changed = true;
                }
            },
        );
        card_divider(ui, pal);
        setting_row(
            ui,
            pal,
            txt("Kiểu hiển thị mặc định", "Default view mode"),
            txt(
                "Chọn dạng lưới thẻ xem trước hoặc danh sách gọn.",
                "Choose preview card grid or compact list view.",
            ),
            |ui| {
                if let Some(view) = segmented_choice(
                    ui,
                    pal,
                    settings.home_view,
                    &[
                        (HomeViewPref::Grid, txt("Lưới", "Grid")),
                        (HomeViewPref::List, txt("Danh sách", "List")),
                    ],
                ) {
                    settings.home_view = view;
                    *changed = true;
                }
            },
        );
        card_divider(ui, pal);
        setting_row(
            ui,
            pal,
            txt("Hiển thị đường dẫn file", "Show file path"),
            txt(
                "Hiện đường dẫn đầy đủ khi rê chuột lên tệp ở Trang chủ và menu Gần đây.",
                "Show full file path on hover in Home Hub and Recent menu.",
            ),
            |ui| {
                let ui_scale = settings.ui_scale.factor();
                if toggle_switch(ui, ui_scale, &mut settings.show_file_path).clicked() {
                    *changed = true;
                }
            },
        );
    });

    ui.add_space(16.0);
    ui.horizontal(|ui| {
        ui.label(
            egui::RichText::new(txt("Thư mục đã ghim", "Pinned folders"))
                .size(13.0)
                .strong()
                .color(pal.text_strong),
        );
        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
            if info.has_folder_picker
                && action_button(ui, pal, txt("+ Thêm thư mục", "+ Add folder"), true, false)
            {
                actions.add_folder = true;
            }
        });
    });
    ui.add_space(8.0);
    setting_card(ui, pal, |ui| {
        if info.folders.is_empty() {
            ui.label(
                egui::RichText::new(txt("Chưa ghim thư mục nào.", "No pinned folders yet."))
                    .size(12.5)
                    .color(pal.text_muted),
            );
            return;
        }
        for (idx, dir) in info.folders.iter().enumerate() {
            if idx > 0 {
                card_divider(ui, pal);
            }
            ui.horizontal(|ui| {
                ui.vertical(|ui| {
                    let name = dir
                        .file_name()
                        .and_then(std::ffi::OsStr::to_str)
                        .unwrap_or("Folder");
                    ui.label(
                        egui::RichText::new(name)
                            .size(13.0)
                            .strong()
                            .color(pal.text_strong),
                    );
                    ui.label(
                        egui::RichText::new(dir.display().to_string())
                            .size(11.5)
                            .color(pal.text_muted),
                    );
                });
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    if action_button(ui, pal, txt("Gỡ", "Remove"), true, false) {
                        actions.remove_folder = Some(idx);
                    }
                });
            });
        }
    });
}

fn render_windows_tab(
    ui: &mut egui::Ui,
    pal: &ModalPalette,
    state: &SettingsModalState,
    info: &SettingsContext<'_>,
    actions: &mut SettingsActions,
) {
    let is_en = info.is_en;
    let txt = |vi: &'static str, en: &'static str| if is_en { en } else { vi };

    setting_card(ui, pal, |ui| {
        let registered = state.open_with_registered.unwrap_or(false);
        let status_label = if !info.has_shell_integration {
            txt(
                "Chỉ khả dụng trên bản chạy Windows.",
                "Available on Windows desktop builds only.",
            )
        } else if registered {
            txt(
                "Đã đăng ký — chuột phải tệp Office/PDF › Open with › NexOffice.",
                "Registered — right-click Office/PDF › Open with › NexOffice.",
            )
        } else {
            txt(
                "Chưa đăng ký. Ghi vào HKCU (không cần quyền Admin), có thể gỡ bất cứ lúc nào.",
                "Not registered. Writes to HKCU (no Admin required) and can be undone anytime.",
            )
        };
        setting_row(
            ui,
            pal,
            txt(
                "Menu mở nhanh File Explorer (Open with)",
                "File Explorer Open with menu",
            ),
            status_label,
            |ui| {
                if !info.has_shell_integration {
                    return;
                }
                if registered {
                    if action_button(ui, pal, txt("Gỡ đăng ký", "Unregister"), true, true) {
                        actions.unregister_open_with = true;
                    }
                } else if primary_button(ui, pal, txt("Đăng ký ngay", "Register now")) {
                    actions.register_open_with = true;
                }
            },
        );
        ui.add_space(6.0);
        ui.label(
            egui::RichText::new(txt(
                "Định dạng hỗ trợ: .docx, .doc, .rtf, .odt, .md, .xlsx, .xlsm, .xls, .ods, .csv, .pptx, .ppt, .odp, .pdf",
                "Supported types: .docx, .doc, .rtf, .odt, .md, .xlsx, .xlsm, .xls, .ods, .csv, .pptx, .ppt, .odp, .pdf",
            ))
            .size(11.5)
            .color(pal.text_muted),
        );
    });

    ui.add_space(14.0);
    setting_card(ui, pal, |ui| {
        let dir_text = info
            .data_dir
            .map(|p| p.display().to_string())
            .unwrap_or_else(|| txt("Không lưu ra đĩa", "In-memory only").to_string());
        setting_row(
            ui,
            pal,
            txt("Thư mục dữ liệu cấu hình", "App data folder"),
            &dir_text,
            |ui| {
                let enabled = info.has_shell_integration && info.data_dir.is_some();
                if action_button(ui, pal, txt("Mở thư mục", "Open folder"), enabled, false) {
                    actions.open_data_dir = true;
                }
            },
        );
    });
}

fn render_tools_tab(
    ui: &mut egui::Ui,
    pal: &ModalPalette,
    info: &SettingsContext<'_>,
    ocr_status: Option<&Result<String, String>>,
    actions: &mut SettingsActions,
) {
    let is_en = info.is_en;
    let txt = |vi: &'static str, en: &'static str| if is_en { en } else { vi };

    setting_card(ui, pal, |ui| {
        ui.label(
            egui::RichText::new(txt("Mô hình OCR cho PDF", "PDF OCR Models"))
                .size(13.5)
                .strong()
                .color(pal.text_strong),
        );
        ui.add_space(4.0);
        ui.label(
            egui::RichText::new(txt(
                "Mặc định NexOffice chạy hoàn toàn ngoại tuyến. Chọn một thư mục mô hình có sẵn hoặc đồng ý tải một lần hai tệp ONNX cố định (kiểm SHA-256, không gửi dữ liệu người dùng).",
                "NexOffice runs offline by default. Choose a pre-downloaded local folder, or consent to download the two fixed ONNX model files once (SHA-256 verified, zero telemetry).",
            ))
            .size(12.0)
            .color(pal.text_muted),
        );
        ui.add_space(4.0);
        ui.label(
            egui::RichText::new("text-detection.onnx + text-recognition.onnx (ocrs-models)")
                .size(11.5)
                .color(pal.text_muted),
        );
        ui.add_space(10.0);
        if info.ocr_installed && !info.ocr_busy && !matches!(ocr_status, Some(Ok(_))) {
            let t = crate::theme::Palette::of(ui.visuals().dark_mode);
            egui::Frame::NONE
                .fill(t.ok_bg)
                .stroke(Stroke::new(1.0, t.ok_border))
                .corner_radius(CornerRadius::same(8))
                .inner_margin(egui::Margin::symmetric(10, 7))
                .show(ui, |ui| {
                    ui.label(
                        egui::RichText::new(txt("✓ Đã tải công cụ OCR", "✓ OCR tools downloaded"))
                            .size(12.0)
                            .color(t.ok_text),
                    );
                });
            ui.add_space(8.0);
        }
        ui.horizontal(|ui| {
            let can_act = info.has_ocr && !info.ocr_busy;
            if action_button(
                ui,
                pal,
                txt("Cài từ thư mục...", "Install from folder..."),
                can_act,
                false,
            ) {
                actions.ocr_action = Some(OcrInstallAction::InstallLocalDir);
            }
            if info.ocr_installed {
                if action_button(ui, pal, txt("Tải lại", "Re-download"), can_act, false) {
                    actions.ocr_action = Some(OcrInstallAction::DownloadOnline);
                }
                if action_button(
                    ui,
                    pal,
                    txt("Mở thư mục model", "Open model folder"),
                    info.has_ocr_models_dir,
                    false,
                ) {
                    actions.open_ocr_models_dir = true;
                }
            } else if can_act
                && primary_button(ui, pal, txt("Tải 1 lần (SHA-256)", "Download once"))
            {
                actions.ocr_action = Some(OcrInstallAction::DownloadOnline);
            }
            if info.ocr_busy {
                ui.add_space(6.0);
                ui.spinner();
                ui.label(
                    egui::RichText::new(txt(
                        "Đang tải và xác minh SHA-256...",
                        "Downloading and verifying SHA-256...",
                    ))
                    .size(12.0)
                    .color(pal.text_muted),
                );
            }
        });
        if !info.ocr_busy
            && let Some(status) = ocr_status
        {
            ui.add_space(8.0);
            let t = crate::theme::Palette::of(ui.visuals().dark_mode);
            let (bg, border, fg, prefix) = match status {
                Ok(_) => (t.ok_bg, t.ok_border, t.ok_text, "✓ "),
                Err(_) => (t.err_bg, t.err_border, t.err_text, "⚠ "),
            };
            let msg = match status {
                Ok(m) | Err(m) => m,
            };
            egui::Frame::NONE
                .fill(bg)
                .stroke(Stroke::new(1.0, border))
                .corner_radius(CornerRadius::same(8))
                .inner_margin(egui::Margin::symmetric(10, 7))
                .show(ui, |ui| {
                    ui.label(
                        egui::RichText::new(format!("{prefix}{msg}"))
                            .size(12.0)
                            .color(fg),
                    );
                });
        }
    });
}

fn render_about_tab(ui: &mut egui::Ui, pal: &ModalPalette, is_en: bool) {
    let txt = |vi: &'static str, en: &'static str| if is_en { en } else { vi };

    setting_card(ui, pal, |ui| {
        ui.label(
            egui::RichText::new("NexOffice 0.2.0")
                .size(16.0)
                .strong()
                .color(pal.text_strong),
        );
        ui.add_space(4.0);
        ui.label(
            egui::RichText::new(txt(
                "Ứng dụng văn phòng tích hợp Word, Excel, PowerPoint và PDF",
                "Unified Windows office suite combining Word, Excel, PowerPoint and PDF in a single window. Offline-first, zero telemetry.",
            ))
            .size(12.5)
            .color(pal.text_muted),
        );
    });

    ui.add_space(14.0);
    ui.label(
        egui::RichText::new(txt("Phím tắt chính", "Keyboard shortcuts"))
            .size(13.0)
            .strong()
            .color(pal.text_strong),
    );
    ui.add_space(8.0);
    setting_card(ui, pal, |ui| {
        for (i, (key, vi, en)) in [
            ("Ctrl + O", "Mở tệp tài liệu", "Open document"),
            ("Ctrl + S", "Lưu tài liệu hiện tại", "Save active document"),
            ("Ctrl + Shift + S", "Lưu thành tệp mới", "Save as new file"),
            ("Ctrl + W", "Đóng tab đang mở", "Close active tab"),
            (
                "Ctrl + Tab",
                "Chuyển sang tab kế tiếp",
                "Switch to next tab",
            ),
            (
                "Ctrl + K / P",
                "Tìm nhanh tab, tệp, thư mục & lệnh",
                "Command Palette (tabs, files, actions)",
            ),
            (
                "Ctrl + Shift + T",
                "Mở lại tab vừa đóng",
                "Reopen last closed tab",
            ),
            ("Ctrl + ,", "Mở / đóng Cài đặt chi tiết", "Toggle Settings"),
        ]
        .into_iter()
        .enumerate()
        {
            if i > 0 {
                card_divider(ui, pal);
            }
            ui.horizontal(|ui| {
                ui.label(egui::RichText::new(txt(vi, en)).size(12.5).color(pal.text));
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    egui::Frame::NONE
                        .fill(pal.surface)
                        .stroke(Stroke::new(1.0, pal.border))
                        .corner_radius(CornerRadius::same(5))
                        .inner_margin(egui::Margin::symmetric(8, 2))
                        .show(ui, |ui| {
                            ui.label(egui::RichText::new(key).size(11.5).color(pal.text_strong));
                        });
                });
            });
        }
    });
}

/// Ô tìm kiếm sidebar theo `.search-box`: nền xám nhạt, focus đổi nền trắng + viền/ring xanh.
fn search_input(ui: &mut egui::Ui, sp: &SidebarPalette, query: &mut String, hint: &str) {
    let scale = sp.scale;
    let box_id = ui.make_persistent_id("nexoffice_settings_search_box");
    let input_id = ui.make_persistent_id("nexoffice_settings_search_input");
    let h = 36.0 * scale;
    let pad_x = 12.0 * scale;
    let gap = 8.0 * scale;
    let icon_size = 15.0 * scale;
    let (rect, resp) = ui.allocate_exact_size(vec2(ui.available_width(), h), Sense::click());
    let resp = resp.on_hover_cursor(egui::CursorIcon::Text);
    if resp.clicked() {
        ui.ctx().memory_mut(|m| m.request_focus(input_id));
    }
    let focused = ui.ctx().memory(|m| m.has_focus(input_id));
    let hovered = ui.rect_contains_pointer(rect);
    let focus_t = ui.ctx().animate_bool_with_time_and_easing(
        box_id.with("focus"),
        focused,
        0.2,
        egui::emath::easing::cubic_out,
    );
    let hover_t = ui.ctx().animate_bool_with_time_and_easing(
        box_id.with("hover"),
        hovered,
        0.2,
        egui::emath::easing::cubic_out,
    );
    if ui.is_rect_visible(rect) {
        let radius_px = 10.0 * scale;
        let radius = CornerRadius::same(radius_px.round().clamp(1.0, 255.0) as u8);
        {
            let painter = ui.painter();
            if focus_t > 0.01 {
                let ring_w = 3.0 * scale;
                painter.rect_stroke(
                    rect.expand(ring_w * 0.5),
                    CornerRadius::same((radius_px + ring_w * 0.5).round().clamp(1.0, 255.0) as u8),
                    Stroke::new(ring_w, sp.search_focus_ring.gamma_multiply(focus_t)),
                    egui::StrokeKind::Middle,
                );
            }
            let bg = sp.search_bg.lerp_to_gamma(sp.search_focus_bg, focus_t);
            let border = sp
                .search_border
                .lerp_to_gamma(sp.search_border_hover, hover_t * (1.0 - focus_t))
                .lerp_to_gamma(sp.search_focus_border, focus_t);
            painter.rect(
                rect,
                radius,
                bg,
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
                paint_search_svg_icon(
                    ui.painter(),
                    icon_rect,
                    sp.search_icon,
                    2.0 * icon_size / 24.0,
                );
                let input_w = (inner.width() - icon_size - gap).max(20.0);
                ui.add(
                    egui::TextEdit::singleline(query)
                        .id(input_id)
                        .hint_text(egui::RichText::new(hint).color(sp.placeholder))
                        .font(FontId::proportional(13.5 * scale))
                        .text_color(sp.input_text)
                        .frame(egui::Frame::NONE)
                        .margin(egui::Margin::symmetric(0, 0))
                        .desired_width(input_w),
                );
            },
        );
    }
}

fn paint_search_svg_icon(painter: &egui::Painter, rect: Rect, color: Color32, stroke_w: f32) {
    let p = |x: f32, y: f32| {
        pos2(
            rect.left() + x / 24.0 * rect.width(),
            rect.top() + y / 24.0 * rect.height(),
        )
    };
    let stroke = Stroke::new(stroke_w, color);
    painter.circle_stroke(p(11.0, 11.0), 8.0 / 24.0 * rect.width(), stroke);
    painter.line_segment([p(21.0, 21.0), p(16.7, 16.7)], stroke);
    painter.circle_filled(p(21.0, 21.0), stroke_w * 0.5, color);
    painter.circle_filled(p(16.7, 16.7), stroke_w * 0.5, color);
}

fn nav_row(
    ui: &mut egui::Ui,
    sp: &SidebarPalette,
    tab: SettingsTab,
    label: &str,
    active: bool,
) -> (bool, Rect) {
    let scale = sp.scale;
    let ctx = ui.ctx().clone();
    let h = 37.0 * scale;
    let (rect, resp) = ui.allocate_exact_size(vec2(ui.available_width(), h), Sense::click());
    let resp = resp.on_hover_cursor(egui::CursorIcon::PointingHand);
    let anim_id = ui.make_persistent_id(("nexoffice_settings_nav", tab as u8));
    let hovered = resp.hovered();
    let hover_t = ctx.animate_bool_with_time_and_easing(
        anim_id.with("hov"),
        hovered && !active,
        0.2,
        egui::emath::easing::cubic_out,
    );
    let act_t = ctx.animate_bool_with_time_and_easing(
        anim_id.with("act"),
        active,
        0.2,
        egui::emath::easing::cubic_out,
    );
    let press_t = ctx.animate_bool_with_time_and_easing(
        anim_id.with("press"),
        resp.is_pointer_button_down_on(),
        0.15,
        egui::emath::easing::cubic_out,
    );
    if ui.is_rect_visible(rect) {
        let press_scale = 1.0 - 0.02 * press_t;
        let btn_rect = Rect::from_center_size(rect.center(), rect.size() * press_scale);
        {
            let painter = ui.painter();
            if hover_t > 0.01 && act_t < 0.99 {
                let radius = CornerRadius::same((10.0 * scale).round().clamp(1.0, 255.0) as u8);
                painter.rect_filled(
                    btn_rect,
                    radius,
                    sp.hover_bg.gamma_multiply(hover_t * (1.0 - act_t)),
                );
            }
        }
        let text_base = sp.text.lerp_to_gamma(sp.text_hover, hover_t);
        let text_color = text_base.lerp_to_gamma(sp.text_active, act_t);
        let icon_color = sp.icon.lerp_to_gamma(sp.icon_active, act_t);
        let icon_size = 18.0 * scale;
        let icon_rect = Rect::from_center_size(
            pos2(btn_rect.left() + (12.0 + 9.0) * scale, btn_rect.center().y),
            vec2(icon_size, icon_size),
        );
        let galley = ui.painter().layout_no_wrap(
            label.to_owned(),
            FontId::proportional(14.0 * scale),
            text_color,
        );
        let painter = ui.painter();
        paint_nav_svg_icon(
            painter, &ctx, anim_id, icon_rect, tab, icon_color, sp, hovered, act_t,
        );
        painter.galley(
            pos2(
                btn_rect.left() + (12.0 + 18.0 + 12.0) * scale,
                btn_rect.center().y - galley.size().y / 2.0,
            ),
            galley,
            text_color,
        );
    }
    (resp.clicked(), rect)
}

fn cubic_points(
    out: &mut Vec<(f32, f32)>,
    p0: (f32, f32),
    p1: (f32, f32),
    p2: (f32, f32),
    p3: (f32, f32),
) {
    const STEPS: u32 = 8;
    for i in 1..=STEPS {
        let t = i as f32 / STEPS as f32;
        let u = 1.0 - t;
        let x =
            u * u * u * p0.0 + 3.0 * u * u * t * p1.0 + 3.0 * u * t * t * p2.0 + t * t * t * p3.0;
        let y =
            u * u * u * p0.1 + 3.0 * u * u * t * p1.1 + 3.0 * u * t * t * p2.1 + t * t * t * p3.1;
        out.push((x, y));
    }
}

/// Viền icon bảng màu (Lucide `palette`) lấy đúng từ path SVG trong HTML.
fn palette_outline_points() -> Vec<(f32, f32)> {
    let mut pts: Vec<(f32, f32)> = vec![(12.0, 2.0)];
    cubic_points(&mut pts, (12.0, 2.0), (6.5, 2.0), (2.0, 6.5), (2.0, 12.0));
    cubic_points(
        &mut pts,
        (2.0, 12.0),
        (2.0, 17.5),
        (6.5, 22.0),
        (12.0, 22.0),
    );
    cubic_points(
        &mut pts,
        (12.0, 22.0),
        (12.926, 22.0),
        (13.648, 21.254),
        (13.648, 20.312),
    );
    cubic_points(
        &mut pts,
        (13.648, 20.312),
        (13.648, 19.875),
        (13.468, 19.477),
        (13.211, 19.187),
    );
    cubic_points(
        &mut pts,
        (13.211, 19.187),
        (12.921, 18.898),
        (12.773, 18.535),
        (12.773, 18.062),
    );
    // Cung tròn `a 1.64 1.64 0 0 1 1.668 -1.668` (tâm 14.441, 18.062; 180° → 270°).
    const ARC_STEPS: u32 = 6;
    let (cx, cy, r) = (14.441_f32, 18.062_f32, 1.668_f32);
    for i in 1..=ARC_STEPS {
        let a = std::f32::consts::PI + std::f32::consts::FRAC_PI_2 * (i as f32 / ARC_STEPS as f32);
        pts.push((cx + r * a.cos(), cy + r * a.sin()));
    }
    pts.push((16.437, 16.394));
    cubic_points(
        &mut pts,
        (16.437, 16.394),
        (19.488, 16.394),
        (21.992, 13.891),
        (21.992, 10.84),
    );
    cubic_points(
        &mut pts,
        (21.992, 10.84),
        (21.965, 6.012),
        (17.461, 2.0),
        (12.0, 2.0),
    );
    if pts.len() > 1 {
        pts.pop();
    }
    pts
}

/// Vẽ 6 icon Lucide 18px của sidebar kèm micro-animation đúng như CSS.
#[allow(clippy::too_many_arguments)]
fn paint_nav_svg_icon(
    painter: &egui::Painter,
    ctx: &egui::Context,
    anim_id: Id,
    rect: Rect,
    tab: SettingsTab,
    color: Color32,
    sp: &SidebarPalette,
    hovered: bool,
    active_t: f32,
) {
    let w = rect.width();
    let to_pt = |x: f32, y: f32| pos2(rect.left() + x / 24.0 * w, rect.top() + y / 24.0 * w);
    let stroke_w = 2.0 * w / 24.0;
    let stroke = Stroke::new(stroke_w, color);
    let px = |v: f32| v / 24.0 * w;
    match tab {
        SettingsTab::General => {
            // Nút gạt trượt ngang khi hover.
            let t = ctx.animate_bool_with_time_and_easing(
                anim_id.with("icon_general"),
                hovered,
                0.35,
                ease_out_back,
            );
            for y in [7.0_f32, 12.0, 17.0] {
                painter.line_segment([to_pt(4.0, y), to_pt(20.0, y)], stroke);
            }
            let knob_fill = sp
                .knob_fill
                .lerp_to_gamma(sp.knob_fill_hover, t.clamp(0.0, 1.0))
                .lerp_to_gamma(sp.knob_fill_active, active_t);
            for (x, y, dx) in [
                (9.0_f32, 7.0_f32, 5.0_f32),
                (15.0, 12.0, -6.0),
                (10.0, 17.0, 4.0),
            ] {
                let c = to_pt(x + dx * t, y);
                let r = px(2.2);
                painter.circle_filled(c, r, knob_fill);
                painter.circle_stroke(c, r, stroke);
            }
        }
        SettingsTab::Appearance => {
            // Bảng màu nghiêng nhẹ.
            let t = ctx.animate_bool_with_time_and_easing(
                anim_id.with("icon_theme"),
                hovered,
                0.35,
                ease_out_back,
            );
            let ang = (-18.0_f32).to_radians() * t;
            let sc = 1.0 + 0.08 * t;
            let tr = |x: f32, y: f32| {
                let dx = (x - 12.0) * sc;
                let dy = (y - 12.0) * sc;
                let rx = dx * ang.cos() - dy * ang.sin();
                let ry = dx * ang.sin() + dy * ang.cos();
                to_pt(12.0 + rx, 12.0 + ry)
            };
            let line: Vec<egui::Pos2> = palette_outline_points()
                .into_iter()
                .map(|(x, y)| tr(x, y))
                .collect();
            painter.add(egui::Shape::closed_line(line, stroke));
            for (dx, dy) in [(13.5_f32, 6.5_f32), (17.5, 10.5), (8.5, 7.5), (6.5, 12.5)] {
                painter.circle_filled(tr(dx, dy), px(sc), color);
            }
        }
        SettingsTab::Home => {
            // Cả ngôi nhà nhún nhẹ + khung cửa bật lên.
            let t = ctx.animate_bool_with_time_and_easing(
                anim_id.with("icon_home"),
                hovered,
                0.3,
                ease_out_back,
            );
            let sc = 1.0 + 0.08 * t;
            let home_pt = |x: f32, y: f32| to_pt(12.0 + (x - 12.0) * sc, 22.0 + (y - 22.0) * sc);
            let house = vec![
                home_pt(3.0, 9.0),
                home_pt(12.0, 2.0),
                home_pt(21.0, 9.0),
                home_pt(21.0, 20.0),
                home_pt(20.2, 21.5),
                home_pt(19.0, 22.0),
                home_pt(5.0, 22.0),
                home_pt(3.8, 21.5),
                home_pt(3.0, 20.0),
                home_pt(3.0, 9.0),
            ];
            painter.add(egui::Shape::closed_line(house, stroke));
            let door_sc = 1.0 + 0.15 * t;
            let door_pt =
                |x: f32, y: f32| to_pt(12.0 + (x - 12.0) * sc, 22.0 + (y - 22.0) * sc * door_sc);
            painter.add(egui::Shape::line(
                vec![
                    door_pt(9.0, 22.0),
                    door_pt(9.0, 12.0),
                    door_pt(15.0, 12.0),
                    door_pt(15.0, 22.0),
                ],
                stroke,
            ));
        }
        SettingsTab::Windows => {
            // 4 ô tách nhẹ ra.
            let t = ctx.animate_bool_with_time_and_easing(
                anim_id.with("icon_apps"),
                hovered,
                0.25,
                egui::emath::easing::cubic_out,
            );
            let d = 1.0 * t;
            for (x, y, dx, dy) in [
                (4.0_f32, 4.0_f32, -d, -d),
                (14.0, 4.0, d, -d),
                (4.0, 14.0, -d, d),
                (14.0, 14.0, d, d),
            ] {
                let r = CornerRadius::same((px(1.5)).round().clamp(1.0, 255.0) as u8);
                painter.rect_stroke(
                    Rect::from_min_max(to_pt(x + dx, y + dy), to_pt(x + 6.0 + dx, y + 6.0 + dy)),
                    r,
                    stroke,
                    egui::StrokeKind::Middle,
                );
            }
        }
        SettingsTab::Tools => {
            // Tia quét chạy lên rồi xuống (keyframes ocrScan 0.8s).
            let raw = ctx.animate_bool_with_time_and_easing(
                anim_id.with("icon_ocr"),
                hovered,
                0.8,
                egui::emath::easing::linear,
            );
            let t = if hovered { raw } else { 0.0 };
            let dy = if t <= 0.35 {
                -3.5 * (t / 0.35)
            } else if t <= 0.7 {
                -3.5 + 7.0 * ((t - 0.35) / 0.35)
            } else if t < 1.0 {
                3.5 * (1.0 - (t - 0.7) / 0.3)
            } else {
                0.0
            };
            let r = CornerRadius::same((px(3.0)).round().clamp(1.0, 255.0) as u8);
            painter.rect_stroke(
                Rect::from_min_max(to_pt(4.0, 4.0), to_pt(20.0, 20.0)),
                r,
                stroke,
                egui::StrokeKind::Middle,
            );
            painter.line_segment([to_pt(8.0, 12.0 + dy), to_pt(16.0, 12.0 + dy)], stroke);
        }
        SettingsTab::About => {
            // Chữ i nảy nhẹ.
            let t = ctx.animate_bool_with_time_and_easing(
                anim_id.with("icon_about"),
                hovered,
                0.3,
                ease_out_back,
            );
            let sc = 1.0 + 0.18 * t;
            let tr = |x: f32, y: f32| to_pt(12.0 + (x - 12.0) * sc, 12.0 + (y - 12.0) * sc);
            painter.circle_stroke(to_pt(12.0, 12.0), px(9.0), stroke);
            painter.line_segment([tr(12.0, 11.0), tr(12.0, 16.0)], stroke);
            painter.circle_filled(tr(12.0, 8.0), px(0.8) * sc, color);
        }
    }
}

fn close_circle_button(
    ui: &mut egui::Ui,
    pal: &ModalPalette,
    center: egui::Pos2,
    tooltip: &str,
) -> bool {
    let rect = Rect::from_center_size(center, vec2(28.0, 28.0));
    let resp = ui.interact(
        rect,
        Id::unique("nexoffice_settings_close_btn"),
        Sense::click(),
    );
    if ui.is_rect_visible(rect) {
        let fill = if resp.hovered() {
            pal.card_hover
        } else {
            pal.card
        };
        ui.painter().circle(
            center,
            14.0,
            fill,
            Stroke::new(
                1.0,
                if resp.hovered() {
                    pal.accent
                } else {
                    pal.border
                },
            ),
        );
        let d = 4.2;
        let s = Stroke::new(1.5, pal.text_strong);
        ui.painter()
            .line_segment([center + vec2(-d, -d), center + vec2(d, d)], s);
        ui.painter()
            .line_segment([center + vec2(d, -d), center + vec2(-d, d)], s);
    }
    resp.on_hover_text(tooltip).clicked()
}

fn setting_card(ui: &mut egui::Ui, pal: &ModalPalette, add: impl FnOnce(&mut egui::Ui)) {
    egui::Frame::NONE
        .fill(pal.card)
        .stroke(Stroke::new(1.0, pal.border))
        .corner_radius(CornerRadius::same(10))
        .inner_margin(egui::Margin::symmetric(16, 12))
        .show(ui, |ui| {
            ui.set_width(ui.available_width());
            add(ui);
        });
}

fn card_divider(ui: &mut egui::Ui, pal: &ModalPalette) {
    ui.add_space(10.0);
    let (rect, _) = ui.allocate_exact_size(vec2(ui.available_width(), 1.0), Sense::hover());
    ui.painter().line_segment(
        [rect.left_center(), rect.right_center()],
        Stroke::new(1.0, pal.border),
    );
    ui.add_space(10.0);
}

fn setting_row(
    ui: &mut egui::Ui,
    pal: &ModalPalette,
    title: &str,
    desc: &str,
    control: impl FnOnce(&mut egui::Ui),
) {
    ui.horizontal(|ui| {
        let max_text_w = (ui.available_width() - 250.0).max(160.0);
        ui.vertical(|ui| {
            ui.set_max_width(max_text_w);
            ui.label(
                egui::RichText::new(title)
                    .size(13.5)
                    .strong()
                    .color(pal.text_strong),
            );
            ui.label(egui::RichText::new(desc).size(11.8).color(pal.text_muted));
        });
        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), control);
    });
}

fn segmented_choice<T: Copy + PartialEq>(
    ui: &mut egui::Ui,
    pal: &ModalPalette,
    current: T,
    options: &[(T, &str)],
) -> Option<T> {
    let mut picked = None;
    let font = FontId::proportional(12.0);
    let measured: Vec<(T, egui::text::LayoutJob, f32)> = options
        .iter()
        .map(|&(val, label)| {
            let active = current == val;
            let fg = if active {
                pal.seg_active_text
            } else {
                pal.text
            };
            let galley = ui
                .painter()
                .layout_no_wrap(label.to_owned(), font.clone(), fg);
            let w = (galley.size().x + 18.0).max(46.0);
            let job = egui::text::LayoutJob::simple_singleline(label.to_owned(), font.clone(), fg);
            (val, job, w)
        })
        .collect();
    let total_w: f32 = measured.iter().map(|(_, _, w)| *w).sum::<f32>()
        + (measured.len().saturating_sub(1) as f32) * 2.0
        + 6.0;
    let (outer, _) = ui.allocate_exact_size(vec2(total_w, 31.0), Sense::hover());
    if ui.is_rect_visible(outer) {
        ui.painter()
            .rect_filled(outer, CornerRadius::same(8), pal.seg_bg);
    }
    let mut x = outer.left() + 3.0;
    for (val, job, w) in measured {
        let active = current == val;
        let rect = Rect::from_min_size(pos2(x, outer.top() + 3.0), vec2(w, 25.0));
        let resp = ui.interact(
            rect,
            ui.make_persistent_id(("nex_seg", options.len(), (x * 10.0) as i32)),
            Sense::click(),
        );
        if ui.is_rect_visible(rect) {
            if active {
                ui.painter()
                    .rect_filled(rect, CornerRadius::same(6), pal.seg_active_bg);
            } else if resp.hovered() {
                let hover = if pal.dark {
                    Color32::from_white_alpha(12)
                } else {
                    Color32::from_black_alpha(12)
                };
                ui.painter()
                    .rect_filled(rect, CornerRadius::same(6), hover);
            }
            let fg = if active {
                pal.seg_active_text
            } else {
                pal.text
            };
            let galley = ui.painter().layout_job(job);
            ui.painter().galley(
                pos2(
                    rect.center().x - galley.size().x / 2.0,
                    rect.center().y - galley.size().y / 2.0,
                ),
                galley,
                fg,
            );
        }
        if resp.clicked() && !active {
            picked = Some(val);
        }
        x += w + 2.0;
    }
    picked
}

// From Uiverse.io by arghyaBiswasDev - https://uiverse.io/arghyaBiswasDev/shaggy-ape-11
// MIT License, Copyright (c) arghyaBiswasDev (Arghya Biswas)
fn toggle_switch(ui: &mut egui::Ui, ui_scale: f32, on: &mut bool) -> Response {
    // Thu nhỏ từ font-size 17px của Uiverse cho khớp chữ 13px của host,
    // và nhân theo tỉ lệ giao diện (Nhỏ/Chuẩn/Lớn).
    let em = 12.0_f32 * ui_scale;
    let (rect, resp) = ui.allocate_exact_size(vec2(3.5 * em, 2.0 * em), Sense::click());
    let resp = resp.on_hover_cursor(egui::CursorIcon::PointingHand);
    if resp.clicked() {
        *on = !*on;
    }
    if !ui.is_rect_visible(rect) {
        return resp;
    }

    // transition: .4s (tắt khi giao diện tắt chuyển động).
    let secs = if ui.ctx().global_style().animation_time > 0.0 {
        0.4
    } else {
        0.0
    };
    let t = ui.ctx().animate_bool_with_time_and_easing(
        resp.id.with("switch"),
        *on,
        secs,
        egui::emath::easing::cubic_out,
    );

    let mix = |a: Color32, b: Color32| -> Color32 {
        let ch = |x: u8, y: u8| {
            (f32::from(x) + (f32::from(y) - f32::from(x)) * t)
                .round()
                .clamp(0.0, 255.0) as u8
        };
        Color32::from_rgb(ch(a.r(), b.r()), ch(a.g(), b.g()), ch(a.b(), b.b()))
    };

    let pal = crate::theme::Palette::of(ui.visuals().dark_mode);
    let blue = Color32::from_rgb(0x00, 0x7B, 0xFF);
    let gray = Color32::from_rgb(0xAD, 0xB5, 0xBD);
    let (off_track, off_border, off_knob, on_track, on_border, on_knob, focus) = if pal.dark {
        (
            Color32::from_rgb(0x2B, 0x30, 0x38),
            Color32::from_rgb(0x3B, 0x42, 0x4C),
            Color32::from_rgb(0xA5, 0xAC, 0xB5),
            pal.teal,
            pal.teal,
            pal.on_teal,
            pal.teal,
        )
    } else {
        (Color32::WHITE, gray, gray, blue, blue, Color32::WHITE, blue)
    };
    let track_fill = mix(off_track, on_track);
    let track_border = mix(off_border, on_border);
    let knob_fill = mix(off_knob, on_knob);

    if resp.has_focus() {
        ui.painter().rect_stroke(
            rect.expand(1.0),
            CornerRadius::same(31),
            Stroke::new(1.0, focus),
            egui::StrokeKind::Middle,
        );
    }
    ui.painter().rect(
        rect,
        CornerRadius::same(30),
        track_fill,
        Stroke::new(1.0, track_border),
        egui::StrokeKind::Inside,
    );
    let knob_size = 1.4 * em;
    let knob_x = rect.left() + 1.0 + 0.27 * em + t * 1.4 * em;
    let knob_bottom = rect.bottom() - 1.0 - 0.25 * em;
    let knob_rect = Rect::from_min_size(
        pos2(knob_x, knob_bottom - knob_size),
        vec2(knob_size, knob_size),
    );
    ui.painter()
        .rect_filled(knob_rect, CornerRadius::same(20), knob_fill);
    resp
}

fn action_button(
    ui: &mut egui::Ui,
    pal: &ModalPalette,
    label: &str,
    enabled: bool,
    danger: bool,
) -> bool {
    let fg = if !enabled {
        pal.text_muted
    } else if danger {
        pal.danger_text
    } else {
        pal.text_strong
    };
    let border = if danger && enabled {
        pal.danger_border
    } else {
        pal.border
    };
    let galley = ui
        .painter()
        .layout_no_wrap(label.to_owned(), FontId::proportional(12.2), fg);
    let w = (galley.size().x + 22.0).max(66.0);
    let (rect, resp) = ui.allocate_exact_size(
        vec2(w, 29.0),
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
            pal.surface
        };
        ui.painter().rect(
            rect,
            CornerRadius::same(7),
            fill,
            Stroke::new(1.0, border),
            egui::StrokeKind::Inside,
        );
        ui.painter().galley(
            pos2(
                rect.center().x - galley.size().x / 2.0,
                rect.center().y - galley.size().y / 2.0,
            ),
            galley,
            fg,
        );
    }
    enabled && resp.clicked()
}

fn primary_button(ui: &mut egui::Ui, pal: &ModalPalette, label: &str) -> bool {
    let galley =
        ui.painter()
            .layout_no_wrap(label.to_owned(), FontId::proportional(12.2), pal.on_teal);
    let w = (galley.size().x + 24.0).max(86.0);
    let (rect, resp) = ui.allocate_exact_size(vec2(w, 29.0), Sense::click());
    if ui.is_rect_visible(rect) {
        let fill = if resp.hovered() {
            pal.accent.gamma_multiply(0.9)
        } else {
            pal.accent
        };
        ui.painter().rect_filled(rect, CornerRadius::same(7), fill);
        ui.painter().galley(
            pos2(
                rect.center().x - galley.size().x / 2.0,
                rect.center().y - galley.size().y / 2.0,
            ),
            galley,
            pal.on_teal,
        );
    }
    resp.clicked()
}

fn theme_option_card(
    ui: &mut egui::Ui,
    pal: &ModalPalette,
    theme: HostTheme,
    title: &str,
    desc: &str,
    width: f32,
    selected: bool,
) -> bool {
    let (rect, resp) = ui.allocate_exact_size(vec2(width, 96.0), Sense::click());
    if ui.is_rect_visible(rect) {
        let fill = if selected {
            pal.accent_soft
        } else if resp.hovered() {
            pal.card_hover
        } else {
            pal.card
        };
        let stroke = if selected {
            Stroke::new(1.6, pal.accent)
        } else {
            Stroke::new(1.0, pal.border)
        };
        ui.painter().rect(
            rect,
            CornerRadius::same(10),
            fill,
            stroke,
            egui::StrokeKind::Inside,
        );

        // Mini window swatch ở phía trên thẻ
        let swatch =
            Rect::from_min_size(rect.min + vec2(12.0, 12.0), vec2(rect.width() - 24.0, 34.0));
        match theme {
            HostTheme::Light => {
                ui.painter().rect(
                    swatch,
                    CornerRadius::same(5),
                    Color32::WHITE,
                    Stroke::new(1.0, Color32::from_rgb(0xCB, 0xD5, 0xE1)),
                    egui::StrokeKind::Inside,
                );
                ui.painter().rect_filled(
                    Rect::from_min_size(
                        swatch.min + vec2(1.0, 1.0),
                        vec2(swatch.width() - 2.0, 8.0),
                    ),
                    CornerRadius {
                        nw: 4,
                        ne: 4,
                        sw: 0,
                        se: 0,
                    },
                    Color32::from_rgb(0xEA, 0xEE, 0xF2),
                );
            }
            HostTheme::Dark => {
                ui.painter().rect(
                    swatch,
                    CornerRadius::same(5),
                    Color32::from_rgb(0x24, 0x27, 0x2D),
                    Stroke::new(1.0, Color32::from_rgb(0x3B, 0x42, 0x4C)),
                    egui::StrokeKind::Inside,
                );
                ui.painter().rect_filled(
                    Rect::from_min_size(
                        swatch.min + vec2(1.0, 1.0),
                        vec2(swatch.width() - 2.0, 8.0),
                    ),
                    CornerRadius {
                        nw: 4,
                        ne: 4,
                        sw: 0,
                        se: 0,
                    },
                    Color32::from_rgb(0x25, 0x29, 0x30),
                );
            }
            HostTheme::System => {
                let mid_x = swatch.center().x;
                ui.painter().rect_filled(
                    Rect::from_min_max(swatch.min, pos2(mid_x, swatch.bottom())),
                    CornerRadius {
                        nw: 5,
                        ne: 0,
                        sw: 5,
                        se: 0,
                    },
                    Color32::WHITE,
                );
                ui.painter().rect_filled(
                    Rect::from_min_max(pos2(mid_x, swatch.top()), swatch.max),
                    CornerRadius {
                        nw: 0,
                        ne: 5,
                        sw: 0,
                        se: 5,
                    },
                    Color32::from_rgb(0x24, 0x27, 0x2D),
                );
                ui.painter().rect_stroke(
                    swatch,
                    CornerRadius::same(5),
                    Stroke::new(1.0, pal.border),
                    egui::StrokeKind::Inside,
                );
            }
        }

        ui.painter().text(
            pos2(rect.left() + 12.0, rect.bottom() - 32.0),
            Align2::LEFT_CENTER,
            title,
            FontId::proportional(13.0),
            if selected {
                pal.accent_text
            } else {
                pal.text_strong
            },
        );
        ui.painter().text(
            pos2(rect.left() + 12.0, rect.bottom() - 15.0),
            Align2::LEFT_CENTER,
            desc,
            FontId::proportional(11.0),
            pal.text_muted,
        );
    }
    resp.clicked()
}
