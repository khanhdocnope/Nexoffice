//! Thanh tab ngoài của NexOffice: tab `Home` + các tab tài liệu dạng pill bo tròn,
//! mỗi loại tài liệu mang một sắc pastel nhẹ khi đang chọn (Word xanh dương, Excel xanh lá,
//! PowerPoint cam, PDF đỏ).

use egui::{Align2, Color32, CornerRadius, FontId, Rect, Response, Sense, Stroke, pos2, vec2};

use crate::ModuleKind;

pub(crate) const TAB_HEIGHT: f32 = 28.0;
pub(crate) const MIN_WIDTH: f32 = 96.0;
/// Phần cố định của một tab (thanh nhấn trái, lề pill, khoảng cách và nút đóng tách rời).
const FIXED: f32 = 62.0;
const PILL_RADIUS: CornerRadius = CornerRadius::same(6);

/// Màu nhấn đậm của từng loại tài liệu (Word, Excel, PowerPoint, PDF).
pub(crate) fn accent(kind: ModuleKind) -> Color32 {
    match kind {
        ModuleKind::Word => Color32::from_rgb(0x25, 0x63, 0xEB),
        ModuleKind::Sheet => Color32::from_rgb(0x1E, 0x7E, 0x48),
        ModuleKind::Deck => Color32::from_rgb(0xD2, 0x57, 0x26),
        ModuleKind::Pdf => Color32::from_rgb(0xC8, 0x32, 0x32),
    }
}

fn active_pill_colors(kind: ModuleKind, dark: bool) -> (Color32, Color32) {
    if dark {
        let base = Color32::from_rgb(0x23, 0x28, 0x32);
        let fill = base.lerp_to_gamma(accent(kind), 0.28);
        return (fill, Color32::from_rgb(0xF1, 0xF5, 0xF9));
    }
    match kind {
        ModuleKind::Word => (
            Color32::from_rgb(0xD7, 0xE5, 0xFD),
            Color32::from_rgb(0x1E, 0x40, 0xAF),
        ),
        ModuleKind::Sheet => (
            Color32::from_rgb(0xD2, 0xEC, 0xDC),
            Color32::from_rgb(0x16, 0x65, 0x34),
        ),
        ModuleKind::Deck => (
            Color32::from_rgb(0xFA, 0xDF, 0xD4),
            Color32::from_rgb(0x9A, 0x34, 0x12),
        ),
        ModuleKind::Pdf => (
            Color32::from_rgb(0xF9, 0xD8, 0xD8),
            Color32::from_rgb(0x99, 0x1B, 0x1B),
        ),
    }
}

/// Màu nền thanh tab trên cùng.
pub(crate) fn bar_fill(dark: bool) -> Color32 {
    if dark {
        Color32::from_rgb(0x1D, 0x21, 0x29)
    } else {
        Color32::from_rgb(0xEA, 0xEC, 0xEB)
    }
}

/// Viền mảnh dưới thanh tab trên cùng.
pub(crate) fn bar_border(dark: bool) -> Color32 {
    if dark {
        Color32::from_rgb(0x2F, 0x36, 0x42)
    } else {
        Color32::from_rgb(0xDC, 0xE1, 0xDF)
    }
}

pub(crate) fn bar_frame(style: &egui::Style) -> egui::Frame {
    let dark = style.visuals.dark_mode;
    egui::Frame::side_top_panel(style)
        .fill(bar_fill(dark))
        .stroke(Stroke::NONE)
        .inner_margin(egui::Margin::symmetric(10, 6))
}

pub(crate) struct TabOutput {
    pub clicked: bool,
    pub middle_clicked: bool,
    pub close_clicked: bool,
    pub drag_started: bool,
    pub drag_stopped: bool,
    pub rect: Rect,
}

/// Chiều rộng tự nhiên của tab (khi đủ chỗ).
pub(crate) fn natural_width(ui: &egui::Ui, label: &str) -> f32 {
    let galley = ui.painter().layout_no_wrap(
        label.to_owned(),
        egui::TextStyle::Button.resolve(ui.style()),
        Color32::WHITE,
    );
    (FIXED + galley.size().x + 8.0).clamp(MIN_WIDTH, 220.0)
}

