//! Widget dùng chung của lớp vỏ host (card cài đặt, nút bấm, segmented, toggle...).
//! Tách ra từ `settings_modal.rs` để mọi màn hình dùng lại được thay vì copy.

use egui::{Align2, Color32, CornerRadius, FontId, Rect, Response, Sense, Stroke, pos2, vec2};

use crate::persistence::HostTheme;
use crate::theme::Palette;

pub(crate) fn setting_card(ui: &mut egui::Ui, pal: &Palette, add: impl FnOnce(&mut egui::Ui)) {
    egui::Frame::NONE
        .fill(pal.card_bg)
        .stroke(Stroke::new(1.0, pal.border))
        .corner_radius(CornerRadius::same(10))
        .inner_margin(egui::Margin::symmetric(16, 12))
        .show(ui, |ui| {
            ui.set_width(ui.available_width());
            add(ui);
        });
}

pub(crate) fn card_divider(ui: &mut egui::Ui, pal: &Palette) {
    ui.add_space(10.0);
    let (rect, _) = ui.allocate_exact_size(vec2(ui.available_width(), 1.0), Sense::hover());
    ui.painter().line_segment(
        [rect.left_center(), rect.right_center()],
        Stroke::new(1.0, pal.border),
    );
    ui.add_space(10.0);
}

pub(crate) fn setting_row(
    ui: &mut egui::Ui,
    pal: &Palette,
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

pub(crate) fn segmented_choice<T: Copy + PartialEq>(
    ui: &mut egui::Ui,
    pal: &Palette,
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

// From Uiverse.io by arghyaBiswasDev - https://uiverse.io/arghyaBiswasDev/shaggy-ape-11
// MIT License, Copyright (c) arghyaBiswasDev (Arghya Biswas)
pub(crate) fn toggle_switch(
    ui: &mut egui::Ui,
    pal: &Palette,
    ui_scale: f32,
    on: &mut bool,
) -> Response {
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

    // Màu nhấn thống nhất theo teal thương hiệu thay cho xanh dương mặc định của bản gốc.
    let accent = pal.teal;
    let gray = Color32::from_rgb(0xAD, 0xB5, 0xBD);
    let track_fill = mix(Color32::WHITE, accent);
    let track_border = mix(gray, accent);
    let knob_fill = mix(gray, Color32::WHITE);

    if resp.has_focus() {
        ui.painter().rect_stroke(
            rect.expand(1.0),
            CornerRadius::same(31),
            Stroke::new(1.0, accent),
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

pub(crate) fn action_button(
    ui: &mut egui::Ui,
    pal: &Palette,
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
            pal.canvas_bg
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

pub(crate) fn primary_button(ui: &mut egui::Ui, pal: &Palette, label: &str) -> bool {
    let galley =
        ui.painter()
            .layout_no_wrap(label.to_owned(), FontId::proportional(12.2), Color32::WHITE);
    let w = (galley.size().x + 24.0).max(86.0);
    let (rect, resp) = ui.allocate_exact_size(vec2(w, 29.0), Sense::click());
    if ui.is_rect_visible(rect) {
        let fill = if resp.hovered() {
            pal.teal.gamma_multiply(0.9)
        } else {
            pal.teal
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

pub(crate) fn theme_option_card(
    ui: &mut egui::Ui,
    pal: &Palette,
    theme: HostTheme,
    title: &str,
    desc: &str,
    width: f32,
    selected: bool,
) -> bool {
    let (rect, resp) = ui.allocate_exact_size(vec2(width, 96.0), Sense::click());
    if ui.is_rect_visible(rect) {
        let fill = if selected {
            pal.teal_soft
        } else if resp.hovered() {
            pal.card_hover
        } else {
            pal.card_bg
        };
        let stroke = if selected {
            Stroke::new(1.6, pal.teal)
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
                pal.teal_text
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
