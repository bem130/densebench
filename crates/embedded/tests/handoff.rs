#![cfg(feature = "multicore")]
use densebench_embedded::handoff::Handoff;

#[test]
fn a_partial_update_is_invisible_and_a_borrowed_slot_cannot_be_reused() {
    let mut slot = [0; 2];
    let address = slot.as_ptr();
    let mut channel = Handoff::new(&mut slot);
    {
        let (mut tx, mut rx) = channel.split();
        assert!(!rx.try_consume(|_| unreachable!()));
        assert!(tx.try_publish(|s| {
            assert_eq!(s.as_ptr(), address);
            s[0] = 1;
            assert!(!rx.try_consume(|_| unreachable!()));
            s[1] = 2;
        }));
        assert!(!tx.try_publish(|_| unreachable!()));
    }
    let (mut tx, mut rx) = channel.split();
    assert!(rx.try_consume(|s| {
        assert_eq!(s.as_ptr(), address);
        assert_eq!(*s, [1, 2]);
        assert!(!tx.try_publish(|_| unreachable!()));
    }));
    assert!(!rx.try_consume(|_| unreachable!()));
    assert!(tx.try_publish(|s| *s = [3, 4]));
    assert!(rx.try_consume(|s| assert_eq!(*s, [3, 4])));
}

#[test]
fn two_threads_exchange_complete_ordered_updates() {
    const UPDATES: u32 = 50_000;
    let mut slot = [0; 32];
    let mut channel = Handoff::new(&mut slot);
    let (mut tx, mut rx) = channel.split();
    std::thread::scope(|s| {
        s.spawn(move || {
            for n in 1..=UPDATES {
                while !tx.try_publish(|data| data.fill(n)) {
                    std::thread::yield_now();
                }
            }
        });
        for n in 1..=UPDATES {
            while !rx.try_consume(|data| assert_eq!(*data, [n; 32])) {
                std::thread::yield_now();
            }
        }
    });
    assert!(!rx.try_consume(|_| unreachable!()));
    drop(channel);
    assert_eq!(slot, [UPDATES; 32]);
}
