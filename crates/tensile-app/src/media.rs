//! Media for attachments: thumbnails (images decoded here, everything else through Quick Look's `qlmanage`), audio
//! waveforms, PDF pages (PDFKit through JavaScript for Automation), durations, and a player for video and audio.
//!
//! Slow work runs on two worker threads; views ask every frame and get `None` until the result is ready (the worker
//! asks for a repaint). The player decodes video with ffmpeg into frames (PPM over a pipe, paced by the wall clock)
//! and plays sound through ffmpeg's AudioToolbox output, so seeking is a restart at the new position. Without ffmpeg
//! audio plays with macOS `afplay` from the start, and video offers QuickTime Player.
use eframe::egui::{self, ColorImage, TextureHandle};
use std::sync::LazyLock as Lazy;
use parking_lot::Mutex;
use std::any::Any;
use std::collections::HashMap;
use std::io::{BufRead, BufReader};
use std::path::{Path, PathBuf};
use std::process::{Child, Command, Stdio};
use std::sync::mpsc::{sync_channel, Receiver, Sender};
use std::sync::Arc;
use std::time::{Duration, Instant};
use tensile_core::model::AttachmentKind;

pub fn kind(p: &Path) -> AttachmentKind { tensile_core::attachments::kind(p) }

pub fn ffmpeg() -> Option<String> {
    static F: Lazy<Option<String>> = Lazy::new(|| tensile_core::shell::which("ffmpeg"));
    F.clone()
}

// MARK: background results

enum Slot { Pending, Done(Arc<dyn Any + Send + Sync>) }
type Job = Box<dyn FnOnce() + Send>;

static SLOTS: Lazy<Mutex<HashMap<String, Slot>>> = Lazy::new(Default::default);
static QUEUE: Lazy<Mutex<Sender<Job>>> = Lazy::new(|| {
    let (tx, rx) = std::sync::mpsc::channel::<Job>();
    let rx = Arc::new(Mutex::new(rx));
    for i in 0..2 {
        let rx = rx.clone();
        let _ = std::thread::Builder::new().name(format!("media-{i}")).spawn(move || loop {
            let job = { let r = rx.lock(); r.recv() };
            match job { Ok(j) => j(), Err(_) => return }
        });
    }
    Mutex::new(tx)
});

/// The value for `key`, computing it once in the background. `None` while it is being computed.
pub fn compute<T: Clone + Send + Sync + 'static>(ctx: &egui::Context, key: &str, f: impl FnOnce() -> T + Send + 'static) -> Option<T> {
    {
        let mut slots = SLOTS.lock();
        match slots.get(key) {
            Some(Slot::Done(v)) => return v.downcast_ref::<T>().cloned(),
            Some(Slot::Pending) => return None,
            None => { slots.insert(key.to_string(), Slot::Pending); }
        }
    }
    let (key, ctx) = (key.to_string(), ctx.clone());
    let job: Job = Box::new(move || {
        let v = f();
        SLOTS.lock().insert(key, Slot::Done(Arc::new(v)));
        ctx.request_repaint();
    });
    let _ = QUEUE.lock().send(job);
    None
}

/// Forgets a computed value so the next ask computes it again.
pub fn forget(key: &str) { SLOTS.lock().remove(key); }

fn stamp(p: &Path) -> String {
    let m = std::fs::metadata(p).ok();
    let t = m.as_ref().and_then(|m| m.modified().ok()).and_then(|t| t.duration_since(std::time::UNIX_EPOCH).ok()).map(|d| d.as_secs()).unwrap_or(0);
    format!("{}:{}:{}", p.display(), m.map(|m| m.len()).unwrap_or(0), t)
}

fn tmp(ext: &str) -> PathBuf { std::env::temp_dir().join(format!("tensile-media-{}.{ext}", uuid_like())) }
fn uuid_like() -> String {
    use std::sync::atomic::{AtomicU64, Ordering};
    static N: AtomicU64 = AtomicU64::new(0);
    format!("{}-{}", std::process::id(), N.fetch_add(1, Ordering::Relaxed))
}

