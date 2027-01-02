//! Trang Cài đặt AI: kết nối, danh sách model, cách trả lời và lệnh mẫu.

use std::sync::mpsc::{Receiver, channel};

use egui::{ComboBox, CornerRadius, RichText, Stroke, TextEdit};

use super::{AiPanel, client, store};
use crate::components::{action_button, segmented_choice, setting_card};
use crate::theme::Palette;

type Fetched = Result<Vec<String>, String>;

/// Danh sách model của một cặp (địa chỉ, khóa).
#[derive(Default)]
pub(super) struct ModelList {
    source: (String, String),
    items: Vec<String>,
    error: String,
    pending: Option<Receiver<Fetched>>,
    filter: String,
}

impl ModelList {
    fn fetch(&mut self, ctx: &egui::Context, url: &str, key: &str) {
        self.source = (url.to_string(), key.to_string());
        self.items.clear();
        self.error.clear();
        let (tx, rx) = channel();
        let (url, key, ctx) = (url.to_string(), key.to_string(), ctx.clone());
        std::thread::spawn(move || {
            let _ = tx.send(client::list_models(&url, &key));
            ctx.request_repaint();
        });
        self.pending = Some(rx);
    }

    fn poll(&mut self) {
        if let Some(result) = self.pending.as_ref().and_then(|r| r.try_recv().ok()) {
            match result {
                Ok(items) => self.items = items,
                Err(e) => self.error = e,
            }
            self.pending = None;
        }
    }
}

/// Ô nhập và ô chọn có viền rõ, vì mặc định của egui là trắng trên thẻ trắng.
fn style_inputs(ui: &mut egui::Ui, pal: &Palette) {
    let v = ui.visuals_mut();
    v.extreme_bg_color = pal.canvas_bg;
    v.text_edit_bg_color = Some(pal.canvas_bg);
    for (w, border) in [
        (&mut v.widgets.inactive, pal.border),
        (&mut v.widgets.hovered, pal.text_muted),
        (&mut v.widgets.open, pal.teal),
    ] {
        w.bg_stroke = Stroke::new(1.0, border);
        w.weak_bg_fill = pal.canvas_bg;
        w.corner_radius = CornerRadius::same(8);
    }
    ui.spacing_mut().interact_size.y = 30.0;
}

fn section(ui: &mut egui::Ui, pal: &Palette, title: &str) {
    ui.label(
        RichText::new(title)
            .size(14.0)
            .strong()
            .color(pal.text_strong),
    );
}

fn caption(ui: &mut egui::Ui, pal: &Palette, text: &str) {
    ui.add_space(10.0);
    ui.label(RichText::new(text).size(12.0).color(pal.text_muted));
}

fn line(value: &mut String) -> TextEdit<'_> {
    TextEdit::singleline(value)
        .desired_width(f32::INFINITY)
        .margin(egui::Margin::symmetric(8, 6))
}

