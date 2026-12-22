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
    backdrop: Color32,
    surface: Color32,
    sidebar: Color32,
    card: Color32,
    card_hover: Color32,
    border: Color32,
    text_strong: Color32,
    text: Color32,
    text_muted: Color32,
    accent: Color32,
    accent_soft: Color32,
    accent_text: Color32,
    danger_text: Color32,
    danger_border: Color32,
    seg_bg: Color32,
    seg_active_bg: Color32,
    seg_active_text: Color32,
    shadow: Color32,
}

impl ModalPalette {
    fn of(dark: bool) -> Self {
        if dark {
            Self {
                backdrop: Color32::from_black_alpha(145),
                surface: Color32::from_rgb(0x1E, 0x23, 0x2B),
                sidebar: Color32::from_rgb(0x17, 0x1B, 0x22),
                card: Color32::from_rgb(0x25, 0x2B, 0x35),
                card_hover: Color32::from_rgb(0x2C, 0x34, 0x40),
                border: Color32::from_rgb(0x34, 0x3D, 0x4B),
                text_strong: Color32::from_rgb(0xF1, 0xF5, 0xF9),
                text: Color32::from_rgb(0xCB, 0xD5, 0xE1),
                text_muted: Color32::from_rgb(0x94, 0xA3, 0xB8),
                accent: Color32::from_rgb(0x14, 0xB8, 0xA6),
                accent_soft: Color32::from_rgb(0x18, 0x3A, 0x37),
                accent_text: Color32::from_rgb(0x5E, 0xEA, 0xD4),
                danger_text: Color32::from_rgb(0xF8, 0x71, 0x71),
                danger_border: Color32::from_rgb(0x7F, 0x1D, 0x1D),
                seg_bg: Color32::from_rgb(0x1A, 0x1F, 0x26),
                seg_active_bg: Color32::from_rgb(0x0F, 0x76, 0x6E),
                seg_active_text: Color32::WHITE,
                shadow: Color32::from_black_alpha(120),
            }
        } else {
            Self {
                backdrop: Color32::from_rgba_unmultiplied(15, 23, 42, 105),
                surface: Color32::WHITE,
                sidebar: Color32::from_rgb(0xF4, 0xF7, 0xFA),
                card: Color32::from_rgb(0xF8, 0xFA, 0xFC),
                card_hover: Color32::from_rgb(0xF1, 0xF5, 0xF9),
                border: Color32::from_rgb(0xDC, 0xE3, 0xEB),
                text_strong: Color32::from_rgb(0x0F, 0x17, 0x2A),
                text: Color32::from_rgb(0x33, 0x41, 0x55),
                text_muted: Color32::from_rgb(0x64, 0x74, 0x8B),
                accent: Color32::from_rgb(0x0F, 0x76, 0x6E),
                accent_soft: Color32::from_rgb(0xDC, 0xEF, 0xE9),
                accent_text: Color32::from_rgb(0x0F, 0x76, 0x6E),
                danger_text: Color32::from_rgb(0xB9, 0x1C, 0x1C),
                danger_border: Color32::from_rgb(0xF5, 0xC2, 0xC2),
                seg_bg: Color32::from_rgb(0xE8, 0xEE, 0xF4),
                seg_active_bg: Color32::WHITE,
                seg_active_text: Color32::from_rgb(0x0F, 0x17, 0x2A),
                shadow: Color32::from_black_alpha(52),
            }
        }
    }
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
    let sidebar_w = 224.0_f32.min(modal_w * 0.34);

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
                pal.sidebar,
            );
            painter.line_segment(
                [sidebar_rect.right_top(), sidebar_rect.right_bottom()],
                Stroke::new(1.0, pal.border),
            );
            painter.rect_stroke(
                rect,
                CornerRadius::same(14),
                Stroke::new(1.0, pal.border),
                egui::StrokeKind::Inside,
            );

            // Cột trái: Tìm kiếm + các mục cài đặt
            let side_inner = sidebar_rect.shrink2(vec2(14.0, 18.0));
            ui.scope_builder(
                egui::UiBuilder::new()
                    .max_rect(side_inner)
                    .layout(egui::Layout::top_down(egui::Align::Min)),
                |ui| {
                    ui.set_width(side_inner.width());
                    search_input(
                        ui,
                        &pal,
                        &mut state.search,
                        txt("Tìm kiếm cài đặt", "Search settings"),
                    );
                    ui.add_space(16.0);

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
                                ui.add_space(14.0);
                            }
                            ui.painter().text(
                                pos2(ui.cursor().left() + 8.0, ui.cursor().top() + 6.0),
                                Align2::LEFT_CENTER,
                                grp,
                                FontId::proportional(10.5),
                                pal.text_muted,
                            );
                            ui.add_space(18.0);
                            last_group = grp;
                        }
                        let active = state.tab == tab;
                        if nav_row(ui, &pal, tab, label, active) {
                            state.tab = tab;
                            if tab == SettingsTab::Windows {
                                actions.refresh_shell_status = true;
                            }
                        }
                        ui.add_space(3.0);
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
                if toggle_switch(ui, pal, &mut settings.restore_session).clicked() {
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
                if toggle_switch(ui, pal, &mut settings.show_file_path).clicked() {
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
            let is_dark = ui.visuals().dark_mode;
            let (bg, border, fg) = if is_dark {
                (
                    Color32::from_rgb(0x13, 0x2E, 0x27),
                    Color32::from_rgb(0x1E, 0x5E, 0x4E),
                    Color32::from_rgb(0x6E, 0xE7, 0xB7),
                )
            } else {
                (
                    Color32::from_rgb(0xEC, 0xFD, 0xF5),
                    Color32::from_rgb(0x6E, 0xE7, 0xB7),
                    Color32::from_rgb(0x06, 0x5F, 0x46),
                )
            };
            egui::Frame::NONE
                .fill(bg)
                .stroke(Stroke::new(1.0, border))
                .corner_radius(CornerRadius::same(8))
                .inner_margin(egui::Margin::symmetric(10, 7))
                .show(ui, |ui| {
                    ui.label(
                        egui::RichText::new(txt("✓ Đã tải công cụ OCR", "✓ OCR tools downloaded"))
                            .size(12.0)
                            .color(fg),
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
            let is_dark = ui.visuals().dark_mode;
            let (bg, border, fg, prefix) = match status {
                Ok(_) => (
                    if is_dark {
                        Color32::from_rgb(0x13, 0x2E, 0x27)
                    } else {
                        Color32::from_rgb(0xEC, 0xFD, 0xF5)
                    },
                    if is_dark {
                        Color32::from_rgb(0x1E, 0x5E, 0x4E)
                    } else {
                        Color32::from_rgb(0x6E, 0xE7, 0xB7)
                    },
                    if is_dark {
                        Color32::from_rgb(0x6E, 0xE7, 0xB7)
                    } else {
                        Color32::from_rgb(0x06, 0x5F, 0x46)
                    },
                    "✓ ",
                ),
                Err(_) => (
                    if is_dark {
                        Color32::from_rgb(0x33, 0x17, 0x1A)
                    } else {
                        Color32::from_rgb(0xFE, 0xF2, 0xF2)
                    },
                    if is_dark {
                        Color32::from_rgb(0x7F, 0x1D, 0x1D)
                    } else {
                        Color32::from_rgb(0xFE, 0xCA, 0xCA)
                    },
                    if is_dark {
                        Color32::from_rgb(0xFC, 0xA5, 0xA5)
                    } else {
                        Color32::from_rgb(0x99, 0x1B, 0x1B)
                    },
                    "⚠ ",
                ),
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
            egui::RichText::new("NexOffice 0.1.0")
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

fn search_input(ui: &mut egui::Ui, pal: &ModalPalette, query: &mut String, hint: &str) {
    let w = ui.available_width();
    let (rect, _) = ui.allocate_exact_size(vec2(w, 32.0), Sense::hover());
    ui.painter().rect(
        rect,
        CornerRadius::same(8),
        pal.surface,
        Stroke::new(1.0, pal.border),
        egui::StrokeKind::Inside,
    );
    let inner = rect.shrink2(vec2(10.0, 4.0));
    ui.scope_builder(egui::UiBuilder::new().max_rect(inner), |ui| {
        ui.horizontal_centered(|ui| {
            let (icon_rect, _) = ui.allocate_exact_size(vec2(14.0, 14.0), Sense::hover());
            let c = icon_rect.center() - vec2(1.0, 1.0);
            let stroke = Stroke::new(1.3, pal.text_muted);
            ui.painter().circle_stroke(c, 3.8, stroke);
            ui.painter()
                .line_segment([c + vec2(2.8, 2.8), c + vec2(5.4, 5.4)], stroke);
            ui.add(
                egui::TextEdit::singleline(query)
                    .hint_text(hint)
                    .frame(egui::Frame::NONE)
                    .desired_width((inner.width() - 22.0).max(40.0)),
            );
        });
    });
}

fn nav_row(
    ui: &mut egui::Ui,
    pal: &ModalPalette,
    tab: SettingsTab,
    label: &str,
    active: bool,
) -> bool {
    let w = ui.available_width();
    let (rect, resp) = ui.allocate_exact_size(vec2(w, 32.0), Sense::click());
    if ui.is_rect_visible(rect) {
        let fill = if active {
            pal.accent_soft
        } else if resp.hovered() {
            pal.card_hover
        } else {
            Color32::TRANSPARENT
        };
        if fill != Color32::TRANSPARENT {
            ui.painter().rect_filled(rect, CornerRadius::same(8), fill);
        }
        let fg = if active { pal.accent_text } else { pal.text };
        // Thanh chỉ thị trái nhỏ khi đang chọn
        if active {
            ui.painter().rect_filled(
                Rect::from_min_size(pos2(rect.left() + 2.0, rect.top() + 8.0), vec2(3.0, 16.0)),
                CornerRadius::same(2),
                pal.accent,
            );
        }
        paint_nav_dot_icon(
            ui.painter(),
            pos2(rect.left() + 18.0, rect.center().y),
            tab,
            fg,
        );
        ui.painter().text(
            pos2(rect.left() + 32.0, rect.center().y),
            Align2::LEFT_CENTER,
            label,
            FontId::proportional(13.0),
            fg,
        );
    }
    resp.clicked()
}

fn paint_nav_dot_icon(painter: &egui::Painter, c: egui::Pos2, tab: SettingsTab, fg: Color32) {
    let s = Stroke::new(1.3, fg);
    match tab {
        SettingsTab::General => {
            painter.circle_stroke(c, 5.0, s);
            painter.circle_filled(c, 1.6, fg);
        }
        SettingsTab::Appearance => {
            painter.circle_stroke(c, 5.0, s);
            painter.rect_filled(
                Rect::from_min_max(pos2(c.x, c.y - 4.0), pos2(c.x + 4.0, c.y + 4.0)),
                CornerRadius {
                    nw: 0,
                    ne: 4,
                    sw: 0,
                    se: 4,
                },
                fg,
            );
        }
        SettingsTab::Home => {
            let pts = vec![
                pos2(c.x, c.y - 5.0),
                pos2(c.x + 5.0, c.y - 1.0),
                pos2(c.x - 5.0, c.y - 1.0),
            ];
            painter.add(egui::Shape::closed_line(pts, s));
            painter.rect_stroke(
                Rect::from_center_size(pos2(c.x, c.y + 2.0), vec2(7.0, 5.5)),
                CornerRadius::same(1),
                s,
                egui::StrokeKind::Middle,
            );
        }
        SettingsTab::Windows => {
            for (dx, dy) in [(-4.2, -4.2), (0.8, -4.2), (-4.2, 0.8), (0.8, 0.8)] {
                painter.rect_stroke(
                    Rect::from_min_size(pos2(c.x + dx, c.y + dy), vec2(3.4, 3.4)),
                    CornerRadius::same(1),
                    Stroke::new(1.1, fg),
                    egui::StrokeKind::Middle,
                );
            }
        }
        SettingsTab::Tools => {
            painter.rect_stroke(
                Rect::from_center_size(c, vec2(10.0, 10.0)),
                CornerRadius::same(2),
                s,
                egui::StrokeKind::Middle,
            );
            painter.line_segment([c - vec2(2.5, 0.0), c + vec2(2.5, 0.0)], s);
        }
        SettingsTab::About => {
            painter.circle_stroke(c, 5.0, s);
            painter.circle_filled(c - vec2(0.0, 2.2), 0.9, fg);
            painter.line_segment([c - vec2(0.0, 0.4), c + vec2(0.0, 2.8)], s);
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
                ui.painter().rect_filled(
                    rect,
                    CornerRadius::same(6),
                    Color32::from_black_alpha(12),
                );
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

fn toggle_switch(ui: &mut egui::Ui, pal: &ModalPalette, on: &mut bool) -> Response {
    let (rect, resp) = ui.allocate_exact_size(vec2(40.0, 22.0), Sense::click());
    if resp.clicked() {
        *on = !*on;
    }
    if ui.is_rect_visible(rect) {
        let fill = if *on { pal.accent } else { pal.seg_bg };
        ui.painter().rect(
            rect,
            CornerRadius::same(11),
            fill,
            Stroke::new(1.0, if *on { pal.accent } else { pal.border }),
            egui::StrokeKind::Inside,
        );
        let knob_x = if *on {
            rect.right() - 11.0
        } else {
            rect.left() + 11.0
        };
        ui.painter()
            .circle_filled(pos2(knob_x, rect.center().y), 8.0, Color32::WHITE);
    }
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
            .layout_no_wrap(label.to_owned(), FontId::proportional(12.2), Color32::WHITE);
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
            Color32::WHITE,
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
                    Color32::from_rgb(0x16, 0x1A, 0x20),
                    Stroke::new(1.0, Color32::from_rgb(0x33, 0x41, 0x55)),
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
                    Color32::from_rgb(0x22, 0x28, 0x31),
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
                    Color32::from_rgb(0x16, 0x1A, 0x20),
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