/// Chia đều chỗ trống: tab ngắn giữ nguyên, tab dài bị co về cùng một mức trần, không nhỏ hơn `min`.
pub(crate) fn fit_widths(natural: &[f32], avail: f32, min: f32) -> Vec<f32> {
    if natural.is_empty() || natural.iter().sum::<f32>() <= avail {
        return natural.to_vec();
    }
    let mut sorted = natural.to_vec();
    sorted.sort_by(f32::total_cmp);
    let (mut remaining, mut left, mut cap) = (avail, sorted.len(), f32::MAX);
    for w in sorted {
        let share = remaining / left as f32;
        if w <= share {
            remaining -= w;
            left -= 1;
        } else {
            cap = share;
            break;
        }
    }
    natural.iter().map(|&w| w.min(cap.max(min))).collect()
}

/// Nút `Home` / `Trang chủ` dạng pill bo tròn ở góc trái thanh tab.
pub(crate) fn home_tab(ui: &mut egui::Ui, label: &str, active: bool) -> bool {
    let dark = ui.visuals().dark_mode;
    let font_id = egui::TextStyle::Button.resolve(ui.style());
    let motion_secs = crate::motion::time(ui.ctx());
    let anim_id = ui.scope_id().with("nexoffice_home_tab_anim");
    let act_t = ui.ctx().animate_bool_with_time_and_easing(
        anim_id.with("act"),
        active,
        motion_secs,
        egui::emath::easing::cubic_out,
    );
    let active_color = if dark {
        Color32::from_rgb(0xF8, 0xFA, 0xFC)
    } else {
        Color32::from_rgb(0x0F, 0x17, 0x2A)
    };
    let inactive_color = if dark {
        Color32::from_rgb(0xCB, 0xD5, 0xE1)
    } else {
        Color32::from_rgb(0x33, 0x41, 0x55)
    };
    let color = inactive_color.lerp_to_gamma(active_color, act_t);
    let galley = ui
        .painter()
        .layout_no_wrap(label.to_owned(), font_id, color);
    let w = (galley.size().x + 22.0).max(56.0);
    let (rect, resp) = ui.allocate_exact_size(vec2(w, TAB_HEIGHT), Sense::click());
    if ui.is_rect_visible(rect) {
        let hov_t = ui.ctx().animate_bool_with_time_and_easing(
            anim_id.with("hov"),
            resp.hovered(),
            motion_secs,
            egui::emath::easing::cubic_out,
        );
        let painter = ui.painter();
        let hover_alpha = hov_t * (1.0 - act_t);
        if hover_alpha > 0.01 {
            let hover_fill = if dark {
                Color32::from_rgb(0x27, 0x2C, 0x35)
            } else {
                Color32::from_rgb(0xDD, 0xE3, 0xEA)
            };
            painter.rect_filled(rect, PILL_RADIUS, hover_fill.gamma_multiply(hover_alpha));
        }
        if act_t > 0.01 {
            let (fill, border) = if dark {
                (
                    Color32::from_rgb(0x2C, 0x33, 0x3E),
                    Color32::from_rgb(0x3A, 0x42, 0x4F),
                )
            } else {
                (Color32::WHITE, Color32::from_rgb(0xD5, 0xDC, 0xE4))
            };
            painter.rect(
                rect,
                PILL_RADIUS,
                fill.gamma_multiply(act_t),
                Stroke::new(1.0, border.gamma_multiply(act_t)),
                egui::StrokeKind::Inside,
            );
        }
        let text_pos = pos2(
            rect.center().x - galley.size().x / 2.0,
            rect.center().y - galley.size().y / 2.0,
        );
        painter.galley(text_pos, galley, color);
    }
    resp.clicked()
}

