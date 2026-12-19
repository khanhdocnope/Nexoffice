//! Quản lý phông chữ giao diện (UI) hỗ trợ đầy đủ tiếng Việt và áp dụng tỉ lệ cỡ chữ.
//! Luôn đảm bảo `Inter-Regular.ttf` (OFL, đủ bộ glyph tiếng Việt) hiện diện ở tất cả
//! họ font UI (`Proportional`, `Monospace`, `"ui"`, `"ui-bold"`, `"medium"`, `"semibold"`, ...),
//! không đụng tới font tài liệu của Word/Excel/PowerPoint (`cell`, `fnt:*`, `serif`, `math`).

use std::sync::{Arc, OnceLock};

use egui::{FontData, FontFamily, FontId, TextStyle};

use crate::persistence::{HostUiFont, HostUiScale};

pub const INTER_KEY: &str = "nexoffice-inter";
const UI_FAMILIES: &[&str] = &["ui", "ui-bold", "medium", "semibold"];

static INTER_BYTES: &[u8] = include_bytes!("../assets/fonts/Inter-Regular.ttf");

/// Trạng thái áp dụng gần nhất trong cùng một `egui::Context` để tránh dựng lại atlas mỗi khung hình.
#[derive(Clone, Debug, PartialEq, Eq)]
struct AppliedFontState {
    choice: HostUiFont,
    scale: HostUiScale,
    /// Số lượng font_data và families lúc áp lần cuối: nếu module con nạp lại `FontDefinitions` thì tự áp lại.
    font_data_len: usize,
    families_len: usize,
}

fn load_system_font(file_name: &str) -> Option<Arc<FontData>> {
    #[cfg(target_os = "windows")]
    {
        let windir = std::env::var_os("WINDIR")
            .map(std::path::PathBuf::from)
            .unwrap_or_else(|| std::path::PathBuf::from(r"C:\Windows"));
        let path = windir.join("Fonts").join(file_name);
        let bytes = std::fs::read(path).ok()?;
        if bytes.is_empty() {
            return None;
        }
        Some(Arc::new(FontData::from_owned(bytes)))
    }
    #[cfg(not(target_os = "windows"))]
    {
        let _ = file_name;
        None
    }
}

/// Kiểm tra một tùy chọn phông chữ có sẵn trên máy hiện tại không.
pub fn is_font_available(choice: HostUiFont) -> bool {
    match choice {
        HostUiFont::Inter | HostUiFont::System => true,
        HostUiFont::SegoeUi => system_font_cached(HostUiFont::SegoeUi).is_some(),
        HostUiFont::Arial => system_font_cached(HostUiFont::Arial).is_some(),
        HostUiFont::Tahoma => system_font_cached(HostUiFont::Tahoma).is_some(),
    }
}

fn system_font_cached(choice: HostUiFont) -> Option<(String, Arc<FontData>)> {
    static SEGOE: OnceLock<Option<Arc<FontData>>> = OnceLock::new();
    static ARIAL: OnceLock<Option<Arc<FontData>>> = OnceLock::new();
    static TAHOMA: OnceLock<Option<Arc<FontData>>> = OnceLock::new();

    match choice {
        HostUiFont::SegoeUi => SEGOE
            .get_or_init(|| load_system_font("segoeui.ttf"))
            .clone()
            .map(|d| ("nexoffice-sys-segoeui".to_owned(), d)),
        HostUiFont::Arial => ARIAL
            .get_or_init(|| load_system_font("arial.ttf"))
            .clone()
            .map(|d| ("nexoffice-sys-arial".to_owned(), d)),
        HostUiFont::Tahoma => TAHOMA
            .get_or_init(|| load_system_font("tahoma.ttf"))
            .clone()
            .map(|d| ("nexoffice-sys-tahoma".to_owned(), d)),
        HostUiFont::Inter | HostUiFont::System => None,
    }
}

fn move_to_front(chain: &mut Vec<String>, key: &str) {
    chain.retain(|k| k != key);
    chain.insert(0, key.to_owned());
}

fn push_if_missing(chain: &mut Vec<String>, key: &str) {
    if !chain.iter().any(|k| k == key) {
        chain.push(key.to_owned());
    }
}

/// Dọn key font hệ thống của lần chọn trước khỏi chuỗi (để không giữ sai thứ tự ưu tiên).
fn strip_previous_host_primary(chain: &mut Vec<String>) {
    chain.retain(|k| {
        !matches!(
            k.as_str(),
            "nexoffice-sys-segoeui" | "nexoffice-sys-arial" | "nexoffice-sys-tahoma"
        )
    });
}

fn patch_chain(chain: &mut Vec<String>, primary: Option<&str>) {
    strip_previous_host_primary(chain);
    // Luôn bảo đảm `nexoffice-inter` có mặt để fallback đủ dấu tiếng Việt (U+1EA0..U+1EF9).
    push_if_missing(chain, INTER_KEY);
    if let Some(key) = primary {
        move_to_front(chain, key);
    }
}

fn apply_text_styles(ctx: &egui::Context, scale: HostUiScale) {
    let f = scale.factor();
    ctx.all_styles_mut(|s| {
        s.text_styles
            .insert(TextStyle::Body, FontId::proportional(13.0 * f));
        s.text_styles
            .insert(TextStyle::Button, FontId::proportional(13.0 * f));
        s.text_styles
            .insert(TextStyle::Small, FontId::proportional(11.0 * f));
        s.text_styles
            .insert(TextStyle::Heading, FontId::proportional(18.0 * f));
        let mono_family = s
            .text_styles
            .get(&TextStyle::Monospace)
            .map(|id| id.family.clone())
            .unwrap_or(FontFamily::Monospace);
        s.text_styles
            .insert(TextStyle::Monospace, FontId::new(12.0 * f, mono_family));
    });
}

