//! Chuyển động nhẹ của vỏ NexOffice: mờ dần khi đổi tab hay đổi mục, tab pill chuyển màu mượt.
//!
//! Mọi chuyển động tôn trọng `egui::Style::animation_time`: đặt `0.0` thì tắt hẳn và nội dung hiện ngay.
//! Trạng thái nằm trong bộ nhớ tạm của `egui::Context`, nên không cần thêm trường vào host.

use egui::emath::easing;

/// Thời gian tối đa của một lượt chuyển (giây). Ngắn để không cản thao tác.
pub(crate) const MOTION_SECS: f32 = 0.18;

/// Thời lượng thực dùng: không vượt `animation_time` của giao diện (0 = tắt chuyển động).
pub(crate) fn time(ctx: &egui::Context) -> f32 {
    ctx.global_style().animation_time.clamp(0.0, MOTION_SECS)
}

/// Tiến độ chuyển (0 → 1, đã làm mượt) của `scope` khi `key` đổi giá trị.
///
/// Lần gọi đầu tiên của một `scope` và các khung hình khi `key` không đổi trả về 1 (không chuyển).
/// Khi `key` đổi, tiến độ chạy từ 0 lên 1 trong [`time`] giây và yêu cầu vẽ lại cho đến khi xong.
pub(crate) fn fade_progress(ctx: &egui::Context, scope: &'static str, key: u64) -> f32 {
    let id = egui::Id::unique(("nexoffice_motion", scope));
    let now = ctx.input(|i| i.time);
    let stored = ctx.data_mut(|d| d.get_temp::<(u64, f64)>(id));
    let secs = time(ctx);
    let started = match stored {
        Some((k, at)) if k == key => at,
        Some(_) => now,
        None => f64::NEG_INFINITY,
    };
    ctx.data_mut(|d| d.insert_temp(id, (key, started)));
    let t = progress(now, started, secs);
    if t < 1.0 {
        ctx.request_repaint();
    }
    easing::cubic_out(t)
}

/// Tỉ lệ thời gian đã trôi (0..=1). `secs <= 0` nghĩa là tắt chuyển động.
fn progress(now: f64, started: f64, secs: f32) -> f32 {
    if secs <= 0.0 {
        return 1.0;
    }
    (((now - started) / f64::from(secs)) as f32).clamp(0.0, 1.0)
}

/// Xóa trạng thái của `scope` để lần mở kế tiếp (như modal) chạy lại từ đầu.
pub(crate) fn reset(ctx: &egui::Context, scope: &'static str) {
    let id = egui::Id::unique(("nexoffice_motion", scope));
    ctx.data_mut(|d| d.remove::<(u64, f64)>(id));
}

/// Tiến độ mở (0 → 1, đã làm mượt) bắt đầu ngay ở khung hình đầu tiên sau khi `reset`.
pub(crate) fn enter_progress(ctx: &egui::Context, scope: &'static str) -> f32 {
    let id = egui::Id::unique(("nexoffice_motion", scope));
    let now = ctx.input(|i| i.time);
    let started = match ctx.data_mut(|d| d.get_temp::<(u64, f64)>(id)) {
        Some((1, at)) => at,
        _ => now,
    };
    ctx.data_mut(|d| d.insert_temp(id, (1_u64, started)));
    let t = progress(now, started, time(ctx));
    if t < 1.0 {
        ctx.request_repaint();
    }
    easing::cubic_out(t)
}

/// Độ lệch dọc nhẹ (pixel) để nội dung trượt êm lên vị trí cuối.
pub(crate) fn slide_y(fade: f32, max_px: f32) -> f32 {
    (1.0 - fade) * max_px
}

/// Tiến độ hover/trạng thái mượt (0..=1) gắn với một `id`.
pub(crate) fn hover_t(ctx: &egui::Context, id: egui::Id, active: bool) -> f32 {
    ctx.animate_bool_with_time_and_easing(id, active, time(ctx), easing::cubic_out)
}

/// Làm mượt một giá trị số (`x`, `y`, `width`, …) theo thời gian thực của `egui`.
pub(crate) fn smooth_f32(ctx: &egui::Context, id: egui::Id, target: f32) -> f32 {
    let secs = time(ctx);
    if secs <= 0.0 {
        return target;
    }
    ctx.animate_value_with_time(id, target, secs)
}

/// Làm mượt hình chữ nhật chỉ báo (trượt đồng thời vị trí và kích thước).
pub(crate) fn smooth_rect(ctx: &egui::Context, id: egui::Id, target: egui::Rect) -> egui::Rect {
    let min_x = smooth_f32(ctx, id.with("x0"), target.min.x);
    let min_y = smooth_f32(ctx, id.with("y0"), target.min.y);
    let max_x = smooth_f32(ctx, id.with("x1"), target.max.x);
    let max_y = smooth_f32(ctx, id.with("y1"), target.max.y);
    egui::Rect::from_min_max(egui::pos2(min_x, min_y), egui::pos2(max_x, max_y))
}

/// Độ mờ của nội dung theo tiến độ: không bao giờ trắng hẳn để tránh nháy.
pub(crate) fn content_opacity(fade: f32) -> f32 {
    0.08 + 0.92 * fade
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn progress_runs_from_zero_to_one() {
        assert_eq!(progress(10.0, 10.0, 0.2), 0.0);
        assert!((progress(10.1, 10.0, 0.2) - 0.5).abs() < 1e-6);
        assert_eq!(progress(11.0, 10.0, 0.2), 1.0);
    }

    #[test]
    fn zero_duration_means_no_motion() {
        assert_eq!(progress(10.0, 10.0, 0.0), 1.0);
    }

    #[test]
    fn never_started_means_finished() {
        assert_eq!(progress(5.0, f64::NEG_INFINITY, 0.2), 1.0);
    }

    #[test]
    fn opacity_stays_visible() {
        assert!(content_opacity(0.0) > 0.0);
        assert!((content_opacity(1.0) - 1.0).abs() < 1e-6);
    }

    #[test]
    fn slide_y_settles_to_zero() {
        assert!((slide_y(0.0, 12.0) - 12.0).abs() < 1e-6);
        assert!((slide_y(1.0, 12.0)).abs() < 1e-6);
    }
}
