//! ヒープを使わず、共通の時間軸に合わせて波形を集約する。
//! 表示用の列と記録用のサンプルを独立に扱う。
//!
//! ```
//! use densebench_core::chart::{Envelope, Window};
//! let window = Window::new(1_000_000, 2_000_000).unwrap();
//! let mut signal = Envelope::<500>::new();
//! signal.record(window, 1_000_100, Some(2));
//! signal.record(window, 1_000_200, Some(87));
//! signal.record(window, 1_000_300, None);
//! let column = signal.columns().next().unwrap();
//! assert_eq!(column.range(), Some((2, 87)));
//! assert!(column.missing());
//! ```

/// 時刻の単位は呼び出し側が統一する。終端の時刻は次の窓に属する。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Window {
    start: u64,
    span: u32,
}

impl Window {
    pub const fn new(start: u64, span: u32) -> Option<Self> {
        if span == 0 || start > u64::MAX - span as u64 {
            None
        } else {
            Some(Self { start, span })
        }
    }

    pub const fn start(self) -> u64 {
        self.start
    }
    pub const fn end(self) -> u64 {
        self.start + self.span as u64
    }

    /// 同じ時刻を異なる信号でも同じ列に割り当てる。
    pub fn column(self, time: u64, width: u16) -> Option<u16> {
        let offset = time.checked_sub(self.start)?;
        if offset >= self.span as u64 || width == 0 {
            return None;
        }
        let col = match (offset as u32).checked_mul(width.into()) {
            Some(product) => product / self.span,
            None => (offset * u64::from(width) / u64::from(self.span)) as u32,
        };
        Some(col as u16)
    }
}

/// 空の列、数値のある列、欠測のある列を区別する。同一列で数値と欠測が混在し得る。
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Column {
    low: i32,
    high: i32,
    valid: bool,
    missing: bool,
}

impl Column {
    pub const EMPTY: Self = Self {
        low: 0,
        high: 0,
        valid: false,
        missing: false,
    };
    pub fn range(self) -> Option<(i32, i32)> {
        self.valid.then_some((self.low, self.high))
    }
    pub fn missing(self) -> bool {
        self.missing
    }
    pub fn push(&mut self, value: Option<i32>) {
        if let Some(v) = value {
            if self.valid {
                self.low = self.low.min(v);
                self.high = self.high.max(v);
            } else {
                self.low = v;
                self.high = v;
                self.valid = true;
            }
        } else {
            self.missing = true;
        }
    }
}

/// 各列で最小値・最大値・欠測を保存する。表示を整数列だけ移動する場合は再集約を省ける。
pub struct Envelope<const W: usize> {
    data: [Column; W],
    first: usize,
}

impl<const W: usize> Default for Envelope<W> {
    fn default() -> Self {
        Self::new()
    }
}

impl<const W: usize> Envelope<W> {
    pub const fn new() -> Self {
        assert!(W > 0 && W <= u16::MAX as usize);
        Self {
            data: [Column::EMPTY; W],
            first: 0,
        }
    }
    pub fn clear(&mut self) {
        self.data.fill(Column::EMPTY);
        self.first = 0;
    }
    pub fn columns(&self) -> impl Iterator<Item = Column> + '_ {
        let (left, right) = self.data.split_at(self.first);
        right.iter().chain(left).copied()
    }
    pub fn record(&mut self, window: Window, time: u64, value: Option<i32>) -> bool {
        let Some(col) = window.column(time, W as u16) else {
            return false;
        };
        self.push(col, value)
    }
    pub fn push(&mut self, col: u16, value: Option<i32>) -> bool {
        if col as usize >= W {
            return false;
        }
        let index = self.first + col as usize;
        self.data[if index < W { index } else { index - W }].push(value);
        true
    }
    /// 指定した列数だけ古い情報を捨てる。時間幅や列の境界が変わる場合は全体を再集約する。
    pub fn advance(&mut self, columns: usize) {
        if columns >= W {
            self.clear();
        } else {
            for _ in 0..columns {
                self.data[self.first] = Column::EMPTY;
                self.first += 1;
                if self.first == W {
                    self.first = 0;
                }
            }
        }
    }
    /// 全欠測なら None、一定値ならその値を含む幅のある範囲を返す。
    pub fn bounds(&self) -> Option<Axis> {
        let (lo, hi) = self
            .columns()
            .filter_map(Column::range)
            .reduce(|(a, b), (c, d)| (a.min(c), b.max(d)))?;
        Some(if lo == hi {
            Axis {
                low: lo.saturating_sub(1),
                high: hi.saturating_add(1),
            }
        } else {
            Axis { low: lo, high: hi }
        })
    }
}

