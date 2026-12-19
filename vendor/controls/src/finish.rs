//! Liquid Glass finish. The host owns the backdrop and preference storage.
use super::{MUTED, TEXT, Theme, mix, rgb, tone};
use egui::{
    accesskit::{Action, ActionData},
    *,
};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct GlassFinish(u8);

impl Default for GlassFinish {
    fn default() -> Self {
        Self(18)
    }
}

impl GlassFinish {
    pub fn new(matte: u8) -> Self {
        Self(matte.min(100))
    }

    pub fn percent(self) -> u8 {
        self.0
    }

    pub fn fraction(self) -> f32 {
        f32::from(self.0) * 0.01
    }

    /// Use a 70 point high row, at least 220 points wide, with space for the halo.
    /// Returns true on a preview change. Save the value after pointer release.
    pub fn show(&mut self, ui: &mut Ui, r: Rect, id: Id, theme: Theme) -> bool {
        let before = *self;
        let mid = r.center().y;
        let left = r.left() + 14.;
        let len = (r.width() - 28.).max(1.);
        let pt = pos2(left + len * self.fraction(), mid);
        let grab = Rect::from_center_size(pt, vec2(44., 38.));
        let mut response = ui.interact(grab, id, Sense::click_and_drag());
        let key = id.with("offset");
        let offset = |p: Pos2| p.x - pt.x;
        let pressed = ui.input(|i| i.pointer.primary_pressed());
        if pressed {
            ui.data_mut(|m| m.remove::<f32>(key));
            if response.is_pointer_button_down_on()
                && let Some(start) = ui.input(|i| i.pointer.press_origin())
                && grab.contains(start)
            {
                ui.data_mut(|m| m.insert_temp(key, offset(start)));
                response.request_focus();
            }
        }
        let grabbed = ui.data(|m| m.get_temp::<f32>(key));
        if (response.dragged_by(PointerButton::Primary)
            || response.drag_stopped_by(PointerButton::Primary))
            && let Some(p) = response.interact_pointer_pos()
            && let Some(dx) = grabbed
        {
            self.0 = ((p.x - dx - left) * 100. / len).round().clamp(0., 100.) as u8;
        }
        let held = response.is_pointer_button_down_on() && grabbed.is_some();
        if !ui.input(|i| i.pointer.primary_down()) {
            ui.data_mut(|m| m.remove::<f32>(key));
        }
        if response.has_focus() && ui.is_enabled() {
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
                    self.0 = 0;
                }
                if i.key_pressed(Key::End) {
                    self.0 = 100;
                }
                if i.key_pressed(Key::ArrowRight) {
                    self.0 = (self.0 + 1).min(100);
                }
                if i.key_pressed(Key::ArrowLeft) {
                    self.0 = self.0.saturating_sub(1);
                }
            });
        }
        if ui.is_enabled() {
            ui.input(|i| {
                for command in [Action::Increment, Action::Decrement, Action::SetValue] {
                    for change in i.accesskit_action_requests(id, command) {
                        match command {
                            Action::Increment => self.0 = (self.0 + 1).min(100),
                            Action::Decrement => self.0 = self.0.saturating_sub(1),
                            Action::SetValue => {
                                if let Some(ActionData::NumericValue(value)) = change.data
                                    && value.is_finite()
                                {
                                    self.0 = value.round().clamp(0., 100.) as u8;
                                }
                            }
                            _ => {}
                        }
                    }
                }
            });
        }
        let value_box = Rect::from_min_size(pos2(r.right() - 92., mid - 36.), vec2(94., 24.));
        self.percent_entry(ui, value_box, id.with("percent"), theme);
        if *self != before {
            response.mark_changed();
            ui.ctx().request_repaint();
        }
        response.widget_info(|| {
            WidgetInfo::slider(
                ui.is_enabled(),
                self.0 as f64,
                "Glass finish, percent matte",
            )
        });
        ui.ctx().accesskit_node_builder(id, |node| {
            node.set_min_numeric_value(0.);
            node.set_max_numeric_value(100.);
            node.set_numeric_value_step(1.);
            node.set_value(format!("{}% matte", self.0));
            if ui.is_enabled() {
                node.add_action(Action::SetValue);
                if self.0 > 0 {
                    node.add_action(Action::Decrement);
                }
                if self.0 < 100 {
                    node.add_action(Action::Increment);
                }
            }
        });
        let hover = response.hovered()
            && ui.input(|i| i.pointer.hover_pos().is_some_and(|p| grab.contains(p)));
        if hover || held {
            ui.ctx().set_cursor_icon(CursorIcon::PointingHand);
        }
        let h = theme.animation(ui, id.with("hover"), hover || held, 0.17, 0.17);
        let press = theme.animation(ui, id.with("press"), held, 0.105, 0.145);
        let focus = theme.animation(
            ui,
            id.with("focus"),
            response.has_focus() && !held,
            0.12,
            0.12,
        );
        let p = ui.painter();
        p.text(
            pos2(r.left(), mid - 24.),
            Align2::LEFT_CENTER,
            "Glass finish",
            theme.font(15.),
            TEXT,
        );
        for (x, a, s) in [
            (r.left(), Align2::LEFT_CENTER, "Clear"),
            (r.right(), Align2::RIGHT_CENTER, "Matte"),
        ] {
            p.text(
                pos2(x, mid + 23.),
                a,
                s,
                FontId::new(13., FontFamily::Name("UI".into())),
                MUTED,
            );
        }
        let x = left + len * self.fraction();
        let end = pos2(x, mid);
        let accent = theme.accent;
        let start = if accent == rgb(0x5cffc8) {
            rgb(0x2ccdc7)
        } else {
            mix(rgb(0x171a25), accent, 0.66)
        };
        let track = |width| Rect::from_min_size(pos2(left, mid - 3.), vec2(width, 6.));
        p.rect_filled(track(len), 3., tone(TEXT, 0.28));
        if self.0 > 0 {
            p.rect_filled(track(x - left), 3., start);
            if x > left + 3. {
                let mut ramp = Mesh::default();
                for (xx, col) in [(left + 3., start), (x, accent)] {
                    ramp.colored_vertex(pos2(xx, mid - 3.), col);
                    ramp.colored_vertex(pos2(xx, mid + 3.), col);
                }
                ramp.add_triangle(0, 1, 2);
                ramp.add_triangle(1, 2, 3);
                p.add(Shape::mesh(ramp));
            }
            glow(
                p,
                pos2((left + x) / 2., mid),
                vec2((x - left) / 2., 9.),
                tone(accent, 0.26 + h * 0.22),
            );
        }
        glow(
            p,
            end,
            Vec2::splat(21. + 8. * h),
            tone(accent, 0.32 + 0.23 * h),
        );
        glow(
            p,
            end + vec2(0., 2.),
            vec2(16. + 2. * h, 15. + 2. * h),
            Color32::from_black_alpha(145),
        );
        let thumb = Rect::from_center_size(end, vec2(26. + 2. * h, 15.));
        for (rect, col) in [
            (
                thumb.translate(vec2(0., 1.5)),
                Color32::from_black_alpha(55),
            ),
            (thumb, mix(rgb(0xf5fff9), accent, 0.22 * press)),
        ] {
            p.add(epaint::RectShape::filled(rect, 9., col).with_round_to_pixels(false));
        }
        if focus > 0.001 {
            p.rect_stroke(
                thumb.expand(3.5),
                11.,
                (1.35, tone(accent, focus)),
                StrokeKind::Inside,
            );
        }
        *self != before
    }

    fn percent_entry(&mut self, ui: &mut Ui, r: Rect, id: Id, theme: Theme) {
        let edit = id.with("edit");
        if let Some(mut draft) = ui.data_mut(|m| m.remove_temp::<String>(edit)) {
            let escape = ui.input_mut(|i| i.consume_key(Modifiers::NONE, Key::Escape));
            let field = ui.place(
                r,
                TextEdit::singleline(&mut draft)
                    .id(edit)
                    .font(theme.font(14.))
                    .char_limit(3)
                    .desired_width(80.)
                    .align(Align2::CENTER_CENTER)
                    .text_color(theme.ink()),
            );
            if escape || !field.has_focus() {
                if !escape && let Ok(n) = draft.trim().parse::<u16>() {
                    self.0 = n.min(100) as u8;
                }
                field.surrender_focus();
                ui.ctx().request_repaint();
            } else {
                ui.data_mut(|m| m.insert_temp(edit, draft));
            }
            return;
        }
        let a = ui
            .interact(r, id, Sense::click())
            .on_hover_cursor(CursorIcon::Text);
        a.widget_info(|| {
            WidgetInfo::labeled(
                Role::Button,
                ui.is_enabled(),
                format!("Edit glass finish, {}% matte", self.0),
            )
        });
        if a.has_focus() || a.hovered() {
            ui.painter()
                .rect_stroke(r, 6., (1., tone(theme.accent, 0.65)), StrokeKind::Inside);
        }
        ui.painter().text(
            r.right_center() - vec2(3., 0.),
            Align2::RIGHT_CENTER,
            format!("{}% matte", self.0),
            theme.font(14.),
            theme.ink(),
        );
        if a.clicked() {
            let value = self.0.to_string();
            let mut state = TextEdit::load_state(ui.ctx(), edit).unwrap_or_default();
            state
                .cursor
                .set_char_range(Some(text::CCursorRange::select_all_str(&value)));
            TextEdit::store_state(ui.ctx(), edit, state);
            ui.data_mut(|m| m.insert_temp(edit, value));
            ui.memory_mut(|m| m.request_focus(edit));
            ui.ctx().request_repaint();
        }
        a.on_hover_text("Click to enter a percentage");
    }
}

fn glow(p: &Painter, center: Pos2, radius: Vec2, tint: Color32) {
    let mut m = Mesh::default();
    m.colored_vertex(center, tint);
    for i in 0..=40 {
        let a = std::f32::consts::TAU * i as f32 / 40.;
        m.colored_vertex(
            center + vec2(a.cos() * radius.x, a.sin() * radius.y),
            Color32::TRANSPARENT,
        );
        if i > 0 {
            m.add_triangle(0, i, i + 1);
        }
    }
    p.add(Shape::mesh(m));
}
