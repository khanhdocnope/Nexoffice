# Patch 003 — `api`: Mở API nhúng cho 4 module trong `crates/ui-egui`

- **GridCraft (`SheetApp`)**: Đã có `pub fn new(session, services)`, `pub fn logic(&mut self, ctx)`, `pub fn ui(&mut self, ui)` — đã thêm trong `app/files.rs` (đánh dấu `nex: patch 003`): `is_dirty()`, `current_path()`, `current_title()`, `save_active()`. **Trạng thái: đã viết, chưa biên dịch.**
- **DeckCraft (`SlideApp`)**: Đã có `pub fn new(ctx, platform)`, `pub fn logic(&mut self, ctx)`, `pub fn ui(&mut self, ui)` — giữ ngoại lệ `PopupApp` cho chế độ trình chiếu toàn màn hình.
- **WordCraft (`WordApp`)**: Đã có `pub fn new(session, services)`, `pub fn logic(&mut self, ctx)`, `pub fn ui(&mut self, ui)` (như `WebShell`) — bỏ chế độ `RootViewportMode::Windowless` của desktop wrapper.
- **PdfCraft (`PdfCraftApp`)**: Trong `crates/ui-egui/src/app.rs` (1.019 dòng), thêm `pub fn logic_embedded(&mut self, ctx: &egui::Context)` và `pub fn ui_embedded(&mut self, ui: &mut egui::Ui)` bọc quanh `begin_logic`/`logic_unguarded` và `begin_ui`/`ui_unguarded`/`end_ui` hiện có.

## Tiến độ theo module

- Sheet: patch + adapter `nexoffice-mod-sheet` + host (tab, đóng/lưu, mở tệp, kéo-thả, Ctrl+S) — đã viết, chưa biên dịch (môi trường không có cargo/mạng).
- Word: patch (`documents.rs`: `embedded()`, `is_dirty()`, `current_path()`, `current_title()`, `save_active()`; `windows.rs`: `set_single_window()`; `file_dialogs.rs`: `is_picking_file()`) + adapter `nexoffice-mod-word` + host (SaveOutcome Pending cho Save As, hỏi lưu lần lượt khi thoát app) — đã viết, chưa biên dịch.
- Pdf: patch (`app.rs`: `embedded_logic()` không chạy close path, `embedded_ui()`, tách `ui_pass(ui, Option<&Frame>)`, `is_dirty()`, `current_path()`, `current_title()`, `is_busy_saving()`) + adapter `nexoffice-mod-pdf` (mở tệp ở nền: tên/đường dẫn lấy từ tệp yêu cầu cho đến khi tab của PdfCraft xuất hiện) — đã viết, chưa biên dịch. `embed::before_ui` gọi một lần mỗi khung hình ở `apps/nexoffice`.
- Deck: patch (`app.rs`: `new_embedded(ctx, host)` + `Parts` tách `new` khỏi việc cài runtime/host, cờ `embedded` bỏ close path trong `logic`; `app/files.rs`: `is_dirty()`, `current_path()`, `current_title()`, `save_active_for_host()`, `is_saving()`; `lib.rs`: trường `embedded`) + adapter `nexoffice-mod-deck` — đã viết, chưa biên dịch. `SlideApp::new` giữ nguyên hành vi cho app DeckCraft gốc. Chế độ trình chiếu toàn màn hình (`PopupApp`) chưa gắn.
- Host: sửa đọc kéo-thả theo egui fork (`DroppedFile::path()`); host lấy tệp kéo-thả khỏi `RawInput` trước khi module thấy.

## Rủi ro đã biết (cần chạy thử để xác nhận)

- Runtime `craft-ui` cài một lần cho Context (`gridcraft_ui_egui::framework::install` ở `main`); Word không tự cài. Clipboard/system reader/placement của spec Word chưa có.
- Phông chữ: `SheetApp::setup_context` và logic phông của WordApp cùng ghi vào egui; chuyển tab có thể đổi phông.
- Hộp thoại tệp của Word chạy không có cửa sổ cha (`pump_with(..., None::<&eframe::Frame>)`).
- Word chưa có settings/recovery/in ấn (Services mặc định, không `with_settings`).
- Pdf: PdfCraftApp có thanh tab và tab Home riêng, nên mỗi tab host có thêm thanh tab bên trong; chưa có settings, agents, recovery (`PdfCraftApp::new` dùng dịch vụ mặc định).
- Deck: settings để trong bộ nhớ (`Location::Memory`, có thể bị `resolve_named` đổi sang thư mục thật); không audio, không control, không agents; hộp thoại tệp không có cửa sổ cha.
- Kéo-thả: vì host lấy tệp thả khỏi `RawInput`, thao tác kéo tệp vào trang của PdfCraft/DeckCraft (chèn trang/ảnh) có thể không còn nhận được.
- Pdf: `save_active` trả `false` cả khi hộp thoại đang chờ lẫn khi lỗi; adapter phân biệt bằng `is_busy_saving()`.
