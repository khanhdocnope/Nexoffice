//! Điểm vào eframe::App duy nhất của NexOffice (Kiến trúc Mức C).

use std::path::PathBuf;

use eframe::egui;
use nexoffice_host::{ModuleKind, NexHostState};
use nexoffice_mod_deck::DeckModule;
use nexoffice_mod_pdf::PdfModule;
use nexoffice_mod_sheet::{SheetModule, default_services};
use nexoffice_mod_word::WordModule;

pub struct NexOfficeApp {
    host: NexHostState,
}

impl NexOfficeApp {
    fn new(ctx: &egui::Context, initial_files: Vec<PathBuf>) -> Self {
        let mut host = NexHostState::default();
        host.register_opener(
            ModuleKind::Sheet,
            Box::new(|_ctx, path| {
                SheetModule::open(path, default_services())
                    .map(|m| Box::new(m) as Box<dyn nexoffice_host::NexDocumentModule>)
            }),
        );
        host.register_opener(
            ModuleKind::Word,
            Box::new(|ctx, path| {
                WordModule::open(ctx, path)
                    .map(|m| Box::new(m) as Box<dyn nexoffice_host::NexDocumentModule>)
            }),
        );
        host.register_opener(
            ModuleKind::Pdf,
            Box::new(|ctx, path| {
                PdfModule::open(ctx, path)
                    .map(|m| Box::new(m) as Box<dyn nexoffice_host::NexDocumentModule>)
            }),
        );
        host.register_opener(
            ModuleKind::Deck,
            Box::new(|ctx, path| {
                DeckModule::open(ctx, path)
                    .map(|m| Box::new(m) as Box<dyn nexoffice_host::NexDocumentModule>)
            }),
        );
        host.set_picker(Box::new(|| {
            rfd::FileDialog::new()
                .add_filter(
                    "Tài liệu Office / PDF",
                    &[
                        "xlsx", "xlsm", "xls", "ods", "csv", "docx", "doc", "rtf", "md", "odt",
                        "pptx", "ppt", "odp", "pdf",
                    ],
                )
                .pick_file()
        }));
        for path in initial_files {
            // Lỗi mở tệp dòng lệnh hiện ở thanh thông báo của host ở khung hình đầu.
            let _ = host.open_path(ctx, &path);
        }
        Self { host }
    }
}

impl eframe::App for NexOfficeApp {
    fn logic(&mut self, ctx: &egui::Context, _frame: &mut eframe::Frame) {
        self.host.run_logic_all(ctx);
    }

    fn raw_input_hook(&mut self, ctx: &egui::Context, raw: &mut egui::RawInput) {
        self.host.raw_input_hook(ctx, raw);
    }

    fn ui(&mut self, ui: &mut egui::Ui, frame: &mut eframe::Frame) {
        // Runtime craft-ui: một lần mỗi khung hình, đầu pass UI, dùng chung cho mọi module.
        gridcraft_ui_egui::framework::before_ui(ui.ctx(), &*frame);
        self.host.render_ui(ui);
    }
}

fn main() -> eframe::Result {
    let files: Vec<PathBuf> = std::env::args_os().skip(1).map(PathBuf::from).collect();
    let options = eframe::NativeOptions::default();
    eframe::run_native(
        "NexOffice",
        options,
        Box::new(move |cc| {
            // Runtime khung của craft-ui cài một lần cho Context duy nhất; GridCraft là module đầu tiên.
            if let Err(e) = gridcraft_ui_egui::framework::install(&cc.egui_ctx) {
                eprintln!("NexOffice: {e}");
            }
            gridcraft_ui_egui::SheetApp::setup_context(&cc.egui_ctx, false);
            Ok(Box::new(NexOfficeApp::new(&cc.egui_ctx, files)))
        }),
    )
}
