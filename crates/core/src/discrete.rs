//! 単位刻みの整数の選択と論理表示。描画環境には依存しない。

#[cfg(not(verus_keep_ghost))]
use verus_builtin_macros::verus;
#[cfg(verus_keep_ghost)]
use vstd::prelude::*;

verus! {
/// 両端を含む整数区間と、その中の確定値。
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct Slider {
    min: i32,
    max: i32,
    value: i32,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Action {
    Decrease,
    Set(i32),
    Increase,
}

/// rank は最小値からの段数。画面上の座標は目盛りと領域寸法から求める。
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct View {
    pub value: i32,
    pub rank: u32,
    pub decrease: bool,
    pub increase: bool,
}

/// None は前回の表示の保持を表す。
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct Patch {
    pub value: Option<i32>,
    pub rank: Option<u32>,
    pub decrease: Option<bool>,
    pub increase: Option<bool>,
}

impl Slider {
    pub closed spec fn lower(self) -> i32 { self.min }
    pub closed spec fn upper(self) -> i32 { self.max }
    pub closed spec fn current(self) -> i32 { self.value }
    pub closed spec fn valid(self) -> bool {
        self.min <= self.value <= self.max
    }

    /// 区間の逆転または初期値の範囲外を拒否する。単一値の区間も有効である。
    pub fn new(min: i32, max: i32, value: i32) -> (result: Option<Self>)
        ensures
            result.is_some() <==> min <= value <= max,
            result.is_some() ==> result.unwrap().valid(),
            result.is_some() ==> (result.unwrap().lower() == min && result.unwrap().upper() == max && result.unwrap().current() == value),
    {
        if min <= value && value <= max { Some(Self { min, max, value }) } else { None }
    }

    pub fn min(self) -> (v: i32) ensures v == self.lower() { self.min }
    pub fn max(self) -> (v: i32) ensures v == self.upper() { self.max }
    pub fn value(self) -> (v: i32) ensures v == self.current() { self.value }

    pub closed spec fn next(self, action: Action) -> Self {
        let v = match action {
            Action::Set(n) => if self.min <= n <= self.max { n } else { self.value },
            Action::Decrease => if self.min < self.value { (self.value - 1) as i32 } else { self.value },
            Action::Increase => if self.value < self.max { (self.value + 1) as i32 } else { self.value },
        };
        Self { value: v, ..self }
    }

    /// 範囲外の指定と、端点から外側への移動は確定値を維持する。
    pub fn update(self, action: Action) -> (s: Self)
        requires self.valid(),
        ensures
            s == self.next(action), s.valid(),
            s.lower() == self.lower(), s.upper() == self.upper(),
            forall|n: i32| action == Action::Set(n) && self.lower() <= n <= self.upper() ==> s.current() == n,
    {
        let value = match action {
            Action::Set(n) => if self.min <= n && n <= self.max { n } else { self.value },
            Action::Decrease => if self.min < self.value { self.value - 1 } else { self.value },
            Action::Increase => if self.value < self.max { self.value + 1 } else { self.value },
        };
        Self { value, ..self }
    }

    /// エンコーダーの符号付き移動量を一括適用し、端点で停止する。
    pub fn advance(self, delta: i32) -> (s: Self)
        requires self.valid(),
        ensures
            s.valid(), s.lower() == self.lower(), s.upper() == self.upper(),
            s.current() as int == if self.current() + delta < self.lower() { self.lower() as int }
                else if self.current() + delta > self.upper() { self.upper() as int }
                else { self.current() + delta },
            delta == 1 ==> s == self.next(Action::Increase),
            delta == -1 ==> s == self.next(Action::Decrease),
    {
        let n = self.value as i64 + delta as i64;
        let value = if n < self.min as i64 { self.min }
            else if n > self.max as i64 { self.max }
            else { n as i32 };
        self.update(Action::Set(value))
    }

    pub closed spec fn display(self) -> View {
        View {
            value: self.value,
            rank: (self.value - self.min) as u32,
            decrease: self.min < self.value,
            increase: self.value < self.max,
        }
    }

    pub fn view(self) -> (result: View)
        requires self.valid(),
        ensures result == self.display(), result.rank as int == self.current() - self.lower(),
    {
        View {
            value: self.value,
            rank: (self.value as i64 - self.min as i64) as u32,
            decrease: self.min < self.value,
            increase: self.value < self.max,
        }
    }

    /// 確定状態と、直前の論理表示に適用する差分を同時に返す。
    pub fn transition(self, action: Action) -> (out: (Self, Patch))
        requires self.valid(),
        ensures
            out.0 == self.next(action), out.0.valid(),
            out.1.applied(self.display()) == out.0.display(),
    {
        let next = self.update(action);
        (next, self.view().diff(next.view()))
    }

    /// 方向を固定し、同じ操作を n 回実行した結果。
    spec fn repeated(self, action: Action, n: nat) -> Self
        decreases n,
    {
        if n == 0 { self } else { self.next(action).repeated(action, (n-1) as nat) }
    }

    /// 任意の有効な目標値に、差の絶対値と同じ回数の増減操作で到達する。
    proof fn reach(self, target: i32)
        requires self.valid(), self.min <= target <= self.max,
        ensures
            self.next(Action::Set(target)).value == target,
            self.value <= target ==>
                self.repeated(Action::Increase, (target-self.value) as nat).value == target,
            target <= self.value ==>
                self.repeated(Action::Decrease, (self.value-target) as nat).value == target,
        decreases if self.value < target { target-self.value } else { self.value-target },
    {
        if self.value < target {
            self.next(Action::Increase).reach(target);
        } else if target < self.value {
            self.next(Action::Decrease).reach(target);
        }
    }
}

impl View {
    /// 任意の直前の表示から、変更のある項目だけを求める。
    pub fn diff(self, next: View) -> (p: Patch)
        ensures
            p.applied(self) == next,
            p.value.is_some() <==> self.value != next.value,
            p.rank.is_some() <==> self.rank != next.rank,
            p.decrease.is_some() <==> self.decrease != next.decrease,
            p.increase.is_some() <==> self.increase != next.increase,
    {
        Patch {
            value: if self.value == next.value { None } else { Some(next.value) },
            rank: if self.rank == next.rank { None } else { Some(next.rank) },
            decrease: if self.decrease == next.decrease { None } else { Some(next.decrease) },
            increase: if self.increase == next.increase { None } else { Some(next.increase) },
        }
    }
}

impl Patch {
    pub open spec fn applied(self, old: View) -> View {
        View {
            value: match self.value { Some(x) => x, None => old.value },
            rank: match self.rank { Some(x) => x, None => old.rank },
            decrease: match self.decrease { Some(x) => x, None => old.decrease },
            increase: match self.increase { Some(x) => x, None => old.increase },
        }
    }

    pub fn apply(self, old: View) -> (v: View)
        ensures v == self.applied(old),
    {
        View {
            value: match self.value { Some(x) => x, None => old.value },
            rank: match self.rank { Some(x) => x, None => old.rank },
            decrease: match self.decrease { Some(x) => x, None => old.decrease },
            increase: match self.increase { Some(x) => x, None => old.increase },
        }
    }
}
} // verus!
