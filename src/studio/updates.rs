use super::*;
use crate::updater::{Action as Update, Phase};
#[derive(serde::Serialize, serde::Deserialize)]
pub(super) struct Draft {
    pub path: PathBuf,
    folder: PathBuf,
    position: f64,
    range: Range,
    history: Vec<Range>,
    options: Options,
    muted: bool,
}
impl Draft {
    pub fn from_session(s: &Session, muted: bool) -> Self {
        Self {
            path: std::path::absolute(&s.source.path).unwrap_or_else(|_| s.source.path.clone()),
            folder: s.folder.clone(),
            position: s.position,
            range: s.range,
            history: s.history.clone(),
            options: s.options,
            muted,
        }
    }
}
impl Studio {
    pub(super) fn restore_update(&mut self) {
        if let Some(d) = self.restored.take()
            && let Some(s) = &mut self.session
            && s.source.path == d.path
            && (s.source.duration - d.range.duration).abs() < 0.001
        {
            s.range = d.range;
            s.history = d.history;
            s.options = d.options;
            s.folder = d.folder;
            if self.muted != d.muted {
                self.mute()
            }
            self.seek(d.position);
        }
    }
    pub(super) fn begin_update(&mut self) {
        if self.export.is_none()
            && self.requested.is_none()
            && self.loading.is_none()
            && !self.updates.modal()
        {
            self.pause();
            self.updates.send(Update::Install);
        }
    }
    pub(super) fn about(&mut self, ui: &mut Ui, t: Skin, r: Rect) {
        let p = ui.painter().clone();
        let x = r.left();
        let y = r.top();
        let w = r.width();
        title(&p, x, y, "About Saber", 17.);
        label(
            &p,
            pos2(r.right(), y),
            Align2::RIGHT_CENTER,
            concat!("v", env!("CARGO_PKG_VERSION")),
            font(14.),
            SOFT,
        );
        let v = &self.updates.view;
        let mut auto = v.automatic;
        switch(
            ui,
            t,
            rect(x, y + 18., w, 38.),
            "Check for updates daily",
            &mut auto,
        );
        if auto != v.automatic {
            self.updates.send(Update::Auto(auto))
        }
        let (name, info) = match &v.phase {
            Phase::Checking => ("Checking…".into(), "Contacting GitHub"),
            Phase::CheckFailed(msg) => ("Retry check".into(), msg.as_str()),
            Phase::Available if v.version.is_some() => (
                format!("Update available · v{}", v.version.as_deref().unwrap()),
                "Restarts Saber and reopens your clip.",
            ),
            Phase::Current => ("Check for updates".into(), "Saber is up to date."),
            _ => ("Check for updates".into(), "Stable releases from GitHub."),
        };
        let install = matches!(v.phase, Phase::Available);
        let checking = matches!(v.phase, Phase::Checking);
        let lines = p.layout(info.to_string(), font(13.), SOFT, w);
        p.galley(pos2(x, y + 111.), lines, SOFT);
        if button(
            ui,
            t,
            rect(x, y + 62., w, 39.),
            &name,
            if install {
                Kind::Primary
            } else {
                Kind::Secondary
            },
        ) && !checking
        {
            if install {
                self.begin_update()
            } else {
                self.updates.send(Update::Check)
            }
        }
    }
    pub(super) fn update_dialog(&mut self, ctx: &Context) {
        let t = self.skin();
        let v = &self.updates.view;
        let id = Id::unique("saber-update");
        Modal::new(id)
            .area(Modal::default_area(id).fade_in(false))
            .frame(Frame::NONE)
            .backdrop_color(Color32::from_black_alpha(175))
            .show(ctx, |ui| {
                let failed = matches!(v.phase, Phase::Failed(_));
                let (_, r) = ui.allocate_space(vec2(464., if failed { 235. } else { 168. }));
                let p = ui.painter().clone();
                self.surface(&p, r, 24., 1.);
                let x = r.left() + 26.;
                let y = r.top();
                let version = v.version.as_deref().unwrap_or("");
                let heading = if failed {
                    "Update paused".to_owned()
                } else {
                    format!("Updating Saber · v{version}")
                };
                title(&p, x, y + 38., &heading, 22.);
                let (status, progress) = match &v.phase {
                    Phase::Failed(message) => {
                        let lines = p.layout(message.to_owned(), font(15.), SOFT, r.width() - 52.);
                        p.galley(pos2(x, y + 74.), lines, SOFT);
                        if button(
                            ui,
                            t,
                            rect(x, y + 171., 122., 40.),
                            "Close",
                            Kind::Secondary,
                        ) || ctx.input(|i| i.key_pressed(Key::Escape))
                        {
                            self.updates.send(Update::Dismiss)
                        }
                        if v.version.is_some()
                            && button(
                                ui,
                                t,
                                rect(r.right() - 148., y + 171., 122., 40.),
                                "Retry",
                                Kind::Primary,
                            )
                        {
                            self.updates.send(Update::Install)
                        }
                        return;
                    }
                    Phase::Downloading(n, total) if *total > 0 => (
                        format!(
                            "Downloading   ·   {:.1} of {:.1} MB",
                            *n as f64 / 1e6,
                            *total as f64 / 1e6
                        ),
                        Some(*n as f32 / *total as f32),
                    ),
                    Phase::Verifying => ("Verifying".into(), None),
                    Phase::Installing => ("Installing".into(), None),
                    Phase::Restarting => ("Restarting".into(), None),
                    _ => ("Preparing download".into(), None),
                };
                text(&p, x, y + 89., status, 15., SOFT);
                let bar = rect(x, y + 122., r.width() - 52., 6.);
                p.rect_filled(bar, 3., LINE);
                if let Some(k) = progress {
                    label(
                        &p,
                        pos2(r.right() - 26., y + 89.),
                        Align2::RIGHT_CENTER,
                        format!("{:.0}%", k * 100.),
                        bold(15.),
                        WHITE,
                    );
                    p.rect_filled(rect(x, bar.top(), bar.width() * k, 6.), 3., WHITE);
                } else {
                    let k = if t.motion {
                        ctx.request_repaint();
                        0.5 + 0.5 * (ctx.input(|i| i.time) as f32 * 3.).sin()
                    } else {
                        0.5
                    };
                    p.rect_filled(
                        rect(x + bar.width() * 0.7 * k, bar.top(), bar.width() * 0.3, 6.),
                        3.,
                        WHITE,
                    );
                }
            });
    }
}
