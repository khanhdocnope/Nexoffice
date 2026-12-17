# Cổng duyệt G6 — Control & MCP (Chờ chạy CI & Windows)

- [x] `apps/nexoffice-cli` cài đặt đầy đủ `mcp` over stdio JSON-RPC 2.0, bắt buộc `--automation-read-root` & `--automation-write-root`, định tuyến 4 tiền tố `sheet.*`, `deck.*`, `word.*`, `pdf.*`, kèm kênh pipe cục bộ `host.open_in_app` (`0` cổng mạng).
- [ ] **CI / Windows**: `cargo test -p nexoffice-cli --locked` xanh (gọi đủ 4 tiền tố + từ chối đọc/ghi ngoài root).
