# Cổng duyệt G3 — Gỡ mạng & thương hiệu (Chờ chạy Windows)

- [x] Kiểm kê đầy đủ `craft-update`, `discord.gg`, `getartcraft.com`, `LICENSE-brand.txt` trên cả 4 repo.
- [x] Đặc tả bản vá `patches/002-strip-network-and-branding.md`.
- [ ] **Windows**: Áp dụng patch `strip` và chạy `rg -i "discord\.gg|getartcraft|artcraft|craft-update" crates/ apps/` đạt **0 hit** trong mã NexOffice.
- [ ] **Windows**: Chạy Process Monitor / tường lửa chặn outbound khi mở cả 4 module -> **0 kết nối mạng ra ngoài**.
