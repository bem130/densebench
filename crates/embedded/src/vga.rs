//! WVGA の走査用フレーム。1 ワードの下位 30 bit に左から 10 画素を格納する。
//! PIO は右シフト、3 bit 出力、autopull 閾値 30 bit を想定する。
use core::convert::Infallible;
use embedded_graphics::{pixelcolor::raw::RawU4, prelude::*, primitives::Rectangle};

mod rgb332;
#[cfg(feature = "rp2350")]
pub mod timing;
pub use rgb332::{Ascii332, Band332, Raster332, Rgb332, STRIDE_332, WORDS_332};

pub const WIDTH: usize = 800;
pub const HEIGHT: usize = 480;
pub const STRIDE: usize = WIDTH / 10;
pub const WORDS: usize = STRIDE * HEIGHT;
pub const LINE_CYCLES: u32 = 992 * 5;
pub const FRAME_CYCLES: u32 = LINE_CYCLES * 500;

/// 余裕率の 1/10 % 表示。負数は期限超過を表す。実行時間と予算は同じ単位で与える。
pub fn spare_tenths(elapsed: u32, budget: core::num::NonZeroU32) -> i64 {
    let budget = i64::from(budget.get());
    1000 - (i64::from(elapsed) * 1000 + budget / 2) / budget
}

/// 水平同期、垂直同期、RGB の順に Y の初期値を示す。
pub const PRELOAD_Y: [u32; 3] = [142, 479, 799];

/// 同じ PIO ブロックに配置する 3 プログラム。ピン設定と DMA はボード側で行う。
#[cfg(feature = "rp2350")]
pub fn programs() -> [pio::Program<32>; 3] {
    [
        pio::pio_file!("wvga.pio", select_program("horizontal")).program,
        pio::pio_file!("wvga.pio", select_program("vertical")).program,
        pio::pio_file!("wvga.pio", select_program("pixels")).program,
    ]
}

/// RGB332 用。OUT の範囲に 8 本を指定し、右シフト、autopull の閾値を 32 にする。
#[cfg(feature = "rp2350")]
pub fn programs_332() -> [pio::Program<32>; 3] {
    let [hs, vs, _] = programs();
    [
        hs,
        vs,
        pio::pio_file!("wvga.pio", select_program("pixels332")).program,
    ]
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Rgb111(u8);
impl PixelColor for Rgb111 {
    type Raw = RawU4;
}
impl Rgb111 {
    pub const BLACK: Self = Self(0);
    pub const WHITE: Self = Self(7);
    pub const fn new(red: bool, green: bool, blue: bool) -> Self {
        Self(red as u8 | ((green as u8) << 1) | ((blue as u8) << 2))
    }
    pub const fn bits(self) -> u8 {
        self.0
    }
    const fn repeated(self) -> u32 {
        self.0 as u32 * 0x0924_9249
    }
}

/// 呼び出し側の SRAM を借用する。DMA による走査中の領域を可変借用しないこと。
pub struct Wvga<'a>(pub &'a mut [u32; WORDS]);

/// FONT_6X10 の ASCII 字形を走査用のマスクに変換する。生成は初期化時の 1 回でよい。
pub struct Ascii6x10([[u32; 10]; 96]);

impl Default for Ascii6x10 {
    fn default() -> Self {
        use embedded_graphics::{
            image::GetPixel, mono_font::ascii::FONT_6X10, pixelcolor::BinaryColor,
        };
        let mut glyphs = [[0; 10]; 96];
        for (i, rows) in glyphs.iter_mut().enumerate() {
            for (y, mask) in rows.iter_mut().enumerate() {
                for x in 0..6 {
                    let p = Point::new(((i % 16) * 6 + x) as i32, ((i / 16) * 10 + y) as i32);
                    if FONT_6X10.image.pixel(p) == Some(BinaryColor::On) {
                        *mask |= 7 << (x * 3);
                    }
                }
            }
        }
        Self(glyphs)
    }
}

/// 5 画素を 3 bit ずつ展開する。2 回の参照で 1 ワードに対応する。
const FIVE: [u32; 32] = {
    let mut masks = [0; 32];
    let mut i = 1;
    while i < 32 {
        masks[i] = (masks[i / 2] << 3) | ((i as u32 & 1) * 7);
        i += 1;
    }
    masks
};

