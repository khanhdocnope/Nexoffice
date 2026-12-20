# 012 — PowerPoint & Excel page-1 thumbnails for Home Hub

## Why
After `patches/008-pdf-home-thumbnail.md` (PDF) and `patches/011-word-home-thumbnail.md` (Word), PowerPoint (`.pptx`, `.ppt`, `.odp`) and Excel (`.xlsx`, `.xlsm`, `.xls`, `.ods`, `.csv`) cards on Home Hub still showed generic vector placeholders.

## Change
- **PowerPoint:**
  - `upstream/powerpoint/crates/ui-egui/src/lib.rs`: add `pub fn render_slide_thumbnail_rgba(path: &std::path::Path, max_height: u32) -> Option<(u32, u32, Vec<u8>)>` using `deckcraft_engine::cmd::file::open_presentation` and `deckcraft_render::render_slide` on slide 0 (premultiplied RGBA8).
  - `crates/nexoffice-mod-deck/src/lib.rs`: re-export `pub fn render_deck_thumbnail(path: &Path, max_height: u32)`.
- **Excel:**
  - `upstream/pdf/crates/ui-egui/src/app.rs`: extract `pub fn render_pdf_bytes_thumbnail_rgba(bytes: Vec<u8>, max_height: u32)` from `render_pdf_thumbnail_rgba` (zero duplication).
  - `crates/nexoffice-mod-pdf/src/lib.rs`: re-export `pub fn render_pdf_bytes_thumbnail`.
  - `crates/nexoffice-mod-sheet/src/lib.rs`: add `pub fn render_sheet_preview_pdf(path: &Path) -> Option<Vec<u8>>` reusing `gridcraft_engine::io::open_bytes` + `gridcraft_engine::cmd::print::{layouts, render_pdf}` (no upstream Excel edits).
- **Host wiring:**
  - `crates/nexoffice-host/src/home_view.rs`: request background thumbnails for all 4 document types.
  - `apps/nexoffice/src/main.rs`: wire PowerPoint and Excel extensions into `host.set_thumbnail_provider(...)`.

## Upstream Tests Impact
None. Additive helpers only; no upstream tests modified.
