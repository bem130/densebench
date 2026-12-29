//! Startup and functional verification for QEMU's SSE-200. No RP2350 MMIO.
#[path = "emulator.rs"]
mod emulator;
#[path = "scope.rs"]
mod scope;
#[allow(dead_code)]
#[path = "signals.rs"]
mod signals;
#[allow(dead_code)]
#[path = "trace.rs"]
mod trace;

use core::{
    arch::asm,
    mem::MaybeUninit,
    sync::atomic::{
        AtomicU32,
        Ordering::{Acquire, Release},
    },
};
use densebench_embedded::{
    handoff::{Handoff, Publisher},
    vga::{Ascii332, Raster332},
};

type Packet = signals::Update<17>;
type Model = signals::Traces<1020, 17, 176>;
type Sender = Publisher<'static, 'static, Packet>;
static mut SLOT: Packet = Packet::new();
static mut LINK: MaybeUninit<Handoff<'static, Packet>> = MaybeUninit::uninit();
static mut SENDER: MaybeUninit<Sender> = MaybeUninit::uninit();
static PHASE: AtomicU32 = AtomicU32::new(0);

fn cpu() -> u32 {
    // SAFETY: The per-CPU SSE-200 CPU_IDENTITY register is read-only.
    unsafe { (0x5001_f000 as *const u32).read_volatile() }
}

fn wake() {
    // SAFETY: complete the release before notifying the other CPU.
    unsafe { asm!("dsb sy", "sev", options(nostack)) }
}

fn wait() {
    // SAFETY: WFE has no operand and may return spuriously. Always recheck.
    unsafe { asm!("wfe", options(nostack)) }
}

fn signal(n: u32) {
    PHASE.store(n, Release);
    wake();
}

fn wait_until(n: u32) {
    while PHASE.load(Acquire) < n {
        wait();
    }
}

#[unsafe(no_mangle)]
extern "C" fn core1_reset() -> ! {
    assert_eq!(cpu(), 1);
    wait_until(1);
    // SAFETY: Core 0 publishes this initialized endpoint before phase 1
    // and never touches it again. This reset handler runs exactly once.
    let mut tx = unsafe { (&raw const SENDER).read().assume_init() };
    for ids in [signals::DEFAULT, signals::FAST] {
        for tick in 1..=60 {
            while !tx.try_publish(|packet| {
                if tick == 1 && ids == signals::DEFAULT {
                    signal(2);
                    wait_until(3);
                }
                packet.collect(ids, tick);
            }) {
                wait();
            }
            wake();
        }
    }
    signal(4);
    loop {
        wait()
    }
}

fn compare(actual: &Model, expected: &Model, font: &Ascii332) {
    assert_eq!(actual.latest, expected.latest);
    assert_eq!(actual.ids, expected.ids);
    let mut left = [0; 320 * 90];
    let mut right = [u32::MAX; 320 * 90];
    for band in 0..8 {
        for (buf, model) in [(&mut left, actual), (&mut right, expected)] {
            let mut raster = Raster332::<320, 720>::new(buf, band * 90).unwrap();
            scope::render(&mut raster, font, model, Some(322));
        }
        assert!(left == right);
    }
}

fn bench() {
    assert_eq!(cpu(), 0);
    // SAFETY: CPU1WAIT is still set. Core 0 initializes the slot and endpoints
    // once, then hands the publisher to core 1. Neither static is borrowed again.
    let mut rx = unsafe {
        let storage = &raw mut LINK;
        let slot = &raw mut SLOT;
        let link = (*storage).write(Handoff::new(&mut *slot));
        let (tx, rx) = link.split();
        (&raw mut SENDER).write(MaybeUninit::new(tx));
        rx
    };
    signal(1);
    // SAFETY: SSE-200 INITSVTOR1 and CPUWAIT. The vector table and distinct
    // initial stack pointers are in tools/an521.x. No RP2350 image uses these.
    unsafe {
        (0x5002_1114 as *mut u32).write_volatile(0x1000_1000);
        (0x5002_1118 as *mut u32).write_volatile(0);
    }
    let mut actual = Model::new();
    let mut expected = Model::new();
    let font = Ascii332::default();
    for ids in [signals::DEFAULT, signals::FAST] {
        actual.update(ids, 0);
        expected.update(ids, 0);
        if ids == signals::DEFAULT {
            wait_until(2);
            assert!(!rx.try_consume(|p| actual.apply(p)));
            compare(&actual, &expected, &font);
            signal(3);
            emulator::write(c"AN521 held frame OK\n");
        }
        for tick in 1..=60 {
            while !rx.try_consume(|p| actual.apply(p)) {
                wait();
            }
            wake();
            expected.update(ids, tick);
            compare(&actual, &expected, &font);
        }
    }
    wait_until(4);
    assert!(!rx.try_consume(|_| unreachable!()));
    emulator::write(c"AN521 120 updates OK\n");
}
