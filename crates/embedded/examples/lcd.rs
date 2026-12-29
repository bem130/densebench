//! SPI LCD への転送量の測定、画像の生成、全面描画との照合。
#![cfg_attr(target_os = "none", no_std)]
#![cfg_attr(target_os = "none", no_main)]

#[path = "lcd/bus.rs"]
mod bus;
#[cfg(target_os = "none")]
#[path = "wvga/emulator.rs"]
mod emulator;
#[path = "lcd/monitor.rs"]
mod monitor;
#[allow(dead_code)]
#[path = "wvga/signals.rs"]
mod signals;

use bus::{Bus, Dc, Delay, Spi};
use densebench_embedded::lcd::{BufferedDisplay, spi};
use embedded_graphics::{pixelcolor::Rgb565, prelude::*};
use monitor::{Action, Group, Model, Scene};

fn run<const STEP: usize, D>(bus: &Bus, panel: &mut D, labels: [&core::ffi::CStr; 2])
where
    D: DrawTarget<Color = Rgb565> + OriginDimensions,
    D::Error: core::fmt::Debug,
{
    let width = STEP * 80;
    assert_eq!(panel.size(), Size::new(width as u32, 240));
    let mut scratch = [Rgb565::BLACK; 2 * 320 * 8];
    let mut lcd = BufferedDisplay::new(
        panel,
        &mut scratch[..2 * width * 8],
        Rgb565::BLACK,
        |model: &Scene<STEP>, d| model.draw(d),
    )
    .unwrap();
    let mut model = Model::new(Group::DistancePressure);
    for (i, label) in labels.into_iter().enumerate() {
        if i == 1 {
            model = model.update(Action::SwitchSignals);
            #[cfg(test)]
            {
                lcd.present_with_damage(Scene::project(model, lcd.presented()), Scene::damage)
                    .unwrap();
                assert_frame(lcd.presented().unwrap(), bus);
            }
        }
        lcd.invalidate();
        bus.bytes.set(0);
        let first = lcd
            .present_with_damage(Scene::project(model, lcd.presented()), Scene::damage)
            .unwrap();
        assert_eq!(first.pixels, width as u32 * 240);
        assert_eq!(lcd.presented().unwrap().model(), model);
        #[cfg(test)]
        assert_frame(lcd.presented().unwrap(), bus);
        let full = bus.bytes.get();
        assert_eq!(full, first.pixels * 2 + first.rectangles * 11);
        let mut total = 0;
        let mut peak = 0;
        for tick in 1..=60 {
            let update = || {
                bus.bytes.set(0);
                model = model.update(Action::Tick);
                let transfer = lcd
                    .present_with_damage(Scene::project(model, lcd.presented()), Scene::damage)
                    .unwrap();
                let bytes = bus.bytes.get();
                assert_eq!(bytes, transfer.pixels * 2 + transfer.rectangles * 11);
                peak = peak.max(bytes);
                total += bytes;
            };
            #[cfg(target_os = "none")]
            {
                emulator::measure(label, update);
                emulator::write_count(c"lcd_bytes", bus.bytes.get());
            }
            #[cfg(not(target_os = "none"))]
            {
                let mut update = update;
                update();
            }
            #[cfg(all(not(test), not(target_os = "none")))]
            if tick == 21 {
                let mode = ["scope", "imu"][i];
                let path = format!("target/gallery/{mode}-lcd{width}-565.bin");
                std::fs::write(path, &bus.memory.borrow().pixels).unwrap();
            }
            #[cfg(test)]
            assert_frame(lcd.presented().unwrap(), bus);
            let _ = tick;
        }
        // 掃引線が右端から左端に戻る回も、転送時間だけで 1 周期を超えてはならない。
        assert!(peak * 8 * 30 < 9_375_000);
        #[cfg(not(target_os = "none"))]
        println!(
            "{} full={full} B mean={:.1} B peak={peak} B reduction={:.2}% peak bus use={:.2}%",
            label.to_str().unwrap(),
            total as f64 / 60.,
            100. - total as f64 * 100. / (60. * full as f64),
            peak as f64 * 8. * 30. * 100. / 9_375_000.
        );
        model = model.update(Action::TogglePause);
        lcd.present_with_damage(Scene::project(model, lcd.presented()), Scene::damage)
            .unwrap();
        bus.bytes.set(0);
        model = model.update(Action::Tick);
        assert_eq!(
            lcd.present_with_damage(Scene::project(model, lcd.presented()), Scene::damage)
                .unwrap()
                .pixels,
            0
        );
        assert_eq!(bus.bytes.get(), 0);
        #[cfg(test)]
        assert_frame(lcd.presented().unwrap(), bus);
        model = model.update(Action::ToggleTheme);
        lcd.present_with_damage(Scene::project(model, lcd.presented()), Scene::damage)
            .unwrap();
        #[cfg(test)]
        assert_frame(lcd.presented().unwrap(), bus);
        model = model.update(Action::ToggleTheme);
        model = model.update(Action::TogglePause);
    }
}

