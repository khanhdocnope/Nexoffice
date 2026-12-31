# 014 — Tách bạch kéo chọn vùng và double-click sửa ô trong Excel (thay patch 013)

- **Tệp upstream sửa:** `upstream/excel/crates/ui-egui/src/grid/interact.rs`, `upstream/excel/crates/ui-egui/src/grid.rs`
- **Marker:** `// nex: patch 014`
- **Nguyên nhân:** Patch 013 chặn double-click bằng guard `!resp.drag_started()`, nhưng `handle_press` chạy ngay ở frame nhấn đầu tiên (`primary_clicked`, interact.rs:232) — lúc đó `drag_started()` luôn `false` vì chuột chưa di chuyển. Nhấn lần hai lên ô vừa click trong 450 ms rồi kéo (ví dụ A1 → G17) bị `handle_cell_double_click` hiểu nhầm thành double-click và gọi `begin_edit` trước khi egui kịp nhận diện kéo: thanh trạng thái chuyển `Sẵn sàng` → `Sửa`, nút ×/✓ sáng lên, vùng không chọn được.
- **Cách sửa:** Tách thành hai hành động theo tín hiệu phân biệt:
  - Nhấn: nếu trùng `last_click` cùng ô trong 450 ms (và không Shift) thì chỉ ghi dấu ứng viên `grid.pending_dblclick`, không sửa ô ngay; luồng chọn vùng chạy bình thường.
  - Nhả (`handle_release`, nhánh `Drag::Select`): nếu không kéo (`!resp.dragged()`) và vùng chọn vẫn là đúng ô ứng viên thì mới kích hoạt sửa ô (`handle_cell_edit_on_release`, giữ nguyên logic PivotTable Show Details + hyperlink như cũ); đã kéo mở rộng vùng thì huỷ ứng viên và chỉ chọn vùng.
- **Phạm vi:** Thêm 1 field `pending_dblclick` vào `GridState` (derive Default sẵn có); thay khối patch 013 trong `handle_press`; chuyển thân `handle_cell_double_click` thành `handle_cell_edit_on_release` gọi từ release. Giữ nguyên hành vi double-click thật (nhấn-nhả-nhấn-nhả tại chỗ) và kéo chọn vùng thông thường.
