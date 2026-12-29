//! Strip rendering for displays larger than SRAM. Never allocate an entire frame.
#![no_std]
#![no_main]

use core::{
    cell::RefCell,
    num::NonZeroU32,
    sync::atomic::{AtomicU32, Ordering::Relaxed},
};
use cortex_m::{asm, peripheral::DWT};
use cortex_m_rt::entry;
use critical_section::Mutex;
#[cfg(not(feature = "rgb332"))]
use densebench_embedded::vga::{Ascii6x10 as Font, Raster111 as Raster};
#[cfg(feature = "rgb332")]
use densebench_embedded::vga::{Ascii332 as Font, Raster332 as Raster};
use densebench_embedded::{
    scanout::BandStream,
    vga::{spare_tenths, timing::Mode},
};
use embassy_rp::{
    Peri, bind_interrupts, clocks, config,
    interrupt::{self, InterruptExt, Priority},
    pac::{
        DMA,
        dma::{
            regs::CtrlTrig,
            vals::{DataSize, TreqSel},
        },
    },
    peripherals::{DMA_CH0, DMA_CH1, PIO0},
    pio::{self, PioBatch},
};
use panic_halt as _;
use static_cell::ConstStaticCell;

#[path = "../../../crates/embedded/examples/wvga/scope.rs"]
mod scope;
#[allow(dead_code)]
#[path = "../../../crates/embedded/examples/wvga/signals.rs"]
mod signals;
#[allow(dead_code)]
#[path = "../../../crates/embedded/examples/wvga/trace.rs"]
mod trace;
mod video;
#[cfg(feature = "multicore")]
mod worker;

const MODE: Mode = if cfg!(feature = "svga") {
    Mode::Svga60
} else if cfg!(feature = "hd30") {
    Mode::Hd30
} else if cfg!(feature = "hd") {
    Mode::Hd60
} else {
    Mode::FullHd30
};
const WIDTH: usize = MODE.horizontal()[0] as usize;
const HEIGHT: usize = MODE.vertical()[0] as usize;
const PITCH: usize = WIDTH / video::FORMAT.pixels_per_word();
const ROWS: usize = match (MODE, cfg!(feature = "rgb332")) {
    (Mode::Svga60, _) => 120,
    (Mode::Hd60 | Mode::Hd30, false) => 120,
    (Mode::Hd60 | Mode::Hd30, true) => 90,
    (Mode::FullHd30, false) => 135,
    (Mode::FullHd30, true) => 54,
};
const POOL: usize = match MODE {
    Mode::Hd30 => 3,
    _ => 4,
};
const WORDS: usize = ROWS * PITCH;
const BANDS: usize = HEIGHT / ROWS;
const COLUMNS: usize = if WIDTH == 1920 { 1620 } else { WIDTH - 260 };
const INTERVAL: u32 = match MODE {
    Mode::Svga60 | Mode::Hd60 => 2,
    Mode::Hd30 | Mode::FullHd30 => 1,
};
const BUDGET: NonZeroU32 = NonZeroU32::new(MODE.frame_cycles()).unwrap();
const IDS: [usize; 3] = if cfg!(feature = "imu") {
    signals::FAST
} else {
    signals::DEFAULT
};
const _: () =
    assert!(HEIGHT.is_multiple_of(ROWS) && WIDTH.is_multiple_of(video::FORMAT.pixels_per_word()));

type Model = signals::Traces<COLUMNS, { COLUMNS / 60 }, { (HEIGHT as u16 - 192) / 3 }>;
type Frame = &'static mut [u32; WORDS];
type Queue = BandStream<Frame, POOL>;
static STORAGE: ConstStaticCell<[[u32; WORDS]; POOL]> = ConstStaticCell::new([[0; WORDS]; POOL]);
static MODEL: ConstStaticCell<Model> = ConstStaticCell::new(Model::new());
static SCAN: Mutex<RefCell<Option<Scan>>> = Mutex::new(RefCell::new(None));

