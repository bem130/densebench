#[path = "../../../tools/gallery/monitor.rs"]
mod monitor;
use densebench_gpui::paint::surface;
use gpui::{
    App, Application, Bounds, Context, FocusHandle, KeyDownEvent, SharedString, Window,
    WindowBounds, WindowOptions, div, font, prelude::*, px, rgb, size,
};
use monitor::Monitor;

struct AppView {
    focus: FocusHandle,
    monitor: Monitor<SharedString>,
}
impl Render for AppView {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        if self.monitor.running() {
            window.request_animation_frame();
        }
        div()
            .size_full()
            .bg(rgb(0))
            .track_focus(&self.focus)
            .on_key_down(cx.listener(|this, e: &KeyDownEvent, w, cx| {
                let key = e.keystroke.key.as_str();
                if key == "f11" {
                    w.toggle_fullscreen();
                } else if this.monitor.key(key) {
                    cx.notify();
                }
            }))
            .child(surface(
                [800, 480],
                self.monitor.commands(),
                font("Consolas"),
            ))
    }
}
fn main() {
    Application::new().run(|cx: &mut App| {
        let preview = std::env::var_os("DBDS_GALLERY").is_some();
        let bounds = Bounds::centered(None, size(px(800.), px(480.)), cx);
        cx.open_window(
            WindowOptions {
                window_bounds: Some(WindowBounds::Windowed(bounds)),
                titlebar: Some(gpui::TitlebarOptions {
                    title: Some("Densebench / GPUI monitor".into()),
                    ..Default::default()
                }),
                focus: !preview,
                ..Default::default()
            },
            |window, cx| {
                cx.new(|cx| {
                    let focus = cx.focus_handle();
                    focus.focus(window);
                    AppView {
                        focus,
                        monitor: Monitor::new(),
                    }
                })
            },
        )
        .unwrap();
        if !preview {
            cx.activate(true);
        }
    });
}
