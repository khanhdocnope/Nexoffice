//! Giao diện panel AI. Màu lấy từ `Palette` của host; màu nhấn theo loại tài liệu đang mở.

use egui::{Align, Color32, CornerRadius, Frame, Layout, Margin, RichText, Stroke};

use super::AiPanel;

use crate::theme::{Palette, accent};
use crate::{ModuleKind, NexHostState};

const BODY: f32 = 14.0;
const SMALL: f32 = 12.0;

struct Style {
    pal: Palette,
    accent: Color32,
    en: bool,
}

impl Style {
    fn txt(&self, vi: &'static str, en: &'static str) -> &'static str {
        if self.en { en } else { vi }
    }

    fn link(&self, ui: &mut egui::Ui, label: &str) -> bool {
        let text = RichText::new(label).size(SMALL).color(self.pal.text_muted);
        ui.add(egui::Button::new(text).frame(false))
            .on_hover_cursor(egui::CursorIcon::PointingHand)
            .clicked()
    }
}

/// Markdown tối giản: tiêu đề, gạch đầu dòng, bỏ dấu `**`.
fn answer(ui: &mut egui::Ui, st: &Style, text: &str) {
    ui.spacing_mut().item_spacing.y = 5.0;
    for line in text.lines() {
        let line = line.replace("**", "");
        let trimmed = line.trim_start();
        let rich = |t: &str| RichText::new(t).size(BODY).color(st.pal.text_strong);
        if trimmed.starts_with('#') {
            let title = trimmed.trim_start_matches('#').trim();
            ui.add(egui::Label::new(rich(title).strong()).wrap());
        } else if let Some(item) = trimmed
            .strip_prefix("- ")
            .or_else(|| trimmed.strip_prefix("* "))
        {
            ui.horizontal_top(|ui| {
                ui.label(RichText::new("•").size(BODY).color(st.accent));
                ui.add(egui::Label::new(rich(item)).wrap().selectable(true));
            });
        } else if !trimmed.is_empty() {
            ui.add(egui::Label::new(rich(&line)).wrap().selectable(true));
        }
    }
}

fn header(ui: &mut egui::Ui, st: &Style, ai: &mut AiPanel, title: &str) {
    ui.horizontal(|ui| {
        ui.vertical(|ui| {
            ui.set_max_width((ui.available_width() - 190.0).max(100.0));
            ui.label(
                RichText::new(st.txt("Hỏi tài liệu", "Ask this document"))
                    .size(16.0)
                    .strong()
                    .color(st.pal.text_strong),
            );
            let name = RichText::new(title).size(SMALL).color(st.pal.text_muted);
            ui.add(egui::Label::new(name).truncate());
        });
        ui.with_layout(Layout::right_to_left(Align::Min), |ui| {
            if st.link(ui, st.txt("Đóng", "Close")) {
                ai.open = false;
            }
            if st.link(ui, st.txt("Cài đặt AI", "AI settings")) {
                ai.show_connection = true;
            }
            if st.link(ui, st.txt("Chat mới", "New chat")) {
                ai.chat.clear();
                ai.proposals.clear();
                ai.pending = None;
                ai.status.clear();
            }
        });
    });
}

