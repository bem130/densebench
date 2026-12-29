//! 正極性の水平同期、垂直同期と、整数クロックで駆動する RGB 出力。
//! 各行を同期パルスの先頭から数える。SM0、SM1、SM2 は同時に起動する。
use pio::{
    Assembler, IrqIndexMode, JmpCondition::XDecNonZero, MovDestination, MovOperation, MovSource,
    OutDestination, Program, SetDestination, WaitSource,
};

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Mode {
    Svga60,
    Hd60,
    Hd30,
    FullHd30,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Format {
    Rgb111,
    Rgb332,
}

impl Format {
    pub const fn bits(self) -> u8 {
        match self {
            Self::Rgb111 => 3,
            Self::Rgb332 => 8,
        }
    }
    pub const fn pixels_per_word(self) -> usize {
        32 / self.bits() as usize
    }
}

impl Mode {
    /// 表示幅、水平フロントポーチ、同期幅、バックポーチ、画素当たりのクロック数。
    pub const fn horizontal(self) -> [u32; 5] {
        match self {
            Self::Svga60 => [800, 40, 128, 88, 3],
            Self::Hd60 => [1280, 110, 40, 220, 2],
            Self::Hd30 => [1280, 1760, 40, 220, 2],
            Self::FullHd30 => [1920, 88, 44, 148, 2],
        }
    }

    /// 表示行数、垂直フロントポーチ、同期幅、バックポーチ。
    pub const fn vertical(self) -> [u32; 4] {
        match self {
            Self::Svga60 => [600, 1, 4, 23],
            Self::Hd60 | Self::Hd30 => [720, 5, 5, 20],
            Self::FullHd30 => [1080, 4, 5, 36],
        }
    }

    pub const fn system_hz(self) -> u32 {
        match self {
            Self::Svga60 => 120_000_000,
            _ => 148_500_000,
        }
    }

    pub const fn line_cycles(self) -> u32 {
        let [w, front, sync, back, clocks] = self.horizontal();
        (w + front + sync + back) * clocks
    }

    pub const fn frame_cycles(self) -> u32 {
        let [h, front, sync, back] = self.vertical();
        self.line_cycles() * (h + front + sync + back)
    }

    /// 水平同期、垂直同期、RGB の順に設定する Y レジスタの初期値。
    pub const fn preload(self) -> [u32; 3] {
        let [w, _, sync, _, clocks] = self.horizontal();
        let rest = self.line_cycles() - sync * clocks;
        // パルス後の SET と MOV に計 2〜33 クロック、残りを 32 クロックのループに配分する。
        [(rest - 2) / 32 - 1, self.vertical()[0] - 1, w - 1]
    }

    /// PIO の命令メモリは 3 台で共有する。サイズは最大で 7 + 18 + 7 命令となる。
    pub fn programs(self, format: Format) -> [Program<32>; 3] {
        let [_, _, sync, back, clocks] = self.horizontal();
        let (irq_tick, repeat, stride) = match self {
            Self::Svga60 => (30, 11, 32),
            Self::Hd60 | Self::Hd30 => (6, 3, 24),
            Self::FullHd30 => (6, 4, 20),
        };
        debug_assert_eq!(irq_tick + 2 + repeat * stride, sync * clocks);
        let rest = self.line_cycles() - sync * clocks;
        let mut h = Assembler::new();
        h.set_with_delay(SetDestination::PINS, 1, (irq_tick - 1) as u8);
        h.irq(false, false, 1, IrqIndexMode::DIRECT);
        h.set(SetDestination::X, (repeat - 1) as u8);
        countdown(&mut h, (stride - 1) as u8);
        h.set_with_delay(SetDestination::PINS, 0, ((rest - 2) % 32) as u8);
        load_x(&mut h);
        countdown(&mut h, 31);

        let [_, front, pulse, blank] = self.vertical();
        let mut v = Assembler::new();
        load_x(&mut v);
        let mut active = v.label();
        v.bind(&mut active);
        v.wait(1, WaitSource::IRQ, 1, false);
        v.irq(false, false, 0, IrqIndexMode::DIRECT);
        v.jmp(XDecNonZero, &mut active);
        // IRQ1 は各行の先頭付近で発生する。同期開始行を含めて待ち、同期終了行を差し引く。
        wait_lines(&mut v, front + 1);
        v.set(SetDestination::PINS, 1);
        wait_lines(&mut v, pulse);
        v.set(SetDestination::PINS, 0);
        wait_lines(&mut v, blank - 1);

        let mut p = Assembler::new();
        p.wait(1, WaitSource::IRQ, 0, false);
        // IRQ1 → WAIT → IRQ0 → WAIT の 4 クロックと、画素数を復元する MOV を含む。
        let delay = (sync + back) * clocks - irq_tick - 5;
        p.set_with_delay(
            SetDestination::X,
            (delay / 32 - 1) as u8,
            (delay % 32 - 1) as u8,
        );
        countdown(&mut p, 31);
        load_x(&mut p);
        let mut pixel = p.label();
        p.bind(&mut pixel);
        p.out_with_delay(OutDestination::PINS, format.bits(), (clocks - 2) as u8);
        p.jmp(XDecNonZero, &mut pixel);
        p.mov(MovDestination::PINS, MovOperation::None, MovSource::NULL);
        [
            h.assemble_program(),
            v.assemble_program(),
            p.assemble_program(),
        ]
    }
}

fn load_x(a: &mut Assembler<32>) {
    a.mov(MovDestination::X, MovOperation::None, MovSource::Y);
}

fn countdown(a: &mut Assembler<32>, delay: u8) {
    let mut here = a.label();
    a.bind(&mut here);
    a.jmp_with_delay(XDecNonZero, &mut here, delay);
}

fn wait_lines(a: &mut Assembler<32>, mut lines: u32) {
    while lines > 0 {
        let n = lines.min(32);
        a.set(SetDestination::X, (n - 1) as u8);
        let mut next = a.label();
        a.bind(&mut next);
        a.wait(1, WaitSource::IRQ, 1, false);
        a.jmp(XDecNonZero, &mut next);
        lines -= n;
    }
}
