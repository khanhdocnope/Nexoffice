# Patch 001 — `unify`: Đồng bộ rev phụ thuộc về WordCraft 0.21.0

- **Loại**: `unify`
- **Phạm vi**: `upstream/gridcraft/Cargo.toml`, `upstream/deckcraft/Cargo.toml`, `upstream/pdfcraft/Cargo.toml` (và các `crates/*/Cargo.toml` nếu có khai báo rev riêng)
- **Mục đích**:
  1. Đưa toàn bộ `craft-libs` (bao gồm `craft-nightly`) trong GridCraft, DeckCraft, PdfCraft về rev `823197fcff9ec689f6e09abca9d6976f64f06f84`.
  2. Xóa các khối `[patch.crates-io]` cục bộ trong workspace con (vì Cargo bỏ qua `[patch]` ở workspace con và chỉ đọc ở `Cargo.toml` gốc của NexOffice).
  3. Chuẩn hóa `winprint` về `96e4a323c54622a05e907c27cb90feb36fb380c7` thông qua `[patch."https://github.com/storytold/winprint.rs"]` ở gốc.
- **Cách kiểm**:
  - `cargo metadata --locked --format-version 1 > /dev/null`
  - `python3 scripts/check_deps_drift.py Cargo.lock`
  - `cargo test --workspace --locked` cho từng module trên Windows.
- **Đề xuất ngược upstream**: Không (đây là đồng bộ nội bộ để gộp 4 app vào một workspace).
