//! 表示用メモリを備えた LCD への部分転送。SPI などの通信路は描画先が管理する。
//!
//! `paint` は状態と画面寸法から表示を決定する。前回の状態と今回の状態を
//! 同じ帯に描き、差のある画素を含む矩形を転送する。離れた変更箇所は分割する。
//! 時計、入力値、テーマなどの可変情報はすべて状態に含める。
//! 座標の計算には [Strip::screen_size]、描画範囲の制限には [Dimensions::bounding_box]
//! を用いる。任意の矩形に対する描画結果は、全面描画の同じ範囲と一致する必要がある。
//!
//! ```
//! use densebench_embedded::lcd::BufferedDisplay;
//! use embedded_graphics::{mock_display::MockDisplay, pixelcolor::Rgb565, prelude::*};
//! let mut panel = MockDisplay::new();
//! panel.set_allow_overdraw(true);
//! let mut pixels = [Rgb565::BLACK; 2 * 64 * 4];
//! let mut lcd = BufferedDisplay::new(&mut panel, &mut pixels, Rgb565::BLACK, |&x, band| {
//!     Pixel(Point::new(x, 7), Rgb565::WHITE).draw(band).unwrap();
//! }).unwrap();
//! assert_eq!(lcd.present(2).unwrap().pixels, 64 * 64);
//! assert_eq!(lcd.present(3).unwrap().pixels, 2);
//! assert_eq!(lcd.present(3).unwrap().pixels, 0);
//! ```
//!
//! 変更範囲の計算が可能な場合は [BufferedDisplay::present_with_damage] を使用できる。
//! 物体の移動では、移動前と移動後の両方を含める。
//!
//! ```
//! use densebench_embedded::lcd::BufferedDisplay;
//! use embedded_graphics::{mock_display::MockDisplay, pixelcolor::BinaryColor,
//!                         prelude::*, primitives::Rectangle};
//! let mut panel = MockDisplay::new();
//! panel.set_allow_overdraw(true);
//! let mut scratch = [BinaryColor::Off; 2 * 64];
//! let cursor = |x| Rectangle::new(Point::new(x, 0), Size::new(1, 10));
//! let mut lcd = BufferedDisplay::new(&mut panel, &mut scratch, BinaryColor::Off, |&x, band| {
//!     band.fill_solid(&cursor(x), BinaryColor::On).unwrap();
//! }).unwrap();
//! lcd.present(1).unwrap();
//! let sent = lcd.present_with_damage(20, |&a, &b| Some([cursor(a), cursor(b)])).unwrap();
//! assert_eq!((sent.rectangles, sent.pixels), (2, 20));
//! ```
use core::convert::Infallible;
use densebench_core::damage::Run;
use embedded_graphics::{prelude::*, primitives::Rectangle};

#[cfg(feature = "spi")]
pub mod spi;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum BufferError {
    /// 幅と高さはそれぞれ 1～65535 画素とする。
    InvalidSize,
    /// 前回と今回の各 1 行分を確保できない。
    TooSmall { required_pixels: usize },
}

/// 1 回の更新で描画先に渡した矩形数と画素数。通信路固有のコマンドは含まない。
/// 重複する転送は別々に数え、表現範囲を超える場合は `u32::MAX` とする。
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Transfer {
    pub rectangles: u32,
    pub pixels: u32,
}

/// 画面全体の座標を受け取る描画先。描画可能な範囲は `bounding_box()` で取得する。
pub struct Strip<'a, C> {
    pixels: &'a mut [C],
    area: Rectangle,
    screen: Size,
}

impl<C> Strip<'_, C> {
    pub fn screen_size(&self) -> Size {
        self.screen
    }
}

impl<C> Dimensions for Strip<'_, C> {
    fn bounding_box(&self) -> Rectangle {
        self.area
    }
}