/// 目盛りの位置と範囲外の判定。最小値、最大値はともに表示範囲に含む。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Axis {
    low: i32,
    high: i32,
}

impl Axis {
    pub const fn new(low: i32, high: i32) -> Option<Self> {
        if low < high {
            Some(Self { low, high })
        } else {
            None
        }
    }
    pub const fn limits(self) -> (i32, i32) {
        (self.low, self.high)
    }
    /// 上限が 0、下限が span。範囲外は端に投影し、原値は変更しない。
    pub fn row(self, value: i32, span: u16) -> u16 {
        if value >= self.high {
            return 0;
        }
        if value <= self.low {
            return span;
        }
        let num = self.high.abs_diff(value);
        let range = self.high.abs_diff(self.low);
        if let Some(v) = num
            .checked_mul(span.into())
            .and_then(|v| v.checked_add(range / 2))
        {
            (v / range) as u16
        } else {
            super::rounded_ratio(num, span.into(), range) as u16
        }
    }
}

/// 画素列に投影した数値範囲。欠測と上限・下限超過は数値と独立に保持する。
#[derive(Clone, Copy, Default, Debug, PartialEq, Eq)]
pub struct Segment {
    top: u16,
    bottom: u16,
    flags: u8,
}

impl Segment {
    const EMPTY: Self = Self {
        top: 0,
        bottom: 0,
        flags: 0,
    };

    pub fn project(col: Column, axis: Axis, span: u16) -> Self {
        let mut result = Self {
            flags: u8::from(col.missing()),
            ..Self::EMPTY
        };
        if let Some((lo, hi)) = col.range() {
            if lo < axis.low {
                result.flags |= 2;
            }
            if hi > axis.high {
                result.flags |= 4;
            }
            if lo <= axis.high && hi >= axis.low {
                result.flags |= 8;
                result.top = axis.row(hi, span);
                result.bottom = if hi == lo {
                    result.top
                } else {
                    axis.row(lo, span)
                };
            }
        }
        result
    }
    pub fn rows(self) -> Option<(u16, u16)> {
        (self.flags & 8 != 0).then_some((self.top, self.bottom))
    }
    pub fn missing(self) -> bool {
        self.flags & 1 != 0
    }
    pub fn below(self) -> bool {
        self.flags & 2 != 0
    }
    pub fn above(self) -> bool {
        self.flags & 4 != 0
    }
}

/// 複数の描画先や帯で再利用できる、1 波形分の投影結果。
pub struct Projection<const W: usize> {
    segments: [Segment; W],
    axis: Axis,
    span: u16,
}

