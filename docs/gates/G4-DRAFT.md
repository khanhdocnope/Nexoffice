# Cổng duyệt G4 — Host Shell (Chờ chạy Windows)

- [x] Khung `nexoffice-host` và `nexoffice` không chứa `unwrap`/`panic`.
- [x] **Windows**: `cargo test -p nexoffice-host --locked` xanh (`6 passed; 0 failed; 0 ignored`).
- [ ] **Windows**: Mở thử 10 tab giả, kiểm tra `CloseDecision::HoldForPrompt`, khôi phục phiên và single-instance *(chờ Bước 03).*
