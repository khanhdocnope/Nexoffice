//! Bảng màu Sáng/Tối trung tính dùng chung cho vỏ NexOffice (Trang chủ, Cài đặt, Command Palette, hộp thoại).

use egui::Color32;

/// Bộ màu chuẩn của NexOffice cho chế độ Sáng và Tối.
#[derive(Clone, Copy)]
pub(crate) struct Palette {
    pub dark: bool,
    pub backdrop: Color32,
    pub surface: Color32,
    pub sidebar_bg: Color32,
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
            Self {
                dark: true,
                backdrop: Color32::from_black_alpha(150),
                surface: Color32::from_rgb(0x1E, 0x22, 0x2A),
                sidebar_bg: Color32::from_rgb(0x1E, 0x22, 0x2A),
                canvas_bg: Color32::from_rgb(0x17, 0x19, 0x1F),
                card_bg: Color32::from_rgb(0x25, 0x2A, 0x33),
                card_hover: Color32::from_rgb(0x2D, 0x33, 0x3E),
                border: Color32::from_rgb(0x39, 0x41, 0x4D),
                text_strong: Color32::from_rgb(0xE8, 0xEB, 0xF0),
                text: Color32::from_rgb(0xCE, 0xD4, 0xDE),
                text_muted: Color32::from_rgb(0xA5, 0xAD, 0xBA),
                teal: Color32::from_rgb(0x1E, 0x8A, 0x78),
                teal_hover: Color32::from_rgb(0x2F, 0xA5, 0x8F),
                teal_soft: Color32::from_rgb(0x1C, 0x34, 0x30),
                teal_text: Color32::from_rgb(0x38, 0xB7, 0xA0),
                seg_bg: Color32::from_rgb(0x14, 0x17, 0x1C),
                seg_active_bg: Color32::from_rgb(0xE8, 0xEB, 0xF0),
                seg_active_text: Color32::from_rgb(0x17, 0x19, 0x1F),
                danger_text: Color32::from_rgb(0xF8, 0x71, 0x71),
                danger_border: Color32::from_rgb(0x7F, 0x1D, 0x1D),
                ok_bg: Color32::from_rgb(0x13, 0x2E, 0x27),
                ok_border: Color32::from_rgb(0x1E, 0x5E, 0x4E),
                ok_text: Color32::from_rgb(0x6E, 0xE7, 0xB7),
                err_bg: Color32::from_rgb(0x33, 0x17, 0x1A),
                err_border: Color32::from_rgb(0x7F, 0x1D, 0x1D),
                err_text: Color32::from_rgb(0xFC, 0xA5, 0xA5),
                shadow: Color32::from_black_alpha(130),
            }
        } else {
            Self {
                dark: false,
                backdrop: Color32::from_rgba_unmultiplied(15, 23, 42, 95),
                surface: Color32::WHITE,
                sidebar_bg: Color32::from_rgb(0xFA, 0xFB, 0xFA),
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
