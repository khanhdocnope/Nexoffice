# Patch 003 — `api`: Mở API nhúng cho 4 module trong `crates/ui-egui`

## Trạng thái từng module

- **Host (`crates/nexoffice-host` & `apps/nexoffice`)**:
  - `HostFrame` + `scope_parent_frame` / `with_parent_frame` truyền `&eframe::Frame` từ cửa sổ chính tới hộp thoại tệp (`rfd`, `FilePanels::pump_with`) của cả 4 module.
  - Quản lý tab, lưu/đóng/hỏi lưu lần lượt khi thoát, kéo-thả tệp thông minh (`accepts_dropped_files` + vùng thanh tab), tệp gần đây & khôi phục phiên (`%LOCALAPPDATA%\NexOffice`), single-instance Named Pipe Windows, chuyển ngôn ngữ `Auto`/`VI`/`EN` tức thời xuống cả 4 tab, hộp thoại cài đặt OCR có xác nhận.
  - Đăng ký `new_blank` và `open` đầy đủ cho cả 4 module (`Sheet`, `Word`, `Deck`, `Pdf`).
- **Sheet (`nexoffice-mod-sheet` & `upstream/gridcraft/crates/ui-egui`)**:
  - `is_dirty()`, `current_path()`, `current_title()`, `save_active()`, `save_as_active()`, `save_pending()`, `arboard` clipboard + `craft-print` + tùy chọn riêng `%LOCALAPPDATA%\NexOffice\sheet`, chuyển đổi ngôn ngữ `set_language`.
- **Word (`nexoffice-mod-word` & `upstream/wordcraft/crates/ui-egui`)**:
  - `WordApp::embedded()` dùng `AppShell::embedded(...)` với `WindowKey` riêng từng tab, `SharedSettings<Prefs>` dưới `%LOCALAPPDATA%\NexOffice\word`, recovery, `Spool` in ấn, `WordConfig` (`language`, `data_dir`), `save_as`, `pump_file_panels_with_parent`, `set_language`.
- **Deck (`nexoffice-mod-deck` & `upstream/deckcraft/deckcraft-main/crates/ui-egui`)**:
  - `SlideApp::new_embedded_in(ctx, host, Location)` + `AppShell::embedded(self.shell_key)` tránh đụng `WindowKey::main()` giữa nhiều tab; sửa `input_pass` để luôn truyền `self.host` của Deck trong chế độ nhúng; giữ nguyên hành vi standalone khi `!embedded`.
  - `app/files.rs`: thêm `save_as_for_host()`, `flush_settings_for_host()`, dùng `Location::Dir(%LOCALAPPDATA%\NexOffice\deck)`.
  - `DeckModule`: hỗ trợ `new_blank` (`start_for_host`), `save_as`, `with_parent_frame` cho `FilePanels::pump`, toàn màn hình `ViewportCommand::Fullscreen` khi `Show` (không phải Reading View), `set_language`, và giữ `Drop` chỉ gọi `cleanup_print_previews()`.
- **Pdf (`nexoffice-mod-pdf` & `upstream/pdfcraft/crates/ui-egui` & `crates/ocr`)**:
  - `PdfCraftApp::new_embedded(ctx, settings_dir)` dùng `AppShell::embedded(app.shell_key)` + ẩn nút Home và `doc_tabs::strip` trong `chrome.rs` (1 `PdfCraftApp` = 1 tab host, không lồng thanh tab); không dùng `DesktopWindows`; tắt cập nhật `ViewportCommand::Title` trong `sync_titles` khi nhúng; hỗ trợ `embedded_ui_with_frame`, `pump_file_panels_with`, `create_blank_for_host`, `accepts_dropped_files`, `set_language_for_host`, `settings::open_in`.
  - `pdfcraft-ocr`: thêm `("vi", "vie")` vào `tesseract::LANGUAGE_CODES`/`LANGUAGE_NAMES`, thêm `Models::register_extra_dir` để tìm mô hình trong `%LOCALAPPDATA%\NexOffice\pdf\models` mà không cần `unsafe set_var`.
  - `ocr_models.rs`: cài offline từ thư mục cục bộ hoặc tải 1 lần khi người dùng đồng ý rõ ràng (URL cố định + kiểm SHA-256).

## Giới hạn / Rủi ro cần kiểm chứng thêm trên Windows

- **Runtime chung (`gridcraft_ui_egui::framework::install`)**: dùng chung cho `egui::Context`; `WordModule::system_clipboard()` chưa thay pipeline clipboard gốc nếu chưa cài đặt ở runtime chung.
- **Audio DeckCraft**: `SlideApp::new_embedded_in` hiện truyền `audio_out: None` vì workspace gốc không đóng gói crate `cpal` trong `Cargo.lock` cho backend audio; trình phát/timeline video và slide show chạy bình thường nhưng chưa phát âm thanh qua `cpal`.
- **OCR tiếng Việt (`.onnx` vs Tesseract)**: mô hình `ocrs` gốc chỉ nhận dạng chữ Latin không dấu; OCR dấu tiếng Việt ở 300 DPI cần `tesseract` CLI + gói `vie.traineddata` (được `ocr_models` hỗ trợ chép kèm ngoại tuyến).
