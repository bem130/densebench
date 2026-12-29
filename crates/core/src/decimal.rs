//! 固定小数点表示。確定値と刻みは整数のまま保持する。

/// 小数部の桁数。固定長の表示領域で i32 全域を扱うため、0～9 桁に限る。
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct DecimalPlaces(u8);

/// 最大 12 文字。負号、整数部、小数点、小数部を含む。
#[derive(Clone, Copy, Debug)]
pub struct DecimalText {
    bytes: [u8; 12],
    start: u8,
}

impl DecimalText {
    pub fn as_str(&self) -> &str {
        core::str::from_utf8(&self.bytes[usize::from(self.start)..]).expect("ASCII digits")
    }
}

impl DecimalPlaces {
    pub const fn new(places: u8) -> Option<Self> {
        if places <= 9 {
            Some(Self(places))
        } else {
            None
        }
    }

    /// 最小単位の整数を十進表記に変換する。末尾の 0 も表示する。
    ///
    /// ```
    /// use densebench_core::DecimalPlaces;
    /// let places = DecimalPlaces::new(2).unwrap();
    /// assert_eq!(places.format(-5).as_str(), "-0.05");
    /// assert_eq!(places.parse("12.3"), Some(1230));
    /// assert_eq!(places.parse("12.345"), None);
    /// ```
    pub fn format(self, value: i32) -> DecimalText {
        let mut bytes = [0; 12];
        let mut start = bytes.len();
        let mut n = value.unsigned_abs();
        let mut digits = 0;
        loop {
            if self.0 != 0 && digits == self.0 {
                start -= 1;
                bytes[start] = b'.';
            }
            start -= 1;
            bytes[start] = b'0' + (n % 10) as u8;
            n /= 10;
            digits += 1;
            if n == 0 && digits > self.0 {
                break;
            }
        }
        if value < 0 {
            start -= 1;
            bytes[start] = b'-';
        }
        DecimalText {
            bytes,
            start: start as u8,
        }
    }

    /// 整数部を必須とする。余分な桁、指数表記、範囲外の値は丸めずに拒否する。
    pub fn parse(self, text: &str) -> Option<i32> {
        let negative = text.starts_with('-');
        let text = text.strip_prefix('-').unwrap_or(text);
        let (whole, fraction) = match text.split_once('.') {
            Some((_, "")) => return None,
            Some(parts) => parts,
            None => (text, ""),
        };
        if whole.is_empty() || fraction.len() > usize::from(self.0) {
            return None;
        }
        let mut n = 0i32;
        for b in whole.bytes().chain(fraction.bytes()) {
            if !b.is_ascii_digit() {
                return None;
            }
            let digit = i32::from(b - b'0');
            n = n
                .checked_mul(10)?
                .checked_add(if negative { -digit } else { digit })?;
        }
        for _ in fraction.len()..usize::from(self.0) {
            n = n.checked_mul(10)?;
        }
        Some(n)
    }
}
