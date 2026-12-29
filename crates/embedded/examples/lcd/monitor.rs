//! 2 秒周期の掃引表示。1 回の更新では 1/30 秒分だけ置換する。
use super::signals;
use densebench_embedded::{DecimalPlaces, Palette, font::BitmapFont10};
use embedded_graphics::{pixelcolor::Rgb565, prelude::*, primitives::Rectangle};

const FONT: BitmapFont10<'static> =
    BitmapFont10::from_bytes(include_bytes!("../wvga/labels.bin")).unwrap();
#[path = "model.rs"]
mod model;
pub use model::{Action, Group, Model, Scene};
use model::{SPAN, TICKS};
const HEADER: i32 = 16;
const TRACK: i32 = 70;
const PLOT: i32 = 16;

impl<const STEP: usize> Scene<STEP> {
    const WIDTH: i32 = (STEP * 80) as i32;
    const GRAPH: i32 = (STEP * TICKS) as i32;
    const LEFT: i32 = Self::WIDTH - Self::GRAPH - 6;

    fn cursor(&self) -> i32 {
        Self::LEFT + (self.model.tick % TICKS as u32) as i32 * STEP as i32
    }

    // 列数より標本数が少ない場合は各測定点を十字で示す。
    fn sparse(id: usize) -> bool {
        usize::from(signals::RATES[id]) < STEP * 30
    }

    /// 1 回の掃引で変化する領域。信号や配色を切り替えた場合は全画面を比較する。
    pub fn damage(&self, next: &Self) -> Option<[Rectangle; 10]> {
        if self.model.light != next.model.light || !self.model.consecutive(next.model) {
            return None;
        }
        let mut areas = [Rectangle::zero(); 10];
        if self.model.paused != next.model.paused {
            areas[0] = Rectangle::new(
                Point::new(0, 0),
                Size::new(Self::WIDTH as u32, HEADER as u32),
            );
        }
        if self.model.tick == next.model.tick {
            return Some(areas);
        }
        for (i, id) in self.model.group.ids().into_iter().enumerate() {
            let y = HEADER + i as i32 * TRACK;
            if self.latest[id] != next.latest[id] {
                // 符号、小数点、欠測表示を含む数値欄。単位は変わらない。
                let right = Self::WIDTH - 11 - FONT.width(signals::unit(id)) as i32;
                areas[1 + i] = Rectangle::new(Point::new(right - 72, y + 3), Size::new(72, 10));
            }
            let wrap = next.cursor() == Self::LEFT;
            let pad = u32::from(Self::sparse(id) && self.cursor() > Self::LEFT);
            areas[4 + i] = Rectangle::new(
                Point::new(self.cursor() - pad as i32, y + PLOT),
                Size::new(pad + STEP as u32 + u32::from(!wrap), u32::from(SPAN) + 1),
            );
            if wrap {
                areas[7 + i] = Rectangle::new(
                    Point::new(Self::LEFT, y + PLOT),
                    Size::new(1, u32::from(SPAN) + 1),
                );
            }
        }
        Some(areas)
    }

