//! 全画面を保持せず、先行描画した帯を 2 系統の DMA へ順に割り当てる。

enum Slot<T> {
    Free(T),
    Drawing,
    Ready(T),
    Sending(T),
}

/// 毎走査で全帯を描画する。K は走査中の 2 帯を含むバッファ数である。
/// DMA は 0、1 の順で交互に完了する。1 帯ごとに完了を通知する。
pub struct BandStream<T, const K: usize> {
    slots: [Slot<T>; K],
    channel: [Option<usize>; 2],
    read: usize,
    write: usize,
    next_channel: usize,
    bands: usize,
    blank: usize,
}

impl<T, const K: usize> BandStream<T, K> {
    /// 先頭 K 帯の描画済みバッファと、1 画面の総帯数を指定する。
    pub fn new(initial: [T; K], bands: usize) -> Self {
        assert!(K >= 3 && K <= bands);
        let mut i = 0;
        Self {
            slots: initial.map(|item| {
                i += 1;
                if i <= 2 {
                    Slot::Sending(item)
                } else {
                    Slot::Ready(item)
                }
            }),
            channel: [Some(0), Some(1)],
            read: 2,
            write: 0,
            next_channel: 0,
            bands,
            blank: 0,
        }
    }

    /// このチャネルが保持する転送元。None の場合、DMA は同じ長さの黒を出力する。
    pub fn source(&self, channel: usize) -> Option<&T> {
        let index = self.channel[channel]?;
        let Slot::Sending(ref item) = self.slots[index] else {
            unreachable!()
        };
        Some(item)
    }

    /// 完了したチャネルに 2 帯先の転送を割り当てる。新たな期限超過の発生を返す。
    /// 描画遅延時には 1 画面分の黒を挿入し、転送を再開する帯の垂直位置を保つ。
    pub fn complete(&mut self, channel: usize) -> bool {
        assert_eq!(channel, self.next_channel);
        self.next_channel ^= 1;
        if let Some(i) = self.channel[channel].take() {
            let Slot::Sending(item) = core::mem::replace(&mut self.slots[i], Slot::Drawing) else {
                unreachable!()
            };
            self.slots[i] = Slot::Free(item);
        }
        if self.blank != 0 {
            self.blank -= 1;
            return false;
        }
        if !matches!(self.slots[self.read], Slot::Ready(_)) {
            self.blank = self.bands - 1;
            return true;
        }
        let slot = &mut self.slots[self.read];
        let Slot::Ready(item) = core::mem::replace(slot, Slot::Drawing) else {
            unreachable!()
        };
        *slot = Slot::Sending(item);
        self.channel[channel] = Some(self.read);
        self.read = (self.read + 1) % K;
        false
    }

    /// 転送が完了した帯を描画側に渡す。未提出の帯がある間は次の帯を渡さない。
    pub fn acquire(&mut self) -> Option<T> {
        let slot = &mut self.slots[self.write];
        if !matches!(slot, Slot::Free(_)) {
            return None;
        }
        let Slot::Free(item) = core::mem::replace(slot, Slot::Drawing) else {
            unreachable!()
        };
        Some(item)
    }

    pub fn submit(&mut self, item: T) -> Result<(), T> {
        if !matches!(self.slots[self.write], Slot::Drawing) {
            return Err(item);
        }
        self.slots[self.write] = Slot::Ready(item);
        self.write = (self.write + 1) % K;
        Ok(())
    }
}
