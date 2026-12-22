#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]
mod clip;
mod glass;
mod media;
mod paint;
mod player;
mod runtime;
mod shell;
mod studio;
mod updater;
use eframe::{
    egui::*,
    glow::{self, HasContext},
};
use std::path::PathBuf;
fn main() -> eframe::Result {
    let arg = std::env::args_os().nth(1);
    if arg.as_deref() == Some(std::ffi::OsStr::new("--install-update")) {
        let args = std::env::args_os()
            .map(|a| a.to_string_lossy().into_owned())
            .collect::<Vec<_>>();
        if updater::handoff::helper(&args).is_err() {
            std::process::exit(1)
        }
        return Ok(());
    }
    if let Err(error) = runtime::initialize() {
        if arg.as_deref() != Some(std::ffi::OsStr::new("--update-start")) {
            let text: Vec<_> = format!("Unable to load Saber’s media engines.\n{error}")
                .encode_utf16()
                .chain([0])
                .collect();
            // SAFETY: Both strings are NUL terminated and live through the call.
            unsafe {
                windows_sys::Win32::UI::WindowsAndMessaging::MessageBoxW(
                    std::ptr::null_mut(),
                    text.as_ptr(),
                    windows_sys::w!("Saber"),
                    0x10,
                );
            }
        }
        std::process::exit(1);
    }
    if arg.as_deref() == Some(std::ffi::OsStr::new("--verify-runtime")) {
        return Ok(());
    }
    let file = arg
        .filter(|a| a != "--update-start" && a != "--update-rollback")
        .map(PathBuf::from);
    let icon =
        eframe::icon_data::from_png_bytes(include_bytes!(concat!(env!("OUT_DIR"), "/mark.png")))
            .expect("built-in icon");
    let [w, h] = shell::work_area();
    let zoom = ((w - 20.) / 840.).min((h - 20.) / 570.).clamp(0.5, 1.);
    let viewport = ViewportBuilder::default()
        .with_inner_size([(w - 32.).min(1180.), (h - 36.).min(790.)])
        .with_min_inner_size([840. * zoom, 570. * zoom])
        .with_decorations(false)
        .with_transparent(true)
        .with_drag_and_drop(true)
        .with_icon(icon);
    #[cfg(feature = "qa")]
    let viewport = viewport
        .with_position([-12000., -12000.])
        .with_taskbar(false)
        .with_active(false);
    eframe::run_native(
        "Saber",
        eframe::NativeOptions {
            viewport,
            centered: !cfg!(feature = "qa"),
            ..Default::default()
        },
        Box::new(move |cc| {
            paint::fonts(&cc.egui_ctx);
            cc.egui_ctx.set_zoom_factor(zoom);
            shell::attach(cc)?;
            let gl = cc.gl.as_ref().ok_or("OpenGL unavailable")?;
            // SAFETY: eframe holds the active WGL context for the constructor.
            let gpu = unsafe { gl.get_parameter_string(glow::RENDERER) };
            let glass = glass::Glass::create(gl)?;
            let player = player::Player::new(cc.egui_ctx.clone())?;
            Ok(Box::new(studio::Studio::new(
                player,
                glass,
                gpu,
                file,
                &cc.egui_ctx,
            )))
        }),
    )
}
