//! The libmpv client and OpenGL render contexts live on eframe's GL thread.
//! Playback, seeking, audio timing and decoder queues are owned by libmpv.
use eframe::{
    egui,
    glow::{self, HasContext},
};
use std::{
    ffi::{CStr, CString, c_char, c_void},
    ptr::{null, null_mut},
    sync::{
        Arc,
        atomic::{AtomicBool, Ordering},
    },
    thread,
};
use windows_sys::Win32::{
    Graphics::OpenGL::wglGetProcAddress,
    System::LibraryLoader::{GetModuleHandleW, GetProcAddress},
};

type Handle = *mut c_void;
#[repr(C)]
struct Param {
    kind: i32,
    data: Handle,
}
impl Param {
    fn new<T>(kind: i32, value: &mut T) -> Self {
        Self {
            kind,
            data: std::ptr::from_mut(value).cast(),
        }
    }
    const END: Self = Self {
        kind: 0,
        data: null_mut(),
    };
}
#[repr(C)]
struct Init {
    lookup: unsafe extern "C" fn(Handle, *const c_char) -> Handle,
    ctx: Handle,
}
#[repr(C)]
struct Event {
    kind: i32,
    error: i32,
    id: u64,
    data: Handle,
}
type Wake = Option<unsafe extern "C" fn(Handle)>;

