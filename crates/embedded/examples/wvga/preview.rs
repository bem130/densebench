//! Web、GPUI、egui の比較用。画面の構成と集約処理は実機向けの描画例と共有する。
#[path = "scope.rs"]
pub mod scope;
#[allow(dead_code)]
#[path = "signals.rs"]
pub mod signals;
#[path = "trace.rs"]
pub mod trace;

use densebench_embedded::{
    Area,
    record::{Primitive, Recorder},
};
use embedded_graphics::{pixelcolor::Rgb888, prelude::*};

impl<F: FnMut(Primitive<&str>)> trace::Display for Recorder<F> {
    type Font = ();
    fn ink(index: u8) -> Rgb888 {
        let [r, g, b] = [
            [0, 0, 0],
            [255, 76, 97],
            [152, 231, 107],
            [255, 185, 74],
            [20, 52, 84],
            [227, 110, 245],
            [71, 205, 255],
            [238, 238, 238],
            [18, 25, 32],
            [18, 47, 72],
            [24, 38, 39],
            [65, 79, 90],
        ][index as usize];
        Rgb888::new(r, g, b)
    }
    fn label(&mut self, _: &(), origin: Point, right: u16, text: &str, color: Rgb888) {
        let width = right.saturating_sub(origin.x as u16);
        self.label(Area::new(origin.x, origin.y, width, 10), color, text);
    }
}

#[derive(Clone, Copy)]
pub enum Screen {
    Scope,
    Imu,
    Trace,
}

impl Screen {
    pub fn draw(self, model: &mut signals::Scope, tick: u32, emit: impl FnMut(Primitive<&str>)) {
        let mut target = Recorder::new(800, 480, emit);
        if matches!(self, Self::Trace) {
            trace::render(
                &mut target,
                &(),
                (tick % 2400 + 40) % 2400,
                [127, 1, 0, 821423, 830245],
            );
        } else {
            let ids = if matches!(self, Self::Imu) {
                signals::FAST
            } else {
                signals::DEFAULT
            };
            model.update(ids, tick);
            scope::render(&mut target, &(), model, None);
        }
    }
}
