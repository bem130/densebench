//! 6 機種、17 信号を想定した入力負荷。取得値はすべて模擬値である。
use densebench_embedded::chart::{Axis, Envelope, RollingProjection, Window};

pub const NAMES: [&str; 17] = [
    "TSD20 距離",
    "MB1240 距離",
    "DPS310 気圧",
    "DPS310 温度",
    "AS5600 角度",
    "MPU ax",
    "MPU ay",
    "MPU az",
    "MPU gx",
    "MPU gy",
    "MPU gz",
    "ICM ax",
    "ICM ay",
    "ICM az",
    "ICM gx",
    "ICM gy",
    "ICM gz",
];
pub const RATES: [u16; 17] = [
    200, 10, 8, 8, 1000, 1000, 1000, 1000, 1000, 1000, 1000, 800, 800, 800, 800, 800, 800,
];
pub const DEFAULT: [usize; 3] = [0, 1, 2];
pub const FAST: [usize; 3] = [5, 6, 7];
pub const WIDTH: usize = 540;

pub fn unit(id: usize) -> &'static str {
    match id {
        0 | 1 => "mm",
        2 => "hPa",
        3 => "C",
        4 => "deg",
        _ => "LSB",
    }
}
pub fn decimals(id: usize) -> u8 {
    match id {
        2 | 3 => 2,
        4 => 1,
        _ => 0,
    }
}
pub fn axis(id: usize) -> Axis {
    let (lo, hi) = match id {
        0 | 1 => (3200, 3800),
        2 => (101260, 101300),
        3 => (1900, 2500),
        4 => (0, 3600),
        7 | 13 => (15000, 17000),
        _ => (-1000, 1000),
    };
    Axis::new(lo, hi).unwrap()
}

// 整数の放物線を交互に接続した周期信号。測定値や実機の取得レートを表さない。
fn wave(t: u32, half: u32, amplitude: i32) -> i32 {
    let x = (t % half) as i32;
    let h = half as i32;
    let n = x * (h - x) * (amplitude * 4) / (h * h);
    if (t / half) & 1 == 0 { n } else { -n }
}

pub fn sample(id: usize, ms: u32) -> Option<i32> {
    match id {
        0 if (1260..1310).contains(&(ms % 5000)) => None,
        0 | 1 => {
            let altitude = 3500 + wave(ms, 780, 158) + wave(ms.wrapping_add(56), 291, 48);
            Some(if id == 0 {
                altitude + wave(ms, 17, 14)
            } else {
                (altitude + 5) / 10 * 10
            })
        }
        2 => Some(101280 + wave(ms, 1350, 14) + wave(ms, 157, 2)),
        3 => Some(2150 + wave(ms, 1200, 80)),
        4 => Some(850 + wave(ms, 420, 270)),
        _ => {
            let k = (id - 5) % 6;
            let t = ms.wrapping_add(id as u32 * 47);
            let base = if k == 2 { 16000 } else { 0 };
            Some(base + wave(t, 312 + k as u32 * 83, 582) + wave(t, 48, 72) + wave(t, 9, 25))
        }
    }
}

// 時刻の単位を 1/(30 × 周波数) 秒とする。端数のある 1/30 秒も整数で表せる。
const TICKS: u32 = 60;

fn at(id: usize, index: u64) -> Option<i32> {
    let period_us = 1_000_000 / u32::from(RATES[id]);
    sample(id, (index * u64::from(period_us) / 1_000) as u32)
}

pub(super) fn update_latest(end: u64, latest: &mut [Option<i32>; 17]) {
    for (id, rate) in RATES.into_iter().enumerate() {
        let last = (end * u64::from(rate)).div_ceil(30) - 1;
        latest[id] = at(id, last);
    }
}

pub(super) fn collect<const W: usize>(id: usize, tick: u64, ticks: u32, data: &mut Envelope<W>) {
    let rate = u32::from(RATES[id]);
    let start = tick * u64::from(rate);
    let first = start.div_ceil(30);
    let period_us = 1_000_000 / rate;
    let start_us = first * u64::from(period_us);
    let start_ms = (start_us / 1000) as u32;
    let mut us = (start_us % 1000) as u32;
    let mut offset = (first * 30 - start) as u32;
    let window = Window::new(0, rate * ticks).unwrap();
    while offset < rate * ticks {
        data.record(
            window,
            offset.into(),
            sample(id, start_ms.wrapping_add(us / 1000)),
        );
        offset += 30;
        us += period_us;
    }
}