impl<const W: usize> Projection<W> {
    pub const fn empty(axis: Axis, span: u16) -> Self {
        assert!(W > 0 && W <= u16::MAX as usize);
        Self {
            segments: [Segment::EMPTY; W],
            axis,
            span,
        }
    }
    pub fn update(&mut self, signal: &Envelope<W>, axis: Axis, span: u16) {
        self.axis = axis;
        self.span = span;
        for (out, c) in self.segments.iter_mut().zip(signal.columns()) {
            *out = Segment::project(c, axis, span);
        }
    }
    /// 同じ時間刻みで右端に N 列を追加し、表示幅を超える列を左から除く。
    /// 縦軸、描画高、列の時間幅を変更した場合は `update` で全体を再計算する。
    pub fn advance<const N: usize>(&mut self, tail: &Envelope<N>) {
        let shift = N.min(W);
        self.segments.copy_within(shift.., 0);
        for (out, col) in self.segments[W - shift..]
            .iter_mut()
            .zip(tail.columns().skip(N - shift))
        {
            *out = Segment::project(col, self.axis, self.span);
        }
    }
    pub fn axis(&self) -> Axis {
        self.axis
    }
    pub fn span(&self) -> u16 {
        self.span
    }
    pub fn segments(&self) -> &[Segment; W] {
        &self.segments
    }
}

/// 固定幅の列群を時系列順に保持する。各群の描画範囲を更新時に求め、
/// 走査中の帯に寄与しない群を省略する。
pub struct RollingProjection<const STEP: usize, const COUNT: usize> {
    blocks: [Block<STEP>; COUNT],
    next: usize,
    axis: Axis,
    span: u16,
}

#[derive(Clone, Copy)]
struct Block<const STEP: usize> {
    segments: [Segment; STEP],
    min: u16,
    max: u16,
}

impl<const STEP: usize, const COUNT: usize> RollingProjection<STEP, COUNT> {
    const EMPTY_BLOCK: Block<STEP> = Block {
        segments: [Segment::EMPTY; STEP],
        min: 1,
        max: 0,
    };

    pub const fn empty(axis: Axis, span: u16) -> Self {
        assert!(STEP > 0 && COUNT > 0 && COUNT <= u16::MAX as usize / STEP);
        Self {
            blocks: [Self::EMPTY_BLOCK; COUNT],
            axis,
            span,
            next: 0,
        }
    }

    /// 軸や表示寸法を変更し、投影先をその場で初期化する。全列の一時配列を作らない。
    pub fn reset(&mut self, axis: Axis, span: u16) {
        self.axis = axis;
        self.span = span;
        self.next = 0;
        self.blocks.fill(Self::EMPTY_BLOCK);
    }

    pub fn axis(&self) -> Axis {
        self.axis
    }
    pub fn span(&self) -> u16 {
        self.span
    }

    /// 既存の列を移動せずに最も古い区間を更新する。
    pub fn advance(&mut self, tail: &Envelope<STEP>) {
        let block = &mut self.blocks[self.next];
        let (mut min, mut max) = (u16::MAX, 0);
        for (out, col) in block.segments.iter_mut().zip(tail.columns()) {
            *out = Segment::project(col, self.axis, self.span);
            if out.missing() {
                min = 0;
                max = self.span;
            }
            if out.above() {
                min = 0;
            }
            if out.below() {
                min = min.min(self.span);
                max = self.span;
            }
            if let Some((a, b)) = out.rows() {
                min = min.min(a);
                max = max.max(b);
            }
        }
        block.min = min;
        block.max = max;
        self.next = (self.next + 1) % COUNT;
    }

    /// 両端を含む行範囲に重なる列群を、画面上の開始列とともに返す。
    pub fn overlapping(
        &self,
        low: u16,
        high: u16,
    ) -> impl Iterator<Item = (usize, &[Segment; STEP])> + '_ {
        let (a, b) = self.blocks.split_at(self.next);
        b.iter().chain(a).enumerate().filter_map(move |(i, block)| {
            (low <= high && block.min <= block.max && low <= block.max && block.min <= high)
                .then_some((i * STEP, &block.segments))
        })
    }

    pub fn segments(&self) -> impl Iterator<Item = Segment> + '_ {
        let (a, b) = self.blocks.split_at(self.next);
        b.iter()
            .chain(a)
            .flat_map(|block| block.segments.iter().copied())
    }
}
