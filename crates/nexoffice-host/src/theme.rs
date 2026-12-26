//! Bảng màu Sáng/Tối trung tính dùng chung cho vỏ NexOffice (Trang chủ, Cài đặt, Command Palette, hộp thoại).

use egui::Color32;

/// Bộ màu chuẩn của NexOffice cho chế độ Sáng và Tối.
#[derive(Clone, Copy)]
pub(crate) struct Palette {
    pub dark: bool,
    pub backdrop: Color32,
    pub surface: Color32,
    pub canvas_bg: Color32,
    pub card_bg: Color32,
    pub card_hover: Color32,
    pub border: Color32,
    pub text_strong: Color32,
    pub text: Color32,
    pub text_muted: Color32,
    pub teal: Color32,
    pub teal_hover: Color32,
    pub teal_soft: Color32,
    pub teal_text: Color32,
    pub on_teal: Color32,
    pub seg_bg: Color32,
    pub seg_active_bg: Color32,
    pub seg_active_text: Color32,
    pub danger_text: Color32,
    pub danger_border: Color32,
    pub ok_bg: Color32,
    pub ok_border: Color32,
    pub ok_text: Color32,
    pub err_bg: Color32,
    pub err_border: Color32,
    pub err_text: Color32,
    pub shadow: Color32,
}

impl Palette {
    pub(crate) fn of(dark: bool) -> Self {
        if dark {
            // Soft Graphite: nền xám than trung tính, không ám tím; teal dịu dùng cho CTA và trạng thái chọn.
            Self {
                dark: true,
                backdrop: Color32::from_black_alpha(140),
                surface: Color32::from_rgb(0x2B, 0x30, 0x38),
                canvas_bg: Color32::from_rgb(0x24, 0x27, 0x2D),
                card_bg: Color32::from_rgb(0x2B, 0x30, 0x38),
                card_hover: Color32::from_rgb(0x34, 0x3A, 0x43),
                border: Color32::from_rgb(0x3B, 0x42, 0x4C),
                text_strong: Color32::from_rgb(0xE8, 0xEA, 0xED),
                text: Color32::from_rgb(0xE8, 0xEA, 0xED),
                text_muted: Color32::from_rgb(0xA5, 0xAC, 0xB5),
                teal: Color32::from_rgb(0x65, 0xB9, 0xA5),
                teal_hover: Color32::from_rgb(0x78, 0xC7, 0xB4),
                teal_soft: Color32::from_rgb(0x29, 0x44, 0x3F),
                teal_text: Color32::from_rgb(0x65, 0xB9, 0xA5),
                on_teal: Color32::from_rgb(0x20, 0x23, 0x29),
                seg_bg: Color32::from_rgb(0x20, 0x23, 0x29),
                seg_active_bg: Color32::from_rgb(0x29, 0x44, 0x3F),
                seg_active_text: Color32::from_rgb(0x65, 0xB9, 0xA5),
                danger_text: Color32::from_rgb(0xE6, 0x8A, 0x8A),
                danger_border: Color32::from_rgb(0x6E, 0x3B, 0x3F),
                ok_bg: Color32::from_rgb(0x25, 0x39, 0x35),
                ok_border: Color32::from_rgb(0x36, 0x5C, 0x54),
                ok_text: Color32::from_rgb(0x7E, 0xC7, 0xB5),
                err_bg: Color32::from_rgb(0x36, 0x27, 0x29),
                err_border: Color32::from_rgb(0x6B, 0x3A, 0x3E),
                err_text: Color32::from_rgb(0xEA, 0x9C, 0x9C),
                shadow: Color32::from_black_alpha(72),
            }
        } else {
            Self {
                dark: false,
                backdrop: Color32::from_rgba_unmultiplied(15, 23, 42, 95),
                surface: Color32::WHITE,
                canvas_bg: Color32::from_rgb(0xF4, 0xF5, 0xF4),
                card_bg: Color32::WHITE,
                card_hover: Color32::from_rgb(0xF0, 0xF3, 0xF2),
                border: Color32::from_rgb(0xE1, 0xE6, 0xE4),
                text_strong: Color32::from_rgb(0x20, 0x27, 0x2A),
                text: Color32::from_rgb(0x36, 0x40, 0x44),
                text_muted: Color32::from_rgb(0x66, 0x72, 0x76),
                teal: Color32::from_rgb(0x16, 0x86, 0x75),
                teal_hover: Color32::from_rgb(0x11, 0x76, 0x65),
                teal_soft: Color32::from_rgb(0xDD, 0xF1, 0xEC),
                teal_text: Color32::from_rgb(0x11, 0x76, 0x65),
                on_teal: Color32::WHITE,
                seg_bg: Color32::from_rgb(0xE9, 0xEE, 0xEC),
                seg_active_bg: Color32::from_rgb(0x20, 0x27, 0x2A),
                seg_active_text: Color32::WHITE,
                danger_text: Color32::from_rgb(0xB9, 0x1C, 0x1C),
                danger_border: Color32::from_rgb(0xF5, 0xC2, 0xC2),
                ok_bg: Color32::from_rgb(0xEC, 0xFD, 0xF5),
                ok_border: Color32::from_rgb(0x6E, 0xE7, 0xB7),
                ok_text: Color32::from_rgb(0x06, 0x5F, 0x46),
                err_bg: Color32::from_rgb(0xFE, 0xF2, 0xF2),
                err_border: Color32::from_rgb(0xFE, 0xCA, 0xCA),
                err_text: Color32::from_rgb(0x99, 0x1B, 0x1B),
                shadow: Color32::from_black_alpha(52),
            }
        }
    }
}

