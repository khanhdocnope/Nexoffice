//! Cửa sổ Cài đặt chi tiết dạng nổi (overlay modal) cho NexOffice:
//! sidebar trái có tìm kiếm danh mục, khung phải hiển thị card cài đặt rõ ràng,
//! đồng bộ cả Light và Dark theo bảng màu slate + teal của NexOffice.

use std::path::PathBuf;

use egui::{
    Align2, Area, Color32, CornerRadius, FontId, Id, Order, Rect, Sense, Stroke, pos2, vec2,
};

use crate::components::{
    action_button, card_divider, primary_button, segmented_choice, setting_card, setting_row,
    theme_option_card, toggle_switch,
};
use crate::persistence::{
    HomeStart, HomeViewPref, HostLanguage, HostSettings, HostTheme, HostUiFont, HostUiScale,
    ModuleThemePref,
};
use crate::theme::{Palette, ui_scale_of};
use crate::{OcrInstallAction, fonts};

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub(crate) enum SettingsTab {
    #[default]
    General,
    Appearance,
    Home,
    Windows,
    Tools,
    Ai,
    About,
}

impl SettingsTab {
    fn group_vi_en(self) -> (&'static str, &'static str) {
        match self {
            Self::General | Self::Appearance | Self::Home => ("CÁ NHÂN HÓA", "PERSONALIZE"),
            Self::Windows | Self::Tools | Self::Ai | Self::About => ("HỆ THỐNG", "SYSTEM"),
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
            (Self::Ai, false) => "Trợ lý AI",
            (Self::Ai, true) => "AI assistant",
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
            Self::Ai => "ai api key model provider nha cung cap gemini google openai",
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
    knob_fill_active: Color32,
}

impl SidebarPalette {
    fn of(dark: bool, scale: f32) -> Self {
        if dark {
            Self {
                scale,
                bg: Color32::from_rgb(0x1E, 0x22, 0x2A),
                border: Color32::from_rgb(0x31, 0x3A, 0x47),
                search_bg: Color32::from_rgb(0x25, 0x2B, 0x35),
                search_focus_bg: Color32::from_rgb(0x2A, 0x31, 0x3D),
                search_border: Color32::from_rgb(0x33, 0x41, 0x55),
                search_border_hover: Color32::from_rgb(0x47, 0x55, 0x69),
                search_focus_border: Color32::from_rgb(0x34, 0xD3, 0x99),
                search_focus_ring: Color32::from_rgba_unmultiplied(16, 185, 129, 56),
                search_icon: Color32::from_rgb(0x94, 0xA3, 0xB8),
                input_text: Color32::from_rgb(0xF8, 0xFA, 0xFC),
                placeholder: Color32::from_rgb(0x64, 0x74, 0x8B),
                group_title: Color32::from_rgb(0x94, 0xA3, 0xB8),
                text: Color32::from_rgb(0xCB, 0xD5, 0xE1),
                text_hover: Color32::from_rgb(0xF8, 0xFA, 0xFC),
                text_active: Color32::from_rgb(0x6E, 0xE7, 0xB7),
                icon: Color32::from_rgb(0x94, 0xA3, 0xB8),
                icon_active: Color32::from_rgb(0x34, 0xD3, 0x99),
                hover_bg: Color32::from_rgba_unmultiplied(255, 255, 255, 15),
                active_bg: Color32::from_rgb(0x12, 0x3B, 0x36),
                active_bar: Color32::from_rgb(0x34, 0xD3, 0x99),
                knob_fill: Color32::from_rgb(0x1E, 0x22, 0x2A),
                knob_fill_active: Color32::from_rgb(0x12, 0x3B, 0x36),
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
                knob_fill_active: Color32::from_rgb(0xD1, 0xFA, 0xE5),
            }
        }
    }
}

pub(crate) fn show_settings_modal(
    ctx: &egui::Context,
    state: &mut SettingsModalState,
    info: SettingsContext<'_>,
    ai: &mut crate::ai::AiPanel,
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
    let pal = Palette::of(ctx.global_style().visuals.dark_mode);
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
            painter.rect_filled(rect, CornerRadius::same(14), pal.canvas_bg);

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
                        SettingsTab::Ai,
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
                        SettingsTab::Ai => (
                            txt("Trợ lý AI", "AI assistant"),
                            txt(
                                "Nội dung tài liệu được gửi tới nhà cung cấp bạn chọn khi bạn hỏi AI.",
                                "Document content is sent to your chosen provider when you ask the AI.",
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
                                render_tools_tab(
                                    ui,
                                    &pal,
                                    &mut updated,
                                    &mut changed,
                                    &info,
                                    state.ocr_status.as_ref(),
                                    &mut actions,
                                );
                            }
                            SettingsTab::Ai => {
                                setting_card(ui, &pal, |ui| ai.settings_ui(ui, info.data_dir, is_en));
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
    pal: &Palette,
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
                if toggle_switch(ui, pal, ui_scale, &mut settings.restore_session).clicked() {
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
    pal: &Palette,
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
            .fill(pal.canvas_bg)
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
    pal: &Palette,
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
                if toggle_switch(ui, pal, ui_scale, &mut settings.show_file_path).clicked() {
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
    pal: &Palette,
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
    pal: &Palette,
    settings: &mut HostSettings,
    changed: &mut bool,
    info: &SettingsContext<'_>,
    ocr_status: Option<&Result<String, String>>,
    actions: &mut SettingsActions,
) {
    let is_en = info.is_en;
    let txt = |vi: &'static str, en: &'static str| if is_en { en } else { vi };

    setting_card(ui, pal, |ui| {
        setting_row(
            ui,
            pal,
            txt("Nhật ký thao tác agent (MCP)", "Agent operation log (MCP)"),
            txt(
                "Ghi lại các lệnh agent đã chạy vào thư mục mặc định để kiểm duyệt. Tắt để không ghi thêm.",
                "Record agent commands to the default folder for review. Turn off to stop appending.",
            ),
            |ui| {
                let mut on = settings.mcp_op_log;
                if toggle_switch(ui, pal, settings.ui_scale.factor(), &mut on).clicked() {
                    settings.mcp_op_log = on;
                    *changed = true;
                }
            },
        );
    });
    ui.add_space(16.0);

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

fn render_about_tab(ui: &mut egui::Ui, pal: &Palette, is_en: bool) {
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
                        .fill(pal.canvas_bg)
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
        paint_nav_svg_icon(painter, icon_rect, tab, icon_color, sp, act_t);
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

/// Vẽ 6 icon Lucide 18px của sidebar, tĩnh: hover/active chỉ đổi màu ở `nav_row`,
/// không biến hình icon để tránh rối mắt khi lướt chuột nhanh qua các mục.
fn paint_nav_svg_icon(
    painter: &egui::Painter,
    rect: Rect,
    tab: SettingsTab,
    color: Color32,
    sp: &SidebarPalette,
    active_t: f32,
) {
    let w = rect.width();
    let to_pt = |x: f32, y: f32| pos2(rect.left() + x / 24.0 * w, rect.top() + y / 24.0 * w);
    let stroke_w = 2.0 * w / 24.0;
    let stroke = Stroke::new(stroke_w, color);
    let px = |v: f32| v / 24.0 * w;
    match tab {
        SettingsTab::General => {
            for y in [7.0_f32, 12.0, 17.0] {
                painter.line_segment([to_pt(4.0, y), to_pt(20.0, y)], stroke);
            }
            let knob_fill = sp.knob_fill.lerp_to_gamma(sp.knob_fill_active, active_t);
            for (x, y) in [(9.0_f32, 7.0_f32), (15.0, 12.0), (10.0, 17.0)] {
                let c = to_pt(x, y);
                let r = px(2.2);
                painter.circle_filled(c, r, knob_fill);
                painter.circle_stroke(c, r, stroke);
            }
        }
        SettingsTab::Appearance => {
            let line: Vec<egui::Pos2> = palette_outline_points()
                .into_iter()
                .map(|(x, y)| to_pt(x, y))
                .collect();
            painter.add(egui::Shape::closed_line(line, stroke));
            for (dx, dy) in [(13.5_f32, 6.5_f32), (17.5, 10.5), (8.5, 7.5), (6.5, 12.5)] {
                painter.circle_filled(to_pt(dx, dy), px(1.0), color);
            }
        }
        SettingsTab::Home => {
            let house = vec![
                to_pt(3.0, 9.0),
                to_pt(12.0, 2.0),
                to_pt(21.0, 9.0),
                to_pt(21.0, 20.0),
                to_pt(20.2, 21.5),
                to_pt(19.0, 22.0),
                to_pt(5.0, 22.0),
                to_pt(3.8, 21.5),
                to_pt(3.0, 20.0),
                to_pt(3.0, 9.0),
            ];
            painter.add(egui::Shape::closed_line(house, stroke));
            painter.add(egui::Shape::line(
                vec![
                    to_pt(9.0, 22.0),
                    to_pt(9.0, 12.0),
                    to_pt(15.0, 12.0),
                    to_pt(15.0, 22.0),
                ],
                stroke,
            ));
        }
        SettingsTab::Windows => {
            for (x, y) in [(4.0_f32, 4.0_f32), (14.0, 4.0), (4.0, 14.0), (14.0, 14.0)] {
                let r = CornerRadius::same((px(1.5)).round().clamp(1.0, 255.0) as u8);
                painter.rect_stroke(
                    Rect::from_min_max(to_pt(x, y), to_pt(x + 6.0, y + 6.0)),
                    r,
                    stroke,
                    egui::StrokeKind::Middle,
                );
            }
        }
        SettingsTab::Tools => {
            let r = CornerRadius::same((px(3.0)).round().clamp(1.0, 255.0) as u8);
            painter.rect_stroke(
                Rect::from_min_max(to_pt(4.0, 4.0), to_pt(20.0, 20.0)),
                r,
                stroke,
                egui::StrokeKind::Middle,
            );
            painter.line_segment([to_pt(8.0, 12.0), to_pt(16.0, 12.0)], stroke);
        }
        SettingsTab::Ai => {
            painter.circle_stroke(to_pt(12.0, 12.0), px(4.0), stroke);
            for (x, y) in [(12.0_f32, 3.0_f32), (21.0, 12.0), (12.0, 21.0), (3.0, 12.0)] {
                painter.circle_filled(to_pt(x, y), px(1.5), color);
            }
        }
        SettingsTab::About => {
            painter.circle_stroke(to_pt(12.0, 12.0), px(9.0), stroke);
            painter.line_segment([to_pt(12.0, 11.0), to_pt(12.0, 16.0)], stroke);
            painter.circle_filled(to_pt(12.0, 8.0), px(0.8), color);
        }
    }
}

fn close_circle_button(
    ui: &mut egui::Ui,
    pal: &Palette,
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
            pal.card_bg
        };
        ui.painter().circle(
            center,
            14.0,
            fill,
            Stroke::new(1.0, if resp.hovered() { pal.teal } else { pal.border }),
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
