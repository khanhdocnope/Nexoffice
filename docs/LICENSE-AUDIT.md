# Kiểm kê giấy phép (LICENSE-AUDIT) — T0.5

> Đã kiểm tra tĩnh tệp giấy phép của **cả 4 repo** (`gridcraft`, `deckcraft`, `wordcraft`, `pdfcraft`) và trích xuất `deny.toml` từ PdfCraft làm nền cho NexOffice.
> Phần chạy `cargo deny check licenses` và `cargo about` cần chạy trên máy Windows có mạng/cache crate.

## 1. Giấy phép chính của mã nguồn

- **GridCraft, DeckCraft, WordCraft, PdfCraft, `craft-libs`:** Dual-licensed **`MIT OR Apache-2.0`**.
- **Thương hiệu (`docs/brand/LICENSE-brand.txt`):** Tên gọi, wordmark và logo ArtCraft **không** thuộc giấy phép mã nguồn mở; các bản fork/sửa đổi **bắt buộc phải gỡ bỏ** (thực hiện ở P3).
- **Chính sách `deny.toml` (lấy từ PdfCraft):** Cấm tuyệt đối copyleft (`GPL`, `AGPL`, `LGPL`) liên kết vào binary; các công cụ copyleft (nếu có) chỉ chạy như tiến trình ngoài.
- **Model OCR (`pdfcraft/ATTRIBUTION.toml`):** `CC-BY-SA-4.0` (chỉ áp lên tệp model `.onnx`, không lan sang code).
- **Tệp ghi công bắt buộc giữ lại:** `LICENSE-MIT`, `LICENSE-APACHE`, `NOTICE`, `ATTRIBUTION.md` / `ATTRIBUTION.toml`.

## 2. Việc cần chạy bổ sung trên Windows để đóng T0.5

```powershell
cargo deny check licenses
cargo about generate about.hbs -o docs/THIRD-PARTY-LICENSES.html
```
