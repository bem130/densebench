//! 低位バイトから 4 画素ずつ送る 8 bit の VGA 描画先。
use super::{HEIGHT, WIDTH};
use core::convert::Infallible;
use embedded_graphics::{
    image::GetPixel,
    mono_font::ascii::FONT_6X10,
    pixelcolor::{BinaryColor, Rgb888, raw::RawU8},
    prelude::*,
    primitives::Rectangle,
};

pub const STRIDE_332: usize = WIDTH / 4;
pub const WORDS_332: usize = STRIDE_332 * HEIGHT;

/// 上位から RRR GGG BB。new は量子化済みの各成分を受け取る。
#[derive(Clone, Copy, Default, Debug, PartialEq, Eq)]
pub struct Rgb332(u8);

impl Rgb332 {
    pub const fn new(r: u8, g: u8, b: u8) -> Self {
        Self((r << 5) | ((g & 7) << 2) | (b & 3))
    }
    pub const fn from_bits(value: u8) -> Self {
        Self(value)
    }
    pub const fn bits(self) -> u8 {
        self.0
    }
    const fn repeated(self) -> u32 {
        u32::from_le_bytes([self.0; 4])
    }
}

impl PixelColor for Rgb332 {
    type Raw = RawU8;
}

impl From<RawU8> for Rgb332 {
    fn from(value: RawU8) -> Self {
        Self(value.into_inner())
    }
}

impl From<Rgb332> for RawU8 {
    fn from(value: Rgb332) -> Self {
        Self::new(value.0)
    }
}

impl From<Rgb888> for Rgb332 {
    fn from(value: Rgb888) -> Self {
        Self::new(value.r() >> 5, value.g() >> 5, value.b() >> 6)
    }
}

impl From<Rgb332> for Rgb888 {
    fn from(value: Rgb332) -> Self {
        let expand = |v: u8| (v << 5) | (v << 2) | (v >> 1);
        Self::new(expand(value.r()), expand(value.g()), value.b() * 85)
    }
}

impl RgbColor for Rgb332 {
    fn r(&self) -> u8 {
        self.0 >> 5
    }
    fn g(&self) -> u8 {
        self.0 >> 2 & 7
    }
    fn b(&self) -> u8 {
        self.0 & 3
    }
    const MAX_R: u8 = 7;
    const MAX_G: u8 = 7;
    const MAX_B: u8 = 3;
    const BLACK: Self = Self(0);
    const RED: Self = Self(0xe0);
    const GREEN: Self = Self(0x1c);
    const BLUE: Self = Self(0x03);
    const YELLOW: Self = Self(0xfc);
    const MAGENTA: Self = Self(0xe3);
    const CYAN: Self = Self(0x1f);
    const WHITE: Self = Self(0xff);
}

/// 6×10 の字形を 1 行 6 bit に格納する。展開表は 4 画素分。
pub struct Ascii332([[u8; 10]; 96]);

impl Default for Ascii332 {
    fn default() -> Self {
        let mut glyphs = [[0u8; 10]; 96];
        for (i, glyph) in glyphs.iter_mut().enumerate() {
            for (y, row) in glyph.iter_mut().enumerate() {
                for x in 0..6 {
                    let p = Point::new(((i % 16) * 6 + x) as i32, ((i / 16) * 10 + y) as i32);
                    if FONT_6X10.image.pixel(p) == Some(BinaryColor::On) {
                        *row |= 1 << x;
                    }
                }
            }
        }
        Self(glyphs)
    }
}

const MASKS: [u32; 16] = {
    let mut masks = [0; 16];
    let mut n = 0;
    while n < 16 {
        let mut bit = 0;
        while bit < 4 {
            if n & (1 << bit) != 0 {
                masks[n] |= 0xff << (bit * 8);
            }
            bit += 1;
        }
        n += 1;
    }
    masks
};

/// 800 × 480 の RGB332 バッファ。
pub type Band332<'a> = Raster332<'a, STRIDE_332, HEIGHT>;

/// PITCH は 1 行のワード数、LINES は画面全体の行数。1 ワードに 4 画素を格納する。
/// 描画座標は画面全体を基準とする。バッファの先頭は top 行目に対応する。
pub struct Raster332<'a, const PITCH: usize, const LINES: usize> {
    rows: &'a mut [[u32; PITCH]],
    top: usize,
}

impl<'a, const PITCH: usize, const LINES: usize> Raster332<'a, PITCH, LINES> {
    /// 1 行単位で任意の高さを選べる。全面を描く場合は top = 0、長さ WORDS_332 とする。
    pub fn new(words: &'a mut [u32], top: usize) -> Option<Self> {
        if PITCH == 0 || PITCH > 65535 / 4 || LINES > 65535 {
            return None;
        }
        let (rows, tail) = words.as_chunks_mut::<PITCH>();
        if !tail.is_empty() || rows.is_empty() || top > LINES || rows.len() > LINES - top {
            return None;
        }
        Some(Self { rows, top })
    }

    /// 混在する全角・半角文字を帯の範囲に合わせて描画する。
    pub fn text(
        &mut self,
        ascii: &Ascii332,
        extra: crate::font::BitmapFont10<'_>,
        origin: Point,
        right: u16,
        text: &str,
        color: Rgb332,
    ) {
        self.draw_label(ascii, Some(extra), origin, right, text, color);
    }

    /// 文字の左上を基準に描画する。帯の境界で分断された文字は各帯で該当する行だけを描く。
    pub fn ascii(&mut self, font: &Ascii332, origin: Point, right: u16, text: &str, color: Rgb332) {
        self.draw_label(font, None, origin, right, text, color);
    }

