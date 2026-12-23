# Hành trình xây dựng NexOffice (`2026-12-15` → `2026-12-22`)

Tóm tắt lại toàn bộ quá trình từ những dòng commit đầu tiên đến phiên bản **`v0.1.2`** — hợp nhất **Word, Excel, PowerPoint và PDF** thành một ứng dụng Windows duy nhất (`NexOffice.exe`) viết bằng Rust.

---

## Tổng quan nhanh

| Hạng mục | Con số |
| --- | --- |
| Thời gian phát triển | **8 ngày** (`2026-12-15` → `2026-12-22`) |
| Số commit trên `main` (tới `v0.1.2`) | **62 commit** (`6bfd42f`) |
| Các bản phát hành | `v0.1.0` (`4789060`), `v0.1.2` (`3b4388d`), `nightly` (`--latest`) |
| Chuỗi bản vá upstream (`patches/`) | **13 patch** (`001` → `013`) |
| Kiến trúc chính | `nexoffice-host` + 4 adapter (`word`, `sheet`, `deck`, `pdf`) + `apps/nexoffice` + `apps/nexoffice-cli` |

---

## Các cột mốc chính

### Giai đoạn 1 — Hợp nhất nền tảng (`2026-12-15` → `2026-12-16`)
- Thiết lập workspace thống nhất, `.gitignore` và `Cargo.lock` (`a331828`, `b64def9`).
- Đồng nhất phiên bản/rev của `craft-libs`, `winprint`, `harfrust`, `zip`, `quick-xml`, `skrifa` và đồng bộ API của `deckcraft`, `gridcraft`, `pdfcraft` với `egui 0.37` (`642dced` → `27408fd`, `patches/001`).
- Dọn các bản sao thư mục thừa và bổ sung bộ biểu tượng đầu tiên cho NexOffice (`83eb96f`, `0d3bf09`, `e7b6ea1`).

### Giai đoạn 2 — Ghép 4 app thành 1 cửa sổ duy nhất (`2026-12-17`)
- Gắn cả 4 module tài liệu (`Word`, `Excel`, `PowerPoint`, `PDF`) vào chung một `egui::Context` và một tiến trình `NexOffice.exe` (`5a53486`, `2f02771`, `f20365c`).
- Cắt bỏ `craft-update`, `craft-font-store`, kết nối mạng nền và thương hiệu ArtCraft (`85fa75d`, `patches/002`).
- Hoàn thiện isolation giữa các tab, clipboard, lưu/đóng có xác nhận, in ấn cục bộ, khởi động đồ họa Windows, single-instance named pipe, ngôn ngữ Việt/Anh, OCR và CLI MCP (`83ad6cb` → `7fa65f1`, `patches/003`–`004`).

### Giai đoạn 3 — Thiết kế lại giao diện, dọn repo & đóng gói (`2026-12-18` → `2026-12-19`)
- Xây **Home Hub** mới + thanh tab dạng pill, đổi tên/dọn gọn thư mục upstream, thay logo & SVG thương hiệu NexOffice (`dce610e`, `e1433b1`, `patches/005`–`006`).
- Xóa **8.4 MB** tài nguyên icon thừa, viết **README song ngữ** (`README.md` / `README.vi.md`), bổ sung giấy phép `MIT`/`Apache-2.0` và `NOTICE` (`ed87f15`, `4f36815`).
- Sửa 4 lỗi biên dịch test, tách job `windows-test` khỏi `build-nexoffice` trong CI, thêm hộp thoại Lưu theo kịch bản cho test PDF (`66f7d25` → `a35d2a8`, `patches/007`).
- Bổ sung **bộ cài NSIS tiếng Việt** (UTF-8 BOM `EF BB BF`), font tiếng Việt `Inter`, **Cài đặt nổi (`Ctrl+,`)** và xem trước PDF trên Home Hub (`695cff8`, `patches/008`).
- Chuyển toàn bộ 6 phụ thuộc git sang mirror `datanur/*` để build độc lập, bền vững hơn (`897a229`).

### Giai đoạn 4 — Hoàn thiện UX, bảo mật & phát hành `v0.1.0` (`2026-12-20`)
- Tối ưu CI (`opt-level=0` cho `windows-test`) và định dạng Release Notes kiểu Zed (`5558b82`).
- Thêm xóa lẻ / chọn nhiều xóa hàng loạt trong `Gần đây`, đồng bộ giao diện Sáng/Tối cho module con (`1e1f4d5`, `patches/009`).
- Tùy chọn ẩn/hiện đường dẫn tệp (mặc định tắt) và nút `×` bỏ ghim thư mục ở sidebar (`7e313c5`).
- Chuyển sang **cửa sổ không viền 1 thanh tab duy nhất**, tinh chỉnh bảng màu Sáng/Tối trung tính, làm lại hộp thoại **Lưu thay đổi?** và bổ sung bộ ảnh chụp song ngữ EN/VI (`59287b9`, `7b45a79`, `e3f9157`).
- Siết ACL/SDDL cho Windows named pipe, cập nhật `deny.toml` (`licenses`, `sources`, `advisories`), chốt tài liệu và **gắn tag `v0.1.0`** (`4789060`, `0b2dd33`).

