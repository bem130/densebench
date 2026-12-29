//! ヒープを使用しない embedded-graphics 用の分割領域、走査バッファ、数値入力。
//!
//! ```
//! use densebench_embedded::{Bar, DecimalPlaces, Palette, Slider};
//! use embedded_graphics::{mock_display::MockDisplay, prelude::*, primitives::Rectangle};
//!
//! let mut display = MockDisplay::new();
//! display.set_allow_overdraw(true);
//! let area = Rectangle::new(Point::zero(), Size::new(64, 14));
//! let bar = Bar::new(area, Palette::MONO).unwrap()
//!     .with_decimals(DecimalPlaces::new(1).unwrap());
//! let s = Slider::new(-50, 50, 0).unwrap();
//! let old = bar.view(s);
//! old.draw(&mut display).unwrap();
//! let next = bar.view(s.advance(3)); // エンコーダー 3 段で 0.3
//! next.draw_changes(&old, &mut display).unwrap();
//! ```
#![no_std]
#![forbid(unsafe_code)]

pub use densebench_core::layout::{Area, Direction, Split};
pub use densebench_core::{Action, DecimalPlaces, Slider};
pub mod chart;
pub mod font;
#[cfg(feature = "multicore")]
pub mod handoff;
pub mod lcd;
pub mod record;
pub mod scanout;
pub mod vga;

/// 親領域内で各パネルをクリップし、コールバックにはパネル内のローカル座標を渡す。
/// サブパネルの分割にも同じ関数を使用できる。
pub fn panels<D: DrawTarget, const N: usize>(
    display: &mut D,
    area: Area,
    layout: &Split<N>,
    divider: D::Color,
    mut paint: impl FnMut(usize, &mut PanelTarget<'_, D>) -> Result<(), D::Error>,
) -> Result<(), D::Error> {
    let rect = |a: Area| {
        Rectangle::new(
            Point::new(a.x, a.y),
            Size::new(a.width.into(), a.height.into()),
        )
    };
    for pane in layout.panes(area) {
        if let Some(bar) = pane.divider {
            display.fill_solid(&rect(bar), divider)?;
        }
        if pane.area.width > 0 && pane.area.height > 0 {
            let a = rect(pane.area);
            let mut translated = display.translated(a.top_left);
            paint(
                pane.id,
                &mut translated.clipped(&Rectangle::new(Point::zero(), a.size)),
            )?;
        }
    }
    Ok(())
}

use embedded_graphics::draw_target::{Clipped, Translated};
pub type PanelTarget<'a, D> = Clipped<'a, Translated<'a, D>>;
use embedded_graphics::{
    mono_font::{MonoTextStyle, ascii::FONT_6X10},
    pixelcolor::{BinaryColor, Rgb565},
    prelude::*,
    primitives::Rectangle,
    text::{Baseline, Text},
};

/// 単色表示では線とつまみを形状で区別する。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Palette<C> {
    pub background: C,
    pub foreground: C,
    pub accent: C,
}

impl Palette<BinaryColor> {
    pub const MONO: Self = Self {
        background: BinaryColor::Off,
        foreground: BinaryColor::On,
        accent: BinaryColor::On,
    };
}

impl Palette<Rgb565> {
    pub const DARK: Self = Self {
        background: Rgb565::BLACK,
        foreground: Rgb565::new(29, 59, 29),
        accent: Rgb565::new(10, 46, 31),
    };
    pub const LIGHT: Self = Self {
        background: Rgb565::WHITE,
        foreground: Rgb565::BLACK,
        accent: Rgb565::new(0, 22, 21),
    };
}

/// Auto は両端の表示に必要な幅を予約する。幅または高さが不足する場合は目盛りのみを描く。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Readout {
    Auto,
    Hidden,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum LayoutError {
    TooSmall,
    OutOfRange,
}

/// 画面上の配置と書式。確定値とタッチ状態は呼び出し側が所有する。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Bar<C> {
    area: Rectangle,
    palette: Palette<C>,
    decimals: DecimalPlaces,
    readout: Readout,
}

const MIN_WIDTH: u32 = 7;
const RADIUS: i32 = 2;

