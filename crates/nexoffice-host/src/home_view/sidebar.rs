//! Left sidebar of Home Hub: brand, recent, pinned folders and settings button.
use super::paint::*;
use super::*;
use egui::{Align2, Color32, CornerRadius, FontId, Rect, Sense, TextureHandle, pos2, vec2};

/// Bảng màu `.nex-sidebar` (light lấy đúng token HTML, dark tương đương có đủ tương phản từng phần tử cùng).
pub(super) struct SidebarPalette {
    pub(super) bg: Color32,
    pub(super) border: Color32,
    pub(super) brand_name: Color32,
    pub(super) item_text: Color32,
    pub(super) item_text_hover: Color32,
    pub(super) item_hover_bg: Color32,
    pub(super) item_active_bg: Color32,
    pub(super) item_active_text: Color32,
    pub(super) count: Color32,
    pub(super) section_title: Color32,
    pub(super) icon_add: Color32,
    pub(super) icon_add_hover_bg: Color32,
    pub(super) folder_icon: Color32,
    pub(super) folder_icon_active: Color32,
    pub(super) add_folder_text: Color32,
    pub(super) add_folder_hover_bg: Color32,
    pub(super) settings_text: Color32,
    pub(super) settings_hover_text: Color32,
    pub(super) settings_hover_bg: Color32,
}

impl SidebarPalette {
    pub(super) fn of(dark: bool) -> Self {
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
pub(super) fn render_sidebar(
    ui: &mut egui::Ui,
    state: &mut HomeState,
    pal: &Palette,
    sp: &SidebarPalette,
    ui_scale: f32,
    sidebar_inner: Rect,
    active_folder_idx: Option<usize>,
    active_entry_count: usize,
    recent_count: usize,
    has_folder_picker: bool,
    is_en: bool,
    actions: &mut HomeActions,
) {
    let txt = |vi: &'static str, en: &'static str| if is_en { en } else { vi };
    // Cột trái: Sidebar `.nex-sidebar` (rộng 245px, padding 18px 14px, co theo tỉ lệ UI)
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
                pal,
                sp,
                ui_scale,
                txt("Gần đây", "Recent"),
                recent_count,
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
                sp,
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
                    active_entry_count
                } else {
                    count_folder_docs(dir)
                };
                let selected = active_folder_idx == Some(idx);
                let (clicked, removed) = sidebar_item(
                    ui,
                    pal,
                    sp,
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
                if sidebar_add_folder_link(ui, sp, ui_scale, txt("Thêm thư mục", "Add folder"))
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
                    crate::tab_strip::paint_gear_icon_rotated(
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
}