/// Vẽ một tab tài liệu dạng pill bo tròn với vạch nhấn dọc bên trái và nút đóng `[×]` tách pill;
/// tiêu đề dài được cắt bằng "…".
#[allow(clippy::too_many_arguments)]
pub(crate) fn tab(
    ui: &mut egui::Ui,
    id_salt: u64,
    kind: ModuleKind,
    label: &str,
    width: f32,
    selected: bool,
    dragging: bool,
    reveal: bool,
    close_hint: &str,
) -> TabOutput {
    let dark = ui.visuals().dark_mode;
    let accent_color = accent(kind);
    let (active_fill, active_text) = active_pill_colors(kind, dark);
    let motion_secs = crate::motion::time(ui.ctx());
    let anim_id = ui.scope_id().with(("nexoffice_tab_anim", id_salt));
    let sel_t = ui.ctx().animate_bool_with_time_and_easing(
        anim_id.with("sel"),
        selected,
        motion_secs,
        egui::emath::easing::cubic_out,
    );
    let inactive_text = if dark {
        Color32::from_rgb(0xCB, 0xD5, 0xE1)
    } else {
        Color32::from_rgb(0x33, 0x41, 0x55)
    };
    let text_color = inactive_text.lerp_to_gamma(active_text, sel_t);

    let (rect, resp) = ui.allocate_exact_size(vec2(width, TAB_HEIGHT), Sense::click_and_drag());
    if reveal {
        ui.scroll_to_rect(rect, None);
    }

    let close_w = 22.0_f32;
    let close_h = 20.0_f32;
    let close_rect = Rect::from_center_size(
        pos2(rect.right() - close_w / 2.0, rect.center().y),
        vec2(close_w, close_h),
    );
    let close_resp = ui.interact(
        close_rect,
        ui.scope_id().with(("nexoffice_tab_close", id_salt)),
        Sense::click(),
    );
    let hovered = resp.hovered() || close_resp.hovered();
    let show_close = selected || hovered;
    let hov_t = ui.ctx().animate_bool_with_time_and_easing(
        anim_id.with("hov"),
        hovered,
        motion_secs,
        egui::emath::easing::cubic_out,
    );

    let left_offset = 7.0 * sel_t;
    let pill_right = if show_close {
        close_rect.left() - 4.0
    } else {
        rect.right()
    };
    let pill_rect = Rect::from_min_max(
        pos2(rect.left() + left_offset, rect.top()),
        pos2(
            pill_right.max(rect.left() + left_offset + 20.0),
            rect.bottom(),
        ),
    );
    let text_left = pill_rect.left() + 18.0 - 8.0 * sel_t;
    let text_w = (pill_rect.right() - 8.0 - text_left).max(8.0);

    let mut job = egui::text::LayoutJob::simple_singleline(
        label.to_owned(),
        egui::TextStyle::Button.resolve(ui.style()),
        text_color,
    );
    job.wrap.max_width = text_w;
    job.wrap.max_rows = 1;
    job.wrap.break_anywhere = true;
    job.wrap.overflow_character = Some('…');
    let galley = ui.painter().layout_job(job);

    if ui.is_rect_visible(rect) {
        let painter = ui.painter();
        // Nền hover mờ dần vào/ra, rồi nhường chỗ cho pill của tab đang chọn
        let hover_alpha = hov_t * (1.0 - sel_t);
        if hover_alpha > 0.01 {
            let hover_fill = if dark {
                Color32::from_rgb(0x27, 0x2C, 0x35)
            } else {
                Color32::from_rgb(0xDD, 0xE3, 0xEA)
            };
            painter.rect_filled(
                pill_rect,
                PILL_RADIUS,
                hover_fill.gamma_multiply(hover_alpha),
            );
        }
        if sel_t > 0.01 || dragging {
            let drag_t = if dragging { 1.0 } else { 0.0 };
            let strength = sel_t.max(drag_t);
            if dragging {
                painter.add(
                    egui::epaint::Shadow {
                        offset: [0, 3],
                        blur: 10,
                        spread: 0,
                        color: Color32::from_black_alpha(if dark { 110 } else { 38 }),
                    }
                    .as_shape(pill_rect, PILL_RADIUS),
                );
            }
            // Vạch màu dọc sát mép trái tab đang chọn: dài ra khi chọn
            let bar = Rect::from_center_size(
                pos2(rect.left() + 2.0, rect.center().y),
                vec2(2.5, 14.0 * strength),
            );
            painter.rect_filled(bar, CornerRadius::same(1), accent_color);

            let border = accent_color.gamma_multiply((if dark { 0.55 } else { 0.36 }) * strength);
            painter.rect(
                pill_rect,
                PILL_RADIUS,
                active_fill.gamma_multiply(strength),
                Stroke::new(if dragging { 1.3 } else { 1.0 }, border),
                egui::StrokeKind::Inside,
            );
        }
        if sel_t < 0.99 {
            painter.circle_filled(
                pos2(pill_rect.left() + 9.0, pill_rect.center().y),
                2.5,
                accent_color.gamma_multiply(1.0 - sel_t),
            );
        }

        let text_pos = pos2(text_left, pill_rect.center().y - galley.size().y / 2.0);
        painter.galley(text_pos, galley, text_color);

        let close_alpha = hov_t.max(sel_t);
        if close_alpha > 0.01 {
            let (c_fill, c_stroke_color) = if close_resp.hovered() {
                if dark {
                    (
                        Color32::from_rgb(0x36, 0x3D, 0x49),
                        Color32::from_rgb(0x52, 0x5C, 0x6D),
                    )
                } else {
                    (
                        Color32::from_rgb(0xE2, 0xE8, 0xF0),
                        Color32::from_rgb(0x94, 0xA3, 0xB8),
                    )
                }
            } else if dark {
                (
                    Color32::from_rgb(0x24, 0x29, 0x33),
                    Color32::from_rgb(0x3E, 0x46, 0x54),
                )
            } else {
                (Color32::WHITE, Color32::from_rgb(0xCB, 0xD5, 0xE1))
            };
            painter.rect(
                close_rect,
                CornerRadius::same(5),
                c_fill.gamma_multiply(close_alpha),
                Stroke::new(1.0, c_stroke_color.gamma_multiply(close_alpha)),
                egui::StrokeKind::Inside,
            );
            let c = close_rect.center();
            let icon_color = if close_resp.hovered() || selected {
                if dark {
                    Color32::from_rgb(0xF1, 0xF5, 0xF9)
                } else {
                    Color32::from_rgb(0x1E, 0x29, 0x3B)
                }
            } else if dark {
                Color32::from_rgb(0x94, 0xA3, 0xB8)
            } else {
                Color32::from_rgb(0x64, 0x74, 0x8B)
            };
            let stroke = Stroke::new(1.3, icon_color.gamma_multiply(close_alpha));
            let d = 3.0;
            painter.line_segment([c + vec2(-d, -d), c + vec2(d, d)], stroke);
            painter.line_segment([c + vec2(-d, d), c + vec2(d, -d)], stroke);
        }
    }

    let close_clicked = close_resp.clicked();
    close_resp.on_hover_text(close_hint);
    let clicked = resp.clicked();
    let middle_clicked = resp.middle_clicked();
    let drag_started = resp.drag_started_by(egui::PointerButton::Primary);
    let drag_stopped = resp.drag_stopped();
    resp.on_hover_text(label);
    TabOutput {
        clicked,
        middle_clicked,
        close_clicked,
        drag_started,
        drag_stopped,
        rect,
    }
}

