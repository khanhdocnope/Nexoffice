# P8 — Đóng gói Windows (Portable & MSI)

- Build release duy nhất: `cargo build --release --locked -p nexoffice -p nexoffice-cli`.
- Thư mục phát hành gồm: `NexOffice.exe`, `nexoffice-cli.exe`, `licenses/` (`LICENSE-MIT`, `LICENSE-APACHE`, `NOTICE`, `ATTRIBUTION.md`), và tệp dữ liệu OCR offline.
- Ký số / kiểm tra SmartScreen và chạy kiểm tra sạch mạng trên bản đóng gói cuối.
