//! 実機と仮想環境で共通の走査負荷。波形には模擬データを使用する。
use densebench_embedded::font::BitmapFont10;
use densebench_embedded::{
    Area, Split,
    vga::{Ascii6x10, Ascii332, Raster111, Raster332, Rgb111, Rgb332, Wvga},
};
use embedded_graphics::{prelude::*, primitives::Rectangle};

pub const LABELS: BitmapFont10<'static> =
    BitmapFont10::from_bytes(include_bytes!("labels.bin")).unwrap();

pub trait Display: DrawTarget<Error = core::convert::Infallible> {
    type Font;
    fn ink(index: u8) -> Self::Color;
    fn label(
        &mut self,
        font: &Self::Font,
        point: Point,
        right: u16,
        text: &str,
        color: Self::Color,
    );
}

impl Display for Wvga<'_> {
    type Font = Ascii6x10;

    fn ink(index: u8) -> Rgb111 {
        let index = match index {
            8 | 10 => 0,
            9 | 11 => 4,
            _ => index,
        };
        Rgb111::new(index & 1 != 0, index & 2 != 0, index & 4 != 0)
    }

    fn label(&mut self, font: &Ascii6x10, point: Point, right: u16, text: &str, color: Rgb111) {
        self.text(font, LABELS, point, right, text, color);
    }
}

impl<const P: usize, const H: usize> Display for Raster111<'_, P, H> {
    type Font = Ascii6x10;

    fn ink(index: u8) -> Rgb111 {
        Wvga::ink(index)
    }

    fn label(&mut self, font: &Ascii6x10, point: Point, right: u16, text: &str, color: Rgb111) {
        self.text(font, LABELS, point, right, text, color);
    }
}

impl<const P: usize, const H: usize> Display for Raster332<'_, P, H> {
    type Font = Ascii332;

    fn ink(index: u8) -> Rgb332 {
        Rgb332::from_bits(
            [
                0x00, 0xe5, 0x9d, 0xf5, 0x25, 0xd3, 0x5b, 0xff, 0x01, 0x25, 0x04, 0x49,
            ][index as usize],
        )
    }

    fn label(&mut self, font: &Ascii332, point: Point, right: u16, text: &str, color: Rgb332) {
        self.text(font, LABELS, point, right, text, color);
    }
}

