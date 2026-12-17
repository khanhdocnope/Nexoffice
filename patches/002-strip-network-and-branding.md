# Patch 002 — `strip`: Gỡ kết nối mạng, tự cập nhật và thương hiệu ArtCraft

- **Loại**: `strip`
- **Cơ chế**: Dùng feature mặc định `upstream-net` (ở các crate `ui-egui` và `wordcraft-mcp`) và `font-store` (ở `wordcraft-engine`) để **bảo toàn nguyên vẹn 4 app upstream & test upstream**, đồng thời `apps/nexoffice` và 4 crate `crates/nexoffice-mod-*` truyền `default-features = false` để cắt hoàn toàn khỏi đường build của `NexOffice.exe`.
- **Phạm vi đã vá (`// nex: patch 002` / `# nex: patch 002`)**:
  1. **GridCraft (`upstream/gridcraft/crates/ui-egui`)**: `Cargo.toml` (chuyển `craft-update` thành optional sau feature `upstream-net`), `src/lib.rs`, `src/app.rs`, `src/app/prefs.rs`, `src/framework.rs`, `src/dialogs/about.rs` (gỡ lời giới thiệu/link ArtCraft & Discord khi tắt `upstream-net`).
  2. **WordCraft (`upstream/wordcraft/crates/{engine,zotero,ui-egui,mcp}`)**:
     - `engine/Cargo.toml` + `engine/src/packs.rs`: tách `craft-font-store` sau feature `font-store` (trả về thông báo tắt tải gói ngôn ngữ khi `not(feature = "font-store")`).
     - `zotero/Cargo.toml`: dùng `wordcraft-engine = { path = "../engine", default-features = false }` (Zotero không dùng `packs`/`font-store`) để không kéo lại `craft-font-store` vào `nexoffice`.
     - `ui-egui/Cargo.toml`, `src/lib.rs`, `src/updates_ui.rs`, `src/credits.rs`, `src/app/commands.rs` (`ui.discord`), `src/chrome/title_bar.rs` (ẩn nút Discord trên title bar).
     - `mcp/Cargo.toml`, `src/server.rs`: gỡ `discord.gg/artcraft` và `getartcraft.com` khỏi `instructions()` và `website_url` khi tắt `upstream-net`.
  3. **DeckCraft (`upstream/deckcraft/deckcraft-main/crates/ui-egui`)**: `Cargo.toml` (tắt `craft/update` và `craft-update`), `src/lib.rs`, `src/dialogs.rs`, `src/app.rs`, `src/app/commands.rs`, `src/control.rs`, `src/dialogs/about.rs`, `src/backstage/files.rs`.
  4. **PdfCraft (`upstream/pdfcraft/crates/ui-egui`)**: `Cargo.toml` (tắt `craft/update`), `src/lib.rs`, `src/app.rs` (giữ `UpdateSource = ()` khi tắt `upstream-net` để bảo toàn chữ ký `AppServices::new`), `src/platform/updates.rs`, `src/dialogs/about.rs` (bỏ SVG `docs/brand/artcraft-*` và links ngoài), `src/home.rs` (ẩn thẻ `Join the ArtCraft community`), `src/chrome.rs`, `src/commands.rs`.
  5. **NexOffice**: `apps/nexoffice/Cargo.toml` và `crates/nexoffice-mod-{sheet,word,deck,pdf}/Cargo.toml` trỏ trực tiếp tới upstream với `default-features = false`.
- **Kiểm chứng & nợ còn lại**:
  - `cargo tree -p nexoffice --locked -i craft-update` trả `warning: nothing to print.` (0 nhánh `craft-update`).
  - `wordcraft-engine` không còn kéo `craft-font-store` trong cây `nexoffice`; nhánh `craft-font-store` còn lại duy nhất đi qua `craft-font-manager` (crate ghim trong `craft-libs` rev `823197fc` mà `craft`/`craft-text` phụ thuộc — chỉ tắt hoàn toàn nếu sửa `craft-libs` hoặc tính năng tương ứng ở P10).
  - Các chuỗi còn lại trong `upstream/pdfcraft/crates/engine/src/links.rs`, `upstream/deckcraft/.../links.rs`, `upstream/*/crates/mcp/*` thuộc phần upstream không biên dịch vào `NexOffice.exe` (hoặc đã bị khóa đường gọi trong `ui-egui`).
  - Chưa chạy kiểm tra trực tiếp `NexOffice.exe` dưới Process Monitor / tường lửa chặn outbound trên Windows.
- **Đề xuất ngược upstream**: Không.
