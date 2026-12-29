use densebench_embedded::{Bar, DecimalPlaces, Drag, LayoutError, Palette, Readout, Slider, Touch};
use embedded_graphics::{pixelcolor::BinaryColor, prelude::*, primitives::Rectangle};

struct Monitor<C> {
    pixels: [Option<C>; 128 * 32],
    writes: usize,
    area: Rectangle,
}

impl<C: PixelColor> Monitor<C> {
    fn new(area: Rectangle) -> Self {
        Self {
            pixels: [None; 128 * 32],
            writes: 0,
            area,
        }
    }
}

impl<C> OriginDimensions for Monitor<C> {
    fn size(&self) -> Size {
        Size::new(128, 32)
    }
}

impl<C: PixelColor> DrawTarget for Monitor<C> {
    type Color = C;
    type Error = core::convert::Infallible;
    fn draw_iter<I: IntoIterator<Item = Pixel<C>>>(
        &mut self,
        pixels: I,
    ) -> Result<(), Self::Error> {
        for Pixel(point, color) in pixels {
            assert!(self.area.contains(point), "out of bounds: {point:?}");
            self.pixels[(128 * point.y + point.x) as usize] = Some(color);
            self.writes += 1;
        }
        Ok(())
    }
}

/// 桁数の変化、つまみの重なり、同じ画素を共有する複数の値、両端を含む。
fn compare<C: PixelColor + core::fmt::Debug>(palette: Palette<C>) {
    for (w, h, min, max) in [
        (7, 7, 0, 1),
        (120, 10, -6, 6),
        (120, 18, -100, 100),
        (64, 12, 0, 200),
        (79, 15, 1, 1),
    ] {
        let area = Rectangle::new(Point::new(3, 4), Size::new(w, h));
        let bar = Bar::new(area, palette)
            .unwrap()
            .with_decimals(DecimalPlaces::new(1).unwrap());
        let mut screen = Monitor::new(area);
        let mut old = bar.view(Slider::new(min, max, min).unwrap());
        old.draw(&mut screen).unwrap();
        for v in (min..=max).chain([min, max, max, min]) {
            let next = bar.view(Slider::new(min, max, v).unwrap());
            let mut full = Monitor::new(area);
            next.draw(&mut full).unwrap();
            screen.writes = 0;
            next.draw_changes(&old, &mut screen).unwrap();
            assert_eq!(screen.pixels, full.pixels);
            if old == next {
                assert_eq!(screen.writes, 0);
            }
            old = next;
        }
    }
}

#[test]
fn incremental_frames_match_full_frames() {
    compare(Palette::MONO);
    compare(Palette::DARK);
    compare(Palette::LIGHT);
}

#[test]
fn changed_pixel_cost() {
    let area = Rectangle::new(Point::zero(), Size::new(128, 16));
    let bar = Bar::new(area, Palette::MONO).unwrap();
    let state = Slider::new(0, 100, 49).unwrap();
    let mut screen = Monitor::<BinaryColor>::new(area);
    let old = bar.view(state);
    let next = bar.view(state.advance(1));
    old.draw(&mut screen).unwrap();
    screen.writes = 0;
    next.draw_changes(&old, &mut screen).unwrap();
    let incremental = screen.writes;
    screen.writes = 0;
    next.draw(&mut screen).unwrap();
    println!("128x16 49 -> 50: {incremental} / {} writes", screen.writes);
    assert!(incremental * 4 < screen.writes);
}

#[test]
fn touch_capture_and_exact_entry() {
    let area = Rectangle::new(Point::new(4, 4), Size::new(120, 16));
    let bar = Bar::new(area, Palette::MONO).unwrap();
    let initial = Slider::new(0, 10000, 1234).unwrap();
    let frame = bar.view(initial);
    let mut drag = Drag::default();
    assert_eq!(drag.handle(&frame, Touch::Down(area.top_left)), None);
    assert_eq!(drag.handle(&frame, Touch::Move(frame.thumb())), None);
    assert_eq!(
        drag.handle(&frame, Touch::Down(frame.thumb())),
        Some(initial)
    );
    let high = drag
        .handle(&frame, Touch::Move(Point::new(i32::MAX, -10)))
        .unwrap();
    assert_eq!(high.value(), 10000);
    assert_eq!(drag.handle(&bar.view(high), Touch::Cancel), Some(initial));
    assert!(!drag.active());
    assert_eq!(
        drag.handle(&frame, Touch::Down(frame.thumb())),
        Some(initial)
    );
    assert_eq!(
        drag.handle(&frame, Touch::Up(Point::new(i32::MIN, 100)))
            .unwrap()
            .value(),
        0
    );
    assert!(!drag.active());
    assert_eq!(
        bar.with_readout(Readout::Hidden).view(initial).track(),
        area
    );
    assert_eq!(
        Bar::new(
            Rectangle::new(Point::zero(), Size::new(6, 12)),
            Palette::MONO
        ),
        Err(LayoutError::TooSmall)
    );
}
