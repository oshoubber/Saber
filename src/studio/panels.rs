use super::*;
impl Studio {
    #[cfg(not(feature = "portable"))]
    fn about(&self, ui: &mut Ui, _t: Skin, r: Rect) {
        let p = ui.painter();
        let x = r.left();
        let y = r.top();
        title(p, x, y, "About Saber", 17.);
        label(
            p,
            pos2(r.right(), y),
            Align2::RIGHT_CENTER,
            concat!("v", env!("CARGO_PKG_VERSION")),
            font(14.),
            SOFT,
        );
        title(p, x, y + 42., "Microsoft Store edition", 15.);
        label(
            p,
            pos2(x, y + 72.),
            Align2::LEFT_CENTER,
            "The Microsoft Store manages updates.",
            font(14.),
            SOFT,
        );
    }

    pub(super) fn dialog(&mut self, ctx: &Context) {
        let t = self.skin();
        let panel = self.panel.as_mut().unwrap();
        // With reduced motion the dialog is fully visible on its first frame.
        // Don't let the shortcut that opened it dismiss it in the same pass.
        let opening = panel.alpha == 0. && !panel.closing;
        let dt = ctx.input(|i| i.stable_dt.min(0.08));
        panel.alpha = if !t.motion {
            if panel.closing { 0. } else { 1. }
        } else {
            (panel.alpha + if panel.closing { -dt / 0.14 } else { dt / 0.25 }).clamp(0., 1.)
        };
        if panel.alpha <= 0. && panel.closing {
            if let Some(id) = panel.focus {
                ctx.memory_mut(|m| m.request_focus(id));
            }
            self.panel = None;
            ctx.request_repaint();
            return;
        }
        let alpha = panel.alpha * panel.alpha * (3. - 2. * panel.alpha);
        let page = panel.page;
        let closing = panel.closing;
        if closing || alpha < 1. {
            ctx.request_repaint();
        }
        let busy = panel.progress_view;
        let (title_text, w, h) = match page {
            Page::Settings => ("Settings", 692., 454.),
            Page::Keys => ("Keyboard shortcuts", 650., 428.),
            Page::Export if busy => ("Exporting clip", 498., 224.),
            Page::Export if self.session.as_ref().is_some_and(|s| !s.options.video) => {
                ("Export clip", 606., 418.)
            }
            Page::Export => ("Export clip", 606., 522.),
            Page::More => ("More options", 606., 522.),
        };
        let id = Id::unique(("panel", page as u8, busy, h as u32));
        let result = Modal::new(id)
            .area(Modal::default_area(id).fade_in(false))
            .frame(Frame::NONE)
            .backdrop_color(Color32::from_black_alpha((94. * alpha) as u8))
            .show(ctx, |ui| {
                let (_, r) = ui.allocate_space(vec2(w, h));
                if closing {
                    ui.disable();
                }
                ui.set_opacity(alpha);
                let p = ui.painter().clone();
                self.surface(&p, r, 24., alpha);
                let x = r.left() + 28.;
                let y = r.top();
                title(&p, x, y + 40., title_text, 25.);
                if !busy
                    && Action::icon("Close panel", Glyph::Close)
                        .show(
                            ui,
                            center(r.right() - 37., y + 40., 38., 38.),
                            id.with("x"),
                            t,
                        )
                        .clicked
                {
                    self.dismiss();
                }
                let area = rect(x, y + 82., w - 56., h - 107.);
                match page {
                    Page::Settings => self.preferences(ui, t, area),
                    Page::Keys => shortcuts(&p, area),
                    Page::Export if busy => self.progress(ui, t, area),
                    Page::Export => self.options(ui, t, area),
                    Page::More => self.more_options(ui, t, area),
                }
            });
        if !opening
            && !busy
            && self.export.is_none()
            && (result.should_close()
                || ctx.input(|i| match page {
                    Page::Settings => i.modifiers.command && i.key_pressed(Key::Comma),
                    Page::Keys => i.key_pressed(Key::F1),
                    _ => false,
                }) && alpha >= 0.99)
        {
            if page == Page::More {
                self.show(ctx, Page::Export);
            } else {
                self.dismiss();
            }
        }
    }
    fn preferences(&mut self, ui: &mut Ui, t: Skin, r: Rect) {
        let p = ui.painter().clone();
        let x = r.left();
        let y = r.top();
        let w = r.width() / 2. - 23.;
        let right = x + w + 46.;
        rule(&p, pos2(x + w + 23., y), pos2(x + w + 23., r.bottom() - 5.));
        title(&p, x, y + 9., "General", 17.);
        switch(
            ui,
            t,
            rect(x, y + 32., w, 38.),
            "Reduce motion",
            &mut self.settings.reduce_motion,
        );
        text(
            &p,
            x,
            y + 91.,
            if self.system_motion {
                "Keep the glass and background still."
            } else {
                "Animations are disabled in Windows."
            },
            13.,
            SOFT,
        );
        self.about(ui, t, rect(x, y + 153., w, 178.));
        if button(
            ui,
            t,
            rect(right, y + 300., w, 38.),
            "Third-party notices",
            Kind::Secondary,
        ) && !shell::open_notices()
        {
            self.error = Some(
                "Windows couldn’t open the notices. Check the default app for .txt files.".into(),
            );
            self.dismiss();
        }
        title(&p, right, y + 9., "Liquid Glass", 17.);
        self.settings
            .glass
            .show(ui, rect(right, y + 41., w, 72.), Id::unique("finish"), t);
        title(&p, right, y + 154., "Rendering", 17.);
        fit(
            &p,
            rect(right, y + 173., w, 24.),
            &self.gpu,
            13.,
            SOFT,
            false,
        );
        let decoder = self.player.property("hwdec-current");
        text(
            &p,
            right,
            y + 218.,
            if decoder.is_empty() {
                "OpenGL".into()
            } else {
                format!("OpenGL   ·   {decoder}")
            },
            13.,
            SOFT,
        );
        text(&p, right, y + 241., "F1 for keyboard shortcuts", 13., DIM);
    }
    fn progress(&mut self, ui: &mut Ui, t: Skin, r: Rect) {
        let p = ui.painter().clone();
        let (method, k) = self.progress;
        title(&p, r.left(), r.top() + 6., method, 15.);
        label(
            &p,
            pos2(r.right(), r.top() + 6.),
            Align2::RIGHT_CENTER,
            format!("{:.0}%", k * 100.),
            bold(14.),
            WHITE,
        );
        let bar = rect(r.left(), r.top() + 34., r.width(), 6.);
        p.rect_filled(bar, 3., LINE);
        p.rect_filled(rect(bar.left(), bar.top(), bar.width() * k, 6.), 3., WHITE);
        if button(
            ui,
            t,
            rect(r.right() - 108., r.bottom() - 42., 108., 42.),
            "Cancel",
            Kind::Secondary,
        ) && let Some(task) = &self.export
        {
            task.cancel();
        }
    }
}

fn shortcuts(p: &Painter, r: Rect) {
    let rows = [
        ("Ctrl O", "Open video"),
        ("Space", "Play / pause"),
        (",   .", "Step one frame"),
        ("Left   Right", "Seek 5 seconds"),
        ("Shift + arrow", "Seek 1 second"),
        ("Home   End", "First / last frame"),
        ("F", "Fullscreen"),
        ("M", "Mute preview"),
        ("C", "Mark start, then end"),
        ("I   O", "Set start / end"),
        ("[   ]", "Jump to a mark"),
        ("P", "Play selection"),
        ("Ctrl Z", "Undo trim"),
        ("R", "Reset selection"),
        ("E", "Export options"),
        ("Ctrl E", "Quick export"),
    ];
    for (i, (keys, desc)) in rows.into_iter().enumerate() {
        let x = r.left() + (i / 8) as f32 * 301.;
        let y = r.top() + 14. + (i % 8) as f32 * 39.;
        keycap(p, x, y, keys);
        text(p, x + 121., y, desc, 14., SOFT);
    }
}
