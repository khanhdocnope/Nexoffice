# 011 — Word page-1 thumbnail helper for Home Hub

## Why
NexOffice Home Hub already renders real page-1 previews for PDF cards via `patches/008-pdf-home-thumbnail.md`, while Word cards (`.docx`, `.doc`, `.rtf`, `.odt`, `.md`) only showed a generic vector placeholder.

## Change
- `upstream/word/crates/engine/src/io.rs`: expose `pub fn render_page_thumbnail_png(path: &std::path::Path, max_height: u32) -> Result<Vec<u8>, String>` reusing the existing private `io_ext::render_png`.
- `crates/nexoffice-mod-word/src/lib.rs`: add `pub fn render_word_thumbnail(path: &Path, max_height: u32) -> Option<(u32, u32, Vec<u8>)>` decoding the PNG via `eframe::icon_data::from_png_bytes` (no new dependencies).
- `crates/nexoffice-host/src/home_view.rs`: request thumbnails for both `ModuleKind::Pdf` and `ModuleKind::Word`, and render the crisp 22×22 NexOffice brand icon (`assets/app-icon/hicolor/64x64/apps/nexoffice.png`) left of `NexOffice` in the sidebar.
- `apps/nexoffice/src/main.rs`: wire Word extensions into `host.set_thumbnail_provider(...)`.

## Upstream Tests Impact
None. Additive public helper only; no upstream tests modified.