fn composer(ui: &mut egui::Ui, st: &Style, ai: &mut AiPanel) -> bool {
    let mut send = false;
    let id = ui.make_persistent_id("nexoffice_ai_input");
    // Enter gửi, Shift+Enter xuống dòng.
    if ui.memory(|m| m.has_focus(id)) {
        send = ui.input_mut(|i| {
            !i.modifiers.shift && i.consume_key(egui::Modifiers::NONE, egui::Key::Enter)
        });
    }
    let ready = ai.pending.is_none() && ai.connected();
    Frame::new()
        .fill(st.pal.card_bg)
        .stroke(Stroke::new(1.0, st.pal.border))
        .corner_radius(CornerRadius::same(12))
        .inner_margin(Margin::same(10))
        .show(ui, |ui| {
            let hint = st.txt("Hỏi, tóm tắt, dịch, viết lại…", "Ask, summarize, rewrite…");
            ui.add(
                egui::TextEdit::multiline(&mut ai.input)
                    .id(id)
                    .hint_text(hint)
                    .frame(Frame::NONE)
                    .desired_rows(2)
                    .desired_width(f32::INFINITY),
            );
            ui.horizontal(|ui| {
                let scope = if ai.all_tabs {
                    st.txt("Đọc: mọi tab", "Reads: all tabs")
                } else {
                    st.txt("Đọc: tab này", "Reads: this tab")
                };
                if st.link(ui, scope) {
                    ai.all_tabs = !ai.all_tabs;
                }
                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                    let busy = ai.pending.is_some();
                    let label = if busy {
                        st.txt("Dừng", "Stop")
                    } else {
                        st.txt("Gửi", "Send")
                    };
                    let button = egui::Button::new(RichText::new(label).color(Color32::WHITE))
                        .fill(st.accent)
                        .corner_radius(CornerRadius::same(8))
                        .min_size(egui::vec2(64.0, 28.0));
                    if ui.add_enabled(busy || ready, button).clicked() {
                        if busy {
                            ai.pending = None;
                        } else {
                            send = true;
                        }
                    }
                    if busy {
                        ui.spinner();
                    }
                });
            });
        });
    let host = ai.base_url.split("//").nth(1).unwrap_or_default();
    if !host.is_empty() {
        let note = format!(
            "{} {host}",
            st.txt("Nội dung gửi tới", "Content is sent to")
        );
        ui.label(RichText::new(note).size(11.0).color(st.pal.text_muted));
    }
    send && ready
}

/// Trả về `true` khi người dùng chọn một gợi ý.
fn empty_state(ui: &mut egui::Ui, st: &Style, ai: &mut AiPanel) -> bool {
    ui.add_space(28.0);
    let connected = ai.connected();
    let heading = if connected {
        st.txt("Bạn cần gì ở tài liệu này?", "What do you need?")
    } else {
        st.txt("Kết nối một model để bắt đầu", "Connect a model to start")
    };
    ui.label(RichText::new(heading).size(18.0).color(st.pal.text_strong));
    ui.add_space(12.0);
    if !connected {
        if ui.button(st.txt("Nhập kết nối", "Set up")).clicked() {
            ai.show_connection = true;
        }
        return false;
    }
    let mut picked = false;
    for (vi, en) in [
        ("Tóm tắt các ý chính", "Summarize the key points"),
        ("Liệt kê việc cần làm và hạn", "List tasks and deadlines"),
        ("Soát lỗi chính tả", "Check spelling"),
        ("Dịch sang tiếng Anh", "Translate to Vietnamese"),
    ] {
        let label = st.txt(vi, en);
        let button = egui::Button::new(RichText::new(label).size(BODY).color(st.pal.text))
            .fill(st.pal.card_bg)
            .stroke(Stroke::new(1.0, st.pal.border))
            .corner_radius(CornerRadius::same(8))
            .right_text("")
            .min_size(egui::vec2(ui.available_width(), 36.0));
        if ui.add(button).clicked() {
            ai.input = label.to_string();
            picked = true;
        }
    }
    for (name, prompt) in &ai.prompts.templates {
        if name.is_empty() || prompt.is_empty() {
            continue;
        }
        if ui.button(name).clicked() {
            ai.input = prompt.clone();
            picked = true;
        }
    }
    picked
}