/// Nút `+` vẽ bằng vector có viền mảnh để mở menu tạo/mở tệp mới.
pub(crate) fn plus_button(ui: &mut egui::Ui, tooltip: &str) -> Response {
    let dark = ui.visuals().dark_mode;
    let (rect, resp) = ui.allocate_exact_size(vec2(28.0, TAB_HEIGHT), Sense::click());
    if ui.is_rect_visible(rect) {
        let painter = ui.painter();
        let (fill, border) = if resp.hovered() {
            if dark {
                (
                    Color32::from_rgb(0x2E, 0x34, 0x40),
                    Color32::from_rgb(0x4D, 0x56, 0x66),
                )
            } else {
                (
                    Color32::from_rgb(0xF1, 0xF5, 0xF9),
                    Color32::from_rgb(0x94, 0xA3, 0xB8),
                )
            }
        } else if dark {
            (
                Color32::from_rgb(0x24, 0x29, 0x33),
                Color32::from_rgb(0x3E, 0x46, 0x54),
            )
        } else {
            (Color32::WHITE, Color32::from_rgb(0xCB, 0xD5, 0xE1))
        };
        painter.rect(
            rect,
            PILL_RADIUS,
            fill,
            Stroke::new(1.0, border),
            egui::StrokeKind::Inside,
        );
        let color = if dark {
            Color32::from_rgb(0xE2, 0xE8, 0xF0)
        } else {
            Color32::from_rgb(0x33, 0x41, 0x55)
        };
        let c = rect.center();
        let arm = 4.2;
        let stroke = Stroke::new(1.6, color);
        painter.line_segment([c - vec2(arm, 0.0), c + vec2(arm, 0.0)], stroke);
        painter.line_segment([c - vec2(0.0, arm), c + vec2(0.0, arm)], stroke);
    }
    resp.on_hover_text(tooltip)
}

