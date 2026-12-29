//! Web 用の数値 ABI。TypeScript 側で型と範囲を検査し、異常な呼び出しは trap とする。
#![no_std]
#[cfg(feature = "layout")]
mod layout {
    use densebench_core::layout::{allocate, prefer_columns, ratio};

    // Packed u16 pairs allow the JS host to keep the buffers without sharing linear memory.
    #[link(wasm_import_module = "g")]
    unsafe extern "C" {
        fn read(index: u32) -> u32;
        fn write(index: u32, packed: u32);
    }

    #[unsafe(export_name = "r")]
    pub extern "C" fn share(prefix: u32, total: u32) -> u32 {
        ratio(prefix, total).unwrap()
    }

    #[unsafe(export_name = "c")]
    pub extern "C" fn columns(w: u16, h: u16, cw: u32, ch: u32, rw: u32, rh: u32) -> bool {
        prefer_columns(w, h, [cw, ch], [rw, rh])
    }

    #[unsafe(export_name = "a")]
    pub extern "C" fn arrange(length: u16, count: u16, gap: u16, slot: u16, delta: i32) -> u16 {
        let mut actual = 0;
        let tracks = allocate(length, count, gap, Some((slot, delta)), |i| {
            // SAFETY: the synchronous host reads a pair of numbers for each slot.
            let pair = unsafe { read(i.into()) };
            (pair as u16, (pair >> 16) as u16)
        });
        for (i, t) in tracks.enumerate() {
            actual = actual.max(t.gap);
            // SAFETY: the host receives only an index and two u16 fields.
            unsafe { write(i as u32, u32::from(t.length) | (u32::from(t.weight) << 16)) };
        }
        actual
    }
}

#[panic_handler]
fn panic(_: &core::panic::PanicInfo) -> ! {
    core::arch::wasm32::unreachable()
}

#[cfg(not(feature = "layout"))]
mod slider {
    use densebench_core::{Action, Scale, Slider};

    #[cfg(feature = "host-math")]
    mod math {
        #[link(wasm_import_module = "m")]
        unsafe extern "C" {
            #[link_name = "log"]
            fn js_log(x: f64) -> f64;
            #[link_name = "exp"]
            fn js_exp(x: f64) -> f64;
            #[link_name = "floor"]
            fn js_floor(x: f64) -> f64;
        }
        // The loader supplies Math.log, Math.exp and Math.floor. The ABI passes only numbers.
        pub fn floor(x: f64) -> f64 {
            unsafe { js_floor(x) }
        }
        pub fn log(x: f64) -> f64 {
            unsafe { js_log(x) }
        }
        pub fn exp(x: f64) -> f64 {
            unsafe { js_exp(x) }
        }
    }

    // Keep the temporary scale in locals so the module needs no linear memory.
    #[inline(always)]
    fn scale(lo: i32, hi: i32, log: i32) -> Scale {
        let s = Slider::new(lo, hi, lo).unwrap();
        if log != 0 {
            Scale::logarithmic(s).unwrap()
        } else {
            Scale::linear(s)
        }
    }

    #[unsafe(export_name = "p")]
    pub extern "C" fn position(lo: i32, hi: i32, v: i32, log: i32) -> f64 {
        let s = scale(lo, hi, log);
        #[cfg(feature = "host-math")]
        return s.position_with(v, math::log).unwrap();
        #[cfg(not(feature = "host-math"))]
        return s.position(v).unwrap();
    }

    #[unsafe(export_name = "a")]
    pub extern "C" fn at(lo: i32, hi: i32, p: f64, log: i32) -> i32 {
        let s = scale(lo, hi, log);
        #[cfg(feature = "host-math")]
        return s.at_with(p, math::log, math::exp, math::floor).unwrap();
        #[cfg(not(feature = "host-math"))]
        return s.at(p).unwrap();
    }

    #[unsafe(export_name = "b")]
    pub extern "C" fn buttons(lo: i32, hi: i32, v: i32) -> u32 {
        let view = Slider::new(lo, hi, v).unwrap().view();
        u32::from(view.decrease) | (u32::from(view.increase) << 1)
    }

    #[unsafe(export_name = "u")]
    pub extern "C" fn change(lo: i32, hi: i32, v: i32, direction: i32, target: i32) -> i32 {
        let action = match direction {
            -1 => Action::Decrease,
            1 => Action::Increase,
            0 => Action::Set(target),
            _ => core::arch::wasm32::unreachable(),
        };
        Slider::new(lo, hi, v).unwrap().update(action).value()
    }
}
