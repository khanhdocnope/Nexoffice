# P7 — OCR Offline & Hỗ trợ Tiếng Việt

- **OCR Offline (mặc định, 0 kết nối mạng tự động)**:
  - Kế thừa `pdfcraft-ocr` (`upstream/pdfcraft/crates/ocr`), thêm hỗ trợ ngôn ngữ Tesseract `"vi"` -> `"vie"` (`LANGUAGE_CODES` / `LANGUAGE_NAMES`) và `Models::register_extra_dir` để đọc mô hình cục bộ tại `%LOCALAPPDATA%\NexOffice\pdf\models` không dùng `unsafe set_var`.
  - `crates/nexoffice-mod-pdf/src/ocr_models.rs`: hỗ trợ `install_models_from_dir(src, dst)` cài đặt 100% ngoại tuyến từ thư mục cục bộ (xác minh `DETECTION_MODEL_SHA256` & `RECOGNITION_MODEL_SHA256` trước khi ghi nguyên tử, và tự động chép `tessdata/vie.traineddata` nếu có).
- **Ngoại lệ mạng có kiểm soát (tải mô hình OCR 1 lần khi người dùng bấm đồng ý)**:
  - Chỉ kích hoạt khi người dùng mở *Tệp -> Cài mô hình OCR (PDF)...* và bấm nút **Đồng ý tải 1 lần (SHA-256)** (`download_models_with_consent(true, ...)`). Nếu `user_consented == false`, hàm từ chối ngay lập tức, không mở kết nối mạng.
  - Chỉ tải từ 2 URL cố định công khai của tác giả `ocrs-models` (`text-detection.onnx` và `text-recognition.onnx`, CC-BY-SA-4.0), giới hạn kích thước 128 MiB/tệp, kiểm tra khớp đúng SHA-256 trước khi ghi vào đĩa; **không** gửi bất kỳ telemetry hay dữ liệu người dùng/tài liệu nào; mọi lần chạy OCR sau đều ngoại tuyến.
- **Giao diện Tiếng Việt (`Auto` / `VI` / `EN`) & Telex/VNI**:
  - `nexoffice-host` lưu lựa chọn ngôn ngữ vào `%LOCALAPPDATA%\NexOffice\settings.json` (`Auto` tự nhận theo locale hệ điều hành Windows qua `sys-locale`), đổi giao diện host và truyền `set_language` xuống đồng thời cả 4 tab (`Sheet`, `Word`, `Deck`, `Pdf`).
  - `NexHostState::raw_input_hook` giữ nguyên các sự kiện `egui::Event::Ime` và `egui::Event::Text` gửi tới module đang mở để bộ gõ Telex/VNI hoạt động bình thường.
