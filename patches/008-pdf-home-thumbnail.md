# Patch 008 — `pdf`: hàm tạo ảnh thu nhỏ trang 1 cho Trang chủ NexOffice

- **Loại**: `host-integration`
- **Tệp upstream**: `upstream/pdf/crates/ui-egui/src/app.rs`, `upstream/pdf/crates/ui-egui/src/lib.rs`
- **Lý do**: Trang chủ NexOffice cần hiển thị ảnh xem trước trang 1 thật cho các tệp PDF mà không phải thêm phụ thuộc mới vào `Cargo.lock`.
- **Thay đổi**: thêm hàm công khai `pdfcraft_ui_egui::render_pdf_thumbnail_rgba(path, max_height)` (gọi `pdfcraft_render::PageRenderer` với `preview = true`, trả về `(width, height, rgba_bytes)` nếu tệp hợp lệ, không mật khẩu và kích thước <= 128 MB).
- **Adapter**: `nexoffice_mod_pdf::render_pdf_thumbnail` chuyển tiếp hàm này để `nexoffice` chạy trên luồng nền có cache.
