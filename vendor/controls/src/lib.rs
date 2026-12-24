//! Shared egui controls. The host owns actions, fonts, backdrop and preferences.
mod finish;
use egui::*;
pub use finish::GlassFinish;

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum System {
    Modern,
    Glass,
    Minimal,
}
impl System {
    pub const ALL: [Self; 3] = [Self::Modern, Self::Glass, Self::Minimal];
    pub fn title(self) -> &'static str {
        match self {
            Self::Modern => "Modern",
            Self::Glass => "Liquid Glass",
            Self::Minimal => "Minimal",
        }
    }
    pub fn accent(self) -> Color32 {
        match self {
            Self::Modern => rgb(0xffbe68),
            Self::Glass => rgb(0x5cffc8),
            Self::Minimal => rgb(0xc2aaff),
        }
    }
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Variant {
    A,
    B,
    C,
}
impl Variant {
    pub const ALL: [Self; 3] = [Self::A, Self::B, Self::C];
    pub fn label(self, system: System) -> &'static str {
        (match system {
            System::Modern => ["Classic", "Compact", "Pill"],
            System::Glass => ["Luminous", "Tinted", "Clear lens"],
            System::Minimal => ["Flat", "Outline", "Soft fill"],
        })[self as usize]
    }
}
#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Kind {
    Primary,
    Secondary,
    Quiet,
}
#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Glyph {
    Eye,
    Copy,
    Lock,
    Heart,
    Check,
    Close,
    Gear,
    None,
}
#[derive(Clone, Copy, PartialEq, Eq, Default)]
pub enum Inspect {
    #[default]
    Live,
    Hover,
    Press,
    Focus,
    Disabled,
}
impl Inspect {
    pub const ALL: [Self; 5] = [
        Self::Live,
        Self::Hover,
        Self::Press,
        Self::Focus,
        Self::Disabled,
    ];
    pub fn name(self) -> &'static str {
        ["Live", "Hover", "Pressed", "Focus", "Disabled"][self as usize]
    }
}
pub const fn rgb(v: u32) -> Color32 {
    Color32::from_rgb((v >> 16) as u8, (v >> 8) as u8, v as u8)
}
pub fn mix(a: Color32, b: Color32, t: f32) -> Color32 {
    a.lerp_to_gamma(b, t.clamp(0., 1.))
}
pub fn tone(c: Color32, a: f32) -> Color32 {
    c.gamma_multiply(a.clamp(0., 1.))
}
pub const TEXT: Color32 = rgb(0xf5f4f3);
pub const MUTED: Color32 = rgb(0xb4b5c1);
#[derive(Clone, Copy)]
pub struct Theme {
    pub system: System,
    pub variant: Variant,
    pub accent: Color32,
    pub motion: bool,
    pub glass_finish: GlassFinish,
}
impl Theme {
    pub fn new(system: System, variant: Variant) -> Self {
        Self {
            system,
            variant,
            accent: system.accent(),
            motion: true,
            glass_finish: GlassFinish::default(),
        }
    }
    pub fn font(self, pt: f32) -> FontId {
        FontId::new(
            pt,
            FontFamily::Name(
                if self.system == System::Modern {
                    "Strong"
                } else {
                    "UI Strong"
                }
                .into(),
            ),
        )
    }
    pub fn ink(self) -> Color32 {
        mix(TEXT, self.accent, 0.42)
    }
    pub fn animation(self, ui: &Ui, id: Id, on: bool, enter: f32, leave: f32) -> f32 {
        let v = ui.ctx().animate_bool_with_time(
            id,
            on,
            if !self.motion {
                0.
            } else if on {
                enter
            } else {
                leave
            },
        );
        if !self.motion {
            return u8::from(on) as f32;
        }
        v * v * (3. - 2. * v)
    }
    #[allow(clippy::too_many_arguments)]
    pub fn hit(
        self,
        ui: &Ui,
        rect: Rect,
        id: Id,
        name: &str,
        enabled: bool,
        selected: Option<bool>,
        inspect: Inspect,
    ) -> Interaction {
        let enabled = enabled && ui.is_enabled() && inspect != Inspect::Disabled;
        let mut response = ui.interact(
            rect,
            id,
            if enabled {
                Sense::click()
            } else {
                Sense::hover()
            },
        );
        response.widget_info(|| match selected {
            Some(on) => WidgetInfo::selected(Role::Button, enabled, on, name),
            None => WidgetInfo::labeled(Role::Button, enabled, name),
        });
        if enabled {
            response = response.on_hover_cursor(CursorIcon::PointingHand)
        }
        let focus = enabled && (response.has_focus() || inspect == Inspect::Focus);
        let hover =
            enabled && (response.hovered() || matches!(inspect, Inspect::Hover | Inspect::Press));
        let down = enabled
            && (response.is_pointer_button_down_on()
                || inspect == Inspect::Press
                || response.has_focus()
                    && ui.input(|i| i.key_down(Key::Space) || i.key_down(Key::Enter)));
        Interaction {
            clicked: enabled && response.clicked(),
            response,
            hover: self.animation(ui, id.with("hover"), hover, 0.105, 0.190),
            press: self.animation(ui, id.with("press"), down, 0.055, 0.145),
            focus: self.animation(ui, id.with("focus"), focus, 0.120, 0.120),
            disabled: self.animation(ui, id.with("disabled"), !enabled, 0.18, 0.18),
        }
    }
}

