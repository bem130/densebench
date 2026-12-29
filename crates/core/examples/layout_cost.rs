//! 同一のドラッグ列で境界更新と全領域の列挙を比較する。
use densebench_core::layout::{Area, Split};
use std::{hint::black_box, time::Instant};

fn run<const N: usize>() {
    let parent = black_box(Area::new(0, 0, 1920, 1080));
    let split = black_box(Split::<N>::default());
    let mut samples = [0u128; 11];
    for sample in &mut samples {
        let start = Instant::now();
        for i in 0..100_000 {
            let moved = black_box(&split).resize(parent, N / 2 - 1, i % 201 - 100);
            for pane in moved.panes(parent) {
                black_box(pane);
            }
        }
        *sample = start.elapsed().as_nanos();
    }
    samples.sort();
    println!(
        "{N} panes: {} bytes, {:.1} ns / update + layout (median)",
        size_of::<Split<N>>(),
        samples[5] as f64 / 100_000.
    );
}
fn main() {
    run::<2>();
    run::<4>();
    run::<16>();
    run::<64>();
}