/// Visuals cho egui: chế độ Sáng giữ mặc định, chế độ Tối dùng bảng Soft Graphite.
pub(crate) fn visuals(dark: bool) -> egui::Visuals {
    if !dark {
        return egui::Visuals::light();
    }
    let p = Palette::of(true);
    let mut v = egui::Visuals::dark();
    v.panel_fill = p.canvas_bg;
    v.window_fill = p.card_bg;
    v.extreme_bg_color = p.seg_bg;
    v.text_edit_bg_color = Some(p.card_bg);
    v.faint_bg_color = p.card_hover;
    v.window_stroke = egui::Stroke::new(1.0, p.border);
    v.selection.bg_fill = p.teal_soft;
    v.selection.stroke = egui::Stroke::new(1.0, p.teal);
    v.hyperlink_color = p.teal;
    v.override_text_color = Some(p.text);
    v.widgets.noninteractive.bg_fill = p.canvas_bg;
    v.widgets.noninteractive.weak_bg_fill = p.canvas_bg;
    v.widgets.noninteractive.bg_stroke = egui::Stroke::new(1.0, p.border);
    v.widgets.noninteractive.fg_stroke = egui::Stroke::new(1.0, p.text);
    v.widgets.inactive.bg_fill = p.card_bg;
    v.widgets.inactive.weak_bg_fill = p.card_bg;
    v.widgets.inactive.bg_stroke = egui::Stroke::new(1.0, p.border);
    v.widgets.inactive.fg_stroke = egui::Stroke::new(1.0, p.text);
    v.widgets.hovered.bg_fill = p.card_hover;
    v.widgets.hovered.weak_bg_fill = p.card_hover;
    v.widgets.hovered.bg_stroke = egui::Stroke::new(1.0, p.text_muted);
    v.widgets.hovered.fg_stroke = egui::Stroke::new(1.0, p.text_strong);
    v.widgets.active.bg_fill = p.teal_soft;
    v.widgets.active.weak_bg_fill = p.teal_soft;
    v.widgets.active.bg_stroke = egui::Stroke::new(1.0, p.teal);
    v.widgets.active.fg_stroke = egui::Stroke::new(1.0, p.text_strong);
    v.widgets.open.bg_fill = p.card_hover;
    v.widgets.open.weak_bg_fill = p.card_hover;
    v.widgets.open.bg_stroke = egui::Stroke::new(1.0, p.border);
    v.widgets.open.fg_stroke = egui::Stroke::new(1.0, p.text_strong);
    v.window_shadow = egui::epaint::Shadow {
        offset: [0, 8],
        blur: 24,
        spread: 0,
        color: p.shadow,
    };
    v.popup_shadow = egui::epaint::Shadow {
        offset: [0, 4],
        blur: 12,
        spread: 0,
        color: p.shadow,
    };
    v
}
