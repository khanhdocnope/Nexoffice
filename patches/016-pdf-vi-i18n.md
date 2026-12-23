# 016 — Bảng dịch tiếng Việt nhúng cho PDF

- **Tệp upstream sửa/thêm:**
  - `upstream/pdf/crates/ui-egui/src/i18n/vi.rs` (mới)
  - `upstream/pdf/crates/ui-egui/src/i18n.rs`
  - `upstream/pdf/crates/ui-egui/src/app.rs`
- **Marker:** `// nex: patch 016`
- **Nguyên nhân:** PDF phụ thuộc `CRAFT_I18N_DIR`; ngoài ra `set_language_for_host("vi")` ghi đè `self.language = lang.code()` (vốn trả về `"en"` khi chưa nhúng catalog ngoài), làm mất tùy chọn tiếng Việt.
- **Cách sửa:** Giữ nguyên `"vi"` trong `set_language_for_host`, nhúng bảng dịch tiếng Việt tối gọn (menu `Tệp/Chỉnh sửa/Xem/Ký số/Cửa sổ/Trợ giúp`, công cụ trang/OCR/ký, hộp thoại chung) qua thread-local `NEX_VI`. Giữ nguyên khóa tiếng Anh cho command id, CLI, MCP và test upstream.
