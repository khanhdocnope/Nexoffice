# P10 — Quy trình nâng cấp tag upstream & Phát hành

1. Tạo nhánh nâng cấp từ `nexoffice/<tag-cu>`, rebase lên `<tag-moi>` của repo tương ứng trong `upstream/*`.
2. Giải quyết xung đột theo từng commit `nex:` trong ngăn vá (`001-unify`, `002-strip`, `003-api`).
3. Chạy `python3 scripts/check_deps_drift.py Cargo.lock` và `cargo deny check`.
4. Chạy lại toàn bộ test + bộ tệp mẫu `BASELINE.md` và cập nhật cổng duyệt trước khi Khanh gắn tag phát hành.
