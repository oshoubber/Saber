use super::*;

impl Studio {
    pub(super) fn editor(&mut self, ui: &mut Ui, frame: &mut eframe::Frame, r: Rect) {
        let t = self.skin();
        let p = ui.painter().clone();
        let x = r.center().x;
        let gap = if r.width() < 990. { 14. } else { 24. };
        let deck = rect(gap, r.bottom() - 227., r.width() - 2. * gap, 209.);
        // Apply this frame's pointer before choosing a preview or painting time.
        if !self.fullscreen {
            self.surface(&p, deck, 23., 1.);
            let track = rect(deck.left() + 37., deck.top() + 84., deck.width() - 74., 52.);
            self.timeline(ui, t, track);
        }
        let preview = loading::viewport(r, self.fullscreen);
        let s = self.session.as_mut().unwrap();
        if s.source.width == 0 || s.source.height == 0 {
            s.source.width = self.player.number(c"dwidth") as usize;
            s.source.height = self.player.number(c"dheight") as usize;
        }
        let aspect = if s.source.height > 0 && s.source.width > 0 {
            s.source.width as f32 / s.source.height as f32
        } else {
            16. / 9.
        };
        let w = preview.width().min(preview.height() * aspect);
        let b = center(x, preview.center().y, w, w / aspect);
        let scale = ui.ctx().pixels_per_point();
        let size = [
            (b.width() * scale).round().max(1.) as i32,
            (b.height() * scale).round().max(1.) as i32,
        ];
        let radius = if self.fullscreen { 0. } else { 13. };
        p.rect_filled(b, radius, Color32::BLACK);
        let quick = if s.scrub_visible {
            s.scrub.image(ui.ctx(), s.position)
        } else {
            None
        };
        // Service libmpv's render callback even when a cached frame covers it.
        // Otherwise a seek can wait for a frame that never gets consumed.
        let original = self.player.image(frame, size);
        match quick.map_or(original, Ok) {
            Ok(id) => {
                Image::new((id, b.size()))
                    .tint(tone(
                        WHITE,
                        self.loading
                            .as_ref()
                            .map_or(1., loading::Loading::video_opacity),
                    ))
                    .corner_radius(radius)
                    .paint_at(ui, b);
            }
            Err(e) => self.error = Some(e),
        }
        let vp = ui.interact(b, Id::unique("video"), Sense::click());
        vp.widget_info(|| WidgetInfo::labeled(Role::Button, true, "Play or pause video"));
        if vp.has_focus() {
            rim(&p, b.expand(2.), radius, WHITE);
        }
        if vp.double_clicked() {
            self.expand(ui.ctx());
        } else if vp.clicked() {
            self.play();
        }
        if self.fullscreen {
            if icon_button(
                ui,
                t,
                center(r.right() - 34., 34., 40., 40.),
                Icon::Fullscreen,
                "Exit fullscreen  ·  Esc",
            ) {
                self.expand(ui.ctx());
            }
            return;
        }
        let y = deck.top() + 34.;
        let s = self.session.as_ref().unwrap();
        let (at, total) = (s.position, s.source.duration);
        let clock = format!("{}  /  {}", time(at), time(total));
        let clock_width = p
            .layout_no_wrap(clock.clone(), FontId::monospace(14.5), WHITE)
            .size()
            .x;
        label(
            &p,
            pos2(deck.left() + 26., y),
            Align2::LEFT_CENTER,
            clock,
            FontId::monospace(14.5),
            WHITE,
        );
        let fps = s.source.fps;
        if deck.width() > 1100. && fps > 0. {
            text(
                &p,
                deck.left() + 46. + clock_width,
                y,
                format!("{fps:.2} fps"),
                13.,
                DIM,
            );
        }
        if icon_button(
            ui,
            t,
            center(x - 57., y, 40., 40.),
            Icon::Prev,
            "Previous frame  ·  ,",
        ) {
            self.step(false);
        }
        if icon_button(
            ui,
            t,
            center(x + 57., y, 40., 40.),
            Icon::Next,
            "Next frame  ·  .",
        ) {
            self.step(true);
        }
        let a = t.hit(
            ui,
            center(x, y, 46., 46.),
            Id::unique("play"),
            if self.playing { "Pause" } else { "Play" },
            true,
            None,
            Inspect::Live,
        );
        p.circle_filled(pos2(x, y), 21. + a.hover * 1.5 - a.press * 2., WHITE);
        if a.focus > 0. {
            p.circle_stroke(pos2(x, y), 25., (1., tone(WHITE, a.focus)));
        }
        symbol(
            &p,
            pos2(x, y),
            if self.playing {
                Icon::Pause
            } else {
                Icon::Play
            },
            23.,
            rgb(0x10121a),
        );
        if a.clicked {
            self.play();
        }
        a.response.on_hover_text("Play / pause  ·  Space");
        let end = deck.right();
        if self.session.as_ref().unwrap().source.audio.is_some()
            && icon_button(
                ui,
                t,
                center(end - 128., y, 40., 40.),
                if self.muted { Icon::Mute } else { Icon::Sound },
                "Mute preview  ·  M",
            )
        {
            self.mute();
        }
        if icon_button(
            ui,
            t,
            center(end - 83., y, 40., 40.),
            Icon::Preview,
            "Play selection  ·  P",
        ) {
            self.preview();
        }
        if icon_button(
            ui,
            t,
            center(end - 38., y, 40., 40.),
            Icon::Fullscreen,
            "Fullscreen  ·  F",
        ) {
            self.expand(ui.ctx());
        }
        let s = self.session.as_ref().unwrap();
        let range = s.range;
        let y = deck.bottom() - 36.;
        let mut left = deck.left() + 17.;
        let compact = r.width() < 990.;
        let width = if compact { 153. } else { 180. };
        for (ic, word, key, ts, hotkey) in [
            (Icon::Start, "Start", Key::I, range.start, "I"),
            (Icon::End, "End", Key::O, range.end, "O"),
        ] {
            let b = center(left + width / 2., y, width, 40.);
            let h = t.hit(ui, b, Id::unique(word), word, true, None, Inspect::Live);
            p.rect_filled(
                b,
                12.,
                tone(WHITE, 0.035 + 0.075 * h.hover + 0.08 * h.press),
            );
            rim(
                &p,
                b,
                12.,
                tone(WHITE, 0.10 + h.hover * 0.25 + h.focus * 0.5),
            );
            symbol(&p, pos2(left + 18., y), ic, 19., WHITE);
            if !compact || ts < 3600. {
                title(&p, left + 34., y, word, 13.5);
            }
            label(
                &p,
                pos2(b.right() - 11., y),
                Align2::RIGHT_CENTER,
                time(ts),
                FontId::monospace(if compact { 11.5 } else { 13. }),
                SOFT,
            );
            if h.clicked {
                self.edit(key);
            }
            h.response.on_hover_text(format!(
                "Set {} at playhead  ·  {hotkey}",
                word.to_lowercase()
            ));
            left += width + 8.;
        }
        if icon_button(
            ui,
            t,
            center(left + 18., y, 36., 36.),
            Icon::Reset,
            "Reset selection  ·  R",
        ) {
            self.edit(Key::R);
        }
        if !compact {
            let a = left + 60.;
            let next = if range.waiting {
                "Mark end"
            } else {
                "Mark start"
            };
            let b = center(a + 57., y, 114., 38.);
            let h = t.hit(ui, b, Id::unique("mark"), next, true, None, Inspect::Live);
            p.rect_filled(b, 11., tone(WHITE, 0.075 * h.hover + 0.09 * h.press));
            if h.focus > 0. {
                rim(&p, b, 11., WHITE)
            }
            keycap(&p, a + 6., y, "C");
            text(
                &p,
                a + 40.,
                y,
                next,
                13.5,
                if range.waiting { WHITE } else { SOFT },
            );
            if h.clicked {
                self.edit(Key::C);
            }
        }
        let opts = self.session.as_ref().unwrap().options;
        let duration = time(range.len());
        let mode = if opts.video && opts.scale < 100 {
            format!("{}% · MP4", opts.scale)
        } else {
            opts.mode().to_owned()
        };
        label(
            &p,
            pos2(end - 194., y - 9.),
            Align2::RIGHT_CENTER,
            duration,
            bold(14.),
            WHITE,
        );
        label(
            &p,
            pos2(end - 194., y + 10.),
            Align2::RIGHT_CENTER,
            mode,
            font(12.),
            SOFT,
        );
        if primary(
            ui,
            t,
            center(end - 94., y, 154., 44.),
            "Export",
            Icon::Export,
            "E",
        ) {
            self.show(ui.ctx(), Page::Export);
        }
    }
    fn timeline(&mut self, ui: &mut Ui, t: Skin, r: Rect) {
        let p = ui.painter().clone();
        let s = self.session.as_mut().unwrap();
        let dur = s.source.duration;
        let x = |v: f64| r.left() + r.width() * (v / dur) as f32;
        let at = |px: f32| ((px - r.left()) / r.width()).clamp(0., 1.) as f64 * dur;
        let l = x(s.range.start);
        let h = x(s.range.end);
        let track = ui.interact(
            r.expand2(vec2(18., 14.)),
            Id::unique("filmstrip"),
            Sense::click_and_drag(),
        );
        track.widget_info(|| {
            WidgetInfo::labeled(
                Role::Slider,
                true,
                format!("Timeline at {}", time(s.position)),
            )
        });
        let co = ui.input(|i| i.pointer.interact_pos());
        let handle = |pos: Pos2| {
            if pos.y < r.top() - 1. {
                0
            } else if (pos.x - (l - 7.)).abs() <= 12. && pos.x <= (l + h) * 0.5 {
                1
            } else if (pos.x - (h + 7.)).abs() <= 12. {
                2
            } else {
                0
            }
        };
        if track.hovered() {
            shell::pointer::track();
            if let Some(pos) = co {
                ui.ctx().set_cursor_icon(if handle(pos) > 0 {
                    CursorIcon::ResizeHorizontal
                } else {
                    CursorIcon::PointingHand
                });
            }
        }
        let mut pause = false;
        if track.is_pointer_button_down_on()
            && s.drag.is_none()
            && let Some(pt) = ui.input(|i| i.pointer.press_origin())
        {
            let mode = handle(pt);
            if mode != 0 {
                s.remember();
            }
            s.drag = Some((
                mode,
                match mode {
                    1 => pt.x - l,
                    2 => pt.x - h,
                    _ => 0.,
                },
            ));
            pause = true;
        }
        let released = ui.input(|i| !i.pointer.primary_down());
        if track.clicked()
            && s.drag.is_none()
            && let Some(pos) = co
        {
            s.drag = Some((0, 0.));
            pause = true;
            s.position = at(pos.x);
        }
        let mut target = None;
        if let Some((mode, offset)) = s.drag {
            let previous = s.position;
            if let Some(pt) = co {
                let v = at(pt.x - offset);
                let fps = if s.source.fps > 0. { s.source.fps } else { 24. };
                let delta = (1. / fps).min(dur);
                s.position = match mode {
                    1 => {
                        s.range.start = v.min((s.range.end - delta).max(0.));
                        s.range.start
                    }
                    2 => {
                        s.range.end = v.max((s.range.start + delta).min(dur));
                        s.range.waiting = false;
                        s.range.end
                    }
                    _ => v,
                };
            }
            if pause || previous != s.position {
                s.drag_moved = Instant::now();
            }
            let current = s.drag_target == Some(s.position);
            s.scrub_visible = (!current || s.seeking.is_some()) && s.scrub.ready(s.position);
            if released {
                // Keep the matching preview onscreen until the full-size seek completes.
                target = Some(s.position);
                s.drag = None;
                s.drag_target = None;
            } else if !current {
                // Resolve the original frame when the hand stops. For an
                // uncached position, seek immediately without building a queue.
                let settle = std::time::Duration::from_millis(110);
                let idle = s.drag_moved.elapsed();
                if s.scrub_visible && idle < settle {
                    ui.ctx().request_repaint_after(settle - idle);
                } else if pause
                    || s.seeking
                        .is_none_or(|(_, start)| start.elapsed().as_millis() > 400)
                {
                    target = Some(s.position);
                    s.drag_target = target;
                }
            }
        }
        if pause {
            self.pause();
            self.receipt = None;
        }
        if let Some(v) = target {
            self.seek(v);
        }
        let s = self.session.as_ref().unwrap();
        let l = x(s.range.start);
        let h = x(s.range.end);
        let play = x(s.position);
        let ticks = ((r.width() / 116.).floor() as usize).clamp(1, 30);
        for n in 0..=ticks * 4 {
            let v = dur * n as f64 / (ticks * 4) as f64;
            let px = x(v);
            if n % 4 == 0 {
                let stamp = time(v);
                mid(
                    &p,
                    px.clamp(r.left() + 25., r.right() - 25.),
                    r.top() - 13.,
                    if dur > 10. {
                        &stamp[..stamp.len() - 4]
                    } else {
                        &stamp
                    },
                    font(11.5),
                    DIM,
                );
            } else {
                rule(&p, pos2(px, r.top() - 15.), pos2(px, r.top() - 11.));
            }
        }
        p.rect_filled(r, 5., rgb(0x151820));
        for (i, tex) in s.frames.iter().enumerate() {
            if let Some((tex, ready)) = tex {
                let fade = if t.motion {
                    loading::ease(ready.elapsed().as_secs_f32() / 0.14)
                } else {
                    1.
                };
                if fade < 1. {
                    ui.ctx().request_repaint();
                }
                let w = r.width() / 12.;
                let dest = rect(r.left() + i as f32 * w, r.top(), w + 0.4, r.height());
                let k = dest.aspect_ratio() / tex.aspect_ratio();
                let uv = center(0.5, 0.5, k.min(1.), (1. / k).min(1.));
                p.image(tex.id(), dest, uv, tone(Color32::from_gray(199), fade));
                rule(&p, dest.left_top(), dest.left_bottom());
            }
        }
        for b in [
            rect(r.left(), r.top(), l - r.left(), r.height()),
            rect(h, r.top(), r.right() - h, r.height()),
        ] {
            p.rect_filled(b, 0., Color32::from_black_alpha(166));
        }
        let selection = rect(l - 1., r.top() - 1., h - l + 2., r.height() + 2.);
        p.rect_stroke(selection, 1., (1.7, WHITE), StrokeKind::Inside);
        for (n, cx) in [(1, l - 7.), (2, h + 7.)] {
            let hot = track.hovered() && co.is_some_and(|pt| handle(pt) == n)
                || s.drag.is_some_and(|d| d.0 == n);
            let a = t.animation(ui, track.id.with(n), hot, 0.1, 0.19);
            let b = center(cx, r.center().y, 16. + a * 2., r.height() + 4. + a * 3.);
            p.add(
                epaint::RectShape::filled(b.expand(2.), 6., tone(WHITE, 0.15 + a * 0.22))
                    .with_blur_width(11.),
            );
            p.rect_filled(b, 5., mix(rgb(0xd3d9e4), WHITE, a));
            rim(&p, b, 5., WHITE);
            p.rect_filled(center(cx, b.center().y, 2.1, 16.), 1., rgb(0x5b6170));
        }
        if track.hovered()
            && let Some(pt) = co
            && s.drag.is_none()
            && handle(pt) == 0
        {
            let at_x = pt.x.clamp(r.left(), r.right());
            p.line_segment([pos2(at_x, r.top()), pos2(at_x, r.bottom())], (1., WHITE));
            let bubble = center(
                at_x.clamp(r.left() + 28., r.right() - 28.),
                r.top() - 16.,
                88.,
                24.,
            );
            p.rect_filled(bubble, 7., rgb(0x262931));
            rim(&p, bubble, 7., LINE);
            mid(
                &p,
                bubble.center().x,
                bubble.center().y,
                time(at(pt.x)),
                FontId::monospace(12.),
                WHITE,
            );
        }
        p.line_segment(
            [pos2(play, r.top() - 5.), pos2(play, r.bottom() + 6.)],
            (3.7, Color32::from_black_alpha(115)),
        );
        p.line_segment(
            [pos2(play, r.top() - 5.), pos2(play, r.bottom() + 6.)],
            (2., WHITE),
        );
        p.add(Shape::convex_polygon(
            vec![
                pos2(play - 5., r.top() - 6.),
                pos2(play + 5., r.top() - 6.),
                pos2(play, r.top() + 2.),
            ],
            WHITE,
            Stroke::NONE,
        ));
        if track.has_focus() {
            rim(&p, r.expand(5.), 5., WHITE);
        }
    }
}
