//! 矩形と文字列を指定順に描画する。固定比率を保ち、利用可能な領域を使う。
pub use densebench_core::paint::{Fit, Primitive};
use egui::{Align2, Color32, FontId, Painter, Rect, vec2};

pub fn paint<T: AsRef<str>>(
    painter: &Painter,
    bounds: Rect,
    size: [u16; 2],
    commands: &[Primitive<T>],
) {
    let Some(fit) = Fit::new(size, [bounds.width(), bounds.height()]) else {
        return;
    };
    let painter = painter.with_clip_rect(bounds);
    for p in commands {
        let [x, y, w, h] = fit.bounds(p.area);
        if w <= 0. || h <= 0. {
            continue;
        }
        let rect = Rect::from_min_size(bounds.min + vec2(x, y), vec2(w, h));
        let [r, g, b] = p.rgb;
        let color = Color32::from_rgb(r, g, b);
        if let Some(label) = &p.text {
            painter.with_clip_rect(rect).text(
                rect.left_center(),
                Align2::LEFT_CENTER,
                label.as_ref(),
                FontId::monospace(h),
                color,
            );
        } else {
            painter.rect_filled(rect, 0., color);
        }
    }
}
