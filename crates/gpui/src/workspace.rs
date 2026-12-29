//! 任意の GPUI 要素を配置する可変分割。
use densebench_core::layout::Area;
pub use densebench_core::layout::{Direction, Split, SplitLabels, SplitOptions};
use gpui::{
    AnyElement, App, Context, CursorStyle, FocusHandle, KeyDownEvent, MouseButton, MouseDownEvent,
    MouseMoveEvent, MouseUpEvent, Pixels, Point, Window, canvas, div, prelude::*, px, rgb,
};

type Content = dyn Fn(usize, &mut Window, &mut App) -> AnyElement;

#[derive(Clone, Copy)]
enum Drag<const N: usize> {
    Divider(usize, Point<Pixels>, Split<N>),
    Header(usize),
}

/// RGB 各 8 bit で指定する標準見出しと境界の配色。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct SplitTheme {
    pub header: u32,
    pub title: u32,
    pub divider: u32,
    pub accent: u32,
}

impl SplitTheme {
    pub const DARK: Self = Self {
        header: 0x202020,
        title: 0xffffff,
        divider: 0x383838,
        accent: 0x52baff,
    };
    pub const LIGHT: Self = Self {
        header: 0xeeeeee,
        title: 0,
        divider: 0xcccccc,
        accent: 0x005aa0,
    };
}

