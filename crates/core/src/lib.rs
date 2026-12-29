//! DBDS の可変分割、波形の集約と数値入力。状態と表示を描画環境から分離する。
//!
//! ```
//! use densebench_core::{Action, Scale, Slider};
//! let s = Slider::new(1, 100, 10).unwrap();
//! let scale = Scale::logarithmic(s).unwrap();
//! assert_eq!(scale.at(0.5), Some(10));
//! let next = s.update(Action::Increase);
//! assert_eq!(next.value(), 11);
//! assert_eq!(s.view().diff(next.view()).apply(s.view()), next.view());
//! ```
#![no_std]
#![forbid(unsafe_code)]

pub mod chart;
pub mod damage;
mod decimal;
mod discrete;
pub mod layout;
pub mod paint;
mod projection;
pub use decimal::{DecimalPlaces, DecimalText};
pub use discrete::{Action, Patch, Slider, View};

impl Slider {
    /// 線形目盛り上の位置。span は両端の画素座標の差である。
    /// 単一値は左端に置く。乗算と丸めは i32 全域で桁あふれしない。
    pub fn pixel(self, span: u16) -> u16 {
        let range = self.max().abs_diff(self.min());
        if range == 0 {
            return 0;
        }
        rounded_ratio(self.view().rank, span.into(), range) as u16
    }

    /// 線形目盛りの位置から確定値を求める。幅が 0 の場合は値を保持する。
    pub fn at_pixel(self, offset: u16, span: u16) -> Self {
        if span == 0 {
            return self;
        }
        let range = self.max().abs_diff(self.min());
        let rank = rounded_ratio(offset.min(span).into(), range, span.into());
        self.update(Action::Set(
            (i64::from(self.min()) + i64::from(rank)) as i32,
        ))
    }
}

// a <= denominator. Even for u32::MAX the product plus half the divisor fits u64.
fn rounded_ratio(a: u32, b: u32, denominator: u32) -> u32 {
    ((u64::from(a) * u64::from(b) + u64::from(denominator / 2)) / u64::from(denominator)) as u32
}

/// 操作部品の配置順。個別に配置する場合も状態は共有する。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Part {
    Value,
    Decrease,
    Rail,
    Increase,
}
pub const DEFAULT_PARTS: [Part; 4] = [Part::Value, Part::Decrease, Part::Rail, Part::Increase];

/// 値域と目盛りを組み合わせた座標変換。確定値は保持しない。
#[derive(Clone, Copy, Debug)]
pub struct Scale {
    min: i32,
    max: i32,
    logarithmic: bool,
}

impl Scale {
    pub fn linear(s: Slider) -> Self {
        Self {
            min: s.min(),
            max: s.max(),
            logarithmic: false,
        }
    }

    /// 通常の対数目盛りでは正の値だけを扱う。
    pub fn logarithmic(s: Slider) -> Option<Self> {
        (s.min() > 0).then(|| Self {
            logarithmic: true,
            ..Self::linear(s)
        })
    }

    /// 単一値の場合の位置は左端。値域外の入力は拒否する。
    pub fn position(self, value: i32) -> Option<f64> {
        self.position_with(value, libm::log)
    }

    /// 描画環境の自然対数関数を利用する場合の変換。
    pub fn position_with(self, value: i32, log: impl Fn(f64) -> f64) -> Option<f64> {
        if !(self.min..=self.max).contains(&value) {
            return None;
        }
        if value == self.min {
            return Some(0.0);
        }
        if value == self.max {
            return Some(1.0);
        }
        let (lo, hi, v) = (self.min as f64, self.max as f64, value as f64);
        Some(if self.logarithmic {
            log(v / lo) / log(hi / lo)
        } else {
            (v - lo) / (hi - lo)
        })
    }

    /// 有限の位置を両端に制限し、逆変換した値を最寄りの整数に丸める。
    /// 中間点は大きい側を採用する。
    pub fn at(self, position: f64) -> Option<i32> {
        self.at_with(position, libm::log, libm::exp, libm::floor)
    }

    /// 描画環境の自然対数関数、指数関数、床関数を利用する場合の逆変換。
    pub fn at_with(
        self,
        position: f64,
        log: impl Fn(f64) -> f64,
        exp: impl Fn(f64) -> f64,
        floor: impl Fn(f64) -> f64,
    ) -> Option<i32> {
        if !position.is_finite() {
            return None;
        }
        if position <= 0.0 || self.min == self.max {
            return Some(self.min);
        }
        if position >= 1.0 {
            return Some(self.max);
        }
        let (lo, hi) = (self.min as f64, self.max as f64);
        let value = if self.logarithmic {
            lo * exp(position * log(hi / lo))
        } else {
            lo + position * (hi - lo)
        };
        Some((floor(value + 0.5) as i32).clamp(self.min, self.max))
    }
}

/// 同一の値域を持つ整数スライダーと目盛り。
#[derive(Clone, Copy, Debug)]
pub struct Control {
    slider: Slider,
    scale: Scale,
}

impl Control {
    pub fn linear(slider: Slider) -> Self {
        Self {
            slider,
            scale: Scale::linear(slider),
        }
    }

    pub fn logarithmic(slider: Slider) -> Option<Self> {
        Some(Self {
            slider,
            scale: Scale::logarithmic(slider)?,
        })
    }

    pub fn slider(self) -> Slider {
        self.slider
    }

    pub fn update(self, action: Action) -> Self {
        Self {
            slider: self.slider.update(action),
            ..self
        }
    }

    pub fn point(self, fraction: f64) -> Self {
        match self.scale.at(fraction) {
            Some(value) => self.update(Action::Set(value)),
            None => self,
        }
    }

    pub fn fraction(self) -> f64 {
        self.scale
            .position(self.slider.value())
            .expect("control and scale share their bounds")
    }
}