// MARK: images

pub fn decode(p: &Path, max_px: u32) -> Option<ColorImage> {
    let img = image::open(p).ok()?;
    let img = if img.width().max(img.height()) > max_px { img.thumbnail(max_px, max_px) } else { img };
    let rgba = img.to_rgba8();
    Some(ColorImage::from_rgba_unmultiplied([rgba.width() as usize, rgba.height() as usize], rgba.as_raw()))
}

fn decodable(p: &Path) -> bool {
    matches!(p.extension().map(|e| e.to_string_lossy().to_lowercase()).as_deref(), Some("png" | "jpg" | "jpeg" | "gif" | "webp" | "bmp" | "tif" | "tiff"))
}

/// Any image macOS can read (HEIC, RAW…) via `sips`, else Quick Look.
fn image_any(p: &Path, max_px: u32) -> Option<ColorImage> {
    if decodable(p) { if let Some(i) = decode(p, max_px) { return Some(i); } }
    let out = tmp("png");
    let ok = Command::new("/usr/bin/sips").args(["-Z", &max_px.to_string(), "-s", "format", "png"]).arg(p).arg("--out").arg(&out)
        .stdin(Stdio::null()).stdout(Stdio::null()).stderr(Stdio::null()).status().map(|s| s.success()).unwrap_or(false);
    let img = if ok { decode(&out, max_px) } else { None };
    let _ = std::fs::remove_file(&out);
    img.or_else(|| quicklook(p, max_px))
}

/// Quick Look's thumbnail (first page of documents, a frame of videos, text rendered as a page).
pub fn quicklook(p: &Path, max_px: u32) -> Option<ColorImage> {
    let dir = tmp("ql");
    std::fs::create_dir_all(&dir).ok()?;
    let _ = Command::new("/usr/bin/qlmanage").args(["-t", "-s", &max_px.to_string(), "-o"]).arg(&dir).arg(p)
        .stdin(Stdio::null()).stdout(Stdio::null()).stderr(Stdio::null()).status();
    let png = std::fs::read_dir(&dir).ok()?.filter_map(|e| e.ok().map(|e| e.path())).find(|f| f.extension().is_some_and(|e| e == "png"));
    let img = png.and_then(|f| decode(&f, max_px));
    let _ = std::fs::remove_dir_all(&dir);
    img
}

/// One video frame at `at` seconds, via ffmpeg (Quick Look as a fallback).
pub fn video_frame(p: &Path, at: f64, max_px: u32) -> Option<ColorImage> {
    if let Some(ff) = ffmpeg() {
        let out = Command::new(ff).args(["-hide_banner", "-loglevel", "error", "-ss", &format!("{at:.3}"), "-i"]).arg(p)
            .args(["-frames:v", "1", "-vf", &format!("scale='min({max_px},iw)':-2"), "-f", "image2pipe", "-vcodec", "ppm", "-"])
            .stdin(Stdio::null()).stderr(Stdio::null()).output().ok()?;
        if let Some(img) = parse_ppm(&mut &out.stdout[..]) { return Some(img); }
    }
    quicklook(p, max_px)
}

/// Texture for an image computed in the background (cached per key for the app's life).
pub fn texture(ctx: &egui::Context, key: &str, f: impl FnOnce() -> Option<ColorImage> + Send + 'static) -> Option<Result<TextureHandle, ()>> {
    let id = egui::Id::new(("media-tex", key));
    if let Some(t) = ctx.data(|d| d.get_temp::<Result<TextureHandle, ()>>(id)) { return Some(t); }
    let img = compute(ctx, key, move || f().map(Arc::new))?;
    let t = match img {
        Some(img) => Ok(ctx.load_texture(key, (*img).clone(), egui::TextureOptions::LINEAR)),
        None => Err(()),
    };
    forget(key); // the texture now holds the pixels
    ctx.data_mut(|d| d.insert_temp(id, t.clone()));
    Some(t)
}

