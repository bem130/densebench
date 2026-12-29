//! 画面または帯の所有権を描画側と走査側の間で移動する。
//! DMA の完了通知を受けるまでは、走査中の面を呼び出し側が保持する。

mod stream;
pub use stream::BandStream;

/// 描画用の面が空いているか、描画中か、走査待ちかを区別する。
pub struct Exchange<T>(State<T>);

enum State<T> {
    Drawing,
    Available(T),
    Ready(T),
}

impl<T> Exchange<T> {
    /// 初期状態では描画側が裏面を所有する。
    pub const fn new() -> Self {
        Self(State::Drawing)
    }

    /// 描画を完了した面を渡す。重複した提出は受け付けず、所有権を返す。
    pub fn submit(&mut self, frame: T) -> Result<(), T> {
        if matches!(self.0, State::Drawing) {
            self.0 = State::Ready(frame);
            Ok(())
        } else {
            Err(frame)
        }
    }

    /// DMA が読み出しを完了した際に呼ぶ。提出が遅れた場合は前面を維持する。
    pub fn complete(&mut self, front: &mut T) -> bool {
        if !matches!(self.0, State::Ready(_)) {
            return false;
        }
        let State::Ready(next) = core::mem::replace(&mut self.0, State::Drawing) else {
            unreachable!()
        };
        self.0 = State::Available(core::mem::replace(front, next));
        true
    }

    /// DMA が解放した面だけを描画側に返す。
    pub fn acquire(&mut self) -> Option<T> {
        if !matches!(self.0, State::Available(_)) {
            return None;
        }
        let State::Available(frame) = core::mem::replace(&mut self.0, State::Drawing) else {
            unreachable!()
        };
        Some(frame)
    }
}

impl<T> Default for Exchange<T> {
    fn default() -> Self {
        Self::new()
    }
}

/// 走査中の帯を除く表示用の N−1 帯と、描画側との交換用の 1 帯を管理する。
/// DMA 完了後から同じ位置の次の転送開始まで、その位置の帯を交換できる。
/// 全画面を一括で交換する場合は N = 1 とする。
pub struct Scanout<T, const N: usize> {
    visible: [Option<T>; N],
    replaceable: [bool; N],
    exchange: Exchange<T>,
    read: usize,
    write: usize,
    interval: core::num::NonZeroU8,
    remaining: u8,
}

/// DMA 完了時の次の転送元と通知。
pub struct Next<T> {
    pub source: T,
    /// 完了した帯が一画面の末尾であった。
    pub frame_end: bool,
    /// 解放されたバッファを描画側が回収できる。
    pub released: bool,
    /// 次の帯の交換期限を超えた。更新間隔に伴う意図的な再送は含まない。
    pub missed: bool,
}

impl<T, const N: usize> Scanout<T, N> {
    /// 先頭の帯を初回の DMA 転送に渡す。interval は表示内容を更新する走査周期数である。
    pub fn start(front: [T; N], interval: core::num::NonZeroU8) -> (Self, T) {
        assert!(N > 0);
        let mut visible = front.map(Some);
        let source = visible[0].take().unwrap();
        (
            Self {
                visible,
                replaceable: [false; N],
                exchange: Exchange::new(),
                read: 0,
                write: 0,
                interval,
                remaining: interval.get(),
            },
            source,
        )
    }

    /// 位置が一致し、DMA が参照していない場合だけ交換する。
    fn try_exchange(&mut self) -> bool {
        if self.replaceable[self.write]
            && let Some(front) = &mut self.visible[self.write]
            && self.exchange.complete(front)
        {
            self.replaceable[self.write] = false;
            self.write = (self.write + 1) % N;
            true
        } else {
            false
        }
    }

    /// 描画済みの帯を走査順に渡す。順序の不一致または二重提出なら元の帯を返す。
    pub fn submit(&mut self, index: usize, band: T) -> Result<(), T> {
        if index != self.write {
            return Err(band);
        }
        self.exchange.submit(band)?;
        self.try_exchange();
        Ok(())
    }

    pub fn acquire(&mut self) -> Option<T> {
        self.exchange.acquire()
    }

    /// 前回の転送元を DMA が解放した時点で返し、次の転送元を取得する。
    pub fn complete(&mut self, source: T) -> Next<T> {
        self.visible[self.read] = Some(source);
        self.replaceable[self.read] |= self.remaining == 1;
        let released = self.try_exchange();
        self.read = (self.read + 1) % N;
        let frame_end = self.read == 0;
        if frame_end {
            self.remaining -= 1;
            if self.remaining == 0 {
                self.remaining = self.interval.get();
            }
        }
        Next {
            source: self.visible[self.read].take().unwrap(),
            frame_end,
            released,
            missed: self.replaceable[self.read],
        }
    }
}
