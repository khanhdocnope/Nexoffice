# 017 — Dọn cảnh báo biên dịch ở bản build NexOffice (`upstream-net` tắt + contributors đã xoá)

- **Marker:** `// nex: patch 017`
- **Nguyên nhân:** Patch 002 tắt feature `upstream-net` (xoá `craft-update` khỏi đồ thị phụ thuộc), nên ở cấu hình NexOffice các item chỉ được dùng trong nhánh `cfg(feature = "upstream-net")` thành unused/dead code và phát warning khi CI build (`Build nexoffice.exe`). Riêng 4 cảnh báo `contributors.json`/`people.toml` không tồn tại là hệ quả của patch 006 — thư mục `contributors/` bị xoá chủ đích khỏi cả 4 cây upstream, trong khi `build.rs` của từng crate `ui-egui` vẫn cảnh báo khi thiếu tệp.
- **Cách sửa:**
  1. `upstream/pdf/crates/ui-egui/src/home.rs`: tách import `clicked` thành dòng `#[cfg(feature = "upstream-net")]` riêng (nơi dùng duy nhất nằm trong khối community card đã gate từ patch 002), bỏ khỏi dòng import chung.
  2. `upstream/pdf/crates/ui-egui/src/platform/updates.rs`: gate `RELEASES_PAGE` theo `any(wasm32, feature = "upstream-net")` đúng với 2 nơi dùng; gỡ bản stub `update_logic` của web/offline — điểm gọi duy nhất (`app.rs` `embedded_logic`) đã bị patch 002 gate `all(not(wasm32), feature = "upstream-net")` như bản thật nên stub không còn ai gọi ở mọi cấu hình.
  3. `upstream/word/crates/ui-egui/src/lib.rs`: mở rộng `cfg_attr(..., allow(dead_code))` sẵn có của field `updates_rt` sang `not(feature = "upstream-net")` (trước đây chỉ tắt cho wasm) vì toàn bộ nơi đọc field nằm trong `updates_ui` dưới cùng gate đó.
  4. `upstream/{excel,powerpoint,word,pdf}/crates/ui-egui/build.rs`: hàm `read()` chỉ còn in `cargo::warning` khi tệp **tồn tại** nhưng đọc/phân tích lỗi; thiếu tệp trả bảng rỗng im lặng như hành vi cũ tại patch 006.
- **Phạm vi:** Chỉ thêm/sửa điều kiện `cfg` và điều kiện in cảnh báo trong build script; không đổi hành vi ở cấu hình `upstream-net` bật, không đụng logic hiển thị credits ngoài việc hết cảnh báo thừa.
