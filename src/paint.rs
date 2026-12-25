use eframe::egui::*;
pub fn fonts(ctx: &Context) {
    let mut f = FontDefinitions::default();
    for (key, bytes) in [
        ("DM", include_bytes!("../assets/sans.ttf").as_slice()),
        ("Strong", include_bytes!("../assets/strong.ttf").as_slice()),
    ] {
        f.font_data
            .insert(key.into(), FontData::from_static(bytes).into());
        let mut base = f.families[&FontFamily::Proportional].clone();
        base.insert(0, key.into());
        f.families.insert(FontFamily::Name(key.into()), base);
    }
    for (key, path, alt) in [
        ("UI", "segoeui.ttf", "DM"),
        ("UI Strong", "seguisb.ttf", "Strong"),
    ] {
        let mut base = f.families[&FontFamily::Name(alt.into())].clone();
        if let Ok(bytes) = std::fs::read(
            std::path::PathBuf::from(std::env::var_os("WINDIR").unwrap_or("C:\\Windows".into()))
                .join("Fonts")
                .join(path),
        ) {
            f.font_data
                .insert(key.into(), FontData::from_owned(bytes).into());
            base.insert(0, key.into());
        }
        f.families.insert(FontFamily::Name(key.into()), base);
    }
    f.families.insert(
        FontFamily::Proportional,
        f.families[&FontFamily::Name("DM".into())].clone(),
    );
    ctx.set_fonts(f);
    ctx.set_theme(eframe::egui::Theme::Dark);
    ctx.options_mut(|o| o.zoom_with_keyboard = false);
}
pub fn windows_motion() -> bool {
    use windows_sys::Win32::UI::WindowsAndMessaging::{
        SPI_GETCLIENTAREAANIMATION, SystemParametersInfoW,
    };
    let mut enabled = 1i32;
    // SAFETY: SPI_GETCLIENTAREAANIMATION writes one BOOL into the supplied slot.
    unsafe {
        SystemParametersInfoW(SPI_GETCLIENTAREAANIMATION, 0, (&raw mut enabled).cast(), 0);
    }
    enabled != 0
}
pub fn rect(x: f32, y: f32, w: f32, h: f32) -> Rect {
    Rect::from_min_size(pos2(x, y), vec2(w, h))
}
pub fn label(p: &Painter, at: Pos2, align: Align2, s: impl ToString, f: FontId, c: Color32) {
    let scale = p.pixels_per_point();
    p.text(
        pos2(
            (at.x * scale).round() / scale,
            (at.y * scale).round() / scale,
        ),
        align,
        s,
        f,
        c,
    );
}