fn bench() {
    let mut wire = [0; 512];
    macro_rules! display {
        ($step:literal, $controller:ident, $bgr:literal, $inverted:literal, $scope:literal, $imu:literal) => {{
            let bus = Bus {
                dc: Default::default(),
                bytes: Default::default(),
                #[cfg(not(target_os = "none"))]
                memory: bus::Memory::new($step * 80).into(),
            };
            let io = spi::SpiInterface::new(Spi(&bus), Dc(&bus.dc), &mut wire);
            let mut panel = spi::$controller.builder(io).init(&mut Delay).unwrap();
            #[cfg(not(target_os = "none"))]
            bus.memory.borrow().check_setup($bgr, $inverted);
            run::<$step, _>(&bus, &mut panel, [$scope, $imu]);
        }};
    }
    display!(
        3,
        ST7789_240X240,
        false,
        true,
        c"scope_lcd240",
        c"imu_lcd240"
    );
    display!(
        4,
        ST7789_320X240,
        false,
        true,
        c"scope_lcd320",
        c"imu_lcd320"
    );
    #[cfg(test)]
    display!(
        4,
        ILI9341_320X240,
        true,
        false,
        c"scope_ili9341",
        c"imu_ili9341"
    );
}

#[cfg(not(target_os = "none"))]
fn main() {
    std::fs::create_dir_all("target/gallery").unwrap();
    bench();
}

#[cfg(test)]
fn assert_frame<const STEP: usize>(scene: &Scene<STEP>, bus: &Bus) {
    assert_eq!(Scene::project(scene.model(), None), *scene);
    struct Frame {
        width: usize,
        pixels: Vec<u8>,
    }
    impl OriginDimensions for Frame {
        fn size(&self) -> Size {
            Size::new(self.width as u32, 240)
        }
    }
    impl DrawTarget for Frame {
        type Color = Rgb565;
        type Error = core::convert::Infallible;
        fn draw_iter<I: IntoIterator<Item = Pixel<Rgb565>>>(
            &mut self,
            pixels: I,
        ) -> Result<(), Self::Error> {
            for Pixel(p, c) in pixels {
                assert!(self.bounding_box().contains(p));
                let index = 2 * (p.y as usize * self.width + p.x as usize);
                self.pixels[index..index + 2].copy_from_slice(&c.into_storage().to_be_bytes());
            }
            Ok(())
        }
    }
    let width = STEP * 80;
    let mut frame = Frame {
        width,
        pixels: vec![0; 2 * width * 240],
    };
    scene.draw(&mut frame);
    let memory = bus.memory.borrow();
    if let Some(i) = frame
        .pixels
        .iter()
        .zip(&memory.pixels)
        .position(|(a, b)| a != b)
    {
        panic!(
            "SPI pixel mismatch at ({}, {})",
            i / 2 % width,
            i / 2 / width
        );
    }
}

/// 各表示設定で 2 秒分の掃引、折り返し、停止、配色・信号切り替えを検査する。
/// 差分投影、SPI コマンドを復元した画像の双方が全面再計算と一致することを求める。
#[test]
fn spi_replay_matches_full_render_through_wrap_pause_and_theme_change() {
    bench();
}
