use densebench_egui::{Direction, Split, SplitLabels, SplitOptions, split_with_labels};
#[path = "../../../tools/gallery/workspace.rs"]
mod sample;
use sample::{FILES, details, initial};

struct Workbench {
    layout: Split<3>,
    detail: Split<2>,
    selected: usize,
    files: [String; 3],
    light: bool,
}

impl Default for Workbench {
    fn default() -> Self {
        Self {
            layout: initial(),
            detail: details(),
            selected: 0,
            files: FILES.map(|(_, s)| s.to_owned()),
            light: false,
        }
    }
}

fn visuals(light: bool) -> egui::Visuals {
    if light {
        return egui::Visuals::light();
    }
    let mut v = egui::Visuals::dark();
    v.panel_fill = egui::Color32::BLACK;
    v.window_fill = egui::Color32::BLACK;
    v.extreme_bg_color = egui::Color32::BLACK;
    v.widgets.noninteractive.fg_stroke.color = egui::Color32::from_gray(238);
    v
}

impl eframe::App for Workbench {
    fn ui(&mut self, ui: &mut egui::Ui, _: &mut eframe::Frame) {
        let files = FILES.map(|(name, _)| name);
        let full = ui.input(|i| i.viewport().fullscreen.unwrap_or(false));
        ui.painter()
            .rect_filled(ui.max_rect(), 0., ui.visuals().panel_fill);
        ui.horizontal_wrapped(|ui| {
            ui.strong("DBDS");
            for (label, dir) in [
                ("自動", Direction::Auto),
                ("左右", Direction::Columns),
                ("上下", Direction::Rows),
            ] {
                ui.selectable_value(&mut self.layout.direction, dir, label);
            }
            if ui.button("配置を復元").clicked() {
                self.layout = initial();
                self.detail = details();
            }
            if ui.checkbox(&mut self.light, "ライト").changed() {
                ui.ctx().set_visuals(visuals(self.light));
            }
            if ui
                .button(if full {
                    "全画面を解除"
                } else {
                    "全画面"
                })
                .clicked()
                || ui.input(|i| i.key_pressed(egui::Key::F11))
            {
                ui.ctx()
                    .send_viewport_cmd(egui::ViewportCommand::Fullscreen(!full));
            }
        });
        ui.separator();
        split_with_labels(
            ui,
            &mut self.layout,
            ["ファイル", "編集", "詳細"],
            SplitOptions::default(),
            SplitLabels::JAPANESE,
            |ui, id| match id {
                0 => {
                    for (i, name) in files.iter().enumerate() {
                        ui.selectable_value(&mut self.selected, i, *name);
                    }
                }
                1 => {
                    ui.add_sized(
                        ui.available_size(),
                        egui::TextEdit::multiline(&mut self.files[self.selected])
                            .code_editor()
                            .id_salt(self.selected),
                    );
                }
                _ => split_with_labels(
                    ui,
                    &mut self.detail,
                    ["内容", "情報"],
                    SplitOptions::default(),
                    SplitLabels::JAPANESE,
                    |ui, i| {
                        let text = &self.files[self.selected];
                        if i == 0 {
                            for line in text.split('\n') {
                                if self.selected == 0
                                    && let Some(title) = line.strip_prefix("# ")
                                {
                                    ui.strong(title);
                                } else {
                                    ui.label(line);
                                }
                            }
                        } else {
                            ui.label(files[self.selected]);
                            ui.label(format!("{} 行 / {} B", text.lines().count(), text.len()));
                        }
                    },
                ),
            },
        );
    }
}
fn main() -> eframe::Result {
    eframe::run_native(
        "Densebench / egui",
        eframe::NativeOptions {
            viewport: egui::ViewportBuilder::default().with_inner_size([800.0, 480.0]),
            ..Default::default()
        },
        Box::new(|cc| {
            cc.egui_ctx.set_visuals(visuals(false));
            Ok(Box::<Workbench>::default())
        }),
    )
}
