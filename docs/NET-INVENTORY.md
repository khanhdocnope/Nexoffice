# Kiểm kê mạng tĩnh (NET-INVENTORY) — T0.6

> Đã kiểm kê tĩnh đầy đủ trên `Cargo.toml` và `Cargo.lock` của **cả 4 repo** (`gridcraft`, `deckcraft`, `wordcraft`, `pdfcraft`).

## 1. Bảng crate mạng trong `Cargo.lock` và chuỗi kéo phụ thuộc

| Crate mạng | GridCraft (`0.20.0`) | DeckCraft (`0.20.0`) | WordCraft (`0.21.0`) | PdfCraft (`0.23.1`) | Nguồn kéo vào (`Cargo.lock`) |
|---|---|---|---|---|---|
| `craft-update` | `0.1.0` | `0.1.0` | `0.1.0` | `0.1.0` | Phụ thuộc trực tiếp trong `Cargo.toml` / `ui-egui` / `craft` |
| `craft-font-store` | *(không có)* | `0.1.0` | `0.1.0` | `0.1.0` | `craft-font-manager`, `wordcraft-engine` |
| `ureq` | `3.5.0` | `3.5.0` | `3.5.0` | `3.5.0` | Kéo bởi `craft-update` (4 app) và `craft-font-store` (Deck/Word/Pdf); Word `ui-egui` cũng khai báo trực tiếp |
| `reqwest` | `0.13.5` | `0.13.5` | *(không có)* | `0.13.5` | Kéo bởi `winprint`, `sigstore-rekor`, `sigstore-tsa` |
| `sigstore-verify` | `0.6.6` | `0.6.6` | *(không có)* | `0.6.6` | Kéo bởi `winprint` |
| `hyper` | `1.12.0` | `1.13.0` | *(không có)* | `1.12.0` | Kéo bởi `reqwest`, `hyper-rustls`, `hyper-util` |
| `quinn` | `0.11.12` | `0.11.12` | *(không có)* | `0.11.12` | Kéo bởi `reqwest` |
| `webbrowser` | *(không có)* | `1.2.4` | `1.2.6` | `1.2.4` | Kéo bởi `egui-winit` |
| `craft-ai-integrations` | *(không có)* | *(không có)* | *(không có)* | *(không có)* | Sạch trong cả 4 repo |

## 2. Xác minh giả thuyết T0.6

- **Xác nhận:** `reqwest`, `hyper`, `quinn`, `sigstore-verify` trong `Cargo.lock` của GridCraft, DeckCraft và PdfCraft đều xuất phát từ `winprint` (do giữ tắt feature `pdfium` nên không kích hoạt tải binary khi build/chạy).
- **Xác nhận:** `ureq` chỉ do `craft-update` và `craft-font-store` (cùng `ui-egui` ở WordCraft) kéo vào. Khi thay `craft-update` bằng stub và vô hiệu `craft-font-store` ở P3, đường phụ thuộc `ureq` sẽ sạch trên cả 4 app.

## 3. Liên kết ngoài cần gỡ ở P3

- **GridCraft:** `apps/gridcraft/src/native_menu.rs`, `crates/ui-egui/src/dialogs/about.rs`, `crates/ui-egui/src/updates_ui.rs`.
- **DeckCraft:** `crates/engine/src/links.rs`, `crates/ui-egui/src/app/commands.rs`, `crates/ui-egui/src/backstage/{files,info}.rs`, `crates/ui-egui/src/dialogs/about.rs`.
- **WordCraft:** `crates/ui-egui/src/updates_ui.rs`, `crates/ui-egui/src/lib.rs`, `crates/ui-egui/src/chrome/title_bar.rs`, `crates/ui-egui/src/credits.rs`, `crates/ui-egui/src/app/commands.rs`, `crates/mcp/src/server.rs`, `crates/engine/src/sample.rs`.
- **PdfCraft:** `apps/pdfcraft/src/main.rs`, `apps/pdfcraft-cli/src/main.rs`, `crates/engine/src/links.rs`, `crates/ui-egui/src/{app.rs,lib.rs,chrome.rs,home.rs,menus.rs}`, `crates/ui-egui/src/dialogs/about.rs`, `crates/ui-egui/src/platform/updates.rs`.

## Panel AI (ngoại lệ được chủ dự án duyệt)

- `nexoffice-host` dùng `ureq` để gọi API tương thích OpenAI tại địa chỉ người dùng nhập; chỉ gửi khi bấm Gửi.
- HTTPS bắt buộc (HTTP chỉ cho localhost), không theo chuyển hướng. Khóa API lưu trong Windows Credential Manager.
- AI chỉ đọc tab hiện tại, hoặc mọi tab đang mở khi người dùng bật. Không đọc tệp ngoài app, không sửa tài liệu.