/// A preview picture for any attachment: the image itself, a video frame, or Quick Look's page.
pub fn thumbnail(ctx: &egui::Context, p: &Path, max_px: u32) -> Option<Result<TextureHandle, ()>> {
    let key = format!("thumb:{max_px}:{}", stamp(p));
    let p = p.to_path_buf();
    texture(ctx, &key, move || match kind(&p) {
        AttachmentKind::Image => image_any(&p, max_px),
        AttachmentKind::Video => video_frame(&p, 0.5, max_px).or_else(|| video_frame(&p, 0.0, max_px)),
        AttachmentKind::Audio => None,
        _ => quicklook(&p, max_px),
    })
}

/// The full image for the viewer (at most 2400 px on its long side).
pub fn full_image(ctx: &egui::Context, p: &Path) -> Option<Result<TextureHandle, ()>> {
    let key = format!("full:{}", stamp(p));
    let p = p.to_path_buf();
    texture(ctx, &key, move || image_any(&p, 2400))
}

/// Pixel size of an image file (without decoding the whole thing).
pub fn image_size(p: &Path) -> Option<(u32, u32)> { image::image_dimensions(p).ok() }

/// How long a failed avatar fetch waits before trying again.
const AVATAR_RETRY: Duration = if cfg!(test) { Duration::from_millis(200) } else { Duration::from_secs(30) };

/// A small round-trip-cached texture for a remote image (the GitHub avatar shown in the sidebar and Cloud connect).
/// `rt` must be the app's own tokio runtime — this blocks on it from a plain worker thread, never from inside the
/// runtime itself, so it can't deadlock or panic with "cannot start a runtime from within a runtime".
/// A failure is tried again after `AVATAR_RETRY`: one missed fetch at launch must not hide the photo until the app quits.
pub fn avatar(ctx: &egui::Context, rt: &Arc<tokio::runtime::Runtime>, url: &str) -> Option<Result<TextureHandle, ()>> {
    let key = format!("avatar:{url}");
    let (url, rt) = (url.to_string(), rt.clone());
    let tex = texture(ctx, &key, move || {
        let bytes = rt.block_on(async {
            let resp = reqwest::Client::new().get(&url).timeout(Duration::from_secs(10)).send().await.ok()?;
            if !resp.status().is_success() { return None; }
            resp.bytes().await.ok()
        })?;
        let img = image::load_from_memory(&bytes).ok()?;
        let img = if img.width().max(img.height()) > 128 { img.thumbnail(128, 128) } else { img };
        let rgba = img.to_rgba8();
        Some(ColorImage::from_rgba_unmultiplied([rgba.width() as usize, rgba.height() as usize], rgba.as_raw()))
    });
    if let Some(Err(())) = tex {
        let retry = egui::Id::new(("avatar-retry", key.as_str()));
        let due = ctx.data_mut(|d| *d.get_temp_mut_or_insert_with(retry, || Instant::now() + AVATAR_RETRY));
        let left = due.saturating_duration_since(Instant::now());
        if left.is_zero() {
            ctx.data_mut(|d| { d.remove::<Instant>(retry); d.remove::<Result<TextureHandle, ()>>(egui::Id::new(("media-tex", key.as_str()))); });
        }
        ctx.request_repaint_after(left);
    }
    tex
}

// MARK: audio and video facts

/// Length in seconds.
pub fn duration(ctx: &egui::Context, p: &Path) -> Option<f64> {
    let key = format!("dur:{}", stamp(p));
    let p = p.to_string_lossy().to_string();
    compute(ctx, &key, move || tensile_core::attachments::duration(&p)).flatten()
}

/// Loudness peaks (0…1) in `bins` slices, for the audio waveform.
pub fn waveform(ctx: &egui::Context, p: &Path, bins: usize) -> Option<Arc<Vec<f32>>> {
    let key = format!("wave:{bins}:{}", stamp(p));
    let p = p.to_path_buf();
    compute(ctx, &key, move || Arc::new(peaks(&p, bins).unwrap_or_default()))
}

