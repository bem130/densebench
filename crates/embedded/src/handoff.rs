//! 生成側と描画側の間で、一つの作業領域の所有権を往復させる。
//!
//! 受け渡すのは可変参照だけである。生成中のデータを描画側から参照できず、
//! 描画側が読み終えるまで生成側は上書きできない。両者とも相手の完了を待たない。
//! 定期取得が必要な機器では、取得と集計を継続し、空きがあるときに結果を発行する。
//!
//! ```
//! use densebench_embedded::handoff::Handoff;
//! let mut samples = [0; 3];
//! let mut handoff = Handoff::new(&mut samples);
//! let (mut tx, mut rx) = handoff.split();
//! assert!(tx.try_publish(|s| *s = [1, 2, 3]));
//! assert!(!tx.try_publish(|_| unreachable!()));
//! assert!(rx.try_consume(|s| assert_eq!(s, &[1, 2, 3])));
//! assert!(!rx.try_consume(|_| unreachable!()));
//! ```
use heapless::spsc::{Consumer, Producer, Queue};

/// 一つの更新を保持する、ヒープを使用しない単一生産者・単一消費者の通信路。
pub struct Handoff<'a, T> {
    free: Queue<&'a mut T, 2>,
    ready: Queue<&'a mut T, 2>,
}

/// 生成側の端点。別のコアへ移動できる。
pub struct Publisher<'q, 'a, T> {
    free: Consumer<'q, &'a mut T>,
    ready: Producer<'q, &'a mut T>,
}

/// 描画側の端点。フレームの先頭で更新を受け取る。
pub struct Receiver<'q, 'a, T> {
    ready: Consumer<'q, &'a mut T>,
    free: Producer<'q, &'a mut T>,
}

impl<'a, T> Handoff<'a, T> {
    /// 作業領域を生成側に割り当てる。初期値は発行しない。
    pub fn new(slot: &'a mut T) -> Self {
        let mut free = Queue::new();
        assert!(free.enqueue(slot).is_ok());
        Self {
            free,
            ready: Queue::new(),
        }
    }

    /// 未読の更新があれば、その状態を保持したまま端点を取得する。
    pub fn split(&mut self) -> (Publisher<'_, 'a, T>, Receiver<'_, 'a, T>) {
        let (release, acquire) = self.free.split();
        let (publish, receive) = self.ready.split();
        (
            Publisher {
                free: acquire,
                ready: publish,
            },
            Receiver {
                ready: receive,
                free: release,
            },
        )
    }
}

impl<T> Publisher<'_, '_, T> {
    /// 前の更新が未消費の場合はコールバックを実行せずに false を返す。
    pub fn try_publish(&mut self, write: impl FnOnce(&mut T)) -> bool {
        let Some(slot) = self.free.dequeue() else {
            return false;
        };
        write(slot);
        // There is only one reference in circulation. The other queue is empty.
        assert!(self.ready.enqueue(slot).is_ok());
        true
    }
}

impl<T> Receiver<'_, '_, T> {
    /// 完成した更新がなければ false を返す。読み取り後に作業領域を返却する。
    pub fn try_consume(&mut self, read: impl FnOnce(&T)) -> bool {
        let Some(slot) = self.ready.dequeue() else {
            return false;
        };
        read(slot);
        assert!(self.free.enqueue(slot).is_ok());
        true
    }
}
