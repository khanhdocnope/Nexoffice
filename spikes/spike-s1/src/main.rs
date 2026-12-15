//! Spike S1 skeleton: 1 eframe::App hosting SheetApp (Grid) + SlideApp (Deck) in 1 egui::Context.
//! NOTE: Adapt exact constructor/platform args against the pinned v0.20.0 crate signatures during P1 build.

use eframe::egui;

#[derive(Clone, Copy, PartialEq, Eq)]
enum ActiveTab {
    Sheet,
    Deck,
}

struct SpikeS1App {
    active: ActiveTab,
    // sheet: gridcraft_ui_egui::SheetApp,
    // deck: deckcraft_ui_egui::SlideApp,
}

impl eframe::App for SpikeS1App {
    fn logic(&mut self, ctx: &egui::Context, _frame: &mut eframe::Frame) {
        // 1. Host calls embed::before_input once per frame
        // 2. Call logic() for BOTH modules every frame so background jobs/control stay alive:
        // self.sheet.logic(ctx);
        // self.deck.logic(ctx);
        let _ = ctx;
    }

    fn ui(&mut self, ui: &mut egui::Ui, _frame: &mut eframe::Frame) {
        // Host calls embed::before_ui(ui.ctx(), frame) once
        egui::TopBottomPanel::top("spike_tabs").show_inside(ui, |ui| {
            ui.horizontal(|ui| {
                ui.selectable_value(&mut self.active, ActiveTab::Sheet, "Sheet (GridCraft)");
                ui.selectable_value(&mut self.active, ActiveTab::Deck, "Deck (DeckCraft)");
            });
        });

        egui::CentralPanel::default().show_inside(ui, |ui| match self.active {
            ActiveTab::Sheet => {
                // self.sheet.ui(ui);
                ui.label("SheetApp surface");
            }
            ActiveTab::Deck => {
                // self.deck.ui(ui);
                ui.label("SlideApp surface");
            }
        });
    }
}

fn main() -> eframe::Result {
    let options = eframe::NativeOptions::default();
    eframe::run_native(
        "NexOffice Spike S1",
        options,
        Box::new(|_cc| {
            // Install Craft runtime ONCE here via embed::install(&cc.egui_ctx, spec, fonts)
            // Construct SheetApp and SlideApp sharing the same Host/Context
            Ok(Box::new(SpikeS1App {
                active: ActiveTab::Sheet,
            }))
        }),
    )
}
