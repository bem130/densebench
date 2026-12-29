//! WVGA の作業画面。ホストと QEMU の Cortex-M33 で同じ描画を実行する。
#![cfg_attr(target_os = "none", no_std)]
#![cfg_attr(target_os = "none", no_main)]
#[path = "wvga/scope.rs"]
mod scope;
#[allow(dead_code)]
#[path = "wvga/signals.rs"]
mod signals;
#[path = "wvga/trace.rs"]
mod trace;
use core::hint::black_box;
use densebench_embedded::{
    Area, Split, panels,
    vga::{Ascii6x10, Rgb111 as Color, WORDS, Wvga},
};
use embedded_graphics::{
    mono_font::{MonoTextStyle, ascii::FONT_6X10},
    prelude::*,
    primitives::Rectangle,
    text::Text,
};

const AREA: Area = Area::new(0, 0, 800, 480);
const BLUE: Color = Color::new(false, false, true);
const CYAN: Color = Color::new(false, true, true);
fn rect(x: i32, y: i32, w: u32, h: u32) -> Rectangle {
    Rectangle::new(Point::new(x, y), Size::new(w, h))
}

const TITLES: [&str; 3] = ["FILES", "TRACE", "INSPECTOR"];
const LABELS: [&str; 3] = ["  channel.dat", "", "input  0.125 V"];
fn scene(screen: &mut Wvga<'_>, split: &Split<3>, cache: Option<&Ascii6x10>) {
    panels(screen, AREA, split, CYAN, |id, part| {
        let width = part.bounding_box().size.width;
        part.fill_solid(&rect(0, 0, width, 480), Color::BLACK)?;
        part.fill_solid(&rect(0, 0, width, 16), BLUE)?;
        let font = MonoTextStyle::new(&FONT_6X10, Color::WHITE);
        if cache.is_none() {
            Text::new(TITLES[id], Point::new(3, 11), font).draw(part)?;
        }
        if id == 1 {
            for y in (40..480).step_by(40) {
                part.fill_solid(&rect(0, y, width, 1), BLUE)?;
            }
            for x in (0..width).step_by(40) {
                part.fill_solid(&rect(x as i32, 16, 1, 464), BLUE)?;
            }
            part.draw_iter(
                (0..width as i32).map(|x| Pixel(Point::new(x, 120 + (x % 240 - 120).abs()), CYAN)),
            )?;
        } else if cache.is_none() {
            for i in 0..20 {
                let label = LABELS[id];
                Text::new(label, Point::new(4, 32 + 14 * i), font).draw(part)?;
            }
        }
        Ok(())
    })
    .unwrap();
    if let Some(font) = cache {
        for p in split.panes(AREA) {
            let x = p.area.x;
            let right = x as u16 + p.area.width;
            screen.ascii(
                font,
                Point::new(x + 3, 4),
                right,
                TITLES[p.id],
                Color::WHITE,
            );
            if p.id != 1 {
                for i in 0..20 {
                    screen.ascii(
                        font,
                        Point::new(x + 4, 25 + 14 * i),
                        right,
                        LABELS[p.id],
                        Color::WHITE,
                    );
                }
            }
        }
    }
}

fn run(words: &mut [u32; WORDS]) {
    let mut screen = Wvga(words);
    let layout = black_box(Split::weighted([2, 5, 2]).unwrap());
    measure(c"clear", || screen.clear(Color::BLACK).unwrap());
    measure(c"scene", || scene(&mut screen, &layout, None));
    black_box(&screen.0);
    let font = Ascii6x10::default();
    measure(c"cached", || scene(&mut screen, &layout, Some(&font)));
    black_box(&screen.0);
    let moved = layout.resize(AREA, 0, black_box(8));
    measure(c"resize_full", || scene(&mut screen, &moved, Some(&font)));
    measure(c"cursor", || {
        for (x, color) in [(300, Color::BLACK), (301, Color::WHITE)] {
            screen.fill_solid(&rect(x, 360, 1, 16), color).unwrap();
        }
    });
    measure(c"layout_x100", || {
        for i in 0..100 {
            for p in layout.resize(AREA, 0, i).panes(AREA) {
                black_box(p);
            }
        }
    });
    for (label, frame) in [
        (c"trace_narrow", 0),
        (c"trace_center", 40),
        (c"trace_wide", 80),
    ] {
        measure(label, || {
            trace::render(
                &mut screen,
                &font,
                black_box(frame),
                black_box([127, 1, 0, 821423, 830245]),
            );
            black_box(&screen.0);
        });
    }
    compare_formats(&mut screen, &font);
    black_box(screen.0);
}

