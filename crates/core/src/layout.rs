//! 親領域に対する n 分割。各区間は半開区間で、子の分割にも同じ規則を適用する。
//! 記憶量は O(N)。最小寸法の制約がなければ O(N)、再配分 1 回につき O(N) を要する。
//!
//! ```
//! use densebench_core::layout::{Area, Split};
//! let parent = Area::new(100, 20, 960, 600);
//! let split = Split::weighted([1, 3, 1]).unwrap();
//! let center = split.panes(parent).nth(1).unwrap();
//! assert_eq!(center.id, 1);
//! let children = Split::<2>::default();
//! assert_eq!(children.panes(center.area).count(), 2);
//! ```

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Direction {
    #[default]
    Auto,
    Columns,
    Rows,
}

/// 標準の操作部品で許可する操作。アプリからの配置指定は制限しない。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct SplitOptions {
    pub resize: bool,
    pub reorder: bool,
    pub maximize: bool,
}

impl SplitOptions {
    pub const FIXED: Self = Self {
        resize: false,
        reorder: false,
        maximize: false,
    };
}

impl Default for SplitOptions {
    fn default() -> Self {
        Self {
            resize: true,
            reorder: true,
            maximize: true,
        }
    }
}

/// 分割の操作名。パネルの見出しとは独立に変更できる。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct SplitLabels {
    pub maximize: &'static str,
    pub restore: &'static str,
    pub swap: &'static str,
    pub swap_hint: &'static str,
}

