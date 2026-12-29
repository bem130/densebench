//! 128×64 のモノクロ表示。ホストでは端末に出力し、ベアメタルではリンクを検査する。
#![cfg_attr(target_os = "none", no_std)]
#![cfg_attr(target_os = "none", no_main)]

use densebench_embedded::{Bar, DecimalPlaces, Drag, Palette, Slider, Touch};
use embedded_graphics::{
    framebuffer::Framebuffer,
    pixelcolor::{
        BinaryColor,
        raw::{LittleEndian, RawU1},
    },
    prelude::*,
    primitives::Rectangle,
};

type Screen = Framebuffer<BinaryColor, RawU1, LittleEndian, 128, 64, 1024>;

fn panel(screen: &mut Screen, steps: i32, x: i32) {
    let row = |y| {
        Bar::new(
            Rectangle::new(Point::new(0, y), Size::new(128, 16)),
            Palette::MONO,
        )
        .unwrap()
    };
    let gain = row(0).with_decimals(DecimalPlaces::new(2).unwrap());
    let state = Slider::new(-100, 100, 0).unwrap();
    let old = gain.view(state);
    old.draw(screen).unwrap();
    gain.view(state.advance(steps))
        .draw_changes(&old, screen)
        .unwrap();

    let count = Slider::new(1, 6, 2).unwrap();
    let mut drag = Drag::default();
    let mut value = count;
    for event in [
        Touch::Down(Point::new(40, 24)),
        Touch::Up(Point::new(x, 24)),
    ] {
        if let Some(next) = drag.handle(&row(16).view(value), event) {
            value = next;
        }
    }
    row(16).view(value).draw(screen).unwrap();
    row(32)
        .view(Slider::new(0, 1000, 750).unwrap())
        .draw(screen)
        .unwrap();
    row(48)
        .view(Slider::new(0, 10, 10).unwrap())
        .draw(screen)
        .unwrap();
}

#[cfg(not(target_os = "none"))]
fn main() {
    use embedded_graphics::image::GetPixel;
    let mut screen = Screen::new();
    panel(&mut screen, -25, 85);
    for y in (0..64).step_by(2) {
        for x in 0..128 {
            let pixel = |y| screen.pixel(Point::new(x, y)) == Some(BinaryColor::On);
            print!(
                "{}",
                [' ', '▀', '▄', '█'][pixel(y) as usize + 2 * pixel(y + 1) as usize]
            );
        }
        println!();
    }
}

// Board-independent link check only. A board application supplies its own entry point and driver.
#[cfg(target_os = "none")]
#[unsafe(no_mangle)]
pub extern "C" fn _start() -> ! {
    let mut screen = Screen::new();
    panel(
        &mut screen,
        core::hint::black_box(-25),
        core::hint::black_box(85),
    );
    core::hint::black_box(&screen);
    loop {
        core::hint::spin_loop();
    }
}

#[cfg(target_os = "none")]
#[panic_handler]
fn panic(_: &core::panic::PanicInfo) -> ! {
    loop {
        core::hint::spin_loop();
    }
}
