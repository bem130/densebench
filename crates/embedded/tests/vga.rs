use densebench_embedded::{
    Area, Split, panels,
    vga::{Ascii332, Band332, Rgb111, Rgb332, STRIDE_332, WORDS, Wvga, spare_tenths},
};
use embedded_graphics::{prelude::*, primitives::Rectangle};

#[test]
fn packed_fills_and_panel_isolation() {
    let mut fast = [0; WORDS];
    let mut pixels = [0; WORDS];
    let mut a = Wvga(&mut fast);
    let mut b = Wvga(&mut pixels);
    for x in (-10..=20).chain(780..=805) {
        for width in 0..=31 {
            let r = Rectangle::new(Point::new(x, 478), Size::new(width, 5));
            let c = Rgb111::new(x % 2 == 0, width % 2 == 0, width % 3 == 0);
            a.fill_solid(&r, c).unwrap();
            b.draw_iter(r.points().map(|p| Pixel(p, c))).unwrap();
            assert_eq!(a.0[478 * 80..], b.0[478 * 80..]);
        }
    }
    a.clear(Rgb111::BLACK).unwrap();
    let area = Area::new(100, 100, 600, 200);
    let split = Split::<3>::default();
    panels(&mut a, area, &split, Rgb111::BLACK, |id, part| {
        if id == 1 {
            part.fill_solid(
                &Rectangle::new(Point::new(-1000, -1000), Size::new(2000, 2000)),
                Rgb111::WHITE,
            )?;
            part.draw_iter([Pixel(Point::new(-60, 1), Rgb111::WHITE)])?;
        }
        Ok(())
    })
    .unwrap();
    let middle = split.panes(area).nth(1).unwrap().area;
    for y in 0..480 {
        for x in 0..800 {
            let bits = (a.0[y * 80 + x / 10] >> (3 * (x % 10))) & 7;
            assert_eq!(
                bits,
                if middle.contains(x as i32, y as i32) {
                    7
                } else {
                    0
                }
            );
        }
    }
}

/// 実際の機械語を使う限定的な同期モデル。FIFO は常に供給され、IRQ は次クロックから見える。
#[cfg(feature = "rp2350")]
#[test]
fn scan_clocks() {
    use densebench_embedded::vga::{PRELOAD_Y, programs, programs_332};
    for (bits, code) in [(3, programs()), (8, programs_332())] {
        simulate(
            bits,
            code,
            PRELOAD_Y,
            [800, 24, 72, 96, 5],
            [480, 4, 10, 6],
            None,
        );
    }
}

#[cfg(feature = "rp2350")]
#[test]
fn streamed_scan_clocks() {
    use densebench_embedded::vga::timing::{Format::*, Mode::*};
    for (mode, horizontal, vertical, frame_cycles) in [
        (Svga60, [800, 40, 128, 88, 3], [600, 1, 4, 23], 1_989_504),
        (Hd60, [1280, 110, 40, 220, 2], [720, 5, 5, 20], 2_475_000),
        (Hd30, [1280, 1760, 40, 220, 2], [720, 5, 5, 20], 4_950_000),
        (
            FullHd30,
            [1920, 88, 44, 148, 2],
            [1080, 4, 5, 36],
            4_950_000,
        ),
    ] {
        assert_eq!(mode.frame_cycles(), frame_cycles);
        for format in [Rgb111, Rgb332] {
            simulate(
                format.bits() as usize,
                mode.programs(format),
                mode.preload(),
                horizontal,
                vertical,
                Some(if mode == Svga60 { 33 } else { 9 }),
            );
        }
    }
}

#[cfg(feature = "rp2350")]
fn simulate(
    width: usize,
    code: [pio::Program<32>; 3],
    preload: [u32; 3],
    [w, hf, hs, hb, step]: [usize; 5],
    [h, vf, vs, vb]: [usize; 4],
    phase: Option<usize>,
) {
    let line_cycles = (w + hf + hs + hb) * step;
    let lines = h + vf + vs + vb;
    let start = (hs + hb) * step;
    assert!(code.iter().map(|p| p.code.len()).sum::<usize>() <= 32);
    let mut pc = [0; 3];
    let mut x = [0u32; 3];
    let mut due = [0; 3];
    let mut irq = 0u8;
    let mut pins = [0; 3];
    let mut pixels = 0;
    let mut high = 0;
    for tick in 0..line_cycles * lines * 2 {
        let line = (tick / line_cycles) % lines;
        let dx = tick % line_cycles;
        let mut next_irq = irq;
        for i in 0..3 {
            if due[i] > tick {
                continue;
            }
            let instr = code[i].code[pc[i]];
            let mut next = (pc[i] + 1) % code[i].code.len();
            let arg = (instr & 31) as usize;
            let dest = (instr >> 5) & 7;
            match instr >> 13 {
                0 if dest == 2 => {
                    if x[i] != 0 {
                        next = arg;
                    }
                    x[i] = x[i].wrapping_sub(1);
                }
                1 if dest == 6 => {
                    if irq & (1 << arg) == 0 {
                        continue;
                    }
                    next_irq &= !(1 << arg);
                }
                3 if i == 2 && dest == 0 && arg == width => {
                    assert_eq!(line, (pixels / w) % h);
                    assert_eq!(dx, start + step * (pixels % w));
                    pixels += 1;
                    pins[2] = (1 << width) - 1;
                }
                5 if i == 2 && dest == 0 && arg == 3 => pins[2] = 0,
                5 if dest == 1 && arg == 2 => x[i] = preload[i],
                5 if dest == 2 && arg == 2 => {}
                6 if dest == 0 => next_irq |= 1 << arg,
                7 if dest == 0 => pins[i] = arg,
                7 if dest == 1 => x[i] = arg as u32,
                _ => panic!("unexpected instruction {instr:04x}"),
            }
            pc[i] = next;
            due[i] = tick + 1 + usize::from((instr >> 8) & 31);
        }
        irq = next_irq;
        assert_eq!(
            pins[0] != 0,
            (dx < hs * step) == phase.is_some(),
            "hsync at {tick}"
        );
        if let Some(offset) = phase {
            let at = tick % (line_cycles * lines);
            assert_eq!(
                pins[1] != 0,
                ((h + vf) * line_cycles + offset..(h + vf + vs) * line_cycles + offset)
                    .contains(&at),
                "vsync at {tick}"
            );
        }
        high += pins[1];
        let visible = line < h && (start..start + w * step).contains(&dx);
        assert_eq!(pins[2] != 0, visible, "at tick {tick}");
    }
    assert_eq!(pixels, 2 * w * h);
    assert_eq!(high, 2 * line_cycles * vs);
}