/// Nhãn tạo mới ngắn gọn cho menu `+` (không kèm phần mở rộng dài).
pub(crate) fn short_new_label(kind: ModuleKind, is_en: bool) -> &'static str {
    match (kind, is_en) {
        (ModuleKind::Word, true) => "New Docs",
        (ModuleKind::Word, false) => "Văn bản mới",
        (ModuleKind::Sheet, true) => "New Sheets",
        (ModuleKind::Sheet, false) => "Bảng tính mới",
        (ModuleKind::Deck, true) => "New Slides",
        (ModuleKind::Deck, false) => "Trình chiếu mới",
        (ModuleKind::Pdf, true) => "New PDF",
        (ModuleKind::Pdf, false) => "PDF mới",
    }
}

/// Nút bánh răng (`⚙`) vẽ bằng vector ở góc phải thanh tab cho cài đặt/ngôn ngữ/OCR.
pub(crate) fn gear_button(ui: &mut egui::Ui, tooltip: &str) -> Response {
    let dark = ui.visuals().dark_mode;
    let (rect, resp) = ui.allocate_exact_size(vec2(TAB_HEIGHT, TAB_HEIGHT), Sense::click());
    if ui.is_rect_visible(rect) {
        let painter = ui.painter();
        if resp.hovered() {
            let fill = if dark {
                Color32::from_rgb(0x27, 0x2C, 0x35)
            } else {
                Color32::from_rgb(0xDD, 0xE3, 0xEA)
            };
            painter.rect_filled(rect, PILL_RADIUS, fill);
        }
        let color = if dark {
            Color32::from_rgb(0xCB, 0xD5, 0xE1)
        } else {
            Color32::from_rgb(0x47, 0x55, 0x69)
        };
        paint_gear_icon(painter, rect.center(), color);
    }
    resp.on_hover_text(tooltip)
}

pub(crate) fn paint_gear_icon(painter: &egui::Painter, c: egui::Pos2, color: Color32) {
    let teeth = 8;
    let r_inner = 4.6_f32;
    let r_outer = 6.6_f32;
    let tooth_stroke = Stroke::new(1.7, color);
    for i in 0..teeth {
        let angle = (i as f32) * std::f32::consts::TAU / (teeth as f32);
        let dir = vec2(angle.cos(), angle.sin());
        painter.line_segment([c + dir * r_inner, c + dir * r_outer], tooth_stroke);
    }
    painter.circle_stroke(c, 4.6, Stroke::new(1.5, color));
    painter.circle_stroke(c, 1.8, Stroke::new(1.3, color));
}

