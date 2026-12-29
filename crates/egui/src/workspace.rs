//! 可変分割。各領域には任意の egui 部品や別の分割を配置できる。
use densebench_core::layout::Area;
pub use densebench_core::layout::{Direction, Split, SplitLabels, SplitOptions};
use egui::{CursorIcon, Key, Label, Modifiers, Rect, Response, Sense, Ui, UiBuilder, pos2, vec2};

fn arrow(ui: &Ui, response: &Response, columns: bool) -> Option<i32> {
    if !response.has_focus() {
        return None;
    }
    let (neg, pos) = if columns {
        (Key::ArrowLeft, Key::ArrowRight)
    } else {
        (Key::ArrowUp, Key::ArrowDown)
    };
    ui.input_mut(|input| {
        for (key, step) in [(neg, -1), (pos, 1)] {
            if input.consume_key(Modifiers::SHIFT, key) {
                return Some(step);
            }
            if input.consume_key(Modifiers::NONE, key) {
                return Some(step * 8);
            }
        }
        for (key, delta) in [(Key::Home, -65535), (Key::End, 65535)] {
            if input.consume_key(Modifiers::NONE, key) {
                return Some(delta);
            }
        }
        None
    })
}

/// 残りの領域を分割する。内容の識別子と表示位置を独立に維持する。
/// titles の各要素を空文字列にすると対応する見出しを省略する。
pub fn split<const N: usize>(
    ui: &mut Ui,
    state: &mut Split<N>,
    titles: [&str; N],
    content: impl FnMut(&mut Ui, usize),
) {
    split_with(ui, state, titles, SplitOptions::default(), content);
}

/// 標準見出しと境界の操作を個別に選択する。
pub fn split_with<const N: usize>(
    ui: &mut Ui,
    state: &mut Split<N>,
    titles: [&str; N],
    options: SplitOptions,
    content: impl FnMut(&mut Ui, usize),
) {
    split_with_labels(ui, state, titles, options, SplitLabels::ENGLISH, content);
}