pub struct Interaction {
    pub response: Response,
    pub clicked: bool,
    pub hover: f32,
    pub press: f32,
    pub focus: f32,
    pub disabled: f32,
}

#[derive(Clone, Copy)]
pub struct Action<'a> {
    pub label: &'a str,
    pub kind: Kind,
    pub icon: Glyph,
    pub icon_only: bool,
    pub selected: Option<bool>,
    pub enabled: bool,
    pub inspect: Inspect,
}
impl<'a> Action<'a> {
    pub fn new(label: &'a str, kind: Kind, icon: Glyph) -> Self {
        Self {
            label,
            kind,
            icon,
            icon_only: false,
            selected: None,
            enabled: true,
            inspect: Inspect::Live,
        }
    }
    pub fn icon(label: &'a str, icon: Glyph) -> Self {
        Self {
            icon_only: true,
            ..Self::new(label, Kind::Quiet, icon)
        }
    }
    pub fn show(self, ui: &Ui, r: Rect, id: Id, theme: Theme) -> Interaction {
        let h = theme.hit(
            ui,
            r,
            id,
            self.label,
            self.enabled,
            self.selected,
            self.inspect,
        );
        let selected = theme.animation(
            ui,
            id.with("chosen"),
            self.selected == Some(true),
            0.18,
            0.18,
        );
        let p = ui.painter();
        let mut face = material(theme, self.kind, h.hover, h.press);
        let b = r.shrink(1.2 * h.press);
        let rad = if self.icon_only {
            b.height() * 0.5
        } else {
            face.radius.min(b.height() * 0.5)
        };
        let fade = h.disabled;
        let a = theme.accent;
        if self.kind == Kind::Quiet {
            face.ink = mix(face.ink, a, selected);
            face.fill = mix(face.fill, tone(a, 0.11), selected);
        } else {
            face.fill = mix(face.fill, rgb(0x202127), fade);
            face.edge = mix(face.edge, rgb(0x303139), fade);
        }
        let glow = face.glow * (1. - fade);
        if glow > 0.001 {
            // Blur follows the actual rounded face, with room for its whole falloff.
            for (width, amount) in [(26., 0.68), (9., 0.32)] {
                p.add(
                    epaint::RectShape::filled(b, rad, tone(a, glow * amount))
                        .with_blur_width(width)
                        .with_round_to_pixels(false),
                );
            }
        }
        let stroke = Stroke::new(
            if theme.system == System::Glass && self.kind == Kind::Primary {
                1.35
            } else {
                1.
            },
            face.edge,
        );
        p.add(
            epaint::RectShape::new(b, rad, face.fill, stroke, StrokeKind::Inside)
                .with_round_to_pixels(false),
        );
        if face.light > 0. && fade < 1. {
            // Stay within the straight part of the face, never clip a glow to a square.
            let x = (b.width() * 0.5 - rad - 2.).max(0.);
            let top = b.center_top() + vec2(0., 1.);
            let mut light = Mesh::default();
            for i in 0..=28u32 {
                let t = i as f32 / 28.;
                let mid = top + vec2((2. * t - 1.) * x, 0.);
                let intensity = (std::f32::consts::PI * t).sin().powi(2) * face.light * (1. - fade);
                light.colored_vertex(mid - vec2(0., 0.95), Color32::TRANSPARENT);
                light.colored_vertex(mid, tone(Color32::WHITE, intensity));
                light.colored_vertex(mid + vec2(0., 1.15), Color32::TRANSPARENT);
                if i > 0 {
                    for j in [3 * i, 3 * i + 1] {
                        light.add_triangle(j - 3, j, j + 1);
                        light.add_triangle(j - 3, j + 1, j - 2);
                    }
                }
            }
            p.add(Shape::mesh(light));
        }
        if h.focus > 0.001 {
            p.rect_stroke(
                r.expand(3.),
                rad + 3.,
                (1.5, tone(a, h.focus)),
                StrokeKind::Inside,
            );
        }
        let ink = mix(face.ink, rgb(0x90929f), fade);
        let (tw, sz) = if self.icon_only {
            (0., 19.)
        } else if self.icon == Glyph::None {
            (0., 0.)
        } else {
            (26., 18.)
        };
        let text = if self.icon_only { "" } else { self.label };
        let font = theme.font(face.font);
        let mut job = egui::text::LayoutJob::simple_singleline(text.to_string(), font, ink);
        job.wrap.max_width = (r.width() - tw - 14.).max(1.);
        job.wrap.max_rows = 1;
        job.wrap.break_anywhere = true;
        let galley = p.layout_job(job);
        let start = r.center() - vec2((galley.size().x + tw) * 0.5, 0.);
        if self.icon != Glyph::None {
            glyph(
                p,
                if self.icon_only {
                    r.center()
                } else {
                    start + vec2(sz / 2., 0.)
                },
                self.icon,
                sz + (h.hover - h.press) * 0.8,
                ink,
                selected,
            );
        }
        if !text.is_empty() {
            let at = start + vec2(tw, -galley.size().y * 0.5);
            let scale = p.pixels_per_point();
            p.galley(
                pos2(
                    (at.x * scale).round() / scale,
                    (at.y * scale).round() / scale,
                ),
                galley,
                ink,
            );
        }
        h
    }
}

