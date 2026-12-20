# 013 — Không vào chế độ Sửa (double-click) khi bắt đầu kéo chọn vùng ô trong Excel

- **Tệp upstream sửa:** `upstream/excel/crates/ui-egui/src/grid/interact.rs`
- **Marker:** `// nex: patch 013`
- **Nguyên nhân:** Trong `handle_press`, `handle_cell_double_click` và `app.grid.last_click = Some((c, now))` chạy cả khi `resp.drag_started()` là `true`. Khi người dùng vừa nhấp ô (ví dụ `A1`, hoặc vừa nhấp để focus cửa sổ) rồi kéo chọn vùng (`A1:G17`) trong vòng 450 ms, `handle_cell_double_click` nhầm cú kéo đó là double-click và gọi `app.begin_edit(None, false)` (thanh trạng thái chuyển `Sẵn sàng` → `Sửa`, nút `× ✓` trên thanh công thức sáng lên), thay vì vào `Drag::Select`.
- **Cách sửa:** Bọc cả `handle_cell_double_click` lẫn việc cập nhật `app.grid.last_click` trong `if !resp.drag_started()`.
- **Phạm vi:** Chỉ 1 hàm trong `grid/interact.rs`; giữ nguyên hành vi double-click sửa ô và kéo chọn vùng thông thường.
