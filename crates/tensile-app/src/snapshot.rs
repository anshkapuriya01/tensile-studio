//! Snapshot driver for verification (like SnapshotDriver.swift): with TENSILE_SNAPSHOT_DIR set, the app visits
//! each section listed in TENSILE_SNAPSHOT_SECTIONS (default home,settings,library,runs), waits for it to settle,
//! captures the window through egui's screenshot command and writes `<dir>/<section>.png`; TENSILE_SNAPSHOT_QUIT=1
//! closes the app afterwards. Includes a tiny PNG writer (stored deflate) so no image crate is needed.
use crate::state::{LibraryTab, RunTab, State};
use eframe::egui;
use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};

pub struct Driver {
    dir: PathBuf,
    steps: Vec<String>,
    i: usize,
    since: Instant,
    requested: bool,
    quit: bool,
    /// The current step's one-time setup ran.
    started: bool,
}

impl Driver {
    pub fn from_env() -> Option<Driver> {
        let dir = PathBuf::from(std::env::var("TENSILE_SNAPSHOT_DIR").ok()?);
        let _ = std::fs::create_dir_all(&dir);
        let steps = std::env::var("TENSILE_SNAPSHOT_SECTIONS").unwrap_or_else(|_| "home,settings,library,runs".into())
            .split(',').map(|s| s.trim().to_string()).filter(|s| !s.is_empty()).collect();
        Some(Driver { dir, steps, i: 0, since: Instant::now() + Duration::from_secs(2), requested: false, started: false, quit: std::env::var("TENSILE_SNAPSHOT_QUIT").is_ok_and(|v| v == "1") })
    }