fn peaks(p: &Path, bins: usize) -> Option<Vec<f32>> {
    let pcm: Vec<u8> = if let Some(ff) = ffmpeg() {
        Command::new(ff).args(["-hide_banner", "-loglevel", "error", "-i"]).arg(p).args(["-vn", "-ac", "1", "-ar", "4000", "-f", "s16le", "-"])
            .stdin(Stdio::null()).stderr(Stdio::null()).output().ok()?.stdout
    } else {
        // macOS's own converter: a 4 kHz mono WAV, then its data chunk.
        let out = tmp("wav");
        let ok = Command::new("/usr/bin/afconvert").args(["-f", "WAVE", "-d", "LEI16@4000", "-c", "1"]).arg(p).arg(&out)
            .stdin(Stdio::null()).stdout(Stdio::null()).stderr(Stdio::null()).status().map(|s| s.success()).unwrap_or(false);
        let data = if ok { std::fs::read(&out).ok() } else { None };
        let _ = std::fs::remove_file(&out);
        let data = data?;
        let at = data.windows(4).position(|w| w == b"data")? + 8;
        data[at.min(data.len())..].to_vec()
    };
    let samples: Vec<f32> = pcm.chunks_exact(2).map(|c| (i16::from_le_bytes([c[0], c[1]]) as f32 / 32768.0).abs()).collect();
    if samples.is_empty() { return None; }
    let per = (samples.len() as f32 / bins as f32).max(1.0);
    let mut out: Vec<f32> = (0..bins).map(|i| {
        let a = (i as f32 * per) as usize;
        let b = (((i + 1) as f32 * per) as usize).min(samples.len()).max(a + 1).min(samples.len());
        if a >= samples.len() { return 0.0; }
        // RMS reads as loudness better than the raw peak.
        (samples[a..b].iter().map(|x| x * x).sum::<f32>() / (b - a) as f32).sqrt()
    }).collect();
    let max = out.iter().cloned().fold(0.0f32, f32::max).max(1e-4);
    for v in &mut out { *v = (*v / max).powf(0.7); }
    Some(out)
}

/// PDF pages rendered to PNG files (first 40), and the document's page count.
pub fn pdf_pages(ctx: &egui::Context, p: &Path) -> Option<(Vec<PathBuf>, usize)> {
    let key = format!("pdf:{}", stamp(p));
    let p = p.to_path_buf();
    compute(ctx, &key, move || {
        let dir = tensile_core::paths::cache_dir().join("pdf-pages").join(format!("{:016x}", tensile_core::text::fnv1a64(stamp(&p).as_bytes())));
        let _ = std::fs::create_dir_all(&dir);
        let script = dir.join("pages.js");
        let _ = std::fs::write(&script, include_str!("../assets/pdfpages.js"));
        let out = Command::new("/usr/bin/osascript").arg("-l").arg("JavaScript").arg(&script).arg(&p).arg(&dir).args(["40", "1400"])
            .stdin(Stdio::null()).stderr(Stdio::null()).output().ok();
        let count = out.and_then(|o| String::from_utf8_lossy(&o.stdout).trim().parse::<usize>().ok()).unwrap_or(0);
        let mut pages: Vec<PathBuf> = (1..=count.min(40)).map(|i| dir.join(format!("page-{i}.png"))).filter(|f| f.is_file()).collect();
        pages.sort_by_key(|f| f.file_stem().and_then(|s| s.to_string_lossy().trim_start_matches("page-").parse::<usize>().ok()).unwrap_or(0));
        (pages, count)
    })
}

/// Text for the viewer: MarkItDown's Markdown when it made one, else what Tensile extracts.
pub fn document_text(ctx: &egui::Context, p: &Path) -> Option<Option<String>> {
    let key = format!("text:{}", stamp(p));
    let p = p.to_path_buf();
    compute(ctx, &key, move || {
        if let Some(md) = tensile_core::markdown::cached(&p).or_else(|| Some(tensile_core::attachments::markdown_path(&p.to_string_lossy())).filter(|m| m.is_file())) {
            if let Ok(t) = std::fs::read_to_string(md) { if !t.trim().is_empty() { return Some(t); } }
        }
        let a = tensile_core::model::Attachment { name: String::new(), path: p.to_string_lossy().to_string(), kind: kind(&p), bytes: 0 };
        tensile_core::attachments::extract_text(&a, 200_000)
    })
}