#[inline(never)]
fn compare_formats(screen: &mut Wvga<'_>, font: &Ascii6x10) {
    use densebench_embedded::vga::{Ascii332, Band332, STRIDE_332};
    let font332 = Ascii332::default();
    let mut band = [0; STRIDE_332 * 60];
    let mut model = signals::Scope::new();
    let counters = black_box([127, 1, 0, 821423, 830245]);
    measure(c"trace_332", || {
        for i in 0..8 {
            let mut target = Band332::new(&mut band, i * 60).unwrap();
            trace::render(&mut target, &font332, black_box(40), counters);
            black_box(&band);
        }
    });
    for (ids, data, step, mono, rgb) in [
        (
            signals::DEFAULT,
            c"data_436",
            c"scope_step",
            c"scope_111",
            c"scope_332",
        ),
        (
            signals::FAST,
            c"data_6000",
            c"imu_step",
            c"imu_111",
            c"imu_332",
        ),
    ] {
        measure(data, || {
            model.update(black_box(ids), black_box(0));
            black_box(&model);
        });
        for tick in 1..=60 {
            measure(step, || {
                model.update(black_box(ids), black_box(tick));
                black_box(&model);
            });
            measure(mono, || {
                scope::render(screen, font, &model, Some(322));
                black_box(&screen.0);
            });
            measure(rgb, || {
                for i in 0..8 {
                    let mut target = Band332::new(&mut band, i * 60).unwrap();
                    scope::render(&mut target, &font332, &model, Some(322));
                    black_box(&band);
                }
            });
            if ids == signals::FAST {
                for (i, name) in [
                    c"band0", c"band1", c"band2", c"band3", c"band4", c"band5", c"band6", c"band7",
                ]
                .into_iter()
                .enumerate()
                {
                    measure(name, || {
                        let mut target = Band332::new(&mut band, i * 60).unwrap();
                        scope::render(&mut target, &font332, &model, Some(322));
                        black_box(&band);
                    });
                }
            }
        }
    }
    let mut series = densebench_core::chart::Envelope::<160>::new();
    measure(c"all17_aggregate", || {
        for i in 0..17 {
            signals::fill(black_box(i), black_box(0), &mut series);
            black_box(&series);
        }
    });
}

#[cfg(not(target_os = "none"))]
fn main() {
    run(&mut [0; WORDS]);
}
#[test]
fn trace_replaces_all_visible_pixels() {
    let font = Ascii6x10::default();
    let mut a = [0; WORDS];
    let mut b = [0; WORDS];
    for frame in [0, 1, 39, 40, 79, 80, 81, 159, 2399] {
        b.fill(0x3fff_ffff);
        trace::render(&mut Wvga(&mut a), &font, frame, [frame; 5]);
        trace::render(&mut Wvga(&mut b), &font, frame, [frame; 5]);
        assert!(a == b, "frame {frame}");
    }
}

#[cfg(test)]
#[test]
fn cached_text_matches_standard_renderer() {
    let font = Ascii6x10::default();
    let layout = Split::weighted([2, 5, 2]).unwrap();
    for dx in 0..10 {
        let current = layout.resize(AREA, 0, dx);
        let mut a = [0; WORDS];
        let mut b = [0; WORDS];
        scene(&mut Wvga(&mut a), &current, None);
        scene(&mut Wvga(&mut b), &current, Some(&font));
        assert!(a == b, "shift {dx}");
    }
}

#[test]
fn rolling_scope_matches_full_rebuild() {
    let mut live = signals::Scope::new();
    for ids in [signals::DEFAULT, signals::FAST, [3, 4, 16], [7, 13, 10]] {
        for tick in (0..180).chain([290, 291, 292, u32::MAX - 1, u32::MAX, 0, 1, 3]) {
            live.update(ids, tick);
            let mut fresh = signals::Scope::new();
            fresh.update(ids, tick);
            assert_eq!(live.latest, fresh.latest);
            for ((a, b), id) in live.data.iter().zip(&fresh.data).zip(ids) {
                assert_eq!(a.axis(), b.axis());
                assert_eq!(a.span(), b.span());
                assert!(a.segments().eq(b.segments()), "tick {tick}");
                use densebench_embedded::chart::{Envelope, Segment};
                let mut all = Envelope::<{ signals::WIDTH }>::new();
                signals::fill(id, tick, &mut all);
                assert!(
                    a.segments().eq(all.columns().map(|col| Segment::project(
                        col,
                        a.axis(),
                        a.span()
                    ))),
                    "tick {tick}, id {id}"
                );
            }
        }
    }
}

#[test]
fn banded_frames_match_all_pixels() {
    use densebench_embedded::vga::{Ascii332, Band332, STRIDE_332, WORDS_332};
    let mut full = vec![0; WORDS_332];
    let mut divided = vec![0; WORDS_332];
    let font = Ascii332::default();
    let mut model = signals::Scope::new();
    for frame in [0, 1, 40, 79, 80, 159, 2399] {
        for mode in [None, Some(signals::DEFAULT), Some(signals::FAST)] {
            if let Some(ids) = mode {
                model.update(ids, frame);
            }
            let draw = |d: &mut Band332<'_>| {
                if mode.is_none() {
                    trace::render(d, &font, frame, [frame; 5]);
                } else {
                    scope::render(d, &font, &model, Some(frame as i32 - 10));
                }
            };
            full.fill(0);
            draw(&mut Band332::new(&mut full, 0).unwrap());
            for height in [60, 37] {
                divided.fill(u32::MAX);
                for (i, words) in divided.chunks_mut(STRIDE_332 * height).enumerate() {
                    draw(&mut Band332::new(words, i * height).unwrap());
                }
                let diff = full.iter().zip(&divided).position(|(a, b)| a != b);
                assert_eq!(diff, None, "frame {frame} {mode:?}, {height} rows");
            }
        }
    }
}
#[cfg(not(target_os = "none"))]
fn measure(name: &core::ffi::CStr, f: impl FnOnce()) {
    let start = std::time::Instant::now();
    f();
    println!("{name:?} {:?}", start.elapsed());
}

#[cfg(target_os = "none")]
use emulator::measure;

#[cfg(target_os = "none")]
#[path = "wvga/emulator.rs"]
mod emulator;

#[cfg(target_os = "none")]
fn bench() {
    run(&mut [0; WORDS]);
}
