# 015 — Bảng dịch tiếng Việt nhúng cho PowerPoint

- **Tệp upstream sửa/thêm:**
  - `upstream/powerpoint/crates/ui-egui/src/i18n/vi.rs` (mới)
  - `upstream/powerpoint/crates/ui-egui/src/i18n.rs`
  - `upstream/powerpoint/crates/ui-egui/src/app.rs`
- **Marker:** `// nex: patch 015`
- **Nguyên nhân:** PowerPoint chưa liệt kê `vi` trong `LANGUAGES` và phụ thuộc `CRAFT_I18N_DIR`, nên khi NexOffice đặt `Tiếng Việt` thì giao diện PowerPoint vẫn hiện tiếng Anh.
- **Cách sửa:** Nhúng bảng dịch tiếng Việt tối gọn (tab ribbon, Backstage, lệnh trang chiếu/chuyển cảnh/hoạt ảnh/trình chiếu/nút chung) qua thread-local `NEX_VI` đồng bộ trong `ui_pass()`. Giữ nguyên khóa tiếng Anh và không ảnh hưởng test upstream.