    #[inline]
    fn draw_label(
        &mut self,
        font: &Ascii332,
        extra: Option<crate::font::BitmapFont10<'_>>,
        origin: Point,
        right: u16,
        text: &str,
        color: Rgb332,
    ) {
        use crate::font::{Cell, cells};
        if origin.x < 0 || origin.y < 0 || origin.y > LINES as i32 - 10 {
            return;
        }
        let y = origin.y as usize;
        let first = self.top.saturating_sub(y);
        let last = (self.top + self.rows.len()).saturating_sub(y).min(10);
        if first >= last {
            return;
        }
        let dest = &mut self.rows[y + first - self.top..y + last - self.top];
        let fill = color.repeated();
        for (x, cell) in cells(
            extra,
            origin.x as usize,
            usize::from(right).min(PITCH * 4),
            text,
        ) {
            let start = x / 4;
            let shift = x % 4;
            let draw = |word: &mut u32, n: usize| {
                let mask = MASKS[n & 15];
                *word = (*word & !mask) | (fill & mask);
            };
            let paint = |row: &mut [u32; PITCH], bits: usize| {
                if bits == 0 {
                    return;
                }
                let bits = bits << shift;
                draw(&mut row[start], bits);
                draw(&mut row[start + 1], bits >> 4);
                if bits >= 256 {
                    draw(&mut row[start + 2], bits >> 8);
                }
                if bits >= 4096 {
                    draw(&mut row[start + 3], bits >> 12);
                }
            };
            match cell {
                Cell::Cached(i) => {
                    for (row, &bits) in dest.iter_mut().zip(&font.0[i][first..last]) {
                        paint(row, bits.into());
                    }
                }
                Cell::Rows(rows) => {
                    for (row, &bits) in dest.iter_mut().zip(&rows[first..last]) {
                        paint(row, bits.into());
                    }
                }
            }
        }
    }
}

impl<const PITCH: usize, const LINES: usize> Dimensions for Raster332<'_, PITCH, LINES> {
    fn bounding_box(&self) -> Rectangle {
        Rectangle::new(
            Point::new(0, self.top as i32),
            Size::new((PITCH * 4) as u32, self.rows.len() as u32),
        )
    }
}

impl<const PITCH: usize, const LINES: usize> DrawTarget for Raster332<'_, PITCH, LINES> {
    type Color = Rgb332;
    type Error = Infallible;

    fn draw_iter<I: IntoIterator<Item = Pixel<Rgb332>>>(
        &mut self,
        pixels: I,
    ) -> Result<(), Infallible> {
        for Pixel(p, c) in pixels {
            let x = p.x as usize;
            let y = (p.y as usize).wrapping_sub(self.top);
            if x < (PITCH * 4) && y < self.rows.len() {
                let word = &mut self.rows[y][x / 4];
                let shift = x % 4 * 8;
                *word = (*word & !(255 << shift)) | (u32::from(c.0) << shift);
            }
        }
        Ok(())
    }

    fn clear(&mut self, color: Rgb332) -> Result<(), Infallible> {
        self.rows.as_flattened_mut().fill(color.repeated());
        Ok(())
    }

    fn fill_solid(&mut self, area: &Rectangle, color: Rgb332) -> Result<(), Infallible> {
        // 帯に収まる幅 2 画素の線は各行で最大 2 ワードだけを更新する。
        let x = area.top_left.x as usize;
        let y = (area.top_left.y as usize).wrapping_sub(self.top);
        if area.size.width == 2
            && x < (PITCH * 4) - 1
            && let Some(rows) = self
                .rows
                .get_mut(y..y.saturating_add(area.size.height as usize))
        {
            let p = x / 4;
            let shift = (x % 4) * 8;
            let bits = color.repeated();
            if shift == 24 {
                for row in rows {
                    row[p] = row[p] & 0x00ff_ffff | bits & 0xff00_0000;
                    row[p + 1] = row[p + 1] & 0xffff_ff00 | bits & 0xff;
                }
            } else {
                let mask = 65535 << shift;
                for row in rows {
                    row[p] = row[p] & !mask | bits & mask;
                }
            }
            return Ok(());
        }
        let x = area.top_left.x.max(0) as usize;
        let top = area.top_left.y.max(self.top as i32) as usize;
        let right = area
            .top_left
            .x
            .saturating_add_unsigned(area.size.width)
            .clamp(0, (PITCH * 4) as i32) as usize;
        let bottom = area
            .top_left
            .y
            .saturating_add_unsigned(area.size.height)
            .clamp(0, (self.top + self.rows.len()) as i32) as usize;
        if x >= right || top >= bottom {
            return Ok(());
        }
        let rows = &mut self.rows[top - self.top..bottom - self.top];
        let fill = color.repeated();
        if x == 0 && right == (PITCH * 4) {
            rows.as_flattened_mut().fill(fill);
            return Ok(());
        }
        let last_x = right - 1;
        let (first, last) = (x / 4, last_x / 4);
        let left = u32::MAX << (x % 4 * 8);
        let right = u32::MAX >> ((3 - last_x % 4) * 8);
        let masked = |v: &mut u32, mask: u32| *v = (*v & !mask) | (fill & mask);
        if first == last {
            for row in rows {
                masked(&mut row[first], left & right);
            }
        } else {
            for row in rows {
                masked(&mut row[first], left);
                row[first + 1..last].fill(fill);
                masked(&mut row[last], right);
            }
        }
        Ok(())
    }
}
