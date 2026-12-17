# Cổng duyệt G3 — Gỡ mạng & thương hiệu (Chờ chạy Windows)

- [x] Kiểm kê đầy đủ `craft-update`, `discord.gg`, `getartcraft.com`, `LICENSE-brand.txt` trên cả 4 repo.
- [x] Đặc tả bản vá `patches/002-strip-network-and-branding.md`.
- [x] **Windows**: Áp dụng patch `strip` ([patches/002-strip-network-and-branding.md](../../patches/002-strip-network-and-branding.md)) và chạy kiểm tra `discord\.gg|getartcraft|artcraft|craft-update` trên `crates/` `apps/` đạt **0 hit**; `cargo tree -p nexoffice --locked -i craft-update` trả 0 gói (`warning: nothing to print.`) và `wordcraft-engine` không còn kéo `craft-font-store`.
- [ ] **Windows**: Chạy Process Monitor / tường lửa chặn outbound khi mở cả 4 module -> **0 kết nối mạng ra ngoài** *(chờ chạy thực tế `NexOffice.exe` sau khi CI build xong).*
