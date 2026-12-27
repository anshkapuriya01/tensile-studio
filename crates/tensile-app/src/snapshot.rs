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
    /// `terminal` step: the command still to type into the shell.
    term_cmd: Option<String>,
    /// `remote` step: the reply to the relay call it sent, and which call is in flight.
    remote_rx: Option<tokio::sync::oneshot::Receiver<Result<serde_json::Value, String>>>,
    remote_phase: u8,
    /// Close the attachment viewer before the next step.
    close_viewer: bool,
    /// Frames a `press=` or `drag=` step has been going.
    frames: u8,
}

/// TENSILE_SNAPSHOT_ATTACH: comma-separated files for the attachment steps.
fn snapshot_files() -> Vec<PathBuf> {
    std::env::var("TENSILE_SNAPSHOT_ATTACH").unwrap_or_default().split(',').map(|p| PathBuf::from(p.trim())).filter(|p| p.exists()).collect()
}

/// TENSILE_WINDOW=WxH.
pub fn window_size() -> Option<[f32; 2]> {
    let v = std::env::var("TENSILE_WINDOW").ok()?;
    let (w, h) = v.split_once('x')?;
    Some([w.parse().ok()?, h.parse().ok()?])
}

impl Driver {
    pub fn from_env() -> Option<Driver> {
        let dir = PathBuf::from(std::env::var("TENSILE_SNAPSHOT_DIR").ok()?);
        let _ = std::fs::create_dir_all(&dir);
        let steps = std::env::var("TENSILE_SNAPSHOT_SECTIONS").unwrap_or_else(|_| "home,settings,library,runs".into())
            .split(',').map(|s| s.trim().to_string()).filter(|s| !s.is_empty()).collect();
        Some(Driver { dir, steps, i: 0, since: Instant::now() + Duration::from_secs(2), requested: false, started: false, term_cmd: None, remote_rx: None, remote_phase: 0, close_viewer: false, frames: 0, quit: std::env::var("TENSILE_SNAPSHOT_QUIT").is_ok_and(|v| v == "1") })
    }

    /// `press=Enter` presses a key and `drag=x1:y1:x2:y2` drags with the pointer: raw input, so the app reads it like a
    /// person's. Neither takes a screenshot.
    pub fn input(&mut self, raw: &mut egui::RawInput) {
        raw.events.extend(pointer().map(egui::Event::PointerMoved));
        let Some(step) = self.steps.get(self.i).filter(|_| Instant::now() >= self.since).cloned() else { return };
        if let Some(key) = step.strip_prefix("press=").and_then(egui::Key::from_name) {
            raw.events.push(egui::Event::Key { key, physical_key: None, pressed: true, repeat: false, modifiers: egui::Modifiers::NONE });
            self.next(500);
        } else if let Some(at) = step.strip_prefix("drag=") {
            let v: Vec<f32> = at.split(':').filter_map(|n| n.parse().ok()).collect();
            let [x1, y1, x2, y2] = v[..] else { eprintln!("[snapshot] drag wants x1:y1:x2:y2"); return self.next(0) };
            let pos = egui::pos2(x1, y1).lerp(egui::pos2(x2, y2), (self.frames.saturating_sub(2) as f32 / 8.0).min(1.0));
            raw.events.push(egui::Event::PointerMoved(pos));
            if matches!(self.frames, 1 | 14) { raw.events.push(egui::Event::PointerButton { pos, button: egui::PointerButton::Primary, pressed: self.frames == 1, modifiers: egui::Modifiers::NONE }); }
            self.frames += 1;
            if self.frames > 15 { self.next(500); }
        }
    }

