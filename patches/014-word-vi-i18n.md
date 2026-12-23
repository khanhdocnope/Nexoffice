# 014 — Bảng dịch tiếng Việt nhúng cho Word

- **Tệp upstream sửa/thêm:**
  - `upstream/word/crates/ui-egui/src/i18n/vi.rs` (mới)
  - `upstream/word/crates/ui-egui/src/i18n.rs`
  - `upstream/word/crates/ui-egui/src/app.rs`
- **Marker:** `// nex: patch 014`
- **Nguyên nhân:** Word đọc catalog từ `CRAFT_I18N_DIR` (`storytold/craft-i18n`); bản build ngoại tuyến của NexOffice không kèm thư mục đó nên dù chọn `Tiếng Việt`, menu/ribbon/Backstage Word vẫn hiện tiếng Anh.
- **Cách sửa:** Nhúng bảng dịch tiếng Việt tối gọn (tab ribbon, Backstage, lệnh Home/Chèn/Bố cục/Xem lại/Xem, nút chung) dùng thread-local `NEX_VI` (tắt mặc định trong `cfg!(test)` khi `auto`). Giữ nguyên khóa tiếng Anh cho command id, CLI, MCP và test upstream.
