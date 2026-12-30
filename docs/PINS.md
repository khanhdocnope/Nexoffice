# PINS — Phiên bản và commit ghim (Cập nhật P2)

> Lưu ý: Bản ghi WordCraft `0.21.0` thực tế trong `wordcraft-main-src.zip` sử dụng `craft-libs` rev `823197fcff9ec689f6e09abca9d6976f64f06f84` (thay cho mã tạm `21804e1e7e52` ghi trong ghi chú P0).

## 1. Bộ rev gốc thống nhất cho NexOffice (T2.1 & T2.4)

| Thành phần | Repo / Nguồn | Commit / Phiên bản chốt | Nguồn gốc |
|---|---|---|---|
| Rust toolchain | rustup | `1.95` | Đồng bộ cả 4 app |
| `craft-libs` | `storytold/craft-libs` | `823197fcff9ec689f6e09abca9d6976f64f06f84` | WordCraft `0.21.0` |
| `egui` (14 crates) | `storytold/egui.git` | `dab3e05b3ee4636814834c5d846e12ebcf133dc6` | WordCraft `0.21.0` |
| `winit` | `storytold/winit.git` | `60d49bec0ab21a0f085dd0f89587771d42fdeda4` | WordCraft `0.21.0` |
| `winprint` (`0.2.1`) | `storytold/winprint.rs` | `96e4a323c54622a05e907c27cb90feb36fb380c7` | WordCraft `0.21.0` |
| `craft-winprint-gdi` (`0.1.0`) | `storytold/winprint.rs` | `64e7afd4d1483512385012c340ecaaaf0f3beb7f` | Dùng chung cả 4 app |
| `vectorcraft` (`0.18.0`) | `storytold/vectorcraft.git` | `6b3a6b8788ebcb420d69449199cbdf323888d27e` | Grid, Deck, Pdf |
| `harfbuzz-subset-sys` | `storytold/harfbuzz.git` | `f32ed1e548eaa8852bff47e49a90629a013a2faa` | WordCraft `0.21.0` |
| `cpal` (`0.18.2`) | `storytold/cpal` | `ec472292dccc9969d9dfe407adc605b5e61f1e04` | DeckCraft `0.20.0` |
| `craft-ai-integrations` | `storytold/craft-ai-integrations` | `d94a3593adcf` *(sẽ gỡ ở P3)* | Dùng chung cả 4 app |

> Nguồn gốc từng app trong cây + patch áp lại được (`patches/<app>-nex.patch`, `<app>-strip.txt`)
> và quy trình nâng cấp: xem `docs/P10-UPGRADE-RUNBOOK.md`. Snapshot baseline của record là
> commit `a331828` (tên thư mục cũ `gridcraft/wordcraft/deckcraft/pdfcraft`, đổi tên ở `dce610e`).

## 2. Rev gốc trước khi thống nhất (để đối chiếu)

| App | Version | `craft-libs` (cũ) | `egui` (cũ) | `winit` (cũ) | `winprint` (cũ) |
|---|---|---|---|---|---|
| GridCraft | `0.20.0` | `842aedc3b7fd` + `craft-nightly` `1f6c3a21f85e` | `b9770908e0f3` | `a517b3846ee8` | `8ae097ef941b` |
| DeckCraft | `0.20.0` | `c7f3ca30aba6` | `07c20531f897` | `0dfcec0eb62f` | `8ae097ef941b` |
| WordCraft | `0.21.0` | `823197fcff9e` | `dab3e05b3ee4` | `60d49bec0ab2` | `96e4a323c546` |
| PdfCraft | `0.23.1` | `9888a585552d` + `craft-nightly` `8945bdb09b36` | `f5025284445e` | `0dfcec0eb62f` | `5f80b9baf6b5` & `8ae097ef941b` |