    /// Before the frame: switch to the current step's section and ask for a screenshot once it settled.
    pub fn step(&mut self, ctx: &egui::Context, s: &mut State) {
        ctx.request_repaint_after(Duration::from_millis(100));
        let Some(step) = self.steps.get(self.i).cloned() else {
            if self.quit { ctx.send_viewport_cmd(egui::ViewportCommand::Close); }
            return;
        };
        // Action steps: `send` submits TENSILE_SNAPSHOT_PROMPT with TENSILE_SNAPSHOT_AGENT from the Home composer,
        // `wait` waits (up to 4 minutes) until no run is live. Neither takes a screenshot.
        if step == "send" {
            if s.agents.is_empty() { return; }
            s.section = crate::state::Section::Home;
            s.selected_thread = None;
            s.actor_id = std::env::var("TENSILE_SNAPSHOT_AGENT").ok();
            s.composer = std::env::var("TENSILE_SNAPSHOT_PROMPT").unwrap_or_else(|_| "Reply with one short sentence: what is this project?".into());
            s.start_direct();
            self.next(1500);
            return;
        }
        if step == "wait" {
            if s.live_runs() == 0 || Instant::now() > self.since + Duration::from_secs(240) { self.next(1500); }
            return;
        }
        // Overlay and preview steps: `palette` (query from TENSILE_SNAPSHOT_PALETTE), `guide`, `firstrun`, `suggest`
        // (types TENSILE_SNAPSHOT_PROMPT into the Home composer and waits for the suggested agent) and
        // `preview:<path relative to the workspace>` (explorer preview, highlighted). Each starts from a clean screen.
        if !self.started {
            self.started = true;
            s.ov.palette = false; s.ov.guide = false; s.ov.first_run = false;
            if !step.starts_with("preview") { s.preview = None; }
            match step.as_str() {
                st if st == "palette" || st.starts_with("palette=") => {
                    s.ov.palette = true; s.ov.palette_index = 0; s.ensure_all_files();
                    s.ov.palette_query = st.strip_prefix("palette=").map(String::from).unwrap_or_else(|| std::env::var("TENSILE_SNAPSHOT_PALETTE").unwrap_or_default());
                }
                "guide" => s.ov.guide = true,
                "firstrun" => s.ov.first_run = true,
                // Update UI with a made-up release (nothing is downloaded): the sheet mid-download, ready, and the
                // install animation part-way (`installing` never quits: the overlay is frozen before its end).
                "update" | "update-ready" | "installing" => {
                    use crate::updater::Phase;
                    use std::sync::atomic::Ordering;
                    s.upd.release = Some(tensile_core::updates::Release {
                        version: "2.1.0".into(), tag: "v2.1.0".into(), published: Some("2026-12-07T10:00:00Z".into()),
                        notes: "## What's new\n- Context compaction (automatic and /compact)\n- MarkItDown document conversion\n- Paste files and images into chats".into(),
                        page: "https://github.com/anshkapuriya01/tensile-studio/releases/tag/v2.1.0".into(),
                        zip_name: "Tensile-Studio-2.1.0-macos-arm64.zip".into(), zip_url: String::new(), zip_size: 17_800_000, sha256_url: None, sha256_inline: None,
                    });
                    s.upd.progress.0.store(7_300_000, Ordering::Relaxed);
                    s.upd.progress.1.store(17_800_000, Ordering::Relaxed);
                    s.upd.download_started = Some(Instant::now() - Duration::from_secs(3));
                    s.upd.shown = 0.41;
                    s.upd.sheet = step != "installing";
                    s.upd.phase = match step.as_str() { "update" => Phase::Downloading, "update-ready" => Phase::Ready, _ => Phase::Installing };
                    s.upd.phase_t = ctx.input(|i| i.time) - 5.0;
                    if step == "installing" { s.upd.install_t = Some(ctx.input(|i| i.time)); s.upd.freeze_install = std::env::var("TENSILE_SNAPSHOT_INSTALL_AT").ok().and_then(|v| v.parse().ok()).or(Some(1.2)); }
                }
                // Deletes the newest chat from inside the sidebar row, exactly as its "Delete chat" menu item does
                // (this used to crash: the rows after it read shifted indices).
                "delete-thread" => {
                    s.section = crate::state::Section::Home;
                    match s.threads().first() {
                        Some(th) => ctx.data_mut(|d| d.insert_temp(egui::Id::new("snapshot-delete-thread"), th.id.clone())),
                        None => { self.started = false; return; } // chats still loading
                    }
                }
                // The sidebar's CLI update card with made-up newer releases for Codex and OpenCode (nothing is installed).
                "cli-updates" => {
                    use tensile_core::cli_versions::CliVersion;
                    // Wait for the real launch check, which would otherwise overwrite these.
                    if s.cli_versions.is_empty() && Instant::now() < self.since + Duration::from_secs(30) { self.started = false; return; }
                    for (id, have, new) in [("codex", "0.160.0", "0.174.0"), ("opencode", "1.18.31", "1.19.6")] {
                        if matches!(s.tool_installed.get(id), Some(Some(_))) { s.cli_versions.insert(id.into(), CliVersion { id: id.into(), installed: Some(have.into()), latest: Some(new.into()) }); }
                    }
                    s.cli_checked = Some(Instant::now());
                }
                // Settings > Cloud after choosing "Link this Mac" (the code shows while it waits for approval).
                "cloud-link" => {
                    s.section = crate::state::Section::Settings;
                    if s.cloud.account.is_none() && s.cloud.linking.is_none() && !s.cloud.busy { s.cloud_link(); }
                    ctx.data_mut(|d| d.insert_temp(egui::Id::new("snapshot-scroll-to"), "cloud".to_string()));
                }
                // The billing sheet at a stage: billing-offer, billing-waiting, billing-done, billing-failed.
                st if st.starts_with("billing-") => {
                    let now = ctx.input(|i| i.time);
                    s.cloud.sheet = true;
                    s.cloud.billing = match st { "billing-waiting" => crate::cloud::Billing::Waiting, "billing-done" => crate::cloud::Billing::Done,
                        "billing-failed" => crate::cloud::Billing::Failed("Your card was declined.".into()), _ => crate::cloud::Billing::Offer };
                    s.cloud.billing_t = now;
                    s.cloud.freeze = std::env::var("TENSILE_SNAPSHOT_BILLING_AT").ok().and_then(|v| v.parse().ok());
                }
                "discover" => { s.section = crate::state::Section::Home; s.selected_thread = None; if !s.discovering { s.refresh_agents(); } }
                "suggest" => {
                    s.section = crate::state::Section::Home; s.selected_thread = None; s.actor_id = None;
                    s.composer = std::env::var("TENSILE_SNAPSHOT_PROMPT").unwrap_or_else(|_| "Fix the typo in the README title".into());
                }
                _ => {}
            }
            if let Some(rel) = step.strip_prefix("preview:") {
                s.section = crate::state::Section::Home; s.selected_thread = None; s.show_explorer = true;
                if let Some(ws) = s.workspace.clone() {
                    // Expand the folders on the way so the tree shows where the file is.
                    let mut dir = ws.clone();
                    for part in std::path::Path::new(rel).parent().into_iter().flat_map(|p| p.components()) { dir = dir.join(part); s.expanded.insert(dir.clone()); }
                    s.open_preview(ws.join(rel));
                }
            }
        }
        if matches!(step.as_str(), "palette" | "guide" | "firstrun" | "suggest" | "discover" | "update" | "update-ready" | "installing") || step.starts_with("preview:") || step.starts_with("palette=") {
            let waited = Instant::now() > self.since + Duration::from_secs(25);
            let ready = match step.as_str() {
                "suggest" => !s.discovering && !s.sug.pending && s.sug.result.is_some(),
                "discover" => s.discovering,
                _ if step.starts_with("preview:") => s.preview.as_ref().is_some_and(|p| p.1.is_some()) && Instant::now() > self.since + Duration::from_millis(1500),
                _ => true,
            };
            if !self.requested && Instant::now() >= self.since && (ready || waited) {
                self.requested = true;
                ctx.send_viewport_cmd(egui::ViewportCommand::Screenshot(egui::UserData::new(step.clone())));
            }
            return;
        }
        let (sec, sub) = step.split_once(':').map(|(a, b)| (a.to_string(), Some(b.to_string()))).unwrap_or((step.clone(), None));
        // Pull requests: wait until gh was checked (and the list loaded when there is one).
        if sec == "pulls" && (s.pr.checking || s.pr.gh_path.is_none() || s.git_status.is_none() || s.pr.loading || (s.pr.selected.is_some() && (s.pr.files.is_none() || (s.pr.full.is_none() && s.pr.full_error.is_none())))) && Instant::now() < self.since + Duration::from_secs(60) { s.section = crate::state::Section::Pulls; return; }
        if let Some(sec) = crate::section_named(&sec) {
            s.section = sec;
            if sec == crate::state::Section::Home && sub.as_deref() != Some("thread") { s.selected_thread = None; }
        }
        match sub.as_deref() {
            Some("tools") => {
                s.library_tab = LibraryTab::Tools;
                if !self.requested && Instant::now() + Duration::from_millis(600) >= self.since { ctx.data_mut(|d| d.insert_temp(egui::Id::new("snapshot-scroll-top"), true)); }
            }
            // `<section>:end` / `library:tools-end`: the same page scrolled to its end (long pages).
            Some(t) if sec == "settings" && t != "end" => {
                if !self.requested && Instant::now() + Duration::from_millis(600) >= self.since { ctx.data_mut(|d| d.insert_temp(egui::Id::new("snapshot-scroll-to"), t.replace('-', " "))); }
            }
            Some("tools-end") | Some("end") => {
                if sub.as_deref() == Some("tools-end") { s.library_tab = LibraryTab::Tools; }
                if !self.requested && Instant::now() + Duration::from_millis(600) >= self.since { ctx.data_mut(|d| d.insert_temp(egui::Id::new("snapshot-scroll-end"), true)); }
            }
            Some("models") => s.library_tab = LibraryTab::Models,
            Some("models-local") => { s.library_tab = LibraryTab::Models; if !self.requested && Instant::now() + Duration::from_millis(600) >= self.since { ctx.data_mut(|d| d.insert_temp(egui::Id::new("scroll-local-models"), true)); } }
            Some("usage") => s.library_tab = LibraryTab::Usage,
            Some("skills") => s.library_tab = LibraryTab::Skills,
            Some("thread") => { if s.selected_thread.is_none() { s.selected_thread = s.threads().first().map(|t| t.id.clone()); } }
            Some("tools-tab") => s.run_tab = RunTab::Tools,
            Some("files") => s.run_tab = RunTab::Files,
            Some("output") => s.run_tab = RunTab::Output,
            _ => {}
        }
        if !self.requested && Instant::now() >= self.since {
            self.requested = true;
            ctx.send_viewport_cmd(egui::ViewportCommand::Screenshot(egui::UserData::new(step.clone())));
        }
    }