/// Cụm nút điều khiển cửa sổ (Thu nhỏ, Phóng to/Khôi phục, Đóng) cho chế độ không viền OS.
/// Vẽ theo thứ tự right-to-left (`×` nằm sát góc phải nhất).
pub(crate) fn window_controls(ui: &mut egui::Ui, is_maximized: bool, is_en: bool) {
    let dark = ui.visuals().dark_mode;
    let btn_size = vec2(36.0, TAB_HEIGHT);
    let fg = if dark {
        Color32::from_rgb(0xCB, 0xD5, 0xE1)
    } else {
        Color32::from_rgb(0x47, 0x55, 0x69)
    };
    let hover_bg = if dark {
        Color32::from_rgb(0x2B, 0x31, 0x3C)
    } else {
        Color32::from_rgb(0xDD, 0xE3, 0xEA)
    };

    // Đóng (Close)
    let (close_rect, close_resp) = ui.allocate_exact_size(btn_size, Sense::click());
    if ui.is_rect_visible(close_rect) {
        let hovered = close_resp.hovered();
        if hovered {
            ui.painter()
                .rect_filled(close_rect, PILL_RADIUS, Color32::from_rgb(0xDC, 0x26, 0x26));
        }
        let c = close_rect.center();
        let d = 4.5;
        let stroke = Stroke::new(1.4, if hovered { Color32::WHITE } else { fg });
        ui.painter()
            .line_segment([pos2(c.x - d, c.y - d), pos2(c.x + d, c.y + d)], stroke);
        ui.painter()
            .line_segment([pos2(c.x + d, c.y - d), pos2(c.x - d, c.y + d)], stroke);
    }
    if close_resp
        .on_hover_text(if is_en { "Close" } else { "Đóng" })
        .clicked()
    {
        ui.ctx().send_viewport_cmd(egui::ViewportCommand::Close);
    }

    // Phóng to / Khôi phục (Maximize / Restore)
    let (max_rect, max_resp) = ui.allocate_exact_size(btn_size, Sense::click());
    if ui.is_rect_visible(max_rect) {
        if max_resp.hovered() {
            ui.painter().rect_filled(max_rect, PILL_RADIUS, hover_bg);
        }
        let c = max_rect.center();
        let stroke = Stroke::new(1.3, fg);
        if is_maximized {
            let back = Rect::from_center_size(c + vec2(1.5, -1.5), vec2(7.5, 7.5));
            let front = Rect::from_center_size(c + vec2(-1.5, 1.5), vec2(7.5, 7.5));
            ui.painter()
                .line_segment([back.left_top(), pos2(back.right(), back.top())], stroke);
            ui.painter().line_segment(
                [pos2(back.right(), back.top()), back.right_bottom()],
                stroke,
            );
            ui.painter()
                .rect_stroke(front, CornerRadius::ZERO, stroke, egui::StrokeKind::Middle);
        } else {
            let r = Rect::from_center_size(c, vec2(9.0, 9.0));
            ui.painter()
                .rect_stroke(r, CornerRadius::ZERO, stroke, egui::StrokeKind::Middle);
        }
    }
    let max_tip = match (is_maximized, is_en) {
        (true, true) => "Restore",
        (true, false) => "Khôi phục",
        (false, true) => "Maximize",
        (false, false) => "Phóng to",
    };
    if max_resp.on_hover_text(max_tip).clicked() {
        ui.ctx()
            .send_viewport_cmd(egui::ViewportCommand::Maximized(!is_maximized));
    }

    // Thu nhỏ (Minimize)
    let (min_rect, min_resp) = ui.allocate_exact_size(btn_size, Sense::click());
    if ui.is_rect_visible(min_rect) {
        if min_resp.hovered() {
            ui.painter().rect_filled(min_rect, PILL_RADIUS, hover_bg);
        }
        let c = min_rect.center();
        ui.painter().line_segment(
            [pos2(c.x - 4.8, c.y), pos2(c.x + 4.8, c.y)],
            Stroke::new(1.4, fg),
        );
    }
    if min_resp
        .on_hover_text(if is_en { "Minimize" } else { "Thu nhỏ" })
        .clicked()
    {
        ui.ctx()
            .send_viewport_cmd(egui::ViewportCommand::Minimized(true));
    }
}