struct Face {
    fill: Color32,
    edge: Color32,
    ink: Color32,
    radius: f32,
    font: f32,
    glow: f32,
    light: f32,
}
fn material(t: Theme, kind: Kind, k: f32, d: f32) -> Face {
    let a = t.accent;
    let mode = t.variant as usize;
    let clear = Color32::TRANSPARENT;
    let white = Color32::WHITE;
    let deep = mix(rgb(0x080b0f), a, 0.055);
    let dim = mix(TEXT, a, 0.28);
    if kind == Kind::Quiet {
        return Face {
            fill: tone(white, 0.075 * k + 0.055 * d),
            edge: clear,
            ink: mix(MUTED, TEXT, k),
            radius: 9.,
            font: 14.,
            glow: 0.,
            light: 0.,
        };
    }
    let primary = kind == Kind::Primary;
    let (radius, font) = match t.system {
        System::Modern => (
            [13., 10., 99.][mode],
            if primary && mode != 1 { 16. } else { 15. },
        ),
        System::Glass => ([12., 14., 99.][mode], 14.5),
        System::Minimal => ([9., 9., 11.][mode], 15.),
    };
    let mut face = Face {
        radius,
        font,
        fill: clear,
        edge: clear,
        ink: TEXT,
        glow: 0.,
        light: 0.,
    };
    match (t.system, primary, t.variant) {
        (System::Modern, true, _) | (System::Minimal, true, Variant::A) => {
            let base = if a == rgb(0xffbe68) { rgb(0xffbb63) } else { a };
            face.fill = mix(mix(base, white, k * 0.24), deep, d * 0.15);
            face.ink = deep;
            if t.system == System::Modern && mode != 1 {
                face.edge = mix(a, white, 0.4);
                face.light = 0.36;
                face.glow = (0.20 + k * 0.23) * (1. - d * 0.55);
            }
        }
        (System::Glass, true, _) => {
            let strength = [0.025, 0.24, 0.12][mode] + k * 0.105;
            face.fill = tone(
                mix(rgb(0x070e11), a, strength),
                [0.53, 0.48, 0.34][mode] + t.glass_finish.fraction() * 0.29 + d * 0.12,
            );
            face.edge = mix(a, white, k * 0.5).gamma_multiply([1., 0.64, 0.72][mode]);
            face.ink = t.ink();
            face.glow = [0.24, 0.11, 0.12][mode] * (1. + k * 1.55) * (1. - d * 0.55);
            face.light = [0., 0.27, 0.5][mode];
        }
        (System::Minimal, true, _) => {
            face.fill = mix(
                rgb(0x15151e),
                a,
                if mode == 1 { 0.02 } else { 0.17 } + k * 0.09 - d * 0.02,
            );
            face.edge = tone(a, if mode == 1 { 0.93 } else { 0.18 });
            face.ink = dim;
        }
        (System::Glass, false, _) => {
            face.fill = tone(
                mix(mix(rgb(0x171e22), a, 0.046 + k * 0.11), deep, 0.35 * d),
                0.38 + 0.40 * t.glass_finish.fraction(),
            );
            face.edge = mix(mix(rgb(0x303942), a, 0.08), a, 0.51 * k);
            face.light = 0.24 + 0.27 * k;
        }
        (_, false, _) => {
            face.fill = mix(mix(rgb(0x1a1b21), rgb(0x2a2c32), k), rgb(0x111218), d);
            face.edge = mix(rgb(0x35363f), a, 0.39 * k);
            face.ink = mix(rgb(0xd8d8e0), TEXT, k);
            if t.system == System::Minimal && mode != 0 {
                face.fill = tone(white, 0.07 * k);
                face.edge = clear;
            }
        }
    }
    face
}

