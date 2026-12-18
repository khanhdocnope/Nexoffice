# Patch 006 — `cleanup`: Xóa app tạm, dọn `upstream/` và đổi tên thư mục thành `excel`/`powerpoint`/`word`/`pdf`

- **Loại**: `cleanup` / `adapt`
- **Phạm vi**:
  1. **Gỡ bỏ 4 app upstream tạm** (`upstream/*/apps/*`), gỡ 4 thành viên tương ứng khỏi `Cargo.toml` gốc, xóa job `build-apps` và cờ `--exclude` khỏi `.github/workflows/ci.yml` (cập nhật ghi chú ở `patches/004-temporary-app-members.md`).
  2. **Dọn dẹp `upstream/`**: giữ lại `crates/`, `assets/`, `packaging/` (cần cho upstream unit tests `flatpak_updates.rs` và `macos_association.rs`), các tệp pháp lý (`LICENSE-APACHE`, `LICENSE-MIT`, `NOTICE`, `ATTRIBUTION.*`, `licenses/`, `LICENSES.toml`, `rustfmt.toml`), 4 crate vendor cần thiết (`edit-session`, `lopdf`, `vello_common`, `vello_cpu`) và `upstream/pdf/docs/brand/`. Xóa `.cargo/`, `.config/`, `.github/`, `contributors/`, `xtask/`, `corpus/`, `parity/`, `log/`, `tests/` ngoài `crates/`, phần còn lại của `docs/`, `AGENTS.md`, `CLAUDE.md`, `Cargo.toml`/`Cargo.lock` con và vendor không dùng (`egui-wgpu`, `winit`).
  3. **Đổi tên thư mục & làm phẳng**:
     - `upstream/gridcraft` → `upstream/excel`
     - `upstream/deckcraft/deckcraft-main` → `upstream/powerpoint` (gộp `assets/` và `ATTRIBUTION.md` lên cùng cấp, sửa đường dẫn tương đối `../../../../assets/...` → `../../../assets/...` trong `crates/ui-egui/src/{i18n.rs,lib.rs}`)
     - `upstream/wordcraft` → `upstream/word`
     - `upstream/pdfcraft` → `upstream/pdf`
  4. **Cập nhật toàn bộ `path =`**: `Cargo.toml` gốc, `apps/{nexoffice,nexoffice-cli}/Cargo.toml`, và `crates/nexoffice-mod-{sheet,word,deck,pdf}/Cargo.toml` (giữ nguyên tên package Rust nội bộ và mọi pin git rev).
- **Đề xuất ngược upstream**: Không (riêng cho cấu trúc monorepo NexOffice).
