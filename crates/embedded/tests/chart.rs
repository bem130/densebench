use densebench_embedded::{
    Area,
    chart::{Axis, Envelope, Plot, Projection, RollingProjection, Window},
    record::{Primitive, Recorder},
    vga::{Band332, Rgb332, STRIDE_332},
};
use embedded_graphics::{pixelcolor::Rgb888, prelude::*, primitives::Rectangle};

#[test]
fn raw_and_cached_plots_agree_and_stale_frames_are_rejected() {
    let mut data = Envelope::<13>::new();
    let time = Window::new(500, 130).unwrap();
    for (t, v) in [
        (499, None),
        (500, Some(-1)),
        (500, Some(21)),
        (506, None),
        (524, Some(3)),
        (555, Some(45)),
        (563, Some(20)),
        (610, Some(-20)),
        (629, None),
        (630, Some(0)),
    ] {
        assert_eq!(data.record(time, t, v), (500..630).contains(&t));
    }
    for (x, width) in [(-4, 10), (3, 13), (0, 53), (4, 1), (799, 4), (810, 5)] {
        for dot in [0, 1, 2, 5, 255] {
            let mut a = [0; STRIDE_332 * 8];
            let mut b = a;
            let axis = Axis::new(0, 20).unwrap();
            let plot = Plot {
                axis,
                dot,
                area: Rectangle::new(Point::new(x, 91), Size::new(width, 6)),
                signal: Rgb332::CYAN,
                warning: Rgb332::RED,
            };
            let mut view = Projection::empty(Axis::new(-5, 5).unwrap(), 5);
            let draw = |buf: &mut [u32], projection: &Projection<13>| {
                plot.draw_projected(projection, &mut Band332::new(buf, 90).unwrap())
                    .unwrap()
            };
            assert!(!draw(&mut b, &view));
            view.update(&data, axis, 6);
            assert!(!draw(&mut b, &view));
            assert!(a == b);
            view.update(&data, axis, 5);
            plot.draw(&data, &mut Band332::new(&mut a, 90).unwrap())
                .unwrap();
            assert!(draw(&mut b, &view));
            assert!(a == b);
            assert!(
                a[..STRIDE_332]
                    .iter()
                    .chain(&a[7 * STRIDE_332..])
                    .all(|v| *v == 0)
            );
            if x == 3 && width == 13 && dot == 1 {
                let pixel = |x, y| {
                    ((a[(y - 90usize) * STRIDE_332 + x / 4usize] >> (8 * (x % 4usize))) & 0xffu32)
                        as u8
                };
                assert_eq!(pixel(3, 91), Rgb332::RED.bits());
                assert_eq!(pixel(3, 93), Rgb332::CYAN.bits());
                assert_eq!(pixel(3, 96), Rgb332::RED.bits());
                assert_eq!(pixel(4, 93), 0);
                assert_eq!(pixel(15, 93), Rgb332::RED.bits());
            }
        }
    }
}

#[test]
fn ordered_recorder_crops_offscreen_pixels() {
    let mut commands = Vec::new();
    let mut target = Recorder::new(60, 40, |cmd| commands.push(cmd.map(str::to_owned)));
    target
        .fill_solid(
            &Rectangle::new(Point::new(-10, 35), Size::new(20, 25)),
            Rgb888::CYAN,
        )
        .unwrap();
    target
        .draw_iter([
            Pixel(Point::new(-1, 0), Rgb888::BLUE),
            Pixel(Point::new(0, 0), Rgb888::GREEN),
            Pixel(Point::new(10, 40), Rgb888::RED),
        ])
        .unwrap();
    target.label(Area::new(5, 10, 42, 10), Rgb888::WHITE, "+12.3");
    assert_eq!(
        commands,
        [
            Primitive {
                area: Area::new(0, 35, 10, 5),
                rgb: [0, 255, 255],
                text: None
            },
            Primitive {
                area: Area::new(0, 0, 1, 1),
                rgb: [0, 255, 0],
                text: None
            },
            Primitive {
                area: Area::new(5, 10, 42, 10),
                rgb: [255; 3],
                text: Some("+12.3".into())
            }
        ]
    );
}

#[test]
fn strip_culling_matches_unfiltered_plot() {
    let axis = Axis::new(-10, 10).unwrap();
    let mut view = RollingProjection::<5, 4>::empty(axis, 17);
    let mut data = Envelope::<20>::new();
    for i in 0..12 {
        let mut tail = Envelope::<5>::new();
        data.advance(5);
        for x in 0..5 {
            let value = match (5 * i + x) % 21 {
                0 => None,
                1 => Some(-50),
                2 => Some(50),
                n => Some(n as i32 - 10),
            };
            tail.push(x, value);
            data.push(15 + x, value);
        }
        view.advance(&tail);
        for (x, width) in [(2, 20), (-2, 20), (5, 13), (769, 42)] {
            for dot in [0, 1, 2, 3, 8, 255] {
                let plot = Plot {
                    axis,
                    dot,
                    area: Rectangle::new(Point::new(x, 3), Size::new(width, 18)),
                    signal: Rgb332::CYAN,
                    warning: Rgb332::RED,
                };
                let mut a = [0; STRIDE_332 * 24];
                let mut b = a;
                plot.draw(&data, &mut Band332::new(&mut a, 0).unwrap())
                    .unwrap();
                for (top, row) in b.chunks_mut(STRIDE_332).enumerate() {
                    assert!(
                        plot.draw_rolling(&view, &mut Band332::new(row, top).unwrap())
                            .unwrap()
                    );
                }
                assert!(a == b, "step {i} x={x} width={width} dot={dot}");
            }
        }
    }
}