impl<C: PixelColor> DrawTarget for Strip<'_, C> {
    type Color = C;
    type Error = Infallible;

    fn draw_iter<I: IntoIterator<Item = Pixel<C>>>(&mut self, pixels: I) -> Result<(), Infallible> {
        let origin = self.area.top_left;
        for Pixel(point, color) in pixels {
            let x = point.x.wrapping_sub(origin.x) as u32;
            let y = point.y.wrapping_sub(origin.y) as u32;
            if x < self.area.size.width && y < self.area.size.height {
                self.pixels[(y * self.area.size.width + x) as usize] = color;
            }
        }
        Ok(())
    }

    fn fill_solid(&mut self, area: &Rectangle, color: C) -> Result<(), Infallible> {
        let area = area.intersection(&self.area);
        if area.is_zero_sized() {
            return Ok(());
        }
        let start = (area.top_left.y - self.area.top_left.y) as usize;
        let x = (area.top_left.x - self.area.top_left.x) as usize;
        for row in self
            .pixels
            .chunks_exact_mut(self.area.size.width as usize)
            .skip(start)
            .take(area.size.height as usize)
        {
            row[x..x + area.size.width as usize].fill(color);
        }
        Ok(())
    }

    fn clear(&mut self, color: C) -> Result<(), Infallible> {
        self.pixels.fill(color);
        Ok(())
    }
}

/// 同じ画面寸法で使う LCD と 2 帯分の作業領域。画面全体の画素配列は保持しない。
///
/// 前回の状態を 1 個保持する。ヒープは使用しない。
/// 現行の実装では画素の比較と転送範囲の決定に対象画素数に比例する時間を要する。
/// 各帯で描画関数を初回は 1 回、比較時は 2 回実行する。
pub struct BufferedDisplay<'a, D: DrawTarget, S, F> {
    target: &'a mut D,
    scratch: &'a mut [D::Color],
    size: Size,
    merge_gap: u16,
    background: D::Color,
    paint: F,
    previous: Option<S>,
}

