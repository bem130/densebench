//! egui 用の可変分割と数値入力。呼び出し側が配置と編集内容を保持する。
pub use densebench_core::{Action, Control, Part, Slider};
pub mod paint;
pub mod workspace;
use egui::{Button, DragValue, Key, Sense, Ui, pos2, vec2};
pub use workspace::{
    Direction, Split, SplitLabels, SplitOptions, split, split_with, split_with_labels,
};

/// 数値欄、増減ボタン、目盛りを同じ状態に接続する。値が変わったフレームで true を返す。
pub fn slider(ui: &mut Ui, label: &str, state: &mut Control) -> bool {
    let old = state.slider();
    ui.horizontal(|ui| {
        ui.label(label);
        part(ui, Part::Value, state);
        part(ui, Part::Decrease, state);
        let width =
            ui.available_width() - ui.spacing().interact_size.y - ui.spacing().item_spacing.x;
        rail(ui, width, state);
        part(ui, Part::Increase, state);
    });
    let changed = old != state.slider();
    if changed {
        ui.ctx().request_repaint();
    }
    changed
}

/// 任意のレイアウトに一部品だけを配置する。
pub fn part(ui: &mut Ui, part: Part, state: &mut Control) -> bool {
    let old = state.slider();
    match part {
        Part::Value => {
            let mut value = old.value();
            if ui
                .add(
                    DragValue::new(&mut value)
                        .range(old.min()..=old.max())
                        .update_while_editing(false)
                        .custom_parser(|text| parse_value(old, text)),
                )
                .changed()
            {
                *state = state.update(Action::Set(value));
            }
        }
        Part::Decrease | Part::Increase => {
            let (enabled, label, action) = match part {
                Part::Decrease => (old.view().decrease, "◀", Action::Decrease),
                _ => (old.view().increase, "▶", Action::Increase),
            };
            if ui.add_enabled(enabled, Button::new(label)).clicked() {
                *state = state.update(action);
            }
        }
        Part::Rail => rail(ui, ui.available_width(), state),
    }
    let changed = old != state.slider();
    if changed {
        ui.ctx().request_repaint();
    }
    changed
}

// DragValue clamps parsed input to the range. Reject invalid drafts before that step.
fn parse_value(slider: Slider, text: &str) -> Option<f64> {
    let n = text.trim().replace('−', "-").parse::<i32>().ok()?;
    Slider::new(slider.min(), slider.max(), n).map(|s| f64::from(s.value()))
}

fn rail(ui: &mut Ui, width: f32, state: &mut Control) {
    let old = state.slider();
    let height = ui.spacing().interact_size.y;
    let width = width.max(height);
    let (rect, response) = ui.allocate_exact_size(vec2(width, height), Sense::click_and_drag());
    let rail = rect.shrink2(vec2(height * 0.27, 0.0));
    if (response.clicked() || response.dragged())
        && let Some(p) = response.interact_pointer_pos()
    {
        response.request_focus();
        *state = state.point(f64::from((p.x - rail.left()) / rail.width()));
    }
    if response.has_focus() {
        for (key, action) in [
            (Key::ArrowLeft, Action::Decrease),
            (Key::ArrowRight, Action::Increase),
            (Key::ArrowDown, Action::Decrease),
            (Key::ArrowUp, Action::Increase),
            (Key::Home, Action::Set(old.min())),
            (Key::End, Action::Set(old.max())),
        ] {
            if ui.input_mut(|i| i.consume_key(egui::Modifiers::NONE, key)) {
                *state = state.update(action);
            }
        }
    }
    let visuals = ui.style().interact(&response);
    let y = rail.center().y;
    let x = rail.left() + rail.width() * state.fraction() as f32;
    ui.painter()
        .line_segment([rail.left_center(), rail.right_center()], visuals.fg_stroke);
    ui.painter()
        .circle_filled(pos2(x, y), height * 0.25, ui.visuals().selection.bg_fill);
}

#[test]
fn reject_invalid_drafts_before_clamping() {
    let slider = Slider::new(-10, 10, 1).unwrap();
    assert_eq!(parse_value(slider, "−10"), Some(-10.));
    for draft in ["", "-", "1.5", "-11", "11", "2147483648"] {
        assert_eq!(parse_value(slider, draft), None);
    }
}