// Subset of the stable C ABI in mpv/client.h, render.h and render_gl.h.
// Resolve exports only from the absolute, hash-checked DLL. The module stays
// loaded for the lifetime of the player and all of its callback threads.
macro_rules! mpv_api {
    ($(fn $name:ident($($arg:ident:$ty:ty),*) $(-> $out:ty)?;)+) => {
        struct Api { $($name:unsafe extern "C" fn($($ty),*) $(-> $out)?,)+ }
        static API:std::sync::OnceLock<Api>=std::sync::OnceLock::new();
        pub fn load(path:&std::path::Path)->std::io::Result<()>{
            use std::os::windows::ffi::OsStrExt;
            use windows_sys::Win32::System::LibraryLoader::*;
            let name:Vec<_>=path.as_os_str().encode_wide().chain([0]).collect();
            // SAFETY: the verified runtime's stable C ABI matches the declarations
            // below. The path and symbol names are NUL terminated.
            unsafe{
                let lib=LoadLibraryExW(name.as_ptr(),null_mut(),LOAD_LIBRARY_SEARCH_DLL_LOAD_DIR|LOAD_LIBRARY_SEARCH_SYSTEM32);
                if lib.is_null(){return Err(std::io::Error::last_os_error())}
                let api=Api{
                    $($name:{
                        let proc=GetProcAddress(lib,concat!(stringify!($name),"\0").as_ptr()).ok_or_else(std::io::Error::last_os_error)?;
                        std::mem::transmute::<unsafe extern "system" fn()->isize,unsafe extern "C" fn($($ty),*) $(-> $out)?>(proc)
                    },)+
                };
                let _=API.set(api);
            }
            Ok(())
        }
        $(unsafe fn $name($($arg:$ty),*) $(-> $out)? {
            // SAFETY: caller upholds the corresponding libmpv contract.
            unsafe{(API.get().expect("media engine initialized").$name)($($arg),*)}
        })+
    }
}
mpv_api! {
    fn mpv_create() -> Handle;
    fn mpv_initialize(m: Handle) -> i32;
    fn mpv_set_option_string(m: Handle, k: *const c_char, v: *const c_char) -> i32;
    fn mpv_set_wakeup_callback(m: Handle, cb: Wake, ctx: Handle);
    fn mpv_wait_event(m: Handle, t: f64) -> *const Event;
    fn mpv_command_async(m: Handle, tag: u64, args: *const *const c_char) -> i32;
    fn mpv_get_property(m: Handle, k: *const c_char, format: i32, v: Handle) -> i32;
    fn mpv_get_property_string(m: Handle, k: *const c_char) -> *mut c_char;
    fn mpv_free(p: Handle);
    fn mpv_terminate_destroy(m: Handle);
    fn mpv_render_context_create(out: *mut Handle, m: Handle, params: *mut Param) -> i32;
    fn mpv_render_context_set_update_callback(r: Handle, cb: Wake, ctx: Handle);
    fn mpv_render_context_update(r: Handle) -> u64;
    fn mpv_render_context_render(r: Handle, params: *mut Param) -> i32;
    fn mpv_render_context_free(r: Handle);
}
unsafe extern "C" fn lookup(_: Handle, name: *const c_char) -> Handle {
    // SAFETY: mpv supplies a NUL-terminated symbol while WGL is current.
    unsafe {
        wglGetProcAddress(name.cast())
            .or_else(|| {
                GetProcAddress(
                    GetModuleHandleW(windows_sys::w!("opengl32.dll")),
                    name.cast(),
                )
            })
            .map_or(null_mut(), |p| p as *const () as Handle)
    }
}
unsafe extern "C" fn signal(ptr: Handle) {
    // No egui or mpv calls under the decoder's internal locks. The boxed
    // thread handle is stable until both callbacks have been unregistered.
    unsafe { (&*ptr.cast::<thread::Thread>()).unpark() };
}
pub enum Change {
    Loaded,
    Failed,
    Restart,
}
pub struct Player {
    m: Handle,
    render: Handle,
    wake: Box<thread::Thread>,
    stop: Arc<AtomicBool>,
    surface: Option<(glow::Framebuffer, glow::Texture, egui::TextureId)>,
    size: [i32; 2],
    dirty: bool,
}
impl Player {
    pub fn new(ctx: egui::Context) -> Result<Self, String> {
        let stop = Arc::new(AtomicBool::new(false));
        let done = stop.clone();
        let notifier = thread::spawn(move || {
            loop {
                thread::park();
                if done.load(Ordering::Acquire) {
                    return;
                }
                ctx.request_repaint();
            }
        });
        // SAFETY: all C strings and parameter arrays outlive their calls.
        // Only this thread touches the two handles and their GL resources.
        unsafe {
            let mut p = Self {
                m: mpv_create(),
                render: null_mut(),
                wake: Box::new(notifier.thread().clone()),
                stop,
                surface: None,
                size: [0; 2],
                dirty: true,
            };
            if p.m.is_null() {
                return Err("Unable to initialize libmpv".into());
            }
            for (key, value) in [
                ("config", "no"),
                ("vo", "libmpv"),
                ("hwdec", "auto-copy"),
                ("pause", "yes"),
                ("keep-open", "always"),
                ("keep-open-pause", "yes"),
                ("idle", "yes"),
                ("terminal", "no"),
                ("osd-level", "0"),
                ("sub-auto", "no"),
                ("audio-file-auto", "no"),
                ("sid", "no"),
                ("ytdl", "no"),
                ("load-scripts", "no"),
                ("load-unsafe-playlists", "no"),
                ("access-references", "no"),
                ("audio-display", "no"),
                ("input-default-bindings", "no"),
                ("input-vo-keyboard", "no"),
                ("hr-seek", "yes"),
                ("volume", "70"),
            ] {
                let k = CString::new(key).unwrap();
                let v = CString::new(value).unwrap();
                let code = mpv_set_option_string(p.m, k.as_ptr(), v.as_ptr());
                if code < 0 && matches!(key, "vo" | "keep-open" | "pause" | "config") {
                    return Err(format!("Player setting {key} failed ({code})"));
                }
            }
            if mpv_initialize(p.m) < 0 {
                return Err("Playback initialization failed".into());
            }
            let mut init = Init {
                lookup,
                ctx: null_mut(),
            };
            let mut params = [
                Param {
                    kind: 1,
                    data: c"opengl".as_ptr().cast_mut().cast(),
                },
                Param::new(2, &mut init),
                Param::END,
            ];
            let result = mpv_render_context_create(&raw mut p.render, p.m, params.as_mut_ptr());
            if result < 0 {
                return Err(format!("OpenGL video initialization failed ({result})"));
            }
            let handle = std::ptr::from_mut(&mut *p.wake).cast();
            mpv_set_wakeup_callback(p.m, Some(signal), handle);
            mpv_render_context_set_update_callback(p.render, Some(signal), handle);
            Ok(p)
        }
    }
    pub fn command(&self, args: &[&str]) -> bool {
        let Ok(strings) = args
            .iter()
            .map(|&s| CString::new(s))
            .collect::<Result<Vec<_>, _>>()
        else {
            return false;
        };
        let mut argv: Vec<_> = strings.iter().map(|s| s.as_ptr()).collect();
        argv.push(null());
        // SAFETY: mpv copies this terminated argv before returning.
        unsafe { mpv_command_async(self.m, 0, argv.as_ptr()) >= 0 }
    }
    pub fn number(&self, k: &CStr) -> f64 {
        let mut value = 0.0_f64;
        // SAFETY: MPV_FORMAT_DOUBLE writes one f64.
        unsafe {
            mpv_get_property(self.m, k.as_ptr(), 5, (&raw mut value).cast());
        }
        if value.is_finite() { value } else { 0. }
    }
    pub fn flag(&self, k: &CStr) -> bool {
        let mut value = 0_i32;
        // SAFETY: MPV_FORMAT_FLAG writes one int.
        unsafe {
            mpv_get_property(self.m, k.as_ptr(), 3, (&raw mut value).cast());
        }
        value != 0
    }
    pub fn property(&self, k: &str) -> String {
        let name = CString::new(k).unwrap();
        // SAFETY: the client owns each non-null result until mpv_free.
        unsafe {
            let v = mpv_get_property_string(self.m, name.as_ptr());
            if v.is_null() {
                return String::new();
            }
            let result = CStr::from_ptr(v).to_string_lossy().into_owned();
            mpv_free(v.cast());
            result
        }
    }
    pub fn changes(&mut self) -> Vec<Change> {
        let mut changes = Vec::new();
        // SAFETY: read each borrowed event before polling again. The first
        // field of mpv_event_end_file is the 32-bit end reason.
        unsafe {
            loop {
                let e = &*mpv_wait_event(self.m, 0.);
                match e.kind {
                    0 => break,
                    7 if !e.data.is_null() && *e.data.cast::<i32>() == 4 => {
                        changes.push(Change::Failed)
                    }
                    8 => changes.push(Change::Loaded),
                    21 => changes.push(Change::Restart),
                    _ => {}
                }
            }
            self.dirty |= mpv_render_context_update(self.render) & 1 != 0;
        }
        changes
    }
    pub fn still(&self) -> Option<(egui::TextureId, f32)> {
        let (_, _, id) = self.surface?;
        Some((id, self.size[0] as f32 / self.size[1].max(1) as f32))
    }
    pub fn image(
        &mut self,
        frame: &mut eframe::Frame,
        size: [i32; 2],
    ) -> Result<egui::TextureId, String> {
        let gl = frame.gl().ok_or("No GL context")?.clone();
        // SAFETY: this runs before egui starts painting, while the owning GL
        // context is current. The registered texture is owned by egui_glow.
        unsafe {
            let (fbo, tex, id) = if let Some(s) = self.surface {
                s
            } else {
                let tex = gl.create_texture()?;
                let fbo = gl.create_framebuffer()?;
                let id = frame.register_native_glow_texture(tex);
                self.surface = Some((fbo, tex, id));
                (fbo, tex, id)
            };
            if !self.dirty && size == self.size {
                return Ok(id);
            }
            let [w, h] = size;
            gl.disable(glow::SCISSOR_TEST);
            gl.disable(glow::BLEND);
            gl.disable(glow::FRAMEBUFFER_SRGB);
            gl.active_texture(glow::TEXTURE0);
            gl.pixel_store_i32(glow::UNPACK_ALIGNMENT, 4);
            if size != self.size {
                gl.bind_texture(glow::TEXTURE_2D, Some(tex));
                gl.tex_image_2d(
                    glow::TEXTURE_2D,
                    0,
                    glow::RGBA8 as i32,
                    w,
                    h,
                    0,
                    glow::RGBA,
                    glow::UNSIGNED_BYTE,
                    glow::PixelUnpackData::Slice(None),
                );
                for k in [glow::TEXTURE_MIN_FILTER, glow::TEXTURE_MAG_FILTER] {
                    gl.tex_parameter_i32(glow::TEXTURE_2D, k, glow::LINEAR as i32);
                }
                gl.bind_texture(glow::TEXTURE_2D, None);
                gl.bind_framebuffer(glow::FRAMEBUFFER, Some(fbo));
                gl.framebuffer_texture_2d(
                    glow::FRAMEBUFFER,
                    glow::COLOR_ATTACHMENT0,
                    glow::TEXTURE_2D,
                    Some(tex),
                    0,
                );
                gl.bind_framebuffer(glow::FRAMEBUFFER, None);
                self.size = size;
            }
            let mut target = [fbo.0.get() as i32, w, h, glow::RGBA8 as i32];
            let mut block = 0_i32;
            let mut params = [
                Param::new(3, &mut target),
                Param::new(12, &mut block),
                Param::END,
            ];
            let rc = mpv_render_context_render(self.render, params.as_mut_ptr());
            gl.bind_framebuffer(glow::FRAMEBUFFER, None);
            if rc < 0 {
                return Err(format!("Video render error {rc}"));
            }
            self.dirty = false;
            Ok(id)
        }
    }
    pub fn close(&mut self, gl: Option<&glow::Context>) {
        // SAFETY: detach callbacks before dropping their stable allocation.
        // Context shutdown also runs on the owning GL thread.
        unsafe {
            if !self.render.is_null() {
                mpv_render_context_set_update_callback(self.render, None, null_mut());
                mpv_render_context_free(self.render);
                self.render = null_mut();
            }
            if let (Some(gl), Some((fb, _, _))) = (gl, self.surface.take()) {
                gl.delete_framebuffer(fb)
            }
            if !self.m.is_null() {
                mpv_set_wakeup_callback(self.m, None, null_mut());
                mpv_terminate_destroy(self.m);
                self.m = null_mut();
            }
        }
        self.stop.store(true, Ordering::Release);
        self.wake.unpark();
    }
}
impl Drop for Player {
    fn drop(&mut self) {
        self.close(None);
    }
}
