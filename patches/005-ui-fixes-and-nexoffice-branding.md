# Patch 005 — `ui`: sửa bug giao diện khi nhúng + hiển thị tên NexOffice

- **Loại**: `ui` / `fix`
- **Phần A — bug giao diện**
  - `crates/nexoffice-host/src/lib.rs`: thanh `nexoffice_tab_bar` có `Frame` lề (10, 6), `interact_size.y = 26`, `button_padding = (8, 4)`; danh sách tab nằm trong `ScrollArea::horizontal` thay cho `horizontal_wrapped` (dấu tiếng Việt không còn bị cắt, thanh luôn một hàng).
  - `upstream/{pdfcraft,wordcraft,deckcraft}/.../ui-egui`: `.title_bar(...)` → `.title_bar_if(!embedded, ...)` (`chrome.rs`, `app/frame.rs`, `app.rs`) để không vẽ TitleBar và nút `— □ ×` giả trong tab. GridCraft đã tắt `Chrome::title_bar` từ `nexoffice-mod-sheet`.
- **Phần B — thương hiệu**
  - Mỗi `ui-egui` có `i18n::brand()` (chỉ hoạt động khi **tắt** `upstream-net`): thay `PdfCraft/WordCraft/DeckCraft/GridCraft/ArtCraft` → `NexOffice` trên kết quả dịch, không đổi khóa dịch nên bản dịch cũ vẫn dùng được. Bản upstream (`upstream-net`) và test upstream không đổi.
  - PDF: `brand.rs`, `dialogs/about.rs` không còn `include_bytes!` tới `docs/brand/` trong bản NexOffice (dùng `assets/app-icon/nexoffice-mark.svg`).
  - Deck: `flavor::app_name()`, `BRAND_MARK` (About / Backstage / Info) → NexOffice.
  - Grid: tiêu đề hộp thoại (`message`) và `channel::name()` → NexOffice.
- **Sửa lỗi biên dịch có sẵn**
  - `deckcraft ... app.rs`: `FrameInput::host` là `Option<Arc<Host>>` → bọc `Arc::new(self.host.clone())`.
  - `nexoffice-mod-deck`: `cfg(not(target_arch = "windows"))` → `target_os` (trên Windows cả hai khối cùng biên dịch).
  - `nexoffice-cli/src/mcp.rs`: `wordcraft_mcp::tools::{tool_definitions, call_tool}`, `deckcraft_engine::AutomationRoots::new(&[PathBuf], &[PathBuf])`, `pdf_tool_json(&def)`.
- **Còn nợ**: chuỗi dùng `format!`/`ui.label` thô (không qua `tl!`/`tr`) chưa được lọc; chưa chạy `cargo test` và chưa xem giao diện thật trên Windows.
- **Thanh ngoài mới (`crates/nexoffice-host`)**: bỏ menu Tệp/Mới/Lưu/Lưu thành (trùng với app con; phím tắt Ctrl+O/S/W vẫn hoạt động), thêm nút `+` ở góc phải (Mở tệp, Tạo Word/Excel/PowerPoint/PDF, Gần đây, cài OCR) và menu ngôn ngữ gọn (Auto/VI/EN). Tab co dãn: tab đang chọn giữ chỗ rộng, các tab còn lại chia đều chỗ còn lại, tiêu đề dài cắt bằng "…", quá nhiều thì cuộn ngang. Màn hình chào khi chưa mở tệp có 4 ô tạo mới + danh sách gần đây.
- **Font**: nhúng Inter (OFL, `assets/fonts/`) làm font dự phòng cho chữ của host để không vỡ dấu tiếng Việt.
- **Xem trước**: `cargo run -p nexoffice-host --example outer_ui_preview` (module giả).