impl Wvga<'_> {
    fn band(&mut self) -> Raster111<'_, STRIDE, HEIGHT> {
        Raster111 {
            words: self.0,
            top: 0,
        }
    }
    pub fn ascii(
        &mut self,
        font: &Ascii6x10,
        origin: Point,
        right: u16,
        text: &str,
        color: Rgb111,
    ) {
        self.band().ascii(font, origin, right, text, color);
    }
    pub fn text(
        &mut self,
        font: &Ascii6x10,
        extra: crate::font::BitmapFont10<'_>,
        origin: Point,
        right: u16,
        text: &str,
        color: Rgb111,
    ) {
        self.band().text(font, extra, origin, right, text, color);
    }
}

impl OriginDimensions for Wvga<'_> {
    fn size(&self) -> Size {
        Size::new(WIDTH as u32, HEIGHT as u32)
    }
}
impl DrawTarget for Wvga<'_> {
    type Color = Rgb111;
    type Error = Infallible;
    fn draw_iter<I: IntoIterator<Item = Pixel<Rgb111>>>(
        &mut self,
        pixels: I,
    ) -> Result<(), Infallible> {
        self.band().draw_iter(pixels)
    }
    fn clear(&mut self, c: Rgb111) -> Result<(), Infallible> {
        self.band().clear(c)
    }
    fn fill_solid(&mut self, r: &Rectangle, c: Rgb111) -> Result<(), Infallible> {
        self.band().fill_solid(r, c)
    }
}

/// RGB111 の連続する走査線。PITCH は 1 行のワード数、LINES は画面全体の行数。
/// 1 ワードに 10 画素を格納し、帯の原点は画面座標で指定する。
pub struct Raster111<'a, const PITCH: usize, const LINES: usize> {
    words: &'a mut [u32],
    top: usize,
}
impl<'a, const PITCH: usize, const LINES: usize> Raster111<'a, PITCH, LINES> {
    pub fn new(words: &'a mut [u32], top: usize) -> Option<Self> {
        if PITCH == 0
            || PITCH > 65535 / 10
            || LINES > 65535
            || words.is_empty()
            || !words.len().is_multiple_of(PITCH)
            || top >= LINES
            || words.len() / PITCH > LINES - top
        {
            return None;
        }
        Some(Self { words, top })
    }

    /// 英数字にはキャッシュを使用し、和文には指定した字形表を使用する。
    pub fn text(
        &mut self,
        ascii: &Ascii6x10,
        extra: crate::font::BitmapFont10<'_>,
        origin: Point,
        right: u16,
        text: &str,
        color: Rgb111,
    ) {
        self.draw_label(ascii, Some(extra), origin, right, text, color);
    }

    /// 左上座標を基準に透明背景の ASCII を描く。right は描画領域の右端の次の座標。
    /// 右端または下端で欠ける文字は省略する。非 ASCII 文字は ? に置換する。
    pub fn ascii(
        &mut self,
        font: &Ascii6x10,
        origin: Point,
        right: u16,
        text: &str,
        color: Rgb111,
    ) {
        self.draw_label(font, None, origin, right, text, color);
    }

    #[inline]
    fn draw_label(
        &mut self,
        font: &Ascii6x10,
        extra: Option<crate::font::BitmapFont10<'_>>,
        origin: Point,
        right: u16,
        text: &str,
        color: Rgb111,
    ) {
        use crate::font::{Cell, cells};
        if origin.x < 0 || origin.y < 0 || origin.y > LINES as i32 - 10 {
            return;
        }
        let y = origin.y as usize;
        let first = self.top.saturating_sub(y);
        let last = (self.top + self.words.len() / PITCH)
            .saturating_sub(y)
            .min(10);
        if first >= last {
            return;
        }
        let line_start = (y + first - self.top) * PITCH;
        let fill = color.repeated();
        for (x, cell) in cells(
            extra,
            origin.x as usize,
            usize::from(right).min(PITCH * 10),
            text,
        ) {
            match cell {
                Cell::Cached(index) => {
                    let mut i = line_start + x / 10;
                    let shift = (x % 10) * 3;
                    for &bits in &font.0[index][first..last] {
                        let mask = (bits << shift) & 0x3fff_ffff;
                        self.words[i] = (self.words[i] & !mask) | (fill & mask);
                        if shift > 12 {
                            let mask = bits >> (30 - shift);
                            self.words[i + 1] = (self.words[i + 1] & !mask) | (fill & mask);
                        }
                        i += PITCH;
                    }
                }
                Cell::Rows(rows) => {
                    let mut line = line_start + x / 10;
                    for &row in &rows[first..last] {
                        let mut bits = (row as usize) << (x % 10);
                        let mut i = line;
                        while bits != 0 {
                            let mask = FIVE[bits & 31] | (FIVE[(bits >> 5) & 31] << 15);
                            self.words[i] = (self.words[i] & !mask) | (fill & mask);
                            bits >>= 10;
                            i += 1;
                        }
                        line += PITCH;
                    }
                }
            }
        }
    }
}