    fn next(&mut self, settle_ms: u64) {
        self.i += 1;
        self.requested = false;
        self.started = false;
        self.since = Instant::now() + Duration::from_millis(settle_ms);
    }

    /// After the frame: write a delivered screenshot and move on.
    pub fn after(&mut self, ctx: &egui::Context) {
        let shots: Vec<std::sync::Arc<egui::ColorImage>> = ctx.input(|i| i.raw.events.iter().filter_map(|e| if let egui::Event::Screenshot { image, .. } = e { Some(image.clone()) } else { None }).collect());
        for img in shots {
            let Some(step) = self.steps.get(self.i) else { break };
            let path = self.dir.join(format!("{}.png", step.replace([':', '/', '='], "-")));
            match write_png(&path, &img) { Ok(()) => eprintln!("[snapshot] wrote {}", path.display()), Err(e) => eprintln!("[snapshot] {}: {e}", path.display()) }
            self.next(1800);
        }
    }
}

fn crc32(data: &[u8]) -> u32 {
    let mut c = 0xFFFF_FFFFu32;
    for &b in data {
        c ^= b as u32;
        for _ in 0..8 { c = if c & 1 != 0 { 0xEDB8_8320 ^ (c >> 1) } else { c >> 1 }; }
    }
    !c
}