// Readable over SWD. Counts refer to the stream of bands, not monitor sync.
#[unsafe(no_mangle)]
static TRANSFERS: AtomicU32 = AtomicU32::new(0);
#[unsafe(no_mangle)]
static BLANKED_FRAMES: AtomicU32 = AtomicU32::new(0);
#[unsafe(no_mangle)]
static DMA_FAULTS: AtomicU32 = AtomicU32::new(0);
#[unsafe(no_mangle)]
static STALLS: AtomicU32 = AtomicU32::new(0);
#[unsafe(no_mangle)]
static DRAW_CYCLES: AtomicU32 = AtomicU32::new(0);
#[unsafe(no_mangle)]
static MAX_DRAW_CYCLES: AtomicU32 = AtomicU32::new(0);
#[unsafe(no_mangle)]
static MAX_BAND_CYCLES: AtomicU32 = AtomicU32::new(0);
#[unsafe(no_mangle)]
static OVER_BUDGET: AtomicU32 = AtomicU32::new(0);

bind_interrupts!(struct Irqs {
    PIO0_IRQ_0 => pio::InterruptHandler<PIO0>;
});

// CH0 alone uses the PIO TX DREQ. On completion it starts CH1, which copies the
// next descriptor to CH0's AL1 registers. The last word triggers the new band.
// If software never rearms CH1, its next four reads return the null descriptor.
static DESCRIPTOR: [AtomicU32; 8] = [const { AtomicU32::new(0) }; 8];
static BLACK: AtomicU32 = AtomicU32::new(0);

struct Scan {
    queue: Queue,
    current: usize,
    band: usize,
    tx: u32,
    request: TreqSel,
}

fn with_scan<T>(f: impl FnOnce(&mut Scan) -> T) -> T {
    critical_section::with(|cs| f(SCAN.borrow(cs).borrow_mut().as_mut().unwrap()))
}

impl Scan {
    fn descriptor(&self, slot: usize) -> [u32; 4] {
        let buffer = self.queue.source(slot);
        let mut ctrl = CtrlTrig::default();
        ctrl.set_en(true);
        ctrl.set_high_priority(true);
        ctrl.set_data_size(DataSize::SIZE_WORD);
        ctrl.set_incr_read(buffer.is_some());
        ctrl.set_treq_sel(self.request);
        ctrl.set_chain_to(1);
        let address = buffer.map_or(BLACK.as_ptr() as u32, |b| b.as_ptr() as u32);
        [ctrl.0, address, self.tx, WORDS as u32]
    }

    fn arm(&self) {
        for (word, data) in DESCRIPTOR.iter().zip(self.descriptor(self.current ^ 1)) {
            word.store(data, Relaxed);
        }
        // Publish the entire descriptor, including writes to the rendered band,
        // before allowing the control channel to point at it.
        asm::dmb();
        DMA.ch(1)
            .read_addr()
            .write_value(DESCRIPTOR.as_ptr() as u32);
    }

    fn start(&self, _data: Peri<'static, DMA_CH0>, _control: Peri<'static, DMA_CH1>) {
        let data = DMA.ch(0);
        let control = DMA.ch(1);
        let [ctrl, addr, tx, count] = self.descriptor(0);
        data.al1_ctrl().write_value(ctrl);
        data.read_addr().write_value(addr);
        data.write_addr().write_value(tx);
        data.trans_count().write(|r| r.set_count(count));

        let mut config = CtrlTrig::default();
        config.set_data_size(DataSize::SIZE_WORD);
        config.set_high_priority(true);
        config.set_incr_read(true);
        config.set_incr_write(true);
        config.set_ring_sel(true);
        config.set_ring_size(4); // 16-byte write address wrap at CH0 AL1_CTRL.
        config.set_treq_sel(TreqSel::PERMANENT);
        config.set_chain_to(1); // CH1 has no outgoing chain.
        config.set_en(true);
        control.al1_ctrl().write_value(config.0);
        control
            .write_addr()
            .write_value(data.al1_ctrl().as_ptr() as u32);
        control.trans_count().write(|r| r.set_count(4));
        self.arm();
        DMA.ints(0).write_value(2);
        DMA.inte(0).write_value(2);
        DMA.multi_chan_trigger()
            .write(|r| r.set_multi_chan_trigger(1));
    }

    fn complete(&mut self) {
        let data = DMA.ch(0);
        let control = DMA.ch(1);
        // Observe the final control write before reusing the previous source.
        asm::dmb();
        if control.ctrl_trig().read().ahb_error()
            || data.ctrl_trig().read().ahb_error()
            || control.read_addr().read() != DESCRIPTOR.as_ptr() as u32 + 16
            || !data.ctrl_trig().read().busy()
            || data.trans_count().read().count() < 256
        {
            // A late control interrupt must never expose stale memory to DMA.
            // The following null descriptor terminates the chain.
            DMA.inte(0).write_value(0);
            DMA_FAULTS.fetch_add(1, Relaxed);
            return;
        }
        if self.queue.complete(self.current) {
            BLANKED_FRAMES.fetch_add(1, Relaxed);
        }
        self.current ^= 1;
        self.arm();
        self.band += 1;
        if self.band == BANDS {
            self.band = 0;
            TRANSFERS.fetch_add(1, Relaxed);
        }
    }
}

