# P3 — Kiểm kê mạng, cập nhật tự động và thương hiệu ArtCraft

Kết quả quét trực tiếp 4 repo (`GridCraft 0.20.0`, `DeckCraft 0.20.0`, `WordCraft 0.21.0`, `PdfCraft 0.23.1`) cho giai đoạn **P3**.

## 1. Bảng tổng hợp vị trí cần gỡ (`strip`)

| Repo | Tổng hit | `craft-update` | Liên kết `discord.gg` / `getartcraft.com` | Tài sản thương hiệu (`LICENSE-brand.txt`) |
|---|---|---|---|---|
| **GridCraft** (`0.20.0`) | 33 | `apps/gridcraft/Cargo.toml:35`, `apps/gridcraft/src/main.rs:530` | `apps/gridcraft/src/native_menu.rs:187-188`, `README.md:2,37` | `docs/brand/LICENSE-brand.txt`, `ATTRIBUTION.md:5` |
| **DeckCraft** (`0.20.0`) | 26 | `apps/deckcraft/Cargo.toml:33`, `apps/deckcraft/src/main.rs:333` | `crates/engine/src/links.rs:3-4`, `README.md:2,39` | `docs/brand/artcraft-logo.*`, `ATTRIBUTION.md:17` |
| **WordCraft** (`0.21.0`) | 15 | `crates/ui-egui/src/updates_ui.rs:37`, `crates/ui-egui/src/lib.rs:8` | `crates/ui-egui/src/app/commands.rs:1019`, `credits.rs:107-108`, `crates/mcp/src/server.rs:83` | `docs/brand/*` |
| **PdfCraft** (`0.23.1`) | 35 | `apps/pdfcraft/Cargo.toml:82`, `apps/pdfcraft/src/main.rs:311`, `crates/ui-egui/Cargo.toml:124` | `crates/engine/src/links.rs:7-10`, `apps/pdfcraft-cli/src/main.rs:107` | `ATTRIBUTION.toml:1515`, `xtask/src/assets.rs:577`, `docs/brand/LICENSE-brand.txt` |

## 2. Xử lý `craft-ai-integrations`
- Cả 4 `Cargo.lock` đang có `craft-ai-integrations` (`d94a3593adcf`). Vì NexOffice hoạt động **offline hoàn toàn** (không gọi API LLM/đám mây ngoài), cần gỡ phụ thuộc này hoặc khóa sau feature flag tắt mặc định ở P3.