impl SplitLabels {
    pub const ENGLISH: Self = Self {
        maximize: "Max",
        restore: "Restore",
        swap: "Swap",
        swap_hint: "Swap with next",
    };
    pub const JAPANESE: Self = Self {
        maximize: "拡大",
        restore: "復元",
        swap: "交換",
        swap_hint: "次のパネルと交換",
    };
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Area {
    pub x: i32,
    pub y: i32,
    pub width: u16,
    pub height: u16,
}

impl Area {
    pub const fn new(x: i32, y: i32, width: u16, height: u16) -> Self {
        Self {
            x,
            y,
            width,
            height,
        }
    }
    pub fn contains(self, x: i32, y: i32) -> bool {
        x >= self.x
            && y >= self.y
            && x.abs_diff(self.x) < u32::from(self.width)
            && y.abs_diff(self.y) < u32::from(self.height)
    }
    fn slice(self, columns: bool, start: u16, size: u16) -> Self {
        if columns {
            Self {
                x: self.x.saturating_add(start.into()),
                width: size,
                ..self
            }
        } else {
            Self {
                y: self.y.saturating_add(start.into()),
                height: size,
                ..self
            }
        }
    }
}

/// 65536 分率の累積位置。丸め誤差を隣接する区間に累積させない。
pub const UNIT: u32 = 1 << 16;

pub fn ratio(prefix: u32, total: u32) -> Option<u32> {
    if total == 0 || prefix > total {
        return None;
    }
    Some(((u64::from(prefix) * u64::from(UNIT) + u64::from(total / 2)) / u64::from(total)) as u32)
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Line {
    count: u16,
    gap: u16,
    minimum: u16,
    free: u16,
}

impl Line {
    /// まず境界幅を確保し、最小寸法を等分配する。不足時は各領域に最低 1 単位を優先する。
    pub fn new(length: u16, count: u16, gap: u16, minimum: u16) -> Option<Self> {
        if count == 0 {
            return None;
        }
        let gap = if count > 1 {
            gap.min(length.saturating_sub(count) / (count - 1))
        } else {
            0
        };
        let room = length - gap * (count - 1);
        let minimum = minimum.min(room / count);
        Some(Self {
            count,
            gap,
            minimum,
            free: room - minimum * count,
        })
    }

    pub fn gap(self) -> u16 {
        self.gap
    }

    /// slot 番目の領域の終端。呼び出し側で累積比率の単調性を維持する。
    pub fn end(self, slot: u16, share: u32) -> Option<u16> {
        if slot >= self.count || share > UNIT {
            return None;
        }
        let flexible = crate::projection::project(self.free, share);
        Some(self.minimum * (slot + 1) + self.gap * slot + flexible)
    }

    /// 操作開始時の比率と累積移動量から新しい境界位置を求める。
    pub fn moved(self, share: u32, delta: i32) -> u32 {
        if self.free == 0 {
            return share.min(UNIT);
        }
        let n = delta.unsigned_abs().min(self.free.into());
        let step = ratio(n, self.free.into()).unwrap();
        if delta < 0 {
            share.saturating_sub(step)
        } else {
            share.saturating_add(step)
        }
        .min(UNIT)
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Pane {
    pub id: usize,
    pub slot: usize,
    pub area: Area,
    pub divider: Option<Area>,
}

/// 最小寸法を考慮した分割方向。両方が成立する場合と両方が不足する場合は長辺を優先する。
pub fn prefer_columns(width: u16, height: u16, columns: [u32; 2], rows: [u32; 2]) -> bool {
    let fits = |[w, h]: [u32; 2]| w <= u32::from(width) && h <= u32::from(height);
    if fits(columns) == fits(rows) {
        width >= height
    } else {
        fits(columns)
    }
}

/// 配分した長さ、直後の境界の厚さ、次の配置で使う重み。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Track {
    pub length: u16,
    pub gap: u16,
    pub weight: u16,
}

/// 重みと最小寸法の組を位置順に読み出す。全走査で同じ入力を返すこと。
/// 端数は累積位置で丸める。最小寸法の合計が利用可能長を超える場合は、
/// 各領域に 1 単位を優先した上で、最小寸法に比例して残りを配分する。
pub fn allocate(
    length: u16,
    count: u16,
    gap: u16,
    drag: Option<(u16, i32)>,
    read: impl Fn(u16) -> (u16, u16) + Copy,
) -> impl Iterator<Item = Track> {
    let gap = if count > 1 {
        gap.min(length.saturating_sub(count) / (count - 1))
    } else {
        0
    };
    let room = length - gap * count.saturating_sub(1);
    let mut total = 0;
    let mut required = 0;
    for i in 0..count {
        let (w, m) = read(i);
        total += u32::from(w);
        required += u32::from(m);
    }
    let short = required > u32::from(room);
    let mut free = room;
    let pinned = |w: u16, m: u16, free: u16, total: u32| {
        u64::from(w) * u64::from(free) < u64::from(m) * u64::from(total)
    };
    let equal = total == 0;
    if short {
        free -= count * u16::from(room >= count);
        total = required;
    } else {
        if equal {
            total = u32::from(count);
        }
        // 固定した領域を除いた重みの総和は単調に減少する。
        loop {
            let (mut remaining, mut sum) = (room, 0);
            for i in 0..count {
                let (w, m) = read(i);
                let w = if equal { 1 } else { w };
                if pinned(w, m, free, total) {
                    remaining -= m;
                } else {
                    sum += u32::from(w);
                }
            }
            if (remaining, sum) == (free, total) {
                break;
            }
            (free, total) = (remaining, sum);
        }
    }
    let project = move |weight: u32| crate::projection::weighted_end(free, weight, total.max(1));
    let widths = move || {
        let mut prefix = 0u32;
        let mut previous = 0;
        (0..count).map(move |i| {
            let (w, m) = read(i);
            let effective = if equal { 1 } else { w };
            let fixed = !short && pinned(effective, m, free, total);
            let size = if fixed {
                m
            } else {
                prefix += u32::from(if short { m } else { effective });
                let end = project(prefix);
                let size = end - previous;
                previous = end;
                size + u16::from(short && room >= count)
            };
            (size, m, w, fixed)
        })
    };
    let (slot, delta) = match drag {
        Some((index, delta)) if !short && index < count.saturating_sub(1) && delta != 0 => {
            let mut it = widths().skip(usize::from(index));
            let (a, ma, ..) = it.next().unwrap();
            let (b, mb, ..) = it.next().unwrap();
            (
                index,
                delta.clamp(i32::from(ma) - i32::from(a), i32::from(b) - i32::from(mb)),
            )
        }
        _ => (0, 0),
    };
    let scale = u16::MAX / room.max(1);
    widths()
        .enumerate()
        .map(move |(i, (mut length, _, mut weight, fixed))| {
            if delta != 0 {
                let first = i == usize::from(slot);
                let second = i == usize::from(slot) + 1;
                if first {
                    length = (i32::from(length) + delta) as u16;
                }
                if second {
                    length = (i32::from(length) - delta) as u16;
                }
                // 無関係な領域が最小寸法で固定されていても、その指定比を維持する。
                weight = if fixed && !first && !second {
                    crate::rounded_ratio(weight.into(), (free * scale).into(), total.max(1)) as u16
                } else {
                    length * scale
                };
            }
            Track {
                length,
                gap: if i + 1 < usize::from(count) { gap } else { 0 },
                weight,
            }
        })
}

/// id は内容を、slot は配置位置を示す。交換しても内容の id は変化しない。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Split<const N: usize> {
    weights: [[u16; N]; 2],
    order: [usize; N],
    maximized: Option<usize>,
    pub direction: Direction,
    pub gap: u16,
    pub minimum: u16,
    /// 内容の id ごとに指定する最小幅と最小高さ。共通の minimum を下限とする。
    pub minima: [[u16; 2]; N],
}

impl<const N: usize> Default for Split<N> {
    fn default() -> Self {
        Self::weighted([1; N]).expect("a split requires 1..=65535 panes")
    }
}

impl<const N: usize> Split<N> {
    /// 左右、上下に同じ初期比率を設定する。以降の境界操作は方向ごとに保持する。
    pub fn weighted(weights: [u16; N]) -> Option<Self> {
        Self::by_axis(weights, weights)
    }

    pub fn by_axis(columns: [u16; N], rows: [u16; N]) -> Option<Self> {
        if N == 0 || N > u16::MAX as usize || columns.contains(&0) || rows.contains(&0) {
            return None;
        }
        Some(Self {
            weights: [columns, rows],
            minima: [[0; 2]; N],
            order: core::array::from_fn(|i| i),
            maximized: None,
            direction: Direction::Auto,
            gap: 6,
            minimum: 24,
        })
    }

    /// 指定した配置に必要な最小幅と最小高さ。子分割の所要寸法を親へ伝える際に使う。
    pub fn required(&self, columns: bool) -> [u32; 2] {
        let axis = usize::from(!columns);
        let mut size = [0u32; 2];
        size[axis] = self.gap as u32 * (N as u32 - 1);
        for m in &self.minima {
            size[axis] = size[axis].saturating_add(u32::from(m[axis].max(self.minimum)));
            size[1 - axis] = size[1 - axis].max(u32::from(m[1 - axis].max(self.minimum)));
        }
        size
    }

    pub fn columns(&self, parent: Area) -> bool {
        match self.direction {
            Direction::Auto => prefer_columns(
                parent.width,
                parent.height,
                self.required(true),
                self.required(false),
            ),
            Direction::Columns => true,
            Direction::Rows => false,
        }
    }

    fn tracks(
        &self,
        parent: Area,
        columns: bool,
        drag: Option<(u16, i32)>,
    ) -> impl Iterator<Item = Track> + '_ {
        let axis = usize::from(!columns);
        let extent = if columns { parent.width } else { parent.height };
        allocate(extent, N as u16, self.gap, drag, move |i| {
            let slot = usize::from(i);
            (
                self.weights[axis][slot],
                self.minima[self.order[slot]][axis].max(self.minimum),
            )
        })
    }

    pub fn maximized(&self) -> Option<usize> {
        self.maximized
    }

    pub fn maximize(mut self, id: Option<usize>) -> Self {
        if id.is_none_or(|i| i < N) {
            self.maximized = id;
        }
        self
    }

    pub fn swap(mut self, a: usize, b: usize) -> Self {
        if a < N && b < N {
            self.order.swap(a, b);
        }
        self
    }

    /// 同じ親の表示領域にドロップした場合だけ、その内容を交換する。
    pub fn drop_at(self, parent: Area, slot: usize, x: i32, y: i32) -> Self {
        if self.maximized.is_some() || !parent.contains(x, y) {
            return self;
        }
        let dest = self.panes(parent).find(|p| p.area.contains(x, y));
        match dest {
            Some(p) => self.swap(slot, p.slot),
            None => self,
        }
    }

    /// 見出しをフォーカスしたときの操作。方向は現在の画面配置に従う。
    pub fn move_panel(self, slot: usize, delta: i32) -> Self {
        if self.maximized.is_some() || slot >= N {
            return self;
        }
        self.swap(slot, slot.saturating_add_signed(delta as isize).min(N - 1))
    }

    /// delta は操作開始からの移動量。隣接する 2 領域以外の境界は固定する。
    pub fn resize(mut self, parent: Area, slot: usize, delta: i32) -> Self {
        if self.maximized.is_none() && slot < N - 1 && delta != 0 {
            let columns = self.columns(parent);
            let mut weights = [0; N];
            for (i, t) in self
                .tracks(parent, columns, Some((slot as u16, delta)))
                .enumerate()
            {
                weights[i] = t.weight;
            }
            self.weights[usize::from(!columns)] = weights;
        }
        self
    }

    pub fn panes(&self, parent: Area) -> impl Iterator<Item = Pane> + '_ {
        let columns = self.columns(parent);
        let mut start = 0;
        self.order
            .iter()
            .zip(self.tracks(parent, columns, None))
            .enumerate()
            .filter_map(move |(slot, (&id, track))| {
                if let Some(only) = self.maximized {
                    return (only == id).then_some(Pane {
                        id,
                        slot,
                        area: parent,
                        divider: None,
                    });
                }
                let end = start + track.length;
                let area = parent.slice(columns, start, track.length);
                let divider = (track.gap > 0).then(|| parent.slice(columns, end, track.gap));
                start = end + track.gap;
                Some(Pane {
                    id,
                    slot,
                    area,
                    divider,
                })
            })
    }
}
