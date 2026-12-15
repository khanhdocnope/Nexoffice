# Spike S1 — Thử nghiệm GridCraft + DeckCraft chung 1 `egui::Context`

Mục tiêu: Chứng minh `embed::install` chỉ chạy 1 lần và hai module (`SheetApp` + `SlideApp`) sống đồng thời trong 1 `eframe::App` mà không đạp lên phím/focus/menu.

## Cách chạy trên Windows (sau khi đã mirror/clone ở P0)

1. Đặt thư mục `spikes/spike-s1` cạnh `upstream/gridcraft` và `upstream/deckcraft` (hoặc chỉnh đường dẫn `path = ...` trong `Cargo.toml` của spike).
2. Chú ý: Nếu `gridcraft` (`842aedc3`) và `deckcraft` (`c7f3ca30`) lệch nhẹ `craft-libs`/`egui` ở `v0.20.0`, dùng `[patch]` trỏ về chung 1 bản của `deckcraft` hoặc `gridcraft` khi chạy spike (chỉ là mã thử nghiệm bỏ đi).
3. Chạy: `cargo run --release`
4. Kiểm thử: mở 1 tab Sheet + 1 tab Deck, gõ chữ tiếng Việt, thử `Tab`, `F6`, `F10`, `Esc`, mở hộp thoại và chuyển tab qua lại.
