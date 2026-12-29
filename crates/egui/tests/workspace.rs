use densebench_egui::{Split, split};
use egui::{Context, Event, Modifiers, PointerButton, RawInput, Rect, pos2, vec2};

fn key(k: egui::Key) -> Event {
    Event::Key {
        key: k,
        physical_key: None,
        pressed: true,
        repeat: false,
        modifiers: Modifiers::NONE,
    }
}

fn click(pos: egui::Pos2, pressed: bool) -> Event {
    Event::PointerButton {
        pos,
        button: PointerButton::Primary,
        pressed,
        modifiers: Modifiers::NONE,
    }
}

#[test]
fn profile_split() {
    use densebench_egui::{SplitOptions, split_with};
    for options in [SplitOptions::default(), SplitOptions::FIXED] {
        let ctx = Context::default();
        let layout = Split::<3>::default();
        let mut state = layout;
        let mut first = Rect::NOTHING;
        let mut frame = |events| {
            let input = RawInput {
                screen_rect: Some(Rect::from_min_size(pos2(0., 0.), vec2(900., 500.))),
                events,
                ..Default::default()
            };
            let mut out = ctx.run_ui(input, |ui| {
                split_with(ui, &mut state, ["A", "B", "C"], options, |ui, id| {
                    if id == 0 {
                        first = ui.max_rect();
                    }
                });
            });
            out.textures_delta.clear();
            (state, first)
        };
        let start = frame(vec![]).1.right_center() + vec2(3., 0.);
        frame(vec![Event::PointerMoved(start), click(start, true)]);
        let mut times = Vec::with_capacity(120);
        for step in 0..140 {
            let delta = step % 40 + 10;
            let events = vec![Event::PointerMoved(start + vec2(delta as f32, 0.))];
            let t = std::time::Instant::now();
            let current = frame(events).0;
            if step >= 20 {
                times.push(t.elapsed());
            }
            let expected = if options.resize {
                layout.resize(densebench_core::layout::Area::new(0, 0, 900, 500), 0, delta)
            } else {
                layout
            };
            assert_eq!(current, expected);
        }
        times.sort_unstable();
        println!(
            "egui resize={} median={:?} p95={:?}",
            options.resize, times[59], times[113]
        );
    }
}

/// 入れ子の編集欄が外側のパネル移動や最大化後も同じ入力先を保持する。
#[test]
fn nested_editor_identity() {
    let ctx = Context::default();
    let mut file = String::new();
    let mut detail = Split::<2>::default();
    let initial = Split::<3>::default();
    let moved = initial.swap(0, 2);
    let mut editor = None;
    for (i, mut state) in [initial, moved, moved.maximize(Some(0)), moved, initial]
        .into_iter()
        .enumerate()
    {
        let input = RawInput {
            screen_rect: Some(Rect::from_min_size(pos2(71., 39.), vec2(900., 500.))),
            events: if i == 0 {
                vec![]
            } else {
                vec![Event::Text(i.to_string())]
            },
            ..Default::default()
        };
        let mut out = ctx.run_ui(input, |ui| {
            split(ui, &mut state, ["Editor", "B", "C"], |ui, id| {
                if id != 0 {
                    return;
                }
                split(ui, &mut detail, ["Source", "Preview"], |ui, inner| {
                    if inner == 0 {
                        let response = ui.text_edit_singleline(&mut file);
                        if let Some(original) = editor {
                            assert_eq!(response.id, original);
                            assert!(response.has_focus());
                        } else {
                            response.request_focus();
                            editor = Some(response.id);
                        }
                    }
                });
            });
        });
        out.textures_delta.clear();
    }
    assert_eq!(file, "1234");
}

#[test]
fn swap_restore_and_cancel() {
    use egui::Key;
    let ctx = Context::default();
    let initial = Split::<3>::default();
    let mut state = initial;
    let mut frame = |events: Vec<Event>| {
        let input = RawInput {
            screen_rect: Some(Rect::from_min_size(pos2(0., 0.), vec2(900., 500.))),
            events,
            ..Default::default()
        };
        let mut out = ctx.run_ui(input, |ui| {
            split(ui, &mut state, ["A", "B", "C"], |_, _| {})
        });
        out.textures_delta.clear();
        state
    };
    let a = pos2(150., 12.);
    let b = pos2(750., 12.);
    frame(vec![]);
    frame(vec![Event::PointerMoved(a), click(a, true)]);
    frame(vec![Event::PointerMoved(b)]);
    let swapped = frame(vec![click(b, false)]);
    assert_eq!(swapped, initial.swap(0, 2));
    assert_eq!(frame(vec![key(Key::Enter)]).maximized(), Some(0));
    assert_eq!(frame(vec![key(Key::Escape)]), swapped);
    frame(vec![]);
    frame(vec![Event::PointerMoved(b), click(b, true)]);
    frame(vec![click(b, false)]);
    assert_eq!(frame(vec![key(Key::Home)]), initial);
    frame(vec![]);
    frame(vec![Event::PointerMoved(a), click(a, true)]);
    frame(vec![Event::PointerMoved(b)]);
    frame(vec![key(Key::Escape)]);
    assert_eq!(frame(vec![click(b, false)]), initial);
}

/// 分割境界をドラッグしたとき、隣接しない第 3 領域と内容の識別子を維持する。
#[test]
fn drag_and_restore() {
    let ctx = Context::default();
    let mut state = Split::<3>::default();
    let mut regions = [Rect::NOTHING; 3];
    let mut initial = regions;
    for frame in 0..6 {
        let mut input = RawInput {
            screen_rect: Some(Rect::from_min_size(pos2(0., 0.), vec2(900., 500.))),
            ..Default::default()
        };
        if (1..=4).contains(&frame) {
            let mut pos = initial[0].right_center() + vec2(3., 0.);
            if frame >= 2 {
                pos.x += 48.;
            }
            input.events.push(Event::PointerMoved(pos));
            if frame == 1 || frame == 4 {
                input.events.push(Event::PointerButton {
                    pos,
                    button: PointerButton::Primary,
                    pressed: frame == 1,
                    modifiers: Modifiers::NONE,
                });
            }
        }
        let mut output = ctx.run_ui(input, |ui| {
            split(ui, &mut state, [""; 3], |ui, id| {
                regions[id] = ui.max_rect();
            });
        });
        output.textures_delta.clear();
        if frame == 0 {
            initial = regions;
        }
    }
    assert_eq!(regions[0].width(), initial[0].width() + 48.);
    assert_eq!(regions[2], initial[2]);
    assert_eq!(state.maximize(Some(1)).maximize(None), state);
}
