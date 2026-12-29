use densebench_egui::{Control, Part, Slider, part, slider};
use egui::{Context, Event, Modifiers, PointerButton, RawInput, Rect, pos2, vec2};

/// 目盛りの中央をクリックし、次のフレームでも確定値が維持されることを確認する。
#[test]
fn logarithmic_pointer_input() {
    let context = Context::default();
    let mut control = Control::logarithmic(Slider::new(1, 100, 1).unwrap()).unwrap();
    let mut center = pos2(0., 0.);
    for frame in 0..4 {
        let mut input = RawInput {
            screen_rect: Some(Rect::from_min_size(pos2(0., 0.), vec2(600., 240.))),
            ..Default::default()
        };
        if frame == 1 || frame == 2 {
            input.events.push(Event::PointerMoved(center));
            input.events.push(Event::PointerButton {
                pos: center,
                button: PointerButton::Primary,
                pressed: frame == 1,
                modifiers: Modifiers::NONE,
            });
        }
        let mut output = context.run_ui(input, |ui| {
            center = ui.available_rect_before_wrap().center_top()
                + vec2(0., ui.spacing().interact_size.y / 2.);
            part(ui, Part::Rail, &mut control);
            slider(ui, "幅", &mut control);
        });
        // No renderer owns textures in this headless test.
        output.textures_delta.clear();
        assert!(!output.shapes.is_empty());
    }
    assert_eq!(control.slider().value(), 10);
}
