# P7 — OCR Offline & Hỗ trợ Tiếng Việt

- **OCR Offline**: Kế thừa crate `pdfcraft-ocr` (`upstream/pdfcraft/crates/ocr`), chạy hoàn toàn cục bộ trên máy Windows (không gửi ảnh/tài liệu lên đám mây), bổ sung mô hình/bộ nhận diện dấu tiếng Việt (`vi`) theo `04-ocr-va-tieng-viet.md`.
- **Giao diện Tiếng Việt (`craft-i18n`)**: Một công tắc ngôn ngữ ở `nexoffice-host` truyền xuống cả 4 module; toàn bộ chuỗi mới dùng key tiếng Anh qua `craft-i18n` (Luật 16).
