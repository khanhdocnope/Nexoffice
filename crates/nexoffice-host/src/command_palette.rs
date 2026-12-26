//! Command Palette (`Ctrl+K` / `Ctrl+P`): tìm nhanh tab đang mở, tệp gần đây/ghim,
//! thư mục ghim và thao tác chính (tạo tệp, mở tệp, đổi giao diện, mở Cài đặt).
//! Hoạt động hoàn toàn ngoại tuyến, hỗ trợ đầy đủ bàn phím (`↑`/`↓`, `Enter`, `Esc`).

use std::path::PathBuf;

use egui::{Align2, Area, CornerRadius, FontId, Id, Key, Order, Rect, Sense, Stroke, pos2, vec2};

use crate::ModuleKind;
use crate::theme::Palette;

#[derive(Default)]
pub(crate) struct CommandPaletteState {
    pub open: bool,
    pub query: String,
    pub selected: usize,
    pub focus_input: bool,
}

impl CommandPaletteState {
    pub fn toggle(&mut self) {
        if self.open {
            self.open = false;
        } else {
            self.open = true;
            self.query.clear();
            self.selected = 0;
            self.focus_input = true;
        }
    }

    pub fn close(&mut self) {
        self.open = false;
        self.focus_input = false;
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) enum PaletteAction {
    GoHome,
    SelectTab(usize),
    OpenFile(PathBuf),
    OpenFolder(usize),
    OpenPicker,
    NewBlank(ModuleKind),
    ToggleTheme,
    OpenSettings,
    ReopenClosedTab,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct PaletteItem {
    pub title: String,
    pub subtitle: String,
    pub badge: &'static str,
    pub action: PaletteAction,
}

pub(crate) struct PaletteInput<'a> {
    pub open_tabs: &'a [(ModuleKind, String)],
    pub pinned_files: &'a [PathBuf],
    pub recent_files: &'a [PathBuf],
    pub folders: &'a [PathBuf],
    pub can_open_picker: bool,
    pub can_reopen_closed: bool,
    pub is_dark: bool,
    pub is_en: bool,
}

fn kind_badge(kind: ModuleKind) -> &'static str {
    match kind {
        ModuleKind::Word => "DOCX",
        ModuleKind::Sheet => "XLSX",
        ModuleKind::Deck => "PPTX",
        ModuleKind::Pdf => "PDF",
    }
}

