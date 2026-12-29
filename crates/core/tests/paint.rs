use densebench_core::{layout::Area, paint::Fit};

#[test]
fn fixed_aspect_fits_both_directions() {
    let full = Area::new(0, 0, 800, 480);
    for (w, h, rect) in [
        (800., 480., [0., 0., 800., 480.]),
        (400., 300., [0., 30., 400., 240.]),
        (2000., 960., [200., 0., 1600., 960.]),
    ] {
        let fit = Fit::new([800, 480], [w, h]).unwrap();
        assert_eq!(fit.bounds(full), rect);
    }
    for dim in [0., f32::NAN, -1., f32::INFINITY] {
        assert!(Fit::new([800, 480], [dim, 350.]).is_none());
        assert!(Fit::new([800, 480], [400., dim]).is_none());
    }
    assert!(Fit::new([0, 480], [800., 480.]).is_none());
}