### Giai đoạn 5 — Chăm chút từng chi tiết cuối & chốt `v0.1.2` (`2026-12-20` → `2026-12-22`)
- Chèn logo `NexOffice` nhỏ bên trái sidebar, tắt hồi phục tự động gây nhiễu khi nhúng tab (`patches/010`).
- Bổ sung **ảnh xem trước thật** cho cả **Word, Excel, PowerPoint, PDF** trên Trang chủ (`8d5903c`, `81a0a0d`, `2c6b7ab`, `patches/011`–`012`).
- Nhúng trực tiếp **`nexoffice.ico`** vào `nexoffice.exe` qua `build.rs`, thêm **hộp thoại báo tệp bị xóa/đổi tên** và tự làm mới thumbnail khi `mtime` thay đổi (`d52b4a9`).
- Thêm **chuyển động mượt** (mở modal Cài đặt, đổi mục, tab pill, hover thẻ, nút đóng `×` mờ dần) và rút gọn câu mô tả trong mục Giới thiệu (`8a69bbd`, `79e9fb6`).
- Sửa lỗi **không nhớ chế độ xem Grid / List** trên Trang chủ (`cfed7d2`).
- Đưa **tải mô hình OCR sang luồng nền** (không còn treo UI), hiện spinner, banner kết quả, trạng thái **`✓ Đã tải công cụ OCR`**, nút **`Tải lại`** và **`Mở thư mục model`** (`a560e75`, `3b4388d`).
- Đổi `nightly` sang `--latest` để luôn nằm đầu trang Releases (`c1635ce`).
- Vá lỗi **kéo chọn vùng ô trong Excel bị nhảy vào chế độ Sửa** (`6cb6587`, `patches/013`).
- Phát hành **`v0.1.2`** (`3b4388d`) và đồng bộ chuỗi phiên bản `0.1.2` trên toàn workspace/NSIS/CI/README.

---

## Danh sách 13 bản vá (`patches/`)

| Số | Tệp | Nội dung |
| --- | --- | --- |
| 001 | `001-unify-deps.md` | Đồng nhất phụ thuộc workspace và `rev` |
| 002 | `002-strip-network-and-branding.md` | Tắt mạng nền, `craft-update`, `craft-font-store` và thương hiệu ArtCraft |
| 003 | `003-api-module-adapters.md` | Mở rộng API nhúng cho 4 module trên `egui::Context` dùng chung |
| 004 | `004-temporary-app-members.md` | Giữ tạm các app upstream trong quá trình chuyển đổi |
| 005 | `005-ui-fixes-and-nexoffice-branding.md` | Sửa giao diện và đổi thương hiệu sang NexOffice |
| 006 | `006-cleanup-and-rename-upstream.md` | Dọn gọn repo và đổi tên thư mục upstream |
| 007 | `007-pdf-scripted-save-dialog-for-tests.md` | Hộp thoại Lưu theo kịch bản cho test PDF (hết treo CI) |
| 008 | `008-pdf-home-thumbnail.md` | Dựng ảnh xem trước PDF trên Trang chủ |
| 009 | `009-pdf-host-theme-sync.md` | Đồng bộ chủ đề Sáng/Tối từ host sang PDF |
| 010 | `010-disable-per-tab-recovery.md` | Tắt hộp thoại khôi phục tự động và Discord khi nhúng tab |
| 011 | `011-word-home-thumbnail.md` | Dựng ảnh xem trước trang 1 thật cho Word |
| 012 | `012-excel-powerpoint-home-thumbnails.md` | Dựng ảnh xem trước trang/slide 1 thật cho Excel & PowerPoint |
| 013 | `013-excel-no-dblclick-on-drag.md` | Không nhảy sang chế độ Sửa khi kéo chọn vùng ô trong Excel |
| 014 | `014-word-vi-i18n.md` | Bảng dịch tiếng Việt nhúng cho Word |
| 015 | `015-deck-vi-i18n.md` | Bảng dịch tiếng Việt nhúng cho PowerPoint |
| 016 | `016-pdf-vi-i18n.md` | Bảng dịch tiếng Việt nhúng cho PDF |

---

## Nhánh `feat/v0.2` (`v0.2.0`)

- **Bảng màu dùng chung** (`theme.rs`) đồng bộ Home Hub, Cài đặt nổi, Command Palette và hộp thoại Lưu/Thiếu tệp; nhúng icon cho `nexoffice-cli.exe` (tái dùng `apps/nexoffice/build.rs` qua `include!`).
- **Command Palette (`Ctrl+K` / `Ctrl+P`)**, **mở lại tab vừa đóng (`Ctrl+Shift+T`)**, **kéo thả đổi vị trí tab**, và **ghim tệp yêu thích** trên Trang chủ (`pinned_files.txt`).
- **Tiếng Việt đồng bộ cả 4 app** (`patches/014`–`016`) mà không cần tải `CRAFT_I18N_DIR`.
- Tách `modals.rs` khỏi `lib.rs` (~415 dòng nhẹ hơn) và nâng từ 29 → **37 unit test** trên `nexoffice-host`.
