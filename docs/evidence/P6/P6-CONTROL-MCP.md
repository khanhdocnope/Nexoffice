# P6 — Control & MCP hợp nhất

- Tuân thủ Luật 18 (`AGENTS.md`): `nexoffice-cli mcp` **bắt buộc** nhận `--automation-read-root` và `--automation-write-root` (`parse_mcp_args` từ chối khởi chạy nếu thiếu bất kỳ tham số nào hoặc thư mục không tồn tại).
- Đặt `#![deny(clippy::unwrap_used, clippy::expect_used, clippy::panic, clippy::unimplemented, clippy::todo, clippy::unreachable)]` trong `apps/nexoffice-cli/src/main.rs`.
- Máy chủ JSON-RPC 2.0 trên `stdin`/`stdout` (0 cổng mạng TCP/UDP):
  - Định tuyến qua 4 tiền tố module tái sử dụng các crate upstream (`default-features = false` để không kéo `upstream-net`):
    - `sheet.*` -> `gridcraft-mcp::Headless` (`AutomationRoots`)
    - `deck.*` -> `deckcraft-mcp::Headless` (`AutomationRoots`)
    - `word.*` -> `wordcraft-mcp::Headless` (`AutomationRoots`)
    - `pdf.*` -> `pdfcraft-automation::Automation` (`AutomationRoots`)
  - Kèm `host.roots` và `host.open_in_app` giao tiếp với tiến trình `NexOffice.exe` đang chạy qua **Windows Named Pipe cục bộ** (`apps/nexoffice-cli/src/pipe.rs`, khớp giao thức `apps/nexoffice/src/single_instance.rs`), chỉ chấp nhận tệp nằm trong `--automation-read-root`.
- Mọi lời gọi tool đều đi qua lớp kiểm tra phòng vệ `enforce_tool_roots` trước khi vào từng backend engine, từ chối mọi thao tác đọc/ghi vượt ngoài root (`isError: true`).
