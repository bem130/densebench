//! 高さ 10 ドットの固定ピッチフォント。字形表はフラッシュから直接参照する。
//!
//! ```
//! use densebench_embedded::font::JAPANESE;
//! assert_eq!(JAPANESE.width("温度 25℃"), 54);
//! assert!(JAPANESE.contains('測'));
//! ```

use embedded_graphics::{
    image::GetPixel, mono_font::ascii::FONT_6X10, pixelcolor::BinaryColor, prelude::*,
};

const RECORD: usize = 17;
type Entry = [u8; RECORD];

/// 先頭 2 バイトは Unicode 符号位置、続く 15 バイトは 12 bit × 10 行の字形。
/// 各行の最下位ビットが左端である。符号位置順に格納する。
#[derive(Clone, Copy)]
pub struct BitmapFont10<'a>(&'a [Entry]);

/// k12x10 と k6x10 の日本語字形。組み込み用途では必要な字形だけを選択できる。
pub const JAPANESE: BitmapFont10<'static> =
    BitmapFont10::from_bytes(include_bytes!("../fonts/k12x10.bin")).unwrap();

const fn code(entry: &Entry) -> u16 {
    u16::from_le_bytes([entry[0], entry[1]])
}

fn advance(ch: char) -> i32 {
    if ch.is_ascii() || ('\u{ff61}'..='\u{ff9f}').contains(&ch) {
        6
    } else {
        12
    }
}

impl<'a> BitmapFont10<'a> {
    /// `tools/k12x10.py` が生成する字形表を検査する。静的な字形表はコンパイル時に検査できる。
    pub const fn from_bytes(data: &'a [u8]) -> Option<Self> {
        let (entries, tail) = data.as_chunks::<RECORD>();
        if !tail.is_empty() {
            return None;
        }
        let mut prev = 127;
        let mut i = 0;
        while i < entries.len() {
            let c = code(&entries[i]);
            if c <= prev || (c >= 0xd800 && c <= 0xdfff) {
                return None;
            }
            prev = c;
            i += 1;
        }
        Some(Self(entries))
    }

    fn entry(self, ch: char) -> Option<&'a Entry> {
        let key = u16::try_from(ch as u32).ok()?;
        self.0
            .binary_search_by_key(&key, code)
            .ok()
            .map(|i| &self.0[i])
    }

    pub fn contains(self, ch: char) -> bool {
        (' '..='~').contains(&ch) || self.entry(ch).is_some()
    }

    /// 1 行の幅。ASCII と半角カナは 6 ドット、その他の文字は 12 ドット。
    pub fn width(self, text: &str) -> u32 {
        text.chars()
            .fold(0u32, |x, ch| x.saturating_add(advance(ch) as u32))
    }

    /// 左上を基準に背景を透過して描き、次の文字の X 座標を返す。
    /// 右端を超える文字は省略する。未収録の文字は同じ幅の枠で表す。
    pub fn draw<D: DrawTarget>(
        self,
        target: &mut D,
        origin: Point,
        right: i32,
        text: &str,
        color: D::Color,
    ) -> Result<i32, D::Error> {
        let rect = target.bounding_box();
        let first = rect.top_left.y.saturating_sub(origin.y).clamp(0, 10) as usize;
        let last = rect
            .top_left
            .y
            .saturating_add_unsigned(rect.size.height)
            .saturating_sub(origin.y)
            .clamp(0, 10) as usize;
        let mut x = origin.x;
        for ch in text.chars() {
            let w = advance(ch);
            let Some(end) = x.checked_add(w).filter(|&v| v <= right) else {
                break;
            };
            if first < last && end > rect.top_left.x {
                let glyph = Glyph::new(self, ch);
                let pixels = (first..last).flat_map(|row| {
                    let mut bits = glyph.row(row) & ((1u16 << w) - 1);
                    let y = origin.y.saturating_add(row as i32);
                    core::iter::from_fn(move || {
                        if bits == 0 {
                            return None;
                        }
                        let dx = bits.trailing_zeros() as i32;
                        bits &= bits - 1;
                        Some(Pixel(Point::new(x + dx, y), color))
                    })
                });
                target.draw_iter(pixels)?;
            }
            x = end;
        }
        Ok(x)
    }
}

enum Glyph<'a> {
    Ascii(Point),
    Bitmap(&'a Entry),
    Missing(u16),
}

impl<'a> Glyph<'a> {
    fn new(font: BitmapFont10<'a>, ch: char) -> Self {
        if (' '..='~').contains(&ch) {
            let index = ch as i32 - 32;
            Self::Ascii(Point::new((index % 16) * 6, (index / 16) * 10))
        } else if let Some(entry) = font.entry(ch) {
            Self::Bitmap(entry)
        } else {
            Self::Missing(1 << (advance(ch) - 2))
        }
    }
    fn row(&self, y: usize) -> u16 {
        match self {
            Self::Bitmap(entry) => {
                let i = 2 + y * 3 / 2;
                (u16::from_le_bytes([entry[i], entry[i + 1]]) >> ((y & 1) * 4)) & 0xfff
            }
            Self::Ascii(base) => {
                let mut bits = 0;
                for x in 0..6 {
                    if FONT_6X10.image.pixel(*base + Point::new(x, y as i32))
                        == Some(BinaryColor::On)
                    {
                        bits |= 1 << x;
                    }
                }
                bits
            }
            Self::Missing(edge) => match y {
                0 | 8 => edge * 2 - 1,
                9 => 0,
                _ => edge | 1,
            },
        }
    }
}

/// 描画先の ASCII キャッシュと 1 行 12 bit の追加字形を併用する。
pub(crate) enum Cell {
    Cached(usize),
    Rows([u16; 10]),
}

#[inline]
pub(crate) fn cells<'a>(
    extra: Option<BitmapFont10<'a>>,
    left: usize,
    right: usize,
    text: &'a str,
) -> impl Iterator<Item = (usize, Cell)> + 'a {
    let mut x = left;
    text.chars().map_while(move |ch| {
        let at = x;
        if let Some(extra) = extra
            && !ch.is_ascii()
        {
            let w = advance(ch) as usize;
            x += w;
            if x > right {
                return None;
            }
            let glyph = Glyph::new(extra, ch);
            let mask = (1u16 << w) - 1;
            let rows = core::array::from_fn(|i| glyph.row(i) & mask);
            Some((at, Cell::Rows(rows)))
        } else {
            x += 6;
            if x > right {
                return None;
            }
            let index = if (' '..='~').contains(&ch) {
                ch as usize - 32
            } else {
                31
            };
            Some((at, Cell::Cached(index)))
        }
    })
}
