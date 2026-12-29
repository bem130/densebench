use densebench_core::chart::{
    Axis, Column, Envelope, Projection, RollingProjection, Segment, Window,
};

#[test]
fn rolling_reset_replaces_scale_and_discards_old_blocks() {
    let mut view = RollingProjection::<3, 4>::empty(Axis::new(10, 20).unwrap(), 120);
    let mut data = Envelope::<3>::new();
    data.push(0, Some(15));
    data.push(2, None);
    for _ in 0..7 {
        view.advance(&data);
    }
    assert_eq!(view.overlapping(0, 120).count(), 4);
    let axis = Axis::new(-20, 20).unwrap();
    view.reset(axis, 80);
    assert_eq!(view.axis(), axis);
    assert_eq!(view.span(), 80);
    assert!(view.segments().all(|s| s == Segment::default()));
    assert_eq!(view.overlapping(0, u16::MAX).count(), 0);
    view.advance(&data);
    let mut fresh = RollingProjection::<3, 4>::empty(axis, 80);
    fresh.advance(&data);
    assert!(view.segments().eq(fresh.segments()));
    assert!(view.overlapping(10, 20).eq(fresh.overlapping(10, 20)));
}

#[test]
fn half_open_window_and_wide_products() {
    assert!(Window::new(0, 0).is_none());
    assert!(Window::new(u64::MAX, 1).is_none());
    for span in [1, 2, 3, 17, 1_000_000, u32::MAX] {
        let start = u64::MAX - span as u64;
        let w = Window::new(start, span).unwrap();
        assert_eq!(w.start(), start);
        assert_eq!(w.end(), u64::MAX);
        for width in [1, 2, 3, 37, 540, u16::MAX] {
            assert_eq!(w.column(start - 1, width), None);
            assert_eq!(w.column(w.end(), width), None);
            assert_eq!(w.column(start, 0), None);
            for i in [0, span / 3, span / 2, span - 1] {
                let expected = (i as u64 * width as u64 / span as u64) as u16;
                assert_eq!(w.column(start + i as u64, width), Some(expected));
            }
        }
    }
}

#[test]
fn sliding_columns_match_linear_history() {
    let mut env = Envelope::<7>::new();
    let mut expected = [Column::EMPTY; 7];
    for i in 0..400 {
        let shift = [1, 2, 0, 3, 1, 7, 8, usize::MAX][i % 8];
        env.advance(shift);
        let n = shift.min(expected.len());
        expected.rotate_left(n);
        expected[7 - n..].fill(Column::EMPTY);
        assert!(!env.push(7, Some(42)));
        for (j, c) in expected.iter_mut().enumerate() {
            let value = ((i + j) % 5 != 0).then_some(i as i32 - j as i32);
            assert!(env.push(j as u16, value));
            c.push(value);
        }
        assert!(env.columns().eq(expected));
    }
    env.clear();
    assert_eq!(env.bounds(), None);
    env.push(6, None);
    assert_eq!(env.bounds(), None);
    env.push(6, Some(i32::MAX));
    assert_eq!(env.bounds().unwrap().limits(), (i32::MAX - 1, i32::MAX));
    env.push(6, Some(i32::MIN));
    assert_eq!(env.bounds().unwrap().limits(), (i32::MIN, i32::MAX));
    assert!(env.columns().last().unwrap().missing());
    env.clear();
    env.push(0, Some(i32::MIN));
    assert_eq!(env.bounds().unwrap().limits(), (i32::MIN, i32::MIN + 1));
}

#[test]
fn range_and_missing_flags_are_independent() {
    assert!(Axis::new(0, 0).is_none());
    assert!(Axis::new(25, -25).is_none());
    let axis = Axis::new(-25, 25).unwrap();
    let mut c = Column::EMPTY;
    c.push(None);
    c.push(Some(-40));
    let s = Segment::project(c, axis, 50);
    assert!(s.below() && s.missing() && !s.above());
    assert_eq!(s.rows(), None);
    c.push(Some(30));
    let s = Segment::project(c, axis, 50);
    assert!(s.above() && s.below() && s.missing());
    assert_eq!(s.rows(), Some((0, 50)));
    for &(lo, hi) in &[(i32::MIN, i32::MAX), (-123, 456), (1, 2), (i32::MIN, 0)] {
        let axis = Axis::new(lo, hi).unwrap();
        for span in [0, 1, 2, 17, 65535] {
            for v in [lo, hi, i32::MIN, -1, 0, 1, 120, i32::MAX] {
                let range = u64::from(hi.abs_diff(lo));
                let d = u64::from(hi.abs_diff(v.clamp(lo, hi)));
                let row = ((d * u64::from(span) + range / 2) / range) as u16;
                assert_eq!(axis.row(v, span), row);
            }
        }
    }
}

#[test]
fn projection_discards_only_expired_columns() {
    let axis = Axis::new(0, 100).unwrap();
    let mut view = Projection::<7>::empty(axis, 100);
    let mut data = Envelope::<7>::new();
    let mut tail = Envelope::<3>::new();
    for i in 0..40 {
        data.advance(3);
        tail.clear();
        for j in 0..3 {
            let sample = (i % 4 != 0).then_some(i * 3 + i32::from(j));
            tail.push(j, sample);
            data.push(j + 4, sample);
        }
        view.advance(&tail);
        let mut full = Projection::<7>::empty(axis, 100);
        full.update(&data, axis, 100);
        assert_eq!(view.segments(), full.segments());
    }
    let mut big = Envelope::<11>::new();
    big.push(4, Some(55));
    big.push(10, Some(99));
    view.advance(&big);
    assert_eq!(view.segments()[0].rows(), Some((45, 45)));
    assert_eq!(view.segments()[6].rows(), Some((1, 1)));
}