#[cortex_m_rt::interrupt]
fn DMA_IRQ_0() {
    if DMA.ints(0).read() & 2 != 0 {
        DMA.ints(0).write_value(2);
        with_scan(Scan::complete);
        asm::sev();
    }
}

fn draw(model: &Model, font: &Font, dst: &mut [u32], band: usize, spare: Option<i32>) {
    let mut raster = Raster::<PITCH, HEIGHT>::new(dst, band * ROWS).unwrap();
    scope::render(&mut raster, font, model, spare);
}

#[entry]
fn main() -> ! {
    let clocks = clocks::ClockConfig::system_freq(MODE.system_hz()).unwrap();
    let p = embassy_rp::init(config::Config::new(clocks));
    assert_eq!(clocks::clk_sys_freq(), MODE.system_hz());
    let mut core = cortex_m::Peripherals::take().unwrap();
    core.DCB.enable_trace();
    core.DWT.enable_cycle_counter();
    let (mut pio, data, control, _core1) = video::prepare(p, Irqs, Some(MODE));
    let font = Font::default();
    let model = MODEL.take();
    model.update(IDS, 0);
    #[cfg(feature = "multicore")]
    let mut updates = worker::start(_core1);
    let mut initial = STORAGE.take().each_mut();
    for (n, dst) in initial.iter_mut().enumerate() {
        draw(model, &font, &mut dst[..], n, None);
    }
    let scan = Scan {
        queue: BandStream::new(initial, BANDS),
        current: 0,
        band: 0,
        tx: pio.sm2.tx_fifo_ptr() as u32,
        request: pio.sm2.tx_treq(),
    };
    critical_section::with(|cs| *SCAN.borrow(cs).borrow_mut() = Some(scan));
    pio.irq_flags.clear_all(3);
    let _ = pio.sm2.tx().stalled();
    interrupt::DMA_IRQ_0.set_priority(Priority::P1);
    with_scan(|s| s.start(data, control));
    // SAFETY: DMA_IRQ_0 only observes CH1. Both slots and the queue are initialized.
    unsafe { interrupt::DMA_IRQ_0.enable() };
    let mut batch = PioBatch::new();
    batch.set_enable(&mut pio.sm0, true);
    batch.set_enable(&mut pio.sm1, true);
    batch.set_enable(&mut pio.sm2, true);
    batch.execute();

    let mut band = POOL;
    let mut frame = 0u32;
    let mut total = 0u32;
    let mut spare = None;
    loop {
        let buffer = loop {
            if let Some(dst) = with_scan(|s| s.queue.acquire()) {
                break dst;
            }
            asm::wfe();
        };
        let start = DWT::cycle_count();
        if band == 0 && frame.is_multiple_of(INTERVAL) {
            #[cfg(not(feature = "multicore"))]
            model.update(IDS, frame / INTERVAL);
            #[cfg(feature = "multicore")]
            worker::apply(&mut updates, model);
        }
        draw(model, &font, buffer, band, spare);
        let elapsed = DWT::cycle_count().wrapping_sub(start);
        with_scan(|s| assert!(s.queue.submit(buffer).is_ok()));
        total = total.saturating_add(elapsed);
        MAX_BAND_CYCLES.fetch_max(elapsed, Relaxed);
        if pio.sm2.tx().stalled() {
            STALLS.fetch_add(1, Relaxed);
        }
        band += 1;
        if band == BANDS {
            // The initial frame was partially rendered before scanout.
            if frame != 0 {
                DRAW_CYCLES.store(total, Relaxed);
                MAX_DRAW_CYCLES.fetch_max(total, Relaxed);
                spare = Some(spare_tenths(total, BUDGET) as i32);
                if total > BUDGET.get() {
                    OVER_BUDGET.fetch_add(1, Relaxed);
                }
            }
            total = 0;
            frame = frame.wrapping_add(1);
            band = 0;
        }
    }
}
