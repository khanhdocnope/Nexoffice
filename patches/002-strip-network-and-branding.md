# Patch 002 — `strip`: Gỡ kết nối mạng, tự cập nhật và thương hiệu ArtCraft

- **Loại**: `strip`
- **Phạm vi**:
  1. Gỡ `craft-update` khỏi `crates/ui-egui/Cargo.toml` (PdfCraft dòng 124; `updates_ui.rs` của WordCraft) và bỏ `apps/*` (host `nexoffice` ở P4 thay thế hoàn toàn `apps/*`).
  2. Thay các hằng `DISCORD`, `WEBSITE` trong `crates/engine/src/links.rs` (Deck, Pdf), `crates/ui-egui/src/app/commands.rs:1019`, `credits.rs:107-108` (Word), và `crates/mcp/src/server.rs:83` / `apps/pdfcraft-cli/src/main.rs:107` bằng thông tin cục bộ của NexOffice (không URL ngoài).
  3. Xóa toàn bộ `docs/brand/*` thuộc ArtCraft theo điều khoản `LICENSE-brand.txt`, thay bộ icon/logo riêng của NexOffice và cập nhật `ATTRIBUTION.md`.
- **Đề xuất ngược upstream**: Không.
