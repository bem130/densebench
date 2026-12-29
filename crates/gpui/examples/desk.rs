#[path = "../../../tools/gallery/workspace.rs"]
mod sample;
use densebench_gpui::{Direction, SplitLabels, SplitTheme, SplitView};
use gpui::{
    App, Application, Bounds, Context, Entity, Window, WindowBounds, WindowOptions, div,
    prelude::*, px, rgb, size,
};
use sample::{FILES, details, initial};

struct Desk {
    focus: gpui::FocusHandle,
    light: bool,
    detail: Entity<SplitView<2>>,
    panels: Entity<SplitView<3>>,
}

impl Desk {
    fn new(window: &mut Window, cx: &mut Context<Self>) -> Self {
        let selected = cx.new(|_| 0usize);
        let source = selected.clone();
        let inner = cx.new(|cx| {
            cx.observe(&source, |_, _, cx| cx.notify()).detach();
            SplitView::new(["内容", "情報"], move |id, _, app| {
                let (name, text) = FILES[*source.read(app)];
                let body = div().px_1();
                if id == 0 {
                    if let Some((title, rest)) =
                        text.strip_prefix("# ").and_then(|s| s.split_once('\n'))
                    {
                        body.child(div().font_weight(gpui::FontWeight::BOLD).child(title))
                            .child(rest)
                            .into_any_element()
                    } else {
                        body.child(text).into_any_element()
                    }
                } else {
                    body.child(format!(
                        "{name}\n{} 行 / {} B",
                        text.lines().count(),
                        text.len()
                    ))
                    .into_any_element()
                }
            })
            .with_labels(SplitLabels::JAPANESE)
            .with_layout(details())
        });
        let detail = inner.clone();
        let panels = cx.new(|cx| {
            cx.observe(&selected, |_, _, cx| cx.notify()).detach();
            SplitView::new(["ファイル", "文書", "詳細"], move |id, _, app| match id {
                0 => div()
                    .flex()
                    .flex_col()
                    .children(FILES.iter().enumerate().map(|(i, &(name, _))| {
                        let selection = selected.clone();
                        div()
                            .id(("file", i))
                            .tab_index(0)
                            .focus(|s| s.bg(rgb(0x005a88)).text_color(rgb(0xffffff)))
                            .cursor_pointer()
                            .child(name)
                            .when(*selection.read(app) == i, |v| {
                                v.bg(rgb(0x004b81)).text_color(rgb(0xffffff))
                            })
                            .on_click(move |_, _, app| {
                                selection.update(app, |s, cx| {
                                    *s = i;
                                    cx.notify();
                                })
                            })
                    }))
                    .into_any_element(),
                1 => div()
                    .p_2()
                    .font_family("Consolas")
                    .child(FILES[*selected.read(app)].1)
                    .into_any_element(),
                _ => inner.clone().into_any_element(),
            })
            .with_labels(SplitLabels::JAPANESE)
            .with_layout(initial())
        });
        let focus = cx.focus_handle();
        focus.focus(window);
        Desk {
            focus,
            panels,
            detail,
            light: false,
        }
    }
}