pub struct SplitView<const N: usize> {
    pub theme: SplitTheme,
    pub labels: SplitLabels,
    options: SplitOptions,
    pub layout: Split<N>,
    titles: [&'static str; N],
    content: Box<Content>,
    area: Area,
    origin: Point<Pixels>,
    drag: Option<Drag<N>>,
    focus: Vec<FocusHandle>,
}

impl<const N: usize> SplitView<N> {
    pub fn new(
        titles: [&'static str; N],
        content: impl Fn(usize, &mut Window, &mut App) -> AnyElement + 'static,
    ) -> Self {
        Self {
            theme: SplitTheme::DARK,
            labels: SplitLabels {
                swap: "⇄",
                ..SplitLabels::ENGLISH
            },
            options: SplitOptions::default(),
            layout: Split::default(),
            titles,
            content: Box::new(content),
            area: Area::new(0, 0, 0, 0),
            origin: Point::default(),
            drag: None,
            focus: Vec::new(),
        }
    }
    pub fn with_options(self, options: SplitOptions) -> Self {
        Self { options, ..self }
    }
    pub fn with_theme(self, theme: SplitTheme) -> Self {
        Self { theme, ..self }
    }
    pub fn with_labels(self, labels: SplitLabels) -> Self {
        Self { labels, ..self }
    }
    pub fn with_layout(self, layout: Split<N>) -> Self {
        Self { layout, ..self }
    }
    pub fn set_layout(&mut self, layout: Split<N>, cx: &mut Context<Self>) {
        self.layout = layout;
        self.drag = None;
        cx.notify();
    }

    fn key(&mut self, event: &KeyDownEvent, window: &mut Window, cx: &mut Context<Self>) {
        let k = &event.keystroke;
        if k.modifiers.control || k.modifiers.platform || k.modifiers.alt {
            return;
        }
        let Some(index) = self.focus.iter().position(|f| f.is_focused(window)) else {
            return;
        };
        if k.key == "escape" {
            match self.drag.take() {
                Some(Drag::Divider(_, _, start)) => self.layout = start,
                Some(Drag::Header(_)) => {}
                None if self.options.maximize && self.layout.maximized().is_some() => {
                    self.layout = self.layout.maximize(None)
                }
                None => return,
            }
        } else if self.drag.is_none() {
            let header = index < N;
            let slot = if header {
                let Some(pane) = self.layout.panes(self.area).find(|p| p.id == index) else {
                    return;
                };
                pane.slot
            } else {
                index - N
            };
            let step = if k.modifiers.shift { 1 } else { 8 };
            let delta = match (k.key.as_str(), self.layout.columns(self.area)) {
                ("left", true) | ("up", false) => -step,
                ("right", true) | ("down", false) => step,
                ("home", _) => -65535,
                ("end", _) => 65535,
                ("enter", _) if header && self.options.maximize && N > 1 => 0,
                _ => return,
            };
            if (header && delta != 0 && !self.options.reorder) || (!header && !self.options.resize)
            {
                return;
            }
            self.layout = if !header {
                self.layout.resize(self.area, slot, delta)
            } else if delta == 0 {
                self.layout
                    .maximize(self.layout.maximized().is_none().then_some(index))
            } else {
                self.layout.move_panel(
                    slot,
                    if delta.abs() == 65535 {
                        delta
                    } else {
                        delta.signum()
                    },
                )
            };
        } else {
            return;
        }
        cx.stop_propagation();
        cx.notify();
    }
}

impl<const N: usize> Render for SplitView<N> {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let weak = cx.entity().downgrade();
        let theme = self.theme;
        let area = self.area;
        let origin = self.origin;
        if self.focus.is_empty() {
            self.focus = (0..2 * N - 1)
                .map(|_| cx.focus_handle().tab_stop(true))
                .collect();
        }
        let columns = self.layout.columns(area);
        let measure = canvas(
            move |b, window, app| {
                let next = Area::new(
                    0,
                    0,
                    f32::from(b.size.width).floor() as u16,
                    f32::from(b.size.height).floor() as u16,
                );
                if next != area || b.origin != origin {
                    window.defer(app, move |_, app| {
                        let _ = weak.update(app, |this, cx| {
                            this.area = next;
                            this.origin = b.origin;
                            this.drag = None;
                            cx.notify();
                        });
                    });
                }
            },
            |_, _, _, _| {},
        )
        .absolute()
        .size_full();
        let mut root = div()
            .relative()
            .size_full()
            .overflow_hidden()
            .child(measure)
            .on_key_down(cx.listener(Self::key))
            .on_mouse_move(cx.listener(|this, e: &MouseMoveEvent, _, cx| {
                if let Some(Drag::Divider(slot, start, layout)) = this.drag
                    && e.pressed_button == Some(MouseButton::Left)
                {
                    let offset = if layout.columns(this.area) {
                        e.position.x - start.x
                    } else {
                        e.position.y - start.y
                    };
                    this.layout = layout.resize(this.area, slot, f32::from(offset).round() as i32);
                    cx.notify();
                }
            }))
            .on_mouse_up(
                MouseButton::Left,
                cx.listener(|this, e: &MouseUpEvent, _, cx| {
                    if let Some(Drag::Header(slot)) = this.drag.take() {
                        let p = e.position - this.origin;
                        this.layout = this.layout.drop_at(
                            this.area,
                            slot,
                            f32::from(p.x).floor() as i32,
                            f32::from(p.y).floor() as i32,
                        );
                        cx.notify();
                    }
                }),
            )
            .on_mouse_up_out(
                MouseButton::Left,
                cx.listener(|this, _, _, cx| {
                    if this.drag.take().is_some() {
                        cx.notify();
                    }
                }),
            );
        let place = |a: Area| {
            div()
                .absolute()
                .left(px(a.x as f32))
                .top(px(a.y as f32))
                .w(px(a.width.into()))
                .h(px(a.height.into()))
                .overflow_hidden()
        };
        for pane in self.layout.panes(area) {
            let id = pane.id;
            let slot = pane.slot;
            let mut region = place(pane.area).flex().flex_col();
            if !self.titles[id].is_empty() {
                let full = self.layout.maximized().is_some();
                let movable = N > 1 && !full && self.options.reorder;
                let interactive = movable || (N > 1 && self.options.maximize);
                let mut header = div()
                    .flex()
                    .items_center()
                    .gap_2()
                    .px_1()
                    .bg(rgb(theme.header))
                    .text_color(rgb(theme.title))
                    .child(
                        div()
                            .id(("title", id))
                            .flex_1()
                            .when(movable, |s| s.cursor(CursorStyle::OpenHand))
                            .when(interactive, |s| {
                                s.track_focus(&self.focus[id])
                                    .when(self.focus[id].is_focused(window), |s| {
                                        s.text_color(rgb(theme.accent))
                                    })
                                    .on_mouse_down(
                                        MouseButton::Left,
                                        cx.listener(move |this, _, window, cx| {
                                            this.focus[id].focus(window);
                                            if movable {
                                                this.drag = Some(Drag::Header(slot));
                                            }
                                            cx.notify();
                                            cx.stop_propagation();
                                        }),
                                    )
                            })
                            .child(self.titles[id]),
                    );
                if movable {
                    header = header.child(
                        div()
                            .id(("swap", id))
                            .cursor_pointer()
                            .child(self.labels.swap)
                            .on_click(cx.listener(move |this, _, _, cx| {
                                this.set_layout(this.layout.swap(slot, (slot + 1) % N), cx)
                            })),
                    );
                }
                if N > 1 && self.options.maximize {
                    header = header.child(
                        div()
                            .id(("max", id))
                            .cursor_pointer()
                            .child(if full {
                                self.labels.restore
                            } else {
                                self.labels.maximize
                            })
                            .on_click(cx.listener(move |this, _, _, cx| {
                                this.set_layout(this.layout.maximize((!full).then_some(id)), cx)
                            })),
                    );
                }
                region = region.child(header);
            }
            root = root.child(
                region.child(
                    div()
                        .flex_1()
                        .min_h_0()
                        .overflow_hidden()
                        .child((self.content)(id, window, cx)),
                ),
            );
            if let Some(bar) = pane.divider {
                if !self.options.resize {
                    root = root.child(place(bar).bg(rgb(theme.divider)));
                    continue;
                }
                root = root.child(
                    place(bar)
                        .id(("split", slot))
                        .track_focus(&self.focus[N + slot])
                        .bg(rgb(theme.divider))
                        .when(self.focus[N + slot].is_focused(window), |s| {
                            s.bg(rgb(theme.accent))
                        })
                        .cursor(if columns {
                            CursorStyle::ResizeColumn
                        } else {
                            CursorStyle::ResizeRow
                        })
                        .hover(|s| s.bg(rgb(theme.accent)))
                        .on_mouse_down(
                            MouseButton::Left,
                            cx.listener(move |this, e: &MouseDownEvent, window, cx| {
                                this.focus[N + slot].focus(window);
                                this.drag = Some(Drag::Divider(slot, e.position, this.layout));
                                cx.stop_propagation();
                            }),
                        ),
                );
            }
        }
        root
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use gpui::{Modifiers, TestAppContext, point};

