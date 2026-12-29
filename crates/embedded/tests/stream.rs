use densebench_embedded::scanout::BandStream;

fn exercise<const K: usize>(bands: usize, stalls: bool) {
    // (バッファ番号、通算の描画順)。両方を照合し、重複、順序逆転、取りこぼしを検出する。
    let mut q = BandStream::new(core::array::from_fn::<_, K, _>(|i| (i, i)), bands);
    assert!(q.acquire().is_none());
    assert_eq!(q.submit((99, 1)), Err((99, 1)));
    let mut writes = K;
    let mut reads = 0;
    let mut saved = None;
    let mut missed = 0;
    let mut black = 0;
    let mut pending_black = 0;
    for i in 0..5_000 {
        let ch = i % 2;
        if let Some(&(id, n)) = q.source(ch) {
            assert_eq!(id, reads % K);
            assert_eq!(n, reads);
            assert_eq!(n % bands, i % bands);
            reads += 1;
        } else {
            black += 1;
        }
        let other = q.source(ch ^ 1).copied();
        if q.complete(ch) {
            assert_eq!(pending_black, 0);
            missed += 1;
            pending_black = bands;
        }
        assert_eq!(q.source(ch).is_none(), pending_black != 0);
        pending_black = pending_black.saturating_sub(1);
        assert_eq!(q.source(ch ^ 1).copied(), other);
        while let Some((id, _)) = saved.take().or_else(|| q.acquire()) {
            assert_eq!(id, writes % K);
            assert!(q.acquire().is_none());
            for channel in 0..2 {
                assert_ne!(q.source(channel).map(|p| p.0), Some(id));
            }
            if stalls && i % 59 < 19 {
                saved = Some((id, 0));
                break;
            }
            q.submit((id, writes)).unwrap();
            writes += 1;
        }
    }
    assert_eq!(missed > 0, stalls);
    assert!((black..=black + bands + 1).contains(&(missed * bands)));
    assert!(reads > 1000);
}

#[test]
fn ordered_dma_and_recovery() {
    for stalls in [false, true] {
        exercise::<3>(3, stalls);
        exercise::<4>(5, stalls);
        exercise::<5>(6, stalls);
        exercise::<4>(8, stalls);
        exercise::<4>(20, stalls);
    }
}
