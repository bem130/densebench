use densebench_embedded::{
    Bar, Palette, Slider,
    lcd::{BufferError, BufferedDisplay, Transfer},
};
use embedded_graphics::{pixelcolor::Rgb565, prelude::*, primitives::Rectangle};

struct Panel {
    size: Size,
    pixels: Vec<Rgb565>,
    writes: Vec<Rectangle>,
    fail_at: Option<usize>,
}

impl Panel {
    fn new(width: u32, height: u32) -> Self {
        Self {
            size: Size::new(width, height),
            pixels: vec![Rgb565::MAGENTA; (width * height) as usize],
            writes: vec![],
            fail_at: None,
        }
    }
}

impl OriginDimensions for Panel {
    fn size(&self) -> Size {
        self.size
    }
}

impl DrawTarget for Panel {
    type Color = Rgb565;
    type Error = &'static str;

    fn draw_iter<I: IntoIterator<Item = Pixel<Rgb565>>>(
        &mut self,
        _: I,
    ) -> Result<(), Self::Error> {
        panic!("per-pixel transfer")
    }

    fn fill_contiguous<I: IntoIterator<Item = Rgb565>>(
        &mut self,
        rect: &Rectangle,
        colors: I,
    ) -> Result<(), Self::Error> {
        assert!(!rect.is_zero_sized());
        assert_eq!(rect.intersection(&self.bounding_box()), *rect);
        self.writes.push(*rect);
        let mut colors = colors.into_iter();
        for p in rect.points() {
            self.pixels[p.y as usize * self.size.width as usize + p.x as usize] =
                colors.next().unwrap();
            if Some(self.writes.len()) == self.fail_at {
                return Err("interrupted");
            }
        }
        assert!(colors.next().is_none());
        Ok(())
    }
}

/// 最終帯の余りと画面外の座標を無視し、同一状態の再表示で転送が発生しないことを確認する。
#[test]
fn changed_windows_are_minimal_and_clipped_to_the_last_row() {
    let mut panel = Panel::new(11, 7);
    let mut scratch = [Rgb565::WHITE; 2 * 11 * 3 + 7];
    let mut lcd = BufferedDisplay::new(&mut panel, &mut scratch, Rgb565::BLACK, |&on, strip| {
        assert_eq!(strip.screen_size(), Size::new(11, 7));
        if on {
            strip
                .draw_iter(
                    [
                        (-1, 0),
                        (11, 0),
                        (3, 7),
                        (1, -3),
                        (i32::MIN, i32::MIN),
                        (4, 1),
                        (8, 1),
                        (6, 2),
                        (1, 6),
                    ]
                    .map(|(x, y)| Pixel(Point::new(x, y), Rgb565::RED)),
                )
                .unwrap();
        }
    })
    .unwrap();
    assert_eq!(
        lcd.present(false),
        Ok(Transfer {
            rectangles: 3,
            pixels: 77
        })
    );
    assert_eq!(
        lcd.present(true),
        Ok(Transfer {
            rectangles: 2,
            pixels: 11
        })
    );
    assert_eq!(
        &lcd.target().writes[3..],
        &[
            Rectangle::new(Point::new(4, 1), Size::new(5, 2)),
            Rectangle::new(Point::new(1, 6), Size::new(1, 1)),
        ]
    );
    assert_eq!(
        lcd.target()
            .pixels
            .iter()
            .filter(|&&p| p == Rgb565::RED)
            .count(),
        4
    );
    assert_eq!(lcd.present(true), Ok(Transfer::default()));
    assert_eq!(lcd.present(false).unwrap().pixels, 11);
    assert!(lcd.target().pixels.iter().all(|&p| p == Rgb565::BLACK));
    lcd.invalidate();
    assert_eq!(lcd.present(false).unwrap().pixels, 77);
}

/// 離れた変更列の分割と、利用者による結合距離の指定を確認する。
#[test]
fn opposite_edges_split_without_retransmitting_the_middle() {
    for (gap, windows, pixels) in [(0, 3, 6), (5, 2, 10), (u16::MAX, 1, 640)] {
        let mut panel = Panel::new(320, 2);
        let mut scratch = [Rgb565::BLACK; 2 * 320 * 2];
        let mut lcd = BufferedDisplay::new(&mut panel, &mut scratch, Rgb565::BLACK, |&on, d| {
            if on {
                for x in [0, 3, 319] {
                    d.fill_solid(
                        &Rectangle::new(Point::new(x, 0), Size::new(1, 2)),
                        Rgb565::RED,
                    )
                    .unwrap();
                }
            }
        })
        .unwrap()
        .with_merge_gap(gap);
        assert_eq!(lcd.present(false).unwrap().pixels, 640);
        assert_eq!(
            lcd.present(true).unwrap(),
            Transfer {
                rectangles: windows,
                pixels
            }
        );
        assert_eq!(
            lcd.target()
                .pixels
                .iter()
                .filter(|&&p| p == Rgb565::RED)
                .count(),
            6
        );
    }
}

