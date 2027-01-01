//! Điểm vào eframe::App duy nhất của NexOffice (Kiến trúc Mức C).
#![cfg_attr(
    all(target_os = "windows", not(debug_assertions)),
    windows_subsystem = "windows"
)]

mod graphics;
mod single_instance;
mod windows_assoc;

use std::cell::{Cell, RefCell};
use std::path::{Path, PathBuf};
use std::rc::Rc;

use eframe::egui;
use nexoffice_host::{
    ModuleKind, NexDocumentModule, NexHostState, OcrInstallAction, default_data_dir,
};
use nexoffice_mod_deck::{DeckConfig, DeckModule};
use nexoffice_mod_pdf::PdfConfig;
use nexoffice_mod_pdf::PdfModule;
use nexoffice_mod_pdf::ocr_models;
use nexoffice_mod_sheet::{SheetModule, default_services};
use nexoffice_mod_word::{WordConfig, WordModule};

/// Cấu hình Word cho một tab: gắn thư mục recovery riêng do host cấp (nếu có).
fn word_config(recovery: Option<&Path>) -> WordConfig {
    match recovery {
        Some(dir) => WordConfig::default().with_recovery_dir(dir.to_path_buf()),
        None => WordConfig::default(),
    }
}

/// Cấu hình PDF cho một tab: gắn thư mục recovery riêng do host cấp (nếu có).
fn pdf_config(recovery: Option<&Path>) -> PdfConfig {
    match recovery {
        Some(dir) => PdfConfig::default().with_recovery_dir(dir.to_path_buf()),
        None => PdfConfig::default(),
    }
}

/// Cấu hình Deck cho một tab: gắn thư mục recovery riêng do host cấp (nếu có).
fn deck_config(recovery: Option<&Path>) -> DeckConfig {
    match recovery {
        Some(dir) => DeckConfig::default().with_recovery_dir(dir.to_path_buf()),
        None => DeckConfig::default(),
    }
}

pub struct NexOfficeApp {
    host: NexHostState,
    ipc_server: Option<single_instance::Server>,
}

