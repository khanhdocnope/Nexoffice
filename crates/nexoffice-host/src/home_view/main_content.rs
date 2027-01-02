//! Right main content of Home Hub: header, quick-create cards, filter bar and document grid/list.
use super::paint::*;
use super::*;
use egui::{Color32, Rect};

#[allow(clippy::too_many_arguments)]
pub(super) fn render_main_content(
    ui: &mut egui::Ui,
    state: &mut HomeState,
    pal: &Palette,
    main_inner: Rect,
    source_title: &str,
    entries: &[HomeEntry],
    active_folder_idx: Option<usize>,
    pinned_files: &[PathBuf],
    has_picker: bool,
    blank_available: &impl Fn(ModuleKind) -> bool,
    is_en: bool,
    show_file_path: bool,
    actions: &mut HomeActions,
) {
    let txt = |vi: &'static str, en: &'static str| if is_en { en } else { vi };
    ui.scope_builder(
        egui::UiBuilder::new()
            .max_rect(main_inner)
            .layout(egui::Layout::top_down(egui::Align::Min)),
        |ui| {
            ui.set_width(main_inner.width());

            // 1. Header row: Tiêu đề nguồn bên trái, Search + Open file + New file bên phải
            ui.horizontal(|ui| {
                ui.label(
                    egui::RichText::new(source_title)
                        .size(21.0)
                        .strong()
                        .color(pal.text_strong),
                );
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    // `.toolbar-actions { gap: 10px }`, co theo tỉ lệ UI.
                    ui.spacing_mut().item_spacing.x = 10.0 * ui_scale_of(ui.ctx());
                    let new_resp = solid_teal_button(ui, pal, txt("Tạo mới", "New file"));
                    egui::Popup::menu(&new_resp).show(|ui| {
                        ui.set_min_width(210.0);
                        for kind in [
                            ModuleKind::Word,
                            ModuleKind::Sheet,
                            ModuleKind::Deck,
                            ModuleKind::Pdf,
                        ] {
                            let label = kind.new_label_for(if is_en { "en" } else { "vi" });
                            if ui
                                .add_enabled(blank_available(kind), egui::Button::new(label))
                                .clicked()
                            {
                                actions.new_kind = Some(kind);
                                ui.close();
                            }
                        }
                    });

                    if has_picker && outlined_button(ui, pal, txt("Mở tệp", "Open file")).clicked()
                    {
                        actions.open_picker = true;
                    }

                    search_box(ui, pal, &mut state.search, txt("Tìm kiếm", "Search"));
                });
            });

            ui.add_space(18.0);

            // 2. Hàng 4 thẻ tạo nhanh tài liệu
            let avail_w = ui.available_width();
            let gap = 12.0;
            let card_w = ((avail_w - 3.0 * gap) / 4.0).max(120.0);
            ui.horizontal(|ui| {
                ui.spacing_mut().item_spacing.x = gap;
                for (kind, title_vi, title_en, sub_vi, sub_en) in [
                    (
                        ModuleKind::Word,
                        "Tạo file Word",
                        "New Word file",
                        "Văn bản (.docx)",
                        "Document (.docx)",
                    ),
                    (
                        ModuleKind::Sheet,
                        "Tạo file Excel",
                        "New Excel file",
                        "Bảng tính (.xlsx)",
                        "Spreadsheet (.xlsx)",
                    ),
                    (
                        ModuleKind::Deck,
                        "Tạo file PowerPoint",
                        "New PowerPoint file",
                        "Trình chiếu (.pptx)",
                        "Slides (.pptx)",
                    ),
                    (
                        ModuleKind::Pdf,
                        "Tạo file PDF",
                        "New PDF file",
                        "Tài liệu (.pdf)",
                        "PDF document",
                    ),
                ] {
                    let enabled = blank_available(kind);
                    if quick_create_card(
                        ui,
                        pal,
                        kind,
                        if is_en { title_en } else { title_vi },
                        if is_en { sub_en } else { sub_vi },
                        card_w,
                        enabled,
                    ) {
                        actions.new_kind = Some(kind);
                    }
                }
            });

            ui.add_space(18.0);

            // 3. Hàng bộ lọc loại tệp + xóa lịch sử gần đây (lẻ/hàng loạt) + chuyển đổi Grid/List
            let is_recent_view = active_folder_idx.is_none();
            if !is_recent_view && state.select_mode {
                state.select_mode = false;
                state.selected_recent.clear();
            }
            let filtered = filter_entries(entries, &state.search, state.filter);
            ui.horizontal(|ui| {
                filter_segmented_bar(ui, pal, &mut state.filter, is_en);
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    ui.spacing_mut().item_spacing.x = 8.0;
                    let prev_view = state.view_mode;
                    view_mode_toggle(ui, pal, &mut state.view_mode, is_en);
                    if state.view_mode != prev_view {
                        actions.view_mode_changed = Some(match state.view_mode {
                            HomeViewMode::Grid => HomeViewPref::Grid,
                            HomeViewMode::List => HomeViewPref::List,
                        });
                    }
                    if is_recent_view && !entries.is_empty() {
                        let danger_fg = if pal.dark {
                            Color32::from_rgb(0xF8, 0x71, 0x71)
                        } else {
                            Color32::from_rgb(0xB9, 0x1C, 0x1C)
                        };
                        let danger_border = if pal.dark {
                            Color32::from_rgb(0x7F, 0x1D, 0x1D)
                        } else {
                            Color32::from_rgb(0xF5, 0xC2, 0xC2)
                        };
                        if state.select_mode {
                            if compact_action_btn(
                                ui,
                                pal,
                                txt("Hủy", "Cancel"),
                                pal.text,
                                pal.border,
                                true,
                            ) {
                                state.select_mode = false;
                                state.selected_recent.clear();
                            }
                            let selected_count = state.selected_recent.len();
                            let del_label = if is_en {
                                format!("Remove ({selected_count})")
                            } else {
                                format!("Xóa ({selected_count})")
                            };
                            if compact_action_btn(
                                ui,
                                pal,
                                &del_label,
                                danger_fg,
                                danger_border,
                                selected_count > 0,
                            ) {
                                actions.remove_recent = state.selected_recent.drain().collect();
                                state.select_mode = false;
                            }
                            let all_selected = !filtered.is_empty()
                                && filtered
                                    .iter()
                                    .all(|e| state.selected_recent.contains(&e.path));
                            let sel_all_lbl = if all_selected {
                                txt("Bỏ chọn hết", "Deselect all")
                            } else {
                                txt("Chọn tất cả", "Select all")
                            };
                            if compact_action_btn(
                                ui,
                                pal,
                                sel_all_lbl,
                                pal.text_strong,
                                pal.border,
                                !filtered.is_empty(),
                            ) {
                                if all_selected {
                                    for e in &filtered {
                                        state.selected_recent.remove(&e.path);
                                    }
                                } else {
                                    for e in &filtered {
                                        state.selected_recent.insert(e.path.clone());
                                    }
                                }
                            }
                        } else {
                            if compact_action_btn(
                                ui,
                                pal,
                                txt("Xóa tất cả", "Clear all"),
                                danger_fg,
                                danger_border,
                                true,
                            ) {
                                actions.clear_recent = true;
                                state.selected_recent.clear();
                            }
                            if compact_action_btn(
                                ui,
                                pal,
                                txt("Chọn nhiều", "Select"),
                                pal.text_strong,
                                pal.border,
                                true,
                            ) {
                                state.select_mode = true;
                                state.selected_recent.clear();
                            }
                        }
                    } else {
                        ui.label(
                            egui::RichText::new(txt("Sửa gần đây", "Last modified"))
                                .size(12.5)
                                .color(pal.text_muted),
                        );
                    }
                });
            });

            ui.add_space(16.0);

            // 4. Lưới hoặc danh sách tài liệu (mờ dần khi đổi nguồn, bộ lọc hay kiểu hiển thị)
            let docs_key = match state.source {
                HomeSource::Recent => 0_u64,
                HomeSource::Folder(i) => 1 + i as u64,
            } * 100
                + match state.filter {
                    HomeFilter::All => 0_u64,
                    HomeFilter::Kind(kind) => 1 + kind as u64,
                } * 10
                + state.view_mode as u64;
            let docs_fade = crate::motion::fade_progress(ui.ctx(), "home_docs", docs_key);
            egui::ScrollArea::vertical()
                .id_salt("nexoffice_home_docs_scroll")
                .auto_shrink([false, false])
                .show(ui, |ui| {
                    ui.set_opacity(crate::motion::content_opacity(docs_fade));
                    let slide = crate::motion::slide_y(docs_fade, 10.0);
                    if slide > 0.1 {
                        ui.add_space(slide);
                    }
                    if filtered.is_empty() {
                        ui.add_space(36.0);
                        ui.vertical_centered(|ui| {
                            ui.label(
                                egui::RichText::new(txt(
                                    "Chưa có tài liệu nào khớp bộ lọc hiện tại.",
                                    "No documents match the current filter.",
                                ))
                                .size(14.0)
                                .color(pal.text_muted),
                            );
                            if has_picker {
                                ui.add_space(12.0);
                                if outlined_button(ui, pal, txt("Mở tệp từ máy...", "Open file..."))
                                    .clicked()
                                {
                                    actions.open_picker = true;
                                }
                            }
                        });
                        return;
                    }

                    match state.view_mode {
                        HomeViewMode::Grid => {
                            let grid_w = ui.available_width();
                            let card_gap = 14.0_f32;
                            let cols = ((grid_w + card_gap) / (205.0 + card_gap)).floor().max(1.0)
                                as usize;
                            let col_w = ((grid_w - card_gap * (cols.saturating_sub(1) as f32))
                                / (cols as f32))
                                .max(160.0);
                            let ctx = ui.ctx().clone();
                            for chunk in filtered.chunks(cols) {
                                ui.horizontal(|ui| {
                                    ui.spacing_mut().item_spacing.x = card_gap;
                                    for entry in chunk {
                                        let thumb = state
                                            .request_thumbnail(&ctx, &entry.path, entry.modified)
                                            .cloned();
                                        let is_selected =
                                            state.selected_recent.contains(&entry.path);
                                        let is_pinned =
                                            is_recent_view && pinned_files.contains(&entry.path);
                                        let card_act = document_grid_card(
                                            ui,
                                            pal,
                                            entry,
                                            thumb.as_ref(),
                                            col_w,
                                            is_en,
                                            is_recent_view,
                                            is_pinned,
                                            state.select_mode,
                                            is_selected,
                                            show_file_path,
                                        );
                                        if card_act.toggle_pin {
                                            actions.toggle_pin = Some(entry.path.clone());
                                        } else if card_act.remove {
                                            state.selected_recent.remove(&entry.path);
                                            actions.remove_recent.push(entry.path.clone());
                                        } else if card_act.toggle_select {
                                            if is_selected {
                                                state.selected_recent.remove(&entry.path);
                                            } else {
                                                state.selected_recent.insert(entry.path.clone());
                                            }
                                        } else if card_act.open {
                                            actions.open_path = Some(entry.path.clone());
                                        }
                                    }
                                });
                                ui.add_space(card_gap);
                            }
                        }
                        HomeViewMode::List => {
                            let row_w = ui.available_width();
                            for entry in filtered {
                                let is_selected = state.selected_recent.contains(&entry.path);
                                let is_pinned =
                                    is_recent_view && pinned_files.contains(&entry.path);
                                let row_act = document_list_row(
                                    ui,
                                    pal,
                                    entry,
                                    row_w,
                                    is_en,
                                    is_recent_view,
                                    is_pinned,
                                    state.select_mode,
                                    is_selected,
                                    show_file_path,
                                );
                                if row_act.toggle_pin {
                                    actions.toggle_pin = Some(entry.path.clone());
                                } else if row_act.remove {
                                    state.selected_recent.remove(&entry.path);
                                    actions.remove_recent.push(entry.path.clone());
                                } else if row_act.toggle_select {
                                    if is_selected {
                                        state.selected_recent.remove(&entry.path);
                                    } else {
                                        state.selected_recent.insert(entry.path.clone());
                                    }
                                } else if row_act.open {
                                    actions.open_path = Some(entry.path.clone());
                                }
                                ui.add_space(6.0);
                            }
                        }
                    }
                });
        },
    );
}
