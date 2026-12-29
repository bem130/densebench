use densebench_core::damage::Run;

/// 幅 12 のすべての変更パターンで、確定区間の順序と結合条件を検査する。
#[test]
fn every_changed_column_is_covered_once_in_order() {
    for mask in 1..1u16 << 12 {
        let cols: Vec<u16> = (0..12).filter(|x| mask & (1 << x) != 0).collect();
        for gap in [0, 1, 2, 5, 10, u16::MAX] {
            let mut pending = Run::new(cols[0]);
            let mut windows = vec![];
            for &x in &cols[1..] {
                let (ready, next) = pending.include(x, gap);
                windows.extend(ready.map(Run::bounds));
                pending = next;
            }
            windows.push(pending.bounds());
            let reference: Vec<_> = cols
                .chunk_by(|a, b| b - a - 1 <= gap)
                .map(|group| (group[0], *group.last().unwrap()))
                .collect();
            assert_eq!(windows, reference);
        }
    }
}

/// 包含区間の両端、逆順、重複、最大間隔を検査する。
#[test]
fn boundaries_and_reverse_input() {
    let last = Run::new(u16::MAX);
    let first = Run::new(0);
    assert_eq!(last.include(0, u16::MAX - 2), (Some(last), first));
    assert_eq!(first.include(u16::MAX, 0), (Some(first), last));
    assert_eq!(last.include(0, u16::MAX - 1).1.bounds(), (0, u16::MAX));
    assert_eq!(first.include(u16::MAX, u16::MAX).1.bounds(), (0, u16::MAX));
    assert_eq!(last.include(u16::MAX, 0), (None, last));
}