/// Áp phông chữ giao diện và tỉ lệ cỡ chữ cho `ctx`. An toàn khi gọi ở mỗi pass UI:
/// chỉ cập nhật `FontDefinitions` khi vừa khởi động, người dùng đổi cài đặt, hoặc
/// một module con vừa ghi đè `FontDefinitions`.
pub fn ensure_ui_fonts(ctx: &egui::Context, choice: HostUiFont, scale: HostUiScale) {
    let state_id = egui::Id::unique("nexoffice_applied_font_state");
    let current = ctx.fonts(|f| {
        let defs = f.definitions();
        let has_inter = defs.font_data.contains_key(INTER_KEY)
            && defs
                .families
                .get(&FontFamily::Proportional)
                .is_some_and(|c| c.iter().any(|k| k == INTER_KEY));
        (defs.font_data.len(), defs.families.len(), has_inter)
    });
    let prev = ctx.data(|d| d.get_temp::<AppliedFontState>(state_id));
    let needs_font_update = current.2 == false
        || prev.as_ref().is_none_or(|p| {
            p.choice != choice
                || p.scale != scale
                || p.font_data_len != current.0
                || p.families_len != current.1
        });
    if !needs_font_update {
        return;
    }

    let mut defs = ctx.fonts(|f| f.definitions().clone());
    defs.font_data
        .entry(INTER_KEY.to_owned())
        .or_insert_with(|| Arc::new(FontData::from_static(INTER_BYTES)));

    let primary_sys = system_font_cached(choice);
    let primary_key: Option<String> = match (choice, primary_sys) {
        (HostUiFont::Inter, _) => Some(INTER_KEY.to_owned()),
        (_, Some((key, data))) => {
            defs.font_data.entry(key.clone()).or_insert(data);
            Some(key)
        }
        (HostUiFont::System, None) => None,
        (_, None) => Some(INTER_KEY.to_owned()),
    };

    // Luôn bảo đảm `Proportional` và `Monospace` có đủ fallback tiếng Việt.
    patch_chain(
        defs.families.entry(FontFamily::Proportional).or_default(),
        primary_key.as_deref(),
    );
    patch_chain(
        defs.families.entry(FontFamily::Monospace).or_default(),
        None,
    );

    // Áp cho toàn bộ họ font UI mà GridCraft/WordCraft/PdfCraft/DeckCraft có thể dùng.
    let target_names: Vec<FontFamily> = defs
        .families
        .keys()
        .filter(|fam| match fam {
            FontFamily::Name(name) => {
                let s = name.as_ref();
                UI_FAMILIES.contains(&s) || s.contains("signature")
            }
            _ => false,
        })
        .cloned()
        .collect();
    for fam in target_names {
        if let Some(chain) = defs.families.get_mut(&fam) {
            patch_chain(chain, primary_key.as_deref());
        }
    }
    // Khởi tạo sẵn `ui` nếu chưa có (trường hợp chạy `outer_ui_preview` không có GridCraft).
    for name in ["ui", "ui-bold"] {
        let fam = FontFamily::Name(name.into());
        if !defs.families.contains_key(&fam) {
            let prop = defs
                .families
                .get(&FontFamily::Proportional)
                .cloned()
                .unwrap_or_default();
            defs.families.insert(fam, prop);
        }
    }

    let next_state = AppliedFontState {
        choice,
        scale,
        font_data_len: defs.font_data.len(),
        families_len: defs.families.len(),
    };
    ctx.set_fonts(defs);
    apply_text_styles(ctx, scale);
    ctx.data_mut(|d| d.insert_temp(state_id, next_state));
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn patch_chain_puts_primary_first_and_keeps_inter_fallback() {
        let mut chain = vec!["Ubuntu-Light".to_owned(), "Hack".to_owned()];
        patch_chain(&mut chain, Some("nexoffice-sys-segoeui"));
        assert_eq!(
            chain.first().map(String::as_str),
            Some("nexoffice-sys-segoeui")
        );
        assert!(chain.iter().any(|k| k == INTER_KEY));

        // Đổi sang Inter: gỡ Segoe UI cũ và đưa Inter lên đầu.
        patch_chain(&mut chain, Some(INTER_KEY));
        assert_eq!(chain.first().map(String::as_str), Some(INTER_KEY));
        assert!(!chain.iter().any(|k| k == "nexoffice-sys-segoeui"));
    }

    #[test]
    fn ensure_ui_fonts_inserts_inter_into_proportional_and_ui_families() {
        let ctx = egui::Context::default();
        let mut out = ctx.run_ui(egui::RawInput::default(), |ui| {
            ensure_ui_fonts(ui.ctx(), HostUiFont::Inter, HostUiScale::Normal);
        });
        out.textures_delta.clear();
        ctx.fonts(|f| {
            let defs = f.definitions();
            assert!(defs.font_data.contains_key(INTER_KEY));
            for fam in [
                FontFamily::Proportional,
                FontFamily::Monospace,
                FontFamily::Name("ui".into()),
                FontFamily::Name("ui-bold".into()),
            ] {
                assert!(
                    defs.families
                        .get(&fam)
                        .is_some_and(|c| c.iter().any(|k| k == INTER_KEY)),
                    "missing {INTER_KEY} in {fam:?}"
                );
            }
        });
    }
}
