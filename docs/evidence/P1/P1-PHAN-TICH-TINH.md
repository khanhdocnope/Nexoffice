# P1 — Báo cáo phân tích tĩnh (S3, S4, S5, S6, S7)

> Thực hiện trực tiếp trên mã nguồn đã tải về (`gridcraft 0.20.0`, `deckcraft 0.20.0`, `wordcraft 0.21.0`, `pdfcraft 0.23.1`).
> Các phép đo cần chạy thật trên Windows (`S1` video/log, `S2` tab Sheet, `S6` số lỗi biên dịch, `S8` RAM) được tách thành mục chờ chạy trên Windows.

## S3 — Deck một bề mặt (`DeckCraft 0.20.0`)

- **Kiểu app chính:** `deckcraft_ui_egui::SlideApp` (khởi tạo qua `SlideApp::new(ctx, platform)`).
- **Điểm nối một-bề-mặt (từ `apps/deckcraft-web/src/web.rs` & `apps/deckcraft/src/main.rs`):**
  - `WebShell` bọc `SlideApp`, triển khai `eframe::App::logic(&mut self, ctx, _frame)` và `eframe::App::ui(&mut self, ui, _frame)`.
  - Chế độ trình chiếu (`presenter.rs`) có `PopupApp` dùng cửa sổ viewport riêng — giữ làm ngoại lệ toàn màn hình hợp lý như `P1-spike-giam-rui-ro.md` đã nêu.
- **Độ khó tích hợp adapter:** **S–M** (cấu trúc rất gần `GridCraft`).

## S4 — Word một bề mặt (`WordCraft 0.21.0`)

- **Kiểu app chính:** `wordcraft_ui_egui::WordApp` (khởi tạo qua `WordApp::new(session, services).with_host(host).with_settings(settings).with_control(ctrl)`).
- **Điểm nối một-bề-mặt:**
  - Bản desktop (`apps/wordcraft/src/main.rs`, 1558 dòng) dùng `RootViewportMode::Windowless` (`spec.windowless_root()`, L621, L915) và `ChildWindows` (`ViewportHooks`) cho cửa sổ tài liệu.
  - Bản web (`apps/wordcraft-web/src/web.rs`, 463 dòng) đã chứng minh `WordApp` chạy được trên **một bề mặt** thông qua `WebShell` (`embed::before_input(ctx, |out| self.app.frame_input(out))`, `logic`, `ui`).
- **Độ khó tích hợp adapter:** **M–L** (cần bỏ phần `windowless_root` / `ChildWindows` ở `main.rs` và chuyển sang vẽ trong vùng nội dung tab giống `WebShell`, xử lý thêm `harfbuzz` fork ở P2).

## S5 — Pdf tách khỏi `eframe::App` (`PdfCraft 0.23.1`)

- **Kiểu app chính:** `pdfcraft_ui_egui::PdfCraftApp` (`crates/ui-egui/src/app.rs`, 1019 dòng).
- **Hiện trạng (`L774–L840`):** `PdfCraftApp` tự `impl eframe::App` trực tiếp, nhưng phần lõi đã chia sẵn thành các hàm nội bộ sạch:
  - `raw_input_hook`: gọi `self.prepare_raw_input(ctx, raw)` (bọc trong `agent_scope::confine`).
  - `logic`: gọi `self.begin_logic()`, `self.logic_unguarded(ctx)` (qua `guarded_frame`), và `self.run_close_path(ctx)` (bỏ `self.update_logic(ctx)` ở P3).
  - `ui`: gọi `self.begin_ui()`, `panels.pump_with(...)`, `self.ui_unguarded(ui)` (qua `guarded_frame`), `self.settle_agent_input(&ctx)`, `self.end_ui()` (bỏ `embed::before_ui`, host sẽ gọi).
- **Kích cỡ bản vá `api`:** **S** (chỉ cần công khai 3 phương thức `prepare_raw_input_scoped`, `logic_step`, `ui_step` trên `PdfCraftApp`).

## S6 — Dữ liệu rev để thống nhất ở P2

| App | `craft-libs` rev | `egui` rev | `winit` rev |
|---|---|---|---|
| GridCraft `0.20.0` | `842aedc3b7fd` | `b9770908e0f3` | `a517b3846ee8` |
| DeckCraft `0.20.0` | `c7f3ca30aba6` | `07c20531f897` | `0dfcec0eb62f` |
| PdfCraft `0.23.1` | `8945bdb09b36` & `9888a585552d` | `f5025284445e` | `0dfcec0eb62f` |
| WordCraft `0.21.0` | `823197fcff9e` | `dab3e05b3ee4` | `60d49bec0ab2` |

- **Ứng viên rev gốc:** `823197fcff9e` (`WordCraft 0.21.0`) vì đồng bộ với bộ `egui` (`dab3e05b3ee4`) / `winit` (`60d49bec0ab2`) mới nhất trong 4 app. Cần chạy `cargo check` thử nghiệm từng app dưới rev này trên Windows để đo số lỗi biên dịch thực tế.

## S7 — Quét trạng thái toàn cục (mã không-test `.rs`)

| App | Tổng số match (`static`, `OnceLock`, `OnceCell`, `LazyLock`, `thread_local!`) | Nhóm cần xử lý khi gộp tiến trình |
|---|---|---|
| **GridCraft** | 166 | `apps/gridcraft/src/logging.rs` (`LOGGER`), `process_identity.rs` (`RESULT`), `print.rs` (`JOBS`), `nightly_session.rs` |
| **DeckCraft** | 131 | `apps/deckcraft/src/app_dirs.rs` (`DIR`), `process_identity.rs` (`RESULT`), `nightly_session.rs` |
| **WordCraft** | 221 | `apps/wordcraft/src/prefs.rs` (`CUSTOM_DICT`), `launch_profile.rs`, `process_identity.rs`, `nightly_session.rs` |
| **PdfCraft** | 250 | `apps/pdfcraft/src/single_instance.rs`, `process_identity.rs`, `nightly_session.rs`, bộ đếm `Cell` nội bộ (`a11y`, `annot`) |

- **Kết luận S7:** Toàn bộ các `OnceLock` xung đột (`LOGGER`, `process_identity`, `single_instance`, `app_dirs`, `nightly_session`) đều nằm ở **lớp vỏ `apps/<app>/src/`** (phần mà host `nexoffice` sẽ thay thế hoàn toàn ở P4), **không** nằm trong lõi UI/engine. Các `Cell` nội bộ (`OWNER_SCANS`, `MARK_READS`...) là biến đếm đơn luồng trên luồng UI. Không phát hiện trạng thái toàn cục nào bắt buộc phải viết lại engine.