pub fn fmt_time(s: f64) -> String {
    let s = s.max(0.0).round() as i64;
    if s >= 3600 { format!("{}:{:02}:{:02}", s / 3600, (s % 3600) / 60, s % 60) } else { format!("{}:{:02}", s / 60, s % 60) }
}

// MARK: player

struct Frame { pts: f64, img: ColorImage }

/// Plays a video or audio file. Owned by the viewer; dropping it stops playback.
pub struct Player {
    pub path: PathBuf,
    pub video: bool,
    pub duration: Option<f64>,
    /// Position when playback last started (or the paused position).
    pos: f64,
    started: Option<Instant>,
    pub muted: bool,
    children: Vec<Child>,
    frames: Option<Receiver<Frame>>,
    pending: Option<Frame>,
    pub texture: Option<TextureHandle>,
    poster_for: Option<f64>,
    poster_rx: Option<Receiver<ColorImage>>,
    pub error: Option<String>,
}

impl Player {
    pub fn new(path: PathBuf) -> Player {
        let video = kind(&path) == AttachmentKind::Video;
        Player { path, video, duration: None, pos: 0.0, started: None, muted: false, children: vec![], frames: None, pending: None, texture: None,
                 poster_for: None, poster_rx: None, error: None }
    }

    pub fn playing(&self) -> bool { self.started.is_some() }

    pub fn position(&self) -> f64 {
        let p = self.pos + self.started.map(|s| s.elapsed().as_secs_f64()).unwrap_or(0.0);
        self.duration.map(|d| p.min(d)).unwrap_or(p)
    }

    pub fn toggle(&mut self) { if self.playing() { self.pause() } else { self.play() } }

    pub fn play(&mut self) {
        if self.playing() { return; }
        if self.duration.is_some_and(|d| self.pos >= d - 0.05) { self.pos = 0.0; }
        self.error = None;
        let Some(ff) = ffmpeg() else {
            if self.video { self.error = Some("Playing video in Tensile needs ffmpeg (brew install ffmpeg). Open it in QuickTime Player instead.".into()); return; }
            // afplay can't start in the middle: play from the start.
            self.pos = 0.0;
            match Command::new("/usr/bin/afplay").arg(&self.path).stdin(Stdio::null()).stdout(Stdio::null()).stderr(Stdio::null()).spawn() {
                Ok(c) => { self.children.push(c); self.started = Some(Instant::now()); }
                Err(e) => self.error = Some(e.to_string()),
            }
            return;
        };
        let at = format!("{:.3}", self.pos);
        if !self.muted {
            let sound = Command::new(&ff).args(["-hide_banner", "-loglevel", "error", "-nostdin", "-ss", &at, "-i"]).arg(&self.path)
                .args(["-vn", "-f", "audiotoolbox", "-"]).stdin(Stdio::null()).stdout(Stdio::null()).stderr(Stdio::null()).spawn();
            if let Ok(c) = sound { self.children.push(c); }
        }
        if self.video {
            let child = Command::new(&ff).args(["-hide_banner", "-loglevel", "error", "-nostdin", "-ss", &at, "-i"]).arg(&self.path)
                .args(["-an", "-vf", "fps=30,scale='min(1600,iw)':-2", "-f", "image2pipe", "-vcodec", "ppm", "-"])
                .stdin(Stdio::null()).stdout(Stdio::piped()).stderr(Stdio::null()).spawn();
            match child {
                Ok(mut c) => {
                    let out = c.stdout.take();
                    self.children.push(c);
                    let (tx, rx) = sync_channel::<Frame>(6);
                    let start = self.pos;
                    if let Some(out) = out {
                        std::thread::spawn(move || {
                            let mut r = BufReader::with_capacity(1 << 20, out);
                            let mut n = 0u64;
                            while let Some(img) = parse_ppm(&mut r) {
                                if tx.send(Frame { pts: start + n as f64 / 30.0, img }).is_err() { return; }
                                n += 1;
                            }
                        });
                    }
                    self.frames = Some(rx);
                    self.pending = None;
                }
                Err(e) => { self.error = Some(e.to_string()); self.stop_children(); return; }
            }
        }
        self.started = Some(Instant::now());
    }

