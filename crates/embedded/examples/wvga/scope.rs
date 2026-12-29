//! 計測画面の描画。マイコン、QEMU、比較用画像に同じ処理を使用する。
use super::{
    signals::{self, Traces},
    trace::Display,
};
use densebench_embedded::{DecimalPlaces, chart::Plot};
use embedded_graphics::{prelude::*, primitives::Rectangle};

pub fn render<D: Display, const W: usize, const STEP: usize, const SPAN: u16>(
    screen: &mut D,
    font: &D::Font,
    model: &Traces<W, STEP, SPAN>,
    spare: Option<i32>,
) {
    let sw = screen.bounding_box().size.width as i32;
    let span = i32::from(SPAN);
    let band = span + 50;
    let h = band * 3 + 42;
    let graph_x = sw - 10 - W as i32;
    let pitch = (h - 174) / 17;
    let table = h - 126;
    let footer = h - 18;
    let resolution = match (sw, h) {
        (800, 480) => "800 x 480",
        (800, 600) => "800 x 600",
        (1280, 720) => "1280 x 720",
        (1920, 1080) => "1920 x 1080",
        _ => "",
    };
    let text = |s: &mut D, x, y, value: &str, color| {
        s.label(font, Point::new(x, y), sw as u16, value, D::ink(color));
    };
    let rect = |s: &mut D, x, y, w, h, color| {
        s.fill_solid(
            &Rectangle::new(Point::new(x, y), Size::new(w, h)),
            D::ink(color),
        )
        .unwrap();
    };
    let number = |s: &mut D, right, y, value, places, color| {
        let v = DecimalPlaces::new(places).unwrap().format(value);
        text(s, right - 6 * v.as_str().len() as i32, y, v.as_str(), color);
    };
    let bounds = screen.bounding_box();
    let intersects = |y: i32, h: i32| {
        bounds.top_left.y < y + h && y < bounds.top_left.y + bounds.size.height as i32
    };
    let palette = [6, 3, 2];
    screen.clear(D::ink(0)).unwrap();
    if intersects(0, 22) {
        rect(screen, 0, 0, sw as u32, 21, 9);
        text(screen, 6, 6, "DBDS  /  SENSOR 2027", 7);
        text(screen, 144, 6, "模擬", 3);
        text(screen, 194, 6, "3 / 17", 7);
        text(screen, 252, 6, "表示幅  2.000 s", 6);
        text(screen, 393, 6, "縦軸固定", 7);
        text(screen, 510, 6, "時刻  -2.0 ... 0.0 s", 7);
        text(screen, sw - 90, 6, resolution, 6);
    }
    rect(screen, 180, 22, 2, (h - 40) as u32, 11);
    text(screen, 6, 28, "信号", 7);
    text(screen, 104, 28, "最新値", 7);
    for (id, name) in signals::NAMES.iter().enumerate() {
        let y = 45 + id as i32 * pitch + (pitch - 18) / 2;
        if !intersects(y - 3, 18) {
            continue;
        }
        let slot = model.ids.iter().position(|&i| i == id);
        let ink = slot.map_or(7, |i| palette[i]);
        if slot.is_some() {
            rect(screen, 0, y - 3, 180, 16, 9);
            rect(screen, 0, y - 3, 3, 16, ink);
        }
        text(screen, 8, y, name, ink);
        if let Some(v) = model.latest[id] {
            number(screen, 141, y, v, signals::decimals(id), ink);
        } else {
            text(screen, 123, y, "---", 1);
        }
        text(screen, 147, y, signals::unit(id), ink);
    }
    if intersects(table, 106) {
        rect(screen, 0, table, 180, 1, 11);
        text(screen, 8, table + 10, "区間内の標本数", 7);
        let mut count = 0;
        for (i, &id) in model.ids.iter().enumerate() {
            let y = table + 28 + i as i32 * 17;
            text(screen, 8, y, signals::NAMES[id], palette[i]);
            let n = i32::from(signals::RATES[id]) * 2;
            number(screen, 161, y, n, 0, palette[i]);
            count += n;
        }
        text(screen, 8, table + 86, "合計", 7);
        number(screen, 161, table + 86, count, 0, 7);
    }
    for (row, &id) in model.ids.iter().enumerate() {
        let top = 22 + row as i32 * band;
        if !intersects(top, band) {
            continue;
        }
        let color = palette[row];
        let axis = signals::axis(id);
        let (lo, hi) = axis.limits();
        if intersects(top, 18) {
            rect(screen, 184, top, (sw - 184) as u32, 18, 8);
            rect(screen, 184, top, 3, 18, color);
            text(screen, 192, top + 4, signals::NAMES[id], color);
            text(screen, 270, top + 4, signals::unit(id), color);
            number(screen, 375, top + 4, signals::RATES[id].into(), 0, 7);
            text(screen, 381, top + 4, "Hz", 7);
            if let Some(v) = model.latest[id] {
                number(screen, sw - 56, top + 4, v, signals::decimals(id), color);
                text(screen, sw - 50, top + 4, signals::unit(id), color);
            }
        }
        let grid = intersects(top + 24, span + 1);
        let labels = intersects(top + span + 30, 10);
        for i in 0..=20 {
            let x = graph_x + (i * (W as i32 / 20)).min(W as i32 - 1);
            if grid {
                rect(
                    screen,
                    x,
                    top + 24,
                    1,
                    span as u32 + 1,
                    if i % 5 == 0 { 11 } else { 8 },
                );
            }
            if labels && i % 5 == 0 {
                number(screen, (x + 12).min(sw - 23), top + span + 30, i - 20, 1, 7);
            }
        }
        text(screen, sw - 17, top + span + 30, "s", 7);
        let divisions = if id < 2 { 6 } else { 4 };
        for i in 0..=divisions {
            let y = top + 24 + span * i / divisions;
            if !intersects(y - 4, 10) {
                continue;
            }
            rect(screen, graph_x, y, W as u32, 1, 11);
            number(
                screen,
                graph_x - 6,
                y - 4,
                hi - i * (hi - lo) / divisions,
                signals::decimals(id),
                7,
            );
        }
        let plot = Plot {
            area: Rectangle::new(
                Point::new(graph_x, top + 24),
                Size::new(W as u32, span as u32 + 1),
            ),
            axis,
            signal: D::ink(color),
            warning: D::ink(1),
            dot: if signals::RATES[id] < 20 { 3 } else { 2 },
        };
        assert!(plot.draw_rolling(&model.data[row], screen).unwrap());
        rect(screen, 184, top + band - 1, (sw - 184) as u32, 1, 11);
    }
    if intersects(footer, 18) {
        rect(screen, 0, footer, sw as u32, 1, 11);
        text(screen, 6, footer + 4, "模擬データ  /  6 系統", 7);
        rect(screen, 193, footer + 5, 7, 7, 1);
        text(screen, 205, footer + 4, "欠測または表示範囲外", 7);
        text(screen, 456, footer + 4, "列ごとの最小値と最大値", 7);
        text(screen, sw - 170, footer + 4, "CPU 余裕率", 7);
        if let Some(value) = spare {
            number(
                screen,
                sw - 22,
                footer + 4,
                value,
                1,
                if value < 0 { 1 } else { 2 },
            );
            text(screen, sw - 18, footer + 4, "%", 7);
        } else {
            text(screen, sw - 76, footer + 4, "未計測", 3);
        }
    }
}
