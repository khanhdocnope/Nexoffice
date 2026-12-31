# 020 — Highlight chữ có lớp vẽ tạm (settling) khi chờ raster trang mới

- **Tệp upstream sửa:** `upstream/pdf/crates/ui-egui/src/tools/comments/state.rs`
- **Marker:** `// nex: patch 020`
- **Nguyên nhân:** `CommentView::settle()` chỉ giữ nét tạm cho Ink/FreehandHighlight/Line/Arrow/Rectangle/Oval. Highlight/underline/strikeout/squiggly theo text không có lớp tạm, nên từ lúc thả chuột tới khi raster trang mới về thì highlight chưa hiện rồi đột ngột xuất hiện kèm trang render lại — cảm giác trang "rung" ngay khi highlight xong. Patch 019 (giữ text layer cũ) không chạm đường này vì highlight chỉ nằm trong raster mới.
- **Cách sửa:** Thêm `Highlight | Underline | StrikeOut | Squiggly` vào guard của `settle()`. Hạ tầng đã sẵn sàng: `take_edits` gọi `settle()` cho mọi annotation mới tạo với `settled_points` dùng quads thật của annotation cho markup, overlay vẽ settling tới khi `page_rendered` dọn sau khi raster mới lên màn hình — chuyển giao không lệch vị trí.
- **Phạm vi:** Chỉ 1 guard trong `tools/comments/state.rs`; không sửa overlay/take_edits. Caret/ReplaceText giữ nguyên ngoài phạm vi này.