/// 途中で通信が失敗した後は、前の状態を指定した場合も全画面の復旧が必要になる。
#[test]
fn partial_failure_forces_full_restore_even_when_reverting_to_prior_state() {
    let mut panel = Panel::new(5, 5);
    panel.fail_at = Some(5);
    let mut scratch = [Rgb565::BLACK; 2 * 5 * 2];
    let mut lcd = BufferedDisplay::new(&mut panel, &mut scratch, Rgb565::BLACK, |&color, strip| {
        strip.clear(color).unwrap()
    })
    .unwrap();
    lcd.present(Rgb565::BLUE).unwrap();
    assert_eq!(lcd.present(Rgb565::RED), Err("interrupted"));
    assert!(lcd.presented().is_none());
    assert!(lcd.target().pixels.contains(&Rgb565::RED));
    assert_eq!(
        lcd.present_with_damage(Rgb565::BLUE, |_, _| Some([]))
            .unwrap()
            .pixels,
        25
    );
    assert_eq!(lcd.presented(), Some(&Rgb565::BLUE));
    assert_eq!(lcd.target().pixels, [Rgb565::BLUE; 25]);
    assert_eq!(lcd.present(Rgb565::BLUE).unwrap().pixels, 0);
}

/// 部分描画時も原点が画面左上にあり、帯の高さにかかわらず全面描画と一致する。
#[test]
fn partial_transfer_matches_a_full_draw_across_strips() {
    use embedded_graphics::mock_display::MockDisplay;
    fn paint<D: DrawTarget<Color = Rgb565, Error = core::convert::Infallible>>(n: i32, d: &mut D) {
        d.fill_solid(
            &Rectangle::new(Point::new(-2, 2), Size::new(67, 13)),
            Rgb565::GREEN,
        )
        .unwrap();
        d.fill_contiguous(
            &Rectangle::new(Point::new(55, 4), Size::new(12, 7)),
            (0..84).map(|i| Rgb565::new(i, i, i)),
        )
        .unwrap();
        let b = Bar::new(
            Rectangle::new(Point::new(2, 9), Size::new(60, 15)),
            Palette::DARK,
        )
        .unwrap();
        b.view(Slider::new(-50, 50, n).unwrap()).draw(d).unwrap();
    }
    for lines in [1, 3, 8, 15, 32, 65] {
        let mut panel = Panel::new(64, 64);
        let mut scratch = vec![Rgb565::RED; 2 * 64 * lines];
        let mut lcd =
            BufferedDisplay::new(&mut panel, &mut scratch, Rgb565::BLACK, |&n, d| paint(n, d))
                .unwrap();
        for n in [-50, -11, 0, 1, 2, 50, 10, -10, 0] {
            lcd.present(n).unwrap();
            let mut full = MockDisplay::new();
            full.set_allow_overdraw(true);
            full.set_allow_out_of_bounds_drawing(true);
            full.clear(Rgb565::BLACK).unwrap();
            paint(n, &mut full);
            for (p, c) in full.bounding_box().points().zip(&lcd.target().pixels) {
                assert_eq!(full.get_pixel(p), Some(*c), "{p:?}, {lines} rows, {n}");
            }
        }
    }
}

/// 画面端をまたぐ更新範囲と範囲外の矩形を切り取り、消去と新規描画を照合する。
#[test]
fn damage_clips_at_both_edges_and_uses_full_display_coordinates() {
    fn rect(x: i32) -> Rectangle {
        Rectangle::new(Point::new(x, -1), Size::new(4, 12))
    }
    let mut panel = Panel::new(17, 9);
    let mut scratch = [Rgb565::BLACK; 34];
    let mut lcd = BufferedDisplay::new(&mut panel, &mut scratch, Rgb565::BLACK, |&x, d| {
        assert_eq!(d.screen_size(), Size::new(17, 9));
        d.fill_solid(&rect(x), Rgb565::BLUE).unwrap();
        Pixel(Point::new(x + 1, 5), Rgb565::RED).draw(d).unwrap();
    })
    .unwrap()
    .with_merge_gap(0);
    let areas = |&old: &i32, &new: &i32| Some([rect(old), rect(new), rect(40), Rectangle::zero()]);
    assert_eq!(lcd.present_with_damage(-1, areas).unwrap().pixels, 153);
    for x in [15, 7, 0, 13, -1] {
        lcd.present_with_damage(x, areas).unwrap();
        for (point, &pixel) in lcd
            .target()
            .bounding_box()
            .points()
            .zip(&lcd.target().pixels)
        {
            let expected = if point == Point::new(x + 1, 5) {
                Rgb565::RED
            } else if rect(x).contains(point) {
                Rgb565::BLUE
            } else {
                Rgb565::BLACK
            };
            assert_eq!(pixel, expected, "{point:?}");
        }
    }
    lcd.invalidate();
    assert!(lcd.presented().is_none());
    assert_eq!(
        lcd.present_with_damage(-1, |_, _| Some([])).unwrap().pixels,
        153
    );
    assert_eq!(
        lcd.present_with_damage(7, |_, _| None::<[Rectangle; 0]>)
            .unwrap()
            .pixels,
        63
    );
}

/// 無効な寸法と作業領域不足は、転送開始前にそれぞれ異なるエラーで返す。
#[test]
fn invalid_geometry_or_scratch_is_rejected_before_transfer() {
    for (w, h) in [(0, 5), (5, 0), (65536, 1), (1, 65536), (8, 1)] {
        let mut panel = Panel::new(w, h);
        let mut scratch = [Rgb565::WHITE; 15];
        let result = BufferedDisplay::new(&mut panel, &mut scratch, Rgb565::BLACK, |&(), _| {});
        assert_eq!(
            result.err(),
            Some(if w == 8 {
                BufferError::TooSmall {
                    required_pixels: 16,
                }
            } else {
                BufferError::InvalidSize
            })
        );
        assert!(panel.writes.is_empty());
    }
}
