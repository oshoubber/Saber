use super::*;
mod scale;

fn codec(name: &str) -> String {
    match name {
        "hevc" => "H.265".into(),
        "h264" => "H.264".into(),
        x => x.to_uppercase(),
    }
}

fn audio_info(src: &Source, o: Options) -> String {
    let Some(name) = &src.audio else {
        return "Source has no audio track".into();
    };
    if !o.audio {
        return "No audio track".into();
    }
    if !o.copy() && o.encoding != Encoding::Archive {
        let mut s = format!("AAC · {} kbps", o.audio_kbps());
        if o.size_limit().is_some() {
            s.push_str(" · Stereo")
        }
        return s;
    }
    let mut desc = if o.copy() { codec(name) } else { "FLAC".into() };
    if !src.audio_format.is_empty() {
        desc.push_str(" · ");
        desc.push_str(&src.audio_format);
    }
    desc
}

fn encoding_note(o: Options) -> String {
    if !o.video {
        return match o.encoding {
            Encoding::Auto => "Copy the original audio without re-encoding.",
            Encoding::Encode => "Encode the soundtrack as AAC.",
            Encoding::Archive => "Compress the soundtrack with FLAC.",
        }
        .into();
    }
    if o.copy() {
        return "No re-encoding. May start at an earlier keyframe.".into();
    }
    if o.encoding == Encoding::Archive {
        return "FFV1 · Exact frames. Files can be much larger.".into();
    }
    let mut note = String::from("H.264 · Frame-accurate cut");
    if let Some(bytes) = o.size_limit() {
        note.push_str(&format!(" · {} MB limit", bytes / 1_000_000))
    }
    if o.fps_cap > 0 {
        note.push_str(&format!(" · {} fps max", o.fps_cap))
    }
    note
}

fn video_info(src: &Source, o: Options) -> String {
    if !o.video {
        return audio_info(src, o);
    }
    let mut desc = if o.copy() {
        codec(&src.codec)
    } else if o.encoding == Encoding::Archive {
        "FFV1".into()
    } else {
        "H.264".into()
    };
    let fps = if o.fps_cap > 0 && src.fps > f64::from(o.fps_cap) {
        f64::from(o.fps_cap)
    } else {
        src.fps
    };
    if fps > 0. {
        let value = format!("{fps:.3}");
        desc.push_str(&format!(
            " · {} fps",
            value.trim_end_matches('0').trim_end_matches('.')
        ));
    }
    if o.cover && o.supports_cover(src) {
        desc.push_str(" · Cover")
    }
    desc
}

impl Studio {
    pub(super) fn options(&mut self, ui: &mut Ui, t: Skin, r: Rect) {
        let p = ui.painter().clone();
        let (x, y, w) = (r.left(), r.top(), r.width());
        let s = self.session.as_mut().unwrap();
        let src = &s.source;
        let o = &mut s.options;
        let mut editing = false;
        let audio_only = !o.video;
        if o.video {
            editing = scale::resolution(ui, t, rect(x, y + 101., w, 103.), o, src);
        } else {
            title(&p, x, y + 119., "Audio track", 15.);
            text(&p, x, y + 148., audio_info(src, *o), 14., SOFT);
            if button(
                ui,
                t,
                rect(r.right() - 149., y + 117., 149., 40.),
                "Include video",
                Kind::Secondary,
            ) {
                o.video = true;
                ui.ctx().request_repaint();
            }
        }
        let card = rect(x, y, w, 80.);
        p.rect_filled(card, 17., tone(rgb(0xc5ddff), 0.055));
        rim(&p, card, 17., tone(WHITE, 0.13));
        let c = pos2(x + 35., y + 40.);
        p.add(
            epaint::RectShape::filled(center(c.x, c.y, 31., 27.), 13., tone(rgb(0xb6d9ff), 0.38))
                .with_blur_width(24.),
        );
        symbol(
            &p,
            c,
            if o.video { Icon::Layers } else { Icon::Sound },
            36.,
            WHITE,
        );
        title(&p, x + 67., y + 28., o.mode(), 19.);
        fit(
            &p,
            rect(x + 67., y + 40., w - 123., 24.),
            &encoding_note(*o),
            13.5,
            SOFT,
            false,
        );
        let more = icon_button(
            ui,
            t,
            center(r.right() - 27., y + 40., 38., 38.),
            Icon::More,
            "More options",
        );
        if !audio_only {
            let cy = y + 239.;
            if src.audio.is_some() {
                toggle(
                    ui,
                    t,
                    rect(x, cy - 29., w, 58.),
                    "Include audio",
                    &mut o.audio,
                    true,
                );
            } else {
                text(&p, x + 33., cy - 11., "Include audio", 14., DIM);
            }
            symbol(
                &p,
                pos2(x + 12., cy),
                if o.audio { Icon::Sound } else { Icon::Mute },
                22.,
                SOFT,
            );
            text(&p, x + 33., cy + 11., audio_info(src, *o), 13., SOFT);
        }
        let divider = r.bottom() - 130.;
        rule(&p, pos2(x, divider), pos2(r.right(), divider));
        let dest = media::candidate(&s.folder, src, *o, 1);
        let row = rect(x, divider + 11., w, 54.);
        let h = t.hit(
            ui,
            row,
            Id::unique("destination"),
            "Change destination folder",
            true,
            None,
            Inspect::Live,
        );
        let cy = row.center().y;
        symbol(&p, pos2(x + 12., cy), Icon::Folder, 22., SOFT);
        fit(
            &p,
            rect(x + 34., cy - 23., w - 138., 24.),
            &dest.file_name().unwrap_or_default().to_string_lossy(),
            14.,
            WHITE,
            false,
        );
        fit(
            &p,
            rect(x + 34., cy, w - 138., 21.),
            &s.folder.to_string_lossy(),
            13.,
            SOFT,
            false,
        );
        let change = center(r.right() - 43., cy, 86., 36.);
        p.rect_filled(
            change,
            10.,
            tone(WHITE, 0.065 + 0.065 * h.hover + 0.06 * h.press),
        );
        rim(
            &p,
            change,
            10.,
            mix(LINE, WHITE, h.focus.max(0.25 * h.hover)),
        );
        mid(&p, change.center().x, cy, "Change", bold(13.5), WHITE);
        h.response.on_hover_text(format!(
            "{}\nExisting files get a numbered copy.",
            dest.display()
        ));
        if h.clicked
            && let Some(folder) = rfd::FileDialog::new()
                .set_directory(&s.folder)
                .pick_folder()
        {
            self.last_folder = Some(folder.clone());
            s.folder = folder;
        }
        let cy = r.bottom() - 24.;
        title(
            &p,
            x,
            cy - 11.,
            format!(
                "{}  ·  {}",
                time(s.range.len()),
                o.extension(src).to_ascii_uppercase()
            ),
            15.,
        );
        fit(
            &p,
            rect(x, cy, w - 200., 23.),
            &video_info(src, *o),
            13.,
            SOFT,
            false,
        );
        let go = primary(
            ui,
            t,
            center(r.right() - 94., cy, 188., 49.),
            "Export",
            Icon::Export,
            "Enter",
        );
        if more {
            self.show(ui.ctx(), Page::More);
        } else if go
            || (!editing
                && ui.is_enabled()
                && ui.input(|i| i.key_pressed(Key::Enter))
                && ui.memory(|m| m.focused().is_none()))
        {
            self.start_export(ui.ctx());
        }
    }

