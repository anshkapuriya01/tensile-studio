//! App updates: checks GitHub Releases at launch and every six hours, downloads a newer version in the background,
//! verifies and unpacks it, then offers "Restart to update" (or installs when the app quits). The engine side is
//! `tensile_core::updates`; the look (sidebar card, sheet, install animation) is `views::update`.
use crate::state::State;
use std::path::PathBuf;
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::Arc;
use std::time::{Duration, Instant};
use tensile_core as tc;
use tc::updates::Release;

#[derive(Clone, Debug, PartialEq)]
pub enum Phase { Idle, Checking, UpToDate, Available, Downloading, Verifying, Ready, Installing, Failed(String) }

pub struct UpdateState {
    pub phase: Phase,
    pub release: Option<Release>,
    /// Bytes done and total while downloading (written by the download task, read every frame).
    pub progress: Arc<(AtomicU64, AtomicU64)>,
    pub download_started: Option<Instant>,
    pub staged: Option<PathBuf>,
    pub last_check: Option<Instant>,
    /// The check was started by the user, so its result is reported even when there's nothing new.
    pub manual: bool,
    pub sheet: bool,
    /// egui time when the current phase began (drives the animations).
    pub phase_t: f64,
    /// Shown progress, eased toward the real value so the bar never jumps.
    pub shown: f32,
    /// egui time the install animation started.
    pub install_t: Option<f64>,
    pub hidden_card: bool,
    /// Snapshot driver only: draw the install animation frozen at this many seconds and never quit.
    pub freeze_install: Option<f32>,
}

impl Default for UpdateState {
    fn default() -> Self {
        UpdateState { phase: Phase::Idle, release: None, progress: Arc::new((AtomicU64::new(0), AtomicU64::new(0))), download_started: None, staged: None,
            last_check: None, manual: false, sheet: false, phase_t: 0.0, shown: 0.0, install_t: None, hidden_card: false, freeze_install: None }
    }
}

impl UpdateState {
    pub fn fraction(&self) -> f32 {
        let (d, t) = (self.progress.0.load(Ordering::Relaxed), self.progress.1.load(Ordering::Relaxed));
        if t == 0 { 0.0 } else { (d as f64 / t as f64).clamp(0.0, 1.0) as f32 }
    }
    pub fn bytes(&self) -> (u64, u64) { (self.progress.0.load(Ordering::Relaxed), self.progress.1.load(Ordering::Relaxed)) }
    /// Something worth showing in the sidebar.
    pub fn visible(&self) -> bool {
        !self.hidden_card && matches!(self.phase, Phase::Available | Phase::Downloading | Phase::Verifying | Phase::Ready | Phase::Installing)
    }
    pub fn busy(&self) -> bool { matches!(self.phase, Phase::Checking | Phase::Downloading | Phase::Verifying | Phase::Installing) }
}

const EVERY: Duration = Duration::from_secs(6 * 3600);

impl State {
    fn set_phase(&mut self, p: Phase) {
        self.upd.phase = p;
        self.upd.phase_t = self.bg.ctx.input(|i| i.time);
        self.bg.ctx.request_repaint();
    }

    /// First check 8 s after launch, then every six hours (only while automatic updates are on). The install count is
    /// sent on the same beat, under its own setting.
    pub fn schedule_update_checks(&mut self) {
        let bg = self.bg.clone();
        // Development builds, screenshot runs and throwaway settings folders are not users.
        let countable = !cfg!(debug_assertions) && ["TENSILE_SNAPSHOT_DIR", "TENSILE_APP_SUPPORT"].iter().all(|v| std::env::var_os(v).is_none());
        std::thread::Builder::new().name("update-checks".into()).spawn(move || {
            std::thread::sleep(Duration::from_secs(8));
            loop {
                bg.send(Box::new(move |s: &mut State| {
                    if countable && s.settings.usage_ping { s.bg.future(tc::ping::send, |_, _| {}); }
                    if s.settings.auto_update { s.check_for_update(false); }
                }));
                std::thread::sleep(EVERY);
            }
        }).ok();
    }