/// Vùng kéo đổi kích thước ở 4 cạnh/4 góc khi cửa sổ không có viền OS và chưa phóng to.
pub(crate) fn window_resize_handles(ctx: &egui::Context) {
    let rect = ctx.content_rect();
    let edge = 5.0_f32;
    let corner = 10.0_f32;
    let zones = [
        (
            "nw",
            Rect::from_min_max(rect.min, pos2(rect.left() + corner, rect.top() + corner)),
            egui::ResizeDirection::NorthWest,
            egui::CursorIcon::ResizeNwSe,
        ),
        (
            "ne",
            Rect::from_min_max(
                pos2(rect.right() - corner, rect.top()),
                pos2(rect.right(), rect.top() + corner),
            ),
            egui::ResizeDirection::NorthEast,
            egui::CursorIcon::ResizeNeSw,
        ),
        (
            "sw",
            Rect::from_min_max(
                pos2(rect.left(), rect.bottom() - corner),
                pos2(rect.left() + corner, rect.bottom()),
            ),
            egui::ResizeDirection::SouthWest,
            egui::CursorIcon::ResizeNeSw,
        ),
        (
            "se",
            Rect::from_min_max(
                pos2(rect.right() - corner, rect.bottom() - corner),
                rect.max,
            ),
            egui::ResizeDirection::SouthEast,
            egui::CursorIcon::ResizeNwSe,
        ),
        (
            "n",
            Rect::from_min_max(
                pos2(rect.left() + corner, rect.top()),
                pos2(rect.right() - corner, rect.top() + edge),
            ),
            egui::ResizeDirection::North,
            egui::CursorIcon::ResizeVertical,
        ),
        (
            "s",
            Rect::from_min_max(
                pos2(rect.left() + corner, rect.bottom() - edge),
                pos2(rect.right() - corner, rect.bottom()),
            ),
            egui::ResizeDirection::South,
            egui::CursorIcon::ResizeVertical,
        ),
        (
            "w",
            Rect::from_min_max(
                pos2(rect.left(), rect.top() + corner),
                pos2(rect.left() + edge, rect.bottom() - corner),
            ),
            egui::ResizeDirection::West,
            egui::CursorIcon::ResizeHorizontal,
        ),
        (
            "e",
            Rect::from_min_max(
                pos2(rect.right() - edge, rect.top() + corner),
                pos2(rect.right(), rect.bottom() - corner),
            ),
            egui::ResizeDirection::East,
            egui::CursorIcon::ResizeHorizontal,
        ),
    ];
    for (name, zone, dir, cursor) in zones {
        egui::Area::new(egui::Id::unique(("nex_win_resize_area", name)))
            .order(egui::Order::Foreground)
            .fixed_pos(zone.min)
            .show(ctx, |ui| {
                let (_, r) = ui.allocate_exact_size(zone.size(), Sense::drag());
                if r.hovered() || r.dragged() {
                    ctx.set_cursor_icon(cursor);
                }
                if r.drag_started_by(egui::PointerButton::Primary) {
                    ctx.send_viewport_cmd(egui::ViewportCommand::BeginResize(dir));
                }
            });
    }
}

/// Vẽ thanh phân cách mảnh đứng giữa `Home` và dải tab tài liệu.
pub(crate) fn separator_tick(ui: &mut egui::Ui) {
    let dark = ui.visuals().dark_mode;
    let (rect, _) = ui.allocate_exact_size(vec2(6.0, TAB_HEIGHT), Sense::hover());
    if ui.is_rect_visible(rect) {
        let color = if dark {
            Color32::from_rgb(0x37, 0x41, 0x51)
        } else {
            Color32::from_rgb(0xCB, 0xD5, 0xE1)
        };
        let x = rect.center().x;
        ui.painter().line_segment(
            [pos2(x, rect.top() + 5.0), pos2(x, rect.bottom() - 5.0)],
            Stroke::new(1.0, color),
        );
    }
}

/// Tên ngắn của loại tài liệu cho màn hình chào.
pub(crate) fn short_name(kind: ModuleKind, english: bool) -> &'static str {
    match (kind, english) {
        (ModuleKind::Word, false) => "Văn bản",
        (ModuleKind::Word, true) => "Docs",
        (ModuleKind::Sheet, false) => "Bảng tính",
        (ModuleKind::Sheet, true) => "Sheets",
        (ModuleKind::Deck, false) => "Trình chiếu",
        (ModuleKind::Deck, true) => "Slides",
        (ModuleKind::Pdf, _) => "PDF",
    }
}

/// Giữ hàm vẽ nhanh thẻ loại tài liệu (nếu cần ở ngoài); phần Home Hub dùng thẻ thiết kế riêng.
#[allow(dead_code)]
pub(crate) fn kind_glyph(kind: ModuleKind) -> (&'static str, f32) {
    match kind {
        ModuleKind::Word => ("W", 12.0),
        ModuleKind::Sheet => ("X", 12.0),
        ModuleKind::Deck => ("P", 12.0),
        ModuleKind::Pdf => ("PDF", 8.0),
    }
}

#[allow(dead_code)]
pub(crate) fn paint_kind_badge(
    painter: &egui::Painter,
    rect: Rect,
    kind: ModuleKind,
    enabled: bool,
) {
    let base = accent(kind);
    let fill = if enabled {
        base
    } else {
        base.gamma_multiply(0.4)
    };
    painter.rect_filled(rect, 5, fill);
    let (label, size) = kind_glyph(kind);
    painter.text(
        rect.center(),
        Align2::CENTER_CENTER,
        label,
        FontId::proportional(size),
        Color32::WHITE,
    );
}
