# Cổng duyệt G5 — 4 Module Adapters (Chờ chạy CI & Windows)

- [x] Hoàn thiện 4 crate adapter `nexoffice-mod-sheet`, `nexoffice-mod-word`, `nexoffice-mod-deck`, `nexoffice-mod-pdf` và đặc tả `patches/003-api-module-adapters.md` (`new_blank`, `save_as`, `with_parent_frame`, `AppShell::embedded`, ẩn tab lồng, settings riêng dưới `%LOCALAPPDATA%\NexOffice\<module>`).
- [ ] **CI / Windows**: `cargo test -p nexoffice-mod-sheet -p nexoffice-mod-deck -p nexoffice-mod-word -p nexoffice-mod-pdf --locked` xanh toàn bộ.
- [ ] **Windows**: Chụp ảnh mở đồng thời 4 tab `.xlsx`, `.pptx`, `.docx`, `.pdf` trong một cửa sổ `NexOffice.exe`.
