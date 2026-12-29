use densebench_core::{DecimalPlaces, Slider};

#[test]
fn signed_decimal_round_trip() {
    for n in 0..=9 {
        let places = DecimalPlaces::new(n).unwrap();
        for v in (-1000..=1000).chain([i32::MIN, i32::MAX]) {
            assert_eq!(places.parse(places.format(v).as_str()), Some(v));
        }
    }
    assert!(DecimalPlaces::new(10).is_none());
    let cents = DecimalPlaces::new(2).unwrap();
    for invalid in [
        "",
        "-",
        "1.",
        ".1",
        "1.000",
        "1.2.3",
        "1e2",
        "21474836.48",
        "-21474836.49",
    ] {
        assert_eq!(cents.parse(invalid), None);
    }
}

#[test]
fn integer_coordinates_and_encoder_limits() {
    let start = Slider::new(i32::MIN, i32::MAX, 0).unwrap();
    assert_eq!(start.advance(i32::MIN).advance(-1).value(), i32::MIN);
    assert_eq!(start.advance(i32::MAX).advance(1).value(), i32::MAX);
    assert_eq!(start.at_pixel(1, 2).value(), 0);
    assert_eq!(start.at_pixel(0, 0), start);
    for span in [1, 2, 63, 127, 319, u16::MAX] {
        for x in 0..=span {
            assert_eq!(start.at_pixel(x, span).pixel(span), x);
        }
    }
    for v in -50..=50 {
        let state = Slider::new(-50, 50, v).unwrap();
        assert_eq!(state.at_pixel(state.pixel(100), 100), state);
    }
}
