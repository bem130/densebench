//! 自由に配分できる長さに対する累積比率の投影。
#[cfg(not(verus_keep_ghost))]
use verus_builtin_macros::verus;
#[cfg(verus_keep_ghost)]
use vstd::arithmetic::div_mod::{lemma_div_is_ordered, lemma_fundamental_div_mod_converse};
#[cfg(verus_keep_ghost)]
use vstd::prelude::*;

verus! {
pub open spec fn weighted(length: u16, prefix: u32, total: u32) -> int {
    (length as int * prefix as int + total as int / 2) / total as int
}

pub proof fn weights_ordered(length: u16, left: u32, right: u32, total: u32)
    requires 0 < total, left <= right <= total,
    ensures weighted(length, left, total) <= weighted(length, right, total),
{
    assert(length as int * left as int <= length as int * right as int) by(nonlinear_arith)
        requires left <= right;
    lemma_div_is_ordered(length as int * left as int + total as int / 2,
        length as int * right as int + total as int / 2, total as int);
}

/// 重みの累積値を直接投影する。固定小数点への中間丸めを行わない。
#[inline]
pub fn weighted_end(length: u16, prefix: u32, total: u32) -> (end: u16)
    requires 0 < total, prefix <= total,
    ensures
        end as int == weighted(length, prefix, total),
        end <= length,
        prefix == 0 ==> end == 0,
        prefix == total ==> end == length,
{
    proof {
        let t = total as int;
        lemma_fundamental_div_mod_converse(t / 2, t, 0, t / 2);
        lemma_fundamental_div_mod_converse(length as int * t + t / 2, t, length as int, t / 2);
        weights_ordered(length, 0, prefix, total);
        weights_ordered(length, prefix, total, total);
    }
    if total <= 65535 {
        assert(length as int * prefix as int <= 65535 * 65535) by(nonlinear_arith)
            requires prefix <= 65535;
        ((length as u32 * prefix + total / 2) / total) as u16
    } else {
        assert(length as int * prefix as int <= 65535 * 4294967295) by(nonlinear_arith);
        ((length as u64 * prefix as u64 + (total / 2) as u64) / total as u64) as u16
    }
}

pub open spec fn projected(length: u16, share: u32) -> int {
    (length as int * share as int + 32768) / 65536
}

/// 左端と右端は厳密に一致し、中間の位置は親領域に収まる。
#[inline]
pub fn project(length: u16, share: u32) -> (offset: u16)
    requires share <= 65536,
    ensures
        offset as int == projected(length, share),
        offset <= length,
        share == 0 ==> offset == 0,
        share == 65536 ==> offset == length,
{
    assert(length as int * share as int <= length as int * 65536) by (nonlinear_arith)
        requires share <= 65536;
    ((length as u32 * share + 32768) / 65536) as u16
}

/// 隣接する境界の丸めによって順序が逆転しないことを示す。
pub proof fn ordered(length: u16, left: u32, right: u32)
    requires left <= right <= 65536,
    ensures projected(length, left) <= projected(length, right),
{
    assert(length as int * left as int <= length as int * right as int) by (nonlinear_arith)
        requires left <= right;
}
}