    /// STEP = 3 で 240 × 240、STEP = 4 で 320 × 240 の表示に対応する。
    pub fn draw<D>(&self, display: &mut D)
    where
        D: DrawTarget<Color = Rgb565, Error = core::convert::Infallible>,
    {
        let width = Self::WIDTH;
        let graph = Self::GRAPH;
        let left = Self::LEFT;
        let clip = display.bounding_box();
        let x0 = clip.top_left.x;
        let x1 = x0 + clip.size.width as i32;
        let visible = |y: i32, h: i32| {
            clip.top_left.y < y + h && clip.top_left.y + clip.size.height as i32 > y
        };
        let (p, bar, fine, major, colors) = if self.model.light {
            (
                Palette::LIGHT,
                Rgb565::new(27, 58, 30),
                Rgb565::new(28, 58, 29),
                Rgb565::new(21, 45, 24),
                [
                    Rgb565::new(0, 26, 25),
                    Rgb565::new(23, 15, 0),
                    Rgb565::new(0, 28, 11),
                ],
            )
        } else {
            (
                Palette::DARK,
                Rgb565::new(2, 7, 5),
                Rgb565::new(2, 4, 2),
                Rgb565::new(6, 12, 7),
                [
                    Rgb565::new(9, 52, 31),
                    Rgb565::new(31, 49, 7),
                    Rgb565::new(8, 57, 17),
                ],
            )
        };
        let rect = |d: &mut D, x, y, w, h, c| {
            d.fill_solid(&Rectangle::new(Point::new(x, y), Size::new(w, h)), c)
                .unwrap();
        };
        let label = |d: &mut D, x, y, s: &str, c| {
            if x < x1 && x + FONT.width(s) as i32 > x0 {
                FONT.draw(d, Point::new(x, y), width, s, c).unwrap();
            }
        };
        let right = |d: &mut D, end, y, s: &str, c| {
            label(d, end - FONT.width(s) as i32, y, s, c);
        };
        display.clear(p.background).unwrap();
        if visible(0, HEADER) {
            rect(display, 0, 0, width as u32, HEADER as u32, bar);
            label(display, 4, 3, "DBDS / SPI", p.foreground);
            label(display, 74, 3, "模擬", p.accent);
            if self.model.paused {
                label(display, 110, 3, "停止", colors[1]);
            }
            right(display, width - 5, 3, "3 波形  2.00 s", p.foreground);
        }
        for (i, id) in self.model.group.ids().into_iter().enumerate() {
            let y = HEADER + i as i32 * TRACK;
            if !visible(y, TRACK) {
                continue;
            }
            let ink = colors[i];
            let decimal = DecimalPlaces::new(signals::decimals(id)).unwrap();
            if visible(y, 15) {
                rect(display, 0, y, width as u32, 1, major);
                rect(display, 0, y + 1, 2, 13, ink);
                label(display, 5, y + 3, signals::NAMES[id], ink);
                let unit = signals::unit(id);
                right(display, width - 5, y + 3, unit, p.foreground);
                let value = self.latest[id].map(|v| decimal.format(v));
                let text = value.as_ref().map_or("--", |v| v.as_str());
                right(
                    display,
                    width - 11 - FONT.width(unit) as i32,
                    y + 3,
                    text,
                    p.foreground,
                );
            }
            let top = y + PLOT;
            let (lo, hi) = signals::axis(id).limits();
            for (v, dy) in [(hi, 0), ((hi + lo) / 2, 20), (lo, 41)] {
                if x0 < left && visible(top + dy, 10) {
                    right(
                        display,
                        left - 4,
                        top + dy,
                        decimal.format(v).as_str(),
                        p.foreground,
                    );
                }
            }
            if !visible(top, 51) {
                continue;
            }
            for n in 0..=20 {
                let x = left + (n * graph / 20).min(graph - 1);
                if x < x0 || x >= x1 {
                    continue;
                }
                rect(
                    display,
                    x,
                    top,
                    1,
                    51,
                    if n % 5 == 0 { major } else { fine },
                );
            }
            for n in 0..=10 {
                rect(
                    display,
                    left,
                    top + n * 5,
                    graph as u32,
                    1,
                    if n % 5 == 0 { major } else { fine },
                );
            }
            let pad = i32::from(Self::sparse(id));
            for x in left.max(x0 - pad)..(left + graph).min(x1 + pad) {
                let col = (x - left) as usize;
                let s = self.blocks[i][col / STEP][col % STEP];
                if s.missing() {
                    rect(display, x, top, 1, 2, Rgb565::RED);
                } else if let Some((a, b)) = s.rows() {
                    let y = top + i32::from(a);
                    if pad > 0 && a == b {
                        let x_start = (x - 1).max(left);
                        let y_start = (y - 1).max(top);
                        rect(
                            display,
                            x_start,
                            y,
                            ((x + 2).min(left + graph) - x_start) as u32,
                            1,
                            ink,
                        );
                        rect(
                            display,
                            x,
                            y_start,
                            1,
                            ((y + 2).min(top + i32::from(SPAN) + 1) - y_start) as u32,
                            ink,
                        );
                    } else {
                        rect(display, x, y, 1, u32::from(b - a) + 1, ink);
                    }
                }
            }
            rect(display, self.cursor(), top, 1, 51, p.foreground);
        }
        if visible(226, 14) {
            label(display, 4, 228, "t / s", p.foreground);
            for (i, t) in ["0", "0.5", "1", "1.5", "2"].iter().enumerate() {
                let center = left + i as i32 * graph / 4;
                label(
                    display,
                    center - FONT.width(t) as i32 / 2,
                    228,
                    t,
                    p.foreground,
                );
            }
        }
    }
}
