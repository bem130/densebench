//! 模擬計測画面の状態と列ごとの投影。GPIO、SPI、画素形式には依存しない。
use super::signals;
use densebench_embedded::chart::{Envelope, Segment};

pub(super) const TICKS: usize = 60;
pub(super) const SPAN: u16 = 50;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Group {
    DistancePressure,
    Acceleration,
}

impl Group {
    pub(super) fn ids(self) -> [usize; 3] {
        match self {
            Self::DistancePressure => signals::DEFAULT,
            Self::Acceleration => signals::FAST,
        }
    }
}

#[derive(Clone, Copy)]
pub enum Action {
    SwitchSignals,
    TogglePause,
    ToggleTheme,
    Tick,
}

/// 表示の正本。模擬入力は時刻と信号番号から再現できる。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Model {
    pub(super) tick: u32,
    pub(super) group: Group,
    pub(super) paused: bool,
    pub(super) light: bool,
}

impl Model {
    pub fn new(group: Group) -> Self {
        Self {
            tick: TICKS as u32,
            group,
            paused: false,
            light: false,
        }
    }

    /// 1 回の Tick は 1/30 秒分である。停止中も表示の切り替えを受け付ける。
    #[must_use]
    pub fn update(self, action: Action) -> Self {
        match action {
            Action::SwitchSignals => Self {
                group: match self.group {
                    Group::DistancePressure => Group::Acceleration,
                    Group::Acceleration => Group::DistancePressure,
                },
                ..self
            },
            Action::TogglePause => Self {
                paused: !self.paused,
                ..self
            },
            Action::ToggleTheme => Self {
                light: !self.light,
                ..self
            },
            Action::Tick if self.paused => self,
            Action::Tick => Self {
                tick: self.tick.checked_add(1).unwrap_or(TICKS as u32),
                ..self
            },
        }
    }

    /// 同じ表示履歴を再利用できる条件。描画範囲の計算でも使用する。
    pub(super) fn consecutive(self, next: Self) -> bool {
        self.group == next.group && matches!(next.tick.checked_sub(self.tick), Some(0 | 1))
    }
}

/// 表示のための派生値。1/30 秒ごとに STEP 列分の極値を置換する。
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Scene<const STEP: usize> {
    pub(super) model: Model,
    pub(super) blocks: [[[Segment; STEP]; TICKS]; 3],
    pub(super) latest: [Option<i32>; 17],
}

impl<const STEP: usize> Scene<STEP> {
    pub fn model(&self) -> Model {
        self.model
    }

    /// 時刻が連続する場合に限り前回分を再利用する。None からの再構成と等価である。
    pub fn project(model: Model, previous: Option<&Self>) -> Self {
        let (mut scene, from) = match previous.filter(|old| old.model.consecutive(model)) {
            Some(old) => (
                Self {
                    model,
                    ..old.clone()
                },
                old.model.tick,
            ),
            None => (
                Self {
                    model,
                    blocks: [[[Segment::default(); STEP]; TICKS]; 3],
                    latest: [None; 17],
                },
                model.tick - TICKS as u32,
            ),
        };
        for tick in from..model.tick {
            let index = tick as usize % TICKS;
            for (id, blocks) in model.group.ids().into_iter().zip(&mut scene.blocks) {
                let mut data = Envelope::<STEP>::new();
                signals::collect(id, u64::from(tick), 1, &mut data);
                for (out, col) in blocks[index].iter_mut().zip(data.columns()) {
                    *out = Segment::project(col, signals::axis(id), SPAN);
                }
            }
        }
        if from != model.tick {
            signals::update_latest(u64::from(model.tick), &mut scene.latest);
        }
        scene
    }
}
