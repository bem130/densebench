use densebench_core::{Action, Control, Slider};

/// 直前までの差分を適用した表示に、次の差分を合成する。
#[test]
fn incremental_view_tracks_the_model() {
    let mut state = Slider::new(-2, 2, -2).unwrap();
    let mut shown = state.view();
    for action in [
        Action::Decrease,
        Action::Increase,
        Action::Set(2),
        Action::Increase,
        Action::Set(3),
        Action::Decrease,
        Action::Set(-2),
    ] {
        let (next, patch) = state.transition(action);
        shown = patch.apply(shown);
        assert_eq!(next, state.update(action));
        assert_eq!(shown, next.view());
        state = next;
    }
}

#[test]
fn boundaries_and_exact_entry() {
    assert!(Slider::new(1, 0, 1).is_none());
    assert!(Slider::new(1, 3, 0).is_none());
    let s = Slider::new(i32::MIN, i32::MAX, i32::MIN).unwrap();
    assert_eq!(s.update(Action::Decrease), s);
    let last = s.update(Action::Set(i32::MAX));
    assert_eq!(last.update(Action::Increase), last);
    assert_eq!(last.view().rank, u32::MAX);
    assert_eq!(s.view().diff(last.view()).apply(s.view()), last.view());
}

#[test]
fn scales_preserve_value_and_round_trip() {
    for v in 1..=1000 {
        let s = Slider::new(1, 1000, v).unwrap();
        for c in [Control::linear(s), Control::logarithmic(s).unwrap()] {
            assert_eq!(c.point(c.fraction()).slider(), s);
            assert_eq!(c.point(f64::NAN).slider(), s);
        }
    }
    let s = Slider::new(1, 100, 1).unwrap();
    assert_eq!(
        Control::logarithmic(s).unwrap().point(0.5).slider().value(),
        10
    );
    assert_eq!(Control::linear(s).point(0.5).slider().value(), 51);
    let only = Slider::new(0, 0, 0).unwrap();
    assert!(Control::logarithmic(only).is_none());
    assert_eq!(Control::linear(only).point(1.0).slider(), only);
}
