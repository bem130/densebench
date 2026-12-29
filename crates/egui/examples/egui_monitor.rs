#[path = "../../../tools/gallery/monitor.rs"]
mod monitor;
use densebench_egui::paint::paint;
use egui::{Color32, Key, ViewportCommand};
use monitor::Monitor;

struct App(Monitor<String>);

impl eframe::App for App {
    fn ui(&mut self, ui: &mut egui::Ui, _: &mut eframe::Frame) {
        ui.input(|input| {
            for (k, key) in [
                (Key::Num1, "1"),
                (Key::Num2, "2"),
                (Key::Num3, "3"),
                (Key::Space, "space"),
            ] {
                if input.key_pressed(k) {
                    self.0.key(key);
                }
            }
        });
        if ui.input(|i| i.key_pressed(Key::F11)) {
            let full = ui.input(|i| i.viewport().fullscreen.unwrap_or(false));
            ui.ctx()
                .send_viewport_cmd(ViewportCommand::Fullscreen(!full));
        }
        let rect = ui.available_rect_before_wrap();
        ui.painter().rect_filled(rect, 0., Color32::BLACK);
        paint(ui.painter(), rect, [800, 480], &self.0.commands());
        if self.0.running() {
            ui.ctx()
                .request_repaint_after(std::time::Duration::from_millis(16));
        }
    }
}
fn main() -> eframe::Result {
    eframe::run_native(
        "Densebench / egui monitor",
        eframe::NativeOptions {
            viewport: egui::ViewportBuilder::default().with_inner_size([800., 480.]),
            ..Default::default()
        },
        Box::new(|_| Ok(Box::new(App(Monitor::new())))),
    )
}
