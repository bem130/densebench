//! Core 1 produces one simulated 1/30 s update ahead of the renderer.
use super::{COLUMNS, IDS, Model, signals};
use core::sync::atomic::{AtomicU32, Ordering::Relaxed};
use cortex_m::{asm, peripheral::DWT};
use densebench_embedded::handoff::{Handoff, Receiver};
use embassy_rp::{
    Peri,
    multicore::{Stack, spawn_core1},
    peripherals::CORE1,
};
use static_cell::{ConstStaticCell, StaticCell};

type Packet = signals::Update<{ COLUMNS / 60 }>;
pub type Updates = Receiver<'static, 'static, Packet>;
static STACK: ConstStaticCell<Stack<8192>> = ConstStaticCell::new(Stack::new());
static PACKET: ConstStaticCell<Packet> = ConstStaticCell::new(Packet::new());
static LINK: StaticCell<Handoff<'static, Packet>> = StaticCell::new();

// SWD diagnostics. Each counter has one writer. Processing excludes sleep.
#[unsafe(no_mangle)]
static PROCESS_CYCLES: AtomicU32 = AtomicU32::new(0);
#[unsafe(no_mangle)]
static MAX_PROCESS_CYCLES: AtomicU32 = AtomicU32::new(0);
#[unsafe(no_mangle)]
static PUBLISHED_UPDATES: AtomicU32 = AtomicU32::new(0);
#[unsafe(no_mangle)]
static APPLIED_UPDATES: AtomicU32 = AtomicU32::new(0);
#[unsafe(no_mangle)]
static REUSED_UPDATES: AtomicU32 = AtomicU32::new(0);
#[unsafe(no_mangle)]
static MAX_APPLY_CYCLES: AtomicU32 = AtomicU32::new(0);

pub fn start(core1: Peri<'static, CORE1>) -> Updates {
    let (mut tx, rx) = LINK.init(Handoff::new(PACKET.take())).split();
    spawn_core1(core1, STACK.take(), move || {
        // SAFETY: Core 0 has completed Peripherals::take before spawn. Only this
        // entry point accesses the core-local DCB and DWT of core 1.
        let mut core = unsafe { cortex_m::Peripherals::steal() };
        core.DCB.enable_trace();
        core.DWT.enable_cycle_counter();
        let mut tick = 1u32;
        loop {
            let start = DWT::cycle_count();
            if tx.try_publish(|packet| packet.collect(IDS, tick)) {
                let elapsed = DWT::cycle_count().wrapping_sub(start);
                PROCESS_CYCLES.store(elapsed, Relaxed);
                MAX_PROCESS_CYCLES.fetch_max(elapsed, Relaxed);
                PUBLISHED_UPDATES.fetch_add(1, Relaxed);
                tick = tick.wrapping_add(1);
            } else {
                // Only the simulated producer is paced by the consumer. A sensor
                // driver should continue to drain its peripheral independently.
                asm::wfe();
            }
        }
    });
    rx
}

pub fn apply(rx: &mut Updates, model: &mut Model) {
    let start = DWT::cycle_count();
    if rx.try_consume(|packet| model.apply(packet)) {
        // Complete the release before signalling a possibly sleeping producer.
        asm::dsb();
        asm::sev();
        MAX_APPLY_CYCLES.fetch_max(DWT::cycle_count().wrapping_sub(start), Relaxed);
        APPLIED_UPDATES.fetch_add(1, Relaxed);
    } else {
        REUSED_UPDATES.fetch_add(1, Relaxed);
    }
}
