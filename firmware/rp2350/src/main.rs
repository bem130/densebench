#![no_std]
#![no_main]

use core::{
    cell::RefCell,
    num::{NonZeroU8, NonZeroU32},
    sync::atomic::{AtomicU32, Ordering},
};
use cortex_m::{asm, peripheral::DWT};
use cortex_m_rt::entry;
use critical_section::Mutex;
#[cfg(feature = "scope")]
use densebench_embedded::vga::spare_tenths;
#[cfg(not(feature = "rgb332"))]
use densebench_embedded::vga::{Ascii6x10 as Font, WORDS, Wvga};
#[cfg(feature = "rgb332")]
use densebench_embedded::vga::{Ascii332 as Font, Band332, HEIGHT, WORDS_332};
use densebench_embedded::{scanout::Scanout, vga::FRAME_CYCLES};
use embassy_rp::{
    bind_interrupts, dma,
    executor::InterruptExecutor,
    interrupt::{self, InterruptExt, Priority},
    peripherals::{DMA_CH0, PIO0},
    pio::{self, Pio, PioBatch},
};
use panic_halt as _;
use static_cell::ConstStaticCell;

#[cfg(feature = "rgb332")]
const BANDS: usize = 8;
#[cfg(feature = "rgb332")]
const WORDS: usize = WORDS_332 / BANDS;
#[cfg(not(feature = "rgb332"))]
const BANDS: usize = 1;
const INTERVAL: u8 = if cfg!(feature = "scope") { 2 } else { 1 };
const BUDGET: NonZeroU32 = NonZeroU32::new(FRAME_CYCLES * INTERVAL as u32).unwrap();

type Frame = &'static mut [u32; WORDS];
type Queue = Scanout<Frame, BANDS>;
static FIRST: ConstStaticCell<[[u32; WORDS]; BANDS]> = ConstStaticCell::new([[0; WORDS]; BANDS]);
static SECOND: ConstStaticCell<[u32; WORDS]> = ConstStaticCell::new([0; WORDS]);
static EXCHANGE: Mutex<RefCell<Option<Queue>>> = Mutex::new(RefCell::new(None));
static EXECUTOR: InterruptExecutor = InterruptExecutor::new();

fn with_queue<T>(f: impl FnOnce(&mut Queue) -> T) -> T {
    critical_section::with(|cs| f(EXCHANGE.borrow(cs).borrow_mut().as_mut().unwrap()))
}

// Readable over SWD. Counts refer to completed DMA transfers, not monitor sync.
#[unsafe(no_mangle)]
static TRANSFERS: AtomicU32 = AtomicU32::new(0);
#[unsafe(no_mangle)]
static REPEATS: AtomicU32 = AtomicU32::new(0);
#[unsafe(no_mangle)]
static STALLS: AtomicU32 = AtomicU32::new(0);
#[unsafe(no_mangle)]
static DRAW_CYCLES: AtomicU32 = AtomicU32::new(0);
#[unsafe(no_mangle)]
static MAX_DRAW_CYCLES: AtomicU32 = AtomicU32::new(0);
#[unsafe(no_mangle)]
static MAX_BAND_CYCLES: AtomicU32 = AtomicU32::new(0);
#[unsafe(no_mangle)]
static MAX_REARM_CYCLES: AtomicU32 = AtomicU32::new(0);
#[unsafe(no_mangle)]
static OVER_BUDGET: AtomicU32 = AtomicU32::new(0);

bind_interrupts!(struct Irqs {
    PIO0_IRQ_0 => pio::InterruptHandler<PIO0>;
    DMA_IRQ_0 => dma::InterruptHandler<DMA_CH0>;
});

#[cortex_m_rt::interrupt]
fn SWI_IRQ_0() {
    // SAFETY: only EXECUTOR.start enables SWI_IRQ_0, after initialization.
    unsafe { EXECUTOR.on_interrupt() };
}

mod video;

#[embassy_executor::task]
async fn scan(mut pio: Pio<'static, PIO0>, mut dma: dma::Channel<'static>, mut front: Frame) {
    let mut batch = PioBatch::new();
    batch.set_enable(&mut pio.sm0, true);
    batch.set_enable(&mut pio.sm1, true);
    batch.set_enable(&mut pio.sm2, true);
    let mut start = Some(batch);
    pio.irq_flags.clear_all(3);
    let _ = pio.sm2.tx().stalled();
    let mut rearm = None;
    loop {
        // dma_push starts the transfer synchronously, before the PIO clock is started.
        let transfer = pio.sm2.tx().dma_push(&mut dma, &front[..], false);
        if let Some(mut batch) = start.take() {
            batch.execute();
        }
        if let Some(begin) = rearm {
            MAX_REARM_CYCLES.fetch_max(DWT::cycle_count().wrapping_sub(begin), Ordering::Relaxed);
        }
        transfer.await;
        rearm = Some(DWT::cycle_count());
        let next = with_queue(|q| q.complete(front));
        front = next.source;
        if next.frame_end {
            TRANSFERS.fetch_add(1, Ordering::Relaxed);
        }
        if pio.sm2.tx().stalled() {
            STALLS.fetch_add(1, Ordering::Relaxed);
        }
        if next.released {
            asm::sev();
        }
        if next.missed {
            REPEATS.fetch_add(1, Ordering::Relaxed);
        }
    }
}

