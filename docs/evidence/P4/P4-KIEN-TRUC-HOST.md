# P4 — Thiết kế kiến trúc Host Shell (Mức C)

- Đã tạo khung `crates/nexoffice-host` và `apps/nexoffice` tuân thủ Luật 13 (không dùng `unwrap`/`expect`/`panic` trong non-test code).
- Phân vùng `egui::Id` theo `TabId(u64)` qua `ui.push_id(tab.id.0, ...)` để 4 module chạy chung một `egui::Context` không xung đột ID.
- Định tuyến tệp theo đuôi (`NexHostState::route_extension`) tách biệt hoàn toàn khỏi logic định dạng tệp.
