//! HD 30 Hz、RGB332。集計と描画を単一の M33 上で順に実行し、各処理の命令数を分けて測定する。
use super::{scope, signals};
use densebench_embedded::{
    handoff::Handoff,
    vga::{Ascii332, Raster332},
};

type Model = signals::Traces<1020, 17, 176>;
type Packet = signals::Update<17>;
const ROWS: usize = 90;
const WORDS: usize = ROWS * 320;

#[inline(never)]
fn draw(model: &Model, font: &Ascii332, n: usize, band: &mut [u32]) {
    let mut raster = Raster332::<320, 720>::new(band, n * ROWS).unwrap();
    scope::render(&mut raster, font, model, Some(322));
}

#[cfg(target_os = "none")]
#[inline(never)]
pub(super) fn profile() {
    use super::measure;
    use core::hint::black_box;
    let mut packet = Packet::new();
    let mut link = Handoff::new(&mut packet);
    let (mut tx, mut rx) = link.split();
    let font = Ascii332::default();
    let mut direct = Model::new();
    let mut model = Model::new();
    let mut band = [0; WORDS];
    for (ids, single, producer, renderer) in [
        (
            signals::DEFAULT,
            c"scope_hd_332",
            c"scope_publish",
            c"scope_draw",
        ),
        (signals::FAST, c"imu_hd_332", c"imu_publish", c"imu_draw"),
    ] {
        direct.update(ids, 0);
        model.update(ids, 0);
        for tick in 1..=60 {
            measure(single, || {
                direct.update(black_box(ids), black_box(tick));
                black_box(&direct);
            });
            measure(producer, || {
                assert!(tx.try_publish(|p| p.collect(black_box(ids), black_box(tick))));
            });
            measure(renderer, || {
                assert!(rx.try_consume(|p| model.apply(p)));
                black_box(&model);
            });
            for (label, source) in [(single, &direct), (renderer, &model)] {
                for n in 0..720 / ROWS {
                    measure(label, || {
                        draw(source, &font, n, &mut band);
                        black_box(&band);
                    });
                }
            }
        }
    }
}

#[test]
fn handoff_preserves_history_and_every_pixel() {
    let mut direct = Model::new();
    let mut split = Model::new();
    let mut packet = Packet::new();
    let mut link = Handoff::new(&mut packet);
    let (mut tx, mut rx) = link.split();
    let font = Ascii332::default();
    let mut a = vec![0; WORDS];
    let mut b = vec![u32::MAX; WORDS];
    for ids in [signals::DEFAULT, signals::FAST] {
        // Two full seconds wrap the entire ring. Include a delayed update, a gap
        // in simulated time, and the u32 wrap in addition to the steady path.
        for tick in (0..=61).chain([80, u32::MAX - 1, u32::MAX, 0, 1]) {
            direct.update(ids, tick);
            assert!(tx.try_publish(|p| {
                let previous = split.latest;
                p.collect(ids, tick);
                assert!(!rx.try_consume(|p| split.apply(p)));
                assert_eq!(split.latest, previous);
            }));
            assert!(rx.try_consume(|p| split.apply(p)));
            assert_eq!(direct.latest, split.latest);
            assert_eq!(direct.ids, split.ids);
            for (left, right) in direct.data.iter().zip(&split.data) {
                assert!(left.segments().eq(right.segments()));
            }
            for n in 0..720 / ROWS {
                draw(&direct, &font, n, &mut a);
                draw(&split, &font, n, &mut b);
                assert!(a == b, "signals {ids:?}, tick {tick}, band {n}");
            }
        }
    }
}
