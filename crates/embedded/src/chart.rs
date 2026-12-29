//! 各列の極値と欠測を保持する波形描画。描画先は一画面でも走査用の帯でもよい。
pub use densebench_core::chart::{
    Axis, Column, Envelope, Projection, RollingProjection, Segment, Window,
};
use embedded_graphics::{prelude::*, primitives::Rectangle};

#[derive(Clone, Copy, Debug)]
pub struct Plot<C> {
    pub area: Rectangle,
    pub axis: Axis,
    pub signal: C,
    pub warning: C,
    pub dot: u8,
}

impl<C: PixelColor> Plot<C> {
    /// 各列の最小値と最大値を結ぶ。別の列への補間は行わない。
    /// 欠測は帯で、範囲外の値は境界上の印で区別する。
    pub fn draw<const W: usize, D: DrawTarget<Color = C>>(
        &self,
        signal: &Envelope<W>,
        target: &mut D,
    ) -> Result<(), D::Error> {
        let Some(span) = self
            .area
            .size
            .height
            .checked_sub(1)
            .and_then(|v| u16::try_from(v).ok())
        else {
            return Ok(());
        };
        self.segments(
            W,
            signal
                .columns()
                .map(|c| Segment::project(c, self.axis, span))
                .enumerate(),
            target,
        )
    }

    /// 同一の軸と高さで作成した投影を再利用する。条件が異なる場合は描画せず false を返す。
    pub fn draw_projected<const W: usize, D: DrawTarget<Color = C>>(
        &self,
        view: &Projection<W>,
        target: &mut D,
    ) -> Result<bool, D::Error> {
        if self.axis != view.axis() || self.area.size.height != u32::from(view.span()) + 1 {
            return Ok(false);
        }
        self.segments(W, view.segments().iter().copied().enumerate(), target)?;
        Ok(true)
    }

    /// 帯の外に中心がある点も、点径または上下限の印が帯に届けば描画する。
    pub fn draw_rolling<const STEP: usize, const COUNT: usize, D: DrawTarget<Color = C>>(
        &self,
        view: &RollingProjection<STEP, COUNT>,
        target: &mut D,
    ) -> Result<bool, D::Error> {
        if self.axis != view.axis() || self.area.size.height != u32::from(view.span()) + 1 {
            return Ok(false);
        }
        let clip = self.area.intersection(&target.bounding_box());
        let Some(last) = clip.bottom_right() else {
            return Ok(true);
        };
        let margin = u16::from(self.dot / 2).max(1);
        let lo = ((clip.top_left.y - self.area.top_left.y) as u16).saturating_sub(margin);
        let hi = ((last.y - self.area.top_left.y) as u16).saturating_add(margin);
        let direct = self.dot == 2
            && self.area.size.width == (STEP * COUNT) as u32
            && self.area.size.width == clip.size.width;
        for (start, block) in view.overlapping(lo, hi) {
            if direct && !block.iter().any(|c| c.missing() || c.above() || c.below()) {
                // 信号の各列を 1 画素間隔で描く場合は除算と左右のクリップを省ける。
                let base = self.area.top_left.x + start as i32;
                for (i, column) in block.iter().enumerate() {
                    let Some((a, b)) = column.rows() else {
                        continue;
                    };
                    let y = (self.area.top_left.y + i32::from(a)).max(clip.top_left.y);
                    let bottom = (self.area.top_left.y + i32::from(b))
                        .saturating_add(1)
                        .min(last.y);
                    if bottom >= y {
                        let x = base + i as i32;
                        let width = if x == last.x { 1 } else { 2 };
                        target.fill_solid(
                            &Rectangle::new(
                                Point::new(x, y),
                                Size::new(width, (bottom - y + 1) as u32),
                            ),
                            self.signal,
                        )?;
                    }
                }
            } else {
                let visible = block
                    .iter()
                    .copied()
                    .enumerate()
                    .map(|(i, c)| (start + i, c));
                self.segments(STEP * COUNT, visible, target)?;
            }
        }
        Ok(true)
    }

    fn segments<D: DrawTarget<Color = C>>(
        &self,
        width: usize,
        columns: impl Iterator<Item = (usize, Segment)>,
        target: &mut D,
    ) -> Result<(), D::Error> {
        let area = self.area;
        let clip = area.intersection(&target.bounding_box());
        let Some(last) = clip.bottom_right() else {
            return Ok(());
        };
        let Some(end) = area.bottom_right() else {
            return Ok(());
        };
        let top = area.top_left.y;
        let diameter = i32::from(self.dot.max(1));
        let half = (diameter - 1) / 2;
        let mark = |target: &mut D, x: i32, y: i32, bottom: i32, color: C| {
            if y > last.y || bottom < clip.top_left.y {
                return Ok(());
            }
            let left = x.saturating_sub(half).max(clip.top_left.x);
            let right = x.saturating_add(diameter - 1 - half).min(last.x);
            let y = y.max(clip.top_left.y);
            let bottom = bottom.min(last.y);
            if left <= right && y <= bottom {
                target.fill_solid(
                    &Rectangle::new(
                        Point::new(left, y),
                        Size::new((right - left + 1) as u32, (bottom - y + 1) as u32),
                    ),
                    color,
                )?;
            }
            Ok::<_, D::Error>(())
        };
        for (i, column) in columns {
            let x = self.column(i, width);
            if column.missing() {
                mark(target, x, top, end.y, self.warning)?;
            }
            if let Some((begin, finish)) = column.rows() {
                let y = top + i32::from(begin);
                let bottom = top + i32::from(finish);
                mark(
                    target,
                    x,
                    y.saturating_sub(half),
                    bottom.saturating_add(diameter - 1 - half),
                    self.signal,
                )?;
            }
            if column.above() {
                mark(target, x, top, top.saturating_add(1), self.warning)?;
            }
            if column.below() {
                mark(target, x, end.y.saturating_sub(1), end.y, self.warning)?;
            }
        }
        Ok(())
    }

    fn column(&self, i: usize, columns: usize) -> i32 {
        let w = self.area.size.width;
        let offset = if w == columns as u32 {
            i as u32
        } else {
            (i as u64 * w as u64 / columns as u64) as u32
        };
        self.area.top_left.x.saturating_add_unsigned(offset)
    }
}
