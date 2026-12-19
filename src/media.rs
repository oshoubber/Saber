//! Local file jobs. No shell quoting, user file replacement or shared temp paths.
pub mod scrub;
use crate::clip::{Encoding, Options, Range, Source};
use eframe::egui::{self, ColorImage};
use std::{
    fs,
    io::{BufRead, BufReader, Read},
    os::windows::{ffi::OsStrExt, process::CommandExt},
    path::{Path, PathBuf},
    process::{Command, Stdio},
    sync::{
        Arc,
        atomic::{AtomicBool, Ordering},
        mpsc,
    },
    thread,
    time::{Duration, Instant},
};

#[derive(Clone)]
pub struct Job {
    pub source: Source,
    pub range: Range,
    pub options: Options,
    pub folder: PathBuf,
}
pub enum Message {
    Progress(&'static str, f32),
    Finished(Result<Receipt, String>),
    Thumb(usize, ColorImage),
    Samples(Vec<Box<[u8]>>),
}
pub struct Receipt {
    pub path: PathBuf,
    pub bytes: u64,
    pub seconds: f32,
    pub method: &'static str,
}
pub struct Task {
    pub rx: mpsc::Receiver<Message>,
    cancel: Arc<AtomicBool>,
}
impl Task {
    pub fn cancel(&self) {
        self.cancel.store(true, Ordering::Release);
    }
    fn launch(
        ctx: &egui::Context,
        work: impl FnOnce(&AtomicBool, &dyn Fn(Message)) + Send + 'static,
    ) -> Self {
        let (tx, rx) = mpsc::channel();
        let ctx = ctx.clone();
        let cancel = Arc::new(AtomicBool::new(false));
        let flag = cancel.clone();
        thread::spawn(move || {
            work(&flag, &|m| {
                if tx.send(m).is_ok() {
                    ctx.request_repaint()
                }
            })
        });
        Self { rx, cancel }
    }
    pub fn export(ctx: &egui::Context, job: Job) -> Self {
        Self::launch(ctx, move |cancel, send| {
            send(Message::Finished(job.run(cancel, send)))
        })
    }
    pub fn strip(ctx: &egui::Context, s: Source, plan: Option<scrub::Plan>) -> Self {
        Self::launch(ctx, move |cancel, send| {
            if plan.is_some_and(|p| p.decode(&s, cancel, send)) || cancel.load(Ordering::Acquire) {
                return;
            }
            const SCALE: &str = "scale=160:90:force_original_aspect_ratio=increase:flags=fast_bilinear,crop=160:90,setsar=1";
            const BYTES: usize = 160 * 90 * 3;
            // For short recordings one decoder pass costs less than repeated
            // process startup. Bound the estimated pixels decoded in this path.
            let work =
                s.duration * s.fps.max(30.) * s.width.max(1280) as f64 * s.height.max(720) as f64;
            if work <= 1.5e9
                && let Ok(mut cmd) = ffmpeg()
            {
                let filter = format!("fps={:.10},{SCALE}", 12. / s.duration);
                let child = cmd
                    .args(["-threads", "4", "-i"])
                    .arg(&s.path)
                    .args([
                        "-map",
                        &format!("0:{}", s.video),
                        "-an",
                        "-sn",
                        "-vf",
                        &filter,
                        "-frames:v",
                        "12",
                        "-pix_fmt",
                        "rgb24",
                        "-f",
                        "rawvideo",
                        "pipe:1",
                    ])
                    .stderr(Stdio::null())
                    .stdout(Stdio::piped())
                    .spawn();
                if let Ok(mut child) = child {
                    let mut buf = vec![0; BYTES];
                    let mut output = child.stdout.take().unwrap();
                    let mut count = 0;
                    while count < 12 && output.read_exact(&mut buf).is_ok() {
                        if cancel.load(Ordering::Acquire) {
                            let _ = child.kill();
                            let _ = child.wait();
                            return;
                        }
                        send(Message::Thumb(count, ColorImage::from_rgb([160, 90], &buf)));
                        count += 1;
                    }
                    drop(output);
                    let _ = child.wait();
                    if count == 12 {
                        return;
                    }
                }
            }
            // Random access keeps work bounded even for multi-hour originals.
            for i in [0, 6, 3, 9, 1, 2, 4, 5, 7, 8, 10, 11] {
                if cancel.load(Ordering::Acquire) {
                    return;
                }
                let Ok(mut c) = ffmpeg() else { return };
                let t = s.duration * (i as f64 + 0.5) / 12.;
                let output = c
                    .args(["-ss", &format!("{t:.6}"), "-threads", "2", "-i"])
                    .arg(&s.path)
                    .args([
                        "-map",
                        &format!("0:{}", s.video),
                        "-frames:v",
                        "1",
                        "-an",
                        "-sn",
                        "-vf",
                        SCALE,
                        "-pix_fmt",
                        "rgb24",
                        "-f",
                        "rawvideo",
                        "pipe:1",
                    ])
                    .output();
                if let Ok(result) = output
                    && result.stdout.len() == BYTES
                {
                    send(Message::Thumb(
                        i,
                        ColorImage::from_rgb([160, 90], &result.stdout),
                    ));
                }
            }
        })
    }
}
impl Drop for Task {
    fn drop(&mut self) {
        self.cancel();
    }
}

fn ffmpeg() -> Result<Command, String> {
    let root = std::env::current_exe().map_err(|e| e.to_string())?;
    let exe = root.with_file_name("engines").join("ffmpeg.exe");
    if !exe.is_file() {
        return Err("Missing engines\\ffmpeg.exe beside Snipma. Restore the app folder.".into());
    }
    let mut cmd = Command::new(exe);
    cmd.creation_flags(0x08000000).stdin(Stdio::null()).args([
        "-nostdin",
        "-hide_banner",
        "-v",
        "error",
        "-protocol_whitelist",
        "file,pipe",
    ]);
    Ok(cmd)
}
#[derive(Clone, Copy, Debug, PartialEq)]
enum Method {
    Copy,
    Nvidia,
    Intel,
    Amd,
    Cpu,
    Archive,
    Audio,
}
impl Method {
    fn title(self) -> &'static str {
        match self {
            Self::Copy => "Stream copy",
            Self::Nvidia => "NVIDIA NVENC",
            Self::Intel => "Intel Quick Sync",
            Self::Amd => "AMD AMF",
            Self::Cpu => "CPU · H.264",
            Self::Archive => "Lossless",
            Self::Audio => "AAC",
        }
    }
}
pub fn candidate(folder: &Path, s: &Source, o: Options, number: u32) -> PathBuf {
    let stem = s.path.file_stem().unwrap_or_default().to_string_lossy();
    let short: String = stem.chars().take(150).collect();
    let tag = if o.video { "clip" } else { "audio" };
    let suffix = if number == 1 {
        String::new()
    } else {
        format!(" ({number})")
    };
    folder.join(format!("{short} - {tag}{suffix}.{}", o.extension(s)))
}
impl Method {
    fn for_export(options: Options) -> &'static [Method] {
        use Method::*;
        if options.copy() {
            &[Copy]
        } else if options.encoding == Encoding::Archive {
            &[Archive]
        } else if !options.video {
            &[Audio]
        } else {
            &[Nvidia, Intel, Amd, Cpu]
        }
    }
}
#[test]
fn scale_changes_encoding_without_changing_audio() {
    use Method::*;
    let mut o = Options {
        encoding: Encoding::Auto,
        scale: 100,
        video: true,
        audio: false,
        cover: false,
        limit_mb: 0,
        fps_cap: 0,
    };
    assert_eq!(Method::for_export(o), &[Copy]);
    for scale in [25, 50, 75, 99] {
        o.set_scale(scale);
        assert_eq!(Method::for_export(o), &[Nvidia, Intel, Amd, Cpu]);
        assert!(!o.audio);
    }
    o.set_scale(100);
    assert_eq!(Method::for_export(o), &[Copy]);
    o.set_encoding(Encoding::Archive);
    assert_eq!(Method::for_export(o), &[Archive]);
    o.set_scale(50);
    assert_eq!(Method::for_export(o), &[Nvidia, Intel, Amd, Cpu]);
    o.video = false;
    o.audio = true;
    assert_eq!(Method::for_export(o), &[Copy]);
    o.set_encoding(Encoding::Encode);
    assert_eq!(Method::for_export(o), &[Audio]);
}
impl Job {
    fn configure(&self, cmd: &mut Command, method: Method, tmp: &Path) {
        use Method::*;
        let s = &self.source;
        let o = self.options;
        let r = self.range;
        let quality = "17";
        let ext = o.extension(s);
        cmd.args(["-n", "-progress", "pipe:1", "-stats_period", "0.15"]);
        // Seeking to zero can discard a negative-timestamp AAC priming packet.
        if r.start > 0. {
            cmd.args(["-ss", &format!("{:.6}", r.start)]);
        }
        cmd.arg("-i").arg(&s.path);
        if r.end < r.duration {
            cmd.args(["-t", &format!("{:.6}", r.len())]);
        }
        if o.video {
            cmd.args(["-map", &format!("0:{}", s.video)]);
        }
        if o.audio {
            cmd.args(["-map", &format!("0:{}", s.sound)]);
        }
        cmd.args(["-map_metadata", "-1", "-map_chapters", "-1", "-sn", "-dn"]);
        match method {
            Copy => {
                cmd.args(["-c", "copy"]);
            }
            Archive => {
                if o.video {
                    cmd.args([
                        "-c:v:0",
                        "ffv1",
                        "-level",
                        "3",
                        "-g",
                        "1",
                        "-slicecrc",
                        "1",
                        "-fps_mode:v:0",
                        "passthrough",
                    ]);
                }
                if o.audio {
                    cmd.args(["-c:a", "flac"]);
                }
            }
            _ => {
                if o.video {
                    let (w, h) = o.dimensions(s);
                    cmd.args([
                        "-filter:v:0",
                        &format!("scale={w}:{h}:flags=lanczos,setsar=1"),
                        "-pix_fmt:v:0",
                        "yuv420p",
                    ]);
                    if o.fps_cap > 0 {
                        cmd.args(["-fpsmax:v:0", &o.fps_cap.to_string()]);
                        if o.fps_cap == 30 {
                            cmd.args(["-profile:v:0", "main"]);
                        }
                    }
                    if let Some(kbps) = o.bitrate(r.len()) {
                        let encoder = match method {
                            Nvidia => "h264_nvenc",
                            Intel => "h264_qsv",
                            Amd => "h264_amf",
                            _ => "libx264",
                        };
                        cmd.args([
                            "-c:v:0",
                            encoder,
                            "-b:v:0",
                            &format!("{kbps}k"),
                            "-maxrate:v:0",
                            &format!("{kbps}k"),
                            "-bufsize:v:0",
                            &format!("{}k", kbps / 2),
                        ]);
                        if method == Cpu {
                            cmd.args(["-preset", "veryfast"]);
                        }
                        if method == Nvidia {
                            cmd.args(["-rc", "vbr", "-cq", quality]);
                        }
                    } else {
                        match method {
                            Nvidia => cmd.args([
                                "-c:v:0",
                                "h264_nvenc",
                                "-preset",
                                "p4",
                                "-rc",
                                "vbr",
                                "-cq",
                                quality,
                                "-b:v:0",
                                "0",
                            ]),
                            Intel => cmd.args(["-c:v:0", "h264_qsv", "-global_quality", quality]),
                            Amd => cmd.args([
                                "-c:v:0", "h264_amf", "-rc", "cqp", "-qp_i", quality, "-qp_p",
                                quality,
                            ]),
                            _ => cmd.args([
                                "-c:v:0", "libx264", "-preset", "veryfast", "-crf", quality,
                            ]),
                        };
                    }
                }
                if o.audio {
                    cmd.args(["-c:a", "aac", "-b:a", &format!("{}k", o.audio_kbps())]);
                    if o.size_limit().is_some() {
                        cmd.args(["-ac", "2", "-ar", "48000"]);
                    }
                }
            }
        }
        if o.cover
            && o.supports_cover(s)
            && let Some(idx) = s.cover
        {
            cmd.args([
                "-map",
                &format!("0:{idx}"),
                "-c:v:1",
                "copy",
                "-disposition:v:1",
                "attached_pic",
            ]);
        }
        if matches!(ext, "mp4" | "mov" | "m4a") {
            cmd.args(["-movflags", "+faststart"]);
        }
        cmd.arg(tmp);
    }
    fn attempt(
        &self,
        tmp: &Path,
        method: Method,
        cancel: &AtomicBool,
        send: &dyn Fn(Message),
    ) -> Result<(), String> {
        let mut cmd = ffmpeg()?;
        self.configure(&mut cmd, method, tmp);
        send(Message::Progress(method.title(), 0.));
        let mut child = cmd
            .stdout(Stdio::piped())
            .stderr(Stdio::piped())
            .spawn()
            .map_err(|e| format!("Could not launch FFmpeg. {e}"))?;
        let stdout = child.stdout.take().unwrap();
        let stderr = child.stderr.take().unwrap();
        let (tx, rx) = mpsc::channel();
        let monitor = thread::spawn(move || {
            for line in BufReader::new(stdout).lines().map_while(Result::ok) {
                if let Some(us) = line
                    .strip_prefix("out_time_us=")
                    .and_then(|s| s.parse::<u64>().ok())
                {
                    let _ = tx.send(us);
                }
            }
        });
        let errors = thread::spawn(move || {
            let mut buf = Vec::new();
            let mut reader = BufReader::new(stderr);
            let _ = reader.by_ref().take(8192).read_to_end(&mut buf);
            let _ = std::io::copy(&mut reader, &mut std::io::sink());
            String::from_utf8_lossy(&buf).into_owned()
        });
        let result = loop {
            if cancel.load(Ordering::Acquire) {
                let _ = child.kill();
                break child.wait();
            }
            while let Ok(us) = rx.try_recv() {
                let p = (us as f64 / 1e6 / self.range.len()).clamp(0., 0.995);
                send(Message::Progress(method.title(), p as f32));
            }
            match child.try_wait() {
                Ok(None) => thread::sleep(Duration::from_millis(24)),
                Ok(Some(status)) => break Ok(status),
                Err(e) => {
                    let _ = child.kill();
                    let _ = child.wait();
                    break Err(e);
                }
            }
        };
        let _ = monitor.join();
        let error = errors.join().unwrap_or_default();
        if cancel.load(Ordering::Acquire) {
            return Err("Cancelled".into());
        }
        if !result.map_err(|e| e.to_string())?.success()
            || tmp.metadata().map_or(true, |m| m.len() < 128)
        {
            let info = error.lines().take(2).collect::<Vec<_>>().join(" ");
            return Err(format!(
                "{} failed. {}",
                method.title(),
                if info.is_empty() {
                    "Try another quality or folder."
                } else {
                    &info
                }
            ));
        }
        Ok(())
    }
    pub fn run(&self, cancel: &AtomicBool, send: &dyn Fn(Message)) -> Result<Receipt, String> {
        if self.options.video
            && !self.options.copy()
            && (self.source.width == 0 || self.source.height == 0)
        {
            return Err("Unable to determine the source resolution.".into());
        }
        if self.range.len() < 0.00001
            || self.range.start < 0.
            || self.range.end > self.source.duration + 1e-6
        {
            return Err("Choose a longer range.".into());
        }
        if !self.folder.is_dir() {
            return Err("Choose an existing export folder.".into());
        }
        if self
            .options
            .bitrate(self.range.len())
            .is_some_and(|v| v < 150)
        {
            return Err(
                "This clip is too long for that limit. Shorten it or choose a larger size.".into(),
            );
        }
        let started = Instant::now();
        let mut last = String::new();
        // A new directory is our exclusive staging area on the same volume.
        let dir = self.folder.join(format!(
            ".snipma-{}-{}",
            std::process::id(),
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .unwrap_or_default()
                .as_nanos()
        ));
        fs::create_dir(&dir).map_err(|e| format!("Cannot write to this folder. {e}"))?;
        let tmp = dir.join(format!("clip.{}", self.options.extension(&self.source)));
        let result = (|| {
            for &method in Method::for_export(self.options) {
                if cancel.load(Ordering::Acquire) {
                    return Err("Cancelled".into());
                }
                if let Err(err) = self.attempt(&tmp, method, cancel, send) {
                    let _ = fs::remove_file(&tmp);
                    last = err;
                    continue;
                }
                let bytes = tmp.metadata().map_err(|e| e.to_string())?.len();
                if self.options.size_limit().is_some_and(|limit| bytes > limit) {
                    return Err(
                        "Clip exceeded the size limit. Choose a larger limit or shorten the selection.".into(),
                    );
                }
                if cancel.load(Ordering::Acquire) {
                    return Err("Cancelled".into());
                }
                for n in 1..=10000 {
                    let path = candidate(&self.folder, &self.source, self.options, n);
                    match publish(&tmp, &path) {
                        Ok(()) => {
                            return Ok(Receipt {
                                path,
                                bytes,
                                seconds: started.elapsed().as_secs_f32(),
                                method: method.title(),
                            });
                        }
                        Err(e) if e.kind() == std::io::ErrorKind::AlreadyExists => continue,
                        Err(e) => return Err(format!("Cannot save the clip. {e}")),
                    }
                }
                return Err("Choose another folder. All clip names are taken.".into());
            }
            Err(last)
        })();
        let _ = fs::remove_file(&tmp);
        let _ = fs::remove_dir(&dir);
        result
    }
}
#[link(name = "kernel32")]
unsafe extern "system" {
    fn MoveFileW(from: *const u16, to: *const u16) -> i32;
}
fn publish(from: &Path, to: &Path) -> std::io::Result<()> {
    let wide = |s: &Path| s.as_os_str().encode_wide().chain([0]).collect::<Vec<_>>();
    // SAFETY: these nul-terminated buffers live through MoveFileW, which
    // atomically refuses an existing target. No preflight exists/rename race.
    if unsafe { MoveFileW(wide(from).as_ptr(), wide(to).as_ptr()) } == 0 {
        Err(std::io::Error::last_os_error())
    } else {
        Ok(())
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn never_overwrite() {
        let base = std::env::temp_dir().join(format!("snipma-test-{}", std::process::id()));
        fs::create_dir(&base).unwrap();
        let a = base.join("a");
        let b = base.join("b");
        fs::write(&a, "source").unwrap();
        fs::write(&b, "previous").unwrap();
        assert_eq!(
            publish(&a, &b).unwrap_err().kind(),
            std::io::ErrorKind::AlreadyExists
        );
        assert_eq!(fs::read_to_string(&b).unwrap(), "previous");
        fs::remove_file(a).unwrap();
        fs::remove_file(b).unwrap();
        fs::remove_dir(base).unwrap();
    }
}
