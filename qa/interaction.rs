//! Compiled only with --features qa. Runs offscreen with synthetic events,
//! leaving the system pointer and the user's settings alone.
use super::*;
use std::cell::Cell;
thread_local! {static STEP:Cell<u32>=const{Cell::new(0)};}
#[derive(Debug)]
struct Sample(PathBuf);
impl DroppedFile for Sample {
    fn path(&self) -> &Path {
        &self.0
    }
    fn bytes(&self) -> Result<Vec<u8>, String> {
        Err("The editor should stream from disk.".into())
    }
}
pub(super) fn drive(app: &mut Studio, ctx: &Context, input: &mut RawInput) {
    #[cfg(not(feature = "portable"))]
    if let Some(dir) = std::env::var_os("SABER_STORE_QA") {
        store_frames(app, ctx, input, dir.into());
        return;
    }
    if let Some(dir) = std::env::var_os("SABER_FROST_TEST") {
        frost_input(ctx, input, dir.into());
        return;
    }
    if std::env::var_os("SABER_SCALE_TEST").is_some() {
        scale_input(input);
        return;
    }
    if let Some(dir) = std::env::var_os("SABER_SWITCH_TEST") {
        for event in &input.events {
            if let Event::Key {
                key,
                pressed: true,
                repeat: false,
                ..
            } = event
            {
                let name = match key {
                    Key::A => "Aurora.mp4",
                    Key::B => "Sunset.mp4",
                    Key::D => "Bad.mp4",
                    _ => continue,
                };
                input
                    .dropped_files
                    .push(Arc::new(Sample(PathBuf::from(&dir).join(name))));
            }
        }
        input.focused = true;
        return;
    }
    if std::env::var_os("SABER_SCRUB_TEST").is_some() {
        scrub_input(input);
        return;
    }
    if std::env::var_os("SABER_GLASS_TEST").is_some() {
        glass_input(input);
        return;
    }
    let Ok(file) = std::env::var("SABER_SAMPLE") else {
        return;
    };
    input.events.clear();
    input.focused = true;
    let i = STEP.get();
    let mut next = i + 1;
    let button = |pos, pressed| Event::PointerButton {
        pos,
        button: PointerButton::Primary,
        pressed,
        modifiers: Modifiers::NONE,
    };
    let key = |key| Event::Key {
        key,
        physical_key: Some(key),
        pressed: true,
        repeat: false,
        modifiers: Modifiers::NONE,
    };
    let p = |x| pos2(x, 670.);
    if i == 3 {
        input.dropped_files.push(Arc::new(Sample(file.into())));
    }
    if i == 6 && app.session.is_none() && app.error.is_none() {
        next = 6;
    }
    if (matches!(i, 85 | 155) && app.panel.is_some()) || (i == 191 && app.export.is_some()) {
        ctx.request_repaint();
        return;
    }
    match i {
        10 | 18 | 23 | 28 => {
            let x = match i {
                10 => 54.,
                18 => 1126.,
                23 => 525.,
                _ => 305.,
            };
            input.events.push(Event::PointerMoved(p(x)));
        }
        11 | 19 | 24 | 29 => {
            let x = match i {
                11 => 54.,
                19 => 1126.,
                24 => 525.,
                _ => 305.,
            };
            input.events.push(button(p(x), true));
        }
        12..=15 => input
            .events
            .push(Event::PointerMoved(p(54. + 40. * (i - 11) as f32))),
        16 => input.events.push(button(p(305.), false)),
        20 => input.events.push(Event::PointerMoved(p(1000.))),
        21 => input.events.push(button(p(863.), false)),
        25 => input.events.push(button(p(525.), false)),
        30 => input.events.push(Event::PointerMoved(p(-100.))),
        31 => input.events.push(button(p(-200.), false)),
        34 => input.events.push(key(Key::R)),
        38 => input.events.push(key(Key::E)),
        60 => input.events.push(key(Key::Escape)),
        86 => app.show(ctx, Page::Settings),
        103 => input.events.push(Event::PointerMoved(pos2(683., 371.))),
        104 => input.events.push(button(pos2(683., 371.), true)),
        105 => input.events.push(Event::PointerMoved(pos2(755., 371.))),
        106 => input.events.push(button(pos2(1000., 371.), false)),
        109 => input.events.push(Event::PointerMoved(pos2(730., 371.))),
        110 => input.events.push(button(pos2(730., 371.), true)),
        111 => input.events.push(button(pos2(730., 371.), false)),
        115 => input.events.push(Event::PointerMoved(pos2(870., 348.))),
        116 => input.events.push(button(pos2(870., 348.), true)),
        117 => input.events.push(button(pos2(870., 348.), false)),
        121 => input.events.push(Event::Text("66".into())),
        122 => input.events.push(key(Key::Enter)),
        130 => input.events.push(key(Key::Escape)),
        158 => {
            let mut e = key(Key::E);
            if let Event::Key { modifiers, .. } = &mut e {
                *modifiers = Modifiers::COMMAND;
            }
            input.events.push(e);
        }
        _ => {}
    }
    // A tap includes key-up. Otherwise egui recognizes the next E as a repeat.
    if let Some(Event::Key { key, modifiers, .. }) = input.events.last().cloned() {
        input.events.push(Event::Key {
            key,
            physical_key: Some(key),
            modifiers,
            pressed: false,
            repeat: false,
        });
    }
    if matches!(
        i,
        8 | 17 | 22 | 26 | 32 | 36 | 58 | 85 | 103 | 106 | 108 | 113 | 120 | 128 | 155 | 191
    ) {
        use std::io::Write;
        let mut log = fs::OpenOptions::new()
            .create(true)
            .append(true)
            .open("interaction.log")
            .unwrap();
        let r = app
            .session
            .as_ref()
            .map(|s| (s.range.start, s.range.end, s.position, s.drag));
        writeln!(
            log,
            "step={i} range={r:?} dialog={} matte={} saved={} receipt={} err={:?}",
            app.panel.is_some(),
            app.settings.glass.percent(),
            Preferences::load().glass.percent(),
            app.receipt.is_some(),
            app.error
        )
        .unwrap();
    }
    if i >= 192 || app.error.is_some() {
        ctx.send_viewport_cmd(ViewportCommand::Close);
    }
    STEP.set(next);
    ctx.request_repaint_after(std::time::Duration::from_millis(20));
}