    pub fn check_for_update(&mut self, manual: bool) {
        if self.upd.busy() || matches!(self.upd.phase, Phase::Ready) { if manual { self.upd.sheet = true; } return; }
        self.upd.manual = manual;
        self.upd.last_check = Some(Instant::now());
        self.set_phase(Phase::Checking);
        self.bg.future(|| async { tc::updates::check().await }, move |s, r| {
            match r {
                Some(Ok(Some(rel))) => {
                    let auto = s.settings.auto_update;
                    s.upd.release = Some(rel);
                    s.upd.hidden_card = false;
                    s.set_phase(Phase::Available);
                    if auto || s.upd.manual { s.download_update(); }
                }
                Some(Ok(None)) => { s.set_phase(Phase::UpToDate); if s.upd.manual { s.toast(format!("Tensile {} is the latest version.", tc::updates::current_version()), false); } }
                Some(Err(e)) => { if s.upd.manual { s.toast(format!("Update check: {e}"), true); } s.set_phase(Phase::Failed(e)); }
                None => s.set_phase(Phase::Failed("The update check crashed.".into())),
            }
        });
    }

    pub fn download_update(&mut self) {
        let Some(rel) = self.upd.release.clone() else { return };
        if matches!(self.upd.phase, Phase::Downloading | Phase::Verifying | Phase::Ready | Phase::Installing) { return; }
        self.upd.progress.0.store(0, Ordering::Relaxed);
        self.upd.progress.1.store(rel.zip_size, Ordering::Relaxed);
        self.upd.download_started = Some(Instant::now());
        self.upd.shown = 0.0;
        self.set_phase(Phase::Downloading);
        let prog = self.upd.progress.clone();
        let bg = self.bg.clone();
        let rel2 = rel.clone();
        self.bg.future(move || async move {
            let file = tc::updates::download(&rel2, move |d, t| { prog.0.store(d, Ordering::Relaxed); prog.1.store(t, Ordering::Relaxed); }).await?;
            bg.send(Box::new(|s: &mut State| s.set_phase(Phase::Verifying)));
            let r2 = rel2.clone();
            tokio::task::spawn_blocking(move || tc::updates::stage(&file, &r2)).await.map_err(|e| e.to_string())?
        }, move |s, r| {
            match r {
                Some(Ok(app)) => {
                    s.upd.staged = Some(app);
                    s.set_phase(Phase::Ready);
                    s.toast(format!("Tensile {} is ready. Restart to update.", rel.version), false);
                }
                Some(Err(e)) => { s.toast(format!("Update {}: {e}", rel.version), true); s.set_phase(Phase::Failed(e)); }
                None => s.set_phase(Phase::Failed("The download crashed.".into())),
            }
        });
    }

    /// Starts the install animation; the app quits and reopens when it ends (`finish_install`).
    pub fn restart_to_update(&mut self) {
        if !matches!(self.upd.phase, Phase::Ready) { return; }
        if let Some(why) = tc::updates::install_blocker() { self.toast(why, true); return; }
        self.upd.sheet = false;
        self.upd.install_t = Some(self.bg.ctx.input(|i| i.time));
        self.set_phase(Phase::Installing);
    }

    /// Called by the install overlay when its animation is over.
    pub fn finish_install(&mut self) {
        let Some(app) = self.upd.staged.clone() else { return };
        match tc::updates::schedule_install(&app, true) {
            Ok(()) => {
                self.upd.staged = None; // already scheduled: don't schedule again on quit
                self.bg.ctx.send_viewport_cmd(eframe::egui::ViewportCommand::Close);
            }
            Err(e) => { self.toast(e.clone(), true); self.upd.install_t = None; self.set_phase(Phase::Failed(e)); }
        }
    }

    /// "Later": a downloaded update is installed when the app quits (it opens on the new version next time).
    pub fn install_update_on_quit(&mut self) {
        if !matches!(self.upd.phase, Phase::Ready) { return; }
        if let Some(app) = self.upd.staged.take() { let _ = tc::updates::schedule_install(&app, false); }
    }
}