impl<C: PixelColor> Bar<C> {
    /// 幅 7～65535、高さ 7～65535 画素。右端と下端の次の座標も i32 に収まること。
    pub fn new(area: Rectangle, palette: Palette<C>) -> Result<Self, LayoutError> {
        let Size { width, height } = area.size;
        if width < MIN_WIDTH || height < 7 {
            return Err(LayoutError::TooSmall);
        }
        if width > u16::MAX.into()
            || height > u16::MAX.into()
            || area.top_left.x.checked_add(width as i32).is_none()
            || area.top_left.y.checked_add(height as i32).is_none()
        {
            return Err(LayoutError::OutOfRange);
        }
        Ok(Self {
            area,
            palette,
            decimals: DecimalPlaces::default(),
            readout: Readout::Auto,
        })
    }

    pub fn with_decimals(self, decimals: DecimalPlaces) -> Self {
        Self { decimals, ..self }
    }

    pub fn with_readout(self, readout: Readout) -> Self {
        Self { readout, ..self }
    }

    /// ラベル幅は上下限だけから決定する。数値の桁数が変わっても目盛りは移動しない。
    pub fn view(self, slider: Slider) -> Frame<C> {
        let digits = |n| self.decimals.format(n).as_str().len() as u32;
        let needed = 6 * digits(slider.min()).max(digits(slider.max())) + 2;
        let reserve = if self.readout == Readout::Auto
            && self.area.size.height >= 10
            && self.area.size.width >= needed + MIN_WIDTH
        {
            needed
        } else {
            0
        };
        let rail = Rectangle::new(
            self.area.top_left + Point::new(reserve as i32, 0),
            Size::new(self.area.size.width - reserve, self.area.size.height),
        );
        Frame {
            bar: self,
            slider,
            rail,
        }
    }
}

/// 確定状態から導出した一画面分の表示。画素バッファを保持しない。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Frame<C> {
    bar: Bar<C>,
    slider: Slider,
    rail: Rectangle,
}

impl<C: PixelColor> Dimensions for Frame<C> {
    fn bounding_box(&self) -> Rectangle {
        self.bar.area
    }
}

impl<C: PixelColor> Frame<C> {
    /// タッチ開始を受け付ける矩形。数値欄を含まない。
    pub fn track(&self) -> Rectangle {
        self.rail
    }

    fn span(&self) -> u16 {
        (self.rail.size.width - 5) as u16
    }
    fn left(&self) -> i32 {
        self.rail.top_left.x + RADIUS
    }

    /// つまみの中心。描画と入力に同じ目盛りを使用する。
    pub fn thumb(&self) -> Point {
        Point::new(
            self.left() + i32::from(self.slider.pixel(self.span())),
            self.rail.top_left.y + (self.rail.size.height / 2) as i32,
        )
    }

    fn thumb_area(&self) -> Rectangle {
        Rectangle::new(self.thumb() - Point::new(RADIUS, 3), Size::new(5, 7))
    }

    /// 同一領域の直前の描画と比較し、変更のある領域だけを転送する。
    /// 転送失敗、画面消去、外部からの上書きの後は draw で全体を再描画する。
    /// 配置変更時に旧領域を消去する責務は親にある。
    pub fn draw_changes<D: DrawTarget<Color = C>>(
        &self,
        old: &Self,
        target: &mut D,
    ) -> Result<(), D::Error> {
        if self.bar != old.bar
            || self.slider.min() != old.slider.min()
            || self.slider.max() != old.slider.max()
        {
            return self.draw(target);
        }
        if self.slider == old.slider {
            return Ok(());
        }
        if self.rail != self.bar.area {
            // Compare right-aligned ASCII cells, including the sign and decimal point.
            let before = self.bar.decimals.format(old.slider.value());
            let after = self.bar.decimals.format(self.slider.value());
            let (a, b) = (before.as_str(), after.as_str());
            let mut style = MonoTextStyle::new(&FONT_6X10, self.bar.palette.foreground);
            style.background_color = Some(self.bar.palette.background);
            let mut pos = Point::new(self.rail.top_left.x - 2, self.thumb().y - 5);
            let cell = |s: &str, i: usize| s.len().checked_sub(i + 1);
            for i in 0..a.len().max(b.len()) {
                pos.x -= 6;
                let prev = cell(a, i).map(|j| &a[j..=j]).unwrap_or(" ");
                let next = cell(b, i).map(|j| &b[j..=j]).unwrap_or(" ");
                if prev != next {
                    Text::with_baseline(next, pos, style, Baseline::Top).draw(target)?;
                }
            }
        }
        if self.thumb() != old.thumb() {
            let area = old.thumb_area();
            let mut clip = target.clipped(&area);
            clip.fill_solid(&area, self.bar.palette.background)?;
            self.draw_track(&mut clip)?;
            target.fill_solid(&self.thumb_area(), self.bar.palette.accent)?;
        }
        Ok(())
    }

