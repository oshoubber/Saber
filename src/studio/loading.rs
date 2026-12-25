use super::*;

// The active session remains usable after a failed replacement. Only the
// incoming decoder is allowed to finish this transition.
const ENTER: f32 = 0.17;
const REVEAL: f32 = 0.38;
const GLASS_END: f32 = 0.44;
const AURA_END: f32 = 0.94;

// These fades are independent of decoder readiness. The picture is fully
// visible and interactive while the last, diffuse light dissipates.
fn light_levels(seconds: f32) -> (f32, f32) {
    let glass = 1. - ease(seconds / GLASS_END);
    let aura = 1. - ease((seconds - 0.12) / (AURA_END - 0.12));
    (glass, aura)
}

pub(super) fn ease(x: f32) -> f32 {
    let t = x.clamp(0., 1.);
    t * t * (3. - 2. * t)
}

// Clear the outgoing edges before the next picture fills the viewport.
// They need separate envelopes when the aspect ratios differ.
fn dissolve(reveal: f32) -> (f32, f32) {
    (1. - ease(reveal / 0.54), ease((reveal - 0.25) / 0.75))
}

pub(super) struct Loading {
    path: PathBuf,
    from_home: bool,
    start: Instant,
    source: Option<Source>,
    first_frame: bool,
    reveal: Option<Instant>,
}

impl Loading {
    fn new(path: PathBuf, from_home: bool) -> Self {
        Self {
            path,
            from_home,
            start: Instant::now(),
            source: None,
            first_frame: false,
            reveal: None,
        }
    }
    fn progress(&self) -> (f32, f32) {
        (
            ease(self.start.elapsed().as_secs_f32() / ENTER),
            self.reveal
                .map_or(0., |at| ease(at.elapsed().as_secs_f32() / REVEAL)),
        )
    }
    pub fn pending(&self) -> bool {
        self.reveal.is_none()
    }
    pub fn title_opacity(&self) -> f32 {
        let (enter, out) = self.progress();
        1. - enter * (1. - out)
    }
    pub fn video_opacity(&self) -> f32 {
        if self.pending() || self.from_home {
            1.
        } else {
            dissolve(self.progress().1).1
        }
    }

    fn prepare(
        &mut self,
        player: &mut Player,
        frame: &mut eframe::Frame,
        size: [i32; 2],
    ) -> Result<(), String> {
        for change in player.changes() {
            match change {
                Change::Loaded => self.source = Some(Source::inspect(player, self.path.clone())?),
                Change::Restart if self.source.is_some() => self.first_frame = true,
                Change::Restart => {}
                Change::Failed => {
                    return Err("Couldn't read this video. Try another local file.".into());
                }
            }
        }
        // Keep driving libmpv until it has actually presented a paused frame.
        // File metadata alone can arrive well before the picture.
        if let Some(source) = &self.source {
            let aspect = source.width.max(1) as f32 / source.height.max(1) as f32;
            let w = (size[0] as f32).min(size[1] as f32 * aspect);
            player.image(
                frame,
                [
                    (w.round() as i32).max(1),
                    ((w / aspect).round() as i32).max(1),
                ],
            )?;
        }
        Ok(())
    }
}

impl Session {
    fn loaded(ctx: &Context, source: Source, last_folder: Option<PathBuf>) -> Self {
        let folder =
            last_folder.unwrap_or_else(|| source.path.parent().unwrap_or(Path::new(".")).into());
        let plan = media::scrub::Plan::new(&source);
        Self {
            options: Options::new(&source),
            position: 0.,
            range: Range::new(source.duration),
            history: vec![],
            strip: Task::strip(ctx, source.clone(), plan),
            source,
            folder,
            frames: Default::default(),
            seeking: None,
            drag: None,
            drag_target: None,
            drag_moved: Instant::now(),
            preview: false,
            scrub: media::scrub::Cache::new(plan),
            scrub_visible: false,
        }
    }
}

