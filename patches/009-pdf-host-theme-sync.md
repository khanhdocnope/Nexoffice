# Patch 009 — `pdf`: đồng bộ chế độ màu từ host NexOffice

- **Loại**: `host-integration`
- **Tệp upstream**: `upstream/pdf/crates/ui-egui/src/app.rs`
- **Lý do**: `nexoffice-mod-pdf` không phụ thuộc trực tiếp vào `craft` (để không sửa `Cargo.toml`/`Cargo.lock`), nhưng cần truyền lựa chọn màu (`"system" | "light" | "dark"`) từ host xuống `PdfCraftApp::set_theme_preference`.
- **Thay đổi**: thêm `pub fn set_theme_pref_for_host(&mut self, pref: &str)` ngay cạnh `set_language_for_host`.