#[cfg(feature = "scope")]
#[path = "../../../crates/embedded/examples/wvga/scope.rs"]
mod scope;
#[cfg(feature = "scope")]
#[allow(dead_code)]
#[path = "../../../crates/embedded/examples/wvga/signals.rs"]
mod signals;
#[path = "../../../crates/embedded/examples/wvga/trace.rs"]
#[cfg_attr(feature = "scope", allow(dead_code))]
mod trace;

struct Scene {
    font: Font,
    #[cfg(feature = "scope")]
    scope: signals::Scope,
    #[cfg(feature = "scope")]
    spare: Option<i32>,
    #[cfg(not(feature = "scope"))]
    stats: [u32; 5],
    #[cfg(not(feature = "scope"))]
    frame: u32,
}

impl Scene {
    fn new() -> Self {
        Self {
            font: Font::default(),
            #[cfg(feature = "scope")]
            scope: signals::Scope::new(),
            #[cfg(feature = "scope")]
            spare: None,
            #[cfg(not(feature = "scope"))]
            stats: [0; 5],
            #[cfg(not(feature = "scope"))]
            frame: 0,
        }
    }
    fn update(&mut self, frame: u32) {
        #[cfg(feature = "scope")]
        {
            let ids = if cfg!(feature = "imu") {
                signals::FAST
            } else {
                signals::DEFAULT
            };
            self.scope.update(ids, frame);
            let previous = DRAW_CYCLES.load(Ordering::Relaxed);
            self.spare = (previous != 0).then(|| spare_tenths(previous, BUDGET) as i32);
        }
        #[cfg(not(feature = "scope"))]
        {
            self.frame = frame % 2400;
            self.stats = [
                &TRANSFERS,
                &REPEATS,
                &STALLS,
                &DRAW_CYCLES,
                &MAX_DRAW_CYCLES,
            ]
            .map(|counter| counter.load(Ordering::Relaxed));
        }
    }
    fn draw(&self, words: &mut [u32; WORDS], band: usize) {
        #[cfg(feature = "rgb332")]
        let mut screen = Band332::new(words, band * (HEIGHT / BANDS)).unwrap();
        #[cfg(not(feature = "rgb332"))]
        let mut screen = {
            debug_assert_eq!(band, 0);
            Wvga(words)
        };
        #[cfg(feature = "scope")]
        scope::render(&mut screen, &self.font, &self.scope, self.spare);
        #[cfg(not(feature = "scope"))]
        trace::render(&mut screen, &self.font, self.frame, self.stats);
    }
}

#[entry]
fn main() -> ! {
    let p = embassy_rp::init(Default::default());
    let mut core = cortex_m::Peripherals::take().unwrap();
    core.DCB.enable_trace();
    core.DWT.enable_cycle_counter();
    let (video, ch, _, _) = video::prepare(p, Irqs, None);
    let channel = dma::Channel::new(ch, Irqs);
    let front = FIRST.take().each_mut();
    let mut back = SECOND.take();
    let mut scene = Scene::new();
    scene.update(0);
    let mut front = front;
    for (i, words) in front.iter_mut().enumerate() {
        scene.draw(words, i);
    }
    let (queue, source) = Scanout::start(front, NonZeroU8::new(INTERVAL).unwrap());
    critical_section::with(|cs| *EXCHANGE.borrow(cs).borrow_mut() = Some(queue));
    interrupt::DMA_IRQ_0.set_priority(Priority::P1);
    interrupt::SWI_IRQ_0.set_priority(Priority::P2);
    EXECUTOR
        .start(interrupt::SWI_IRQ_0)
        .spawn(scan(video, channel, source).unwrap());
    let mut frame = 1u32;
    loop {
        let start = DWT::cycle_count();
        scene.update(frame);
        let mut cycles = DWT::cycle_count().wrapping_sub(start);
        for i in 0..BANDS {
            let start = DWT::cycle_count();
            scene.draw(back, i);
            let elapsed = DWT::cycle_count().wrapping_sub(start);
            MAX_BAND_CYCLES.fetch_max(elapsed, Ordering::Relaxed);
            cycles = cycles.saturating_add(elapsed);
            with_queue(|q| assert!(q.submit(i, back).is_ok()));
            back = loop {
                if let Some(next) = with_queue(Queue::acquire) {
                    break next;
                }
                asm::wfe();
            };
        }
        DRAW_CYCLES.store(cycles, Ordering::Relaxed);
        MAX_DRAW_CYCLES.fetch_max(cycles, Ordering::Relaxed);
        if cycles > BUDGET.get() {
            OVER_BUDGET.fetch_add(1, Ordering::Relaxed);
        }
        frame = frame.wrapping_add(1);
    }
}