    /// Before the frame: switch to the current step's section and ask for a screenshot once it settled.
    pub fn step(&mut self, ctx: &egui::Context, s: &mut State) {
        ctx.request_repaint_after(Duration::from_millis(100));
        if std::mem::take(&mut self.close_viewer) { s.viewer = None; }
        // A window manager may resize the new window: hold it at the asked size.
        if let Some(want) = window_size().map(egui::Vec2::from) {
            if (ctx.content_rect().size() - want).abs().max_elem() > 1.0 { ctx.send_viewport_cmd(egui::ViewportCommand::InnerSize(want)); }
        }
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
        // `remote`: what the iPhone does through Tensile Cloud, without the relay. With Settings open on the Mac and
        // another project open, sends `thread.send` for TENSILE_SNAPSHOT_REMOTE_PROJECT (prompt TENSILE_SNAPSHOT_PROMPT,
        // agent TENSILE_SNAPSHOT_AGENT), waits for the run, then asks `threads.list` for that project. Prints what
        // happened and takes a screenshot of the Mac, which should still show Settings and its own project.
        if step == "remote" {
            let send = |s: &mut State, method: &str, params: serde_json::Value| {
                let (tx, rx) = tokio::sync::oneshot::channel();
                let _ = s.cloud.app_tx.send(tensile_core::cloud::host::AppCall { from: "snapshot".into(), method: method.into(), params, reply: tx });
                rx
            };
            let proj = std::env::var("TENSILE_SNAPSHOT_REMOTE_PROJECT").unwrap_or_default();
            match self.remote_phase {
                0 => {
                    if s.agents.is_empty() || s.workspace.is_none() { return; }
                    s.section = crate::state::Section::Settings;
                    if std::env::var("TENSILE_SNAPSHOT_REMOTE_ADD").is_ok() {
                        // As the iPhone does: choose the folder, then work in it. The Mac must not switch to it.
                        let before = (s.workspace.clone(), s.section);
                        let r = s.cloud_add_project(&proj);
                        eprintln!("[snapshot] remote: projects.add -> {r:?}; recents {:?}; Mac unchanged: {}", s.settings.recent_workspaces, before == (s.workspace.clone(), s.section));
                    } else if !s.settings.recent_workspaces.contains(&proj) { s.settings.recent_workspaces.push(proj.clone()); }
                    let msg = std::env::var("TENSILE_SNAPSHOT_PROMPT").unwrap_or_else(|_| "Reply with exactly one word: pong".into());
                    let agent = std::env::var("TENSILE_SNAPSHOT_AGENT").ok();
                    eprintln!("[snapshot] remote: Mac shows {:?} in {:?}; sending a chat for {proj}", s.section, s.workspace);
                    let thread = std::env::var("TENSILE_SNAPSHOT_REMOTE_THREAD").ok();
                    self.remote_rx = Some(send(s, "thread.send", serde_json::json!({"project": proj, "message": msg, "agent": agent, "thread": thread})));
                    self.remote_phase = 1;
                }
                1 | 3 => {
                    let Some(rx) = self.remote_rx.as_mut() else { return };
                    match rx.try_recv() {
                        Ok(r) => {
                            let what = if self.remote_phase == 1 { "thread.send" } else { "threads.list" };
                            eprintln!("[snapshot] remote: {what} -> {}", match &r { Ok(v) => v.to_string().chars().take(400).collect::<String>(), Err(e) => format!("ERROR {e}") });
                            eprintln!("[snapshot] remote: Mac still shows {:?} in {:?}; live runs {}", s.section, s.workspace, s.live_runs());
                            self.remote_rx = None;
                            self.remote_phase += 1;
                        }
                        Err(tokio::sync::oneshot::error::TryRecvError::Empty) => {}
                        Err(_) => { eprintln!("[snapshot] remote: no reply"); self.remote_rx = None; self.remote_phase += 1; }
                    }
                }
                2 => {
                    if s.live_runs() > 0 && Instant::now() < self.since + Duration::from_secs(240) { return; }
                    for (k, v) in &s.away {
                        if let Some(r) = v.first() { eprintln!("[snapshot] remote: away {} holds {} runs; newest {:?}: {:?}", k.display(), v.len(), r.status, r.answer().chars().take(120).collect::<String>()); }
                    }
                    self.remote_rx = Some(send(s, "threads.list", serde_json::json!({"project": proj})));
                    self.remote_phase = 3;
                }
                _ => {
                    if !self.requested { self.requested = true; ctx.send_viewport_cmd(egui::ViewportCommand::Screenshot(egui::UserData::new(step.clone()))); }
                }
            }
            return;
        }
        if step.starts_with("press=") || step.starts_with("drag=") { return; }
        // `tell` says TENSILE_SNAPSHOT_TELL to the working chat, `queue` schedules TENSILE_SNAPSHOT_NEXT as a new chat
        // after it, `reply` leaves TENSILE_SNAPSHOT_NEXT as its next message and `stop` stops it; all wait for a live run. No screenshot.
        if matches!(step.as_str(), "tell" | "queue" | "reply" | "stop") {
            let Some((chat, agent, busy)) = s.runs.iter().find(|r| r.status.is_active()).map(|r| (r.thread().to_string(), r.agent.id.clone(), !r.tool_calls.is_empty() || !r.text.is_empty())) else {
                if Instant::now() > self.since + Duration::from_secs(30) { eprintln!("[snapshot] {step}: no live run"); self.next(200); }
                return;
            };
            if step == "tell" && !busy && Instant::now() < self.since + Duration::from_secs(40) { return; }
            if step == "stop" { s.stop_thread(&chat); eprintln!("[snapshot] stop"); self.next(2500); return; }
            let text = std::env::var(if step == "tell" { "TENSILE_SNAPSHOT_TELL" } else { "TENSILE_SNAPSHOT_NEXT" }).unwrap_or_else(|_| "Also say the word banana.".into());
            let ok = if step == "tell" { s.tell(&chat, &text, &agent) } else { s.queue(&chat, &text, step == "reply", Some(agent.clone())) };
            eprintln!("[snapshot] {step}: {ok}; can tell {}; unread {}; waiting {}", s.can_tell(&chat, &agent), s.unread_notes(&chat).len(), s.board().waiting.len());
            self.next(300);
            return;
        }
        // `report`: prints every chat with its turns, notes, links and what started it.
        if step == "report" {
            if Instant::now() < self.since { return; }
            let b = s.board();
            for th in s.threads() {
                let runs: Vec<_> = th.runs.iter().map(|i| &s.runs[*i]).collect();
                eprintln!("[snapshot] chat \"{}\" {} merge {:?} started after {:?}", runs[0].title, s.chat_state(&th), b.merge_into(&th.id).map(|m| &m.from), runs[0].environment.get(tensile_core::board::STARTED_AFTER).and_then(|c| s.chat_name(c)));
                for r in runs { eprintln!("[snapshot]   you: {:?} sent: {:?} notes: {:?} it: {:?}", r.prompt, r.full_prompt, r.notes().collect::<Vec<_>>(), r.answer().chars().take(300).collect::<String>()); }
            }
            eprintln!("[snapshot] on {:?} / {:?}, box {:?} (cursor in it: {}), tasks {}", s.section, s.library_tab, s.composer, ctx.memory(|m| m.has_focus(egui::Id::new("composer-input"))), s.ov.tasks);
            eprintln!("[snapshot] waiting: {:?}", b.waiting.iter().map(|w| (&w.prompt, w.due, &w.held)).collect::<Vec<_>>());
            self.next(200);
            return;
        }
        // `fork` forks the chat on screen, `merge` merges it back, `say` sends TENSILE_SNAPSHOT_NEXT to it. No screenshot.
        if matches!(step.as_str(), "fork" | "merge" | "say") {
            if Instant::now() < self.since { return; }
            let Some(chat) = s.selected_thread.clone() else { eprintln!("[snapshot] {step}: no chat on screen"); return self.next(200) };
            match step.as_str() {
                "fork" => s.fork_chat(&chat, None),
                "merge" => s.merge_back(&chat),
                _ => { let text = std::env::var("TENSILE_SNAPSHOT_NEXT").unwrap_or_default(); s.send_follow_up(&chat, tensile_core::FollowUpKind::FollowUp, &text, None); }
            }
            eprintln!("[snapshot] {step}");
            return self.next(1500);
        }
        if step == "wait" {
            if s.live_runs() == 0 || Instant::now() > self.since + Duration::from_secs(240) { self.next(1500); }
            return;
        }
        // `video` opens the Video Editing workspace, `video-js=<name>` runs `<dir>/<name>.js` in its page; both write a picture of the page (and
        // what the script returned, as .txt). `video-back` goes back and pictures this window.
        if step == "video" || step.starts_with("video-js=") {
            if !self.started { self.started = true; s.open_video(); self.since = Instant::now(); }
            let to = self.dir.join(step.replace('=', "-"));
            if s.video.is_open() && !self.requested {
                self.requested = true;
                let js = step.strip_prefix("video-js=").and_then(|n| std::fs::read_to_string(self.dir.join(format!("{n}.js"))).ok()).unwrap_or_else(|| "await new Promise(r => setTimeout(r, 1200)); return document.title".into());
                s.video.check(js, to.clone());
            }
            let done = to.with_extension("png").is_file();
            if done || s.video.error.is_some() || self.since.elapsed() > Duration::from_secs(60) {
                eprintln!("[snapshot] {step}: {} {}", if done { "ok" } else { "FAILED" }, s.video.error.clone().unwrap_or_default());
                self.next(100);
            }
            return;
        }
        if step == "video-back" {
            if !self.started { self.started = true; s.video.check("tensile.back()".into(), self.dir.join("video-back")); self.since = Instant::now() + Duration::from_millis(2500); }
            if !self.requested && Instant::now() >= self.since { self.requested = true; ctx.send_viewport_cmd(egui::ViewportCommand::Screenshot(egui::UserData::new(step.clone()))); }
            return;
        }
        // Overlay and preview steps: `palette` (query from TENSILE_SNAPSHOT_PALETTE), `guide`, `firstrun`, `suggest`
        // (types TENSILE_SNAPSHOT_PROMPT into the Home composer and waits for the suggested agent) and
        // `preview:<path relative to the workspace>` (explorer preview, highlighted). Each starts from a clean screen.
        if !self.started {
            self.started = true;
            s.ov.palette = false; s.ov.guide = false; s.ov.first_run = false; s.show_new_project = false; s.show_clone = false;
            s.ov.tasks = false; s.ov.resets = None;
            if self.i > 0 && self.steps[self.i - 1].starts_with("slash=") { s.composer.clear(); }
            egui::Popup::close_all(ctx);
            if step != "terminal" { s.show_terminal = false; }
            if !step.starts_with("preview") { s.preview = None; }
            ctx.data_mut(|d| { d.remove_temp::<bool>(egui::Id::new("snapshot-icons")); d.remove_temp::<bool>(egui::Id::new("snapshot-logos")); d.remove_temp::<bool>(egui::Id::new("snapshot-pets")); d.remove_temp::<bool>(egui::Id::new("snapshot-scroll-top")); });
            match step.as_str() {
                st if st == "palette" || st.starts_with("palette=") => {
                    s.ov.palette = true; s.ov.palette_index = 0; s.ensure_all_files();
                    s.ov.palette_query = st.strip_prefix("palette=").map(String::from).unwrap_or_else(|| std::env::var("TENSILE_SNAPSHOT_PALETTE").unwrap_or_default());
                }
                // The message box (`reply-slash=`: a chat's reply box) with a command typed into it, + for a space, and the sheets commands open. `resets` only asks Codex
                // what is saved; nothing here ever uses one.
                st if st.starts_with("slash=") => { s.section = crate::state::Section::Home; s.selected_thread = None; s.composer = st[6..].replace('+', " "); s.focus_composer = true; }
                st if st.starts_with("reply-slash=") => {
                    s.section = crate::state::Section::Home;
                    let Some(id) = s.threads().first().map(|t| t.id.clone()) else { if Instant::now() < self.since + Duration::from_secs(8) { self.started = false; } return; };
                    s.follow_text.insert(id.clone(), st[12..].replace('+', " "));
                    s.selected_thread = Some(id);
                }
                "tasks" => s.ov.tasks = true,
                "resets" => s.open_resets(),
                // Made-up waiting chats on the project's own chats, in memory only.
                "waiting" => {
                    s.section = crate::state::Section::Home;
                    let ids: Vec<String> = s.threads().into_iter().map(|t| t.id).take(5).collect();
                    let Some(ws) = s.workspace.clone().filter(|_| ids.len() > 3) else { if Instant::now() < self.since + Duration::from_secs(8) { self.started = false; } return; };
                    let mut b = tensile_core::board::Board::default();
                    let w = |after: &str, prompt: &str| tensile_core::board::Waiting::new(after, prompt, None, s.settings.permission, vec![]);
                    let first = w(&ids[0], "Write tests for the new sign-in screen");
                    let second = w(&first.id, "Update the README with what changed");
                    let mut held = w(&ids[1], "Release notes for this version");
                    held.held = Some("was stopped".into());
                    b.waiting = vec![first, second, held];
                    s.boards.insert(ws.canonicalize().unwrap_or(ws), b);
                    s.selected_thread = Some(ids[0].clone());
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
                "new-project" => { s.show_new_project = true; }
                "clone" => { s.show_new_project = false; s.show_clone = true; }
                // The card an agent's request puts up, with a made-up request (it stays open, so list it last).
                "permission" => {
                    s.show_new_project = false; s.show_clone = false;
                    s.control_requests.push(tensile_core::permissions::ControlRequest { id: "snapshot".into(), kind: tensile_core::permissions::ControlKind::Connector,
                        what: "Notion: create_page\n{\n  \"title\": \"Release notes\"\n}".into(), agent: Some("Example agent".into()), thread: None, workspace: None, created: 0.0, exec: None, token: None, run: None });
                }
                "discover" => { s.section = crate::state::Section::Home; s.selected_thread = None; if !s.discovering { s.refresh_agents(); } }
                // The terminal drawer with a command typed into its shell (TENSILE_SNAPSHOT_TERM, default `ls -la`).
                "terminal" => {
                    s.show_terminal = true; s.terminal_focus = true;
                    let cmd = std::env::var("TENSILE_SNAPSHOT_TERM").unwrap_or_else(|_| "ls -la".into());
                    self.term_cmd = Some(cmd);
                }
                // Popups: the model picker (T3 Code style) and the bottom bar's tools menu.
                "effort" | "lens" => { s.section = crate::state::Section::Home; s.selected_thread = None; }
                "picker" => { s.section = crate::state::Section::Home; s.selected_thread = None; egui::Popup::open_id(ctx, egui::Id::new("composer-agent")); }
                "picker-search" => { s.section = crate::state::Section::Home; s.selected_thread = None; egui::Popup::open_id(ctx, egui::Id::new("composer-agent"));
                    ctx.data_mut(|d| d.insert_temp(egui::Id::new("composer-agent").with("q"), std::env::var("TENSILE_SNAPSHOT_PALETTE").unwrap_or_else(|_| "gpt".into()))); }
                "tools-pop" => egui::Popup::open_id(ctx, egui::Id::new("tools-pop")),
                "icons" => ctx.data_mut(|d| d.insert_temp(egui::Id::new("snapshot-icons"), true)),
                "logos" => ctx.data_mut(|d| d.insert_temp(egui::Id::new("snapshot-logos"), true)),
                // The newest chat with its thinking and tool steps opened (and the first shell command's output).
                "thread-open" => {
                    s.section = crate::state::Section::Home;
                    let Some(th) = s.threads().first().cloned() else { self.started = false; return; };
                    s.selected_thread = Some(th.id.clone());
                    ctx.data_mut(|d| d.insert_temp(egui::Id::new("snapshot-scroll-top"), true));
                    for i in &th.runs {
                        let Some(r) = s.runs.get(*i) else { continue };
                        ctx.data_mut(|d| {
                            if std::env::var_os("TENSILE_SNAPSHOT_STEPS_ONLY").is_none() { d.insert_temp(egui::Id::new(("think", &r.id)), true); }
                            d.insert_temp(egui::Id::new(("steps", &r.id)), true);
                            if let Some(c) = r.tool_calls.iter().find(|c| c.input.contains("\"command\"")) { d.insert_temp(egui::Id::new(("tool", &r.id, &c.id)), true); }
                        });
                    }
                }
                // Attachments (TENSILE_SNAPSHOT_ATTACH, comma separated): the composer's preview cards, and the viewer
                // on one of them (`viewer:<index>`, `viewer-play:<index>` starts playback first).
                "attach" => {
                    s.section = crate::state::Section::Home; s.selected_thread = None; s.viewer = None;
                    s.composer_attachments.clear();
                    s.add_attachments(snapshot_files());
                }
                st if st.starts_with("viewer") => {
                    let files = snapshot_files();
                    let i = st.split(':').nth(1).and_then(|v| v.parse().ok()).unwrap_or(0);
                    crate::views::viewer::open(s, files, i);
                    if st.starts_with("viewer-play") { ctx.data_mut(|d| d.insert_temp(egui::Id::new("snapshot-play"), true)); }
                }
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
        // Popups close when the screen behind them changes, so keep them open until the shot.
        if matches!(step.as_str(), "picker" | "picker-search") { egui::Popup::open_id(ctx, egui::Id::new("composer-agent")); }
        if step == "effort" { egui::Popup::open_id(ctx, egui::Id::new("composer-effort")); }
        if step == "lens" { ctx.request_repaint(); }
        if step == "tools-pop" { egui::Popup::open_id(ctx, egui::Id::new("tools-pop")); }
        if step == "terminal" {
            // Type once the shell has drawn its prompt.
            if let Some(cmd) = self.term_cmd.clone() { if Instant::now() > self.since + Duration::from_millis(1500) { ctx.input_mut(|i| i.events.push(egui::Event::Text(format!("{cmd}\r")))); self.term_cmd = None; } }
        }
        if ctx.data_mut(|d| d.remove_temp::<bool>(egui::Id::new("snapshot-play"))).unwrap_or(false) {
            if let Some(v) = s.viewer.as_mut() { v.play_current(); }
        }
        if matches!(step.as_str(), "palette" | "guide" | "firstrun" | "suggest" | "discover" | "update" | "update-ready" | "installing" | "terminal" | "picker" | "picker-search" | "tools-pop" | "icons" | "logos" | "attach" | "thread-open" | "effort" | "lens")
            || step.starts_with("preview:") || step.starts_with("palette=") || step.starts_with("viewer") {
            let waited = Instant::now() > self.since + Duration::from_secs(25);
            let ready = match step.as_str() {
                "suggest" => !s.discovering && !s.sug.pending && s.sug.result.is_some(),
                "discover" => s.discovering,
                "terminal" => self.term_cmd.is_none() && Instant::now() > self.since + Duration::from_millis(3000),
                "lens" => Instant::now() > self.since + Duration::from_millis(2500),
                "picker" | "picker-search" | "tools-pop" | "effort" => Instant::now() > self.since + Duration::from_millis(900) && !s.discovering && !s.agents.is_empty(),
                "attach" => Instant::now() > self.since + Duration::from_millis(3500),
                _ if step.starts_with("viewer") => Instant::now() > self.since + Duration::from_millis(if step.starts_with("viewer-play") { 2600 } else { 3500 }),
                _ if step.starts_with("preview:") => s.preview.as_ref().is_some_and(|p| p.1.is_some()) && Instant::now() > self.since + Duration::from_millis(1500),
                _ => true,
            };
            if !self.requested && Instant::now() >= self.since && (ready || waited) {
                self.requested = true;
                ctx.send_viewport_cmd(egui::ViewportCommand::Screenshot(egui::UserData::new(step.clone())));
            }
            return;
        }
        // `connectors:<catalog id>`: its page with the example run (added when it isn't there yet: point
        // TENSILE_APP_SUPPORT at a scratch folder so it doesn't land in the real settings).
        if let Some(id) = step.strip_prefix("connectors:").filter(|i| !matches!(*i, "custom" | "end" | "grok-bot" | "grok-bot-on")).map(String::from) {
            s.section = crate::state::Section::Connectors;
            let ready = s.connector_demo(&id) || Instant::now() > self.since + Duration::from_secs(40);
            if !ready { self.since = self.since.max(Instant::now() + Duration::from_millis(900)); return; }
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
            Some("custom") if sec == "connectors" => s.mcp.page = crate::views::connectors::Page::Custom,
            // Connected, for the picture only: nothing is saved.
            Some("grok-bot-on") => {
                s.mcp.page = crate::views::connectors::Page::GrokBot;
                if s.agent(Some(tensile_core::exec::grok_bot::AGENT_ID)).is_none() { s.agents.push(tensile_core::discovery::grok_bot_agent()); }
            }
            Some("grok-bot") => s.mcp.page = crate::views::connectors::Page::GrokBot,
            None if sec == "connectors" => s.mcp.page = Default::default(),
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
        if self.steps.get(self.i).is_some_and(|st| st.starts_with("viewer")) { self.close_viewer = true; }
        self.i += 1;
        self.requested = false;
        self.started = false;
        self.frames = 0;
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

/// The pointer the `lens` step rests at TENSILE_SNAPSHOT_POINTER ("x,y" in points), to see the magnification.
pub fn pointer() -> Option<egui::Pos2> {
    let v = std::env::var("TENSILE_SNAPSHOT_POINTER").ok()?;
    let (x, y) = v.split_once(',')?;
    Some(egui::pos2(x.trim().parse().ok()?, y.trim().parse().ok()?))
}
