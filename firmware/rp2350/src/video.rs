//! Both scanout paths share the physical pins, FIFO setup and packing order.
use densebench_embedded::vga::{
    self,
    timing::{Format, Mode},
};
use embassy_rp::{
    Peri, Peripherals,
    gpio::Level,
    interrupt::typelevel::{Binding, PIO0_IRQ_0},
    peripherals::{CORE1, DMA_CH0, DMA_CH1, PIO0},
    pio::{
        Config, Direction, FifoJoin, InterruptHandler, Pin, Pio, ShiftConfig, ShiftDirection,
        StateMachine,
    },
};

pub const FORMAT: Format = if cfg!(feature = "rgb332") {
    Format::Rgb332
} else {
    Format::Rgb111
};

fn configure<const N: usize>(
    sm: &mut StateMachine<'static, PIO0, N>,
    mut cfg: Config<'static, PIO0>,
    preload: u32,
    initial: Level,
    pins: &[&Pin<'static, PIO0>],
) {
    sm.set_enable(false);
    // SET may control at most five pins. The 8-bit program blanks via MOV PINS, NULL.
    if pins.len() <= 5 {
        cfg.set_set_pins(pins);
    }
    if N == 2 {
        cfg.set_out_pins(pins);
        cfg.fifo_join = FifoJoin::TxOnly;
    }
    cfg.shift_out = ShiftConfig {
        threshold: if N == 2 && pins.len() == 3 { 30 } else { 32 },
        direction: ShiftDirection::Right,
        auto_fill: true,
    };
    sm.set_config(&cfg);
    sm.clear_fifos();
    sm.restart();
    sm.set_pins(initial, pins);
    sm.set_pin_dirs(Direction::Out, pins);
    // SAFETY: halted state machine, empty OSR and TX FIFO, autopull enabled.
    unsafe {
        sm.set_y(preload);
    }
}

pub fn prepare(
    p: Peripherals,
    irq: impl Binding<PIO0_IRQ_0, InterruptHandler<PIO0>>,
    mode: Option<Mode>,
) -> (
    Pio<'static, PIO0>,
    Peri<'static, DMA_CH0>,
    Peri<'static, DMA_CH1>,
    Peri<'static, CORE1>,
) {
    let mut video = Pio::new(p.PIO0, irq);
    #[cfg(not(feature = "rgb332"))]
    let colors = [
        video.common.make_pio_pin(p.PIN_2),
        video.common.make_pio_pin(p.PIN_3),
        video.common.make_pio_pin(p.PIN_4),
    ];
    #[cfg(feature = "rgb332")]
    let colors = [
        video.common.make_pio_pin(p.PIN_7),
        video.common.make_pio_pin(p.PIN_8),
        video.common.make_pio_pin(p.PIN_9),
        video.common.make_pio_pin(p.PIN_10),
        video.common.make_pio_pin(p.PIN_11),
        video.common.make_pio_pin(p.PIN_12),
        video.common.make_pio_pin(p.PIN_13),
        video.common.make_pio_pin(p.PIN_14),
    ];
    let h = video.common.make_pio_pin(p.PIN_5);
    let v = video.common.make_pio_pin(p.PIN_6);
    let initial_h = if mode.is_some() {
        Level::Low
    } else {
        Level::High
    };
    let (programs, y) = match mode {
        Some(m) => (m.programs(FORMAT), m.preload()),
        #[cfg(feature = "rgb332")]
        None => (vga::programs_332(), vga::PRELOAD_Y),
        #[cfg(not(feature = "rgb332"))]
        None => (vga::programs(), vga::PRELOAD_Y),
    };
    let [hs, vs, rgb] = programs.map(|prog| {
        let loaded = video.common.load_program(&prog);
        let mut cfg = Config::default();
        cfg.use_program(&loaded, &[]);
        cfg
    });
    configure(&mut video.sm0, hs, y[0], initial_h, &[&h]);
    configure(&mut video.sm1, vs, y[1], Level::Low, &[&v]);
    configure(&mut video.sm2, rgb, y[2], Level::Low, &colors.each_ref());
    (video, p.DMA_CH0, p.DMA_CH1, p.CORE1)
}
