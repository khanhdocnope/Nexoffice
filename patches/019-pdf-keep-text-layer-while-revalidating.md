# 019 — Giữ text layer cũ trong lúc trích xuất lại sau sửa một trang PDF (stale-while-revalidate)

- **Tệp upstream sửa:** `upstream/pdf/crates/ui-egui/src/canvas.rs`, `upstream/pdf/crates/ui-egui/src/canvas/cache.rs`
- **Marker:** `// nex: patch 019`
- **Nguyên nhân:** `page_changed` xoá ngay text layer của trang vừa sửa (`texts.remove`) trong khi queue trích xuất lại bất đồng bộ; khoảng trống đó khiến chữ trên trang biến mất thoáng qua rồi hiện lại — cảm giác trang "rung" mỗi lần highlight/gõ/vẽ xong một thao tác. Pictures đã giữ bản cũ chờ bản mới nhưng text layer thì không.
- **Cách sửa:** `page_changed` chỉ đánh dấu trang vào `text_stale` (field mới cạnh `texts` trong session) thay vì xoá entry; `want_text` xin lại các trang stale dù đã có entry cũ, ghi đè + bỏ dấu stale khi có kết quả (kể cả khi lỗi, đồng thời ghi `text_failed` như cũ). `invalidate_content` (đổi toàn tài liệu) và eviction `retain_text_layers` dọn stale tương ứng. Entry cũ tiếp tục phục vụ hiển thị/chọn text/tìm kiếm trong lúc chờ.
- **Phạm vi:** Chỉ đường sửa một trang (`page_changed`/`want_text` trong `canvas/cache.rs`) + 1 field mới trong session (`canvas.rs`). Đường ký toàn tài liệu (`invalidate_content` ở sign_ui) giữ nguyên đợt này.