impl AiPanel {
    /// Các ô cấu hình trong Cài đặt; thay đổi được lưu ngay.
    pub(crate) fn settings_ui(
        &mut self,
        ui: &mut egui::Ui,
        pal: &Palette,
        dir: Option<&std::path::PathBuf>,
        is_en: bool,
    ) {
        self.ensure_loaded(dir);
        self.models.poll();
        let txt = |vi: &'static str, en: &'static str| if is_en { en } else { vi };
        setting_card(ui, pal, |ui| {
            style_inputs(ui, pal);
            section(ui, pal, txt("Kết nối", "Connection"));
            let mut changed = false;
            let custom = txt("Tùy chỉnh", "Custom");
            let current = store::PROVIDERS
                .iter()
                .find(|p| p.1 == self.base_url)
                .map_or(custom, |p| p.0);
            let mut picked = None;
            caption(ui, pal, txt("Nhà cung cấp", "Provider"));
            ComboBox::from_id_salt("nexoffice_ai_provider")
                .width(ui.available_width())
                .selected_text(current)
                .show_ui(ui, |ui| {
                    for (name, url, model) in store::PROVIDERS {
                        if ui.selectable_label(current == name, name).clicked() && current != name {
                            picked = Some((url, model));
                        }
                    }
                    if ui.selectable_label(current == custom, custom).clicked() && current != custom
                    {
                        picked = Some(("", ""));
                    }
                });
            if let Some((url, model)) = picked {
                self.base_url = url.to_string();
                self.model = model.to_string();
                self.key = store::load_key(url);
                changed = true;
            }
            caption(
                ui,
                pal,
                txt("Địa chỉ API (tương thích OpenAI)", "API base URL"),
            );
            if ui.add(line(&mut self.base_url)).changed() {
                self.key = store::load_key(&self.base_url);
                changed = true;
            }
            caption(ui, pal, "API key");
            let hint = txt("Dán khóa API vào đây", "Paste your API key");
            if ui
                .add(line(&mut self.key).password(true).hint_text(hint))
                .changed()
                && let Err(e) = store::save_key(&self.base_url, &self.key)
            {
                self.status = e;
            }
            caption(ui, pal, "Model");
            changed |= self.model_picker(ui, pal, is_en);
            if changed
                && let Some(dir) = dir
                && let Err(e) = store::save(dir, &self.base_url, &self.model)
            {
                self.status = e.to_string();
            }
        });

        ui.add_space(14.0);
        let mut dirty = false;
        setting_card(ui, pal, |ui| {
            style_inputs(ui, pal);
            section(ui, pal, txt("Câu trả lời", "Answers"));
            caption(ui, pal, txt("Độ dài tối đa", "Maximum length"));
            let options: Vec<(usize, &str)> = store::OUTPUT_LEVELS
                .iter()
                .enumerate()
                .map(|(i, l)| (i, txt(l.1, l.2)))
                .collect();
            if let Some(level) = segmented_choice(ui, pal, self.prompts.level, &options) {
                self.prompts.level = level;
                dirty = true;
            }
            let tokens = store::OUTPUT_LEVELS[self.prompts.level].3;
            let note = if tokens == 0 {
                txt("Theo giới hạn của nhà cung cấp", "Provider limit").to_string()
            } else {
                format!("{tokens} token")
            };
            ui.label(RichText::new(note).size(11.0).color(pal.text_muted));
            caption(ui, pal, txt("Tự động sửa tài liệu", "Automatic editing"));
            dirty |= ui
                .checkbox(
                    &mut self.prompts.auto_edit,
                    txt(
                        "Áp dụng đề xuất sửa ngay khi AI đề xuất",
                        "Apply proposed edits as soon as the AI proposes them",
                    ),
                )
                .changed();
            ui.label(
                RichText::new(txt(
                    "Chỉ khi bật ở đây AI mới tự sửa; mọi sửa vẫn phải khớp đúng một chỗ, \
                     hoàn tác bằng Ctrl+Z trong Word và không tự lưu tệp.",
                    "The AI only edits automatically when this is on; every edit must still \
                     match exactly one place, can be undone with Ctrl+Z in Word, and never \
                     saves the file.",
                ))
                .size(11.0)
                .color(pal.text_muted),
            );
            caption(ui, pal, txt("Chỉ dẫn riêng cho AI", "Custom instructions"));
            dirty |= ui
                .add(
                    TextEdit::multiline(&mut self.prompts.instructions)
                        .hint_text(txt(
                            "Ví dụ: trả lời ngắn, giữ nguyên thuật ngữ pháp lý",
                            "e.g. keep answers short",
                        ))
                        .desired_rows(3)
                        .desired_width(f32::INFINITY),
                )
                .changed();
        });

        ui.add_space(14.0);
        setting_card(ui, pal, |ui| {
            style_inputs(ui, pal);
            section(ui, pal, txt("Lệnh mẫu", "Prompt templates"));
            let mut remove = None;
            for (i, (name, prompt)) in self.prompts.templates.iter_mut().enumerate() {
                caption(ui, pal, txt("Tên và nội dung", "Name and prompt"));
                ui.horizontal(|ui| {
                    let width = (ui.available_width() - 80.0).max(100.0);
                    dirty |= ui.add(line(name).desired_width(width)).changed();
                    if action_button(ui, pal, txt("Xóa", "Remove"), true, true) {
                        remove = Some(i);
                    }
                });
                dirty |= ui
                    .add(
                        TextEdit::multiline(prompt)
                            .desired_rows(2)
                            .desired_width(f32::INFINITY),
                    )
                    .changed();
            }
            if let Some(i) = remove {
                self.prompts.templates.remove(i);
                dirty = true;
            }
            ui.add_space(10.0);
            if action_button(ui, pal, txt("+ Thêm lệnh", "+ Add template"), true, false) {
                self.prompts.templates.push(Default::default());
                dirty = true;
            }
        });
        if dirty
            && let Some(dir) = dir
            && let Err(e) = store::save_prompts(dir, &self.prompts)
        {
            self.status = e.to_string();
        }
        if !self.status.is_empty() {
            ui.colored_label(pal.err_text, &self.status);
        }
    }

    /// Danh sách sổ xuống, tải khi mở; ô lọc cũng dùng để nhập tên model bất kỳ.
    fn model_picker(&mut self, ui: &mut egui::Ui, pal: &Palette, is_en: bool) -> bool {
        let txt = |vi: &'static str, en: &'static str| if is_en { en } else { vi };
        let list = &mut self.models;
        let stale = list.source.0 != self.base_url || list.source.1 != self.key;
        let mut picked = None;
        let selected = if self.model.is_empty() {
            txt("Chọn model", "Choose a model")
        } else {
            &self.model
        };
        ComboBox::from_id_salt("nexoffice_ai_model")
            .width(ui.available_width())
            .selected_text(selected)
            .close_behavior(egui::PopupCloseBehavior::CloseOnClickOutside)
            .show_ui(ui, |ui| {
                if stale {
                    list.fetch(ui.ctx(), &self.base_url, &self.key);
                }
                // Chỉ tạo viền cho ô lọc, không đổi kiểu của các dòng model bên dưới.
                ui.scope(|ui| {
                    style_inputs(ui, pal);
                    let hint = txt("Lọc hoặc gõ tên", "Filter or type");
                    ui.add(line(&mut list.filter).hint_text(hint));
                });
                let typed = list.filter.trim();
                if !typed.is_empty() && !list.items.iter().any(|m| m == typed) {
                    let label = format!("{} \"{typed}\"", txt("Dùng", "Use"));
                    if ui.selectable_label(false, label).clicked() {
                        picked = Some(typed.to_string());
                    }
                }
                if list.pending.is_some() {
                    ui.spinner();
                }
                if !list.error.is_empty() {
                    ui.colored_label(pal.err_text, &list.error);
                    if ui.button(txt("Tải lại", "Retry")).clicked() {
                        list.source = Default::default();
                    }
                }
                let needle = typed.to_lowercase();
                for model in &list.items {
                    if model.to_lowercase().contains(&needle)
                        && ui.selectable_label(*model == self.model, model).clicked()
                    {
                        picked = Some(model.clone());
                    }
                }
                if picked.is_some() {
                    ui.close();
                }
            });
        let Some(model) = picked else {
            return false;
        };
        self.model = model;
        self.models.filter.clear();
        true
    }
}
