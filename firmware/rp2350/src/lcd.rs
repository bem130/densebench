//! RP2350 SPI1、4 線式 LCD、RGB565。Core 0 で集計と部分転送を実行する。
#![no_std]
#![no_main]

use core::sync::atomic::{AtomicU32, Ordering::Relaxed};
use cortex_m::{delay::Delay, peripheral::DWT};
use cortex_m_rt::entry;
use densebench_embedded::lcd::{BufferedDisplay, spi};
use embassy_rp::{
    clocks, config,
    gpio::{Input, Level, Output, Pull},
    spi::{Config, Spi},
};
use embedded_graphics::{pixelcolor::Rgb565, prelude::*};
use embedded_hal_bus::spi::ExclusiveDevice;
use panic_halt as _;
use static_cell::ConstStaticCell;

#[path = "../../../crates/embedded/examples/lcd/monitor.rs"]
mod monitor;
#[allow(dead_code)]
#[path = "../../../crates/embedded/examples/wvga/signals.rs"]
mod signals;

const STEP: usize = if cfg!(feature = "lcd-wide") { 4 } else { 3 };
const WIDTH: usize = STEP * 80;
const PIXELS: usize = 2 * WIDTH * 8;
const HZ: u32 = 150_000_000;
const INTERVAL: u32 = HZ / 30;
static SCRATCH: ConstStaticCell<[Rgb565; PIXELS]> = ConstStaticCell::new([Rgb565::BLACK; PIXELS]);

// SWD で参照する。初回の全画面転送と停止中の待機は集計から除く。
#[unsafe(no_mangle)]
static LCD_FRAMES: AtomicU32 = AtomicU32::new(0);
#[unsafe(no_mangle)]
static LCD_CYCLES: AtomicU32 = AtomicU32::new(0);
#[unsafe(no_mangle)]
static LCD_MAX_CYCLES: AtomicU32 = AtomicU32::new(0);
#[unsafe(no_mangle)]
static LCD_PIXELS: AtomicU32 = AtomicU32::new(0);
#[unsafe(no_mangle)]
static LCD_WINDOWS: AtomicU32 = AtomicU32::new(0);
#[unsafe(no_mangle)]
static LCD_OVER_BUDGET: AtomicU32 = AtomicU32::new(0);
#[unsafe(no_mangle)]
static LCD_ERRORS: AtomicU32 = AtomicU32::new(0);

#[entry]
fn main() -> ! {
    let clocks = clocks::ClockConfig::system_freq(HZ).unwrap();
    let p = embassy_rp::init(config::Config::new(clocks));
    assert_eq!(clocks::clk_sys_freq(), HZ);
    assert_eq!(clocks::clk_peri_freq(), HZ);
    let mut core = cortex_m::Peripherals::take().unwrap();
    core.DCB.enable_trace();
    core.DWT.enable_cycle_counter();
    let mut delay = Delay::new(core.SYST, HZ);

    let mut backlight = Output::new(p.PIN_13, Level::Low);
    let cs = Output::new(p.PIN_9, Level::High);
    let dc = Output::new(p.PIN_8, Level::Low);
    let rst = Output::new(p.PIN_12, Level::High);
    let select = Input::new(p.PIN_15, Pull::Up);
    let pause = Input::new(p.PIN_17, Pull::Up);
    #[cfg(all(feature = "lcd-wide", not(feature = "ili9341")))]
    let theme = Input::new(p.PIN_2, Pull::Up);
    #[cfg(any(not(feature = "lcd-wide"), feature = "ili9341"))]
    let theme = Input::new(p.PIN_19, Pull::Up);
    let mut cfg = Config::default();
    cfg.frequency = HZ / 16;
    let bus = Spi::new_blocking_txonly(p.SPI1, p.PIN_10, p.PIN_11, cfg);
    let device = ExclusiveDevice::new_no_delay(bus, cs).unwrap();
    let mut wire = [0; 512];
    let io = spi::SpiInterface::new(device, dc, &mut wire);
    #[cfg(not(feature = "lcd-wide"))]
    let builder = spi::ST7789_240X240.builder(io);
    #[cfg(all(feature = "lcd-wide", not(feature = "ili9341")))]
    let builder = spi::ST7789_320X240.builder(io);
    #[cfg(feature = "ili9341")]
    let builder = spi::ILI9341_320X240.builder(io);
    let mut panel = builder.reset_pin(rst).init(&mut delay).unwrap();
    assert_eq!(panel.size(), Size::new(WIDTH as u32, 240));
    let mut lcd = BufferedDisplay::new(
        &mut panel,
        SCRATCH.take(),
        Rgb565::BLACK,
        |model: &monitor::Scene<STEP>, d| model.draw(d),
    )
    .unwrap();
    use monitor::{Action, Group, Model, Scene};
    let mut model = Model::new(if cfg!(feature = "imu") {
        Group::Acceleration
    } else {
        Group::DistancePressure
    });
    let mut last = 0;
    let mut ready = false;
    loop {
        let start = DWT::cycle_count();
        let buttons = u8::from(select.is_low())
            | u8::from(pause.is_low()) << 1
            | u8::from(theme.is_low()) << 2;
        let pressed = buttons & !last;
        last = buttons;
        if pressed & 1 != 0 {
            model = model.update(Action::SwitchSignals);
        }
        if pressed & 2 != 0 {
            model = model.update(Action::TogglePause);
        }
        if pressed & 4 != 0 {
            model = model.update(Action::ToggleTheme);
        }
        if ready {
            model = model.update(Action::Tick);
        }
        if lcd.presented().map(Scene::model) != Some(model) {
            match lcd.present_with_damage(Scene::project(model, lcd.presented()), Scene::damage) {
                Ok(transfer) => {
                    let cycles = DWT::cycle_count().wrapping_sub(start);
                    if ready {
                        LCD_CYCLES.store(cycles, Relaxed);
                        LCD_MAX_CYCLES.fetch_max(cycles, Relaxed);
                        LCD_PIXELS.store(transfer.pixels, Relaxed);
                        LCD_WINDOWS.store(transfer.rectangles, Relaxed);
                        LCD_FRAMES.fetch_add(1, Relaxed);
                        if cycles > INTERVAL {
                            LCD_OVER_BUDGET.fetch_add(1, Relaxed);
                        }
                    } else {
                        backlight.set_high();
                        ready = true;
                    }
                }
                Err(_) => {
                    LCD_ERRORS.fetch_add(1, Relaxed);
                }
            }
        }
        let elapsed = DWT::cycle_count().wrapping_sub(start);
        delay.delay_us(INTERVAL.saturating_sub(elapsed) / (HZ / 1_000_000));
    }
}