pub fn render<D: Display>(screen: &mut D, font: &D::Font, frame: u32, stats: [u32; 5]) {
    let (cyan, blue) = (D::ink(6), D::ink(4));
    let area = Area::new(0, 0, 800, 480);
    let clip = screen.bounding_box();
    screen.clear(D::ink(0)).unwrap();
    let split =
        Split::weighted([2, 5, 2])
            .unwrap()
            .resize(area, 0, (frame as i32 % 160 - 80).abs() - 40);
    for pane in split.panes(area) {
        let x = pane.area.x;
        let w = u32::from(pane.area.width);
        let right = (x + w as i32) as u16;
        let rect = |y, h| Rectangle::new(Point::new(x, y), Size::new(w, h));
        screen.fill_solid(&rect(0, 16), blue).unwrap();
        screen.label(
            font,
            Point::new(x + 4, 3),
            right,
            ["信号一覧", "波形  /  模擬データ", "走査状況"][pane.id],
            D::ink(7),
        );
        match pane.id {
            0 => {
                screen.fill_solid(&rect(20, 14), D::ink(9)).unwrap();
                for i in 0u8..20 {
                    let y = 22 + i32::from(i) * 15;
                    if y >= clip.top_left.y + clip.size.height as i32 || y + 10 <= clip.top_left.y {
                        continue;
                    }
                    let mut name = *b"channel_00.dat";
                    name[8] += (i + 1) / 10;
                    name[9] += (i + 1) % 10;
                    screen.label(
                        font,
                        Point::new(x + 4, y),
                        right,
                        core::str::from_utf8(&name).unwrap(),
                        if i == 0 { cyan } else { D::ink(7) },
                    );
                }
            }
            1 => {
                let left = x + 36;
                let span = w - 48;
                screen.label(font, Point::new(x + 4, 21), right, "V", cyan);
                for i in 0..=20 {
                    let major = i % 5 == 0;
                    let y = 40 + i * 20;
                    screen
                        .fill_solid(
                            &Rectangle::new(Point::new(left, y), Size::new(span + 1, 1)),
                            D::ink(if major { 11 } else { 8 }),
                        )
                        .unwrap();
                    if major {
                        let label = [" 1.0", " 0.5", " 0.0", "-0.5", "-1.0"][(i / 5) as usize];
                        screen.label(font, Point::new(x + 6, y - 4), right, label, D::ink(7));
                    }
                }
                for i in 0..=20 {
                    let major = i % 5 == 0;
                    let column = left + ((span * i + 10) / 20) as i32;
                    if !major {
                        for y in [40, 140, 240, 340] {
                            // 副目盛りは主目盛りを上書きしない。
                            screen
                                .fill_solid(
                                    &Rectangle::new(Point::new(column, y + 1), Size::new(1, 99)),
                                    D::ink(8),
                                )
                                .unwrap();
                        }
                        continue;
                    }
                    screen
                        .fill_solid(
                            &Rectangle::new(Point::new(column, 40), Size::new(1, 401)),
                            D::ink(11),
                        )
                        .unwrap();
                    let label = ["-1000", "-750", "-500", "-250", "0"][(i / 5) as usize];
                    screen.label(
                        font,
                        Point::new(column - label.len() as i32 * 3, 446),
                        right,
                        label,
                        D::ink(7),
                    );
                }
                screen.label(
                    font,
                    Point::new(i32::from(right) - 18, 461),
                    right,
                    "ms",
                    cyan,
                );
                if clip.top_left.y <= 390 && clip.top_left.y + clip.size.height as i32 > 90 {
                    let amplitude = |col: u32| {
                        let phase = ((col * 600 / span + frame % 300) % 300) as i32;
                        90 + 2 * (phase - 150).abs()
                    };
                    let mut last = amplitude(0);
                    let bottom = clip.top_left.y + clip.size.height as i32;
                    for col in 0..=span {
                        let y = amplitude(col);
                        let lo = last.min(y).max(clip.top_left.y);
                        let hi = (last.max(y) + 1).min(bottom);
                        if hi > lo {
                            screen
                                .fill_solid(
                                    &Rectangle::new(
                                        Point::new(left + col as i32, lo),
                                        Size::new(1, (hi - lo) as u32),
                                    ),
                                    cyan,
                                )
                                .unwrap();
                        }
                        last = y;
                    }
                }
            }
            _ => {
                for (line, label) in ["DMA", "再送", "停止", "描画 clk", "最大値"]
                    .into_iter()
                    .enumerate()
                {
                    let y = 24 + line as i32 * 18;
                    screen.label(font, Point::new(x + 4, y), right, label, cyan);
                    let mut digits = [b'0'; 10];
                    let mut n = stats[line];
                    for b in digits.iter_mut().rev() {
                        *b += (n % 10) as u8;
                        n /= 10;
                    }
                    screen.label(
                        font,
                        Point::new(x + 66, y),
                        right,
                        core::str::from_utf8(&digits).unwrap(),
                        D::ink(7),
                    );
                }
                let spare = densebench_embedded::vga::spare_tenths(
                    stats[3],
                    core::num::NonZeroU32::new(densebench_embedded::vga::FRAME_CYCLES).unwrap(),
                ) as i32;
                let value = densebench_embedded::DecimalPlaces::new(1)
                    .unwrap()
                    .format(spare);
                screen.label(font, Point::new(x + 4, 114), right, "余裕率 %", cyan);
                screen.label(
                    font,
                    Point::new(x + 66, 114),
                    right,
                    if stats[3] == 0 { "---" } else { value.as_str() },
                    D::ink(if spare < 0 { 1 } else { 2 }),
                );
            }
        }
        if let Some(b) = pane.divider {
            screen
                .fill_solid(
                    &Rectangle::new(
                        Point::new(b.x, b.y),
                        Size::new(b.width.into(), b.height.into()),
                    ),
                    cyan,
                )
                .unwrap();
        }
    }
}
