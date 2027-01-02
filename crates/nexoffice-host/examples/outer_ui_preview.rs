//! Xem trước giao diện ngoài của NexOffice (thanh tab + menu) với các module giả.
//! Chạy: `cargo run -p nexoffice-host --example outer_ui_preview` (đặt `NEX_SHOT=duong_dan.rgba` để tự chụp
//! màn hình rồi thoát; `NEX_DARK=1` cho giao diện tối; `NEX_ACTIVE=n` chọn tab).

use std::path::Path;

use nexoffice_host::{ModuleKind, NexDocumentModule, NexHostState};

struct Mock {
    kind: ModuleKind,
    title: &'static str,
    dirty: bool,
}

impl NexDocumentModule for Mock {
    fn kind(&self) -> ModuleKind {
        self.kind
    }
    fn title(&self) -> &str {
        self.title
    }
    fn is_dirty(&self) -> bool {
        self.dirty
    }
    fn file_path(&self) -> Option<&Path> {
        None
    }
    fn logic(&mut self, _ctx: &egui::Context) {}
    fn ui(&mut self, ui: &mut egui::Ui) {
        let is_en = std::env::var_os("NEX_EN").is_some();
        ui.add_space(12.0);
        ui.vertical_centered(|ui| {
            if is_en {
                ui.heading("Embedded document module area (mock)");
                ui.label(
                    "Word / Excel / PowerPoint / PDF ribbon, canvas, and status bar render here.",
                );
            } else {
                ui.heading("Vùng nội dung của app con (mô phỏng)");
                ui.label(
                    "Ribbon, canvas và thanh trạng thái của Word / Excel / PowerPoint / PDF nằm ở đây.",
                );
            }
        });
    }
}

struct Preview {
    host: NexHostState,
    frames: u32,
    shot: Option<String>,
    done: std::sync::Arc<std::sync::atomic::AtomicBool>,
}

impl eframe::App for Preview {
    fn ui(&mut self, ui: &mut egui::Ui, frame: &mut eframe::Frame) {
        self.host.render_ui_with_frame(ui, Some(frame));
        self.frames += 1;
        let ctx = ui.ctx().clone();
        if let Some(path) = self.shot.clone() {
            if self.frames == 8 {
                let (path, done) = (path.clone(), self.done.clone());
                ctx.request_screenshot(move |img| {
                    let mut raw = Vec::with_capacity(img.pixels.len() * 4 + 16);
                    raw.extend_from_slice(&(img.size[0] as u32).to_le_bytes());
                    raw.extend_from_slice(&(img.size[1] as u32).to_le_bytes());
                    for p in &img.pixels {
                        raw.extend_from_slice(&p.to_array());
                    }
                    let _ = std::fs::write(path, raw);
                    done.store(true, std::sync::atomic::Ordering::SeqCst);
                });
            }
            if self.done.load(std::sync::atomic::Ordering::SeqCst) {
                ctx.send_viewport_cmd(egui::ViewportCommand::Close);
                std::process::exit(0);
            }
        }
        ctx.request_repaint();
    }
}

