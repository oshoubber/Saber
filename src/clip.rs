use crate::player::Player;
use std::path::PathBuf;

/// The right boundary is exclusive. Positions are presentation timestamps,
/// never frame indices multiplied by an assumed constant frame duration.
#[derive(Debug, Clone, Copy, PartialEq)]
#[cfg_attr(feature = "portable", derive(serde::Serialize, serde::Deserialize))]
pub struct Range {
    pub start: f64,
    pub end: f64,
    pub duration: f64,
    pub waiting: bool,
}
impl Range {
    pub fn new(duration: f64) -> Self {
        Self {
            start: 0.,
            end: duration,
            duration,
            waiting: false,
        }
    }
    pub fn len(self) -> f64 {
        self.end - self.start
    }
    pub fn mark(&mut self, at: f64) {
        let at = at.clamp(0., self.duration);
        if !self.waiting {
            self.start = at;
            self.end = self.duration;
            self.waiting = true;
        } else if (self.start - at).abs() > 0.000001 {
            self.end = at.max(self.start);
            self.start = at.min(self.start);
            self.waiting = false;
        }
    }
    pub fn set_start(&mut self, at: f64) {
        if at >= self.end {
            self.end = self.duration;
        }
        self.start = at.clamp(0., self.duration);
        self.waiting = true;
    }
    pub fn set_end(&mut self, at: f64) {
        if at <= self.start {
            self.start = 0.;
        }
        self.end = at.clamp(0., self.duration);
        self.waiting = false;
    }
}

#[derive(Clone, Debug)]
pub struct Source {
    pub path: PathBuf,
    pub duration: f64,
    pub fps: f64,
    pub width: usize,
    pub height: usize,
    pub codec: String,
    pub audio: Option<String>,
    pub audio_format: String,
    pub cover: Option<usize>,
    pub video: usize,
    pub sound: usize,
}
impl Source {
    pub fn inspect(p: &Player, path: PathBuf) -> Result<Self, String> {
        let mut video = None;
        let mut audio = None;
        let mut cover = None;
        let n = p.number(c"track-list/count") as usize;
        for i in 0..n.min(128) {
            let key = |name: &str| p.property(&format!("track-list/{i}/{name}"));
            let index = key("ff-index").parse::<usize>().unwrap_or(i);
            match key("type").as_str() {
                "video" if key("albumart") == "yes" => cover = Some(index),
                "video" if video.is_none() || key("selected") == "yes" => {
                    video = Some((index, key("codec")))
                }
                "audio" if audio.is_none() || key("selected") == "yes" => {
                    audio = Some((index, key("codec")))
                }
                _ => {}
            }
        }
        let Some((video, codec)) = video else {
            return Err("This file has no playable video track.".into());
        };
        let duration = p.number(c"duration");
        if duration <= 0. {
            return Err("This video has no usable timeline. Try a local recording.".into());
        }
        let mut width = p.number(c"dwidth") as usize;
        let mut height = p.number(c"dheight") as usize;
        if width == 0 || height == 0 {
            width = p.number(c"width") as usize;
            height = p.number(c"height") as usize;
        }
        if matches!(p.number(c"video-params/rotate") as i32, 90 | 270) {
            std::mem::swap(&mut width, &mut height);
        }
        let channels = match p.number(c"audio-params/channel-count") as u32 {
            1 => "Mono".into(),
            2 => "Stereo".into(),
            0 => String::new(),
            n => format!("{n} channels"),
        };
        let rate = p.number(c"audio-params/samplerate") / 1000.;
        let mut audio_format = channels;
        if rate > 0. {
            if !audio_format.is_empty() {
                audio_format.push_str(" · ");
            }
            audio_format.push_str(&format!("{rate} kHz"));
        }
        let (sound, audio) = audio.map_or((0, None), |(i, s)| (i, Some(s)));
        Ok(Self {
            path,
            duration,
            fps: p.number(c"container-fps"),
            width,
            height,
            codec,
            audio,
            audio_format,
            cover,
            video,
            sound,
        })
    }
    pub fn name(&self) -> String {
        self.path
            .file_name()
            .unwrap_or_default()
            .to_string_lossy()
            .into_owned()
    }
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[cfg_attr(feature = "portable", derive(serde::Serialize, serde::Deserialize))]
pub enum Encoding {
    Auto,
    Encode,
    Archive,
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[cfg_attr(feature = "portable", derive(serde::Serialize, serde::Deserialize))]
pub struct Options {
    pub encoding: Encoding,
    pub scale: u8,
    pub video: bool,
    pub audio: bool,
    pub cover: bool,
    pub limit_mb: u32,
    pub fps_cap: u8,
}
impl Options {
    pub fn new(s: &Source) -> Self {
        Self {
            encoding: Encoding::Auto,
            scale: 100,
            video: true,
            audio: s.audio.is_some(),
            cover: false,
            limit_mb: 0,
            fps_cap: 0,
        }
    }
    pub fn copy(self) -> bool {
        self.encoding == Encoding::Auto && (!self.video || self.scale == 100)
    }
    pub fn mode(self) -> &'static str {
        if !self.video {
            "Audio only"
        } else if self.copy() {
            "Lossless cut"
        } else if self.encoding == Encoding::Archive {
            "Lossless archive"
        } else if self.scale < 100 {
            "Resize & encode"
        } else {
            "Exact cut"
        }
    }
    pub fn set_scale(&mut self, value: u8) {
        self.scale = value.clamp(25, 100);
        if self.scale < 100 && self.encoding == Encoding::Archive {
            self.encoding = Encoding::Auto;
        }
    }
    pub fn set_encoding(&mut self, encoding: Encoding) {
        self.encoding = encoding;
        if encoding != Encoding::Encode {
            self.fps_cap = 0;
            self.limit_mb = 0;
        }
        if encoding == Encoding::Archive {
            self.scale = 100;
        }
    }
    pub fn dimensions(self, src: &Source) -> (usize, usize) {
        if self.copy() || self.encoding == Encoding::Archive {
            return (src.width, src.height);
        }
        scaled_size(src.width, src.height, self.scale)
    }
    pub fn size_limit(self) -> Option<u64> {
        (self.video && self.encoding == Encoding::Encode && self.limit_mb > 0)
            .then_some(u64::from(self.limit_mb) * 1_000_000)
    }
    pub fn audio_kbps(self) -> u32 {
        if self.size_limit().is_some() {
            160
        } else {
            256
        }
    }
    pub fn bitrate(self, seconds: f64) -> Option<u32> {
        let bytes = self.size_limit()?;
        // Leave room for muxing, audio packets and encoder rate-control variance.
        let available = (bytes as f64 * 0.90 * 8. / seconds / 1000.) as u32;
        let audio = if self.audio { self.audio_kbps() } else { 0 };
        Some(available.saturating_sub(audio).min(65000))
    }
    pub fn supports_cover(self, s: &Source) -> bool {
        self.video && s.cover.is_some() && matches!(self.extension(s), "mp4" | "mov")
    }
    pub fn extension(self, s: &Source) -> &'static str {
        if !self.video {
            return match self.encoding {
                Encoding::Archive => "flac",
                Encoding::Auto => match s.audio.as_deref() {
                    Some("aac" | "alac") => "m4a",
                    Some("mp3") => "mp3",
                    Some("flac") => "flac",
                    Some("opus") => "opus",
                    Some("vorbis") => "ogg",
                    _ => "mka",
                },
                Encoding::Encode => "m4a",
            };
        }
        if self.copy() {
            return match s
                .path
                .extension()
                .unwrap_or_default()
                .to_string_lossy()
                .to_ascii_lowercase()
                .as_str()
            {
                "mp4" | "m4v" => "mp4",
                "mov" => "mov",
                "webm" => "webm",
                _ => "mkv",
            };
        }
        if self.encoding == Encoding::Archive {
            "mkv"
        } else {
            "mp4"
        }
    }
}

