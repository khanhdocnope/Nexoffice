# 018 — PDF nhúng nhận thư mục recovery riêng theo tab từ host

- **Tệp upstream sửa:** `upstream/pdf/crates/ui-egui/src/app.rs` (`new_embedded`, `new_embedded_with_dialogs`)
- **Marker:** `// nex: patch 018`
- **Nguyên nhân:** Patch 010 đặt `recovery_dir = None` cho tab PDF nhúng vì thư mục recovery dùng chung theo loại khiến tab mới va chạm và bật dialog **Recover Unsaved Work** của phiên/tab khác. Hệ quả lâu dài: PDF trong NexOffice không có autosave khôi phục nào — crash là mất toàn bộ thay đổi chưa Save tay, kể cả tài liệu chưa có đường dẫn.
- **Cách sửa:** `new_embedded_with_dialogs` nhận thêm tham số `recovery_dir: Option<PathBuf>` do adapter truyền từ `PdfConfig::recovery_dir` (host cấp thư mục riêng `<data_dir>/recovery/pdf/tab-<id>/` cho từng tab); `new_embedded` truyền tiếp tham số này, `new_embedded_scripted` (đường test) vẫn truyền `None` như cũ. Thư mục trống khi tab mới tạo nên dialog khôi phục chỉ còn hiện khi có leftover thật trong đúng thư mục của tab đó (sau crash, TabId vòng lại từ 1).
- **Phạm vi:** Chỉ đường khởi tạo embedded; standalone giữ nguyên. Khi `recovery_dir = None` (test/preview không có data_dir, hoặc persistence tắt) hành vi đúng như patch 010.
