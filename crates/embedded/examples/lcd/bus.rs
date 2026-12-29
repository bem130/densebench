//! PC では SPI のコマンドと画素列から LCD の表示用メモリを再構成する。
//! QEMU では同じ転送内容を生成し、SPI 周辺回路の待ち時間を除いて計測する。
use core::{cell::Cell, convert::Infallible};
use embedded_hal::{delay::DelayNs, digital, spi};

pub struct Delay;
impl DelayNs for Delay {
    fn delay_ns(&mut self, _: u32) {}
}

pub struct Dc<'a>(pub &'a Cell<bool>);
impl digital::ErrorType for Dc<'_> {
    type Error = Infallible;
}
impl digital::OutputPin for Dc<'_> {
    fn set_low(&mut self) -> Result<(), Infallible> {
        self.0.set(false);
        Ok(())
    }
    fn set_high(&mut self) -> Result<(), Infallible> {
        self.0.set(true);
        Ok(())
    }
}

pub struct Bus {
    pub dc: Cell<bool>,
    pub bytes: Cell<u32>,
    #[cfg(not(target_os = "none"))]
    pub memory: core::cell::RefCell<Memory>,
}

pub struct Spi<'a>(pub &'a Bus);

impl spi::ErrorType for Spi<'_> {
    type Error = Infallible;
}
impl spi::SpiDevice for Spi<'_> {
    fn transaction(&mut self, operations: &mut [spi::Operation<'_, u8>]) -> Result<(), Infallible> {
        for op in operations {
            let spi::Operation::Write(bytes) = op else {
                panic!("unexpected SPI operation")
            };
            self.0.bytes.set(self.0.bytes.get() + bytes.len() as u32);
            #[cfg(target_os = "none")]
            core::hint::black_box((self.0.dc.get(), &**bytes));
            #[cfg(not(target_os = "none"))]
            self.0.memory.borrow_mut().write(self.0.dc.get(), bytes);
        }
        Ok(())
    }
}

#[cfg(not(target_os = "none"))]
pub struct Memory {
    pub pixels: Vec<u8>,
    width: usize,
    cmd: u8,
    x: [usize; 2],
    y: [usize; 2],
    remaining: usize,
    address_mode: Option<u8>,
    format: Option<u8>,
    inverted: Option<bool>,
    awake: bool,
    enabled: bool,
}

#[cfg(not(target_os = "none"))]
impl Memory {
    pub fn new(width: usize) -> Self {
        Self {
            pixels: vec![0xa5; 2 * width * 240],
            width,
            cmd: 0,
            x: [0; 2],
            y: [0; 2],
            remaining: 0,
            address_mode: None,
            format: None,
            inverted: None,
            awake: false,
            enabled: false,
        }
    }

    /// 表示開始、RGB565、縦横の交換、RGB/BGR、反転の各設定を検査する。
    pub fn check_setup(&self, bgr: bool, inverted: bool) {
        assert!(self.enabled && self.awake);
        assert_eq!(self.format, Some(0x55));
        let mode = self.address_mode.unwrap();
        assert_eq!(mode & 0x20 != 0, self.width == 320);
        assert_eq!(mode & 0x08 != 0, bgr);
        assert_eq!(self.inverted, Some(inverted));
    }

    fn write(&mut self, data: bool, bytes: &[u8]) {
        if !data {
            assert_eq!(self.remaining, 0);
            assert_eq!(bytes.len(), 1);
            self.cmd = bytes[0];
            match self.cmd {
                0x11 => self.awake = true,
                0x20 | 0x21 => self.inverted = Some(self.cmd == 0x21),
                0x29 => self.enabled = true,
                0x2c => self.remaining = (self.x[1] - self.x[0] + 1) * (self.y[1] - self.y[0] + 1),
                _ => {}
            }
            return;
        }
        match self.cmd {
            0x36 => self.address_mode = Some(bytes[0]),
            0x3a => self.format = Some(bytes[0]),
            0x2a | 0x2b => {
                let [a, b, c, d] = bytes else {
                    panic!("invalid address range")
                };
                let range = [
                    u16::from_be_bytes([*a, *b]) as usize,
                    u16::from_be_bytes([*c, *d]) as usize,
                ];
                assert!(range[0] <= range[1]);
                if self.cmd == 0x2a {
                    assert!(range[1] < self.width);
                    self.x = range;
                } else {
                    assert!(range[1] < 240);
                    self.y = range;
                }
            }
            0x2c => {
                let (pixels, tail) = bytes.as_chunks::<2>();
                assert!(tail.is_empty());
                let w = self.x[1] - self.x[0] + 1;
                for pixel in pixels {
                    assert!(self.remaining > 0);
                    self.remaining -= 1;
                    let x = self.x[1] - self.remaining % w;
                    let y = self.y[1] - self.remaining / w;
                    let i = (y * self.width + x) * 2;
                    self.pixels[i..i + 2].copy_from_slice(pixel);
                }
            }
            _ => {}
        }
    }
}
