//! MPS2-AN521 の 2 基の Cortex-M33 による更新の受け渡し試験。
#![cfg_attr(target_os = "none", no_std)]
#![cfg_attr(target_os = "none", no_main)]

#[cfg(not(target_os = "none"))]
fn main() {
    eprintln!("Build for thumbv8m.main-none-eabihf with tools/an521.x and run on QEMU mps2-an521.");
}

#[cfg(target_os = "none")]
#[path = "wvga/an521.rs"]
mod target;