impl NexOfficeApp {
    fn new(
        ctx: &egui::Context,
        initial_files: Vec<PathBuf>,
        ipc_server: Option<single_instance::Server>,
    ) -> Self {
        let mut host = NexHostState::default();
        host.set_frameless(true);
        host.set_data_dir(default_data_dir());

        host.register_opener(
            ModuleKind::Sheet,
            Box::new(|_ctx, path, _recovery| {
                SheetModule::open(path, default_services())
                    .map(|m| Box::new(m) as Box<dyn NexDocumentModule>)
            }),
        );
        host.register_opener(
            ModuleKind::Word,
            Box::new(|ctx, path, recovery| {
                WordModule::open_with_config(ctx, path, word_config(recovery))
                    .map(|m| Box::new(m) as Box<dyn NexDocumentModule>)
            }),
        );
        host.register_opener(
            ModuleKind::Pdf,
            Box::new(|ctx, path, recovery| {
                PdfModule::open_with_config(ctx, path, &pdf_config(recovery))
                    .map(|m| Box::new(m) as Box<dyn NexDocumentModule>)
            }),
        );
        host.register_opener(
            ModuleKind::Deck,
            Box::new(|ctx, path, recovery| {
                DeckModule::open_with_config(ctx, path, &deck_config(recovery))
                    .map(|m| Box::new(m) as Box<dyn NexDocumentModule>)
            }),
        );

        host.register_blank_creator(
            ModuleKind::Sheet,
            Box::new(|_ctx, _recovery| {
                Ok(Box::new(SheetModule::new_blank(default_services()))
                    as Box<dyn NexDocumentModule>)
            }),
        );
        host.register_blank_creator(
            ModuleKind::Word,
            Box::new(|ctx, recovery| {
                Ok(Box::new(WordModule::new_blank_with_config(
                    ctx,
                    word_config(recovery),
                )) as Box<dyn NexDocumentModule>)
            }),
        );
        host.register_blank_creator(
            ModuleKind::Deck,
            Box::new(|ctx, recovery| {
                DeckModule::new_blank_with_config(ctx, &deck_config(recovery))
                    .map(|m| Box::new(m) as Box<dyn NexDocumentModule>)
            }),
        );
        host.register_blank_creator(
            ModuleKind::Pdf,
            Box::new(|ctx, recovery| {
                PdfModule::new_blank_with_config(ctx, &pdf_config(recovery))
                    .map(|m| Box::new(m) as Box<dyn NexDocumentModule>)
            }),
        );

        host.set_picker_with_frame(Box::new(|frame| {
            let mut dialog = rfd::FileDialog::new().add_filter(
                "Tài liệu Office / PDF",
                &[
                    "xlsx", "xlsm", "xls", "ods", "csv", "docx", "doc", "rtf", "md", "odt", "pptx",
                    "ppt", "odp", "pdf",
                ],
            );
            if let Some(parent) = frame {
                dialog = dialog.set_parent(parent);
            }
            dialog.pick_file()
        }));

        host.set_folder_picker_with_frame(Box::new(|frame| {
            let mut dialog = rfd::FileDialog::new();
            if let Some(parent) = frame {
                dialog = dialog.set_parent(parent);
            }
            dialog.pick_folder()
        }));

        host.set_ocr_models_dir(ocr_models::default_models_dir());
        host.set_ocr_downloader(std::sync::Arc::new(|| {
            let Some(target_dir) = ocr_models::default_models_dir() else {
                return Err("Không xác định được thư mục lưu mô hình OCR.".to_string());
            };
            let report = ocr_models::download_models_with_consent(true, &target_dir)?;
            Ok(format!(
                "Đã tải và xác minh SHA-256 mô hình OCR tại {}",
                report.models_dir.display()
            ))
        }));

        host.set_ocr_installer(Box::new(|action, frame| {
            let Some(target_dir) = ocr_models::default_models_dir() else {
                return Err("Không xác định được thư mục lưu mô hình OCR.".to_string());
            };
            match action {
                OcrInstallAction::InstallLocalDir => {
                    let mut dialog = rfd::FileDialog::new();
                    if let Some(parent) = frame {
                        dialog = dialog.set_parent(parent);
                    }
                    let Some(src_dir) = dialog.pick_folder() else {
                        return Err("Đã hủy chọn thư mục mô hình OCR.".to_string());
                    };
                    let report = ocr_models::install_models_from_dir(&src_dir, &target_dir)?;
                    let tess_note = if report.installed_tessdata_vi {
                        " (đã chép kèm vie.traineddata)"
                    } else {
                        ""
                    };
                    Ok(format!(
                        "Đã cài mô hình OCR vào {}{tess_note}",
                        report.models_dir.display()
                    ))
                }
                OcrInstallAction::DownloadOnline => {
                    let report = ocr_models::download_models_with_consent(true, &target_dir)?;
                    Ok(format!(
                        "Đã tải và xác minh SHA-256 mô hình OCR tại {}",
                        report.models_dir.display()
                    ))
                }
            }
        }));

        host.set_shell_integration(Box::new(windows_assoc::WindowsShellIntegration));
        host.set_thumbnail_provider(std::sync::Arc::new(|path| {
            let ext = path
                .extension()
                .and_then(std::ffi::OsStr::to_str)
                .map(|s| s.to_ascii_lowercase())
                .unwrap_or_default();
            if ext == "pdf" {
                let (w, h, rgba) = nexoffice_mod_pdf::render_pdf_thumbnail(path, 220)?;
                return Some(egui::ColorImage::from_rgba_premultiplied(
                    [w as usize, h as usize],
                    &rgba,
                ));
            }
            if matches!(
                ext.as_str(),
                "docx" | "doc" | "dotx" | "dotm" | "dot" | "rtf" | "odt" | "md" | "txt"
            ) {
                let (w, h, rgba) = nexoffice_mod_word::render_word_thumbnail(path, 220)?;
                return Some(egui::ColorImage::from_rgba_unmultiplied(
                    [w as usize, h as usize],
                    &rgba,
                ));
            }
            if matches!(ext.as_str(), "pptx" | "ppt" | "odp") {
                let (w, h, rgba) = nexoffice_mod_deck::render_deck_thumbnail(path, 220)?;
                return Some(egui::ColorImage::from_rgba_premultiplied(
                    [w as usize, h as usize],
                    &rgba,
                ));
            }
            if matches!(ext.as_str(), "xlsx" | "xlsm" | "xls" | "ods" | "csv") {
                let pdf_bytes = nexoffice_mod_sheet::render_sheet_preview_pdf(path)?;
                let (w, h, rgba) = nexoffice_mod_pdf::render_pdf_bytes_thumbnail(pdf_bytes, 220)?;
                return Some(egui::ColorImage::from_rgba_premultiplied(
                    [w as usize, h as usize],
                    &rgba,
                ));
            }
            None
        }));

        if let Some(ref server) = ipc_server {
            server.bind_context(ctx);
        }

        let restore_errors = host.restore_session(ctx);
        if !restore_errors.is_empty() {
            host.set_notice(restore_errors.join(" | "));
        }
        // Sau crash: mở lại bản chưa lưu, trước tệp người dùng vừa yêu cầu mở.
        host.open_recovery_tabs(ctx);
        for path in initial_files {
            host.open_path_or_notice(ctx, &path);
        }

        Self { host, ipc_server }
    }
}

