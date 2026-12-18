# Patch 004 — `adapt`: Bản tạm 4 app .exe riêng (ĐÃ GỠ BỎ — NexOffice đã thay thế)

> **Trạng thái:** Đã xóa 4 app tạm `upstream/*/apps/*`, 4 workspace member tương ứng trong `Cargo.toml` và job `build-apps` trong `.github/workflows/ci.yml` (xem tiếp `patches/006-cleanup-and-rename-upstream.md`).

- **Loại**: `adapt`
- **Phạm vi**:
  1. `Cargo.toml` (gốc): thêm 4 app upstream làm thành viên workspace — `upstream/{gridcraft,deckcraft,wordcraft,pdfcraft}/apps/<tên>`. Bỏ khi host `nexoffice` thay thế `apps/*` (patch 002).
  2. `upstream/gridcraft/apps/gridcraft/Cargo.toml`: `craft-ui` trỏ `workspace = true` thay cho rev ghi cứng `842aedc3`, để `Cargo.lock` chỉ còn một rev craft-libs (hàng rào T2.6).
  3. `.github/workflows/ci.yml`: `cargo check --workspace` loại 4 app (pdfcraft bật `eframe/glow` làm đổi chữ ký `App::on_exit` của ba app kia khi gộp feature); job `build-apps` build release từng app bằng `-p <app>` và đăng `.exe` lên artifact.
  4. `upstream/deckcraft/rustfmt.toml` (mới): cùng cấu hình với `deckcraft-main/rustfmt.toml` (`max_width = 150`, `use_small_heuristics = "Max"`), vì `apps/deckcraft` nằm ngoài `deckcraft-main/` nên không thấy file đó và `cargo fmt --check` sẽ lệch 123 chỗ.
- **Còn nợ**: các app vẫn mang `craft-update` (xem patch 002); chưa gỡ mạng/thương hiệu trong bản tạm này.
- **Đề xuất ngược upstream**: Không.
