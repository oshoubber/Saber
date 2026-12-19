use super::*;
use eframe::egui::accesskit::{Action as Access, ActionData};

const MIN: u8 = 25;
const MAX: u8 = 100;

fn position(start: f32, len: f32, value: u8) -> f32 {
    start + len * f32::from(value - MIN) / f32::from(MAX - MIN)
}
fn percent(start: f32, len: f32, x: f32) -> u8 {
    let k = ((x - start) / len).clamp(0., 1.);
    MIN + (k * f32::from(MAX - MIN)).round() as u8
}

pub(super) fn resolution(ui: &mut Ui, t: Skin, r: Rect, o: &mut Options, src: &Source) -> bool {
    let p = ui.painter().clone();
    let id = ui.scope_id().with("export-scale");
    let (x, y) = (r.left(), r.top());
    let (start, len) = (x + 13., r.width() - 26.);
    let cy = y + 54.;
    let prev = o.scale;
    let cx = position(start, len, prev);
    let grab = center(cx, cy, 44., 38.);
    let mut a = ui.interact(grab, id, Sense::click_and_drag());
    let offset = id.with("offset");
    if ui.input(|i| i.pointer.primary_pressed()) {
        ui.data_mut(|m| m.remove::<f32>(offset));
        if ui.is_enabled()
            && a.is_pointer_button_down_on()
            && let Some(origin) = ui.input(|i| i.pointer.press_origin())
            && grab.contains(origin)
        {
            ui.data_mut(|m| m.insert_temp(offset, origin.x - cx));
            a.request_focus();
        }
    }
    let dx = ui.data(|m| m.get_temp::<f32>(offset));
    if let Some(dx) = dx
        && (a.dragged_by(PointerButton::Primary)
            || a.drag_stopped_by(PointerButton::Primary)
            || ui.input(|i| i.pointer.primary_released()))
        && let Some(pt) = a
            .interact_pointer_pos()
            .or_else(|| ui.input(|i| i.pointer.latest_pos()))
    {
        o.set_scale(percent(start, len, pt.x - dx));
    }
    let held = dx.is_some() && ui.input(|i| i.pointer.primary_down());
    if !held {
        ui.data_mut(|m| m.remove::<f32>(offset));
    }
    if a.has_focus() && ui.is_enabled() {
        ui.memory_mut(|m| {
            m.set_focus_lock_filter(
                id,
                EventFilter {
                    horizontal_arrows: true,
                    ..Default::default()
                },
            )
        });
        ui.input(|i| {
            if i.key_pressed(Key::Home) {
                o.set_scale(MIN)
            }
            if i.key_pressed(Key::End) {
                o.set_scale(MAX)
            }
            if i.key_pressed(Key::ArrowLeft) {
                o.set_scale(o.scale - 1)
            }
            if i.key_pressed(Key::ArrowRight) {
                o.set_scale(o.scale + 1)
            }
        });
        if ui.input(|i| i.key_pressed(Key::Enter)) {
            a.surrender_focus();
        }
    }
    if ui.is_enabled() {
        ui.input(|i| {
            for action in [Access::Increment, Access::Decrement, Access::SetValue] {
                for request in i.accesskit_action_requests(id, action) {
                    match action {
                        Access::Increment => o.set_scale(o.scale + 1),
                        Access::Decrement => o.set_scale(o.scale - 1),
                        Access::SetValue => {
                            if let Some(ActionData::NumericValue(v)) = request.data
                                && v.is_finite()
                            {
                                o.set_scale(v.round() as u8)
                            }
                        }
                        _ => {}
                    }
                }
            }
        });
    }
    let editing = entry(
        ui,
        t,
        center(r.right() - 29., y + 16., 58., 30.),
        id.with("entry"),
        o,
    );
    for (value, caption) in [(25, "25%"), (50, "50%"), (75, "75%"), (100, "Original")] {
        let width = if value == MAX { 64. } else { 46. };
        let xx =
            position(start, len, value).clamp(x + width / 2. - 6., r.right() - width / 2. + 6.);
        let b = center(xx, y + 87., width, 26.);
        let h = t.hit(
            ui,
            b,
            id.with(value),
            caption,
            true,
            Some(value == o.scale),
            Inspect::Live,
        );
        if h.clicked {
            o.set_scale(value)
        }
        p.rect_filled(b, 7., tone(WHITE, h.hover * 0.08 + h.press * 0.08));
        if h.focus > 0. {
            rim(&p, b, 7., tone(WHITE, h.focus))
        }
        let selected = o.scale == value;
        mid(
            &p,
            xx,
            b.center().y,
            caption,
            if selected { bold(13.) } else { font(13.) },
            if selected {
                WHITE
            } else {
                mix(SOFT, WHITE, h.hover)
            },
        );
    }
    if o.scale != prev {
        a.mark_changed();
        ui.ctx().request_repaint();
    }
    a.widget_info(|| WidgetInfo::slider(ui.is_enabled(), o.scale as f64, "Resolution percentage"));
    ui.ctx().accesskit_node_builder(id, |n| {
        n.set_min_numeric_value(f64::from(MIN));
        n.set_max_numeric_value(f64::from(MAX));
        n.set_numeric_value_step(1.);
        n.set_value(format!("{}%", o.scale));
        if ui.is_enabled() {
            n.add_action(Access::SetValue);
            if o.scale > MIN {
                n.add_action(Access::Decrement)
            }
            if o.scale < MAX {
                n.add_action(Access::Increment)
            }
        }
    });
    let hot = a.hovered() && ui.input(|i| i.pointer.hover_pos().is_some_and(|p| grab.contains(p)));
    if hot || held {
        ui.ctx().set_cursor_icon(CursorIcon::ResizeHorizontal)
    }
    let h = t.animation(ui, id.with("hover"), held || hot, 0.14, 0.18);
    let press = t.animation(ui, id.with("press"), held, 0.08, 0.14);
    title(&p, x, y + 16., "Resolution", 15.);
    let (w, height) = o.dimensions(src);
    label(
        &p,
        pos2(r.right() - 70., y + 16.),
        Align2::RIGHT_CENTER,
        format!("{w} × {height}"),
        font(14.),
        SOFT,
    );
    let cx = position(start, len, o.scale);
    p.rect_filled(
        rect(start - 11., cy - 2.5, len + 22., 5.),
        3.,
        tone(WHITE, 0.21),
    );
    p.rect_filled(
        rect(start - 11., cy - 2.5, cx - start + 11., 5.),
        3.,
        tone(WHITE, 0.91),
    );
    let thumb = center(cx, cy, 24. + 3. * h, 16. + h - press);
    p.add(
        epaint::RectShape::filled(thumb.expand(2.), 10., tone(rgb(0xd6e9ff), 0.40 + h * 0.28))
            .with_blur_width(16.),
    );
    p.rect_filled(
        thumb.translate(vec2(0., 1.5)),
        9.,
        Color32::from_black_alpha(88),
    );
    p.rect_filled(thumb, 9., rgb(0xe2e9f1));
    p.rect_filled(
        thumb.shrink2(vec2(0., 1.)).translate(vec2(0., -1.)),
        9.,
        WHITE,
    );
    if a.has_focus() && !held {
        rim(&p, thumb.expand(4.), 13., WHITE)
    }
    editing
}

