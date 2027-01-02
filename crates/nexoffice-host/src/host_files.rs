//! File open/save, shortcuts and runtime logic block of NexHostState, split from lib.rs.
use super::*;

impl NexHostState {
    /// Mở tệp: định tuyến theo phần mở rộng, kích hoạt lại tab nếu tệp đã mở.
    pub fn open_path(&mut self, ctx: &egui::Context, path: &Path) -> Result<TabId, String> {
        let kind = Self::route_extension(path)
            .ok_or_else(|| format!("Không hỗ trợ định dạng tệp: {}", path.display()))?;
        if let Some(pos) = self
            .tabs
            .iter()
            .position(|t| t.module.file_path() == Some(path))
        {
            self.active_index = pos;
            self.home_active = false;
            persistence::record_recent_path(&mut self.recent_files, path);
            self.persist_recent_and_session();
            if let Some(tab) = self.tabs.get(pos) {
                return Ok(tab.id);
            }
        }
        let id = self.alloc_tab_id();
        let recovery_dir = self.prepare_recovery_dir(kind, id);
        let module = {
            let opener = self
                .openers
                .get(&kind)
                .ok_or_else(|| format!("Chưa gắn module {kind:?} vào host"))?;
            match opener(ctx, path, recovery_dir.as_deref()) {
                Ok(module) => module,
                Err(err) => {
                    if let Some(dir) = recovery_dir.as_ref() {
                        let _ = std::fs::remove_dir_all(dir);
                    }
                    return Err(err);
                }
            }
        };
        persistence::record_recent_path(&mut self.recent_files, path);
        Ok(self.open_tab_with_id(id, module, recovery_dir))
    }

    /// Mở tệp và ghi lỗi vào thanh thông báo của host thay vì nuốt lỗi.
    pub fn open_path_or_notice(&mut self, ctx: &egui::Context, path: &Path) -> Option<TabId> {
        match self.open_path(ctx, path) {
            Ok(id) => Some(id),
            Err(err) => {
                if !path.exists() && self.recent_files.iter().any(|p| p == path) {
                    self.remove_recent_paths(&[path.to_path_buf()]);
                    self.home.invalidate_thumbnail(path);
                    self.missing_file_modal = Some(path.to_path_buf());
                } else {
                    self.notice = Some(err);
                }
                None
            }
        }
    }

    pub fn route_extension(path: &Path) -> Option<ModuleKind> {
        let ext = path.extension()?.to_str()?.to_ascii_lowercase();
        match ext.as_str() {
            "xlsx" | "xlsm" | "xls" | "ods" | "csv" => Some(ModuleKind::Sheet),
            "pptx" | "ppt" | "odp" => Some(ModuleKind::Deck),
            "docx" | "doc" | "rtf" | "md" | "odt" => Some(ModuleKind::Word),
            "pdf" => Some(ModuleKind::Pdf),
            _ => None,
        }
    }

    /// Chạy `logic` cho tab đang hiển thị ở mọi khung hình; với tab nền chỉ chạy khi
    /// `needs_background_logic()` hoặc đang chờ hộp thoại lưu (`save_pending()`).
    pub fn run_logic_all(&mut self, ctx: &egui::Context) {
        self.run_logic_with_frame(ctx, None);
    }

    /// Như `run_logic_all`, đồng thời gắn `frame` làm cửa sổ cha trong suốt lượt `logic`.
    pub fn run_logic_with_frame(&mut self, ctx: &egui::Context, frame: Option<&eframe::Frame>) {
        let active = self.active_index;
        scope_parent_frame(frame, || {
            for (idx, tab) in self.tabs.iter_mut().enumerate() {
                if idx == active || tab.module.needs_background_logic() || tab.module.save_pending()
                {
                    tab.module.set_parent_frame(frame);
                    tab.module.logic(ctx);
                }
            }
        });
    }

    /// Quy tắc định tuyến kéo-thả tệp:
    /// Host chỉ tiêu thụ `raw.dropped_files` để mở tab mới khi:
    /// 1) chưa có tab nào mở, HOẶC
    /// 2) con trỏ nằm trên vùng thanh tab (`tab_bar_rect`), HOẶC
    /// 3) tab đang hiển thị trả về `accepts_dropped_files() == false`.
    ///    Ngược lại, `raw.dropped_files` được giữ nguyên để `active_tab.module.raw_input_hook` xử lý.
    pub fn raw_input_hook(&mut self, ctx: &egui::Context, raw: &mut egui::RawInput) {
        let pointer_pos = raw
            .events
            .iter()
            .rev()
            .find_map(|event| match event {
                egui::Event::PointerMoved(pos) => Some(*pos),
                _ => None,
            })
            .or_else(|| ctx.pointer_latest_pos());
        let over_tab_bar = match (self.tab_bar_rect, pointer_pos) {
            (Some(rect), Some(pos)) => rect.contains(pos),
            _ => false,
        };
        let active_accepts = self
            .tabs
            .get(self.active_index)
            .is_some_and(|t| t.module.accepts_dropped_files());
        if self.tabs.is_empty() || over_tab_bar || !active_accepts {
            for file in std::mem::take(&mut raw.dropped_files) {
                let path = file.path();
                if !path.as_os_str().is_empty() {
                    self.pending_drops.push(path.to_path_buf());
                }
            }
        }
        if let Some(tab) = self.tabs.get_mut(self.active_index) {
            tab.module.raw_input_hook(ctx, raw);
        }
    }