#[test]
fn rgb332_bytes_bands_and_clipping() {
    use embedded_graphics::pixelcolor::{Rgb888, raw::RawU8};
    for bits in 0..=u8::MAX {
        let c = Rgb332::from_bits(bits);
        assert_eq!(Rgb332::new(c.r(), c.g(), c.b()), c);
        assert_eq!(Rgb332::from(RawU8::from(c)), c);
        assert_eq!(Rgb332::from(Rgb888::from(c)), c);
    }
    let mut actual = [0; STRIDE_332 * 4];
    let mut expected = actual;
    assert!(Band332::new(&mut actual, usize::MAX).is_none());
    assert!(Band332::new(&mut actual, 477).is_none());
    assert!(Band332::new(&mut actual[..1], 0).is_none());
    assert!(Band332::new(&mut [], 0).is_none());
    Band332::new(&mut actual, 476)
        .unwrap()
        .draw_iter(
            [Rgb332::RED, Rgb332::GREEN, Rgb332::BLUE, Rgb332::WHITE]
                .into_iter()
                .enumerate()
                .map(|(x, c)| Pixel(Point::new(x as i32, 476), c)),
        )
        .unwrap();
    assert_eq!(actual[0], 0xff03_1ce0);
    actual.fill(0);
    for x in (-10..=20).chain(780..=805) {
        for w in 0..=18 {
            let rect = Rectangle::new(Point::new(x, 59 + x % 4), Size::new(w, 6));
            let color = Rgb332::from_bits((x + w as i32) as u8);
            Band332::new(&mut actual, 60)
                .unwrap()
                .fill_solid(&rect, color)
                .unwrap();
            Band332::new(&mut expected, 60)
                .unwrap()
                .draw_iter(rect.points().map(|p| Pixel(p, color)))
                .unwrap();
            assert!(actual == expected, "x={x} w={w}");
        }
    }
}

#[test]
fn ascii_matches_standard_across_bands_and_word_boundaries() {
    use embedded_graphics::{
        mono_font::{MonoTextStyle, ascii::FONT_6X10},
        text::{Baseline, Text},
    };
    let font = Ascii332::default();
    let style = MonoTextStyle::new(&FONT_6X10, Rgb332::CYAN);
    let mut actual = [0x251cfa1a; STRIDE_332 * 10];
    let mut expected = actual;
    for x in [0, 1, 2, 3, 784, 785, 786, 787, 788, 789, 793, 794, 795] {
        expected.fill(0x251cfa1a);
        actual.fill(0x251cfa1a);
        let origin = Point::new(x, 55);
        let label = "W8?";
        let len = label.len().min((800 - x as usize) / 6);
        Text::with_baseline(&label[..len], origin, style, Baseline::Top)
            .draw(&mut Band332::new(&mut expected, 55).unwrap())
            .unwrap();
        for (i, part) in actual
            .as_chunks_mut::<{ STRIDE_332 * 5 }>()
            .0
            .iter_mut()
            .enumerate()
        {
            Band332::new(part, 55 + i * 5)
                .unwrap()
                .ascii(&font, origin, 800, "W8あ", Rgb332::CYAN);
        }
        assert!(actual == expected, "x={x}");
    }
}

#[test]
fn headroom_reports_overruns() {
    let budget = core::num::NonZeroU32::new(2_480_000).unwrap();
    assert_eq!(spare_tenths(0, budget), 1000);
    assert_eq!(spare_tenths(1_240_000, budget), 500);
    assert_eq!(spare_tenths(2_480_000, budget), 0);
    assert_eq!(spare_tenths(3_720_000, budget), -500);
    assert_eq!(
        spare_tenths(u32::MAX, core::num::NonZeroU32::MIN),
        -4_294_967_294_000
    );
}