// H.264 4:2:0 needs even dimensions. Round once for both the UI and FFmpeg.
fn scaled_size(width: usize, height: usize, percent: u8) -> (usize, usize) {
    let even = |v: usize| ((v * usize::from(percent) + 100) / 200).max(1) * 2;
    (even(width), even(height))
}
pub fn time(t: f64) -> String {
    let ms = (t * 1000.).round() as u64;
    let h = ms / 3_600_000;
    let rest = format!(
        "{:02}:{:02}.{:03}",
        ms / 60_000 % 60,
        ms / 1000 % 60,
        ms % 1000
    );
    if h > 0 { format!("{h}:{rest}") } else { rest }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn resolution_scales_landscape_portrait_and_odd_sizes() {
        assert_eq!(scaled_size(1920, 1080, 50), (960, 540));
        assert_eq!(scaled_size(1080, 1920, 75), (810, 1440));
        assert_eq!(scaled_size(2560, 1080, 25), (640, 270));
        assert_eq!(scaled_size(1919, 1079, 33), (634, 356));
        assert_eq!(scaled_size(1, 1, 25), (2, 2));
    }
    #[test]
    fn file_budget_accounts_for_audio_and_container() {
        let mut options = Options {
            encoding: Encoding::Encode,
            scale: 50,
            video: true,
            fps_cap: 0,
            audio: true,
            cover: false,
            limit_mb: 10,
        };
        assert_eq!(options.bitrate(30.), Some(2240));
        options.audio = false;
        assert_eq!(options.bitrate(30.), Some(2400));
        options.limit_mb = 0;
        assert_eq!(options.bitrate(30.), None);
    }
    #[test]
    fn updating_a_single_edge_preserves_the_other_when_possible() {
        let mut range = Range::new(10.);
        range.set_end(8.);
        range.set_start(2.);
        assert_eq!(range.len(), 6.);
        range.set_end(1.);
        assert_eq!((range.start, range.end), (0., 1.));
        range.set_start(9.);
        assert_eq!((range.start, range.end), (9., 10.));
    }
    #[test]
    fn two_taps_then_new_clip() {
        let mut r = Range::new(90.);
        r.mark(11.);
        r.mark(13.25);
        assert_eq!(r.len(), 2.25);
        assert!(!r.waiting);
        r.mark(12.);
        r.mark(3.);
        assert_eq!((r.start, r.end), (3., 12.));
    }
    #[test]
    fn identical_taps_do_not_lose_the_mark() {
        let mut r = Range::new(60.);
        r.mark(23.);
        r.mark(23.);
        assert!(r.waiting);
        r.mark(24.);
        assert_eq!(r.len(), 1.);
    }
    #[test]
    fn time_rollover() {
        assert_eq!(time(3599.99999), "1:00:00.000");
    }
}