pub fn glyph(p: &Painter, c: Pos2, icon: Glyph, size: f32, ink: Color32, selected: f32) {
    let pos = |x: f32, y: f32| c + vec2(x - 12., y - 12.) * (size / 24.);
    let pen = Stroke::new(1.65, ink);
    let path = |pts: &[(f32, f32)]| {
        p.add(Shape::line(
            pts.iter().map(|&(x, y)| pos(x, y)).collect(),
            pen,
        ));
    };
    match icon {
        Glyph::Eye => {
            let points = (0..40)
                .map(|i| {
                    let t = i as f32 * std::f32::consts::TAU / 40.;
                    pos(
                        12. + 10.8 * t.cos(),
                        12. + 7.6 * t.sin() * t.sin().abs().powf(0.58),
                    )
                })
                .collect();
            p.add(Shape::closed_line(points, pen));
            p.circle_stroke(c, size * 0.145, pen);
        }
        Glyph::Copy => {
            p.rect_stroke(
                Rect::from_two_pos(pos(8., 8.), pos(21.5, 21.5)),
                2,
                pen,
                StrokeKind::Middle,
            );
            path(&[
                (5., 16.),
                (3., 16.),
                (2., 15.),
                (2., 4.),
                (3., 2.5),
                (15., 2.5),
                (16., 3.5),
                (16., 5.),
            ]);
        }
        Glyph::Lock => {
            p.rect_stroke(
                Rect::from_two_pos(pos(4., 10.), pos(20., 21.)),
                2,
                pen,
                StrokeKind::Middle,
            );
            let mut pts = vec![pos(7., 10.)];
            for i in 0..=16 {
                let t = std::f32::consts::PI * i as f32 / 16.;
                pts.push(pos(12. - 5. * t.cos(), 7. - 5. * t.sin()));
            }
            pts.push(pos(17., 10.));
            p.add(Shape::line(pts, pen));
        }
        Glyph::Heart => {
            // Rounded lobes meet at a shallow notch. Avoid the very tight miters of a
            // parametric cusp, which project outside the original outline.
            let outline = [
                (12., 6.),
                (10., 4.35),
                (8., 3.85),
                (6., 4.1),
                (4.25, 5.05),
                (3., 6.45),
                (2.35, 8.35),
                (2.5, 10.6),
                (3.55, 12.8),
                (5.7, 15.25),
                (9.2, 18.35),
                (12., 20.7),
            ];
            let mut points: Vec<_> = outline.iter().map(|&(x, y)| pos(x, y)).collect();
            points.extend(
                outline[1..outline.len() - 1]
                    .iter()
                    .rev()
                    .map(|&(x, y)| pos(24. - x, y)),
            );
            if selected > 0. {
                let mut fill = Mesh::default();
                fill.colored_vertex(c, tone(ink, selected));
                for (i, &at) in points.iter().enumerate() {
                    fill.colored_vertex(at, tone(ink, selected));
                    fill.add_triangle(0, i as u32 + 1, ((i + 1) % points.len()) as u32 + 1);
                }
                p.add(Shape::mesh(fill));
            }
            p.add(Shape::closed_line(points, pen));
        }
        Glyph::Close => {
            path(&[(5., 5.), (19., 19.)]);
            path(&[(5., 19.), (19., 5.)]);
        }
        Glyph::Check => path(&[(3., 12.), (9., 18.), (21., 5.)]),
        Glyph::Gear => {
            let mut outline = Vec::new();
            for tooth in 0..8 {
                for (offset, rad) in [
                    (-0.29, 7.1),
                    (-0.20, 7.6),
                    (-0.15, 9.4),
                    (0.15, 9.4),
                    (0.20, 7.6),
                    (0.29, 7.1),
                ] {
                    outline.push(
                        c + Vec2::angled(tooth as f32 * std::f32::consts::FRAC_PI_4 + offset) * rad,
                    );
                }
            }
            let stroke = Stroke::new(1.55, ink);
            p.add(Shape::closed_line(outline, stroke));
            p.circle_stroke(c, 3.1, stroke);
        }
        Glyph::None => {}
    }
}