    pub(super) fn more_options(&mut self, ui: &mut Ui, t: Skin, r: Rect) {
        let p = ui.painter().clone();
        let (x, y, w) = (r.left(), r.top(), r.width());
        let s = self.session.as_mut().unwrap();
        let o = &mut s.options;
        if s.source.audio.is_some() {
            switch(ui, t, rect(x, y, w, 38.), "Include video", &mut o.video);
            if !o.video {
                o.audio = true;
            }
        } else {
            text(&p, x, y + 19., "Video only · No source audio", 14., SOFT);
        }
        let choices = if o.video {
            ["Automatic", "H.264", "FFV1"]
        } else {
            ["Copy", "AAC", "FLAC"]
        };
        title(
            &p,
            x,
            y + 67.,
            if o.video {
                "Video encoding"
            } else {
                "Audio encoding"
            },
            15.,
        );
        let mut encoding = o.encoding;
        if segments(
            ui,
            t,
            rect(x, y + 88., w, 42.),
            "encoding",
            &[
                (Encoding::Auto, choices[0]),
                (Encoding::Encode, choices[1]),
                (Encoding::Archive, choices[2]),
            ],
            &mut encoding,
        ) {
            o.set_encoding(encoding);
        }
        let info = match (o.video, o.encoding) {
            (true, Encoding::Auto) => "Copy at original size. Resizing uses H.264.",
            (true, Encoding::Encode) => "Exact cuts at any resolution, including 100%.",
            (true, Encoding::Archive) => {
                "Lossless MKV at original resolution. Files can grow substantially."
            }
            (false, _) => &encoding_note(*o),
        };
        text(&p, x, y + 152., info, 13.5, SOFT);
        if o.video && o.encoding != Encoding::Archive {
            for (index, name) in ["Frame rate", "File size limit"].iter().enumerate() {
                let yy = y + 205. + index as f32 * 56.;
                title(&p, x, yy, *name, 14.);
                let b = rect(x + 131., yy - 19., w - 131., 38.);
                let changed = if index == 0 {
                    segments(
                        ui,
                        t,
                        b,
                        name,
                        &[(0, "Source"), (30, "≤ 30 fps"), (60, "≤ 60 fps")],
                        &mut o.fps_cap,
                    )
                } else {
                    segments(
                        ui,
                        t,
                        b,
                        name,
                        &[(0, "None"), (10, "10 MB"), (25, "25 MB"), (50, "50 MB")],
                        &mut o.limit_mb,
                    )
                };
                if changed {
                    o.set_encoding(Encoding::Encode);
                }
            }
            if o.supports_cover(&s.source) {
                switch(
                    ui,
                    t,
                    rect(x, y + 291., w, 38.),
                    "Keep embedded thumbnail",
                    &mut o.cover,
                );
            }
        }
        rule(&p, pos2(x, y + 346.), pos2(r.right(), y + 346.));
        let cy = r.bottom() - 24.;
        text(&p, x, cy, o.mode(), 14., SOFT);
        if button(
            ui,
            t,
            center(r.right() - 75., cy, 150., 44.),
            "Done",
            Kind::Secondary,
        ) {
            self.show(ui.ctx(), Page::Export);
        }
    }
}