// Offscreen OpenGL windows can return a blank image to PrintWindow.
// Request the composited frame instead, including the player and GL callbacks.
fn frost_input(ctx: &Context, input: &mut RawInput, dir: PathBuf) {
    input.focused = true;
    let key = input.events.iter().find_map(|e| match e {
        Event::Key {
            key,
            pressed: true,
            repeat: false,
            ..
        } => Some(*key),
        _ => None,
    });
    let Some(key) = key else { return };
    let (pos, buttons): (_, &[bool]) = match key {
        Key::S => (pos2(1002., 32.), &[true, false]),
        Key::A => (pos2(627., 327.), &[true]),
        Key::B => (pos2(760.5, 327.), &[]),
        Key::D => (pos2(894., 327.), &[false]),
        Key::F8 => {
            save_frame(ctx, dir.join("frame.ppm"));
            return;
        }
        _ => return,
    };
    input.events = vec![Event::PointerMoved(pos)];
    for &pressed in buttons {
        input.events.push(Event::PointerButton {
            pos,
            pressed,
            button: PointerButton::Primary,
            modifiers: Modifiers::NONE,
        });
    }
}

// Send H to hover, L to leave or C for a same-frame tap. The test window
// stays offscreen so Windows cursor movement cannot interrupt the sequence.
fn glass_input(input: &mut RawInput) {
    thread_local! {static OVER:Cell<bool>=const{Cell::new(false)};}
    let mut tap = false;
    for event in &input.events {
        if let Event::Key {
            key,
            pressed: true,
            repeat: false,
            ..
        } = event
        {
            match key {
                Key::H => OVER.set(true),
                Key::L => OVER.set(false),
                Key::C => {
                    OVER.set(true);
                    tap = true;
                }
                _ => {}
            }
        }
    }
    input.focused = true;
    input.events.clear();
    let pos = if OVER.get() {
        pos2(590., 250.)
    } else {
        pos2(300., 250.)
    };
    input.events.push(Event::PointerMoved(pos));
    if tap {
        for pressed in [true, false] {
            input.events.push(Event::PointerButton {
                pos,
                button: PointerButton::Primary,
                pressed,
                modifiers: Modifiers::NONE,
            });
        }
    }
}

// The offscreen Win32 window cannot hold native pointer capture. Feed the
// same events as a real thumb drag, including coalesced release positions.
fn scale_input(input: &mut RawInput) {
    input.focused = true;
    let key = input.events.iter().find_map(|e| match e {
        Event::Key {
            key,
            pressed: true,
            repeat: false,
            ..
        } => Some(*key),
        _ => None,
    });
    let Some(key) = key else { return };
    let (x, y, buttons): (f32, f32, &[bool]) = match key {
        Key::A => (836., 371., &[true]),
        Key::B => (480., 371., &[false]),
        Key::C => (488., 371., &[true]),
        Key::D => (50., 371., &[false]),
        Key::F => (335., 371., &[true]),
        Key::G => (1070., 371., &[false]),
        Key::H => (590., 371., &[true, false]),
        Key::I => (833., 333., &[true, false]),
        Key::J => {
            input.events = vec![Event::Text("37".into())];
            return;
        }
        Key::K => (858., 371., &[true, false]),
        _ => return,
    };
    let pos = pos2(x, y);
    input.events = vec![Event::PointerMoved(pos)];
    for &pressed in buttons {
        input.events.push(Event::PointerButton {
            pos,
            pressed,
            button: PointerButton::Primary,
            modifiers: Modifiers::NONE,
        });
    }
}