fn entry(ui: &mut Ui, t: Skin, r: Rect, id: Id, o: &mut Options) -> bool {
    let edit = id.with("edit");
    if let Some(mut draft) = ui.data_mut(|m| m.remove_temp::<String>(edit)) {
        let cancel = ui.input_mut(|i| i.consume_key(Modifiers::NONE, Key::Escape));
        let commit = ui.input_mut(|i| i.consume_key(Modifiers::NONE, Key::Enter));
        let field = ui.place(
            r,
            TextEdit::singleline(&mut draft)
                .id(edit)
                .font(bold(14.))
                .char_limit(3)
                .desired_width(54.)
                .align(Align2::CENTER_CENTER)
                .text_color(WHITE),
        );
        if cancel || commit || !field.has_focus() {
            if !cancel && let Ok(value) = draft.trim().parse::<u16>() {
                o.set_scale(value.min(100) as u8)
            }
            field.surrender_focus();
            ui.ctx().request_repaint();
        } else {
            ui.data_mut(|m| m.insert_temp(edit, draft));
        }
        return true;
    }
    let h = t.hit(
        ui,
        r,
        id,
        "Edit resolution percentage",
        true,
        None,
        Inspect::Live,
    );
    let p = ui.painter();
    p.rect_filled(r, 8., tone(WHITE, 0.07 + 0.06 * h.hover));
    rim(p, r, 8., mix(LINE, WHITE, h.focus.max(h.hover * 0.55)));
    mid(
        p,
        r.center().x,
        r.center().y,
        format!("{}%", o.scale),
        bold(14.),
        WHITE,
    );
    if h.clicked {
        let value = o.scale.to_string();
        let mut state = TextEdit::load_state(ui.ctx(), edit).unwrap_or_default();
        state
            .cursor
            .set_char_range(Some(text::CCursorRange::select_all_str(&value)));
        TextEdit::store_state(ui.ctx(), edit, state);
        ui.data_mut(|m| m.insert_temp(edit, value));
        ui.memory_mut(|m| m.request_focus(edit));
        ui.ctx().request_repaint();
    }
    h.response
        .on_hover_text("Enter a percentage from 25 to 100");
    h.clicked
}

#[test]
fn offset_grab_keeps_value_and_release_is_clamped() {
    for scale in MIN..=MAX {
        let grab = position(13., 524., scale) + 18.;
        assert_eq!(percent(13., 524., grab - 18.), scale);
    }
    assert_eq!(percent(13., 524., -900.), MIN);
    assert_eq!(percent(13., 524., 900.), MAX);
}