/// Tạo danh sách mục đầy đủ cho Command Palette (ưu tiên thao tác nhanh + tab mở + tệp ghim/gần đây).
pub(crate) fn build_items(input: &PaletteInput<'_>) -> Vec<PaletteItem> {
    let txt = |vi: &'static str, en: &'static str| if input.is_en { en } else { vi };
    let mut items = Vec::new();

    for (idx, (kind, title)) in input.open_tabs.iter().enumerate() {
        items.push(PaletteItem {
            title: title.clone(),
            subtitle: txt("Đang mở trong tab", "Open tab").to_string(),
            badge: kind_badge(*kind),
            action: PaletteAction::SelectTab(idx),
        });
    }

    let file_name = |p: &PathBuf| {
        p.file_name()
            .and_then(std::ffi::OsStr::to_str)
            .map(str::to_string)
            .unwrap_or_else(|| p.display().to_string())
    };
    let parent_name = |p: &PathBuf| {
        p.parent()
            .and_then(|d| d.file_name())
            .and_then(std::ffi::OsStr::to_str)
            .unwrap_or("")
            .to_string()
    };

    for path in input.pinned_files {
        let Some(kind) = crate::NexHostState::route_extension(path) else {
            continue;
        };
        items.push(PaletteItem {
            title: file_name(path),
            subtitle: format!("★ {} · {}", txt("Đã ghim", "Pinned"), parent_name(path)),
            badge: kind_badge(kind),
            action: PaletteAction::OpenFile(path.clone()),
        });
    }
    for path in input.recent_files {
        if input.pinned_files.contains(path) {
            continue;
        }
        let Some(kind) = crate::NexHostState::route_extension(path) else {
            continue;
        };
        items.push(PaletteItem {
            title: file_name(path),
            subtitle: format!("{} · {}", txt("Gần đây", "Recent"), parent_name(path)),
            badge: kind_badge(kind),
            action: PaletteAction::OpenFile(path.clone()),
        });
    }
    for (idx, dir) in input.folders.iter().enumerate() {
        items.push(PaletteItem {
            title: file_name(dir),
            subtitle: txt("Thư mục ghim", "Pinned folder").to_string(),
            badge: "DIR",
            action: PaletteAction::OpenFolder(idx),
        });
    }

    if input.can_reopen_closed {
        items.push(PaletteItem {
            title: txt("Mở lại tab vừa đóng", "Reopen closed tab").to_string(),
            subtitle: "Ctrl+Shift+T".to_string(),
            badge: "TAB",
            action: PaletteAction::ReopenClosedTab,
        });
    }
    items.push(PaletteItem {
        title: txt("Về Trang chủ", "Go to Home").to_string(),
        subtitle: txt("Danh sách Gần đây & thư mục", "Recent files & folders").to_string(),
        badge: "HOME",
        action: PaletteAction::GoHome,
    });
    if input.can_open_picker {
        items.push(PaletteItem {
            title: txt("Mở tệp từ máy...", "Open file...").to_string(),
            subtitle: "Ctrl+O".to_string(),
            badge: "OPEN",
            action: PaletteAction::OpenPicker,
        });
    }
    for (kind, vi, en) in [
        (ModuleKind::Word, "Tạo file Word mới", "New Word document"),
        (
            ModuleKind::Sheet,
            "Tạo file Excel mới",
            "New Excel workbook",
        ),
        (
            ModuleKind::Deck,
            "Tạo file PowerPoint mới",
            "New PowerPoint deck",
        ),
        (ModuleKind::Pdf, "Tạo file PDF mới", "New PDF document"),
    ] {
        items.push(PaletteItem {
            title: txt(vi, en).to_string(),
            subtitle: txt("Tài liệu trống mới", "Blank document").to_string(),
            badge: kind_badge(kind),
            action: PaletteAction::NewBlank(kind),
        });
    }
    items.push(PaletteItem {
        title: if input.is_dark {
            txt("Chuyển sang giao diện Sáng", "Switch to Light theme")
        } else {
            txt("Chuyển sang giao diện Tối", "Switch to Dark theme")
        }
        .to_string(),
        subtitle: txt("Giao diện", "Appearance").to_string(),
        badge: "UI",
        action: PaletteAction::ToggleTheme,
    });
    items.push(PaletteItem {
        title: txt("Mở Cài đặt", "Open Settings").to_string(),
        subtitle: "Ctrl+,".to_string(),
        badge: "CFG",
        action: PaletteAction::OpenSettings,
    });

    items
}

/// Lọc không phân biệt hoa thường theo từ khóa trên `title`, `subtitle` và `badge`.
pub(crate) fn filter_items(items: Vec<PaletteItem>, query: &str) -> Vec<PaletteItem> {
    let q = query.trim().to_ascii_lowercase();
    if q.is_empty() {
        return items;
    }
    let terms: Vec<&str> = q.split_whitespace().collect();
    items
        .into_iter()
        .filter(|it| {
            let hay = format!("{} {} {}", it.title, it.subtitle, it.badge).to_ascii_lowercase();
            terms.iter().all(|t| hay.contains(t))
        })
        .collect()
}

