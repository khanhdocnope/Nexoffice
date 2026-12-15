# P2 — Phân tích tĩnh hợp nhất phụ thuộc (T2.1–T2.6)

Tài liệu này tổng hợp kết quả kiểm tra trực tiếp `Cargo.toml` và `Cargo.lock` của cả 4 repo (`GridCraft 0.20.0`, `DeckCraft 0.20.0`, `WordCraft 0.21.0`, `PdfCraft 0.23.1`) phục vụ giai đoạn **P2**.

## 1. T2.1 — Chốt rev gốc

- **Ứng viên gốc**: `WordCraft 0.21.0` (`craft-libs` = `823197fcff9ec689f6e09abca9d6976f64f06f84`, 103 crates `craft-libs` dùng chung một rev duy nhất).
- **Lý do**:
  - `WordCraft` là repo duy nhất không bị phân mảnh rev `craft-libs` nội bộ (`craft-nightly` cũng nằm ở `823197fcff9e`).
  - `GridCraft` đang bị tách `craft-nightly` (`1f6c3a21f85e`) khỏi `craft-libs` chính (`842aedc3b7fd`).
  - `PdfCraft 0.23.1` đang bị tách `craft-nightly` (`8945bdb09b36`) khỏi `craft-libs` chính (`9888a585552d`).
- **Egui & Winit**: đi theo đúng cặp mà `823197fcff9e` quy định (`egui` `dab3e05b3ee4636814834c5d846e12ebcf133dc6`, `winit` `60d49bec0ab21a0f085dd0f89587771d42fdeda4`).

## 2. T2.4 — Kiểm tra phụ thuộc lẻ & vendored crates

| Crate / Repo | Trạng thái trong 4 `Cargo.lock` | Hướng xử lý P2 |
|---|---|---|
| `storytold/winprint.rs` | `craft-winprint-gdi` đều ở `64e7afd4d148`; riêng `winprint 0.2.1` có 3 rev (`8ae097ef941b` ở Grid/Deck/Pdf, `5f80b9baf6b5` ở Pdf, `96e4a323c546` ở Word) | Dùng `[patch."https://github.com/storytold/winprint.rs"]` ép toàn bộ `winprint` về `96e4a323c546` |
| `storytold/vectorcraft.git` | Grid, Deck, Pdf đều dùng chung `6b3a6b8788ebcb420d69449199cbdf323888d27e` | Đã thống nhất sẵn |
| `storytold/harfbuzz.git` | Chỉ Word dùng `harfbuzz-subset-sys` (`f32ed1e548ea`) | Không xung đột |
| `storytold/cpal` | Chỉ Deck dùng `cpal 0.18.2` (`ec472292dccc`) | Không xung đột |
| `vendor/edit-session` (Pdf) | Path dependency `=0.1.0-alpha.2` | Giữ nguyên tại `upstream/pdfcraft/vendor/edit-session` |
| `vendor/lopdf` (`0.45.0`) (Pdf) | Patch từ `vendor/lopdf` | Đưa vào `[patch.crates-io]` ở `Cargo.toml` gốc |
| `vendor/vello_common` (`0.0.8`), `vendor/vello_cpu` (`0.0.8`) (Pdf) | Patch cho nhánh `0.0.8`; các app khác dùng `0.2.0` từ crates.io | Giữ trong `[patch.crates-io]` ở root: Cargo chỉ áp dụng patch cho nhánh semver `0.0.8`, không đè lên `0.2.0` (cần xác minh `cargo metadata --locked` trên Windows) |

## 3. T2.3 — Thứ tự đưa 4 app lên rev gốc (khuyến nghị)

1. **WordCraft `0.21.0`** (đã ở rev gốc — tạo khung workspace và `[patch]` trước).
2. **DeckCraft `0.20.0`** (chỉ có 1 rev `craft-libs` cần kéo từ `c7f3ca30aba6` -> `823197fcff9e`).
3. **GridCraft `0.20.0`** (kéo cả `craft-libs` `842aedc3b7fd` và `craft-nightly` `1f6c3a21f85e` -> `823197fcff9e`).
4. **PdfCraft `0.23.1`** (kéo `9888a585552d` & `8945bdb09b36` -> `823197fcff9e`; kiểm tra kỹ các crate mới như `craft-prc`, `craft-quit`, `craft-menu`, `craft-docpath`).

## 4. T2.6 — Hàng rào chống trôi (`scripts/check_deps_drift.py`)

Đã viết sẵn script kiểm tra `Cargo.lock` để chạy trong CI:
- Báo lỗi (exit code 1) nếu bất kỳ git repository nào có nhiều hơn 1 rev (ngoại trừ `winprint.rs` chỉ khi tách riêng `craft-winprint-gdi` và `winprint`, hoặc yêu cầu mỗi package git chỉ có đúng 1 rev).
- Kiểm tra `craft-libs`, `egui`, `winit` khớp đúng rev trong `docs/PINS.md`.
