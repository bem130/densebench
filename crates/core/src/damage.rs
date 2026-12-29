//! 変更列を水平区間に集約する。描画方式と画素形式には依存しない。
//!
//! ```
//! use densebench_core::damage::Run;
//! let (done, pending) = Run::new(2).include(5, 2);
//! assert_eq!(done, None);
//! let (done, pending) = pending.include(23, 2);
//! assert_eq!(done.unwrap().bounds(), (2, 5));
//! assert_eq!(pending.bounds(), (23, 23));
//! ```
#[cfg(not(verus_keep_ghost))]
use verus_builtin_macros::verus;
#[cfg(verus_keep_ghost)]
use vstd::prelude::*;

verus! {
/// 両端を含む空でない列区間。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Run {
    first: u16,
    last: u16,
}

impl Run {
    pub closed spec fn contains(self, x: u16) -> bool {
        self.first <= x <= self.last
    }

    pub closed spec fn step(self, x: u16, gap: u16) -> (Option<Self>, Self) {
        if self.last as int + gap as int + 1 < x as int
            || x as int + gap as int + 1 < self.first as int {
            (Some(self), Self { first: x, last: x })
        } else {
            (None, Self {
                first: if x < self.first { x } else { self.first },
                last: if x > self.last { x } else { self.last },
            })
        }
    }

    /// 最初の変更列から集約を開始する。
    #[inline]
    pub fn new(x: u16) -> (run: Self)
        ensures run.contains(x),
    {
        Self { first: x, last: x }
    }

    /// 先頭列と末尾列を返す。
    #[inline]
    pub fn bounds(self) -> (pair: (u16, u16))
        ensures forall|x: u16| self.contains(x) <==> pair.0 <= x <= pair.1,
    {
        (self.first, self.last)
    }

    /// 変更列を 1 列追加し、確定した区間と次の集約対象を返す。
    /// 間にある未変更列が `gap` 列以下なら結合し、確定区間を `None` とする。
    /// 列番号順に入力すれば確定区間は重複しない。最後の集約対象も出力に含める。
    /// 時間と追加領域は 1 列あたり O(1) である。
    #[must_use]
    #[inline]
    pub fn include(self, x: u16, gap: u16) -> (out: (Option<Self>, Self))
        ensures
            out == self.step(x, gap),
            out.1.contains(x),
            forall|i: u16| #[trigger] self.contains(i) ==> out.1.contains(i)
                || (out.0.is_some() && out.0.unwrap().contains(i)),
    {
        if (x > self.last && x - self.last - 1 > gap)
            || (x < self.first && self.first - x - 1 > gap) {
            (Some(self), Self { first: x, last: x })
        } else {
            (None, Self {
                first: if x < self.first { x } else { self.first },
                last: if x > self.last { x } else { self.last },
            })
        }
    }
}

// 確定区間と最後の集約区間をすべて転送した場合に、列 i が書き換わる条件。
spec fn written(run: Run, xs: Seq<u16>, gap: u16, i: u16) -> bool
    decreases xs.len(),
{
    if xs.len() == 0 {
        run.contains(i)
    } else {
        let (done, next) = run.step(xs[0], gap);
        (done.is_some() && done.unwrap().contains(i)) || written(next, xs.drop_first(), gap, i)
    }
}

proof fn covers_changes(run: Run, xs: Seq<u16>, gap: u16, i: u16)
    requires run.contains(i) || xs.contains(i),
    ensures written(run, xs, gap, i),
    decreases xs.len(),
{
    if xs.len() > 0 {
        let (done, next) = run.step(xs[0], gap);
        if !(done.is_some() && done.unwrap().contains(i)) {
            assert(xs == seq![xs[0]] + xs.drop_first());
            if xs.contains(i) && xs[0] != i {
                let j = choose|j: int| 0 <= j < xs.len() && xs[j] == i;
                assert(xs.drop_first()[j-1] == i);
            }
            covers_changes(next, xs.drop_first(), gap, i);
        }
    }
}

// 任意の 1 列について、変化した列をすべて入力したとき、集約結果に従う
// 上書きと全面更新が同じ値になる。T は画素 1 個でも縦 1 列分の値でもよい。
proof fn patch_equivalence<T>(old: T, new: T, run: Run, xs: Seq<u16>, gap: u16, i: u16)
    requires old != new ==> run.contains(i) || xs.contains(i),
    ensures (if written(run, xs, gap, i) { new } else { old }) == new,
{
    if old != new {
        covers_changes(run, xs, gap, i);
    }
}
}
