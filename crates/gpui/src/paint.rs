//! 描画命令を GPUI の canvas と text system で描画する。
pub use densebench_core::paint::{Fit, Primitive};
use gpui::{
    Bounds, ContentMask, Font, SharedString, TextRun, canvas, fill, point, prelude::*, px, rgb,
    size,
};

/// 一つのスナップショットを所有する。各文字列は改行を含まない単一行とする。
pub fn surface(
    source: [u16; 2],
    commands: impl AsRef<[Primitive<SharedString>]> + 'static,
    font: Font,
) -> impl IntoElement {
    canvas(
        |_, _, _| (),
        move |bounds, _, window, cx| {
            let Some(fit) = Fit::new(
                source,
                [bounds.size.width.into(), bounds.size.height.into()],
            ) else {
                return;
            };
            window.with_content_mask(Some(ContentMask { bounds }), |window| {
                for p in commands.as_ref() {
                    let [x, y, w, h] = fit.bounds(p.area);
                    if w <= 0. || h <= 0. {
                        continue;
                    }
                    let at = point(bounds.left() + px(x), bounds.top() + px(y));
                    let rect = Bounds::new(at, size(px(w), px(h)));
                    let [r, g, b] = p.rgb;
                    let color = rgb(u32::from_be_bytes([0, r, g, b]));
                    if let Some(text) = &p.text {
                        let run = TextRun {
                            len: text.len(),
                            font: font.clone(),
                            color: color.into(),
                            background_color: None,
                            underline: None,
                            strikethrough: None,
                        };
                        let line = window.text_system().shape_line(
                            text.clone(),
                            px(h * 1.08),
                            &[run],
                            None,
                        );
                        window.with_content_mask(Some(ContentMask { bounds: rect }), |window| {
                            let _ = line.paint(at, px(h), window, cx);
                        });
                    } else {
                        window.paint_quad(fill(rect, color));
                    }
                }
            });
        },
    )
    .size_full()
}
