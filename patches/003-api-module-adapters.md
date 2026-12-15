# Patch 003 — `api`: Mở API nhúng cho 4 module trong `crates/ui-egui`

- **GridCraft (`SheetApp`)**: Đã có `pub fn new(session, services)`, `pub fn logic(&mut self, ctx)`, `pub fn ui(&mut self, ui)` — chỉ cần lộ `is_dirty()` và `current_path()`.
- **DeckCraft (`SlideApp`)**: Đã có `pub fn new(ctx, platform)`, `pub fn logic(&mut self, ctx)`, `pub fn ui(&mut self, ui)` — giữ ngoại lệ `PopupApp` cho chế độ trình chiếu toàn màn hình.
- **WordCraft (`WordApp`)**: Đã có `pub fn new(session, services)`, `pub fn logic(&mut self, ctx)`, `pub fn ui(&mut self, ui)` (như `WebShell`) — bỏ chế độ `RootViewportMode::Windowless` của desktop wrapper.
- **PdfCraft (`PdfCraftApp`)**: Trong `crates/ui-egui/src/app.rs` (1.019 dòng), thêm `pub fn logic_embedded(&mut self, ctx: &egui::Context)` và `pub fn ui_embedded(&mut self, ui: &mut egui::Ui)` bọc quanh `begin_logic`/`logic_unguarded` và `begin_ui`/`ui_unguarded`/`end_ui` hiện có.
