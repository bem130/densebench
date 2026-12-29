//! 4 線式 SPI LCD の初期設定。モジュールの配線と取付方向に合わせて
//! `display_offset`、`orientation`、`color_order`、`invert_colors` を上書きできる。
//! `SpiInterface::new` の送信バッファには RGB565 の 1 画素分以上（2 バイト以上）を渡す。
//!
//! ```
//! use densebench_embedded::lcd::spi::{ST7789_240X240, ColorOrder, SpiInterface};
//! use embedded_hal::{spi::SpiDevice, digital::OutputPin, delay::DelayNs};
//! fn start(spi: impl SpiDevice, dc: impl OutputPin, rst: impl OutputPin, mut delay: impl DelayNs) {
//!     let mut buffer = [0; 512];
//!     let io = SpiInterface::new(spi, dc, &mut buffer);
//!     let panel = ST7789_240X240.builder(io)
//!         .color_order(ColorOrder::Rgb)
//!         .reset_pin(rst)
//!         .init(&mut delay);
//!     // 初期化の成否を確認してから描画を開始する。
//! }
//! ```
use embedded_graphics::pixelcolor::Rgb565;
use mipidsi::{
    Builder, NoResetPin,
    interface::Interface,
    models::{ILI9341Rgb565, Model, ST7789},
};
pub use mipidsi::{
    interface::SpiInterface,
    options::{ColorInversion, ColorOrder, Orientation, Rotation},
};

/// 表示コントローラーの型と、モジュールごとの表示設定。
pub struct Preset<M> {
    model: M,
    size: (u16, u16),
    rotation: Rotation,
    order: ColorOrder,
    inversion: ColorInversion,
}

impl<M: Model<ColorFormat = Rgb565>> Preset<M> {
    /// 初期化に必要な設定を組み立てる。通信は `init` まで発生しない。
    pub fn builder<I: Interface<Word = u8>>(self, io: I) -> Builder<I, M, NoResetPin> {
        Builder::new(self.model, io)
            .display_size(self.size.0, self.size.1)
            .orientation(Orientation::new().rotate(self.rotation))
            .color_order(self.order)
            .invert_colors(self.inversion)
    }
}

/// ST7789 の左上 240 × 240 画素を使用する。
pub const ST7789_240X240: Preset<ST7789> = Preset {
    model: ST7789,
    size: (240, 240),
    rotation: Rotation::Deg0,
    order: ColorOrder::Rgb,
    inversion: ColorInversion::Inverted,
};

/// ST7789 の 240 × 320 画素を横向きに使用する。
pub const ST7789_320X240: Preset<ST7789> = Preset {
    size: (240, 320),
    rotation: Rotation::Deg90,
    ..ST7789_240X240
};

/// ILI9341 の 240 × 320 画素を横向きに使用する。色順の既定値は BGR とする。
pub const ILI9341_320X240: Preset<ILI9341Rgb565> = Preset {
    model: ILI9341Rgb565,
    size: (240, 320),
    rotation: Rotation::Deg90,
    order: ColorOrder::Bgr,
    inversion: ColorInversion::Normal,
};