    pub fn pause(&mut self) {
        if let Some(s) = self.started.take() { self.pos += s.elapsed().as_secs_f64(); }
        if let Some(d) = self.duration { self.pos = self.pos.min(d); }
        self.stop_children();
    }

    pub fn seek(&mut self, to: f64) {
        let was = self.playing();
        self.pause();
        self.pos = to.max(0.0);
        if let Some(d) = self.duration { self.pos = self.pos.min(d); }
        self.poster_for = None;
        if was { self.play(); }
    }

    pub fn set_muted(&mut self, m: bool) {
        if self.muted == m { return; }
        self.muted = m;
        if self.playing() { let p = self.position(); self.seek(p); }
    }

    fn stop_children(&mut self) {
        for mut c in self.children.drain(..) { let _ = c.kill(); let _ = c.wait(); }
        self.frames = None;
        self.pending = None;
    }

    /// Advances playback: shows the frame due now, ends at the end. Call every frame while visible.
    pub fn tick(&mut self, ctx: &egui::Context) {
        if self.duration.is_none() { self.duration = duration(ctx, &self.path); }
        if let Some(st) = self.started {
            let now = self.pos + st.elapsed().as_secs_f64();
            if let Some(d) = self.duration { if now >= d { self.pause(); self.pos = d; } }
            // Sound-only fallback (afplay) ends on its own.
            if self.children.iter_mut().all(|c| matches!(c.try_wait(), Ok(Some(_)))) && !self.children.is_empty() && !self.video { self.pause(); }
            if self.video {
                let mut shown: Option<ColorImage> = None;
                if let Some(rx) = &self.frames {
                    loop {
                        if self.pending.is_none() { self.pending = rx.try_recv().ok(); }
                        match &self.pending {
                            Some(f) if f.pts <= now + 0.01 => { shown = self.pending.take().map(|f| f.img); }
                            _ => break,
                        }
                    }
                }
                if let Some(img) = shown { self.upload(ctx, img); }
            }
            ctx.request_repaint_after(Duration::from_millis(12));
        } else if self.video && self.poster_for != Some(self.pos) {
            // Paused: show the frame at the current position.
            if self.poster_rx.is_none() {
                let (tx, rx) = sync_channel(1);
                let (p, at) = (self.path.clone(), self.pos);
                let c = ctx.clone();
                std::thread::spawn(move || { if let Some(img) = video_frame(&p, at, 1600) { let _ = tx.send(img); c.request_repaint(); } });
                self.poster_rx = Some(rx);
                self.poster_for = Some(self.pos);
            }
        }
        if let Some(rx) = &self.poster_rx {
            if let Ok(img) = rx.try_recv() { self.poster_rx = None; self.upload(ctx, img); }
        }
    }

    fn upload(&mut self, ctx: &egui::Context, img: ColorImage) {
        match &mut self.texture {
            Some(t) if t.size() == img.size => t.set(img, egui::TextureOptions::LINEAR),
            _ => self.texture = Some(ctx.load_texture(format!("player-{}", self.path.display()), img, egui::TextureOptions::LINEAR)),
        }
    }
}

impl Drop for Player { fn drop(&mut self) { self.stop_children(); } }

