//! Short clips are decoded once in the background. Store compact RGB previews
//! in RAM and reuse a single texture for the frame under the pointer.
use super::*;
use egui::{TextureHandle, TextureId, TextureOptions};

const BUDGET: usize = 96 * 1024 * 1024;
const BATCH: usize = 8;

#[derive(Clone, Copy)]
pub struct Plan {
    size: [usize; 2],
    rate: f64,
    count: usize,
}
impl Plan {
    pub fn new(source: &Source) -> Option<Self> {
        Self::fit(source.duration, source.fps, source.width, source.height)
    }
    fn fit(seconds: f64, fps: f64, w: usize, h: usize) -> Option<Self> {
        // Avoid a full decode of long or very high resolution recordings.
        if !(0.05..=60.).contains(&seconds)
            || w == 0
            || h == 0
            || seconds * fps.max(30.) * w as f64 * h as f64 > 9e9
        {
            return None;
        }
        let rate = if fps > 0. { fps.min(60.) } else { 30. };
        let count = ((seconds * rate).ceil() as usize).clamp(12, 600);
        let pixels = (BUDGET / (3 * count)) as f64;
        let scale = (pixels / (w as f64 * h as f64))
            .sqrt()
            .min(640. / w as f64)
            .min(480. / h as f64)
            .min(1.);
        let size = [(w as f64 * scale) as usize, (h as f64 * scale) as usize];
        if size.contains(&0) {
            return None;
        }
        Some(Self {
            size,
            rate: rate.min(count as f64 / seconds),
            count,
        })
    }
    fn index(self, at: f64) -> usize {
        // Approximate the player's exact-seek tolerance near a frame boundary.
        // This only selects a preview. The edit timestamp stays untouched.
        (((at - 0.005) * self.rate).ceil() as usize).min(self.count - 1)
    }
    // The filmstrip and scrub cache share the decode. Publish in batches
    // to keep the event loop quiet while the user isn't scrubbing.
    pub(super) fn decode(
        self,
        source: &Source,
        cancel: &AtomicBool,
        send: &dyn Fn(Message),
    ) -> bool {
        let [w, h] = self.size;
        let filter = format!(
            "fps={:.10}:round=near,scale={w}:{h}:flags=fast_bilinear,setsar=1",
            self.rate
        );
        let Ok(mut cmd) = ffmpeg() else { return false };
        let Ok(mut child) = cmd
            .args(["-filter_threads", "2", "-threads", "8", "-i"])
            .arg(&source.path)
            .args([
                "-map",
                &format!("0:{}", source.video),
                "-an",
                "-sn",
                "-vf",
                &filter,
                "-frames:v",
                &self.count.to_string(),
                "-pix_fmt",
                "rgb24",
                "-f",
                "rawvideo",
                "pipe:1",
            ])
            .stderr(Stdio::null())
            .stdout(Stdio::piped())
            .spawn()
        else {
            return false;
        };
        let mut output = child.stdout.take().unwrap();
        let mut batch = Vec::with_capacity(BATCH);
        let mut thumbnail = 0;
        for n in 0..self.count {
            if cancel.load(Ordering::Acquire) {
                let _ = child.kill();
                break;
            }
            let mut buf = vec![0; w * h * 3].into_boxed_slice();
            if output.read_exact(&mut buf).is_err() {
                break;
            }
            while thumbnail < 12
                && n >= self.index(source.duration * (thumbnail as f64 + 0.5) / 12.)
            {
                send(Message::Thumb(
                    thumbnail,
                    ColorImage::from_rgb(self.size, &buf),
                ));
                thumbnail += 1;
            }
            batch.push(buf);
            if batch.len() == BATCH {
                send(Message::Samples(std::mem::replace(
                    &mut batch,
                    Vec::with_capacity(BATCH),
                )));
            }
        }
        drop(output);
        let _ = child.wait();
        if !batch.is_empty() {
            send(Message::Samples(batch));
        }
        thumbnail == 12
    }
}
#[derive(Default)]
pub struct Cache {
    plan: Option<Plan>,
    frames: Vec<Box<[u8]>>,
    texture: Option<(usize, TextureHandle)>,
}
impl Cache {
    pub fn new(plan: Option<Plan>) -> Self {
        Self {
            plan,
            ..Default::default()
        }
    }
    pub fn append(&mut self, batch: Vec<Box<[u8]>>) {
        self.frames.extend(batch);
    }
    fn sample(&self, at: f64) -> Option<usize> {
        let index = self.plan?.index(at);
        // fps may round off the final partial sample.
        (index < self.frames.len())
            .then_some(index)
            .or_else(|| (index > 0 && index == self.frames.len()).then(|| index - 1))
    }
    pub fn ready(&self, at: f64) -> bool {
        self.sample(at).is_some()
    }
    pub fn image(&mut self, ctx: &egui::Context, at: f64) -> Option<TextureId> {
        let index = self.sample(at)?;
        if let Some((old, handle)) = &self.texture
            && *old == index
        {
            return Some(handle.id());
        }
        let image = ColorImage::from_rgb(self.plan?.size, &self.frames[index]);
        let (_, tex) = match &mut self.texture {
            Some(entry) => {
                entry.0 = index;
                entry.1.set(image, TextureOptions::LINEAR);
                entry
            }
            None => self.texture.insert((
                index,
                ctx.load_texture("scrub", image, TextureOptions::LINEAR),
            )),
        };
        Some(tex.id())
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn short_ultrawide_is_cached_at_source_rate() {
        let p = Plan::fit(287. / 60., 60., 2560, 1080).unwrap();
        assert_eq!(p.rate, 60.);
        assert_eq!(p.index(1.511), 91);
        assert_eq!(p.index(1.5), 90);
        assert_eq!(p.index(1.502), 90);
        assert_eq!(p.index(1.507), 91);
        assert_eq!(p.index(287. / 60.), 286);
        assert_eq!(p.index(0.), 0);
    }
    #[test]
    fn cache_bounds_and_long_video_fallback() {
        for (duration, fps, w, h) in [
            (5., 60., 3840, 2160),
            (12., 60., 1080, 1920),
            (60., 30., 1280, 720),
        ] {
            let p = Plan::fit(duration, fps, w, h).unwrap();
            assert!(p.size[0] * p.size[1] * 3 * p.count <= BUDGET);
        }
        assert!(Plan::fit(7200., 60., 1920, 1080).is_none());
        let mut cache = Cache::new(Plan::fit(5., 60., 1920, 1080));
        assert!(!cache.ready(0.));
        cache.append(vec![Box::new([])]);
        assert!(cache.ready(0.));
        assert!(!cache.ready(2.));
    }
}