    #[gpui::test]
    fn divider_moves_in_window(cx: &mut TestAppContext) {
        let (view, cx) = cx.add_window_view(|_, cx| {
            let _ = cx;
            SplitView::new(["A", "B", "C"], |_, _, _| div().into_any_element())
        });
        let (a, s) = cx.update(|_, app| (view.read(app).area, view.read(app).layout));
        assert!(a.width > 100 && a.height > 100);
        let b = s.panes(a).next().unwrap().divider.unwrap();
        let start = point(px(b.x as f32 + 2.), px(b.y as f32 + 2.));
        let end = start + point(px(30.), px(30.));
        cx.simulate_mouse_down(start, MouseButton::Left, Modifiers::none());
        cx.simulate_mouse_move(end, MouseButton::Left, Modifiers::none());
        cx.simulate_mouse_up(end, MouseButton::Left, Modifiers::none());
        cx.update(|_, app| assert_eq!(view.read(app).layout, s.resize(a, 0, 30)));
        let arrow = if s.columns(a) { "right" } else { "down" };
        cx.simulate_keystrokes(arrow);
        cx.update(|_, app| assert_eq!(view.read(app).layout, s.resize(a, 0, 30).resize(a, 0, 8)));
    }

    #[gpui::test]
    fn profile_split(cx: &mut TestAppContext) {
        for options in [SplitOptions::default(), SplitOptions::FIXED] {
            let (view, cx) = cx.add_window_view(|_, _| {
                SplitView::new(["A", "B", "C"], |_, _, _| div().into_any_element())
                    .with_options(options)
            });
            let (a, layout) = cx.update(|_, app| (view.read(app).area, view.read(app).layout));
            let bar = layout.panes(a).next().unwrap().divider.unwrap();
            let start = point(px(bar.x as f32 + 2.), px(bar.y as f32 + 2.));
            cx.simulate_mouse_down(start, MouseButton::Left, Modifiers::none());
            let mut times = Vec::with_capacity(120);
            let mut pos = start;
            for step in 0..140 {
                let offset = px((step % 40 + 10) as f32);
                pos = start + point(offset, offset);
                let t = std::time::Instant::now();
                cx.simulate_mouse_move(pos, MouseButton::Left, Modifiers::none());
                if step >= 20 {
                    times.push(t.elapsed());
                }
                let expected = if options.resize {
                    layout.resize(a, 0, step % 40 + 10)
                } else {
                    layout
                };
                cx.update(|_, app| assert_eq!(view.read(app).layout, expected));
            }
            cx.simulate_mouse_up(pos, MouseButton::Left, Modifiers::none());
            times.sort_unstable();
            println!(
                "GPUI resize={} median={:?} p95={:?}",
                options.resize, times[59], times[113]
            );
        }
    }

    #[gpui::test]
    fn swap_restore_and_cancel(cx: &mut TestAppContext) {
        let (view, cx) = cx.add_window_view(|_, _| {
            SplitView::new(["A", "B", "C"], |_, _, _| div().into_any_element())
        });
        let (a, initial) = cx.update(|_, app| (view.read(app).area, view.read(app).layout));
        let last = initial.panes(a).last().unwrap().area;
        let start = point(px(8.), px(8.));
        let end = point(px(last.x as f32 + 8.), px(last.y as f32 + 8.));
        cx.simulate_mouse_down(start, MouseButton::Left, Modifiers::none());
        cx.simulate_mouse_move(end, MouseButton::Left, Modifiers::none());
        cx.simulate_mouse_up(end, MouseButton::Left, Modifiers::none());
        cx.update(|_, app| assert_eq!(view.read(app).layout, initial.swap(0, 2)));
        cx.simulate_keystrokes("enter");
        cx.update(|_, app| assert_eq!(view.read(app).layout.maximized(), Some(0)));
        cx.simulate_keystrokes("escape home");
        cx.update(|_, app| assert_eq!(view.read(app).layout, initial));
        cx.simulate_mouse_down(start, MouseButton::Left, Modifiers::none());
        cx.simulate_mouse_move(end, MouseButton::Left, Modifiers::none());
        cx.simulate_keystrokes("escape");
        cx.simulate_mouse_up(end, MouseButton::Left, Modifiers::none());
        cx.update(|_, app| assert_eq!(view.read(app).layout, initial));
    }
}
