//! 連続する走査線を同じバッファに描画し、解像度ごとに命令数を測定する。
#![cfg_attr(target_os = "none", no_std)]
#![cfg_attr(target_os = "none", no_main)]
#[cfg(all(feature = "multicore", any(target_os = "none", test)))]
#[path = "wvga/cores.rs"]
mod cores;
#[path = "wvga/scope.rs"]
mod scope;
#[allow(dead_code)]
#[path = "wvga/signals.rs"]
mod signals;
#[allow(dead_code)]
#[path = "wvga/trace.rs"]
mod trace;

use densebench_embedded::vga::{Ascii6x10, Ascii332, Raster111, Raster332};
use signals::Traces;
#[cfg(target_os = "none")]
#[path = "wvga/emulator.rs"]
mod emulator;
#[cfg(target_os = "none")]
use emulator::measure;

#[cfg(not(target_os = "none"))]
fn measure(_: &core::ffi::CStr, draw: impl FnOnce()) {
    draw()
}

#[inline(never)]
fn profile<const W: usize, const STEP: usize, const SPAN: u16, const WORDS: usize>(
    name: &str,
    labels: [&core::ffi::CStr; 2],
    bands: usize,
    render: impl Fn(&Traces<W, STEP, SPAN>, usize, &mut [u32], Option<i32>),
) {
    use core::hint::black_box;
    let mut model = Traces::new();
    let mut band = [0; WORDS];
    for (i, ids) in [signals::DEFAULT, signals::FAST].into_iter().enumerate() {
        #[cfg(not(target_os = "none"))]
        let mut image = Vec::new();
        model.update(ids, 0);
        #[cfg(target_os = "none")]
        let ticks = 1..=60;
        #[cfg(not(target_os = "none"))]
        let ticks = 0..=0;
        for tick in ticks {
            measure(labels[i], || {
                model.update(black_box(ids), black_box(tick));
                black_box(&model);
            });
            for n in 0..bands {
                measure(labels[i], || {
                    render(&model, n, &mut band, (tick != 0).then_some(322));
                    black_box(&band);
                });
                #[cfg(not(target_os = "none"))]
                image.extend(band.iter().flat_map(|v| v.to_le_bytes()));
            }
        }
        #[cfg(not(target_os = "none"))]
        {
            let scene = ["scope", "imu"][i];
            let p = format!("target/gallery/{scene}-{name}.bin");
            println!("{}  {} B", p, image.len());
            std::fs::write(p, image).unwrap();
        }
        #[cfg(target_os = "none")]
        let _ = name;
    }
}

fn bench() {
    let small = Ascii6x10::default();
    let color = Ascii332::default();
    macro_rules! profile_mode {
        ($name:literal,$scope:expr,$imu:expr,$target:ident,$font:ident,$pitch:literal,$height:literal,$lines:literal,$columns:literal) => {
            profile::<$columns, { $columns / 60 }, { ($height - 192) / 3 }, { $lines * $pitch }>(
                $name,
                [$scope, $imu],
                $height / $lines,
                |model, n, band, spare| {
                    let mut dst = $target::<$pitch, $height>::new(band, n * $lines).unwrap();
                    scope::render(&mut dst, &$font, model, spare);
                },
            );
        };
    }
    profile_mode!(
        "svga-332",
        c"scope_svga_332",
        c"imu_svga_332",
        Raster332,
        color,
        200,
        600,
        120,
        540
    );
    profile_mode!(
        "hd-111",
        c"scope_hd_111",
        c"imu_hd_111",
        Raster111,
        small,
        128,
        720,
        120,
        1020
    );
    #[cfg(all(target_os = "none", feature = "multicore"))]
    cores::profile();
    #[cfg(not(all(target_os = "none", feature = "multicore")))]
    profile_mode!(
        "hd-332",
        c"scope_hd_332",
        c"imu_hd_332",
        Raster332,
        color,
        320,
        720,
        90,
        1020
    );
    profile_mode!(
        "fhd-111",
        c"scope_fhd_111",
        c"imu_fhd_111",
        Raster111,
        small,
        192,
        1080,
        135,
        1620
    );
    profile_mode!(
        "fhd-332",
        c"scope_fhd_332",
        c"imu_fhd_332",
        Raster332,
        color,
        480,
        1080,
        54,
        1620
    );
}

#[cfg(not(target_os = "none"))]
fn main() {
    std::fs::create_dir_all("target/gallery").unwrap();
    bench()
}

#[test]
fn streamed_images_equal_full_frames() {
    use densebench_embedded::chart::{Envelope, Segment};
    macro_rules! compare {
        ($target:ident, $ascii:ident, $pitch:literal, $h:literal, $lines:literal, $w:literal) => {{
            let font = $ascii::default();
            let mut model = Traces::<$w, { $w / 60 }, { ($h - 192) / 3 }>::new();
            let mut full = vec![0; $pitch * $h];
            let mut parts = vec![0; $pitch * $h];
            for ids in [signals::DEFAULT, signals::FAST] {
                model.update(ids, 60);
                model.update(ids, 61);
                for (view, id) in model.data.iter().zip(ids) {
                    let mut all = Envelope::<$w>::new();
                    signals::fill(id, 61, &mut all);
                    assert!(
                        view.segments()
                            .eq(all.columns().map(|column| Segment::project(
                                column,
                                view.axis(),
                                view.span()
                            )))
                    );
                }
                let draw = |words: &mut [u32], top| {
                    let mut dst = $target::<$pitch, $h>::new(words, top).unwrap();
                    scope::render(&mut dst, &font, &model, Some(-123));
                };
                full.fill(0);
                draw(&mut full, 0);
                for rows in [$lines, 37] {
                    parts.fill(u32::MAX);
                    for (i, band) in parts.chunks_mut($pitch * rows).enumerate() {
                        draw(band, i * rows);
                    }
                    let diff = full.iter().zip(&parts).position(|(a, b)| a != b);
                    assert_eq!(diff, None, "height {}, {rows} rows, {ids:?}", $h);
                }
            }
        }};
    }
    compare!(Raster332, Ascii332, 200, 600, 120, 540);
    compare!(Raster111, Ascii6x10, 128, 720, 120, 1020);
    compare!(Raster332, Ascii332, 320, 720, 90, 1020);
    compare!(Raster111, Ascii6x10, 192, 1080, 135, 1620);
    compare!(Raster332, Ascii332, 480, 1080, 54, 1620);
}
