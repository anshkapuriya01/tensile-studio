//! Video Editing: a workspace of its own inside this window. The editor (`video-editing/`) is a page in a WebKit view that
//! covers the whole window, and a backend with no window (see `web`).
use crate::state::{Section, State};
use std::time::{Duration, Instant};

mod pipe;
#[cfg(target_os = "macos")]
mod web;
#[cfg(not(target_os = "macos"))]
mod web {
    pub fn start(_: *mut std::ffi::c_void, _: u64, _: crate::bridge::Bg) -> Result<(), String> { Err("Video Editing needs a Mac.".into()) }
    pub fn show() {}
    pub fn hide() {}
    pub fn quit() {}
    pub fn attention(_: &str) {}
    pub fn check(_: String, _: std::path::PathBuf) {}
}

/// What the editor tells this window.
pub enum Said {
    /// The page is drawn, still unseen.
    Ready,
    Back,
    Restart,
    /// Agents, exports or downloads are running, or none is.
    Busy(bool),
    /// The backend ended, with a reason if it gave one.
    Gone(Option<String>),
}

#[derive(Clone, Copy, PartialEq, Debug, Default)]
enum Phase {
    #[default] Off,
    /// Asked for, and not there yet: the section's page says so meanwhile.
    Opening(Instant),
    /// The workspace covers the window.
    Open,
}

#[derive(Default)]
pub struct Video {
    phase: Phase,
    started: bool,
    /// Which start of the editor its messages belong to.
    run: u64,
    ready: bool,
    working: bool,
    notice: String,
    /// The section to go back to.
    from: Option<Section>,
    pub error: Option<String>,
}

impl Video {
    pub fn opening(&self) -> bool { matches!(self.phase, Phase::Opening(_)) }
    pub fn is_open(&self) -> bool { self.phase == Phase::Open }
    /// Work that quitting would stop.
    pub fn working(&self) -> bool { self.started && self.working }
    /// Ends the editor. Its videos are on disk as they are edited.
    pub fn quit(&mut self) { web::quit(); self.run += 1; self.started = false; self.ready = false; self.working = false; self.notice.clear(); }
    /// Snapshot checks: runs `js` in the page (what it returns goes to `<to>.txt`), then writes a picture of the page to `<to>.png`.
    pub fn check(&self, js: String, to: std::path::PathBuf) { web::check(js, to); }
}

impl State {
    /// Opens the workspace over this window.
    pub fn open_video(&mut self) {
        if self.video.opening() || self.video.is_open() { return; }
        self.video.error = None;
        if self.section != Section::Video { self.video.from = Some(self.section); }
        self.section = Section::Video;
        self.video.phase = Phase::Opening(Instant::now());
        self.bg.ctx.request_repaint();
    }

    pub(crate) fn video_said(&mut self, run: u64, said: Said) {
        if run != self.video.run { return; }
        match said {
            Said::Ready => self.video.ready = true,
            Said::Busy(b) => self.video.working = b,
            Said::Back => if self.video.is_open() {
                web::hide();
                self.video.phase = Phase::Off;
                if self.section == Section::Video { self.section = self.video.from.take().unwrap_or(Section::Home); }
            },
            Said::Restart => { self.video.quit(); self.video.phase = Phase::Off; self.open_video(); }
            Said::Gone(why) => {
                let showing = self.video.opening() || self.video.is_open();
                self.video.quit();
                if showing { self.video_failed(why.unwrap_or_else(|| "Video Editing stopped. Your videos are saved. Open it again to carry on.".into())); }
            }
        }
    }

    fn video_failed(&mut self, why: String) {
        self.video.phase = Phase::Off;
        self.video.error = Some(why);
        self.section = Section::Video;
    }
}

/// The window's content view, which the workspace goes into.
fn window_view(frame: &eframe::Frame) -> Option<*mut std::ffi::c_void> {
    use raw_window_handle::{HasWindowHandle, RawWindowHandle};
    match frame.window_handle().ok()?.as_raw() { RawWindowHandle::AppKit(h) => Some(h.ns_view.as_ptr()), _ => None }
}

/// Starts the workspace when it was asked for and shows it once it is drawn. Called every frame.
pub fn update(ctx: &eframe::egui::Context, frame: &eframe::Frame, s: &mut State) {
    match s.video.phase {
        Phase::Off => {}
        Phase::Open => {
            // This window's own questions are under the workspace: its Back button says so.
            let notice = if s.control_requests.is_empty() { "" } else { "An agent in Tensile needs your permission" };
            if s.video.notice != notice { s.video.notice = notice.into(); web::attention(notice); }
        }
        Phase::Opening(since) => {
            // Left for another section before it was ready: it stays loaded for next time.
            if s.section != Section::Video { s.video.phase = Phase::Off; return; }
            if !s.video.started {
                s.video.run += 1;
                match window_view(frame).ok_or_else(|| "Video Editing needs a Mac.".to_string()).and_then(|v| web::start(v, s.video.run, s.bg.clone())) {
                    Ok(()) => s.video.started = true,
                    Err(e) => return s.video_failed(e),
                }
            }
            if s.video.ready { web::show(); s.video.phase = Phase::Open; }
            else if since.elapsed() > Duration::from_secs(30) { s.video.quit(); s.video_failed("Video Editing took too long to open. Try again.".into()); }
            else { ctx.request_repaint_after(Duration::from_millis(500)); }
        }
    }
}