fn proposals(ui: &mut egui::Ui, st: &Style, ai: &mut AiPanel) {
    for (i, p) in ai.proposals.iter().enumerate() {
        ui.add_space(10.0);
        Frame::new()
            .stroke(Stroke::new(1.0, st.pal.border))
            .corner_radius(CornerRadius::same(8))
            .inner_margin(Margin::same(10))
            .show(ui, |ui| {
                ui.set_width(ui.available_width());
                let mut old = RichText::new(&p.find).color(st.pal.text_muted);
                match p.insert_before {
                    Some(true) => {
                        ui.label(st.txt("Chèn trước mốc:", "Insert before:"));
                    }
                    Some(false) => {
                        ui.label(st.txt("Chèn sau mốc:", "Insert after:"));
                    }
                    None => old = old.strikethrough(),
                }
                ui.add(egui::Label::new(old).wrap());
                let new = RichText::new(&p.replace).color(st.pal.text_strong);
                ui.add(egui::Label::new(new).wrap());
                match &p.result {
                    None => {
                        if ui.button(st.txt("Áp dụng", "Apply")).clicked() {
                            ai.apply = Some(i);
                        }
                    }
                    Some(Ok(())) => {
                        ui.label(st.txt(
                            "Đã áp dụng (Ctrl+Z để hoàn tác)",
                            "Applied (Ctrl+Z to undo)",
                        ));
                    }
                    Some(Err(e)) => {
                        ui.colored_label(st.pal.err_text, e);
                    }
                }
            });
    }
}

fn conversation(ui: &mut egui::Ui, st: &Style, ai: &mut AiPanel) {
    for (user, text) in &ai.chat {
        ui.add_space(14.0);
        if *user {
            ui.with_layout(Layout::right_to_left(Align::Min), |ui| {
                Frame::new()
                    .fill(
                        st.accent
                            .gamma_multiply(if st.pal.dark { 0.35 } else { 0.12 }),
                    )
                    .corner_radius(CornerRadius {
                        nw: 14,
                        ne: 14,
                        sw: 14,
                        se: 4,
                    })
                    .inner_margin(Margin::symmetric(12, 8))
                    .show(ui, |ui| {
                        ui.set_max_width(ui.available_width() * 0.85);
                        ui.with_layout(Layout::top_down(Align::Min), |ui| {
                            let body = RichText::new(text).size(BODY).color(st.pal.text_strong);
                            ui.add(egui::Label::new(body).wrap().selectable(true));
                        });
                    });
            });
        } else {
            answer(ui, st, text);
            if st.link(ui, st.txt("Sao chép", "Copy")) {
                ui.ctx().copy_text(text.clone());
            }
        }
    }
}

impl NexHostState {
    pub(crate) fn show_ai_panel(&mut self, ui: &mut egui::Ui) {
        self.poll_ai();
        if !self.ai.open {
            return;
        }
        self.ai.ensure_loaded(self.data_dir.as_ref());
        if std::mem::take(&mut self.ai.show_connection) {
            self.open_settings_modal();
            self.settings_modal.tab = crate::settings_modal::SettingsTab::Ai;
        }
        let tab = self.tabs.get(self.active_index);
        let title = tab.map_or_else(String::new, |t| t.module.title().to_string());
        let kind = tab.map_or(ModuleKind::Word, |t| t.module.kind());
        let st = Style {
            pal: Palette::of(ui.visuals().dark_mode),
            accent: accent(kind),
            en: self.effective_language() == "en",
        };
        let mut send = false;
        let frame = Frame::new()
            .fill(st.pal.canvas_bg)
            .inner_margin(Margin::symmetric(16, 12));
        egui::Panel::right("nexoffice_ai")
            .frame(frame)
            .default_size(380.0)
            .min_size(320.0)
            .show(ui, |ui| {
                let ai = &mut self.ai;
                header(ui, &st, ai, &title);
                egui::Panel::bottom("nexoffice_ai_composer")
                    .frame(Frame::NONE)
                    .show_separator_line(false)
                    .show(ui, |ui| {
                        if !ai.status.is_empty() {
                            let error = RichText::new(&ai.status).color(st.pal.err_text);
                            ui.add(egui::Label::new(error).wrap());
                        }
                        send = composer(ui, &st, ai);
                    });
                egui::ScrollArea::vertical()
                    .auto_shrink([false, false])
                    .stick_to_bottom(true)
                    .show(ui, |ui| {
                        if ai.chat.is_empty() {
                            send |= empty_state(ui, &st, ai);
                        } else {
                            conversation(ui, &st, ai);
                            proposals(ui, &st, ai);
                        }
                        ui.add_space(8.0);
                    });
            });
        self.apply_proposal();
        if send {
            let ctx = ui.ctx().clone();
            self.send_ai_prompt(&ctx);
        }
    }
}