/// 見出しのボタン名と説明を指定する。
pub fn split_with_labels<const N: usize>(
    ui: &mut Ui,
    state: &mut Split<N>,
    titles: [&str; N],
    options: SplitOptions,
    labels: SplitLabels,
    mut content: impl FnMut(&mut Ui, usize),
) {
    let bounds = ui.available_rect_before_wrap();
    let origin = bounds.min;
    let area = Area::new(
        0,
        0,
        bounds.width().floor() as u16,
        bounds.height().floor() as u16,
    );
    let rect = |r: Area| {
        Rect::from_min_size(
            pos2(origin.x + r.x as f32, origin.y + r.y as f32),
            vec2(f32::from(r.width), f32::from(r.height)),
        )
    };
    let snapshot = *state;
    let columns = snapshot.columns(area);
    let id = ui.next_auto_id();
    ui.allocate_rect(bounds, Sense::hover());
    for pane in snapshot.panes(area) {
        if let Some(bar) = pane.divider
            && !options.resize
        {
            ui.painter().rect_filled(
                rect(bar),
                0.,
                ui.visuals().widgets.noninteractive.bg_stroke.color,
            );
        } else if let Some(bar) = pane.divider {
            let bar = rect(bar);
            let key = id.with(("divider", pane.slot));
            let response = ui
                .interact(bar, key, Sense::click_and_drag())
                .on_hover_cursor(if columns {
                    CursorIcon::ResizeHorizontal
                } else {
                    CursorIcon::ResizeVertical
                });
            let active = response.hovered() || response.dragged() || response.has_focus();
            let color = if active {
                ui.visuals().selection.bg_fill
            } else {
                ui.visuals().widgets.noninteractive.bg_stroke.color
            };
            ui.painter().rect_filled(bar, 0., color);
            if response.clicked() || response.drag_started() {
                response.request_focus();
            }
            // Keep the start position to avoid accumulating rounding errors during a drag.
            if response.dragged()
                && let Some(pointer) = response.interact_pointer_pos()
            {
                let start = ui.input(|i| i.pointer.press_origin()).unwrap_or(pointer);
                let initial = ui.data_mut(|d| *d.get_temp_mut_or_insert_with(key, || snapshot));
                let d = pointer - start;
                if ui.input_mut(|i| i.consume_key(Modifiers::NONE, Key::Escape)) {
                    *state = initial;
                    ui.ctx().stop_dragging();
                    ui.data_mut(|d| d.remove::<Split<N>>(key));
                } else {
                    *state = initial.resize(
                        area,
                        pane.slot,
                        if columns { d.x } else { d.y }.round() as i32,
                    );
                }
            }
            if response.drag_stopped() {
                ui.data_mut(|d| d.remove::<Split<N>>(key));
            }
            if !response.dragged()
                && let Some(delta) = arrow(ui, &response, columns)
            {
                *state = snapshot.resize(area, pane.slot, delta);
            }
        }
        let region = rect(pane.area);
        if !region.is_positive() {
            continue;
        }
        let mut child = ui.new_child(UiBuilder::new().scope_id(id.with(pane.id)).max_rect(region));
        child.set_clip_rect(region.intersect(ui.clip_rect()));
        let title = titles[pane.id];
        if !title.is_empty() {
            child.horizontal(|ui| {
                if N > 1 {
                    let full = snapshot.maximized().is_some();
                    if options.maximize
                        && ui
                            .small_button(if full {
                                labels.restore
                            } else {
                                labels.maximize
                            })
                            .clicked()
                    {
                        *state = snapshot.maximize((!full).then_some(pane.id));
                    }
                    if options.reorder
                        && !full
                        && ui
                            .small_button(labels.swap)
                            .on_hover_text(labels.swap_hint)
                            .clicked()
                    {
                        *state = snapshot.swap(pane.slot, (pane.slot + 1) % N);
                    }
                }
                let movable = options.reorder && snapshot.maximized().is_none() && N > 1;
                if !movable && (!options.maximize || N == 1) {
                    ui.strong(title);
                    return;
                }
                let mut heading = ui.new_child(
                    UiBuilder::new()
                        .scope_id(id.with(("heading", pane.id)))
                        .max_rect(ui.available_rect_before_wrap()),
                );
                let grip = heading
                    .add_sized(
                        [ui.available_width(), ui.spacing().interact_size.y],
                        Label::new(egui::RichText::new(title).strong())
                            .truncate()
                            .sense(if movable {
                                Sense::click_and_drag()
                            } else {
                                Sense::click()
                            }),
                    )
                    .on_hover_cursor(if movable {
                        CursorIcon::Grab
                    } else {
                        CursorIcon::PointingHand
                    });
                ui.advance_cursor_after_rect(grip.rect);
                if grip.clicked() || grip.drag_started() {
                    grip.request_focus();
                }
                if grip.has_focus() {
                    ui.painter().rect_stroke(
                        grip.rect,
                        0.,
                        ui.visuals().selection.stroke,
                        egui::StrokeKind::Inside,
                    );
                }
                if movable && let Some(delta) = arrow(ui, &grip, columns) {
                    *state = snapshot.move_panel(
                        pane.slot,
                        if delta.abs() == 65535 {
                            delta
                        } else {
                            delta.signum()
                        },
                    );
                }
                if options.maximize
                    && (grip.has_focus()
                        && ui.input_mut(|i| i.consume_key(Modifiers::NONE, Key::Enter))
                        || grip.double_clicked())
                {
                    *state = snapshot.maximize(snapshot.maximized().is_none().then_some(pane.id));
                }
                if options.maximize
                    && snapshot.maximized().is_some()
                    && (grip.has_focus() || grip.lost_focus())
                    && ui.input_mut(|i| i.consume_key(Modifiers::NONE, Key::Escape))
                {
                    *state = snapshot.maximize(None);
                }
                if grip.dragged() && ui.input_mut(|i| i.consume_key(Modifiers::NONE, Key::Escape)) {
                    ui.ctx().stop_dragging();
                } else if movable
                    && grip.drag_stopped()
                    && ui.input(|i| i.pointer.primary_released())
                    && let Some(p) = grip.interact_pointer_pos()
                {
                    *state = snapshot.drop_at(
                        area,
                        pane.slot,
                        (p.x - origin.x).floor() as i32,
                        (p.y - origin.y).floor() as i32,
                    );
                }
            });
            child.separator();
        }
        content(&mut child, pane.id);
    }
    if *state != snapshot {
        ui.ctx().request_repaint();
    }
}
