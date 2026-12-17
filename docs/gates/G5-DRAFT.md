# Cổng duyệt G5 — 4 Module Adapters (Chờ chạy Windows)

- [x] Tạo bộ khung 4 crate `nexoffice-mod-*` và đặc tả bản vá `patches/003-api-module-adapters.md`.
- [ ] **Windows**: Áp dụng patch `003-api` và `cargo test -p nexoffice-mod-sheet -p nexoffice-mod-deck -p nexoffice-mod-word -p nexoffice-mod-pdf --locked` xanh *(đang chờ `windows-check` / `build-nexoffice` trên GitHub Actions kiểm tra biên dịch đầy đủ).*
- [ ] **Windows**: Chụp ảnh mở đồng thời 4 tab `.xlsx`, `.pptx`, `.docx`, `.pdf` trong một cửa sổ `nexoffice`.