impl eframe::App for NexOfficeApp {
    fn logic(&mut self, ctx: &egui::Context, frame: &mut eframe::Frame) {
        if let Some(ref server) = self.ipc_server {
            let messages = server.drain();
            let mut should_focus = false;
            for msg in messages {
                match msg {
                    single_instance::Incoming::Open(msg) => {
                        should_focus |= msg.focus || !msg.files.is_empty();
                        for path in msg.files {
                            self.host.open_path_or_notice(ctx, &path);
                        }
                    }
                    single_instance::Incoming::Command(cmd) => {
                        let single_instance::CommandRequest {
                            method,
                            param,
                            reply,
                        } = cmd;
                        let line = match method.as_str() {
                            "active_document" => match self.host.active_document_info() {
                                Some(info) => single_instance::encode_active_response(
                                    match info.kind {
                                        nexoffice_host::ModuleKind::Word => "word",
                                        nexoffice_host::ModuleKind::Sheet => "sheet",
                                        nexoffice_host::ModuleKind::Deck => "deck",
                                        nexoffice_host::ModuleKind::Pdf => "pdf",
                                    },
                                    &info.title,
                                    info.path.as_deref(),
                                    info.dirty,
                                ),
                                None => {
                                    single_instance::encode_error_response("no_active_document")
                                }
                            },
                            "read_active" => match self.host.read_active_text() {
                                Some(text) => single_instance::encode_text_response(&text),
                                None => single_instance::encode_error_response("no_active_text"),
                            },
                            "active_outline" => {
                                let text = self.host.active_outline();
                                if text.is_empty() {
                                    single_instance::encode_error_response("no_outline")
                                } else {
                                    single_instance::encode_text_response(&text)
                                }
                            }
                            "search_active" => {
                                let query = param.unwrap_or_default();
                                if query.trim().is_empty() {
                                    single_instance::encode_error_response("invalid_query")
                                } else {
                                    let text = self.host.search_active_text(&query);
                                    if text.is_empty() {
                                        single_instance::encode_error_response("no_match")
                                    } else {
                                        single_instance::encode_text_response(&text)
                                    }
                                }
                            }
                            _ => single_instance::encode_error_response("unknown_method"),
                        };
                        let _ = reply.send(line);
                    }
                }
            }
            if should_focus {
                ctx.send_viewport_cmd(egui::ViewportCommand::Focus);
            }
        }
        self.host.run_logic_with_frame(ctx, Some(frame));
    }

    fn raw_input_hook(&mut self, ctx: &egui::Context, raw: &mut egui::RawInput) {
        self.host.raw_input_hook(ctx, raw);
    }

    fn ui(&mut self, ui: &mut egui::Ui, frame: &mut eframe::Frame) {
        // Runtime craft-ui: một lần mỗi khung hình, đầu pass UI, dùng chung cho mọi module.
        gridcraft_ui_egui::framework::before_ui(ui.ctx(), &*frame);
        self.host.render_ui_with_frame(ui, Some(frame));
    }

    fn on_exit(&mut self, _gl: Option<&eframe::glow::Context>) {
        let _ = self.host.save_session();
    }
}

fn run_with_renderer(
    renderer: eframe::Renderer,
    choice: graphics::RendererChoice,
    files: Vec<PathBuf>,
    ipc_server: Rc<RefCell<Option<single_instance::Server>>>,
    started: Rc<Cell<bool>>,
) -> eframe::Result {
    let options = graphics::native_options(renderer, choice);
    eframe::run_native(
        "NexOffice",
        options,
        Box::new(move |cc| {
            started.set(true);
            // Runtime khung của craft-ui cài một lần cho Context duy nhất; GridCraft là module đầu tiên.
            if let Err(e) = gridcraft_ui_egui::framework::install(&cc.egui_ctx) {
                eprintln!("NexOffice: {e}");
            }
            gridcraft_ui_egui::SheetApp::setup_context(&cc.egui_ctx, false);
            let server = ipc_server.borrow_mut().take();
            Ok(Box::new(NexOfficeApp::new(&cc.egui_ctx, files, server)))
        }),
    )
}

fn main() -> eframe::Result {
    let raw_files: Vec<PathBuf> = std::env::args_os().skip(1).map(PathBuf::from).collect();
    let files = single_instance::absolutize(&raw_files);

    let ipc_server = Rc::new(RefCell::new(match single_instance::claim(&files) {
        single_instance::Claim::HandedOff => return Ok(()),
        single_instance::Claim::Primary(server) => Some(server),
        single_instance::Claim::Alone => None,
    }));

    let choice = graphics::renderer_choice(std::env::var("NEXOFFICE_RENDERER").ok().as_deref());
    let first = graphics::initial_renderer(choice);
    let started = Rc::new(Cell::new(false));
    let result = run_with_renderer(
        first,
        choice,
        files.clone(),
        Rc::clone(&ipc_server),
        Rc::clone(&started),
    );

    match result {
        Err(ref err)
            if matches!(err, eframe::Error::Wgpu(_))
                && graphics::should_retry_with_glow(choice, started.get()) =>
        {
            eprintln!("NexOffice: wgpu khởi tạo thất bại ({err}), chuyển sang OpenGL (Glow)...");
            run_with_renderer(eframe::Renderer::Glow, choice, files, ipc_server, started)
        }
        other => other,
    }
}
