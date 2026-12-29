use densebench_core::layout::{Area, Direction, Split};

#[test]
fn manual_examples_and_separate_axis_choices() {
    let mut a = Split::weighted([1, 4, 2]).unwrap();
    a.gap = 5;
    let parent = Area::new(70, 15, 1060, 300);
    let sizes = |s: Split<3>| {
        s.panes(parent)
            .map(|p| (p.area.x, p.area.width))
            .collect::<Vec<_>>()
    };
    assert_eq!(sizes(a), [(70, 150), (225, 600), (830, 300)]);
    assert_eq!(
        sizes(a.resize(parent, 0, 50)),
        [(70, 200), (275, 550), (830, 300)]
    );
    let mut s = Split::by_axis([3, 1], [1, 1]).unwrap();
    s.gap = 8;
    s.minima = [[240, 180], [320, 200]];
    assert_eq!(s.required(true), [568, 200]);
    assert_eq!(s.required(false), [320, 388]);
    let wide = Area::new(0, 0, 800, 300);
    let compact = Area::new(3, 7, 480, 400);
    assert!(s.columns(wide));
    assert!(!s.columns(compact));
    assert_eq!(s.panes(wide).next().unwrap().area.width, 472);
    let before: Vec<_> = s.panes(wide).collect();
    let resized = s.resize(compact, 0, -5);
    assert_eq!(before, resized.panes(wide).collect::<Vec<_>>());
    assert_eq!(resized.panes(compact).next().unwrap().area.height, 187);
    let mut forced = resized;
    forced.direction = Direction::Columns;
    assert!(forced.columns(compact));
}

#[test]
fn minimum_clamps_without_erasing_the_request() {
    let mut s = Split::weighted([3, 1]).unwrap();
    s.minimum = 200;
    s.gap = 0;
    let widths = |w| {
        s.panes(Area::new(0, 0, w, 200))
            .map(|p| p.area.width)
            .collect::<Vec<_>>()
    };
    assert_eq!(widths(800), [600, 200]);
    assert_eq!(widths(600), [400, 200]);
    assert_eq!(widths(800), [600, 200]);
    let mut s = Split::weighted([1, 10, 10]).unwrap();
    s.gap = 0;
    s.minima[0][0] = 100;
    let small = Area::new(0, 0, 700, 200);
    let bigger = Area::new(0, 0, 2100, 200);
    let s = s.resize(small, 1, 60);
    assert_eq!(
        s.panes(small).map(|p| p.area.width).collect::<Vec<_>>(),
        [100, 360, 240]
    );
    assert_eq!(
        s.panes(bigger).map(|p| p.area.width).collect::<Vec<_>>(),
        [100, 1200, 800]
    );
}

#[test]
fn asymmetric_constraints_and_drag_locality() {
    let mut seed = 11u32;
    let mut random = || {
        seed = seed.wrapping_mul(1664525).wrapping_add(1013904223);
        (seed >> 16) as u16
    };
    for i in 0..5000 {
        let mut s = Split::<5>::weighted(core::array::from_fn(|_| random().max(1))).unwrap();
        s.minimum = i % 7;
        s.gap = random() % 15;
        s.minima = core::array::from_fn(|_| [random() % 240, random() % 90]);
        s.direction = Direction::Columns;
        let a = Area::new(
            -100,
            30,
            if i % 2 == 0 {
                random() % 1200
            } else {
                random()
            },
            80,
        );
        s = s.swap(0, usize::from(i % 5));
        let before: Vec<_> = s.panes(a).collect();
        let k = usize::from(i % 4);
        let delta = i32::from(random()) - 32768;
        let after: Vec<_> = s.resize(a, k, delta).panes(a).collect();
        let fits = u32::from(a.width) >= s.required(true)[0];
        for (j, p) in after.iter().enumerate() {
            if j != k && j != k + 1 {
                assert_eq!(before[j], *p, "case {i}");
            }
            if fits {
                assert!(p.area.width >= s.minima[p.id][0].max(s.minimum));
            }
            if j == 0 {
                assert_eq!(p.area.x, a.x);
            }
            let end = p.area.x + i32::from(p.area.width);
            if let Some(right) = after.get(j + 1) {
                assert_eq!(
                    end + p.divider.map_or(0, |d| i32::from(d.width)),
                    right.area.x
                );
            } else {
                assert_eq!(end, a.x + i32::from(a.width));
            }
        }
    }
}

#[test]
fn exact_coverage_and_adjacent_resize() {
    for length in (0..400).chain([1024, 65535]) {
        for direction in [Direction::Rows, Direction::Columns] {
            let mut state = Split::weighted([1, 2, 3, 4]).unwrap();
            state.direction = direction;
            let rect = Area::new(13, -19, length, length);
            let original: Vec<_> = state.panes(rect).collect();
            for delta in [i32::MIN, -17, 0, 1, 137, i32::MAX] {
                let next = state.resize(rect, 1, delta);
                let mut offset = 0;
                for pane in next.panes(rect) {
                    if pane.slot == 0 || pane.slot == 3 {
                        assert_eq!(pane, original[pane.slot]);
                    }
                    for a in [Some(pane.area), pane.divider].into_iter().flatten() {
                        if direction == Direction::Columns {
                            assert_eq!(a.x, rect.x + offset);
                            offset += i32::from(a.width);
                        } else {
                            assert_eq!(a.y, rect.y + offset);
                            offset += i32::from(a.height);
                        }
                    }
                }
                assert_eq!(offset, i32::from(length));
            }
        }
    }
}

#[test]
fn exchange_targets_in_parent_coordinates() {
    let s = Split::<3>::default().swap(1, 2);
    for a in [Area::new(100, -80, 600, 260), Area::new(-10, 99, 120, 450)] {
        let first = s.panes(a).next().unwrap();
        let last = s.panes(a).last().unwrap().area;
        let bar = first.divider.unwrap();
        assert_eq!(s.drop_at(a, 0, last.x, last.y), s.swap(0, 2));
        assert_eq!(s.drop_at(a, 0, bar.x, bar.y), s);
        assert_eq!(s.drop_at(a, 0, a.x - 1, a.y), s);
        assert_eq!(s.drop_at(a, 0, a.x, a.y + i32::from(a.height)), s);
        let full = s.maximize(Some(0));
        assert_eq!(full.drop_at(a, 1, last.x, last.y), full);
        assert_eq!(full.move_panel(1, -1), full);
    }
    assert_eq!(s.move_panel(2, i32::MIN), s.swap(0, 2));
    assert_eq!(s.move_panel(0, i32::MAX), s.swap(0, 2));
}

#[test]
fn nested_and_restored() {
    assert!(Split::weighted([1, 0]).is_none());
    let split = Split::weighted([2, 5, 2]).unwrap().swap(0, 2);
    let parent = Area::new(70, 200, 800, 400);
    let inner = split.panes(parent).next().unwrap();
    assert_eq!(inner.id, 2);
    assert!(split.columns(parent));
    assert!(!split.columns(inner.area));
    let nested = Split::<3>::default().panes(inner.area).last().unwrap();
    assert_eq!(nested.area.y + i32::from(nested.area.height), 600);
    let full = split.maximize(Some(2));
    assert_eq!(full.panes(parent).count(), 1);
    assert_eq!(full.panes(parent).next().unwrap().area, parent);
    assert_eq!(full.maximize(None), split);
}
