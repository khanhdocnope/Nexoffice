//! Các hộp thoại nổi dùng chung của vỏ NexOffice: Không tìm thấy tệp, Lưu thay đổi, và Cài OCR.

use crate::theme::Palette;
use crate::{CloseAnswer, NexHostState, OcrInstallAction};

/// Tiếng thông báo ngắn của Windows mỗi khi hộp "Lưu thay đổi?" hiện/re-hiện.
#[cfg(all(target_os = "windows", not(test)))]
pub(crate) fn play_close_prompt_sound() {
    #[link(name = "user32")]
    #[allow(unsafe_code)]
    unsafe extern "system" {
        fn MessageBeep(u_type: u32) -> i32;
    }
    // SAFETY: chỉ truyền mã âm thanh hệ thống, không có con trỏ.
    #[allow(unsafe_code)]
    unsafe {
        let _ = MessageBeep(0x0000_0040); // MB_ICONASTERISK
    }
}

#[cfg(not(all(target_os = "windows", not(test))))]
pub(crate) fn play_close_prompt_sound() {}

impl NexHostState {
    pub(crate) fn show_missing_file_modal(&mut self, ctx: &egui::Context) {
        let Some(path) = self.missing_file_modal.clone() else {
            crate::motion::reset(ctx, "missing_modal_open");
            return;
        };
        let open_fade = crate::motion::enter_progress(ctx, "missing_modal_open");
        let mut close_modal = ctx.input(|i| i.key_pressed(egui::Key::Escape));
        let is_en = self.effective_language() == "en";
        let pal = Palette::of(ctx.theme() == egui::Theme::Dark);
        let name = path
            .file_name()
            .and_then(std::ffi::OsStr::to_str)
            .map(str::to_string)
            .unwrap_or_else(|| path.display().to_string());
        let (title_text, body_text, ok_lbl) = if is_en {
            (
                "File not found",
                format!(
                    "\"{name}\" could not be found (it may have been deleted, renamed, or moved). It has been removed from Recent."
                ),
                "OK",
            )
        } else {
            (
                "Không tìm thấy tệp",
                format!(
                    "\"{name}\" không còn ở vị trí cũ (có thể đã bị xóa, đổi tên hoặc di chuyển). Mục này đã được xóa khỏi danh sách Gần đây."
                ),
                "Đã hiểu",
            )
        };
        let (warn_bg, warn_fg) = if pal.dark {
            (
                egui::Color32::from_rgb(0x42, 0x35, 0x1A),
                egui::Color32::from_rgb(0xFB, 0xBF, 0x24),
            )
        } else {
            (
                egui::Color32::from_rgb(0xFE, 0xF3, 0xC7),
                egui::Color32::from_rgb(0xB4, 0x53, 0x09),
            )
        };

        let screen = ctx.content_rect();
        egui::Area::new(egui::Id::unique("nex_missing_file_scrim"))
            .order(egui::Order::Foreground)
            .fixed_pos(screen.min)
            .show(ctx, |ui| {
                let (rect, resp) = ui.allocate_exact_size(screen.size(), egui::Sense::click());
                ui.painter()
                    .rect_filled(rect, 0.0, pal.backdrop.gamma_multiply(open_fade));
                if resp.clicked() {
                    close_modal = true;
                }
            });
        egui::Area::new(egui::Id::unique("nex_missing_file_card"))
            .order(egui::Order::Tooltip)
            .anchor(
                egui::Align2::CENTER_CENTER,
                egui::vec2(0.0, crate::motion::slide_y(open_fade, 12.0)),
            )
            .show(ctx, |ui| {
                ui.set_opacity(crate::motion::content_opacity(open_fade));
                egui::Frame::new()
                    .fill(pal.card_bg)
                    .stroke(egui::Stroke::new(1.0, pal.border))
                    .corner_radius(egui::CornerRadius::same(12))
                    .shadow(egui::Shadow {
                        offset: [0, 12],
                        blur: 28,
                        spread: 0,
                        color: pal.shadow,
                    })
                    .inner_margin(egui::Margin::same(22))
                    .show(ui, |ui| {
                        ui.set_width(376.0);
                        ui.horizontal(|ui| {
                            let (badge, _) = ui
                                .allocate_exact_size(egui::vec2(32.0, 32.0), egui::Sense::hover());
                            ui.painter().circle_filled(badge.center(), 15.0, warn_bg);
                            ui.painter().text(
                                badge.center(),
                                egui::Align2::CENTER_CENTER,
                                "!",
                                egui::FontId::proportional(18.0),
                                warn_fg,
                            );
                            ui.add_space(6.0);
                            ui.label(
                                egui::RichText::new(title_text)
                                    .size(16.5)
                                    .strong()
                                    .color(pal.text_strong),
                            );
                        });
                        ui.add_space(10.0);
                        ui.label(
                            egui::RichText::new(body_text)
                                .size(13.0)
                                .color(pal.text_muted),
                        );
                        ui.add_space(20.0);
                        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                            let ok_btn = egui::Button::new(
                                egui::RichText::new(ok_lbl)
                                    .size(13.0)
                                    .strong()
                                    .color(egui::Color32::WHITE),
                            )
                            .fill(pal.teal)
                            .stroke(egui::Stroke::NONE)
                            .corner_radius(egui::CornerRadius::same(7))
                            .min_size(egui::vec2(86.0, 32.0));
                            if ui.add(ok_btn).clicked() {
                                close_modal = true;
                            }
                        });
                    });
            });
        if close_modal {
            self.missing_file_modal = None;
        }
    }

    pub(crate) fn show_close_prompt(&mut self, ctx: &egui::Context) {
        let Some(id) = self.pending_close else {
            self.close_prompt_sound_for = None;
            crate::motion::reset(ctx, "close_prompt_open");
            return;
        };
        let open_fade = crate::motion::enter_progress(ctx, "close_prompt_open");
        let Some(title) = self
            .tabs
            .iter()
            .find(|t| t.id == id)
            .map(|t| t.module.title().to_string())
        else {
            self.pending_close = None;
            self.close_prompt_sound_for = None;
            return;
        };
        if self.should_play_close_prompt_sound(id) {
            play_close_prompt_sound();
        }
        let mut answer: Option<CloseAnswer> = None;
        let is_en = self.effective_language() == "en";
        let pal = Palette::of(ctx.theme() == egui::Theme::Dark);
        let (title_text, body_text, save_lbl, dont_save_lbl, cancel_lbl) = if is_en {
            (
                "Save changes?",
                format!("Your changes to \"{title}\" will be lost if you don't save them."),
                "Save",
                "Don't Save",
                "Cancel",
            )
        } else {
            (
                "Lưu thay đổi?",
                format!("Các thay đổi trong \"{title}\" sẽ bị mất nếu bạn không lưu lại."),
                "Lưu",
                "Không lưu",
                "Hủy",
            )
        };
        if ctx.input(|i| i.key_pressed(egui::Key::Escape)) {
            answer = Some(CloseAnswer::Cancel);
        }
        let (warn_bg, warn_fg) = if pal.dark {
            (
                egui::Color32::from_rgb(0x42, 0x35, 0x1A),
                egui::Color32::from_rgb(0xFB, 0xBF, 0x24),
            )
        } else {
            (
                egui::Color32::from_rgb(0xFE, 0xF3, 0xC7),
                egui::Color32::from_rgb(0xB4, 0x53, 0x09),
            )
        };

        let screen = ctx.content_rect();
        egui::Area::new(egui::Id::unique("nex_close_prompt_scrim"))
            .order(egui::Order::Foreground)
            .fixed_pos(screen.min)
            .show(ctx, |ui| {
                let (rect, resp) = ui.allocate_exact_size(screen.size(), egui::Sense::click());
                ui.painter()
                    .rect_filled(rect, 0.0, pal.backdrop.gamma_multiply(open_fade));
                if resp.clicked() {
                    answer = Some(CloseAnswer::Cancel);
                }
            });

        egui::Area::new(egui::Id::unique("nex_close_prompt_card"))
            .order(egui::Order::Tooltip)
            .anchor(
                egui::Align2::CENTER_CENTER,
                egui::vec2(0.0, crate::motion::slide_y(open_fade, 12.0)),
            )
            .show(ctx, |ui| {
                ui.set_opacity(crate::motion::content_opacity(open_fade));
                egui::Frame::new()
                    .fill(pal.card_bg)
                    .stroke(egui::Stroke::new(1.0, pal.border))
                    .corner_radius(egui::CornerRadius::same(12))
                    .shadow(egui::Shadow {
                        offset: [0, 12],
                        blur: 28,
                        spread: 0,
                        color: pal.shadow,
                    })
                    .inner_margin(egui::Margin::same(22))
                    .show(ui, |ui| {
                        ui.set_width(376.0);
                        ui.horizontal(|ui| {
                            let (badge, _) = ui
                                .allocate_exact_size(egui::vec2(32.0, 32.0), egui::Sense::hover());
                            ui.painter().circle_filled(badge.center(), 15.0, warn_bg);
                            ui.painter().text(
                                badge.center(),
                                egui::Align2::CENTER_CENTER,
                                "!",
                                egui::FontId::proportional(18.0),
                                warn_fg,
                            );
                            ui.add_space(6.0);
                            ui.label(
                                egui::RichText::new(title_text)
                                    .size(16.5)
                                    .strong()
                                    .color(pal.text_strong),
                            );
                        });
                        ui.add_space(10.0);
                        ui.label(
                            egui::RichText::new(body_text)
                                .size(13.0)
                                .color(pal.text_muted),
                        );
                        ui.add_space(20.0);
                        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                            ui.spacing_mut().item_spacing.x = 8.0;
                            let save_btn = egui::Button::new(
                                egui::RichText::new(save_lbl)
                                    .size(13.0)
                                    .strong()
                                    .color(egui::Color32::WHITE),
                            )
                            .fill(pal.teal)
                            .stroke(egui::Stroke::NONE)
                            .corner_radius(egui::CornerRadius::same(7))
                            .min_size(egui::vec2(78.0, 32.0));
                            if ui.add(save_btn).clicked() {
                                answer = Some(CloseAnswer::Save);
                            }

                            let dont_save_btn = egui::Button::new(
                                egui::RichText::new(dont_save_lbl)
                                    .size(13.0)
                                    .color(pal.err_text),
                            )
                            .fill(pal.err_bg)
                            .stroke(egui::Stroke::new(1.0, pal.err_border))
                            .corner_radius(egui::CornerRadius::same(7))
                            .min_size(egui::vec2(92.0, 32.0));
                            if ui.add(dont_save_btn).clicked() {
                                answer = Some(CloseAnswer::DontSave);
                            }

                            let cancel_btn = egui::Button::new(
                                egui::RichText::new(cancel_lbl)
                                    .size(13.0)
                                    .color(pal.text_strong),
                            )
                            .fill(egui::Color32::TRANSPARENT)
                            .stroke(egui::Stroke::new(1.0, pal.border))
                            .corner_radius(egui::CornerRadius::same(7))
                            .min_size(egui::vec2(74.0, 32.0));
                            if ui.add(cancel_btn).clicked() {
                                answer = Some(CloseAnswer::Cancel);
                            }
                        });
                    });
            });
        match answer {
            Some(CloseAnswer::Save) => self.save_then_close(id, ctx),
            Some(CloseAnswer::DontSave) => {
                self.force_close_tab(id);
                self.advance_quit(ctx);
            }
            Some(CloseAnswer::Cancel) => {
                self.pending_close = None;
                self.close_prompt_sound_for = None;
                self.quit_pending = false;
            }
            None => {}
        }
    }

    pub(crate) fn show_ocr_install_modal(
        &mut self,
        ctx: &egui::Context,
        frame: Option<&eframe::Frame>,
    ) {
        if !self.ocr_modal_open || (self.ocr_installer.is_none() && self.ocr_downloader.is_none()) {
            return;
        }
        let is_en = self.effective_language() == "en";
        let pal = Palette::of(ctx.theme() == egui::Theme::Dark);
        let txt = |vi: &'static str, en: &'static str| if is_en { en } else { vi };
        let busy = self.ocr_rx.is_some();
        let mut chosen: Option<OcrInstallAction> = None;
        let mut close = false;
        egui::Window::new(txt("Cài mô hình OCR (PDF)", "Install PDF OCR Models"))
            .collapsible(false)
            .resizable(false)
            .anchor(egui::Align2::CENTER_CENTER, egui::vec2(0.0, 0.0))
            .show(ctx, |ui| {
                ui.label(txt(
                    "Mặc định NexOffice chạy hoàn toàn ngoại tuyến. Bạn có thể chọn một thư mục đã tải sẵn, hoặc đồng ý tải một lần hai tệp ONNX cố định (kiểm SHA-256, không gửi dữ liệu người dùng):",
                    "NexOffice runs offline by default. Choose a pre-downloaded local folder, or consent to download the two fixed ONNX model files once (SHA-256 verified, zero telemetry):",
                ));
                ui.small("text-detection.onnx + text-recognition.onnx (ocrs-models)");
                ui.add_space(8.0);
                ui.horizontal(|ui| {
                    ui.add_enabled_ui(!busy, |ui| {
                        if ui
                            .button(txt(
                                "Cài từ thư mục ngoại tuyến...",
                                "Install from local folder...",
                            ))
                            .clicked()
                        {
                            chosen = Some(OcrInstallAction::InstallLocalDir);
                        }
                        if ui
                            .button(txt("Đồng ý tải 1 lần (SHA-256)", "Download once (SHA-256)"))
                            .clicked()
                        {
                            chosen = Some(OcrInstallAction::DownloadOnline);
                        }
                    });
                    if ui.button(txt("Đóng", "Close")).clicked() {
                        close = true;
                    }
                });
                if busy {
                    ui.add_space(6.0);
                    ui.horizontal(|ui| {
                        ui.spinner();
                        ui.label(txt(
                            "Đang tải và xác minh SHA-256...",
                            "Downloading and verifying SHA-256...",
                        ));
                    });
                } else if let Some(status) = &self.settings_modal.ocr_status {
                    ui.add_space(6.0);
                    let (prefix, color) = match status {
                        Ok(_) => ("✓ ", pal.ok_text),
                        Err(_) => ("⚠ ", pal.err_text),
                    };
                    let msg = match status {
                        Ok(m) | Err(m) => m,
                    };
                    ui.colored_label(color, format!("{prefix}{msg}"));
                }
            });
        if let Some(action) = chosen {
            self.trigger_ocr_action(ctx, action, frame);
            if action == OcrInstallAction::InstallLocalDir {
                self.ocr_modal_open = false;
            }
        } else if close {
            self.ocr_modal_open = false;
        }
    }
}
