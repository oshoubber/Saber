mod editor;
mod export;
#[cfg(feature = "qa")]
#[path = "../qa/interaction.rs"]
mod interaction;
mod loading;
mod panels;
#[cfg(feature = "portable")]
mod updates;

use crate::{
    clip::{Encoding, Options, Range, Source, time},
    glass::{Crystal, Glass},
    media::{self, Job, Message, Receipt, Task},
    paint::*,
    player::{Change, Player},
    shell,
};
use eframe::{egui::*, glow};
use std::{
    fs,
    path::{Path, PathBuf},
    sync::Arc,
    time::Instant,
};

#[derive(Clone, Copy, PartialEq, Eq)]
enum Page {
    Settings,
    Keys,
    Export,
    More,
}
struct Panel {
    page: Page,
    progress_view: bool,
    closing: bool,
    alpha: f32,
    focus: Option<Id>,
}
#[derive(Clone, Copy, PartialEq)]
struct Preferences {
    glass: GlassFinish,
    reduce_motion: bool,
}
impl Preferences {
    fn path() -> Option<PathBuf> {
        Some(
            PathBuf::from(std::env::var_os("LOCALAPPDATA")?)
                .join("Saber")
                .join("settings.txt"),
        )
    }
    fn load() -> Self {
        let s = Self::path()
            .and_then(|p| fs::read_to_string(p).ok())
            .unwrap_or_default();
        Self::parse(&s)
    }
    fn parse(s: &str) -> Self {
        let mut parts = s.split_whitespace();
        Self {
            glass: GlassFinish::new(parts.next().and_then(|x| x.parse().ok()).unwrap_or(18)),
            // Keep the original motion-enabled bit. Ignore the retired GPU preference.
            reduce_motion: parts.next() == Some("0"),
        }
    }
    fn save(self) -> std::io::Result<()> {
        let Some(path) = Self::path() else {
            return Ok(());
        };
        fs::create_dir_all(path.parent().unwrap())?;
        let tmp = path.with_extension(format!("{}.tmp", std::process::id()));
        fs::write(
            &tmp,
            format!("{} {}", self.glass.percent(), u8::from(!self.reduce_motion)),
        )?;
        fs::rename(tmp, path)
    }
}
#[test]
fn reduce_motion_preserves_existing_animation_choice() {
    assert!(!Preferences::parse("").reduce_motion);
    assert!(!Preferences::parse("18 1 0").reduce_motion);
    assert!(Preferences::parse("66 0 1").reduce_motion);
    assert!(Preferences::parse("66 0") == Preferences::parse("66 0 0"));
    assert_eq!(Preferences::parse("66 0").glass.percent(), 66);
}