// Reproduce the same drag in both directions without taking over the desktop.
fn scrub_input(input: &mut RawInput) {
    let key = input.events.iter().find_map(|e| match e {
        Event::Key {
            key,
            pressed: true,
            repeat: false,
            ..
        } => Some(*key),
        _ => None,
    });
    input.events.clear();
    input.focused = true;
    let Some(key) = key else { return };
    let pos = pos2(
        match key {
            Key::A => 127.,
            Key::B => 280.,
            Key::C => 490.,
            Key::D => 742.,
            Key::E => 935.,
            Key::F => 1011.,
            Key::G | Key::H => 398.,
            _ => return,
        },
        670.,
    );
    input.events.push(Event::PointerMoved(pos));
    if matches!(key, Key::A | Key::H) {
        input.events.push(Event::PointerButton {
            pos,
            button: PointerButton::Primary,
            pressed: key == Key::A,
            modifiers: Modifiers::NONE,
        });
    }
}

fn save_frame(ctx: &Context, path: PathBuf) {
    ctx.request_screenshot(move |image| {
        let mut data = format!("P6\n{} {}\n255\n", image.width(), image.height()).into_bytes();
        for pixel in image.pixels() {
            data.extend_from_slice(&pixel.to_array()[..3]);
        }
        let tmp = path.with_extension("tmp");
        fs::write(&tmp, data).unwrap();
        fs::rename(tmp, path).unwrap();
    });
}

// Use the same player, dialogs and export worker as the Store build. No OS input.
#[cfg(not(feature = "portable"))]
fn store_frames(app: &mut Studio, ctx: &Context, input: &mut RawInput, dir: PathBuf) {
    input.focused = true;
    input.events.clear();
    if let Some(error) = &app.error {
        fs::write(dir.join("error.txt"), error).unwrap();
        ctx.send_viewport_cmd(ViewportCommand::Close);
        return;
    }
    let step = STEP.get();
    if step.is_multiple_of(5) {
        let frames = app
            .session
            .as_ref()
            .map(|s| s.frames.iter().flatten().count());
        let status = format!(
            "Step {step}, loading {}, filmstrip {frames:?}",
            app.loading.is_some()
        );
        let log = dir.join("progress.txt");
        if fs::read_to_string(&log).ok().as_ref() != Some(&status) {
            fs::write(log, status).unwrap();
        }
    }
    match step {
        25 => save_frame(ctx, dir.join("01-welcome.ppm")),
        30 => app.requested = Some(dir.join("Videos/Alpine light.mp4")),
        35 if app.loading.is_some()
            || app
                .session
                .as_ref()
                .is_none_or(|s| s.frames.iter().any(Option::is_none)) =>
        {
            return;
        }
        36 => {
            let s = app.session.as_mut().unwrap();
            s.remember();
            s.range.set_start(2.);
            s.range.set_end(10.);
            app.seek(6.);
        }
        90 => save_frame(ctx, dir.join("02-trim.ppm")),
        95 => {
            let s = app.session.as_mut().unwrap();
            // The test's working directory contains the actual export destination.
            s.folder = PathBuf::from("Videos");
            s.options.set_scale(75);
            app.show(ctx, Page::Export);
        }
        130 => save_frame(ctx, dir.join("03-export.ppm")),
        135 => app.show(ctx, Page::More),
        170 => save_frame(ctx, dir.join("04-options.ppm")),
        175 => app.show(ctx, Page::Keys),
        210 => save_frame(ctx, dir.join("05-shortcuts.ppm")),
        215 => app.show(ctx, Page::Export),
        220 => app.start_export(ctx),
        225 if app.export.is_some() => {
            return;
        }
        226 => {
            if app.receipt.is_some() {
                fs::write(dir.join("passed"), "Export complete").unwrap();
            }
            ctx.send_viewport_cmd(ViewportCommand::Close);
        }
        _ => {}
    }
    STEP.set(step + 1);
    // Let transitions and the decoder advance in the offscreen QA window.
    std::thread::sleep(std::time::Duration::from_millis(14));
}