fn main() -> eframe::Result {
    let dark = std::env::var_os("NEX_DARK").is_some();
    let shot = std::env::var("NEX_SHOT").ok();
    let demo_dir = std::env::var("NEX_DEMO_DIR").ok();
    let active: usize = std::env::var("NEX_ACTIVE")
        .ok()
        .and_then(|v| v.parse().ok())
        .unwrap_or(0);
    let options = eframe::NativeOptions {
        viewport: egui::ViewportBuilder::default().with_inner_size([1180.0, 720.0]),
        ..Default::default()
    };
    eframe::run_native(
        "NexOffice preview",
        options,
        Box::new(move |cc| {
            cc.egui_ctx.set_theme(if dark {
                egui::Theme::Dark
            } else {
                egui::Theme::Light
            });
            cc.egui_ctx.set_visuals(if dark {
                egui::Visuals::dark()
            } else {
                egui::Visuals::light()
            });
            let mut host = NexHostState::default();
            if shot.is_some() {
                cc.egui_ctx.global_style_mut(|s| s.animation_time = 0.0);
            }
            if std::env::var_os("NEX_FRAMELESS").is_some() {
                host.set_frameless(true);
            }
            if let Some(ref data_dir) = demo_dir {
                host.set_data_dir(Some(std::path::PathBuf::from(data_dir)));
            }
            host.set_picker_with_frame(Box::new(|_| None));
            host.set_folder_picker_with_frame(Box::new(|_| None));
            for kind in [
                ModuleKind::Word,
                ModuleKind::Sheet,
                ModuleKind::Deck,
                ModuleKind::Pdf,
            ] {
                host.register_blank_creator(
                    kind,
                    Box::new(move |_, _| {
                        Ok(Box::new(Mock {
                            kind,
                            title: "Untitled",
                            dirty: false,
                        }))
                    }),
                );
            }
            let is_en_preview = std::env::var_os("NEX_EN").is_some();
            let tabs = if is_en_preview {
                [
                    (ModuleKind::Word, "Q3 Report.docx", true),
                    (ModuleKind::Sheet, "Budget 2027.xlsx", false),
                    (ModuleKind::Deck, "Business Plan.pptx", false),
                    (ModuleKind::Pdf, "Contract.pdf", false),
                ]
            } else {
                [
                    (ModuleKind::Word, "Báo cáo quý 3.docx", true),
                    (ModuleKind::Sheet, "Ngân sách 2027.xlsx", false),
                    (ModuleKind::Deck, "Kế hoạch kinh doanh.pptx", false),
                    (ModuleKind::Pdf, "Hợp đồng.pdf", false),
                ]
            };
            let count: usize = std::env::var("NEX_TABS")
                .ok()
                .and_then(|v| v.parse().ok())
                .unwrap_or(4);
            let kinds = [
                ModuleKind::Word,
                ModuleKind::Sheet,
                ModuleKind::Deck,
                ModuleKind::Pdf,
            ];
            let titles: Vec<&'static str> = (0..count)
                .map(|i| {
                    if count <= 4 {
                        tabs[i].1
                    } else {
                        Box::leak(
                            format!("Tài liệu số {} — tên khá dài để thử co dãn", i + 1)
                                .into_boxed_str(),
                        )
                    }
                })
                .collect();
            if std::env::var_os("NEX_EMPTY").is_none() {
                for (i, title) in titles.iter().enumerate() {
                    host.open_tab(Box::new(Mock {
                        kind: kinds[i % 4],
                        title,
                        dirty: i == 0,
                    }));
                }
                host.select_tab(active.min(count.saturating_sub(1)));
            }
            if std::env::var_os("NEX_HOME").is_some() {
                host.set_home_active(true);
            }
            if std::env::var_os("NEX_VI").is_some() {
                host.set_language(&cc.egui_ctx, nexoffice_host::HostLanguage::Vi);
            } else if std::env::var_os("NEX_EN").is_some() {
                host.set_language(&cc.egui_ctx, nexoffice_host::HostLanguage::En);
            }
            if dark {
                let mut s = host.settings().clone();
                s.theme = nexoffice_host::HostTheme::Dark;
                host.apply_settings(&cc.egui_ctx, s);
            } else {
                let mut s = host.settings().clone();
                s.theme = nexoffice_host::HostTheme::Light;
                host.apply_settings(&cc.egui_ctx, s);
            }
            if std::env::var_os("NEX_LIST").is_some() {
                let mut s = host.settings().clone();
                s.home_view = nexoffice_host::HomeViewPref::List;
                host.apply_settings(&cc.egui_ctx, s);
            }
            if std::env::var_os("NEX_CLOSE_PROMPT").is_some()
                && let Some(id) = host.active_tab().map(|t| t.id)
            {
                host.request_close_tab(id);
            }
            if std::env::var_os("NEX_SETTINGS").is_some() {
                match std::env::var("NEX_SETTINGS_TAB").as_deref() {
                    Ok("appearance") => host.open_appearance_settings(),
                    Ok("ai") => host.open_ai_settings(),
                    Ok("tools") => host.open_tools_settings(),
                    _ => host.open_settings_modal(),
                }
            }
            Ok(Box::new(Preview {
                host,
                frames: 0,
                shot,
                done: Default::default(),
            }))
        }),
    )
}
