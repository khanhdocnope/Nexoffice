//! Điểm vào eframe::App duy nhất của NexOffice (Kiến trúc Mức C).

use eframe::egui;
use nexoffice_host::NexHostState;

pub struct NexOfficeApp {
    host: NexHostState,
}

impl Default for NexOfficeApp {
    fn default() -> Self {
        Self {
            host: NexHostState::default(),
        }
    }
}

impl eframe::App for NexOfficeApp {
    fn logic(&mut self, ctx: &egui::Context, _frame: &mut eframe::Frame) {
        self.host.run_logic_all(ctx);
    }

    fn ui(&mut self, ui: &mut egui::Ui, _frame: &mut eframe::Frame) {
        self.host.render_ui(ui.ctx());
    }
}

fn main() -> eframe::Result {
    let options = eframe::NativeOptions::default();
    eframe::run_native(
        "NexOffice",
        options,
        Box::new(|_cc| Ok(Box::new(NexOfficeApp::default()))),
    )
}