pub(super) fn viewport(r: Rect, fullscreen: bool) -> Rect {
    if fullscreen {
        r
    } else {
        rect(20., 66., r.width() - 40., r.height() - 310.)
    }
}

impl Studio {
    pub(super) fn pending(&self) -> bool {
        self.loading.as_ref().is_some_and(Loading::pending)
    }
    pub(super) fn begin_load(&mut self, ctx: &Context, path: PathBuf) -> Result<(), String> {
        let path = std::path::absolute(path).map_err(|_| "Choose a local video file.")?;
        if !path.is_file() {
            return Err("Can't find this file. Choose a video on disk.".into());
        }
        self.pause();
        let home = self.session.is_none();
        // Allocate a second surface lazily, then alternate the two. Stopping
        // the outgoing player releases the old file but preserves its GL image.
        let incoming = if let Some(old) = self.session.as_mut() {
            old.drag = None;
            old.drag_target = None;
            if self.standby.is_none() {
                self.standby = Some(Player::new(ctx.clone())?);
            }
            self.standby.as_mut().unwrap()
        } else {
            &mut self.player
        };
        incoming.changes();
        incoming.command(&["set", "pause", "yes"]);
        incoming.command(&["set", "mute", if self.muted { "yes" } else { "no" }]);
        if !incoming.command(&["loadfile", &path.to_string_lossy(), "replace"]) {
            return Err("Cannot open this file.".into());
        }
        let mut load = Loading::new(path, home);
        if home && ctx.cumulative_frame_nr() == 0 {
            // Open with starts directly on the loader, without flashing the drop prompt.
            load.start -= std::time::Duration::from_secs_f32(ENTER);
        }
        self.loading = Some(load);
        ctx.request_repaint();
        Ok(())
    }

    pub(super) fn advance_load(&mut self, ctx: &Context, frame: &mut eframe::Frame, r: Rect) {
        let motion = self.skin().motion;
        let Some(mut load) = self.loading.take() else {
            return;
        };
        if motion && ctx.input(|i| i.viewport().minimized != Some(true)) {
            ctx.request_repaint();
        }
        if let Some(at) = load.reveal {
            if motion && at.elapsed().as_secs_f32() < AURA_END {
                self.loading = Some(load);
            }
            return;
        }
        let (enter, _) = load.progress();
        let incoming = if load.from_home {
            &mut self.player
        } else {
            self.standby.as_mut().unwrap()
        };
        if ctx.input(|i| i.key_pressed(Key::Escape)) {
            incoming.command(&["stop"]);
            self.requested = None;
            ctx.request_repaint();
            return;
        }
        let size = viewport(r, self.fullscreen).size() * ctx.pixels_per_point();
        let result = load.prepare(incoming, frame, [size.x as i32, size.y as i32]);
        if let Err(error) = result {
            incoming.command(&["stop"]);
            self.error = Some(error);
            ctx.request_repaint();
            return;
        }
        if !load.first_frame || (motion && enter < 1.) {
            self.loading = Some(load);
            return;
        }
        if let Some(next) = self.requested.take() {
            // A newer drop superseded this one. Never publish the interim
            // clip or start its thumbnail job.
            incoming.command(&["stop"]);
            match self.begin_load(ctx, next) {
                Ok(()) => {
                    if let Some(replacement) = &mut self.loading {
                        replacement.start = load.start;
                    }
                }
                Err(error) => self.error = Some(error),
            }
            return;
        }
        if !load.from_home {
            std::mem::swap(&mut self.player, self.standby.as_mut().unwrap());
            self.standby.as_ref().unwrap().command(&["stop"]);
        }
        self.session = Some(Session::loaded(
            ctx,
            load.source.take().unwrap(),
            self.last_folder.clone(),
        ));
        self.playing = false;
        #[cfg(feature = "portable")]
        self.restore_update();
        if motion {
            load.reveal = Some(Instant::now());
            self.loading = Some(load);
        }
        ctx.request_repaint();
    }

