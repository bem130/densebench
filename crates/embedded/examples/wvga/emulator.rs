use core::{arch::asm, ffi::CStr};
// QEMU MPS2 Cortex-M33 models only. SysTick is a 24-bit down counter.
const SYSTICK: *mut u32 = 0xe000_e010 as *mut u32;
pub(super) fn write(s: &CStr) {
    // SYS_WRITE0 consumes a NUL-terminated string synchronously.
    unsafe {
        asm!("bkpt 0xab",inout("r0") 4u32=>_,in("r1") s.as_ptr(),options(nostack));
    }
}
fn exit() -> ! {
    unsafe {
        asm!("bkpt 0xab",in("r0") 0x18u32,in("r1") 0x20026u32,options(noreturn));
    }
}
#[inline(never)]
fn counter() -> u32 {
    unsafe { SYSTICK.add(2).read_volatile() }
}
pub fn measure(label: &CStr, f: impl FnOnce()) {
    let start = counter();
    f();
    let ticks = start.wrapping_sub(counter()) & 0xffffff;
    write_count(label, ticks)
}
pub fn write_count(label: &CStr, value: u32) {
    write(label);
    write(c" ");
    let mut out = [0u8; 12];
    out[10] = b'\n';
    let mut n = value;
    for i in (0..10).rev() {
        out[i] = b'0' + (n % 10) as u8;
        n /= 10;
    }
    write(CStr::from_bytes_with_nul(&out).unwrap());
}
#[unsafe(no_mangle)]
pub extern "C" fn reset() -> ! {
    // Clock source = CPU, no interrupt. The calibration executes 200000 instructions.
    unsafe {
        SYSTICK.add(1).write_volatile(0xffffff);
        SYSTICK.add(2).write_volatile(0);
        SYSTICK.write_volatile(5);
    }
    measure(c"calibration", || unsafe {
        asm!("2:","subs {n}, #1","bne 2b",n=inout(reg) 100000u32=>_,options(nostack));
    });
    super::bench();
    exit()
}
#[panic_handler]
fn panic(_: &core::panic::PanicInfo) -> ! {
    write(c"panic\n");
    exit()
}
