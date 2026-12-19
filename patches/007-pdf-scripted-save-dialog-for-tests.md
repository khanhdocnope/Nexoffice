# Patch 007 — `pdf`: hộp thoại Lưu theo kịch bản cho test (hết treo CI)

- **Loại**: `test-infra`
- **Tệp upstream**: `upstream/pdf/crates/ui-egui/src/app.rs`
- **Nguyên nhân treo**: test `new_blank_...` gọi `PdfModule::save()` trên tài liệu chưa đặt tên, mở hộp thoại Lưu THẬT của Windows; tiến trình test in kết quả rồi không thoát được (job chạy tới 4h30).
- **Thay đổi**: thêm `PdfCraftApp::new_embedded_scripted(ctx, settings_dir, saved_paths)`; hộp thoại Lưu trả lời lần lượt theo `saved_paths` (`FileService::scripted`), không mở cửa sổ hệ điều hành. `new_embedded` giữ nguyên hành vi.
- **Test** (`nexoffice-mod-pdf`): `new_blank_creates_untitled_pdf_and_saves_through_scripted_dialog` dùng bản kịch bản, chờ tối đa ~4 giây rồi kiểm tra tệp đã ghi (`%PDF`), tài liệu hết "chưa lưu" và đường dẫn đúng.
- **Adapter**: `save`/`save_as` từ chối ngay (`Failed`) khi đang có lần lưu chờ.
- **Logic**: `embedded_logic` gọi thêm `self.save_flow_pass(ctx)` để xử lý câu trả lời hộp thoại Lưu ngay cả khi tab không vẽ UI (trong test headless hoặc khi tab PDF đang ở nền).
