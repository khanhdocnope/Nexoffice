# P6 — Control & MCP hợp nhất

- Tuân thủ Luật 18 (`AGENTS.md`): `nexoffice-cli mcp` **bắt buộc** nhận `--automation-read-root` và `--automation-write-root`, từ chối mọi đường dẫn ngoài 2 thư mục này.
- Tham chiếu thực tế `apps/pdfcraft-cli/src/main.rs` (đã đặt `#![deny(clippy::unwrap_used, clippy::expect_used, clippy::panic)]`).
- Hợp nhất bảng lệnh qua tiền tố module: `sheet.*`, `deck.*`, `word.*`, `pdf.*` và `app.*` của host.
