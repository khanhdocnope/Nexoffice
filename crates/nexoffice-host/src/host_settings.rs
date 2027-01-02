//! Settings, theme, language and OCR block of NexHostState, split from lib.rs.
use super::*;

impl NexHostState {
    pub fn set_picker(&mut self, picker: PickerFn) {
        self.picker = Some(Box::new(move |_frame| picker()));
    }

    pub fn set_picker_with_frame(&mut self, picker: PickerWithFrameFn) {
        self.picker = Some(picker);
    }

    pub fn set_folder_picker_with_frame(&mut self, picker: FolderPickerWithFrameFn) {
        self.folder_picker = Some(picker);
    }

    pub fn set_ocr_installer(&mut self, installer: OcrInstallerFn) {
        self.ocr_installer = Some(installer);
    }

    pub fn set_ocr_downloader(&mut self, downloader: OcrDownloadFn) {
        self.ocr_downloader = Some(downloader);
    }

    pub fn set_ocr_models_dir(&mut self, dir: Option<PathBuf>) {
        self.ocr_models_dir = dir;
        self.refresh_ocr_installed();
    }

    pub(crate) fn refresh_ocr_installed(&mut self) {
        self.settings_modal.ocr_installed = self.ocr_models_dir.as_ref().is_some_and(|dir| {
            dir.join("text-detection.onnx").is_file() && dir.join("text-recognition.onnx").is_file()
        });
    }

    pub(crate) fn poll_ocr_download(&mut self, ctx: &egui::Context) {
        let Some(rx) = self.ocr_rx.as_ref() else {
            return;
        };
        match rx.try_recv() {
            Ok(res) => {
                self.ocr_rx = None;
                let ok = res.is_ok();
                let msg = match &res {
                    Ok(m) | Err(m) => m.clone(),
                };
                self.notice = Some(msg);
                self.settings_modal.ocr_status = Some(res);
                if ok {
                    self.settings_modal.ocr_installed = true;
                    self.refresh_ocr_installed();
                }
                ctx.request_repaint();
            }
            Err(std::sync::mpsc::TryRecvError::Empty) => {
                ctx.request_repaint();
            }
            Err(std::sync::mpsc::TryRecvError::Disconnected) => {
                self.ocr_rx = None;
                let msg = if self.effective_language() == "en" {
                    "OCR download task ended unexpectedly.".to_string()
                } else {
                    "Tác vụ tải mô hình OCR đã kết thúc bất thường.".to_string()
                };
                self.notice = Some(msg.clone());
                self.settings_modal.ocr_status = Some(Err(msg));
            }
        }
    }

    pub(crate) fn trigger_ocr_action(
        &mut self,
        ctx: &egui::Context,
        action: OcrInstallAction,
        frame: Option<&eframe::Frame>,
    ) {
        if self.ocr_rx.is_some() {
            return;
        }
        if action == OcrInstallAction::DownloadOnline
            && let Some(downloader) = self.ocr_downloader.clone()
        {
            self.settings_modal.ocr_status = None;
            let (tx, rx) = std::sync::mpsc::channel();
            let repaint_ctx = ctx.clone();
            std::thread::spawn(move || {
                let res = downloader();
                let _ = tx.send(res);
                repaint_ctx.request_repaint();
            });
            self.ocr_rx = Some(rx);
            ctx.request_repaint();
            return;
        }
        if let Some(installer) = self.ocr_installer.as_ref() {
            let res = installer(action, frame);
            let ok = res.is_ok();
            let msg = match &res {
                Ok(m) | Err(m) => m.clone(),
            };
            self.notice = Some(msg);
            self.settings_modal.ocr_status = Some(res);
            if ok {
                self.settings_modal.ocr_installed = true;
                self.refresh_ocr_installed();
            }
        }
    }

    pub fn set_notice(&mut self, notice: impl Into<String>) {
        self.notice = Some(notice.into());
    }

    pub fn clear_notice(&mut self) {
        self.notice = None;
    }

    pub fn set_shell_integration(&mut self, integration: Box<dyn ShellIntegration>) {
        self.settings_modal.open_with_registered = Some(integration.is_open_with_registered());
        self.shell_integration = Some(integration);
    }

