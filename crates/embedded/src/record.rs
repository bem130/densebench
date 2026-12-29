//! 表示装置に依存しない描画命令への変換。受け取った命令は発行順に実行する。
use core::convert::Infallible;
use densebench_core::layout::Area;
pub use densebench_core::paint::Primitive;
use embedded_graphics::{pixelcolor::Rgb888, prelude::*, primitives::Rectangle};

/// RGB888 の描画を矩形と文字列として出力する。記録先は呼び出し側で指定する。
pub struct Recorder<F> {
    size: Size,
    emit: F,
}

impl<F: FnMut(Primitive<&str>)> Recorder<F> {
    pub fn new(width: u16, height: u16, emit: F) -> Self {
        Self {
            size: Size::new(width.into(), height.into()),
            emit,
        }
    }
    pub fn label(&mut self, area: Area, color: Rgb888, text: &str) {
        (self.emit)(Primitive {
            area,
            rgb: [color.r(), color.g(), color.b()],
            text: Some(text),
        });
    }
}

impl<F> OriginDimensions for Recorder<F> {
    fn size(&self) -> Size {
        self.size
    }
}

impl<F: FnMut(Primitive<&str>)> DrawTarget for Recorder<F> {
    type Color = Rgb888;
    type Error = Infallible;
    fn draw_iter<I: IntoIterator<Item = Pixel<Rgb888>>>(
        &mut self,
        pixels: I,
    ) -> Result<(), Self::Error> {
        for Pixel(p, c) in pixels {
            if (p.x as u32) < self.size.width && (p.y as u32) < self.size.height {
                (self.emit)(Primitive {
                    area: Area::new(p.x, p.y, 1, 1),
                    rgb: [c.r(), c.g(), c.b()],
                    text: None,
                });
            }
        }
        Ok(())
    }
    fn fill_solid(&mut self, rect: &Rectangle, c: Rgb888) -> Result<(), Self::Error> {
        let r = rect.intersection(&self.bounding_box());
        if !r.is_zero_sized() {
            (self.emit)(Primitive {
                area: Area::new(
                    r.top_left.x,
                    r.top_left.y,
                    r.size.width as u16,
                    r.size.height as u16,
                ),
                rgb: [c.r(), c.g(), c.b()],
                text: None,
            });
        }
        Ok(())
    }
}
