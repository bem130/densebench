use core::num::NonZeroU8;
use densebench_embedded::scanout::{Exchange, Scanout};

/// 描画が複数フレーム遅れた場合、描画中の面と未回収の面を DMA に渡さない。
#[test]
fn missed_deadlines_repeat_the_front() {
    let mut a = [1u32; 3];
    let mut b = [2u32; 3];
    let (mut front, mut back) = (&mut a, &mut b);
    let mut exchange = Exchange::new();
    for i in 1..=1000 {
        for pixel in back.iter_mut() {
            *pixel = i;
            assert!(!exchange.complete(&mut front));
            assert!(exchange.acquire().is_none());
        }
        exchange.submit(back).unwrap();
        assert!(exchange.acquire().is_none());
        assert!(exchange.complete(&mut front));
        assert_eq!(*front, [i; 3]);
        assert!(!exchange.complete(&mut front));
        back = exchange.acquire().unwrap();
        assert_ne!(front.as_ptr(), back.as_ptr());
        assert!(exchange.acquire().is_none());
    }
}

#[test]
fn duplicate_submission_returns_buffer() {
    let mut exchange = Exchange::new();
    let mut front = 0;
    assert_eq!(exchange.submit(1), Ok(()));
    assert_eq!(exchange.submit(2), Err(2));
    assert!(exchange.complete(&mut front));
    assert_eq!(exchange.submit(2), Err(2));
    assert_eq!(exchange.acquire(), Some(0));
    assert_eq!(front, 1);
}

#[test]
fn bands_keep_their_position_and_period() {
    fn run<const N: usize>(period: u8) {
        let (mut q, mut source) = Scanout::start(
            core::array::from_fn::<_, N, _>(|i| (0, i)),
            NonZeroU8::new(period).unwrap(),
        );
        let mut free = true;
        for count in 0..N * 32 {
            let index = count % N;
            let row = count / N / usize::from(period);
            assert_eq!(source, (row, index));
            if free {
                assert!(q.submit(N, (0, 0)).is_err());
                assert!(q.submit(index, (row + 1, index)).is_ok());
                assert!(q.submit(index, (row + 2, index)).is_err());
            }
            assert_eq!(q.acquire(), None);
            let next = q.complete(source);
            assert!(!next.missed);
            assert_eq!(next.frame_end, index + 1 == N);
            let released = count / N % usize::from(period) + 1 == usize::from(period);
            assert_eq!(next.released, released);
            assert_eq!(q.acquire(), released.then_some((row, index)));
            free = released;
            source = next.source;
        }
    }
    for period in [1, 2, 3] {
        run::<1>(period);
        run::<2>(period);
        run::<8>(period);
    }
}

#[test]
fn band_can_arrive_between_two_reads_of_its_slot() {
    let (mut q, mut active) = Scanout::start([0, 1, 2, 3], NonZeroU8::MIN);
    for _ in 0..3 {
        active = q.complete(active).source;
    }
    assert_eq!(active, 3);
    q.submit(0, 10).unwrap();
    assert_eq!(q.acquire(), Some(0));
    let mut next = q.complete(active);
    assert!(!next.missed && next.frame_end);
    assert_eq!(next.source, 10);
    next = q.complete(next.source);
    assert!(next.missed);
    assert_eq!(next.source, 1);
    q.submit(1, 11).unwrap();
    assert_eq!(q.acquire(), None);
    next = q.complete(next.source);
    assert_eq!(q.acquire(), Some(1));
    assert_eq!(next.source, 2);
    for slot in [3, 0, 1] {
        next = q.complete(next.source);
        assert_eq!(next.source % 10, slot);
    }
    assert_eq!(next.source, 11);
}

#[test]
fn arbitrary_delays_preserve_ownership_and_position() {
    let (mut q, mut active) = Scanout::start(
        core::array::from_fn::<_, 8, _>(|i| (i, i, 0)),
        NonZeroU8::MIN,
    );
    let mut spare = Some((8, 0, 0));
    let mut epoch = 1;
    let mut expected = [0; 8];
    let mut state = 41u32;
    for count in 0..4000 {
        state = state.wrapping_mul(1664525).wrapping_add(1013904223);
        for _ in 0..(state >> 30) {
            let Some(buffer) = spare.take().or_else(|| q.acquire()) else {
                break;
            };
            assert_ne!(buffer.0, active.0);
            let slot = (epoch - 1) % 8;
            q.submit(slot, (buffer.0, slot, epoch)).unwrap();
            epoch += 1;
        }
        let slot = count % 8;
        assert_eq!(active.1, slot);
        assert!(active.2 >= expected[slot]);
        expected[slot] = active.2;
        active = q.complete(active).source;
    }
    assert!(epoch > 2000);
}