fn adler32(data: &[u8]) -> u32 {
    let (mut a, mut b) = (1u32, 0u32);
    for chunk in data.chunks(5552) {
        for &x in chunk { a += x as u32; b += a; }
        a %= 65521;
        b %= 65521;
    }
    (b << 16) | a
}

fn chunk(out: &mut Vec<u8>, kind: &[u8; 4], data: &[u8]) {
    out.extend_from_slice(&(data.len() as u32).to_be_bytes());
    let mut c = kind.to_vec();
    c.extend_from_slice(data);
    out.extend_from_slice(&c);
    out.extend_from_slice(&crc32(&c).to_be_bytes());
}

/// RGBA PNG with stored (uncompressed) deflate blocks.
pub fn write_png(path: &Path, img: &egui::ColorImage) -> std::io::Result<()> {
    let (w, h) = (img.size[0], img.size[1]);
    let mut raw = Vec::with_capacity((w * 4 + 1) * h);
    for y in 0..h {
        raw.push(0);
        for x in 0..w { let p = img.pixels[y * w + x]; raw.extend_from_slice(&[p.r(), p.g(), p.b(), p.a()]); }
    }
    let mut z = vec![0x78, 0x01];
    let mut blocks = raw.chunks(65535).peekable();
    while let Some(b) = blocks.next() {
        z.push(if blocks.peek().is_none() { 1 } else { 0 });
        let len = b.len() as u16;
        z.extend_from_slice(&len.to_le_bytes());
        z.extend_from_slice(&(!len).to_le_bytes());
        z.extend_from_slice(b);
    }
    if raw.is_empty() { z.extend_from_slice(&[1, 0, 0, 0xFF, 0xFF]); }
    z.extend_from_slice(&adler32(&raw).to_be_bytes());
    let mut out = vec![0x89, b'P', b'N', b'G', b'\r', b'\n', 0x1A, b'\n'];
    let mut ihdr = vec![];
    ihdr.extend_from_slice(&(w as u32).to_be_bytes());
    ihdr.extend_from_slice(&(h as u32).to_be_bytes());
    ihdr.extend_from_slice(&[8, 6, 0, 0, 0]);
    chunk(&mut out, b"IHDR", &ihdr);
    chunk(&mut out, b"IDAT", &z);
    chunk(&mut out, b"IEND", &[]);
    std::fs::write(path, out)
}