impl<'a, D, S, F> BufferedDisplay<'a, D, S, F>
where
    D: DrawTarget + OriginDimensions,
    F: Fn(&S, &mut Strip<'_, D::Color>),
{
    /// 作業領域の長さから帯の高さを決める。未描画の画素は `background` で初期化する。
    /// 縦横の寸法が 1～65535 の範囲外なら [BufferError::InvalidSize]、
    /// 全幅 2 行分を確保できない場合は [BufferError::TooSmall] を返す。
    pub fn new(
        target: &'a mut D,
        scratch: &'a mut [D::Color],
        background: D::Color,
        paint: F,
    ) -> Result<Self, BufferError> {
        let size = target.size();
        if !(1..=65535).contains(&size.width) || !(1..=65535).contains(&size.height) {
            return Err(BufferError::InvalidSize);
        }
        let required_pixels = size.width as usize * 2;
        if scratch.len() < required_pixels {
            return Err(BufferError::TooSmall { required_pixels });
        }
        Ok(Self {
            target,
            scratch,
            size,
            merge_gap: 5,
            background,
            paint,
            previous: None,
        })
    }

    /// 隣接する更新を 1 回にまとめる際に許容する未変更列の数。
    /// 既定値の 5 列は、RGB565 の 1 行で矩形指定の 11 バイトを超えない幅である。
    /// 0 で連続する列だけをまとめ、`u16::MAX` で各帯を 1 矩形にまとめる。
    pub fn with_merge_gap(mut self, columns: u16) -> Self {
        self.merge_gap = columns;
        self
    }

    /// 表示用メモリの消失などに備え、次の更新で全画面を転送する。
    pub fn invalidate(&mut self) {
        self.previous = None;
    }

    /// 転送の統計など、描画先が保持する情報を参照する。
    pub fn target(&self) -> &D {
        self.target
    }

    /// 最後に表示が確定した状態を返す。初回、無効化後、転送失敗後は `None` である。
    pub fn presented(&self) -> Option<&S> {
        self.previous.as_ref()
    }

    /// すべての転送が成功したときだけ、次の差分計算の基準を更新する。
    /// 途中で通信エラーが発生した場合、次回は自動的に全画面を転送する。
    pub fn present(&mut self, state: S) -> Result<Transfer, D::Error> {
        self.present_with_damage::<0>(state, |_, _| None)
    }

    /// 前後の状態から変更範囲を限定できる場合に、描画と比較をその範囲に絞る。
    /// `damage(前回, 今回)` は変化し得る全画素を含む矩形群を返す。
    /// 範囲を特定できない場合は `None` で全画面を比較する。空の矩形は無視する。
    /// 初回、無効化後、転送失敗後は範囲の指定にかかわらず全画面を転送する。
    pub fn present_with_damage<const N: usize>(
        &mut self,
        state: S,
        damage: impl FnOnce(&S, &S) -> Option<[Rectangle; N]>,
    ) -> Result<Transfer, D::Error> {
        let screen = Rectangle::new(Point::zero(), self.size);
        let regions = self.previous.as_ref().and_then(|old| damage(old, &state));
        let full = [screen];
        let mut sent = Transfer::default();
        for rect in regions.as_ref().map_or(&full[..], |r| &r[..]) {
            let region = screen.intersection(rect);
            if !region.is_zero_sized()
                && let Err(error) = self.present_region(region, &state, &mut sent)
            {
                self.invalidate();
                return Err(error);
            }
        }
        self.previous = Some(state);
        Ok(sent)
    }

    fn present_region(
        &mut self,
        region: Rectangle,
        state: &S,
        sent: &mut Transfer,
    ) -> Result<(), D::Error> {
        let width = region.size.width as usize;
        let height = region.size.height as usize;
        let rows = (self.scratch.len() / (2 * width)).min(height);
        let (before, after) = self.scratch.split_at_mut(rows * width);
        for top in (0..height).step_by(rows) {
            let lines = rows.min(height - top);
            let len = lines * width;
            let area = Rectangle::new(
                region.top_left + Point::new(0, top as i32),
                Size::new(region.size.width, lines as u32),
            );
            let render = |pixels: &mut [D::Color], model: &S| {
                pixels.fill(self.background);
                (self.paint)(
                    model,
                    &mut Strip {
                        pixels,
                        area,
                        screen: self.size,
                    },
                );
            };
            render(&mut after[..len], state);
            let changed = if let Some(old) = &self.previous {
                render(&mut before[..len], old);
                let Some(rect) = changed_bounds(&before[..len], &after[..len], width) else {
                    continue;
                };
                rect
            } else {
                Rectangle::new(Point::zero(), area.size)
            };
            let left = changed.top_left.x as usize;
            let end = left + changed.size.width as usize;
            let y = changed.top_left.y as usize;
            let height = changed.size.height;
            let mut send = |start: usize, stop: usize| {
                let window = Rectangle::new(
                    area.top_left + Point::new(start as i32, y as i32),
                    Size::new((stop - start) as u32, height),
                );
                let colors = after[..len]
                    .chunks_exact(width)
                    .skip(y)
                    .take(height as usize)
                    .flat_map(|row| row[start..stop].iter().copied());
                self.target.fill_contiguous(&window, colors)?;
                sent.rectangles = sent.rectangles.saturating_add(1);
                sent.pixels = sent.pixels.saturating_add(window.size.width * height);
                Ok(())
            };
            if self.previous.is_none() || end - left <= usize::from(self.merge_gap) + 2 {
                send(left, end)?;
                continue;
            }
            // 両端の列には必ず差がある。全行が一致する列だけを分割候補とする。
            let mut pending = Run::new(left as u16);
            for x in left + 1..end {
                if x == end - 1
                    || (y..y + height as usize).any(|row| {
                        let index = row * width + x;
                        before[index] != after[index]
                    })
                {
                    let (done, next) = pending.include(x as u16, self.merge_gap);
                    if let Some(run) = done {
                        let (first, last) = run.bounds();
                        send(usize::from(first), usize::from(last) + 1)?;
                    }
                    pending = next;
                }
            }
            let (first, last) = pending.bounds();
            send(usize::from(first), usize::from(last) + 1)?;
        }
        Ok(())
    }
}

fn changed_bounds<C: PartialEq>(before: &[C], after: &[C], width: usize) -> Option<Rectangle> {
    let (mut left, mut top, mut right, mut bottom) = (width, usize::MAX, 0, 0);
    for (y, (a, b)) in before
        .chunks_exact(width)
        .zip(after.chunks_exact(width))
        .enumerate()
    {
        let mut pairs = a.iter().zip(b);
        if let Some(x) = pairs.position(|(l, r)| l != r) {
            left = left.min(x);
            right = right.max(
                pairs
                    .rev()
                    .position(|(l, r)| l != r)
                    .map_or(x, |n| width - 1 - n),
            );
            top = top.min(y);
            bottom = y;
        }
    }
    (left < width).then(|| {
        Rectangle::new(
            Point::new(left as i32, top as i32),
            Size::new((right - left + 1) as u32, (bottom - top + 1) as u32),
        )
    })
}