pub use desktop_buttons::{
    Action, GlassFinish, Glyph, Inspect, Kind, System, Theme as Skin, Variant, mix, rgb, tone,
};
pub const WHITE: Color32 = rgb(0xf7f9ff);
pub const SOFT: Color32 = rgb(0xabb2bf);
pub const DIM: Color32 = rgb(0x929aa9);
pub const LINE: Color32 = Color32::from_rgba_premultiplied(26, 26, 26, 26);
pub fn font(n: f32) -> FontId {
    FontId::new(n, FontFamily::Name("DM".into()))
}
pub fn bold(n: f32) -> FontId {
    FontId::new(n, FontFamily::Name("Strong".into()))
}
pub fn center(x: f32, y: f32, w: f32, h: f32) -> Rect {
    Rect::from_center_size(pos2(x, y), vec2(w, h))
}
pub fn text(p: &Painter, x: f32, y: f32, s: impl ToString, size: f32, c: Color32) {
    label(p, pos2(x, y), Align2::LEFT_CENTER, s, font(size), c)
}
pub fn title(p: &Painter, x: f32, y: f32, s: impl ToString, size: f32) {
    label(p, pos2(x, y), Align2::LEFT_CENTER, s, bold(size), WHITE)
}
pub fn mid(p: &Painter, x: f32, y: f32, s: impl ToString, f: FontId, c: Color32) {
    label(p, pos2(x, y), Align2::CENTER_CENTER, s, f, c)
}
pub fn fit(p: &Painter, r: Rect, s: &str, sz: f32, c: Color32, centered: bool) {
    let mut job = eframe::egui::text::LayoutJob::simple_singleline(s.into(), font(sz), c);
    job.wrap.max_width = r.width().max(5.);
    job.wrap.max_rows = 1;
    job.wrap.break_anywhere = true;
    let g = p.layout_job(job);
    let x = if centered {
        r.center().x - g.size().x * 0.5
    } else {
        r.left()
    };
    p.galley(pos2(x, r.center().y - g.size().y * 0.5), g, c);
}
pub fn rim(p: &Painter, r: Rect, rad: f32, color: Color32) {
    p.rect_stroke(r, rad, (1., color), StrokeKind::Inside);
}
pub fn rule(p: &Painter, a: Pos2, b: Pos2) {
    p.line_segment([a, b], (1., LINE));
}
#[derive(Clone, Copy, PartialEq)]
pub enum Icon {
    Logo,
    Keys,
    Min,
    Max,
    Restore,
    X,
    Open,
    Prev,
    Next,
    Start,
    End,
    Play,
    Pause,
    Mute,
    Sound,
    Fullscreen,
    Preview,
    Reset,
    #[cfg(feature = "portable")]
    Download,
    Export,
    Folder,
    Layers,
    More,
}
pub fn symbol(p: &Painter, c: Pos2, icon: Icon, size: f32, ink: Color32) {
    use Icon::*;
    let mirror = if matches!(icon, Next | End) { -1. } else { 1. };
    let at = |x: f32, y: f32| c + vec2(x * mirror, y) * size / 24.;
    let pen = Stroke::new(
        if matches!(icon, Min | Max | X | Restore) {
            1.15
        } else {
            1.65
        },
        ink,
    );
    let line = |v: &[(f32, f32)]| {
        p.add(Shape::line(v.iter().map(|&(x, y)| at(x, y)).collect(), pen));
    };
    let solid = |v: &[(f32, f32)]| {
        p.add(Shape::convex_polygon(
            v.iter().map(|&(x, y)| at(x, y)).collect(),
            ink,
            Stroke::NONE,
        ));
    };
    let outline = |x, y, w, h| {
        p.rect_stroke(
            Rect::from_two_pos(at(x, y), at(w, h)),
            2.,
            pen,
            StrokeKind::Middle,
        );
    };
    match icon {
        More => {
            for x in [-7., 0., 7.] {
                p.circle_filled(at(x, 0.), 1.55, ink);
            }
        }
        Layers => {
            line(&[(-10., -5.), (0., -10.), (10., -5.), (0., 0.), (-10., -5.)]);
            for y in [0., 5.] {
                line(&[(-10., y), (0., y + 5.), (10., y)]);
            }
        }
        Logo => {
            solid(&[(-9., -11.), (-0.3, -6.), (-5.7, 9.1), (-9., 11.)]);
            solid(&[(1.7, -4.9), (11., 0.), (-3.3, 7.7)]);
        }
        Keys => {
            outline(-10., -7., 10., 7.);
            for i in -2..=2 {
                for j in [-3.5, 0.] {
                    p.circle_filled(at(i as f32 * 3.45, j), 0.84, ink);
                }
            }
            line(&[(-4., 3.5), (4., 3.5)]);
        }
        Min => line(&[(-7., 0.), (7., 0.)]),
        Max => outline(-6.5, -6.5, 6.5, 6.5),
        Restore => {
            outline(-7., -3., 3., 7.);
            line(&[(-3., -4.), (-3., -7.), (7., -7.), (7., 3.), (4., 3.)]);
        }
        X => {
            line(&[(-7., -7.), (7., 7.)]);
            line(&[(-7., 7.), (7., -7.)]);
        }
        Folder | Open => {
            line(&[
                (-10., 6.),
                (-10., -7.),
                (-4., -7.),
                (-1., -4.),
                (8., -4.),
                (8., -1.),
            ]);
            line(&[(-10., 7.), (-7., -1.), (11., -1.), (8., 7.), (-10., 7.)]);
        }
        Prev | Next => {
            line(&[(-7., -7.), (-7., 7.)]);
            line(&[(6., -7.), (-3., 0.), (6., 7.), (6., -7.)]);
        }
        Start | End => {
            line(&[(-2., -9.), (-7., -9.), (-7., 9.), (-2., 9.)]);
            line(&[(-2., 0.), (9., 0.)]);
            line(&[(3., -5.), (-2., 0.), (3., 5.)]);
        }
        Play => solid(&[(-5., -8.), (9., 0.), (-5., 8.)]),
        Pause => {
            for x in [-6., 2.] {
                p.rect_filled(Rect::from_two_pos(at(x, -7.5), at(x + 4., 7.5)), 1., ink);
            }
        }
        Sound | Mute => {
            line(&[
                (-10., -3.),
                (-6., -3.),
                (-1., -7.),
                (-1., 7.),
                (-6., 3.),
                (-10., 3.),
                (-10., -3.),
            ]);
            if icon == Sound {
                line(&[(3., -3.5), (4.5, -1.), (4.5, 1.), (3., 3.5)]);
                line(&[(6., -7.), (8., -4.), (9., 0.), (8., 4.), (6., 7.)]);
            } else {
                line(&[(3., -3.), (9., 3.)]);
                line(&[(3., 3.), (9., -3.)]);
            }
        }
        Fullscreen => {
            for i in [-1., 1.] {
                for j in [-1., 1.] {
                    line(&[(i * 3., j * 8.), (i * 9., j * 8.), (i * 9., j * 2.)]);
                }
            }
        }
        Reset => {
            line(&[(-8., -8.), (-8., -2.), (-2., -2.)]);
            p.add(Shape::line(
                (0..32)
                    .map(|i| c + Vec2::angled(-2.83 + 5.45 * i as f32 / 31.) * size / 3.)
                    .collect(),
                pen,
            ));
        }
        Preview => {
            line(&[(-6., -8.), (-9., -8.), (-9., 8.), (-6., 8.)]);
            line(&[(6., -8.), (9., -8.), (9., 8.), (6., 8.)]);
            solid(&[(-3., -5.), (5., 0.), (-3., 5.)]);
        }
        #[cfg(feature = "portable")]
        Download => {
            line(&[(-8., 8.), (8., 8.)]);
            line(&[(0., -9.), (0., 3.)]);
            line(&[(-5., -2.), (0., 3.), (5., -2.)]);
        }
        Export => {
            line(&[(-9., 2.), (-9., 8.), (9., 8.), (9., 2.)]);
            line(&[(0., 3.), (0., -10.)]);
            line(&[(-5., -5.), (0., -10.), (5., -5.)]);
        }
    }
}
pub fn icon_button(ui: &mut Ui, t: Skin, r: Rect, icon: Icon, name: &str) -> bool {
    let id = ui.scope_id().with(name);
    let h = t.hit(ui, r, id, name, true, None, Inspect::Live);
    let p = ui.painter();
    let caption = matches!(icon, Icon::Min | Icon::Max | Icon::Restore | Icon::X);
    let (hot, down) = if matches!(icon, Icon::Max | Icon::Restore) {
        crate::shell::maximize_feedback()
    } else {
        (false, false)
    };
    let glow = h
        .hover
        .max(t.animation(ui, id.with("snap"), hot, 0.11, 0.16));
    let press = h.press.max(f32::from(down));
    let bg = if icon == Icon::X {
        tone(rgb(0xe63b43), glow)
    } else {
        tone(WHITE, 0.1 * glow + 0.06 * press)
    };
    p.rect_filled(r.shrink(1.5), if caption { 10. } else { 22. }, bg);
    if h.focus > 0. {
        rim(p, r, 20., tone(WHITE, h.focus));
    }
    let size = if caption {
        17.
    } else if icon == Icon::Keys {
        23.
    } else {
        20.
    };
    symbol(
        p,
        r.center(),
        icon,
        size - 1.4 * press,
        mix(SOFT, WHITE, glow),
    );
    if !caption {
        h.response.on_hover_text(name);
    }
    h.clicked
}
pub fn keycap(p: &Painter, x: f32, y: f32, s: &str) -> f32 {
    let w = (s.len() as f32 * 7.5 + 14.).max(24.);
    let r = center(x + w / 2., y, w, 23.);
    p.rect_filled(r, 6., Color32::from_white_alpha(13));
    rim(p, r, 6., Color32::from_white_alpha(46));
    mid(p, r.center().x, y - 0.5, s, bold(12.), WHITE);
    w
}
pub fn button(ui: &mut Ui, t: Skin, r: Rect, text: &str, kind: Kind) -> bool {
    Action::new(text, kind, Glyph::None)
        .show(ui, r, ui.scope_id().with(text), t)
        .clicked
}
pub fn primary(ui: &mut Ui, mut t: Skin, r: Rect, name: &str, icon: Icon, key: &str) -> bool {
    t.variant = Variant::C;
    let id = ui.scope_id().with(name);
    let h = Action::new(name, Kind::Primary, Glyph::None);
    let mut a = h;
    a.icon_only = true;
    let h = a.show(ui, r, id, t);
    let p = ui.painter();
    let center = r.center();
    let title = bold(15.5);
    let tw = p.layout_no_wrap(name.into(), title.clone(), WHITE).size().x;
    let kw = if key.is_empty() {
        0.
    } else {
        28. + (key.len() as f32 * 7.5).max(10.)
    };
    let x = center.x - (tw + kw + 28.) / 2.;
    symbol(p, pos2(x + 10., center.y), icon, 20., WHITE);
    label(
        p,
        pos2(x + 28., center.y),
        Align2::LEFT_CENTER,
        name,
        title,
        WHITE,
    );
    if !key.is_empty() {
        keycap(p, x + tw + 42., center.y, key);
    }
    h.clicked
}
pub fn switch(ui: &mut Ui, t: Skin, r: Rect, name: &str, value: &mut bool) {
    toggle(ui, t, r, name, value, false)
}
pub fn toggle(ui: &mut Ui, t: Skin, r: Rect, name: &str, value: &mut bool, detail: bool) {
    let id = ui.scope_id().with(name);
    let h = t.hit(ui, r, id, name, true, Some(*value), Inspect::Live);
    if h.clicked {
        *value = !*value
    }
    let on = t.animation(ui, id.with("on"), *value, 0.18, 0.18);
    let p = ui.painter();
    if detail {
        title(p, r.left() + 33., r.center().y - 11., name, 15.);
    } else {
        text(
            p,
            r.left(),
            r.center().y,
            name,
            14.,
            mix(SOFT, WHITE, h.hover.max(on)),
        );
    }
    let track = center(r.right() - 22., r.center().y, 42., 23.);
    p.rect_filled(track, 12., mix(rgb(0x343841), WHITE, on));
    rim(p, track, 12., tone(WHITE, 0.15 + h.hover * 0.5));
    if h.focus > 0. {
        rim(p, track.expand(4.), 16., tone(WHITE, h.focus));
    }
    p.circle_filled(
        track.center() + vec2(9.5 * (on * 2. - 1.), 0.),
        8.4 - h.press,
        mix(WHITE, rgb(0x1b1d22), on),
    );
}
pub fn segments<T: Copy + PartialEq>(
    ui: &mut Ui,
    t: Skin,
    r: Rect,
    group: &str,
    items: &[(T, &str)],
    value: &mut T,
) -> bool {
    let p = ui.painter().clone();
    let prev = *value;
    p.rect_filled(r, 14., Color32::from_black_alpha(85));
    rim(&p, r, 14., LINE);
    let w = (r.width() - 8.) / items.len() as f32;
    let cell = |i: f32| rect(r.left() + 4. + w * i, r.top() + 4., w, r.height() - 8.);
    let idx = items.iter().position(|i| i.0 == *value).unwrap_or(0) as f32;
    let id = ui.scope_id().with(group);
    let pos = if t.motion {
        ui.ctx().animate_value_with_time(id, idx, 0.19)
    } else {
        idx
    };
    let lens = cell(pos);
    p.add(
        epaint::RectShape::filled(lens, 11., Color32::from_white_alpha(36))
            .with_round_to_pixels(false),
    );
    rim(&p, lens, 11., Color32::from_white_alpha(78));
    for (i, &(option, name)) in items.iter().enumerate() {
        let r = cell(i as f32);
        let h = t.hit(
            ui,
            r,
            id.with(name),
            name,
            true,
            Some(option == *value),
            Inspect::Live,
        );
        p.rect_filled(r, 11., tone(WHITE, h.hover * 0.065 + h.press * 0.07));
        if h.focus > 0. {
            rim(&p, r, 11., tone(WHITE, h.focus))
        }
        mid(
            &p,
            r.center().x,
            r.center().y,
            name,
            bold(13.5),
            mix(SOFT, WHITE, h.hover.max(f32::from(*value == option))),
        );
        if h.clicked {
            *value = option
        }
    }
    prev != *value
}
