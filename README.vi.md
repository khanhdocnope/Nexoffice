<div align="center">

<img src="assets/app-icon/hicolor/256x256/apps/nexoffice.png" alt="Logo NexOffice" width="112" />

# NexOffice

**Bộ ứng dụng văn phòng hợp nhất viết bằng Rust — Word, Excel, PowerPoint và PDF trong một cửa sổ Windows duy nhất.**

[![Rust](https://img.shields.io/badge/Rust-1.95%20(Edition%202024)-orange?logo=rust)](https://www.rust-lang.org/)
[![License](https://img.shields.io/badge/License-MIT%20%2F%20Apache--2.0-blue)](LICENSE-MIT)
[![Platform](https://img.shields.io/badge/Platform-Windows%20x64-0078D6?logo=windows)](https://github.com/khanhdocnope/Nexoffice/releases)
[![Release](https://img.shields.io/badge/Release-v0.2.0-0F766E)](https://github.com/khanhdocnope/Nexoffice/releases/tag/v0.2.0)

[English](README.md) | **Tiếng Việt**

</div>

---

## Tổng quan

**NexOffice** (`NexOffice.exe`) hợp nhất 4 engine xử lý tài liệu mã nguồn mở viết bằng Rust (dẫn xuất từ các dự án MIT / Apache-2.0) cùng giao diện `egui` / `eframe` vào một tiến trình desktop duy nhất, điều phối bởi host shell đa tab (`nexoffice-host`) và màn hình **Home Hub** 2 cột.

| Phân hệ | Loại tài liệu | Định dạng hỗ trợ | Thư mục nguồn | Adapter Crate |
| :--- | :--- | :--- | :--- | :--- |
| **Word** | Văn bản | `.docx`, `.doc`, `.rtf`, `.md`, `.odt` | [`upstream/word`](upstream/word) | [`nexoffice-mod-word`](crates/nexoffice-mod-word) |
| **Excel** | Bảng tính | `.xlsx`, `.xlsm`, `.xls`, `.ods`, `.csv` | [`upstream/excel`](upstream/excel) | [`nexoffice-mod-sheet`](crates/nexoffice-mod-sheet) |
| **PowerPoint** | Trình chiếu | `.pptx`, `.ppt`, `.odp` | [`upstream/powerpoint`](upstream/powerpoint) | [`nexoffice-mod-deck`](crates/nexoffice-mod-deck) |
| **PDF** | Xem & Sửa PDF | `.pdf` | [`upstream/pdf`](upstream/pdf) | [`nexoffice-mod-pdf`](crates/nexoffice-mod-pdf) |

---

## Xem trước giao diện

### Màn hình Home Hub
Giao diện 2 cột mặc định mở mục **Gần đây**, gồm logo thương hiệu NexOffice trên thanh bên (Tệp gần đây & Thư mục ghim — rê chuột để bỏ ghim bằng nút `×`), 4 thẻ **Tạo file Word / Excel / PowerPoint / PDF** với icon vector sắc nét, ảnh xem trước trang 1 / slide 1 chạy nền cho **cả 4 định dạng (Word, Excel, PowerPoint, PDF)**, ô tìm kiếm, bộ lọc loại tệp, xóa lịch sử lẻ (`×`) / **Chọn nhiều** / **Xóa tất cả**, và chế độ xem Lưới / Danh sách.

![NexOffice Home Hub](docs/images/home-hub.png)
![NexOffice Home Hub List Dark](docs/images/home-list-dark.png)

### Cửa sổ Cài đặt nổi (Sáng & Tối)
Modal Cài đặt chi tiết dạng nổi (`Ctrl+,`) có thanh tìm kiếm danh mục bên trái, tùy chọn giao diện **Theo hệ thống / Sáng / Tối**, đồng bộ màu sắc bên trong các app con (**Đồng bộ / Sáng / Tối / Riêng**), chọn phông chữ & cỡ chữ tiếng Việt ngoài app, mặc định Trang chủ (gồm tùy chọn **Hiển thị đường dẫn file** khi rê chuột, mặc định tắt), đăng ký **Open with** trên Windows Explorer (`HKCU`) quản lý mô hình OCR, công tắc **Nhật ký thao tác agent (MCP)** và tab **AI assistant** riêng cho cấu hình provider.

![NexOffice Settings Light](docs/images/settings-light.png)
![NexOffice Settings Dark](docs/images/settings-dark.png)

### Cài đặt AI assistant
Provider, địa chỉ API, API key (lưu trong keyring của hệ điều hành), chọn model với danh sách model lấy trực tiếp từ provider, mức độ dài câu trả lời và hướng dẫn tùy chỉnh. Nội dung tài liệu chỉ được gửi tới provider khi bạn chủ động hỏi AI. Tab **OCR & Tools** cũng chứa công tắc nhật ký thao tác agent.

![Cài đặt AI assistant](docs/images/settings-ai.png)
![Công cụ OCR và nhật ký MCP](docs/images/settings-tools.png)

---

## Tính năng nổi bật

- **Một cửa sổ — nhiều tab tài liệu:** Mở song song Word, Excel, PowerPoint, PDF với vùng `egui::Id` tách biệt, hộp thoại hỏi lưu khi đóng tab/thoát app và tự động khôi phục phiên (`session.json`, `recent_files.json`, `folders.txt`).
- **Đơn tiến trình trên Windows (Single-Instance IPC):** Mở thêm tệp từ Explorer hoặc dòng lệnh sẽ tự chuyển đường dẫn sang cửa sổ `NexOffice.exe` đang chạy qua Named Pipe và đưa cửa sổ lên trước.
- **Song ngữ & hỗ trợ tiếng Việt đầy đủ:** Chuyển nhanh **Tự động / VI / EN**, nhúng sẵn font **Inter** (`OFL-1.1`) cho toàn bộ họ font UI (`Proportional`, `Monospace`, `ui`, `ui-bold`) kèm tùy chọn font hệ thống (`Segoe UI`, `Arial`, `Tahoma`), chỉnh cỡ chữ và chuyển tiếp đầy đủ IME / Telex.
- **Cài đặt nổi & tích hợp Windows Explorer:** Modal nổi (`Ctrl+,`) có ô tìm kiếm danh mục, chọn giao diện **Theo hệ thống / Sáng / Tối**, bật/tắt khôi phục phiên và đăng ký nhanh menu chuột phải **Open with › NexOffice** (`HKCU`, không cần quyền Admin).
- **Ảnh preview thật cho cả 4 định dạng & bộ cài NSIS:** Luồng nền dựng ảnh thu nhỏ trang 1 / slide 1 cho **Word, Excel, PowerPoint và PDF** trên Trang chủ; CI đóng gói sẵn bộ cài Windows song ngữ per-user (`NexOffice-Setup-windows-x64.exe`).
- **Ưu tiên ngoại tuyến (Offline-first):** Không telemetry, không trình tự cập nhật ngầm, không kết nối mạng ngoài ý muốn. Mô hình OCR cho PDF chỉ cài từ thư mục nội bộ hoặc tải về khi người dùng bấm đồng ý; tính năng AI chỉ liên hệ provider đã cấu hình khi bạn chủ động hỏi trợ lý.
- **Xuất PDF một chạm:** Từ Command Palette (`Ctrl+K`), xuất tài liệu Word, Excel hoặc PowerPoint đang mở ra PDF đặt cùng thư mục với file gốc trong một thao tác.
- **CLI tự động hóa (`nexoffice-cli`):** Máy chủ MCP / JSON-RPC hợp nhất cung cấp các công cụ `word.*`, `sheet.*`, `deck.*`, `pdf.*` và `host.*` trong phạm vi thư mục đọc/ghi được cấp phép — gồm cả các công cụ phía GUI để xem, đọc, phác thảo và tìm trong tài liệu đang mở ở cửa sổ đang chạy, với mọi thao tác của agent được ghi vào nhật ký JSONL cục bộ và tắt được trong Cài đặt.

---

## Cấu trúc Workspace

```text
nexoffice/
├── apps/
│   ├── nexoffice/           # Ứng dụng desktop hợp nhất (eframe + wgpu, tự fallback glow)
│   └── nexoffice-cli/       # Máy chủ CLI / MCP hợp nhất
├── crates/
│   ├── nexoffice-host/      # Host shell, Home Hub, thanh tab, lưu phiên & cấu hình
│   ├── nexoffice-mod-word/  # Adapter phân hệ Word
│   ├── nexoffice-mod-sheet/ # Adapter phân hệ Excel
│   ├── nexoffice-mod-deck/  # Adapter phân hệ PowerPoint
│   └── nexoffice-mod-pdf/   # Adapter phân hệ PDF + trình cài mô hình OCR
├── upstream/
│   ├── word/                # Engine & UI cho Word
│   ├── excel/               # Engine & UI cho Excel
│   ├── powerpoint/          # Engine & UI cho PowerPoint
│   └── pdf/                 # Engine, OCR & UI cho PDF
├── patches/                 # Tài liệu các bản vá thích nghi của NexOffice (001–020)
├── packaging/windows/       # Bộ cài NSIS song ngữ per-user (nexoffice.nsi)
└── assets/app-icon/         # Bộ icon PNG & Windows .ico đa kích thước của NexOffice
```

---

## Bắt đầu sử dụng

### Tải bản cài đặt / bản dựng sẵn
Tải bộ cài Windows x64 (`NexOffice-Setup-windows-x64.exe`) hoặc bản portable (`NexOffice-windows-x64.zip`) mới nhất tại [GitHub Releases](https://github.com/khanhdocnope/Nexoffice/releases).

### Biên dịch từ mã nguồn (Windows MSVC)

**Yêu cầu:** Rust `1.95` (đã ghim trong [`rust-toolchain.toml`](rust-toolchain.toml)) và Visual Studio Build Tools (MSVC).

```powershell
# Chạy ứng dụng desktop
cargo run -p nexoffice --locked

# Build bản phát hành (release)
cargo build --release --locked -p nexoffice
# Kết quả: target\release\nexoffice.exe

# Chạy unit test nhanh của tầng host
cargo test -p nexoffice-host --lib --locked

# Xem trước giao diện vỏ ngoài (không cần biên dịch 4 engine nặng)
cargo run -p nexoffice-host --example outer_ui_preview --locked
```

---

## Giấy phép & Ghi công

NexOffice được phát hành theo giấy phép kép **MIT License** ([`LICENSE-MIT`](LICENSE-MIT)) hoặc **Apache License, Version 2.0** ([`LICENSE-APACHE`](LICENSE-APACHE)), tùy bạn lựa chọn.

Thông tin ghi công các phân hệ gốc, thư viện bên thứ ba và font chữ đi kèm (bao gồm **Inter** theo SIL OFL 1.1) được liệt kê đầy đủ tại [`NOTICE`](NOTICE) cùng các tệp `NOTICE` / `ATTRIBUTION.*` trong từng thư mục `upstream/*`.