    /// Lưu tab đang hiển thị (Ctrl+S). Nếu chưa có đường dẫn tệp thì gọi `save_as`.
    pub fn save_active(&mut self, ctx: &egui::Context) {
        let Some(tab) = self.tabs.get_mut(self.active_index) else {
            return;
        };
        let id = tab.id;
        let outcome = if tab.module.file_path().is_none() {
            tab.module.save_as(ctx)
        } else {
            tab.module.save(ctx)
        };
        self.handle_active_save_outcome(id, outcome);
    }

    /// Lưu tab đang hiển thị sang một tệp mới (Lưu thành... / Ctrl+Shift+S).
    pub fn save_as_active(&mut self, ctx: &egui::Context) {
        let Some(tab) = self.tabs.get_mut(self.active_index) else {
            return;
        };
        let id = tab.id;
        let outcome = tab.module.save_as(ctx);
        self.handle_active_save_outcome(id, outcome);
    }

    fn handle_active_save_outcome(&mut self, id: TabId, outcome: SaveOutcome) {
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
                    self.persist_recent_and_session();
                }
            }
            SaveOutcome::Pending => {
                self.pending_save_recent = Some(id);
            }
            SaveOutcome::Failed(e) => {
                self.notice = Some(e);
            }
        }
    }

    pub(crate) fn trigger_open_picker(
        &mut self,
        ctx: &egui::Context,
        frame: Option<&eframe::Frame>,
    ) {
        let picked = self.picker.as_ref().and_then(|pick| pick(frame));
        if let Some(path) = picked {
            self.open_path_or_notice(ctx, &path);
        }
    }

    pub(crate) fn trigger_add_folder(&mut self, frame: Option<&eframe::Frame>) {
        let picked = self.folder_picker.as_ref().and_then(|pick| pick(frame));
        if let Some(dir) = picked
            && self.home.add_folder(dir)
            && let Some(ref data_dir) = self.data_dir
        {
            let _ = persistence::save_folders(data_dir, &self.home.folders);
        }
    }

    pub(crate) fn handle_drops_and_shortcuts(
        &mut self,
        ctx: &egui::Context,
        frame: Option<&eframe::Frame>,
    ) {
        for path in std::mem::take(&mut self.pending_drops) {
            self.open_path_or_notice(ctx, &path);
        }
        let open = egui::KeyboardShortcut::new(egui::Modifiers::COMMAND, egui::Key::O);
        let close = egui::KeyboardShortcut::new(egui::Modifiers::COMMAND, egui::Key::W);
        let save_as = egui::KeyboardShortcut::new(
            egui::Modifiers::COMMAND | egui::Modifiers::SHIFT,
            egui::Key::S,
        );
        let save = egui::KeyboardShortcut::new(egui::Modifiers::COMMAND, egui::Key::S);
        let prev_tab = egui::KeyboardShortcut::new(
            egui::Modifiers::COMMAND | egui::Modifiers::SHIFT,
            egui::Key::Tab,
        );
        let next_tab = egui::KeyboardShortcut::new(egui::Modifiers::COMMAND, egui::Key::Tab);

        let settings_key = egui::KeyboardShortcut::new(egui::Modifiers::COMMAND, egui::Key::Comma);
        let cmd_k = egui::KeyboardShortcut::new(egui::Modifiers::COMMAND, egui::Key::K);
        let cmd_p = egui::KeyboardShortcut::new(egui::Modifiers::COMMAND, egui::Key::P);
        let reopen_key = egui::KeyboardShortcut::new(
            egui::Modifiers::COMMAND | egui::Modifiers::SHIFT,
            egui::Key::T,
        );
        if ctx.input_mut(|i| i.consume_shortcut(&settings_key)) {
            self.command_palette.close();
            if self.settings_modal.open {
                self.settings_modal.open = false;
            } else {
                self.open_settings_modal();
            }
        }
        if !self.settings_modal.open
            && ctx.input_mut(|i| i.consume_shortcut(&cmd_k) || i.consume_shortcut(&cmd_p))
        {
            self.command_palette.toggle();
        }
        if self.settings_modal.open || self.command_palette.open {
            return;
        }
        if ctx.input_mut(|i| i.consume_shortcut(&reopen_key))
            && let Err(e) = self.reopen_last_closed_tab(ctx)
        {
            self.notice = Some(e);
        }
        if ctx.input_mut(|i| i.consume_shortcut(&open)) {
            self.trigger_open_picker(ctx, frame);
        }
        if ctx.input_mut(|i| i.consume_shortcut(&close))
            && !self.home_active
            && let Some(id) = self.active_tab().map(|t| t.id)
        {
            self.request_close_tab(id);
        }
        if ctx.input_mut(|i| i.consume_shortcut(&prev_tab)) {
            self.cycle_tab(false);
        } else if ctx.input_mut(|i| i.consume_shortcut(&next_tab)) {
            self.cycle_tab(true);
        }
        if !self.home_active {
            if ctx.input_mut(|i| i.consume_shortcut(&save_as)) {
                self.save_as_active(ctx);
            } else if ctx.input_mut(|i| i.consume_shortcut(&save)) {
                self.save_active(ctx);
            }
        }
    }

    pub(crate) fn sync_window_title(&mut self, ctx: &egui::Context) {
        let active = if self.home_active {
            None
        } else {
            self.active_tab()
                .map(|t| (t.module.title(), t.module.is_dirty()))
        };
        let title = format_window_title(active);
        if self.last_window_title.as_deref() != Some(&title) {
            ctx.send_viewport_cmd(egui::ViewportCommand::Title(title.clone()));
            self.last_window_title = Some(title);
        }
    }
}