struct Session {
    source: Source,
    range: Range,
    history: Vec<Range>,
    options: Options,
    position: f64,
    folder: PathBuf,
    strip: Task,
    frames: [Option<(TextureHandle, Instant)>; 12],
    preview: bool,
    seeking: Option<(f64, Instant)>,
    drag: Option<(u8, f32)>,
    drag_target: Option<f64>,
    drag_moved: Instant,
    scrub: media::scrub::Cache,
    scrub_visible: bool,
}
impl Session {
    fn remember(&mut self) {
        if self.history.last() != Some(&self.range) {
            if self.history.len() >= 128 {
                self.history.remove(0);
            }
            self.history.push(self.range);
        }
    }
}
pub struct Studio {
    #[cfg(feature = "portable")]
    updates: crate::updater::Client,
    #[cfg(feature = "portable")]
    restored: Option<updates::Draft>,
    #[cfg(feature = "portable")]
    ready: bool,
    player: Player,
    glass: Arc<Glass>,
    gpu: String,
    settings: Preferences,
    saved: Preferences,
    system_motion: bool,
    session: Option<Session>,
    loading: Option<loading::Loading>,
    standby: Option<Player>,
    panel: Option<Panel>,
    export: Option<Task>,
    progress: (&'static str, f32),
    receipt: Option<Receipt>,
    error: Option<String>,
    muted: bool,
    playing: bool,
    fullscreen: bool,
    closing: bool,
    last_folder: Option<PathBuf>,
    requested: Option<PathBuf>,
    drag_over: bool,
    crystal_press: bool,
    crystal_open: Option<Instant>,
    ray_time: f64,
    ray_frame: Option<Instant>,
}
impl Studio {
    pub fn new(
        player: Player,
        glass: Arc<Glass>,
        gpu: String,
        file: Option<PathBuf>,
        ctx: &Context,
    ) -> Self {
        #[cfg(not(feature = "portable"))]
        let _ = ctx;
        #[cfg(feature = "portable")]
        let restored = crate::updater::handoff::restored_session()
            .and_then(|s| serde_json::from_str::<updates::Draft>(&s).ok());
        #[cfg(feature = "portable")]
        let file = file.or_else(|| restored.as_ref().map(|draft| draft.path.clone()));
        let settings = Preferences::load();
        Self {
            player,
            glass,
            gpu,
            #[cfg(feature = "portable")]
            updates: crate::updater::Client::new(ctx),
            #[cfg(feature = "portable")]
            ready: false,
            #[cfg(feature = "portable")]
            restored,
            settings,
            saved: settings,
            system_motion: windows_motion(),
            session: None,
            loading: None,
            standby: None,
            panel: None,
            export: None,
            progress: ("", 0.),
            receipt: None,
            error: None,
            muted: false,
            playing: false,
            fullscreen: false,
            closing: false,
            last_folder: None,
            requested: file,
            drag_over: false,
            crystal_press: false,
            crystal_open: None,
            ray_time: 0.,
            ray_frame: None,
        }
    }
    fn skin(&self) -> Skin {
        Skin {
            system: System::Glass,
            variant: Variant::A,
            accent: WHITE,
            glass_finish: self.settings.glass,
            motion: !self.settings.reduce_motion && self.system_motion,
        }
    }
    fn surface(&self, p: &Painter, r: Rect, radius: f32, alpha: f32) {
        self.glass.paint(
            p,
            r,
            [radius, 1., alpha, 0.],
            self.settings.glass.fraction(),
            self.ray_time as f32,
        );
    }
    fn open(&mut self, path: PathBuf) {
        self.crystal_open = None;
        self.crystal_press = false;
        if self.export.is_some() {
            return;
        }
        self.requested = Some(path);
    }
    fn browse(&mut self) {
        self.crystal_open = None;
        if self.export.is_some() {
            return;
        }
        self.pause();
        if let Some(path) = rfd::FileDialog::new()
            .set_title("Open a video in Saber")
            .add_filter(
                "Video",
                &[
                    "mp4", "m4v", "mkv", "webm", "mov", "avi", "wmv", "flv", "mpg", "mpeg", "ts",
                    "m2ts", "mts", "3gp", "ogv", "vob", "mxf", "gif",
                ],
            )
            .add_filter("All files", &["*"])
            .pick_file()
        {
            self.open(path)
        }
    }
    fn poll(&mut self, ctx: &Context) {
        if self.pending() {
            return;
        }
        for event in self.player.changes() {
            match event {
                Change::Loaded => {}
                Change::Failed => {
                    self.error = Some("Couldn't read this video. Try another local file.".into())
                }
                Change::Restart => {
                    if let Some(s) = &mut self.session
                        && (s.drag.is_some() || !self.player.flag(c"seeking"))
                    {
                        s.seeking = None;
                        if s.drag.is_none() {
                            s.scrub_visible = false;
                        }
                    }
                }
            }
        }
        if let Some(s) = &mut self.session {
            for m in s.strip.rx.try_iter() {
                match m {
                    Message::Thumb(n, img) => {
                        s.frames[n] = Some((
                            ctx.load_texture(format!("strip-{n}"), img, TextureOptions::LINEAR),
                            Instant::now(),
                        ));
                    }
                    Message::Samples(batch) => s.scrub.append(batch),
                    _ => {}
                }
            }
            // Synchronous mpv getters can wait for the decoder. While dragging,
            // the pointer is authoritative and playback is already paused.
            if s.drag.is_none()
                && (!s.scrub_visible
                    || s.seeking
                        .is_none_or(|(_, at)| at.elapsed().as_secs_f32() > 1.8))
            {
                let pos = self.player.number(c"time-pos").clamp(0., s.source.duration);
                if let Some((target, when)) = s.seeking
                    && (when.elapsed().as_secs_f32() > 1.8
                        || (!s.scrub_visible && (target - pos).abs() < 0.00001))
                {
                    s.seeking = None;
                    s.scrub_visible = false;
                }
                if s.seeking.is_none() {
                    s.position = pos;
                }
                self.playing = !self.player.flag(c"pause");
                if s.preview
                    && s.seeking.is_none()
                    && (pos >= s.range.end - 0.0001 || self.player.flag(c"eof-reached"))
                {
                    s.preview = false;
                    self.player.command(&["set", "pause", "yes"]);
                    self.player
                        .command(&["seek", &s.range.start.to_string(), "absolute+exact"]);
                }
            }
        }
        if let Some(task) = &self.export {
            let mut finished = false;
            for m in task.rx.try_iter().collect::<Vec<_>>() {
                match m {
                    Message::Progress(method, value) => self.progress = (method, value),
                    Message::Finished(outcome) => {
                        finished = true;
                        match outcome {
                            Ok(receipt) => {
                                self.progress.1 = 1.;
                                self.receipt = Some(receipt);
                                self.dismiss();
                            }
                            Err(e) if e == "Cancelled" => {
                                self.dismiss();
                            }
                            Err(e) => {
                                self.error = Some(e);
                                self.dismiss();
                            }
                        }
                    }
                    _ => {}
                }
            }
            if finished {
                self.export = None;
                if self.closing {
                    ctx.send_viewport_cmd(ViewportCommand::Close)
                }
            }
        }
    }
    fn pause(&mut self) {
        self.player.command(&["set", "pause", "yes"]);
        self.playing = false;
        if let Some(s) = &mut self.session {
            s.preview = false;
        }
    }
    fn play(&mut self) {
        self.receipt = None;
        if self.playing {
            self.pause();
            return;
        }
        if self.player.flag(c"eof-reached") {
            self.seek(0.);
        }
        self.player.command(&["set", "pause", "no"]);
        self.playing = true;
    }
    fn mute(&mut self) {
        self.muted = !self.muted;
        self.player
            .command(&["set", "mute", if self.muted { "yes" } else { "no" }]);
    }
    fn seek(&mut self, at: f64) {
        self.receipt = None;
        if let Some(s) = &mut self.session {
            let target = at.clamp(0., s.source.duration);
            s.position = target;
            s.preview = false;
            s.seeking = Some((target, Instant::now()));
            self.player
                .command(&["seek", &format!("{target:.9}"), "absolute+exact"]);
        }
    }
    fn preview(&mut self) {
        if let Some(s) = &self.session {
            if s.preview {
                self.pause();
                return;
            }
            self.seek(s.range.start);
            self.session.as_mut().unwrap().preview = true;
            self.player.command(&["set", "pause", "no"]);
        }
    }
    fn step(&mut self, next: bool) {
        self.receipt = None;
        self.pause();
        if let Some(s) = &mut self.session {
            s.seeking = None;
            s.scrub_visible = false;
        }
        self.player.command(&[if next {
            "frame-step"
        } else {
            "frame-back-step"
        }]);
    }
    fn edit(&mut self, key: Key) {
        let Some(s) = &mut self.session else { return };
        self.receipt = None;
        s.preview = false;
        if key == Key::Z {
            if let Some(r) = s.history.pop() {
                s.range = r;
            }
            return;
        }
        s.remember();
        match key {
            Key::C => s.range.mark(s.position),
            Key::I => s.range.set_start(s.position),
            Key::O => s.range.set_end(s.position),
            Key::R => s.range = Range::new(s.source.duration),
            _ => {}
        }
    }
    fn expand(&mut self, ctx: &Context) {
        self.fullscreen = !self.fullscreen;
        ctx.send_viewport_cmd(ViewportCommand::Fullscreen(self.fullscreen));
    }
    fn show(&mut self, ctx: &Context, page: Page) {
        if self.export.is_some() {
            return;
        }
        if let Some(p) = &mut self.panel
            && p.page == page
        {
            p.closing = !p.closing;
            return;
        }
        self.pause();
        self.receipt = None;
        self.error = None;
        self.panel = Some(Panel {
            page,
            progress_view: false,
            closing: false,
            alpha: 0.,
            focus: ctx.memory(|m| m.focused()),
        });
        ctx.memory_mut(|m| m.stop_text_input());
        ctx.request_repaint();
    }
    fn dismiss(&mut self) {
        if let Some(p) = &mut self.panel {
            p.closing = true
        }
    }
    fn start_export(&mut self, ctx: &Context) {
        let Some(s) = &self.session else { return };
        if self.export.is_some() {
            return;
        }
        if s.range.len() < 0.00001 {
            self.error = Some("Move the end past the start.".into());
            self.dismiss();
            return;
        }
        let job = Job {
            source: s.source.clone(),
            range: s.range,
            options: s.options,
            folder: s.folder.clone(),
        };
        if self.panel.is_none() {
            self.show(ctx, Page::Export);
        }
        if let Some(panel) = &mut self.panel {
            panel.progress_view = true;
        }
        self.progress = ("Preparing", 0.);
        self.export = Some(Task::export(ctx, job));
    }
    fn keyboard(&mut self, ctx: &Context) {
        if self.panel.is_some() {
            return;
        }
        let events = ctx.input(|i| i.events.clone());
        for e in events {
            let Event::Key {
                key,
                physical_key,
                pressed: true,
                modifiers: m,
                repeat,
                ..
            } = e
            else {
                continue;
            };
            let key = if matches!(physical_key, Some(Key::Period | Key::Comma)) {
                physical_key.unwrap()
            } else {
                key
            };
            if repeat
                && !matches!(
                    key,
                    Key::Comma | Key::Period | Key::ArrowLeft | Key::ArrowRight
                )
            {
                continue;
            }
            if key == Key::Escape {
                if self.fullscreen {
                    self.expand(ctx)
                } else if self.error.take().is_none() {
                    self.receipt = None;
                }
                continue;
            }
            if m.command && key == Key::O {
                self.browse();
                break;
            }
            if key == Key::F1 {
                self.show(ctx, Page::Keys);
                break;
            }
            if key == Key::Comma && m.command {
                self.show(ctx, Page::Settings);
                break;
            }
            let Some(s) = &self.session else { continue };
            let here = s.position;
            let by = if m.shift { 1. } else { 5. };
            match key {
                Key::Space if ctx.memory(|m| m.focused().is_none()) => self.play(),
                Key::Comma | Key::Period => self.step(key == Key::Period),
                Key::ArrowLeft => self.seek(here - by),
                Key::ArrowRight => self.seek(here + by),
                Key::Home => self.seek(0.),
                Key::End => self.seek(s.source.duration),
                Key::OpenBracket => self.seek(s.range.start),
                Key::CloseBracket => self.seek(s.range.end),
                Key::C | Key::I | Key::O | Key::R if !m.command => self.edit(key),
                Key::Z if m.command => self.edit(key),
                Key::P => self.preview(),
                Key::M => self.mute(),
                Key::F | Key::F11 => self.expand(ctx),
                Key::E => {
                    if m.command {
                        self.start_export(ctx)
                    } else {
                        self.show(ctx, Page::Export)
                    }
                    break;
                }
                _ => {}
            }
        }
    }
    fn header(&mut self, ui: &mut Ui, r: Rect) {
        let t = self.skin();
        let p = ui.painter().clone();
        let y = 32.;
        let w = r.width();
        symbol(&p, pos2(35., y), Icon::Logo, 25., WHITE);
        title(&p, 56., y - 0.5, "Saber", 20.);
        if let Some(s) = &self.session {
            fit(
                &p,
                rect(285., 10., w - 578., 44.),
                &s.source.name(),
                14.,
                tone(
                    SOFT,
                    self.loading
                        .as_ref()
                        .map_or(1., loading::Loading::title_opacity),
                ),
                true,
            );
            if icon_button(
                ui,
                t,
                center(167., y, 40., 40.),
                Icon::Open,
                "Open video  ·  Ctrl+O",
            ) {
                self.browse();
            }
        }
        if icon_button(
            ui,
            t,
            center(
                w - if cfg!(feature = "portable") {
                    264.
                } else {
                    222.
                },
                y,
                40.,
                40.,
            ),
            Icon::Keys,
            "Keyboard shortcuts  ·  F1",
        ) {
            self.show(ui.ctx(), Page::Keys);
        }
        #[cfg(feature = "portable")]
        if let Some(version) = &self.updates.view.version {
            let c = pos2(w - 222., y);
            let clicked = icon_button(
                ui,
                t,
                Rect::from_center_size(c, vec2(34., 34.)),
                Icon::Download,
                &format!("Update available · v{version}"),
            );
            p.circle_filled(c + vec2(12., -11.), 3., WHITE);
            if clicked {
                self.begin_update()
            }
        }
        if Action::icon("Settings", Glyph::Gear)
            .show(ui, center(w - 178., y, 40., 40.), Id::unique("settings"), t)
            .response
            .on_hover_text("Settings")
            .clicked()
        {
            self.show(ui.ctx(), Page::Settings);
        }
        rule(&p, pos2(w - 148., y - 10.), pos2(w - 148., y + 10.));
        let max = ui.input(|i| i.viewport().maximized.unwrap_or(false));
        for (x, ic, name, cmd) in [
            (
                117.,
                Icon::Min,
                "Minimize",
                ViewportCommand::Minimized(true),
            ),
            (
                75.,
                if max { Icon::Restore } else { Icon::Max },
                if max { "Restore" } else { "Maximize" },
                ViewportCommand::Maximized(!max),
            ),
            (33., Icon::X, "Close", ViewportCommand::Close),
        ] {
            if icon_button(ui, t, center(w - x, y, 42., 40.), ic, name) {
                ui.ctx().send_viewport_cmd(cmd);
            }
        }
    }
    fn glass_button(&mut self, ui: &mut Ui, hero: Rect) {
        let t = self.skin();
        let crystal = Crystal { bounds: hero };
        let interactive = ui.is_enabled() && self.loading.is_none() && !self.drag_over;
        let button = ui.interact(
            hero,
            Id::unique("open-glass"),
            if interactive {
                Sense::click()
            } else {
                Sense::hover()
            },
        );
        button.widget_info(|| WidgetInfo::labeled(Role::Button, interactive, "Open video"));
        // Hold the hit shape steady while the plates compress under the pointer.
        if !interactive {
            self.crystal_press = false;
            self.crystal_open = None;
        } else if let Some(origin) = ui.input(|i| {
            i.events.iter().find_map(|e| match e {
                Event::PointerButton {
                    pos,
                    pressed: true,
                    button: PointerButton::Primary,
                    ..
                } => Some(*pos),
                _ => None,
            })
        }) {
            self.crystal_press = crystal.contains(origin);
        }
        let hovered = interactive
            && button.hovered()
            && ui.input(|i| i.pointer.hover_pos().is_some_and(|p| crystal.contains(p)));
        if hovered {
            ui.ctx().set_cursor_icon(CursorIcon::PointingHand);
        }
        let pressed = self.crystal_press && hovered && button.is_pointer_button_down_on();
        let activated = interactive
            && button.clicked()
            && (!button.clicked_by(PointerButton::Primary)
                || self.crystal_press
                    && button
                        .interact_pointer_pos()
                        .is_some_and(|p| crystal.contains(p)));
        if !ui.input(|i| i.pointer.primary_down()) {
            self.crystal_press = false;
        }
        if activated && self.crystal_open.is_none() {
            self.crystal_open = Some(Instant::now());
        }
        // A fast tap can arrive in one frame. Let the press and rebound render
        // before the synchronous Windows file picker takes the event loop.
        let elapsed = self.crystal_open.map(|start| start.elapsed().as_secs_f32());
        let pressure = t.animation(
            ui,
            Id::unique("glass-press"),
            pressed || elapsed.is_some_and(|s| s < 0.06),
            0.055,
            0.11,
        );
        let hover = t.animation(
            ui,
            Id::unique("crystal"),
            hovered || button.has_focus() || self.drag_over,
            0.36,
            0.62,
        );
        if interactive {
            shell::pointer::crystal(crystal, ui.ctx().pixels_per_point());
        }
        if t.motion {
            crystal.paint(
                &self.glass,
                ui.painter(),
                hover,
                pressure,
                self.ray_time as f32,
                self.settings.glass.fraction(),
            );
        } else {
            crystal.paint(
                &self.glass,
                ui.painter(),
                hover * (1. - 0.55 * pressure),
                0.,
                0.,
                self.settings.glass.fraction(),
            );
        }
        if let Some(s) = elapsed {
            ui.ctx().request_repaint();
            if !t.motion || s >= 0.16 {
                self.browse();
            }
        }
    }
    fn landing(&mut self, ui: &mut Ui, r: Rect) {
        let p = ui.painter().clone();
        let t = self.skin();
        let x = r.center().x;
        let y = r.center().y;
        let k = ((r.height() - 158.) / 550.).clamp(0.7, 1.18);
        if !self.pending() {
            self.glass_button(ui, center(x, y - 119. * k, 284. * k, 250. * k));
        }
        mid(
            &p,
            x,
            y + 30. * k,
            if self.drag_over {
                "Release to open"
            } else {
                "Drop a video here"
            },
            bold(38.),
            WHITE,
        );
        mid(
            &p,
            x,
            y + 76. * k,
            "MP4, MOV, MKV, WebM and more",
            font(16.),
            SOFT,
        );
        if primary(
            ui,
            t,
            center(x, y + 143. * k, 226., 54.),
            "Open video",
            Icon::Open,
            "Ctrl O",
        ) {
            self.browse()
        }
        let bar = center(x, r.bottom() - 59., 616., 56.);
        self.surface(&p, bar, 27., 1.);
        let mut left = bar.left() + 25.;
        for (i, (keys, desc, w)) in [
            (&["Space"][..], "Play / pause", 172.),
            (&[",", "."], "Frame step", 166.),
            (&["C"], "Start / end", 136.),
            (&["E"], "Export", 100.),
        ]
        .into_iter()
        .enumerate()
        {
            let mut l = left;
            for key in keys {
                l += keycap(&p, l, bar.center().y, key) + 5.;
            }
            text(&p, l + 4., bar.center().y, desc, 13.5, SOFT);
            left += w;
            if i < 3 {
                rule(
                    &p,
                    pos2(left - 15., bar.center().y - 9.),
                    pos2(left - 15., bar.center().y + 9.),
                );
            }
        }
    }
    fn toast(&mut self, ui: &mut Ui, r: Rect) {
        if self.error.is_none() && self.receipt.is_none() {
            return;
        }
        let p = ui.painter().clone();
        let t = self.skin();
        let b = center(r.center().x, 108., 560., 76.);
        self.surface(&p, b, 20., 1.);
        let l = b.left() + 21.;
        if let Some(e) = &self.error {
            title(&p, l, b.top() + 24., "Couldn’t finish", 15.);
            fit(&p, rect(l, b.top() + 32., 475., 30.), e, 13., SOFT, false);
            ui.interact(b, Id::unique("details"), Sense::hover())
                .on_hover_text(e);
        } else if let Some(s) = &self.receipt {
            title(
                &p,
                l,
                b.top() + 24.,
                format!(
                    "Saved  ·  {:.2} MB  ·  {}  ·  {:.2} s",
                    s.bytes as f64 / 1e6,
                    s.method,
                    s.seconds
                ),
                14.,
            );
            fit(
                &p,
                rect(l, b.top() + 32., 365., 30.),
                &s.path.file_name().unwrap_or_default().to_string_lossy(),
                13.,
                SOFT,
                false,
            );
            ui.interact(
                rect(l, b.top() + 32., 365., 30.),
                Id::unique("saved-file"),
                Sense::hover(),
            )
            .on_hover_text(s.path.display().to_string());
            if button(
                ui,
                t,
                center(b.right() - 112., b.center().y, 108., 38.),
                "Show file",
                Kind::Secondary,
            ) {
                let _ = std::process::Command::new("explorer.exe")
                    .arg("/select,")
                    .arg(&s.path)
                    .spawn();
            }
        }
        if icon_button(
            ui,
            t,
            center(b.right() - 29., b.center().y, 34., 34.),
            Icon::X,
            "Dismiss",
        ) {
            self.error = None;
            self.receipt = None;
        }
    }
}
impl eframe::App for Studio {
    #[cfg(feature = "qa")]
    fn raw_input_hook(&mut self, ctx: &Context, input: &mut RawInput) {
        interaction::drive(self, ctx, input);
    }
    fn ui(&mut self, ui: &mut Ui, frame: &mut eframe::Frame) {
        let ctx = ui.ctx().clone();
        shell::pointer::update(&ctx);
        #[cfg(feature = "portable")]
        self.updates
            .poll(&ctx, self.export.is_none() && !self.pending(), || {
                Ok(serde_json::to_string(
                    &self
                        .session
                        .as_ref()
                        .map(|s| updates::Draft::from_session(s, self.muted)),
                )?)
            });
        #[cfg(feature = "portable")]
        let updating = self.updates.modal();
        #[cfg(not(feature = "portable"))]
        let updating = false;
        #[cfg(feature = "portable")]
        if updating
            && self.updates.view.phase.busy()
            && self.updates.view.phase != crate::updater::Phase::Restarting
            && ctx.input(|i| i.viewport().close_requested())
        {
            ctx.send_viewport_cmd(ViewportCommand::CancelClose);
        }
        if ctx.input(|i| i.viewport().close_requested())
            && let Some(task) = &self.export
        {
            ctx.send_viewport_cmd(ViewportCommand::CancelClose);
            self.closing = true;
            task.cancel();
        }
        let was_pending = self.pending();
        self.advance_load(&ctx, frame, ui.max_rect());
        self.poll(&ctx);
        self.drag_over =
            ctx.input(|i| !i.raw.hovered_files.is_empty()) && self.panel.is_none() && !updating;
        if !updating
            && self.panel.is_none()
            && let Some(path) =
                ctx.input(|i| i.raw.dropped_files.first().map(|f| f.path().to_path_buf()))
        {
            self.open(path);
        }
        if !self.pending() {
            if !updating && !was_pending && self.requested.is_none() {
                self.keyboard(&ctx);
            }
            if let Some(file) = self.requested.take() {
                self.error = None;
                self.receipt = None;
                self.panel = None;
                if let Err(err) = self.begin_load(&ctx, file) {
                    self.error = Some(err);
                }
            }
        }
        // Keep the visible drop screen moving even beside another active window.
        // A slower cadence in the background preserves the same elapsed-time sweep.
        if self.session.is_none()
            && self.panel.is_none()
            && self.skin().motion
            && ctx.input(|i| i.viewport().minimized != Some(true))
        {
            let now = Instant::now();
            if let Some(prev) = self.ray_frame.replace(now) {
                self.ray_time += now.duration_since(prev).as_secs_f64().min(0.12);
            }
            let interval = if ctx.input(|i| i.focused) { 24 } else { 45 };
            ctx.request_repaint_after(std::time::Duration::from_millis(interval));
        } else {
            self.ray_frame = None;
        }
        shell::set_caption_state(
            self.fullscreen || self.panel.is_some() || updating,
            ctx.zoom_factor(),
        );
        CentralPanel::no_frame().show(ui, |ui| {
            let r = ui.max_rect();
            if updating || self.panel.is_some() {
                ui.disable();
            }
            if !self.fullscreen {
                self.glass.paint(
                    ui.painter(),
                    r,
                    [
                        shell::corner_radius(&ctx),
                        if self.session.is_none() { -1. } else { -0.20 },
                        1.,
                        0.,
                    ],
                    0.,
                    self.ray_time as f32,
                );
                self.header(ui, r);
            } else {
                ui.painter().rect_filled(r, 0., Color32::BLACK);
            }
            if self.pending() {
                ui.disable();
                ui.set_opacity(1.);
            }
            if self.session.is_some() {
                self.editor(ui, frame, r);
            } else {
                self.landing(ui, r);
            }
            self.draw_loading(ui, r);
            if self.drag_over {
                rim(ui.painter(), r.shrink(9.), 16., WHITE);
            }
            if self.panel.is_none() {
                self.toast(ui, r);
            }
        });
        #[cfg(feature = "portable")]
        if !self.ready && self.requested.is_none() && !self.pending() {
            self.ready = true;
            crate::updater::handoff::startup_ready();
        }
        if updating {
            #[cfg(feature = "portable")]
            self.update_dialog(&ctx);
        } else if self.panel.is_some() {
            self.dialog(&ctx);
        }
        if self.requested.is_some() && !self.pending() {
            ctx.request_repaint();
        }
        // A paused offscreen editor has no system input to advance capture.
        #[cfg(all(feature = "qa", not(feature = "portable")))]
        if std::env::var_os("SABER_STORE_QA").is_some() {
            ctx.request_repaint();
        }
        if self.saved != self.settings && !ctx.input(|i| i.pointer.any_down()) {
            self.saved = self.settings;
            if let Err(e) = self.settings.save() {
                self.error = Some(e.to_string());
            }
        }
    }
    fn clear_color(&self, _: &Visuals) -> [f32; 4] {
        [0.; 4]
    }
    fn on_exit(&mut self, gl: Option<&glow::Context>) {
        if let Some(standby) = &mut self.standby {
            standby.close(gl);
        }
        self.player.close(gl);
        if let Some(gl) = gl {
            self.glass.destroy(gl);
        }
    }
}
