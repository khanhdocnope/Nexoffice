# Cổng duyệt G2 — Thống nhất phụ thuộc (Bản nháp chờ kết quả Windows)

## Điều kiện bắt buộc để đóng G2

- [x] **T2.1**: Chốt rev gốc (`craft-libs` `823197fcff9e`, `egui` `dab3e05b3ee4`, `winit` `60d49bec0ab2`) trong `docs/PINS.md`.
- [x] **T2.2**: Soạn `Cargo.toml` gốc hợp nhất `[patch.crates-io]` và `[patch."https://github.com/storytold/winprint.rs"]`.
- [x] **T2.4**: Phân tích xong `winprint.rs`, `vectorcraft`, `harfbuzz`, `cpal`, và `vendor/` (`lopdf`, `vello_common`, `vello_cpu`, `edit-session`).
- [x] **T2.6**: Hoàn tất `scripts/check_deps_drift.py` và cập nhật `.github/workflows/ci.yml`.
- [x] **Windows**: Chạy `cargo metadata --locked` trên workspace hợp nhất thành công.
- [x] **Windows**: Chạy `python3 scripts/check_deps_drift.py Cargo.lock` đạt `[OK]`.
- [ ] **Windows**: Từng app (`wordcraft`, `deckcraft`, `gridcraft`, `pdfcraft`) build `--locked` và chạy test upstream **xanh** (không xóa/ignore test). — *Chờ chạy/đối chiếu trên CI (`build-apps` qua `workflow_dispatch`) hoặc local.*
- [ ] **Windows (T2.5)**: Đối chiếu bảng số test, thời gian, kích thước với `docs/BASELINE.md`.

## Lệnh Khánh cần chạy trên Windows

```powershell
# 1. Đặt 4 repo vào thư mục upstream/ (wordcraft, deckcraft, gridcraft, pdfcraft)
# 2. Chép Cargo.toml gốc từ p2-changes vào thư mục gốc NexOffice
# 3. Sinh & khóa Cargo.lock hợp nhất:
cargo metadata --locked --format-version 1 > $null

# 4. Kiểm tra chống trôi rev:
python scripts/check_deps_drift.py Cargo.lock

# 5. Kiểm tra biên dịch & test từng app:
cargo test -p wordcraft --locked
cargo test -p deckcraft --locked
cargo test -p gridcraft --locked
cargo test -p pdfcraft --locked
```
