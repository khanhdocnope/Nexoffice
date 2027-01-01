//! UI block of NexHostState, split from lib.rs: UI rendering and dialogs.
use super::*;

impl NexHostState {
    pub fn render_ui(&mut self, ui: &mut egui::Ui) {
        self.render_ui_with_frame(ui, None);
    }

    pub fn render_ui_with_frame(&mut self, ui: &mut egui::Ui, frame: Option<&eframe::Frame>) {
        self.sync_theme(ui.ctx());
        fonts::ensure_ui_fonts(ui.ctx(), self.settings.ui_font, self.settings.ui_scale);
        scope_parent_frame(frame, || {
            let ctx = ui.ctx().clone();
            self.poll_saving(&ctx);
            self.handle_close_request(&ctx);
            self.handle_drops_and_shortcuts(&ctx, frame);

            self.poll_ocr_download(&ctx);
            let mut go_home = false;
            let mut select: Option<usize> = None;
            let mut close: Option<TabId> = None;
            let mut open_clicked = false;
            let mut add_folder_clicked = false;
            let mut remove_folder_idx: Option<usize> = None;
            let mut new_kind: Option<ModuleKind> = None;
            let mut open_recent: Option<PathBuf> = None;
            let mut remove_recent: Vec<PathBuf> = Vec::new();
            let mut clear_recent = false;
            let mut next_home_view: Option<HomeViewPref> = None;
            let mut next_lang: Option<HostLanguage> = None;
            let mut next_theme: Option<HostTheme> = None;
            let mut open_settings_modal = false;
            let is_en = self.effective_language() == "en";
            let txt = |vi: &'static str, en: &'static str| if is_en { en } else { vi };
            let showing_home = self.home_active || self.tabs.is_empty();

            // Toàn màn hình (trình chiếu Deck): ẩn thanh tab để slide chiếm trọn cửa sổ.
            let is_fullscreen = ui.ctx().input(|i| i.viewport().fullscreen == Some(true));
            // Thanh tab trên cùng kiểu pill bo tròn (Home | Tài liệu... + ... ⚙).
            let tab_bar_frame = tab_strip::bar_frame(ui.style());
            let tab_bar_resp = egui::Panel::top("nexoffice_tab_bar")
                .frame(if is_fullscreen {
                    egui::Frame::NONE
                } else {
                    tab_bar_frame
                })
                .show(ui, |ui| {
                    if is_fullscreen {
                        return;
                    }
                    ui.spacing_mut().interact_size.y = tab_strip::TAB_HEIGHT;
                    ui.spacing_mut().button_padding = egui::vec2(8.0, 4.0);
                    ui.visuals_mut().widgets.inactive.weak_bg_fill = egui::Color32::TRANSPARENT;

                    let labels: Vec<String> = self
                        .tabs
                        .iter()
                        .map(|tab| {
                            let title = tab.module.title();
                            let shown = if title.trim().is_empty() {
                                txt("Chưa đặt tên", "Untitled")
                            } else {
                                title
                            };
                            let dirty = if tab.module.is_dirty() { " •" } else { "" };
                            format!("{shown}{dirty}")
                        })
                        .collect();
                    let naturals: Vec<f32> = labels
                        .iter()
                        .map(|l| tab_strip::natural_width(ui, l))
                        .collect();

                    // Chừa chỗ cho Home, nút "+", cụm nút bên phải và các khoảng cách.
                    let right_reserve = if self.frameless { 295.0 } else { 177.0 };
                    let tabs_max_w = (ui.available_width() - right_reserve).max(120.0);
                    let act = if showing_home {
                        usize::MAX
                    } else {
                        self.active_index
                    };
                    let sel_w = naturals.get(act).copied().unwrap_or(0.0).min(200.0);
                    let others: Vec<f32> = naturals
                        .iter()
                        .enumerate()
                        .filter(|(i, _)| *i != act)
                        .map(|(_, w)| *w)
                        .collect();
                    let mut fitted = tab_strip::fit_widths(
                        &others,
                        (tabs_max_w - 12.0 - sel_w).max(tab_strip::MIN_WIDTH),
                        tab_strip::MIN_WIDTH,
                    )
                    .into_iter();
                    let widths: Vec<f32> = (0..naturals.len())
                        .map(|i| {
                            if i == act {
                                sel_w
                            } else {
                                fitted.next().unwrap_or(tab_strip::MIN_WIDTH)
                            }
                        })
                        .collect();
                    let total_tabs_w: f32 = if widths.is_empty() {
                        0.0
                    } else {
                        widths.iter().sum::<f32>() + (widths.len().saturating_sub(1) as f32) * 4.0
                    };
                    let strip_w = total_tabs_w.min(tabs_max_w);

                    // Chỉ cuộn tới tab đang chọn khi nó (hoặc số tab) thay đổi.
                    let reveal_id = ui.scope_id().with("nexoffice_tabs_reveal");
                    let now = (self.home_active, self.active_index, self.tabs.len());
                    let reveal =
                        ui.data(|d| d.get_temp::<(bool, usize, usize)>(reveal_id)) != Some(now);
                    ui.data_mut(|d| d.insert_temp(reveal_id, now));

                    ui.horizontal(|ui| {
                        ui.spacing_mut().item_spacing.x = 6.0;
                        if tab_strip::home_tab(ui, txt("Trang chủ", "Home"), showing_home) {
                            go_home = true;
                        }

                        if !self.tabs.is_empty() {
                            tab_strip::separator_tick(ui);
                            ui.allocate_ui_with_layout(
                                egui::vec2(strip_w, tab_strip::TAB_HEIGHT),
                                egui::Layout::left_to_right(egui::Align::Center),
                                |ui| {
                                    egui::ScrollArea::horizontal()
                                        .id_salt("nexoffice_tabs_scroll")
                                        .scroll_bar_visibility(
                                            egui::scroll_area::ScrollBarVisibility::AlwaysHidden,
                                        )
                                        .show(ui, |ui| {
                                            ui.horizontal(|ui| {
                                                ui.spacing_mut().item_spacing.x = 4.0;
                                                let pointer_x = ui
                                                    .input(|i| i.pointer.hover_pos())
                                                    .map(|p| p.x);
                                                let mut swap_req: Option<(usize, usize)> = None;
                                                let mut drag_done = false;
                                                for (idx, tab) in self.tabs.iter().enumerate() {
                                                    let selected =
                                                        !showing_home && idx == self.active_index;
                                                    let out = tab_strip::tab(
                                                        ui,
                                                        tab.id.0,
                                                        tab.module.kind(),
                                                        &labels[idx],
                                                        widths[idx],
                                                        selected,
                                                        self.dragging_tab == Some(tab.id),
                                                        selected && reveal,
                                                        txt("Đóng tab", "Close Tab"),
                                                    );
                                                    if out.drag_started {
                                                        self.dragging_tab = Some(tab.id);
                                                    }
                                                    if out.drag_stopped {
                                                        drag_done = true;
                                                    }
                                                    if let (Some(drag_id), Some(px)) =
                                                        (self.dragging_tab, pointer_x)
                                                        && drag_id != tab.id
                                                        && out.rect.x_range().contains(px)
                                                        && let Some(from) = self
                                                            .tabs
                                                            .iter()
                                                            .position(|t| t.id == drag_id)
                                                    {
                                                        let crossing_right =
                                                            from < idx && px > out.rect.center().x;
                                                        let crossing_left =
                                                            from > idx && px < out.rect.center().x;
                                                        if crossing_right || crossing_left {
                                                            swap_req = Some((from, idx));
                                                        }
                                                    }
                                                    if out.clicked {
                                                        select = Some(idx);
                                                    }
                                                    if out.middle_clicked || out.close_clicked {
                                                        close = Some(tab.id);
                                                    }
                                                }
                                                if let Some((from, to)) = swap_req {
                                                    self.move_tab(from, to);
                                                }
                                                if drag_done
                                                    || !ui.input(|i| i.pointer.primary_down())
                                                {
                                                    self.dragging_tab = None;
                                                }
                                            });
                                        });
                                },
                            );
                            tab_strip::separator_tick(ui);
                        }

                        let plus_resp = tab_strip::plus_button(
                            ui,
                            txt(
                                "Mở tệp hoặc tạo tài liệu mới",
                                "Open a file or create a new document",
                            ),
                        );
                        egui::Popup::menu(&plus_resp).show(|ui| {
                            ui.set_min_width(176.0);
                            ui.spacing_mut().button_padding = egui::vec2(12.0, 6.0);
                            ui.spacing_mut().item_spacing.y = 2.0;
                            for kind in [
                                ModuleKind::Word,
                                ModuleKind::Sheet,
                                ModuleKind::Deck,
                                ModuleKind::Pdf,
                            ] {
                                let enabled = self.has_blank_creator(kind);
                                if ui
                                    .add_enabled(
                                        enabled,
                                        egui::Button::new(tab_strip::short_new_label(kind, is_en)),
                                    )
                                    .clicked()
                                {
                                    new_kind = Some(kind);
                                    ui.close();
                                }
                            }
                            if self.picker.is_some() || !self.recent_files.is_empty() {
                                ui.separator();
                            }
                            if self.picker.is_some()
                                && ui
                                    .button(txt("Mở tệp... (Ctrl+O)", "Open file... (Ctrl+O)"))
                                    .clicked()
                            {
                                open_clicked = true;
                                ui.close();
                            }
                            if !self.recent_files.is_empty() {
                                ui.menu_button(txt("Gần đây", "Recent"), |ui| {
                                    for path in &self.recent_files {
                                        let label = path
                                            .file_name()
                                            .and_then(std::ffi::OsStr::to_str)
                                            .map(str::to_string)
                                            .unwrap_or_else(|| path.display().to_string());
                                        let btn = ui.button(label);
                                        let btn = if self.settings.show_file_path {
                                            btn.on_hover_text(path.display().to_string())
                                        } else {
                                            btn
                                        };
                                        if btn.clicked() {
                                            open_recent = Some(path.clone());
                                            ui.close();
                                        }
                                    }
                                });
                            }
                        });

                        let is_maximized = ctx.input(|i| i.viewport().maximized.unwrap_or(false));
                        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                            if self.frameless {
                                tab_strip::window_controls(ui, is_maximized, is_en);
                                tab_strip::separator_tick(ui);
                            }
                            if !showing_home {
                                let gear_resp =
                                    tab_strip::gear_button(ui, txt("Cài đặt", "Settings"));
                                if ui
                                    .selectable_label(self.ai.open, txt("Hỏi AI", "Ask AI"))
                                    .on_hover_text("Ctrl+Shift+A")
                                    .clicked()
                                {
                                    self.ai.open = !self.ai.open;
                                }
                                egui::Popup::menu(&gear_resp).show(|ui| {
                                    ui.set_min_width(232.0);
                                    if ui
                                        .button(txt(
                                            "Cài đặt chi tiết... (Ctrl+,)",
                                            "Settings... (Ctrl+,)",
                                        ))
                                        .clicked()
                                    {
                                        open_settings_modal = true;
                                        ui.close();
                                    }
                                    ui.separator();
                                    ui.menu_button(
                                        match self.settings.language {
                                            HostLanguage::Auto => {
                                                txt("Ngôn ngữ: Tự động", "Language: Auto")
                                            }
                                            HostLanguage::Vi => {
                                                txt("Ngôn ngữ: Tiếng Việt", "Language: VI")
                                            }
                                            HostLanguage::En => {
                                                txt("Ngôn ngữ: English", "Language: EN")
                                            }
                                        },
                                        |ui| {
                                            for (choice, vi, en) in [
                                                (
                                                    HostLanguage::Auto,
                                                    "Tự động (Windows)",
                                                    "Auto (System)",
                                                ),
                                                (
                                                    HostLanguage::Vi,
                                                    "Tiếng Việt (VI)",
                                                    "Tiếng Việt (VI)",
                                                ),
                                                (HostLanguage::En, "English (EN)", "English (EN)"),
                                            ] {
                                                if ui
                                                    .selectable_label(
                                                        self.settings.language == choice,
                                                        txt(vi, en),
                                                    )
                                                    .clicked()
                                                {
                                                    next_lang = Some(choice);
                                                    ui.close();
                                                }
                                            }
                                        },
                                    );
                                    ui.menu_button(
                                        match self.settings.theme {
                                            HostTheme::System => {
                                                txt("Giao diện: Theo hệ thống", "Theme: System")
                                            }
                                            HostTheme::Light => {
                                                txt("Giao diện: Sáng", "Theme: Light")
                                            }
                                            HostTheme::Dark => txt("Giao diện: Tối", "Theme: Dark"),
                                        },
                                        |ui| {
                                            for (choice, vi, en) in [
                                                (HostTheme::System, "Theo hệ thống", "System"),
                                                (HostTheme::Light, "Sáng", "Light"),
                                                (HostTheme::Dark, "Tối", "Dark"),
                                            ] {
                                                if ui
                                                    .selectable_label(
                                                        self.settings.theme == choice,
                                                        txt(vi, en),
                                                    )
                                                    .clicked()
                                                {
                                                    next_theme = Some(choice);
                                                    ui.close();
                                                }
                                            }
                                        },
                                    );
                                    if self.ocr_installer.is_some() {
                                        ui.separator();
                                        if ui
                                            .button(txt(
                                                "Cài mô hình OCR (PDF)...",
                                                "Install PDF OCR Models...",
                                            ))
                                            .clicked()
                                        {
                                            self.ocr_modal_open = true;
                                            ui.close();
                                        }
                                    }
                                    if !self.recent_files.is_empty() {
                                        ui.separator();
                                        if ui
                                            .button(txt(
                                                "Xóa danh sách gần đây",
                                                "Clear recent files",
                                            ))
                                            .clicked()
                                        {
                                            clear_recent = true;
                                            ui.close();
                                        }
                                    }
                                });
                            }
                            if self.frameless {
                                let drag_rect = ui.available_rect_before_wrap();
                                if drag_rect.width() > 4.0 {
                                    let drag_resp = ui.interact(
                                        drag_rect,
                                        ui.make_persistent_id("nex_titlebar_drag"),
                                        egui::Sense::click_and_drag(),
                                    );
                                    if drag_resp.drag_started_by(egui::PointerButton::Primary) {
                                        ctx.send_viewport_cmd(egui::ViewportCommand::StartDrag);
                                    } else if drag_resp
                                        .double_clicked_by(egui::PointerButton::Primary)
                                    {
                                        ctx.send_viewport_cmd(egui::ViewportCommand::Maximized(
                                            !is_maximized,
                                        ));
                                    }
                                }
                            }
                        });
                    });
                });
            if is_fullscreen {
                self.tab_bar_rect = None;
            } else {
                let bar_rect = tab_bar_resp.response.rect;
                ui.painter().line_segment(
                    [bar_rect.left_bottom(), bar_rect.right_bottom()],
                    egui::Stroke::new(1.0, tab_strip::bar_border(ui.visuals().dark_mode)),
                );
                self.tab_bar_rect = Some(bar_rect);
            }

            if !showing_home && !is_fullscreen {
                let ctrl_shift = egui::Modifiers::COMMAND | egui::Modifiers::SHIFT;
                if ctx.input_mut(|i| i.consume_key(ctrl_shift, egui::Key::A)) {
                    self.ai.open = !self.ai.open;
                }
                self.show_ai_panel(ui);
            }

            let mut notice_dismissed = false;
            if let Some(text) = &self.notice {
                egui::Panel::bottom("nexoffice_notice").show(ui, |ui| {
                    ui.horizontal(|ui| {
                        ui.label(text.as_str());
                        if ui.button(txt("Đóng", "Close")).clicked() {
                            notice_dismissed = true;
                        }
                    });
                });
            }
            if notice_dismissed {
                self.notice = None;
            }

            // Mờ dần khi đổi giữa Home và các tab (key 0 = Home, còn lại = id tab + 1)
            let view_key = if showing_home {
                0
            } else {
                self.tabs.get(self.active_index).map_or(0, |t| t.id.0 + 1)
            };
            let view_fade = motion::fade_progress(&ctx, "view", view_key);
            egui::CentralPanel::default()
                .frame(egui::Frame::central_panel(ui.style()).inner_margin(egui::Margin::ZERO))
                .show(ui, |ui| {
                    if showing_home {
                        let picker_available = self.picker.is_some();
                        let folder_picker_available = self.folder_picker.is_some();
                        let blank_creators = &self.blank_creators;
                        let home_actions = home_view::render_home_view(
                            ui,
                            &mut self.home,
                            &self.recent_files,
                            &self.pinned_files,
                            picker_available,
                            folder_picker_available,
                            |kind| blank_creators.contains_key(&kind),
                            is_en,
                            self.settings.show_file_path,
                        );
                        if let Some(path) = home_actions.toggle_pin {
                            self.toggle_pin_recent(&path);
                        }
                        if let Some(path) = home_actions.open_path {
                            open_recent = Some(path);
                        }
                        if home_actions.open_picker {
                            open_clicked = true;
                        }
                        if let Some(kind) = home_actions.new_kind {
                            new_kind = Some(kind);
                        }
                        if home_actions.add_folder {
                            add_folder_clicked = true;
                        }
                        if let Some(idx) = home_actions.remove_folder {
                            remove_folder_idx = Some(idx);
                        }
                        if !home_actions.remove_recent.is_empty() {
                            remove_recent = home_actions.remove_recent;
                        }
                        if home_actions.clear_recent {
                            clear_recent = true;
                        }
                        if home_actions.open_settings {
                            open_settings_modal = true;
                        }
                        if let Some(view) = home_actions.view_mode_changed {
                            next_home_view = Some(view);
                        }
                    } else if let Some(tab) = self.tabs.get_mut(self.active_index) {
                        tab.module.set_parent_frame(frame);
                        // Phân vùng egui::Id theo TabId để tránh đụng Id giữa các module
                        ui.push_id(tab.id.0, |ui| {
                            tab.module.ui(ui);
                        });
                    }
                    // Màn che mờ dần phủ lên nội dung (module tự vẽ nên không thể đổi độ mờ trực tiếp)
                    let cover = (1.0 - view_fade) * 0.9;
                    if cover > 0.01 {
                        ui.painter().rect_filled(
                            ui.max_rect(),
                            egui::CornerRadius::ZERO,
                            ui.visuals().panel_fill.gamma_multiply(cover),
                        );
                    }
                });

            if let Some(choice) = next_lang {
                self.set_language(&ctx, choice);
            }
            if let Some(theme) = next_theme {
                let mut next = self.settings.clone();
                next.theme = theme;
                self.apply_settings(&ctx, next);
            }
            if open_settings_modal {
                self.open_settings_modal();
            }

            if go_home {
                self.home_active = true;
            }
            if let Some(idx) = select {
                self.select_tab(idx);
            }
            if let Some(id) = close {
                self.request_close_tab(id);
            }
            if open_clicked {
                self.trigger_open_picker(&ctx, frame);
            }
            if add_folder_clicked {
                self.trigger_add_folder(frame);
            }
            if let Some(idx) = remove_folder_idx
                && self.home.remove_folder(idx)
                && let Some(ref data_dir) = self.data_dir
            {
                let _ = persistence::save_folders(data_dir, &self.home.folders);
            }
            if let Some(kind) = new_kind
                && let Err(e) = self.new_blank(&ctx, kind)
            {
                self.notice = Some(e);
            }
            if let Some(path) = open_recent {
                self.open_path_or_notice(&ctx, &path);
            }
            if !remove_recent.is_empty() {
                self.remove_recent_paths(&remove_recent);
            }
            if clear_recent {
                self.clear_recent_files();
            }
            if let Some(view) = next_home_view {
                self.settings.home_view = view;
                if let Some(ref data_dir) = self.data_dir {
                    let _ = persistence::save_settings_to(data_dir, &self.settings);
                }
            }
            self.show_settings_modal(&ctx, frame);
            self.show_command_palette(&ctx, frame);
            self.show_close_prompt(&ctx);
            self.show_missing_file_modal(&ctx);
            self.show_ocr_install_modal(&ctx, frame);
            if self.frameless && !ctx.input(|i| i.viewport().maximized.unwrap_or(false)) {
                tab_strip::window_resize_handles(&ctx);
            }
            self.sync_window_title(&ctx);
        });
    }

    pub(crate) fn show_settings_modal(
        &mut self,
        ctx: &egui::Context,
        frame: Option<&eframe::Frame>,
    ) {
        if !self.settings_modal.open {
            motion::reset(ctx, "settings_open");
            return;
        }
        let is_en = self.effective_language() == "en";
        let ocr_installed = self.settings_modal.ocr_installed;
        let modal_actions = settings_modal::show_settings_modal(
            ctx,
            &mut self.settings_modal,
            settings_modal::SettingsContext {
                settings: &self.settings,
                recent_count: self.recent_files.len(),
                folders: &self.home.folders,
                data_dir: self.data_dir.as_ref(),
                has_folder_picker: self.folder_picker.is_some(),
                has_ocr: self.ocr_installer.is_some() || self.ocr_downloader.is_some(),
                ocr_busy: self.ocr_rx.is_some(),
                ocr_installed,
                has_ocr_models_dir: self.ocr_models_dir.is_some()
                    && self.shell_integration.is_some(),
                has_shell_integration: self.shell_integration.is_some(),
                is_en,
            },
            &mut self.ai,
        );
        if modal_actions.close {
            self.settings_modal.open = false;
        }
        if let Some(next) = modal_actions.next_settings {
            self.apply_settings(ctx, next);
        }
        if modal_actions.clear_recent {
            self.clear_recent_files();
        }
        if modal_actions.add_folder {
            self.trigger_add_folder(frame);
        }
        if let Some(idx) = modal_actions.remove_folder
            && self.home.remove_folder(idx)
            && let Some(ref data_dir) = self.data_dir
        {
            let _ = persistence::save_folders(data_dir, &self.home.folders);
        }
        if let Some(action) = modal_actions.ocr_action {
            self.trigger_ocr_action(ctx, action, frame);
        }
        if modal_actions.open_ocr_models_dir
            && let (Some(shell), Some(dir)) = (
                self.shell_integration.as_ref(),
                self.ocr_models_dir.as_ref(),
            )
            && let Err(msg) = shell.open_data_dir(dir)
        {
            self.notice = Some(msg.clone());
            self.settings_modal.ocr_status = Some(Err(msg));
        }
        if modal_actions.refresh_shell_status
            && let Some(shell) = self.shell_integration.as_ref()
        {
            self.settings_modal.open_with_registered = Some(shell.is_open_with_registered());
        }
        if modal_actions.register_open_with
            && let Some(shell) = self.shell_integration.as_ref()
        {
            match shell.register_open_with() {
                Ok(msg) => {
                    self.settings_modal.open_with_registered = Some(true);
                    self.notice = Some(msg);
                }
                Err(msg) => self.notice = Some(msg),
            }
        }
        if modal_actions.unregister_open_with
            && let Some(shell) = self.shell_integration.as_ref()
        {
            match shell.unregister_open_with() {
                Ok(msg) => {
                    self.settings_modal.open_with_registered = Some(false);
                    self.notice = Some(msg);
                }
                Err(msg) => self.notice = Some(msg),
            }
        }
        if modal_actions.open_data_dir
            && let (Some(shell), Some(dir)) =
                (self.shell_integration.as_ref(), self.data_dir.as_ref())
            && let Err(msg) = shell.open_data_dir(dir)
        {
            self.notice = Some(msg);
        }
    }

    pub(crate) fn show_command_palette(
        &mut self,
        ctx: &egui::Context,
        frame: Option<&eframe::Frame>,
    ) {
        if !self.command_palette.open {
            motion::reset(ctx, "cmd_palette_open");
            return;
        }
        let open_tabs: Vec<(ModuleKind, String)> = self
            .tabs
            .iter()
            .map(|t| (t.module.kind(), t.module.title().to_string()))
            .collect();
        let is_dark = ctx.global_style().visuals.dark_mode;
        let is_en = self.effective_language() == "en";
        let can_export_pdf = self.tabs.get(self.active_index).is_some_and(|t| {
            !matches!(t.module.kind(), ModuleKind::Pdf) && t.module.file_path().is_some()
        });
        let action = command_palette::show(
            ctx,
            &mut self.command_palette,
            command_palette::PaletteInput {
                open_tabs: &open_tabs,
                pinned_files: &self.pinned_files,
                recent_files: &self.recent_files,
                folders: &self.home.folders,
                can_open_picker: self.picker.is_some(),
                can_reopen_closed: !self.closed_tabs.is_empty(),
                can_export_pdf,
                is_dark,
                is_en,
            },
        );
        let Some(action) = action else {
            return;
        };
        match action {
            command_palette::PaletteAction::GoHome => self.home_active = true,
            command_palette::PaletteAction::SelectTab(idx) => self.select_tab(idx),
            command_palette::PaletteAction::OpenFile(path) => {
                self.open_path_or_notice(ctx, &path);
            }
            command_palette::PaletteAction::OpenFolder(idx) => {
                self.home_active = true;
                self.home.source = home_view::HomeSource::Folder(idx);
            }
            command_palette::PaletteAction::OpenPicker => self.trigger_open_picker(ctx, frame),
            command_palette::PaletteAction::NewBlank(kind) => {
                if let Err(e) = self.new_blank(ctx, kind) {
                    self.notice = Some(e);
                }
            }
            command_palette::PaletteAction::ToggleTheme => {
                let mut next = self.settings.clone();
                next.theme = if is_dark {
                    HostTheme::Light
                } else {
                    HostTheme::Dark
                };
                self.apply_settings(ctx, next);
            }
            command_palette::PaletteAction::OpenSettings => self.open_settings_modal(),
            command_palette::PaletteAction::ReopenClosedTab => {
                if let Err(e) = self.reopen_last_closed_tab(ctx) {
                    self.notice = Some(e);
                }
            }
            command_palette::PaletteAction::ExportPdf => {
                self.export_active_pdf(ctx);
            }
        }
    }

    fn export_active_pdf(&mut self, ctx: &egui::Context) {
        let is_en = self.effective_language() == "en";
        let txt = |vi: &'static str, en: &'static str| if is_en { en } else { vi };
        let src = self
            .tabs
            .get(self.active_index)
            .and_then(|t| t.module.file_path().map(|p| p.to_path_buf()));
        let Some(src) = src else {
            self.notice = Some(if self.tabs.is_empty() {
                txt(
                    "Chưa có tài liệu đang mở để xuất PDF.",
                    "No open document to export.",
                )
                .to_string()
            } else {
                txt(
                    "Hãy lưu tài liệu trước khi xuất PDF.",
                    "Save the document before exporting to PDF.",
                )
                .to_string()
            });
            return;
        };
        let dest = src.with_extension("pdf");
        let Some(tab) = self.tabs.get_mut(self.active_index) else {
            return;
        };
        match tab.module.export_pdf(ctx, &dest) {
            SaveOutcome::Saved => {
                self.notice = Some(format!(
                    "{}: {}",
                    txt("Đã xuất PDF", "Exported PDF"),
                    dest.display()
                ));
            }
            SaveOutcome::Pending => {
                self.notice = Some(txt("Đang xuất PDF...", "Exporting PDF...").to_string());
            }
            SaveOutcome::Failed(msg) => {
                self.notice = Some(format!(
                    "{}: {msg}",
                    txt("Xuất PDF thất bại", "PDF export failed")
                ));
            }
        }
    }

    pub fn request_close_tab(&mut self, id: TabId) -> bool {
        let Some(pos) = self.tabs.iter().position(|t| t.id == id) else {
            return false;
        };
        let decision = match self.tabs.get_mut(pos) {
            Some(tab) => tab.module.request_close(),
            None => return false,
        };
        match decision {
            CloseDecision::Allow => {
                self.remove_tab_at(pos);
                true
            }
            CloseDecision::HoldForPrompt => {
                self.pending_close = Some(id);
                false
            }
        }
    }

    /// Đóng tab không hỏi (sau khi đã lưu, hoặc người dùng chọn "Không lưu").
    pub fn force_close_tab(&mut self, id: TabId) {
        if let Some(pos) = self.tabs.iter().position(|t| t.id == id) {
            self.remove_tab_at(pos);
        }
    }

    pub(crate) fn remove_tab_at(&mut self, pos: usize) {
        let removed_tab = self.tabs.remove(pos);
        let removed = removed_tab.id;
        if let Some(path) = removed_tab.module.file_path() {
            let pb = path.to_path_buf();
            self.closed_tabs.retain(|p| p != &pb);
            self.closed_tabs.push(pb);
            if self.closed_tabs.len() > 10 {
                self.closed_tabs.remove(0);
            }
        }
        if self.pending_close == Some(removed) {
            self.pending_close = None;
        }
        if self.pending_save_recent == Some(removed) {
            self.pending_save_recent = None;
        }
        if self.active_index >= self.tabs.len() {
            self.active_index = self.tabs.len().saturating_sub(1);
        }
        if self.tabs.is_empty() {
            self.home_active = true;
        }
        let _ = self.save_session();
        // Đóng sạch: dọn thư mục recovery riêng của tab đã đóng. Tiến trình đã bị giết
        // (crash) không qua đây nên bản sao chưa khôi phục vẫn còn nguyên trên đĩa.
        let TabEntry {
            module,
            recovery_dir,
            recovery_lock,
            recovery_adopted,
            ..
        } = removed_tab;
        drop(module);
        if let Some(dir) = recovery_dir {
            crate::recovery::release(&dir, recovery_lock, recovery_adopted);
        }
    }

    pub(crate) fn persist_recent_and_session(&self) {
        if self.suppress_session_save {
            return;
        }
        let Some(ref dir) = self.data_dir else {
            return;
        };
        let _ = persistence::save_recent_to(dir, &self.recent_files);
        let _ = persistence::save_session_to(dir, &self.session_snapshot());
    }

    pub(crate) fn save_then_close(&mut self, id: TabId, ctx: &egui::Context) {
        let outcome = match self.tabs.iter_mut().find(|t| t.id == id) {
            Some(tab) => {
                if tab.module.file_path().is_none() {
                    tab.module.save_as(ctx)
                } else {
                    tab.module.save(ctx)
                }
            }
            None => return,
        };
        match outcome {
            SaveOutcome::Saved => {
                if let Some(path) = self
                    .tabs
                    .iter()
                    .find(|t| t.id == id)
                    .and_then(|t| t.module.file_path())
                    .map(Path::to_path_buf)
                {
                    persistence::record_recent_path(&mut self.recent_files, &path);
                }
                self.force_close_tab(id);
                self.advance_quit(ctx);
            }
            SaveOutcome::Pending => {
                self.pending_close = None;
                self.saving = Some(id);
                self.saving_idle = 0;
            }
            SaveOutcome::Failed(e) => {
                self.notice = Some(e);
                self.quit_pending = false;
            }
        }
    }

    /// Theo dõi tab đang chờ Save As: xong thì đóng, người dùng hủy hộp thoại thì thôi.
    pub(crate) fn poll_saving(&mut self, ctx: &egui::Context) {
        if let Some(id) = self.pending_save_recent {
            let done = self.tabs.iter().find(|t| t.id == id).map(|t| {
                (
                    t.module.save_pending(),
                    t.module.file_path().map(Path::to_path_buf),
                )
            });
            match done {
                None => self.pending_save_recent = None,
                Some((true, _)) => {}
                Some((false, maybe_path)) => {
                    self.pending_save_recent = None;
                    if let Some(path) = maybe_path {
                        persistence::record_recent_path(&mut self.recent_files, &path);
                        self.persist_recent_and_session();
                    }
                }
            }
        }

        let Some(id) = self.saving else { return };
        let state = self.tabs.iter().find(|t| t.id == id).map(|t| {
            (
                t.module.is_dirty(),
                t.module.save_pending(),
                t.module.file_path().map(Path::to_path_buf),
            )
        });
        match state {
            None => self.saving = None,
            Some((false, _, maybe_path)) => {
                self.saving = None;
                if let Some(path) = maybe_path {
                    persistence::record_recent_path(&mut self.recent_files, &path);
                }
                self.force_close_tab(id);
                self.advance_quit(ctx);
            }
            Some((true, true, _)) => self.saving_idle = 0,
            Some((true, false, _)) => {
                // Vài khung hình chờ: câu trả lời của hộp thoại có thể chưa kịp thành lệnh lưu.
                self.saving_idle = self.saving_idle.saturating_add(1);
                if self.saving_idle >= 5 {
                    self.saving = None;
                    self.quit_pending = false;
                }
            }
        }
    }

    /// Cửa sổ chính bị yêu cầu đóng: còn tab chưa lưu thì hỏi lần lượt trước khi thoát.
    pub(crate) fn handle_close_request(&mut self, ctx: &egui::Context) {
        if self.quit_allowed || !ctx.input(|i| i.viewport().close_requested()) {
            return;
        }
        if self.tabs.iter().any(|t| t.module.is_dirty()) {
            ctx.send_viewport_cmd(egui::ViewportCommand::CancelClose);
            // Đánh thức và đưa cửa sổ lên trước để hộp thoại "Lưu thay đổi?" luôn hiện rõ
            // kể cả khi người dùng bấm đóng từ taskbar lúc cửa sổ đang thu nhỏ/ẩn.
            ctx.send_viewport_cmd(egui::ViewportCommand::Minimized(false));
            ctx.send_viewport_cmd(egui::ViewportCommand::Focus);
            ctx.send_viewport_cmd(egui::ViewportCommand::RequestUserAttention(
                egui::UserAttentionType::Critical,
            ));
            ctx.request_repaint();
            let prompt_before = self.pending_close;
            self.quit_pending = true;
            self.advance_quit(ctx);
            // Bấm X lần nữa khi hộp thoại đang mở: hộp vẫn là cái cũ nên phát lại tiếng.
            if prompt_before.is_some() && self.pending_close == prompt_before {
                modals::play_close_prompt_sound();
            }
        }
    }

    /// Đang thoát: hỏi tab dirty kế tiếp, hết thì đóng cửa sổ.
    pub(crate) fn advance_quit(&mut self, ctx: &egui::Context) {
        if !self.quit_pending {
            return;
        }
        let next = self.tabs.iter().position(|t| t.module.is_dirty());
        match next.and_then(|pos| self.tabs.get(pos).map(|t| (pos, t.id))) {
            Some((pos, id)) => {
                self.active_index = pos;
                self.home_active = false;
                self.pending_close = Some(id);
            }
            None => {
                self.quit_pending = false;
                self.quit_allowed = true;
                ctx.send_viewport_cmd(egui::ViewportCommand::Close);
            }
        }
    }

    pub fn pending_close_id(&self) -> Option<TabId> {
        self.pending_close
    }

    /// Trả về `true` đúng một lần cho mỗi lần prompt của tab `id` hiện lên (để phát tiếng).
    pub(crate) fn should_play_close_prompt_sound(&mut self, id: TabId) -> bool {
        if self.close_prompt_sound_for == Some(id) {
            return false;
        }
        self.close_prompt_sound_for = Some(id);
        true
    }

    pub fn last_notice(&self) -> Option<&str> {
        self.notice.as_deref()
    }

    pub fn open_paths(&self) -> Vec<PathBuf> {
        self.tabs
            .iter()
            .filter_map(|t| t.module.file_path().map(Path::to_path_buf))
            .collect()
    }
}