pub(crate) fn show(
    ctx: &egui::Context,
    state: &mut CommandPaletteState,
    input: PaletteInput<'_>,
) -> Option<PaletteAction> {
    if !state.open {
        crate::motion::reset(ctx, "cmd_palette_open");
        return None;
    }
    let pal = Palette::of(input.is_dark);
    let open_fade = crate::motion::enter_progress(ctx, "cmd_palette_open");
    let screen = ctx.content_rect();
    let txt = |vi: &'static str, en: &'static str| if input.is_en { en } else { vi };
    let mut chosen: Option<PaletteAction> = None;

    if ctx.input(|i| i.key_pressed(Key::Escape)) {
        state.close();
        return None;
    }

    let items = filter_items(build_items(&input), &state.query);
    if !items.is_empty() {
        if ctx.input(|i| i.key_pressed(Key::ArrowDown)) {
            state.selected = (state.selected + 1) % items.len();
        } else if ctx.input(|i| i.key_pressed(Key::ArrowUp)) {
            state.selected = state.selected.checked_sub(1).unwrap_or(items.len() - 1);
        }
        state.selected = state.selected.min(items.len() - 1);
    } else {
        state.selected = 0;
    }

    if ctx.input(|i| i.key_pressed(Key::Enter))
        && let Some(item) = items.get(state.selected)
    {
        chosen = Some(item.action.clone());
        state.close();
        return chosen;
    }

    // Backdrop mờ: bấm ra ngoài để đóng
    Area::new(Id::unique("nexoffice_cmd_backdrop"))
        .order(Order::Middle)
        .fixed_pos(screen.min)
        .show(ctx, |ui| {
            let (rect, resp) = ui.allocate_exact_size(screen.size(), Sense::click());
            ui.painter()
                .rect_filled(rect, 0.0, pal.backdrop.gamma_multiply(open_fade));
            if resp.clicked() {
                state.close();
            }
        });

    let width = (screen.width() - 48.0).clamp(320.0, 580.0);
    let max_list_h = (screen.height() * 0.52).clamp(180.0, 360.0);
    let top_y = (screen.height() * 0.14).max(56.0) + crate::motion::slide_y(open_fade, 12.0);

    Area::new(Id::unique("nexoffice_cmd_palette"))
        .order(Order::Foreground)
        .anchor(Align2::CENTER_TOP, vec2(0.0, top_y))
        .show(ctx, |ui| {
            ui.set_opacity(crate::motion::content_opacity(open_fade));
            egui::Frame::NONE
                .fill(pal.surface)
                .stroke(Stroke::new(1.0, pal.border))
                .corner_radius(CornerRadius::same(12))
                .shadow(egui::epaint::Shadow {
                    offset: [0, 12],
                    blur: 32,
                    spread: 0,
                    color: pal.shadow,
                })
                .inner_margin(egui::Margin::same(10))
                .show(ui, |ui| {
                    ui.set_width(width);
                    let edit = egui::TextEdit::singleline(&mut state.query)
                        .id(Id::unique("nexoffice_cmd_input"))
                        .hint_text(txt(
                            "Tìm tab, tệp, thư mục hoặc lệnh... (Esc để đóng)",
                            "Search tabs, files, folders or commands... (Esc to close)",
                        ))
                        .frame(egui::Frame::NONE)
                        .margin(egui::Margin::symmetric(8, 7))
                        .font(FontId::proportional(14.5))
                        .desired_width(f32::INFINITY);
                    let resp = ui.add(edit);
                    if state.focus_input {
                        resp.request_focus();
                        state.focus_input = false;
                    }
                    if resp.changed() {
                        state.selected = 0;
                    }
                    ui.add_space(6.0);
                    let sep = ui.available_rect_before_wrap();
                    ui.painter().line_segment(
                        [pos2(sep.left(), sep.top()), pos2(sep.right(), sep.top())],
                        Stroke::new(1.0, pal.border),
                    );
                    ui.add_space(6.0);

                    if items.is_empty() {
                        ui.add_space(16.0);
                        ui.vertical_centered(|ui| {
                            ui.label(
                                egui::RichText::new(txt(
                                    "Không tìm thấy mục nào khớp từ khóa.",
                                    "No matching items found.",
                                ))
                                .size(13.0)
                                .color(pal.text_muted),
                            );
                        });
                        ui.add_space(16.0);
                        return;
                    }

                    egui::ScrollArea::vertical()
                        .id_salt("nexoffice_cmd_scroll")
                        .max_height(max_list_h)
                        .auto_shrink([false, true])
                        .show(ui, |ui| {
                            let sel_slot = ui.painter().add(egui::Shape::Noop);
                            let mut sel_rect: Option<Rect> = None;
                            for (idx, item) in items.iter().enumerate() {
                                let selected = idx == state.selected;
                                let (rect, row_resp) = ui.allocate_exact_size(
                                    vec2(ui.available_width(), 42.0),
                                    Sense::click(),
                                );
                                if selected {
                                    ui.scroll_to_rect(rect, None);
                                    sel_rect = Some(rect);
                                }
                                if ui.is_rect_visible(rect) {
                                    if !selected && row_resp.hovered() {
                                        ui.painter().rect_filled(
                                            rect,
                                            CornerRadius::same(8),
                                            pal.card_hover,
                                        );
                                    }
                                    let badge_rect = Rect::from_min_size(
                                        pos2(rect.left() + 10.0, rect.center().y - 10.0),
                                        vec2(44.0, 20.0),
                                    );
                                    let kind_accent = match item.badge {
                                        "DOCX" => Some(crate::tab_strip::accent_for(
                                            ModuleKind::Word,
                                            pal.dark,
                                        )),
                                        "XLSX" => Some(crate::tab_strip::accent_for(
                                            ModuleKind::Sheet,
                                            pal.dark,
                                        )),
                                        "PPTX" => Some(crate::tab_strip::accent_for(
                                            ModuleKind::Deck,
                                            pal.dark,
                                        )),
                                        "PDF" => Some(crate::tab_strip::accent_for(
                                            ModuleKind::Pdf,
                                            pal.dark,
                                        )),
                                        _ => None,
                                    };
                                    let (badge_bg, badge_fg) = if let Some(acc) = kind_accent {
                                        if selected {
                                            (acc, egui::Color32::WHITE)
                                        } else {
                                            (
                                                acc.gamma_multiply(if pal.dark {
                                                    0.26
                                                } else {
                                                    0.14
                                                }),
                                                if pal.dark {
                                                    egui::Color32::from_rgb(0xE8, 0xEA, 0xED)
                                                } else {
                                                    acc
                                                },
                                            )
                                        }
                                    } else if selected {
                                        (pal.teal, pal.on_teal)
                                    } else {
                                        (pal.seg_bg, pal.text_muted)
                                    };
                                    ui.painter().rect_filled(
                                        badge_rect,
                                        CornerRadius::same(5),
                                        badge_bg,
                                    );
                                    ui.painter().text(
                                        badge_rect.center(),
                                        Align2::CENTER_CENTER,
                                        item.badge,
                                        FontId::proportional(10.0),
                                        badge_fg,
                                    );
                                    let tx = badge_rect.right() + 10.0;
                                    ui.painter().text(
                                        pos2(tx, rect.center().y - 7.0),
                                        Align2::LEFT_CENTER,
                                        &item.title,
                                        FontId::proportional(13.0),
                                        pal.text_strong,
                                    );
                                    ui.painter().text(
                                        pos2(tx, rect.center().y + 9.0),
                                        Align2::LEFT_CENTER,
                                        &item.subtitle,
                                        FontId::proportional(11.0),
                                        pal.text_muted,
                                    );
                                }
                                if row_resp.hovered() {
                                    state.selected = idx;
                                }
                                if row_resp.clicked() {
                                    chosen = Some(item.action.clone());
                                    state.close();
                                }
                            }
                            if let Some(target) = sel_rect {
                                let drawn = crate::motion::smooth_rect(
                                    ui.ctx(),
                                    Id::unique("nexoffice_cmd_sel_pill"),
                                    target,
                                );
                                ui.painter().set(
                                    sel_slot,
                                    egui::Shape::rect_filled(
                                        drawn,
                                        CornerRadius::same(8),
                                        pal.teal_soft,
                                    ),
                                );
                            }
                        });
                    ui.add_space(6.0);
                    let foot_sep = ui.available_rect_before_wrap();
                    ui.painter().line_segment(
                        [
                            pos2(foot_sep.left(), foot_sep.top()),
                            pos2(foot_sep.right(), foot_sep.top()),
                        ],
                        Stroke::new(1.0, pal.border),
                    );
                    ui.add_space(5.0);
                    ui.horizontal(|ui| {
                        ui.spacing_mut().item_spacing.x = 6.0;
                        for (key, desc) in [
                            ("↑↓", txt("Chọn", "Navigate")),
                            ("Enter", txt("Mở", "Run")),
                            ("Esc", txt("Đóng", "Close")),
                        ] {
                            egui::Frame::NONE
                                .fill(pal.seg_bg)
                                .stroke(Stroke::new(1.0, pal.border))
                                .corner_radius(CornerRadius::same(4))
                                .inner_margin(egui::Margin::symmetric(5, 1))
                                .show(ui, |ui| {
                                    ui.label(
                                        egui::RichText::new(key).size(10.5).color(pal.text_strong),
                                    );
                                });
                            ui.label(egui::RichText::new(desc).size(11.0).color(pal.text_muted));
                            ui.add_space(6.0);
                        }
                    });
                });
        });

    chosen
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn command_palette_filters_and_prioritizes_pinned_files() {
        let pinned = vec![PathBuf::from("C:/docs/Report.docx")];
        let recent = vec![
            PathBuf::from("C:/docs/Report.docx"),
            PathBuf::from("C:/docs/Budget.xlsx"),
        ];
        let tabs = vec![(ModuleKind::Pdf, "Slides.pdf".to_string())];
        let input = PaletteInput {
            open_tabs: &tabs,
            pinned_files: &pinned,
            recent_files: &recent,
            folders: &[],
            can_open_picker: true,
            can_reopen_closed: true,
            is_dark: false,
            is_en: true,
        };
        let all = build_items(&input);
        let report_matches: Vec<_> = all.iter().filter(|i| i.title == "Report.docx").collect();
        assert_eq!(
            report_matches.len(),
            1,
            "pinned file must not duplicate recent"
        );
        assert!(report_matches[0].subtitle.contains("Pinned"));

        let filtered = filter_items(all, "xlsx budget");
        assert_eq!(filtered.len(), 1);
        assert_eq!(filtered[0].title, "Budget.xlsx");
    }
}