    pub(super) fn draw_loading(&self, ui: &Ui, r: Rect) {
        let Some(load) = &self.loading else { return };
        let p = ui.painter();
        let motion = self.skin().motion;
        let (enter, out) = if motion { load.progress() } else { (1., 0.) };
        let cover = enter * (1. - out);
        let view = viewport(r, self.fullscreen);
        let elapsed = load.start.elapsed().as_secs_f32();
        let surface = rgb(0x090b0f);
        if cover > 0. && load.from_home {
            // The landing stack stays visible while the rest of the page recedes.
            p.rect_filled(
                r.shrink(1.),
                shell::corner_radius(ui.ctx()),
                tone(surface, cover),
            );
        } else if cover > 0. {
            if let Some((id, aspect)) = self.standby.as_ref().and_then(Player::still)
                && !load.pending()
            {
                let w = view.width().min(view.height() * aspect);
                let b = center(view.center().x, view.center().y, w, w / aspect);
                Image::new((id, b.size()))
                    .corner_radius(if self.fullscreen { 0. } else { 13. })
                    .tint(tone(WHITE, dissolve(out).0))
                    .paint_at(ui, b);
            }
            // Keep the previous frame visible beneath the moving plates.
            let mut body = r.shrink(1.);
            if !self.fullscreen {
                body.min.y = 60.;
            }
            p.rect_filled(
                body,
                shell::corner_radius(ui.ctx()),
                tone(Color32::BLACK, 0.78 * cover),
            );
        }
        let k = ((r.height() - 158.) / 550.).clamp(0.7, 1.18);
        let home = r.center() - vec2(0., 119. * k);
        let at = if load.from_home {
            home.lerp(view.center(), enter)
        } else {
            view.center()
        };
        let base = (view.height() * 0.40).clamp(100., 172.);
        let width = if load.from_home {
            lerp(284. * k..=base, enter)
        } else {
            base * (0.84 + 0.16 * enter)
        };
        let seconds = load.reveal.map_or(0., |at| at.elapsed().as_secs_f32());
        let (glass, aura) = light_levels(seconds);
        let opacity = if load.from_home { glass } else { enter * glass };
        if motion && aura > 0. {
            self.glass.aura(
                p,
                at,
                width,
                elapsed,
                enter * aura,
                ease(seconds / AURA_END),
            );
        }
        let shape = Crystal {
            bounds: Rect::from_center_size(
                at,
                vec2(1., 250. / 284.) * width * (0.90 + 0.10 * glass),
            ),
        };
        if opacity > 0. {
            shape.loading(
                &self.glass,
                p,
                if motion { elapsed } else { 0. },
                opacity,
                self.settings.glass.fraction(),
            );
        }
        let label = if motion {
            // Don't flash a filename during a short, already completed load.
            let wait = load
                .reveal
                .unwrap_or_else(Instant::now)
                .duration_since(load.start)
                .as_secs_f32();
            ease((wait - 0.48) / 0.16) * (1. - out)
        } else {
            1.
        };
        if label > 0. {
            let name = load.path.file_name().unwrap_or_default().to_string_lossy();
            fit(
                p,
                center(at.x, at.y + width * 0.5 + 10., view.width().min(400.), 26.),
                &format!("Opening {name}…"),
                14.,
                tone(WHITE, label),
                true,
            );
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn light_outlasts_the_glass_and_eases_to_zero() {
        assert_eq!(light_levels(0.), (1., 1.));
        let (glass, aura) = light_levels(GLASS_END);
        assert_eq!(glass, 0.);
        assert!(aura > 0.5);
        assert!(light_levels(AURA_END - 1. / 60.).1 < 0.002);
        assert_eq!(light_levels(AURA_END), (0., 0.));
    }

    #[test]
    fn different_aspect_ratios_have_a_clean_handoff() {
        assert_eq!(dissolve(0.), (1., 0.));
        assert_eq!(dissolve(1.), (0., 1.));
        for frame in 0..=100 {
            let (old, new) = dissolve(frame as f32 / 100.);
            assert!(old + new <= 1.);
            assert!(old.min(new) < 0.16);
        }
    }
}
