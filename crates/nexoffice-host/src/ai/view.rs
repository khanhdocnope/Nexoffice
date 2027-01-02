//! Giao diện panel AI. Màu lấy từ `Palette` của host; màu nhấn theo loại tài liệu đang mở.

use egui::{Align, Color32, CornerRadius, Frame, Layout, Margin, RichText, Stroke};

use super::AiPanel;

use crate::components::{primary_button, segmented_choice};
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

#[derive(Clone, Copy)]
enum Icon {
    NewChat,
    Settings,
    Close,
}

/// Nút biểu tượng tự vẽ, không phụ thuộc glyph của phông.
fn icon_button(ui: &mut egui::Ui, st: &Style, icon: Icon, tip: &str) -> bool {
    let (rect, resp) = ui.allocate_exact_size(egui::vec2(28.0, 28.0), egui::Sense::click());
    if resp.hovered() || resp.has_focus() {
        ui.painter()
            .rect_filled(rect, CornerRadius::same(6), st.pal.card_hover);
    }
    let (p, c) = (ui.painter(), rect.center());
    let stroke = Stroke::new(1.5, st.pal.text);
    let line = |x1: f32, y1: f32, x2: f32, y2: f32| {
        p.line_segment([c + egui::vec2(x1, y1), c + egui::vec2(x2, y2)], stroke);
    };
    match icon {
        Icon::NewChat => {
            line(-6.0, 0.0, 6.0, 0.0);
            line(0.0, -6.0, 0.0, 6.0);
        }
        Icon::Settings => {
            for (y, knob) in [(-4.0, 2.5), (4.0, -2.5)] {
                line(-7.0, y, 7.0, y);
                p.circle(c + egui::vec2(knob, y), 2.4, st.pal.canvas_bg, stroke);
            }
        }
        Icon::Close => {
            line(-5.0, -5.0, 5.0, 5.0);
            line(-5.0, 5.0, 5.0, -5.0);
        }
    }
    resp.on_hover_text(tip)
        .on_hover_cursor(egui::CursorIcon::PointingHand)
        .clicked()
}

fn header(ui: &mut egui::Ui, st: &Style, ai: &mut AiPanel, title: &str) {
    ui.horizontal(|ui| {
        ui.vertical(|ui| {
            ui.set_max_width((ui.available_width() - 108.0).max(100.0));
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
            if icon_button(ui, st, Icon::Close, st.txt("Đóng", "Close")) {
                ai.open = false;
            }
            if icon_button(ui, st, Icon::Settings, st.txt("Cài đặt AI", "AI settings")) {
                ai.show_connection = true;
            }
            if icon_button(ui, st, Icon::NewChat, st.txt("Chat mới", "New chat")) {
                ai.chat.clear();
                ai.proposals.clear();
                ai.pending = None;
                ai.status.clear();
            }
        });
    });
    ui.add_space(6.0);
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
                let options = [
                    (false, st.txt("Tab này", "This tab")),
                    (true, st.txt("Mọi tab", "All tabs")),
                ];
                if let Some(all) = segmented_choice(ui, &st.pal, ai.all_tabs, &options) {
                    ai.all_tabs = all;
                }
                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                    let busy = ai.pending.is_some();
                    let ready = ready && !ai.input.trim().is_empty();
                    let label = if busy {
                        st.txt("Dừng", "Stop")
                    } else {
                        st.txt("Gửi", "Send")
                    };
                    let (fg, fill) = if busy || ready {
                        (Color32::WHITE, st.accent)
                    } else {
                        (st.pal.text_muted, st.pal.seg_bg)
                    };
                    let button = egui::Button::new(RichText::new(label).color(fg))
                        .fill(fill)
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
    // Người dùng cần biết nội dung đi đâu: tên nhà cung cấp, hoặc tên máy chủ tùy chỉnh.
    let provider = super::store::PROVIDERS
        .iter()
        .find(|p| p.1 == ai.base_url)
        .map(|p| p.0)
        .or_else(|| ai.base_url.split('/').nth(2));
    if let Some(provider) = provider {
        let to = st.txt("Gửi tới", "Sent to");
        let note = format!("{to} {provider} · {}", ai.model);
        let note = RichText::new(note).size(11.0).color(st.pal.text_muted);
        ui.add(egui::Label::new(note).truncate());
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
        let help = st.txt(
            "Chọn nhà cung cấp, dán API key rồi chọn model.",
            "Pick a provider, paste an API key, then choose a model.",
        );
        ui.label(RichText::new(help).size(SMALL).color(st.pal.text_muted));
        ui.add_space(10.0);
        if primary_button(ui, &st.pal, st.txt("Thiết lập", "Set up")) {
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
