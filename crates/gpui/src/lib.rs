//! GPUI 用の可変分割と数値入力。各パネルに任意の要素を配置できる。
pub use densebench_core::{Action, Control, DEFAULT_PARTS, Part, Slider};
pub mod paint;
pub mod workspace;
use gpui::{
    App, Bounds, Context, EventEmitter, FocusHandle, Focusable, KeyDownEvent, MouseButton,
    MouseDownEvent, MouseMoveEvent, Pixels, Window, canvas, div, fill, point, prelude::*, px, rgb,
    size,
};
use std::{cell::Cell, rc::Rc};
pub use workspace::{Direction, Split, SplitLabels, SplitOptions, SplitTheme, SplitView};

pub struct Changed(pub i32);

pub struct SliderView {
    control: Control,
    parts: Vec<Part>,
    focus: FocusHandle,
    draft: Option<String>,
    dragging: bool,
    rail: Rc<Cell<Option<Bounds<Pixels>>>>,
}

impl EventEmitter<Changed> for SliderView {}
impl Focusable for SliderView {
    fn focus_handle(&self, _: &App) -> FocusHandle {
        self.focus.clone()
    }
}

impl SliderView {
    pub fn new(control: Control, cx: &mut Context<Self>) -> Self {
        Self {
            control,
            parts: DEFAULT_PARTS.to_vec(),
            focus: cx.focus_handle().tab_stop(true),
            draft: None,
            dragging: false,
            rail: Rc::new(Cell::new(None)),
        }
    }

    pub fn with_parts(mut self, parts: &[Part]) -> Self {
        self.parts.clear();
        for part in parts {
            if !self.parts.contains(part) {
                self.parts.push(*part);
            }
        }
        self
    }

    pub fn control(&self) -> Control {
        self.control
    }

    pub fn set_control(&mut self, next: Control, cx: &mut Context<Self>) {
        let old = self.control.slider().value();
        self.control = next;
        self.draft = None;
        let value = next.slider().value();
        if value != old {
            cx.emit(Changed(value));
        }
        cx.notify();
    }

    pub fn dispatch(&mut self, action: Action, cx: &mut Context<Self>) {
        self.set_control(self.control.update(action), cx);
    }

    fn point(&mut self, x: Pixels, cx: &mut Context<Self>) {
        if let Some(bounds) = self.rail.get() {
            let p = f64::from(x - bounds.left()) / f64::from(bounds.size.width);
            self.set_control(self.control.point(p), cx);
        }
    }

    fn key(&mut self, event: &KeyDownEvent, _: &mut Window, cx: &mut Context<Self>) {
        let k = &event.keystroke;
        if k.modifiers.control || k.modifiers.platform || k.modifiers.alt {
            return;
        }
        let current = self.control.slider();
        match k.key.as_str() {
            "left" | "down" => self.dispatch(Action::Decrease, cx),
            "right" | "up" => self.dispatch(Action::Increase, cx),
            "home" => self.dispatch(Action::Set(current.min()), cx),
            "end" => self.dispatch(Action::Set(current.max()), cx),
            "escape" if self.draft.is_some() => self.draft = None,
            "enter" if self.draft.is_some() => {
                if let Some(n) = self.draft.take().and_then(|s| s.parse().ok()) {
                    self.dispatch(Action::Set(n), cx);
                }
            }
            "backspace" if self.draft.is_some() => {
                self.draft.as_mut().unwrap().pop();
            }
            text if self.parts.contains(&Part::Value)
                && text.len() == 1
                && (text == "-" || text.as_bytes()[0].is_ascii_digit()) =>
            {
                let draft = self.draft.get_or_insert_with(String::new);
                if draft.len() < 11 && (text != "-" || draft.is_empty()) {
                    draft.push_str(text);
                }
            }
            _ => return,
        }
        cx.stop_propagation();
        cx.notify();
    }
}