    fn draw_value<D: DrawTarget<Color = C>>(&self, target: &mut D) -> Result<(), D::Error> {
        if self.rail == self.bar.area {
            return Ok(());
        }
        let text = self.bar.decimals.format(self.slider.value());
        let x = self.rail.top_left.x - 2 - 6 * text.as_str().len() as i32;
        let style = MonoTextStyle::new(&FONT_6X10, self.bar.palette.foreground);
        Text::with_baseline(
            text.as_str(),
            Point::new(x, self.thumb().y - 5),
            style,
            Baseline::Top,
        )
        .draw(target)?;
        Ok(())
    }

    fn draw_track<D: DrawTarget<Color = C>>(&self, target: &mut D) -> Result<(), D::Error> {
        let y = self.thumb().y;
        let span = self.span();
        let line = Rectangle::new(
            Point::new(self.left(), y),
            Size::new(u32::from(span) + 1, 1),
        );
        target.fill_solid(&line, self.bar.palette.foreground)?;
        let steps = self.slider.max().abs_diff(self.slider.min());
        if steps > 0 && steps <= u32::from(span) / 4 {
            for n in 0..=steps {
                let x = self.left() + ((n * u32::from(span) + steps / 2) / steps) as i32;
                let tick = Rectangle::new(Point::new(x, y - 1), Size::new(1, 3));
                target.fill_solid(&tick, self.bar.palette.foreground)?;
            }
        }
        Ok(())
    }
}

impl<C: PixelColor> Drawable for Frame<C> {
    type Color = C;
    type Output = ();
    fn draw<D: DrawTarget<Color = C>>(&self, target: &mut D) -> Result<(), D::Error> {
        target.fill_solid(&self.bar.area, self.bar.palette.background)?;
        self.draw_value(target)?;
        self.draw_track(target)?;
        target.fill_solid(&self.thumb_area(), self.bar.palette.accent)
    }
}

/// 単一接点のイベント。座標は描画先と同じ単位を用いる。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Touch {
    Down(Point),
    Move(Point),
    Up(Point),
    Cancel,
}

#[derive(Clone, Copy, Debug, Default)]
pub struct Drag {
    origin: Option<Slider>,
    grab: i32,
}

impl Drag {
    pub fn active(&self) -> bool {
        self.origin.is_some()
    }

    /// 目盛り内で開始した操作だけを捕捉する。領域外では端点で停止し、取消時は元の値に戻す。
    /// 捕捉中は同じ部品にイベントを送り、外部から値を置き換える前に捕捉を解除する。
    /// 未処理の場合は None、処理した場合は更新後の状態を返す。
    pub fn handle<C: PixelColor>(&mut self, frame: &Frame<C>, event: Touch) -> Option<Slider> {
        let p = match event {
            Touch::Down(p) if !self.active() && frame.rail.contains(p) => {
                self.origin = Some(frame.slider);
                self.grab = if frame.thumb_area().contains(p) {
                    p.x - frame.thumb().x
                } else {
                    0
                };
                p
            }
            Touch::Move(p) if self.active() => p,
            Touch::Up(p) if self.active() => {
                self.origin = None;
                p
            }
            Touch::Cancel => return self.origin.take(),
            _ => return None,
        };
        let span = frame.span();
        let offset =
            p.x.saturating_sub(frame.left())
                .saturating_sub(self.grab)
                .clamp(0, i32::from(span)) as u16;
        // An exact entry may share a pixel with many other values.
        if frame.rail.contains(Point::new(p.x, frame.rail.top_left.y))
            && offset == frame.slider.pixel(span)
        {
            return Some(frame.slider);
        }
        Some(frame.slider.at_pixel(offset, span))
    }
}
