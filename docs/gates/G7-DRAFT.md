# Cổng duyệt G7 — OCR & Tiếng Việt (Chờ chạy CI & Windows)

- [x] `nexoffice-host` bổ sung công tắc ngôn ngữ `Auto`/`VI`/`EN` lưu vào `settings.json`, mặc định theo Windows, truyền ngay xuống 4 module; `raw_input_hook` giữ nguyên sự kiện IME/Text Telex/VNI.
- [x] `nexoffice-mod-pdf` + `pdfcraft-ocr` bổ sung hỗ trợ cài offline / tải có xác nhận 1 lần cố định + SHA-256 + mã `"vi"` -> `"vie"` cho Tesseract (`docs/evidence/P7/P7-OCR-TIENG-VIET.md`).
- [ ] **CI / Windows**: `cargo test -p nexoffice-host -p nexoffice-mod-pdf --locked` xanh và thử nghiệm thực tế PDF scan tiếng Việt 300 DPI + gõ Telex/VNI trên Windows GUI.