impl Render for SliderView {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let v = self.control.slider().view();
        let focused = self.focus.is_focused(window);
        let mut row = div()
            .id("dbds-slider")
            .flex()
            .items_center()
            .gap_1()
            .w_full()
            .track_focus(&self.focus)
            .border_1()
            .border_color(rgb(if focused { 0xffa500 } else { 0x444444 }))
            .on_key_down(cx.listener(Self::key))
            .on_mouse_down(
                MouseButton::Left,
                cx.listener(|this, _, window, _| this.focus.focus(window)),
            )
            .on_mouse_up(
                MouseButton::Left,
                cx.listener(|this, _, _, _| this.dragging = false),
            )
            .on_mouse_up_out(
                MouseButton::Left,
                cx.listener(|this, _, _, _| this.dragging = false),
            );
        for part in &self.parts {
            row = match part {
                Part::Value => row.child(
                    div()
                        .px_1()
                        .child(self.draft.clone().unwrap_or_else(|| v.value.to_string())),
                ),
                Part::Decrease | Part::Increase => {
                    let (label, action, enabled) = if *part == Part::Decrease {
                        ("◀", Action::Decrease, v.decrease)
                    } else {
                        ("▶", Action::Increase, v.increase)
                    };
                    row.child(
                        div()
                            .id(label)
                            .px_2()
                            .opacity(if enabled { 1.0 } else { 0.45 })
                            .child(label)
                            .when(enabled, |b| {
                                b.cursor_pointer().on_click(
                                    cx.listener(move |this, _, _, cx| this.dispatch(action, cx)),
                                )
                            }),
                    )
                }
                Part::Rail => {
                    let slot = self.rail.clone();
                    let fraction = self.control.fraction() as f32;
                    row.child(
                        div()
                            .flex_1()
                            .px_2()
                            .h_6()
                            .cursor_pointer()
                            .on_mouse_down(
                                MouseButton::Left,
                                cx.listener(|this, e: &MouseDownEvent, window, cx| {
                                    this.focus.focus(window);
                                    this.dragging = true;
                                    this.point(e.position.x, cx);
                                }),
                            )
                            .on_mouse_move(cx.listener(|this, e: &MouseMoveEvent, _, cx| {
                                if this.dragging && e.pressed_button == Some(MouseButton::Left) {
                                    this.point(e.position.x, cx);
                                }
                            }))
                            .child(
                                canvas(
                                    move |bounds, _, _| slot.set(Some(bounds)),
                                    move |bounds, _, window, _| {
                                        let center = bounds.center();
                                        let x = bounds.left() + bounds.size.width * fraction;
                                        window.paint_quad(fill(
                                            Bounds::new(
                                                point(bounds.left(), center.y - px(1.)),
                                                size(bounds.size.width, px(2.)),
                                            ),
                                            rgb(0x777777),
                                        ));
                                        window.paint_quad(fill(
                                            Bounds::new(
                                                point(x - px(5.), center.y - px(5.)),
                                                size(px(10.), px(10.)),
                                            ),
                                            rgb(0x52baff),
                                        ));
                                    },
                                )
                                .size_full(),
                            ),
                    )
                }
            };
        }
        row
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use gpui::{Modifiers, TestAppContext};

    #[gpui::test]
    fn input_paths(cx: &mut TestAppContext) {
        let slider = Slider::new(-100, 100, 20).unwrap();
        let (view, cx) = cx.add_window_view(|_, cx| SliderView::new(Control::linear(slider), cx));
        let rail = cx.update(|_, app| view.read(app).rail.get().unwrap());
        cx.simulate_click(rail.center(), Modifiers::none());
        cx.update(|_, app| assert_eq!(view.read(app).control().slider().value(), 0));
        for (keys, expected) in [
            ("right", 1),
            ("9 8 enter", 98),
            ("1 2 escape", 98),
            ("9 9 9 enter", 98),
            ("end right", 100),
            ("home left", -100),
        ] {
            cx.simulate_keystrokes(keys);
            cx.update(|_, app| {
                assert_eq!(
                    view.read(app).control().slider().value(),
                    expected,
                    "{keys}"
                )
            });
        }
    }
}
