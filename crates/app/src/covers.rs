//! Cover images at the sizes they are shown, loaded in the background and forgotten when not needed.

use amadeus_core::{TrackId, cover};
use gpui::{Context, Hsla, RenderImage, hsla};
use image::{DynamicImage, Frame, RgbaImage, imageops::FilterType};
use std::collections::HashMap;
use std::collections::hash_map::DefaultHasher;
use std::hash::{Hash, Hasher};
use std::path::{Path, PathBuf};
use std::sync::Arc;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Size {
    Tile,
    Full,
    /// Blurred and darkened once when the track changes. GPUI can't blur while drawing.
    Backdrop,
}

#[derive(Clone)]
pub struct Cover {
    pub image: Arc<RenderImage>,
    pub tint: Hsla,
}

enum Slot {
    Loading,
    None,
    Ready(Cover),
}

type Key = (TrackId, Size);

pub struct Covers {
    dir: PathBuf,
    slots: HashMap<Key, (u64, Slot)>,
    waiting: Vec<(Key, Vec<PathBuf>)>,
    running: usize,
    clock: u64,
}

const AT_ONCE: usize = 4;
/// About 100 MB of tiles.
const KEEP: usize = 400;

pub fn plain_tint() -> Hsla {
    hsla(0.0, 0.0, 0.82, 1.0)
}

impl Covers {
    pub fn new(dir: PathBuf) -> Self {
        let _ = std::fs::create_dir_all(&dir);
        Self { dir, slots: HashMap::new(), waiting: Vec::new(), running: 0, clock: 0 }
    }

    /// The cover if it is ready. Otherwise starts loading it, and notifies when it arrives.
    /// `files` are the tracks to look in, best first.
    pub fn get(&mut self, id: TrackId, size: Size, files: impl FnOnce() -> Vec<PathBuf>, cx: &mut Context<Self>) -> Option<Cover> {
        self.clock += 1;
        if let Some((used, slot)) = self.slots.get_mut(&(id, size)) {
            *used = self.clock;
            return match slot {
                Slot::Ready(c) => Some(c.clone()),
                _ => None,
            };
        }
        self.slots.insert((id, size), (self.clock, Slot::Loading));
        self.waiting.push(((id, size), files()));
        self.start(cx);
        None
    }

    fn start(&mut self, cx: &mut Context<Self>) {
        while self.running < AT_ONCE {
            // Newest first, so what is on screen now beats what was scrolled past.
            let Some((key, files)) = self.waiting.pop() else { return };
            self.running += 1;
            let dir = self.dir.clone();
            let work = cx.background_executor().spawn(async move { load(&files, key.1, &dir) });
            cx.spawn(async move |this, cx| {
                let cover = work.await;
                let _ = this.update(cx, |c, cx| {
                    c.running -= 1;
                    c.slots.insert(key, (c.clock, cover.map_or(Slot::None, Slot::Ready)));
                    c.forget_old();
                    c.start(cx);
                    cx.notify();
                });
            })
            .detach();
        }
    }

    fn forget_old(&mut self) {
        if self.slots.len() <= KEEP + KEEP / 4 {
            return;
        }
        let mut ages: Vec<u64> = self.slots.values().map(|s| s.0).collect();
        ages.sort_unstable();
        let oldest_kept = ages[ages.len() - KEEP];
        self.slots.retain(|_, (used, slot)| *used >= oldest_kept || matches!(slot, Slot::Loading));
    }
}

fn load(files: &[PathBuf], size: Size, dir: &Path) -> Option<Cover> {
    let saved = dir.join(format!("{:016x}.jpg", stamp(files.first()?)));
    let tile = || image::open(&saved).ok();
    let original = || files.iter().find_map(|f| image::load_from_memory(&cover::find(f)?).ok());
    let (image, tint) = match size {
        Size::Tile => {
            let t = tile().or_else(|| {
                let t = original()?.resize_to_fill(256, 256, FilterType::Lanczos3).into_rgb8();
                let mut out = std::io::BufWriter::new(std::fs::File::create(&saved).ok()?);
                let _ = image::codecs::jpeg::JpegEncoder::new_with_quality(&mut out, 92).encode_image(&t);
                Some(t.into())
            })?;
            let tint = tint(&t);
            (t, tint)
        }
        Size::Full => {
            let full = original()?;
            let side = full.width().min(full.height()).min(1100);
            (full.resize_to_fill(side, side, FilterType::Lanczos3), plain_tint())
        }
        Size::Backdrop => (backdrop(tile().or_else(original)?), plain_tint()),
    };
    let mut pixels: RgbaImage = image.into_rgba8();
    // GPUI wants blue first.
    pixels.pixels_mut().for_each(|p| p.0.swap(0, 2));
    Some(Cover { image: Arc::new(RenderImage::new(vec![Frame::new(pixels)])), tint })
}

/// Changes when the file does, so a new cover replaces the saved tile.
fn stamp(file: &Path) -> u64 {
    let mut h = DefaultHasher::new();
    file.hash(&mut h);
    if let Ok(m) = std::fs::metadata(file) {
        (m.len(), m.modified().ok()).hash(&mut h);
    }
    h.finish()
}

fn backdrop(cover: DynamicImage) -> DynamicImage {
    let mut out = cover.resize_to_fill(96, 96, FilterType::Triangle).blur(9.0).resize_exact(480, 480, FilterType::CatmullRom).into_rgb8();
    let mean = out.as_raw().iter().map(|c| *c as f32).sum::<f32>() / out.as_raw().len() as f32;
    // Bright covers are darkened more, so white text always reads.
    let darken = (58.0 / mean.max(1.0)).min(0.5);
    let mut noise = 0x9E37_79B9u32;
    for p in out.pixels_mut() {
        noise ^= noise << 13;
        noise ^= noise >> 17;
        noise ^= noise << 5;
        // A touch of noise hides the steps that show in dark, smooth gradients.
        let grain = (noise % 100) as f32 / 100.0 - 0.5;
        for c in &mut p.0 {
            *c = (*c as f32 * darken + 8.0 + grain * 1.6) as u8;
        }
    }
    out.into()
}

/// The cover's strongest colour, made light enough to read on a dark background.
fn tint(cover: &DynamicImage) -> Hsla {
    let mut hues = [(0f32, 0f32, 0f32); 24];
    let small = cover.thumbnail(48, 48).into_rgb8();
    for p in small.pixels() {
        let [r, g, b] = p.0.map(|c| c as f32 / 255.0);
        let (max, min) = (r.max(g).max(b), r.min(g).min(b));
        let chroma = max - min;
        if chroma < 0.12 {
            continue;
        }
        let hue = if max == r { ((g - b) / chroma).rem_euclid(6.0) } else if max == g { (b - r) / chroma + 2.0 } else { (r - g) / chroma + 4.0 } / 6.0;
        let bin = &mut hues[((hue * 24.0) as usize).min(23)];
        bin.0 += chroma;
        bin.1 += hue * chroma;
        bin.2 += chroma * chroma;
    }
    let best = hues.iter().max_by(|a, b| a.0.total_cmp(&b.0)).copied().unwrap_or_default();
    // Too little colour to mean anything, as on a black and white cover.
    if best.0 < small.pixels().len() as f32 * 0.01 {
        return plain_tint();
    }
    hsla(best.1 / best.0, (best.2 / best.0 + 0.25).clamp(0.35, 0.8), 0.72, 1.0)
}