/// Reads one binary PPM (P6) frame.
fn parse_ppm(r: &mut impl BufRead) -> Option<ColorImage> {
    let mut fields: Vec<usize> = Vec::with_capacity(3);
    let mut magic = [0u8; 2];
    r.read_exact(&mut magic).ok()?;
    if &magic != b"P6" { return None; }
    while fields.len() < 3 {
        let mut tok = Vec::new();
        loop {
            let mut b = [0u8; 1];
            r.read_exact(&mut b).ok()?;
            if b[0] == b'#' { let mut line = String::new(); r.read_line(&mut line).ok()?; continue; }
            if b[0].is_ascii_whitespace() { if tok.is_empty() { continue; } else { break; } }
            tok.push(b[0]);
        }
        fields.push(std::str::from_utf8(&tok).ok()?.parse().ok()?);
    }
    let (w, h) = (fields[0], fields[1]);
    if w == 0 || h == 0 || w > 8192 || h > 8192 { return None; }
    let mut rgb = vec![0u8; w * h * 3];
    r.read_exact(&mut rgb).ok()?;
    Some(ColorImage::from_rgb([w, h], &rgb))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn ppm_frames_parse_back_to_back() {
        let mut data = b"P6\n2 1\n255\n".to_vec();
        data.extend([255, 0, 0, 0, 255, 0]);
        data.extend(b"P6 1 1 255\n");
        data.extend([1, 2, 3]);
        let mut r = BufReader::new(&data[..]);
        let a = parse_ppm(&mut r).unwrap();
        assert_eq!(a.size, [2, 1]);
        assert_eq!(a.pixels[1], egui::Color32::from_rgb(0, 255, 0));
        let b = parse_ppm(&mut r).unwrap();
        assert_eq!(b.pixels[0], egui::Color32::from_rgb(1, 2, 3));
        assert!(parse_ppm(&mut r).is_none());
    }

    #[test]
    fn a_failed_avatar_fetch_is_tried_again() {
        use std::io::{Read, Write};
        let png = include_bytes!("../assets/logos/github.png");
        let server = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
        let url = format!("http://{}/a", server.local_addr().unwrap());
        std::thread::spawn(move || for (status, body) in [("503 Unavailable", &b""[..]), ("200 OK", &png[..])] {
            let (mut sock, _) = server.accept().unwrap();
            let _ = sock.read(&mut [0u8; 4096]);
            let _ = write!(sock, "HTTP/1.1 {status}\r\ncontent-length: {}\r\nconnection: close\r\n\r\n", body.len());
            let _ = sock.write_all(body);
        });
        let rt = Arc::new(tokio::runtime::Builder::new_multi_thread().enable_all().build().unwrap());
        let ctx = egui::Context::default();
        let (start, mut failed) = (Instant::now(), false);
        while start.elapsed() < Duration::from_secs(10) {
            match avatar(&ctx, &rt, &url) {
                Some(Ok(_)) => { assert!(failed, "the first answer was a 503"); return; }
                Some(Err(())) => failed = true,
                None => {}
            }
            std::thread::sleep(Duration::from_millis(10));
        }
        panic!("the photo never loaded (first fetch failed: {failed})");
    }

    #[test]
    fn real_media_with_ffmpeg() {
        let Some(ff) = ffmpeg() else { return };
        let dir = std::env::temp_dir().join(format!("tensile-media-test-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let mp4 = dir.join("clip.mp4");
        let mp3 = dir.join("tone.mp3");
        let ok = |c: &mut Command| c.stdin(Stdio::null()).stdout(Stdio::null()).stderr(Stdio::null()).status().unwrap().success();
        assert!(ok(Command::new(&ff).args(["-y", "-f", "lavfi", "-i", "testsrc=duration=2:size=320x240:rate=10", "-pix_fmt", "yuv420p"]).arg(&mp4)));
        assert!(ok(Command::new(&ff).args(["-y", "-f", "lavfi", "-i", "sine=frequency=440:duration=2"]).arg(&mp3)));
        let f = video_frame(&mp4, 0.5, 200).unwrap();
        assert_eq!(f.size, [200, 150], "scaled to the requested width");
        let w = peaks(&mp3, 50).unwrap();
        assert_eq!(w.len(), 50);
        assert!(w.iter().cloned().fold(0.0, f32::max) > 0.99, "normalised");
        assert!(tensile_core::attachments::duration(&mp3.to_string_lossy()).is_some_and(|d| (d - 2.0).abs() < 0.2));
        let _ = std::fs::remove_dir_all(&dir);
    }
}
