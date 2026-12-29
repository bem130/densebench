//! 比較ページ用の走査バッファ。PC でファームウェアの描画処理を実行する。
#[path = "wvga/preview.rs"]
mod preview;
use preview::{Screen, scope, signals, trace};

use densebench_embedded::vga::{
    Ascii6x10, Ascii332, Band332, HEIGHT, STRIDE_332, WORDS, WORDS_332, Wvga,
};
use std::{fs, io, path::Path};
const LINES: usize = HEIGHT / 8;

fn save(root: &Path, name: &str, data: &[u32]) -> io::Result<()> {
    let bytes: Vec<_> = data.iter().flat_map(|w| w.to_le_bytes()).collect();
    fs::write(root.join(format!("{name}.bin")), bytes)
}

fn main() -> io::Result<()> {
    let dir = std::env::args()
        .nth(1)
        .unwrap_or("target/gallery".to_string());
    let root = Path::new(&dir);
    fs::create_dir_all(root)?;
    let mut a = Box::new([0; WORDS]);
    let mut b = vec![0; WORDS_332];
    let mono = Ascii6x10::default();
    let color = Ascii332::default();
    let stats = [127, 1, 0, 821423, 830245];
    trace::render(&mut Wvga(&mut a), &mono, 40, stats);
    for (i, words) in b.chunks_mut(STRIDE_332 * LINES).enumerate() {
        trace::render(
            &mut Band332::new(words, i * LINES).unwrap(),
            &color,
            40,
            stats,
        );
    }
    save(root, "trace-111", &a[..])?;
    save(root, "trace-332", &b)?;
    let mut model = signals::Scope::new();
    for (name, mode) in [
        ("scope", Screen::Scope),
        ("imu", Screen::Imu),
        ("trace", Screen::Trace),
    ] {
        let mut commands = Vec::new();
        mode.draw(&mut model, 0, |p| {
            let a = p.area;
            let [r, g, b] = p.rgb;
            commands.push((
                a.x,
                a.y,
                a.width,
                a.height,
                u32::from_be_bytes([0, r, g, b]),
                p.text.map(str::to_owned),
            ));
        });
        fs::write(
            root.join(format!("{name}-canvas.json")),
            serde_json::to_vec(&commands)?,
        )?;
    }
    for (name, ids) in [("scope", signals::DEFAULT), ("imu", signals::FAST)] {
        model.update(ids, 0);
        scope::render(&mut Wvga(&mut a), &mono, &model, None);
        for (i, words) in b.chunks_mut(STRIDE_332 * LINES).enumerate() {
            scope::render(
                &mut Band332::new(words, i * LINES).unwrap(),
                &color,
                &model,
                None,
            );
        }
        save(root, &format!("{name}-111"), &a[..])?;
        save(root, &format!("{name}-332"), &b)?;
    }
    Ok(())
}
