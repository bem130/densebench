use densebench_embedded::{
    font::{BitmapFont10, JAPANESE},
    vga::{Ascii6x10, Ascii332, Raster111, Raster332, Rgb111, Rgb332},
};
use embedded_graphics::prelude::*;

#[test]
fn glyph_repertoire_and_width() {
    let labels = BitmapFont10::from_bytes(include_bytes!("../examples/wvga/labels.bin")).unwrap();
    for ch in "TSD20 距離気圧信号一覧模擬データ".chars() {
        assert!(labels.contains(ch), "{ch}");
        assert!(JAPANESE.contains(ch), "{ch}");
    }
    assert_eq!(JAPANESE.width("Aｶﾅ速度℃"), 54);
    assert_eq!(JAPANESE.width("計測 12.3 mm"), 72);
    assert!(JAPANESE.contains('ｶ'));
    assert!(JAPANESE.contains('①'));
    assert!(!JAPANESE.contains('🙂'));
    assert_eq!(JAPANESE.width("🙂"), 12);
    assert!(!labels.contains('漢'));
    assert!(JAPANESE.contains('漢'));
}

#[test]
fn malformed_glyph_tables() {
    let mut pair = [0; 34];
    assert!(BitmapFont10::from_bytes(&pair[..33]).is_none());
    for (a, b) in [
        (65u16, 128u16),
        (128, 128),
        (1025, 1024),
        (0xd800, 0xe000),
        (0x80, 0xdfff),
    ] {
        pair[..2].copy_from_slice(&a.to_le_bytes());
        pair[17..19].copy_from_slice(&b.to_le_bytes());
        assert!(BitmapFont10::from_bytes(&pair).is_none());
    }
}

// Compare packed specializations to the generic DrawTarget path at every word
// alignment, every glyph row boundary and several horizontal clipping points.
macro_rules! compare {
    ($target:ident,$pitch:literal,$ascii:ident,$color:expr) => {{
        let ascii = $ascii::default();
        let text = "A気圧ｶ🙂Z";
        for x in (0..20).chain(62..=80) {
            for right in [37, 48, 64, 77, 80] {
                let origin = Point::new(x, 3);
                let mut reference = [0x1249_96ab; $pitch * 16];
                let mut dst = $target::<$pitch, 16>::new(&mut reference, 0).unwrap();
                let end = JAPANESE
                    .draw(&mut dst, origin, right, text, $color)
                    .unwrap();
                assert!(end <= right || end == x);
                for split in 3..=13 {
                    let mut actual = [0x1249_96ab; $pitch * 16];
                    let (a, b) = actual.split_at_mut(split * $pitch);
                    for (words, top) in [(a, 0), (b, split)] {
                        $target::<$pitch, 16>::new(words, top).unwrap().text(
                            &ascii,
                            JAPANESE,
                            origin,
                            right as u16,
                            text,
                            $color,
                        );
                    }
                    assert!(actual == reference, "x={x} right={right} split={split}");
                }
            }
        }
    }};
}

#[test]
fn packed_glyphs_match_individual_pixels() {
    compare!(Raster111, 8, Ascii6x10, Rgb111::new(true, false, true));
    compare!(Raster332, 20, Ascii332, Rgb332::CYAN);
}