impl Render for Desk {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let light = self.light;
        let mut tools = div().flex().flex_wrap().gap_3().px_1().child(
            div()
                .text_color(rgb(if light { 0x005a89 } else { 0x52baff }))
                .font_weight(gpui::FontWeight::BOLD)
                .child("DBDS"),
        );
        for (i, (name, dir)) in [
            ("自動", Some(Direction::Auto)),
            ("左右", Some(Direction::Columns)),
            ("上下", Some(Direction::Rows)),
            ("配置を復元", None),
        ]
        .into_iter()
        .enumerate()
        {
            tools = tools.child(
                div()
                    .id(("direction", i))
                    .tab_index(0)
                    .focus(|s| s.bg(rgb(0x005a88)).text_color(rgb(0xffffff)))
                    .cursor_pointer()
                    .child(name)
                    .on_click(cx.listener(move |this, _, _, cx| {
                        this.panels.update(cx, |panel, cx| {
                            let mut split = panel.layout;
                            if let Some(direction) = dir {
                                split.direction = direction;
                            } else {
                                split = initial();
                            }
                            panel.set_layout(split, cx);
                        });
                        if dir.is_none() {
                            this.detail
                                .update(cx, |panel, cx| panel.set_layout(details(), cx));
                        }
                    })),
            );
        }
        tools = tools.child(
            div()
                .id("theme")
                .tab_index(0)
                .focus(|s| s.bg(rgb(0x005a88)).text_color(rgb(0xffffff)))
                .cursor_pointer()
                .child(if light { "ダーク" } else { "ライト" })
                .on_click(cx.listener(|this, _, _, cx| {
                    this.light = !this.light;
                    let theme = if this.light {
                        SplitTheme::LIGHT
                    } else {
                        SplitTheme::DARK
                    };
                    this.panels.update(cx, |p, cx| {
                        p.theme = theme;
                        cx.notify();
                    });
                    this.detail.update(cx, |p, cx| {
                        p.theme = theme;
                        cx.notify();
                    });
                    cx.notify();
                })),
        );
        tools = tools.child(
            div()
                .id("fullscreen")
                .tab_index(0)
                .cursor_pointer()
                .focus(|s| s.bg(rgb(0x005a88)).text_color(rgb(0xffffff)))
                .child(if window.is_fullscreen() {
                    "全画面を解除"
                } else {
                    "全画面"
                })
                .on_click(|_, window, _| window.toggle_fullscreen()),
        );
        div()
            .flex()
            .flex_col()
            .size_full()
            .bg(rgb(if light { 0xffffff } else { 0 }))
            .text_color(rgb(if light { 0x151515 } else { 0xeeeeee }))
            .track_focus(&self.focus)
            .on_key_down(|event, window, cx| {
                let k = &event.keystroke;
                if k.key == "f11" {
                    window.toggle_fullscreen();
                    cx.stop_propagation();
                }
                if k.key == "tab"
                    && !k.modifiers.control
                    && !k.modifiers.platform
                    && !k.modifiers.alt
                {
                    if k.modifiers.shift {
                        window.focus_prev();
                    } else {
                        window.focus_next();
                    }
                    cx.stop_propagation();
                }
            })
            .child(tools)
            .child(div().flex_1().min_h_0().child(self.panels.clone()))
    }
}
fn main() {
    Application::new().run(|cx: &mut App| {
        let preview = std::env::var_os("DBDS_GALLERY").is_some();
        let bounds = Bounds::centered(
            None,
            if preview {
                size(px(800.), px(480.))
            } else {
                size(px(980.), px(600.))
            },
            cx,
        );
        cx.open_window(
            WindowOptions {
                window_bounds: Some(WindowBounds::Windowed(bounds)),
                titlebar: Some(gpui::TitlebarOptions {
                    title: Some("Densebench / GPUI".into()),
                    ..Default::default()
                }),
                focus: !preview,
                ..Default::default()
            },
            |window, cx| cx.new(|cx| Desk::new(window, cx)),
        )
        .unwrap();
        if !preview {
            cx.activate(true);
        }
    });
}

#[gpui::test]
fn keyboard_navigation(cx: &mut gpui::TestAppContext) {
    fn press(cx: &mut gpui::VisualTestContext, keys: &str) {
        for key in keys.split_whitespace() {
            cx.simulate_keystrokes(key);
            cx.simulate_event(gpui::KeyUpEvent {
                keystroke: gpui::Keystroke::parse(key).unwrap(),
            });
        }
    }
    let (desk, cx) = cx.add_window_view(Desk::new);
    press(cx, "tab tab tab enter");
    cx.update(|_, app| {
        assert_eq!(
            desk.read(app).panels.read(app).layout.direction,
            Direction::Rows
        )
    });
    press(cx, "tab enter tab enter");
    cx.update(|_, app| {
        assert_eq!(desk.read(app).panels.read(app).layout, initial());
        assert!(desk.read(app).light);
        assert_eq!(desk.read(app).detail.read(app).theme, SplitTheme::LIGHT);
    });
    press(cx, "tab tab enter");
    cx.update(|_, app| assert_eq!(desk.read(app).panels.read(app).layout.maximized(), Some(0)));
    press(cx, "escape shift-tab shift-tab enter");
    cx.update(|_, app| assert!(!desk.read(app).light));
}