#[allow(dead_code)]
pub fn fill<const W: usize>(id: usize, tick: u32, data: &mut Envelope<W>) {
    data.clear();
    collect(id, tick.into(), TICKS, data);
}

pub type Scope = Traces<WIDTH, 9, 96>;

/// 集計側から描画側へ渡す 1/30 秒分の差分。表示座標への投影は描画側で行う。
pub struct Update<const STEP: usize> {
    tick: u32,
    ids: [usize; 3],
    latest: [Option<i32>; 17],
    tails: [Envelope<STEP>; 3],
}

impl<const STEP: usize> Update<STEP> {
    pub const fn new() -> Self {
        Self {
            tick: 0,
            ids: DEFAULT,
            latest: [None; 17],
            tails: [const { Envelope::new() }; 3],
        }
    }

    pub fn collect(&mut self, ids: [usize; 3], tick: u32) {
        let end = u64::from(tick) + u64::from(TICKS);
        for (id, tail) in ids.into_iter().zip(&mut self.tails) {
            tail.clear();
            collect(id, end - 1, 1, tail);
        }
        update_latest(end, &mut self.latest);
        self.ids = ids;
        self.tick = tick;
    }
}

pub struct Traces<const W: usize, const STEP: usize, const SPAN: u16> {
    pub ids: [usize; 3],
    pub data: [RollingProjection<STEP, 60>; 3],
    pub latest: [Option<i32>; 17],
    tick: Option<u32>,
}

impl<const W: usize, const STEP: usize, const SPAN: u16> Traces<W, STEP, SPAN> {
    #[inline(never)]
    pub const fn new() -> Self {
        const { assert!(STEP * TICKS as usize == W && SPAN >= 96 && W >= 540) };
        Self {
            ids: DEFAULT,
            data: [const { RollingProjection::empty(Axis::new(0, 1).unwrap(), SPAN) }; 3],
            latest: [None; 17],
            tick: None,
        }
    }

    /// tick は 1/30 秒単位の表示開始時刻。連続更新時は右端の STEP 列だけを集約する。
    pub fn update(&mut self, ids: [usize; 3], tick: u32) {
        let end = u64::from(tick) + u64::from(TICKS);
        if self.ids == ids && self.tick.and_then(|t| t.checked_add(1)) == Some(tick) {
            for (id, view) in ids.into_iter().zip(&mut self.data) {
                let mut tail = Envelope::<STEP>::new();
                collect(id, end - 1, 1, &mut tail);
                view.advance(&tail);
            }
        } else {
            self.rebuild(ids, tick);
        }
        update_latest(end, &mut self.latest);
        self.tick = Some(tick);
        self.ids = ids;
    }

    /// 連続した更新は同一フレームの先頭で 1 回だけ反映する。
    /// 信号の切り替えや模擬時刻の巻き戻しでは履歴を再生成する。
    pub fn apply(&mut self, update: &Update<STEP>) {
        if self.ids == update.ids && self.tick.and_then(|t| t.checked_add(1)) == Some(update.tick) {
            for (view, tail) in self.data.iter_mut().zip(&update.tails) {
                view.advance(tail);
            }
        } else {
            self.rebuild(update.ids, update.tick);
        }
        self.latest = update.latest;
        self.ids = update.ids;
        self.tick = Some(update.tick);
    }

    #[inline(never)]
    fn rebuild(&mut self, ids: [usize; 3], tick: u32) {
        for (id, view) in ids.into_iter().zip(&mut self.data) {
            view.reset(axis(id), SPAN);
            for t in 0..TICKS {
                let mut tail = Envelope::<STEP>::new();
                collect(id, u64::from(tick) + u64::from(t), 1, &mut tail);
                view.advance(&tail);
            }
        }
    }
}