    pub fn set_thumbnail_provider(&mut self, provider: ThumbnailProviderFn) {
        self.home.set_thumbnail_provider(provider);
    }

    pub fn open_settings_modal(&mut self) {
        self.settings_modal.open = true;
        self.refresh_ocr_installed();
        if let Some(shell) = self.shell_integration.as_ref() {
            self.settings_modal.open_with_registered = Some(shell.is_open_with_registered());
        }
    }

    pub fn open_appearance_settings(&mut self) {
        self.open_settings_modal();
        self.settings_modal.tab = settings_modal::SettingsTab::Appearance;
    }

    pub fn open_ai_settings(&mut self) {
        self.open_settings_modal();
        self.settings_modal.tab = settings_modal::SettingsTab::Ai;
    }

    pub fn open_tools_settings(&mut self) {
        self.open_settings_modal();
        self.settings_modal.tab = settings_modal::SettingsTab::Tools;
    }

    pub fn settings(&self) -> &HostSettings {
        &self.settings
    }

    /// Lựa chọn ngôn ngữ hiện tại của host (`Auto`, `En`, `Vi`).
    pub fn language(&self) -> HostLanguage {
        self.settings.language
    }

    /// Mã ngôn ngữ đang áp dụng (`"vi"` hoặc `"en"`).
    pub fn effective_language(&self) -> &'static str {
        self.settings.language.effective()
    }

    /// Cập nhật toàn bộ `HostSettings`, áp dụng ngay lập tức và lưu xuống `settings.json`.
    pub fn apply_settings(&mut self, ctx: &egui::Context, next: HostSettings) {
        let lang_changed = next.language != self.settings.language;
        let home_pref_changed = next.home_start != self.settings.home_start
            || next.home_view != self.settings.home_view;
        self.settings = next;
        if lang_changed {
            let pref = self.settings.language.as_pref();
            for tab in &mut self.tabs {
                tab.module.set_language(pref);
            }
        }
        if home_pref_changed {
            self.home
                .apply_preferences(self.settings.home_start, self.settings.home_view);
        }
        self.sync_theme(ctx);
        if let Some(ref dir) = self.data_dir {
            let _ = persistence::save_settings_to(dir, &self.settings);
        }
        ctx.request_repaint();
    }

    /// Đổi ngôn ngữ giao diện cho cả host lẫn mọi tab đang mở và lưu lại cấu hình.
    pub fn set_language(&mut self, ctx: &egui::Context, choice: HostLanguage) {
        let mut next = self.settings.clone();
        next.language = choice;
        self.apply_settings(ctx, next);
    }

    pub(crate) fn resolve_module_theme(&self, host_dark: bool) -> Option<(&'static str, bool)> {
        match self.settings.module_theme {
            ModuleThemePref::SyncHost => Some((self.settings.theme.as_pref(), host_dark)),
            ModuleThemePref::Light => Some(("light", false)),
            ModuleThemePref::Dark => Some(("dark", true)),
            ModuleThemePref::Independent => None,
        }
    }

    pub(crate) fn sync_theme(&mut self, ctx: &egui::Context) {
        let host_dark = match self.settings.theme {
            HostTheme::Dark => true,
            HostTheme::Light => false,
            HostTheme::System => ctx.system_theme() == Some(egui::Theme::Dark),
        };
        let key = (self.settings.theme, self.settings.module_theme, host_dark);
        if self.applied_theme == Some(key) {
            return;
        }
        match self.settings.theme {
            HostTheme::System => {
                ctx.set_theme(egui::ThemePreference::System);
            }
            HostTheme::Light => {
                ctx.set_theme(egui::ThemePreference::Light);
                ctx.set_visuals_of(egui::Theme::Light, egui::Visuals::light());
            }
            HostTheme::Dark => {
                ctx.set_theme(egui::ThemePreference::Dark);
                ctx.set_visuals_of(egui::Theme::Dark, egui::Visuals::dark());
            }
        }
        if let Some((pref, mod_dark)) = self.resolve_module_theme(host_dark) {
            for tab in &mut self.tabs {
                tab.module.set_theme(pref, mod_dark);
            }
        }
        self.applied_theme = Some(key);
    }
}
