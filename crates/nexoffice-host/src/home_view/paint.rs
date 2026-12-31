//! Painting and display helpers of Home Hub, split from home_view.rs.
use super::*;

use crate::theme::{Palette, ui_scale_of};

pub(super) fn count_folder_docs(dir: &Path) -> usize {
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
pub(super) fn sidebar_item(
    ui: &mut egui::Ui,
    pal: &Palette,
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
pub(super) fn paint_brand_logo(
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
pub(super) fn paint_sidebar_folder_icon(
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
pub(super) fn paint_stroke_plus(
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
pub(super) fn sidebar_section_header(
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
pub(super) fn sidebar_add_folder_link(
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
pub(super) fn search_box(ui: &mut egui::Ui, pal: &Palette, query: &mut String, hint: &str) {
    let scale = ui_scale_of(ui.ctx());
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
                    Color32::from_rgb(0x25, 0x2A, 0x33),
                    Color32::from_rgb(0x39, 0x41, 0x4D),
                    Color32::from_rgb(0x4B, 0x55, 0x65),
                    Color32::from_rgb(0x38, 0xB7, 0xA0),
                    Color32::from_rgb(0x94, 0xA3, 0xB8),
                    Color32::from_rgb(0xF1, 0xF5, 0xF9),
                    Color32::from_rgb(0x64, 0x74, 0x8B),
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
            Color32::from_rgba_unmultiplied(56, 183, 160, 46)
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
pub(super) fn paint_magnifier_icon(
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
pub(super) fn paint_doc_file_svg_icon(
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
pub(super) fn paint_plus_icon(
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
pub(super) fn outlined_button(ui: &mut egui::Ui, pal: &Palette, label: &str) -> Response {
    let scale = ui_scale_of(ui.ctx());
    let ctx = ui.ctx().clone();
    let font_size = 14.0 * scale;
    let pad_x = 14.0 * scale;
    let gap = 7.0 * scale;
    let icon_size = 16.0 * scale;
    let h = 36.0 * scale;

    let (text_color, icon_base, icon_hover, bg, bg_hover, border, border_hover) = if pal.dark {
        (
            Color32::from_rgb(0xF1, 0xF5, 0xF9),
            Color32::from_rgb(0x94, 0xA3, 0xB8),
            Color32::from_rgb(0x38, 0xB7, 0xA0),
            Color32::from_rgb(0x25, 0x2A, 0x33),
            Color32::from_rgb(0x2D, 0x33, 0x3E),
            Color32::from_rgb(0x39, 0x41, 0x4D),
            Color32::from_rgb(0x4B, 0x55, 0x65),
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
        // box-shadow: 0 2px 6px rgba(0,0,0,0.04) khi hover.
        if hov_t > 0.01 {
            let shadow_alpha = if pal.dark { 55.0 } else { 0.04 * 255.0 } * hov_t;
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

/// Nút `.btn-create-new`: nền teal đặc #0f766e, vệt sáng 50% lướt qua khi hover,
/// icon dấu cộng xoay 90°, hover sậm hơn + bóng teal 0 3px 8px, nhấn co còn 97%.
pub(super) fn solid_teal_button(ui: &mut egui::Ui, _pal: &Palette, label: &str) -> Response {
    let scale = ui_scale_of(ui.ctx());
    let ctx = ui.ctx().clone();
    let font_size = 14.0 * scale;
    let pad_x = 16.0 * scale;
    let gap = 7.0 * scale;
    let icon_size = 16.0 * scale;
    let h = 36.0 * scale;
    let galley = ui.painter().layout_no_wrap(
        label.to_owned(),
        FontId::proportional(font_size),
        Color32::WHITE,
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

        // background: #0f766e → hover #0d6962; border: 1px solid #0f766e.
        let bg = Color32::from_rgb(0x0F, 0x76, 0x6E)
            .lerp_to_gamma(Color32::from_rgb(0x0D, 0x69, 0x62), hov_t);
        let border = Color32::from_rgb(0x0F, 0x76, 0x6E);

        let painter = ui.painter();
        // box-shadow khi hover: 0 3px 8px rgba(15,118,110,0.22).
        if hov_t > 0.01 {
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
            Color32::WHITE,
            std::f32::consts::FRAC_PI_2 * plus_t,
        );
        let text_pos = pos2(
            left + icon_size * press_scale + gap * press_scale,
            btn_rect.center().y - galley.size().y / 2.0,
        );
        painter.galley(text_pos, galley, Color32::WHITE);
    }
    resp
}

/// Biên trên/dưới của hình chữ nhật bo góc tại hoành độ `x`.
pub(super) fn rounded_rect_y_bounds(rect: Rect, radius: f32, x: f32) -> (f32, f32) {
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
pub(super) fn paint_hover_sheen(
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

pub(super) fn quick_create_card(
    ui: &mut egui::Ui,
    pal: &Palette,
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
        if hov_t > 0.01 {
            painter.add(
                egui::epaint::Shadow {
                    offset: [0, 3],
                    blur: 10,
                    spread: 0,
                    color: Color32::from_black_alpha(
                        ((if pal.dark { 70.0 } else { 24.0 }) * hov_t) as u8,
                    ),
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
        paint_doc_icon(painter, icon_rect, kind, enabled);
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

pub(super) fn filter_segmented_bar(
    ui: &mut egui::Ui,
    pal: &Palette,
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

pub(super) fn view_mode_toggle(
    ui: &mut egui::Ui,
    pal: &Palette,
    mode: &mut HomeViewMode,
    is_en: bool,
) {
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

pub(super) fn preview_tint(kind: ModuleKind, dark: bool) -> Color32 {
    if dark {
        return match kind {
            ModuleKind::Word => Color32::from_rgb(0x29, 0x37, 0x46),
            ModuleKind::Sheet => Color32::from_rgb(0x29, 0x3B, 0x36),
            ModuleKind::Deck => Color32::from_rgb(0x40, 0x34, 0x2F),
            ModuleKind::Pdf => Color32::from_rgb(0x3B, 0x30, 0x36),
        };
    }
    match kind {
        ModuleKind::Word => Color32::from_rgb(0xE3, 0xEA, 0xFB),
        ModuleKind::Sheet => Color32::from_rgb(0xDD, 0xEF, 0xE5),
        ModuleKind::Deck => Color32::from_rgb(0xF9, 0xE8, 0xDC),
        ModuleKind::Pdf => Color32::from_rgb(0xF5, 0xE2, 0xE5),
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

#[allow(clippy::too_many_arguments)]
pub(super) fn document_grid_card(
    ui: &mut egui::Ui,
    pal: &Palette,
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
        if hov_t > 0.01 {
            painter.add(
                egui::epaint::Shadow {
                    offset: [0, 4],
                    blur: 14,
                    spread: 0,
                    color: Color32::from_black_alpha(
                        ((if pal.dark { 85.0 } else { 28.0 }) * hov_t) as u8,
                    ),
                }
                .as_shape(rect, CornerRadius::same(10)),
            );
        }
        let stroke_color = if selected {
            pal.teal
        } else {
            pal.border.lerp_to_gamma(pal.teal, 0.55 * hov_t)
        };
        painter.rect(
            rect,
            CornerRadius::same(10),
            if selected {
                pal.card_bg.lerp_to_gamma(pal.teal_soft, 0.35)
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
            paint_thumbnail_image(painter, top_rect, tex, entry.kind);
        } else {
            paint_mini_preview(painter, top_rect, entry.kind);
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

pub(super) fn paint_thumbnail_image(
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

pub(super) fn paint_mini_preview(painter: &egui::Painter, area: Rect, kind: ModuleKind) {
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

#[allow(clippy::too_many_arguments)]
pub(super) fn document_list_row(
    ui: &mut egui::Ui,
    pal: &Palette,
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
            pal.border.lerp_to_gamma(pal.teal, 0.25 * hov_t)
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
        paint_doc_icon(painter, badge, entry.kind, true);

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

pub(super) fn compact_action_btn(
    ui: &mut egui::Ui,
    pal: &Palette,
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

pub(super) fn paint_checkbox(
    painter: &egui::Painter,
    rect: Rect,
    checked: bool,
    pal: &Palette,
) {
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
        let s = Stroke::new(1.8, Color32::WHITE);
        let c = rect.center();
        painter.line_segment([c + vec2(-3.8, 0.2), c + vec2(-1.0, 3.0)], s);
        painter.line_segment([c + vec2(-1.0, 3.0), c + vec2(4.2, -3.0)], s);
    }
}

pub(super) fn paint_remove_button(
    painter: &egui::Painter,
    rect: Rect,
    hovered: bool,
    dark: bool,
    muted: Color32,
) {
    let fg = if hovered {
        if dark {
            Color32::from_rgb(0xF8, 0x71, 0x71)
        } else {
            Color32::from_rgb(0xDC, 0x26, 0x26)
        }
    } else {
        muted
    };
    if hovered {
        let bg = if dark {
            Color32::from_rgba_unmultiplied(0xF8, 0x71, 0x71, 38)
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

pub(super) fn paint_remove_circle(painter: &egui::Painter, rect: Rect, hovered: bool, dark: bool) {
    let bg = if hovered {
        if dark {
            Color32::from_rgb(0xB9, 0x1C, 0x1C)
        } else {
            Color32::from_rgb(0xDC, 0x26, 0x26)
        }
    } else if dark {
        Color32::from_rgba_unmultiplied(0x1E, 0x23, 0x2B, 220)
    } else {
        Color32::from_rgba_unmultiplied(0xFF, 0xFF, 0xFF, 235)
    };
    let fg = if hovered {
        Color32::WHITE
    } else if dark {
        Color32::from_rgb(0xCB, 0xD5, 0xE1)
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