impl<const PITCH: usize, const LINES: usize> Dimensions for Raster111<'_, PITCH, LINES> {
    fn bounding_box(&self) -> Rectangle {
        Rectangle::new(
            Point::new(0, self.top as i32),
            Size::new((PITCH * 10) as u32, (self.words.len() / PITCH) as u32),
        )
    }
}
impl<const PITCH: usize, const LINES: usize> DrawTarget for Raster111<'_, PITCH, LINES> {
    type Color = Rgb111;
    type Error = Infallible;

    fn draw_iter<I: IntoIterator<Item = Pixel<Rgb111>>>(
        &mut self,
        pixels: I,
    ) -> Result<(), Infallible> {
        for Pixel(p, c) in pixels {
            let (x, y) = (p.x as usize, (p.y as usize).wrapping_sub(self.top));
            if x < (PITCH * 10) && y < self.words.len() / PITCH {
                let word = &mut self.words[y * PITCH + x / 10];
                let shift = (x % 10) * 3;
                *word = (*word & !(7 << shift)) | (u32::from(c.0) << shift);
            }
        }
        Ok(())
    }

    fn clear(&mut self, color: Rgb111) -> Result<(), Infallible> {
        self.words.fill(color.repeated());
        Ok(())
    }

    /// 完全に含まれるワードは一括して更新し、左右の端でのみ既存の画素を読む。
    fn fill_solid(&mut self, area: &Rectangle, color: Rgb111) -> Result<(), Infallible> {
        // 波形の縦線は描画範囲内に収めてある。2 画素がワードをまたぐ場合も、
        // 最上位 2 bit は使用しない。
        let x = area.top_left.x as usize;
        let y = (area.top_left.y as usize).wrapping_sub(self.top);
        if area.size.width == 2
            && x < PITCH * 10 - 1
            && let Some(rows) = self
                .words
                .as_chunks_mut::<PITCH>()
                .0
                .get_mut(y..y.saturating_add(area.size.height as usize))
        {
            let bits = color.repeated();
            let p = x / 10;
            let shift = 3 * (x % 10);
            if shift == 27 {
                for row in rows {
                    row[p] = row[p] & !0x3800_0000 | bits & 0x3800_0000;
                    row[p + 1] = row[p + 1] & !7 | bits & 7;
                }
            } else {
                let mask = 63 << shift;
                for row in rows {
                    row[p] = row[p] & !mask | bits & mask;
                }
            }
            return Ok(());
        }
        let x = area.top_left.x.max(0) as usize;
        let y = area.top_left.y.max(self.top as i32) as usize;
        let end = area
            .top_left
            .x
            .saturating_add_unsigned(area.size.width)
            .clamp(0, (PITCH * 10) as i32) as usize;
        let bottom = area
            .top_left
            .y
            .saturating_add_unsigned(area.size.height)
            .clamp(0, (self.top + self.words.len() / PITCH) as i32) as usize;
        if x >= end || y >= bottom {
            return Ok(());
        }
        if x == 0 && end == PITCH * 10 {
            self.words[(y - self.top) * PITCH..(bottom - self.top) * PITCH].fill(color.repeated());
            return Ok(());
        }
        let (first, last) = (x / 10, (end - 1) / 10);
        let left = 0x3fff_ffffu32 & (u32::MAX << ((x % 10) * 3));
        let right = (1u32 << (((end - 1) % 10 + 1) * 3)) - 1;
        let fill = color.repeated();
        let masked = |v: &mut u32, mask: u32| *v = (*v & !mask) | (fill & mask);
        let (rows, _) = self.words.as_chunks_mut::<PITCH>();
        for row in &mut rows[y - self.top..bottom - self.top] {
            if first == last {
                masked(&mut row[first], left & right);
            } else {
                masked(&mut row[first], left);
                row[first + 1..last].fill(fill);
                masked(&mut row[last], right);
            }
        }
        Ok(())
    }
}
