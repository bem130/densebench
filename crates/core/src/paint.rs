//! 異なる描画環境で同じ画面を構成するための矩形と単一行テキスト。
//! 呼び出し側が記憶域を選択する。即時処理には借用文字列を使用できる。
use crate::layout::Area;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Primitive<T> {
    pub area: Area,
    pub rgb: [u8; 3],
    /// None は矩形の塗りつぶし。文字列の領域は左上の位置、最大幅、行高を表す。
    pub text: Option<T>,
}

impl<T> Primitive<T> {
    pub fn map<U>(self, label: impl FnOnce(T) -> U) -> Primitive<U> {
        Primitive {
            area: self.area,
            rgb: self.rgb,
            text: self.text.map(label),
        }
    }
}

/// 固定比率の画面を描画先に収める等方変換。空の領域には描画しない。
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Fit {
    pub scale: f32,
    pub left: f32,
    pub top: f32,
}

impl Fit {
    pub fn new([width, height]: [u16; 2], [w, h]: [f32; 2]) -> Option<Self> {
        if width == 0 || height == 0 || !w.is_finite() || !h.is_finite() || w <= 0. || h <= 0. {
            return None;
        }
        let (width, height) = (f32::from(width), f32::from(height));
        let scale = (w / width).min(h / height);
        Some(Self {
            scale,
            left: (w - width * scale) * 0.5,
            top: (h - height * scale) * 0.5,
        })
    }
    pub fn bounds(self, area: Area) -> [f32; 4] {
        [
            self.left + area.x as f32 * self.scale,
            self.top + area.y as f32 * self.scale,
            f32::from(area.width) * self.scale,
            f32::from(area.height) * self.scale,
        ]
    }
}
