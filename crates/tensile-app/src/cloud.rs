//! Tensile Cloud in the app: linking this Mac to the owner's account (GitHub, approved in the browser), the plan
//! (Dodo Payments, $5/month; the server decides), the billing sheet's state, and the relay connection that lets the
//! owner reach this Mac from any browser. The engine side is `tensile_core::cloud`; the look is `views::cloud`.
use crate::state::State;
use serde_json::{json, Value};
use std::collections::HashSet;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Arc;
use std::time::{Duration, Instant};
use tensile_core as tc;
use tc::cloud::host::{AppCall, Status};
use tc::cloud::{Account, CloudUser, Gate, Me};

/// The billing sheet's stages (each drives its own animation).
#[derive(Clone, Debug, PartialEq)]
pub enum Billing {
    /// What the plan includes, with Subscribe.
    Offer,
    /// Opening the checkout.
    Opening,
    /// The checkout is open in the browser; waiting for Dodo's webhook to activate the plan.
    Waiting,
    /// Active: the success flourish.
    Done,
    Failed(String),
}

pub struct Linking { pub code: String, pub url: String, pub expires: Instant }

pub struct CloudState {
    pub account: Option<Account>,
    /// The Mac's token, read from the Keychain once in the background (never on the UI thread).
    token: Option<String>,
    pub me: Option<Me>,
    pub error: Option<String>,
    pub busy: bool,
    pub linking: Option<Linking>,
    /// A link approved in a browser that the owner hasn't allowed on this Mac yet (the account asking). While set,
    /// nothing is served and the confirmation sheet is shown. Cleared only by Allow (confirmed) or Deny (forgotten).
    pub confirm: Option<CloudUser>,
    pub host: Option<tc::cloud::host::Host>,
    pub status: Option<Status>,
    pub allow_terminal: Arc<AtomicBool>,
    pub app_tx: tokio::sync::mpsc::UnboundedSender<AppCall>,
    pub app_rx: tokio::sync::mpsc::UnboundedReceiver<AppCall>,
    /// Billing sheet: open, its stage and when the stage began (egui time).
    pub sheet: bool,
    pub billing: Billing,
    pub billing_t: f64,
    /// Snapshot driver only: draw the billing animation frozen this many seconds into its stage.
    pub freeze: Option<f32>,
    /// Remote messages waiting for their project's chats to load: (call, since).
    pending: Vec<(AppCall, Instant)>,
    /// Live-run pushes: when the last went out, and the runs that were live then (sent once more when done).
    pushed_at: Option<Instant>,
    was_live: HashSet<String>,
    /// Projects being read from disk into `State::away` for a remote message.
    pub loading: HashSet<PathBuf>,
    /// Bumped to cancel an older poll loop (link or billing).
    pub generation: u64,
}

impl Default for CloudState {
    fn default() -> Self {
        let (app_tx, app_rx) = tokio::sync::mpsc::unbounded_channel();
        CloudState { account: None, token: None, me: None, error: None, busy: false, linking: None, confirm: None, host: None, status: None,
            allow_terminal: Arc::new(AtomicBool::new(false)), app_tx, app_rx, sheet: false, billing: Billing::Offer, billing_t: 0.0, freeze: None,
            pending: vec![], pushed_at: None, was_live: HashSet::new(), generation: 0 , loading: HashSet::new() }
    }
}

impl CloudState {
    pub fn plan_active(&self) -> bool { self.me.as_ref().is_some_and(|m| m.plan.active) }
    pub fn online(&self) -> bool { matches!(self.status, Some(Status::Online)) }
}

fn canon(p: &Path) -> PathBuf { p.canonicalize().unwrap_or_else(|_| p.to_path_buf()) }

fn same_dir(a: &Path, b: &Path) -> bool {
    a == b || matches!((a.canonicalize(), b.canonicalize()), (Ok(x), Ok(y)) if x == y)
}

impl State {
    /// At launch: the saved link, the plan, and the relay if remote access is on.
    pub fn cloud_init(&mut self) {
        self.cloud.allow_terminal.store(self.settings.cloud_terminal, Ordering::Relaxed);
        // The Keychain can ask the user for permission, so it's never read on the UI thread.
        self.bg.blocking(|| (tc::cloud::account(), tc::cloud::token()), |s, r| {
            let (account, token) = r.unwrap_or((None, None));
            s.cloud.account = account.filter(|_| token.is_some());
            s.cloud.token = token;
            if s.cloud.account.is_some() { s.cloud_refresh(); }
        });
    }

    /// Fetches the account and plan; starts or stops the relay to match.
    pub fn cloud_refresh(&mut self) {
        let Some(token) = self.cloud.token.clone().filter(|_| self.cloud.account.is_some()) else { return };
        self.cloud.busy = true;
        self.bg.future(move || async move { tc::cloud::me(&token).await }, |s, r| {
            s.cloud.busy = false;
            let Some(r) = r else { return s.cloud_sync_host() };
            match tc::cloud::gate(&r) {
                Gate::Forget => { s.cloud_forget("This Mac was unlinked from Tensile Cloud on the website."); return; }
                Gate::AskOwner => {
                    let user = r.as_ref().ok().map(|m| m.user.clone()).or_else(|| s.cloud.account.as_ref().map(|a| a.user.clone()));
                    s.cloud.confirm = user.or(s.cloud.confirm.take());
                }
                Gate::Serve | Gate::Unknown => {}
            }
            match r { Ok(me) => { s.cloud.error = None; s.cloud.me = Some(me); } Err(tc::cloud::CloudError::Unconfirmed) => {} Err(e) => s.cloud.error = Some(e.to_string()) }
            s.cloud_sync_host();
        });
    }

    /// Runs the relay when remote access is on, the account is linked and allowed on this Mac, and the plan is active;
    /// stops it otherwise.
    pub fn cloud_sync_host(&mut self) {
        let want = self.settings.cloud_remote && self.cloud.account.is_some() && self.cloud.confirm.is_none() && self.cloud.plan_active();
        if !want {
            if let Some(h) = self.cloud.host.take() { h.stop(); }
            self.cloud.status = None;
            return;
        }
        // A connection refused for the plan waits minutes before trying again; now that the plan is active, start afresh.
        // A copy that another copy of Tensile replaced takes the link back only here, when the user asks (⟳, opening
        // Cloud), so two copies never fight over it on their own.
        if self.cloud.host.as_ref().is_some_and(|h| !matches!(h.status(), Status::Stopped | Status::Unlinked | Status::Unconfirmed | Status::PlanInactive | Status::Replaced)) { return; }
        if let Some(old) = self.cloud.host.take() { old.stop(); }
        let (Some(token), Some(acc)) = (self.cloud.token.clone(), self.cloud.account.clone()) else { return };
        let bg = self.bg.clone();
        let ctx = self.bg.ctx.clone();
        let opts = tc::cloud::host::Options { token, name: acc.host.name.clone(), version: tc::updates::current_version().to_string(), allow_terminal: self.cloud.allow_terminal.clone(),
            wake: Some(Arc::new(move || ctx.request_repaint())) };
        let host = tc::cloud::host::spawn(self.bg.rt.handle(), opts, self.cloud.app_tx.clone(), move |st| {
            bg.send(Box::new(move |s: &mut State| {
                if st == Status::Unlinked { s.cloud_forget("This Mac was unlinked from Tensile Cloud."); return; }
                if st == Status::Unconfirmed {
                    // Linked but never allowed here (the app quit before the owner chose): ask now, serve nothing.
                    if let Some(h) = s.cloud.host.take() { h.stop(); }
                    s.cloud.status = None;
                    s.cloud.confirm = s.cloud.account.as_ref().map(|a| a.user.clone()).or(s.cloud.confirm.take());
                    s.cloud_refresh();
                    return;
                }
                if st == Status::PlanInactive { s.cloud_refresh(); }
                s.cloud.status = Some(st);
            }));
        });
        self.cloud.status = Some(Status::Connecting);
        self.cloud.host = Some(host);
    }

    fn cloud_forget(&mut self, why: &str) {
        if let Some(h) = self.cloud.host.take() { h.stop(); }
        tc::cloud::forget_account();
        self.cloud.confirm = None;
        self.cloud.account = None;
        self.cloud.token = None;
        self.cloud.me = None;
        self.cloud.status = None;
        self.toast(why.to_string(), true);
    }

    /// Links this Mac: shows a code, opens the approval page, and waits for the owner to approve it.
    pub fn cloud_link(&mut self) {
        self.cloud.generation += 1;
        let gen = self.cloud.generation;
        self.cloud.error = None;
        self.cloud.busy = true;
        let name = tc::cloud::default_host_name();
        self.bg.future(move || async move { tc::cloud::link_start(&name).await }, move |s, r| {
            s.cloud.busy = false;
            match r {
                Some(Ok(start)) => {
                    let _ = open::that(&start.url);
                    s.cloud.linking = Some(Linking { code: start.code.clone(), url: start.url.clone(), expires: Instant::now() + Duration::from_secs(start.expires_in) });
                    s.cloud_poll_link(gen, start.poll_token, start.interval.max(2));
                }
                Some(Err(e)) => s.cloud.error = Some(e.to_string()),
                None => s.cloud.error = Some("Linking stopped unexpectedly.".into()),
            }
        });
    }

    fn cloud_poll_link(&mut self, gen: u64, poll: String, every: u64) {
        let p2 = poll.clone();
        self.bg.future(move || async move {
            tokio::time::sleep(Duration::from_secs(every)).await;
            tc::cloud::link_poll(&p2).await
        }, move |s, r| {
            if s.cloud.generation != gen || s.cloud.linking.is_none() { return; }
            match r {
                Some(Ok(tc::cloud::LinkPoll::Approved { token, host, user })) => {
                    let acc = Account { host, user };
                    match tc::cloud::save_account(&token, &acc) {
                        // Not trusted yet: whoever typed the code might not be the owner. The relay waits for Allow.
                        Ok(()) => { s.cloud.confirm = Some(acc.user.clone()); s.cloud.account = Some(acc); s.cloud.token = Some(token); s.cloud.linking = None; s.cloud_refresh(); }
                        Err(e) => { s.cloud.linking = None; s.cloud.error = Some(e); }
                    }
                }
                Some(Ok(tc::cloud::LinkPoll::Expired)) => { s.cloud.linking = None; s.cloud.error = Some("The code expired. Choose Link this Mac again.".into()); }
                Some(Ok(tc::cloud::LinkPoll::Pending)) | Some(Err(tc::cloud::CloudError::Network(_))) => {
                    if s.cloud.linking.as_ref().is_some_and(|l| Instant::now() < l.expires) { s.cloud_poll_link(gen, poll, every); }
                    else { s.cloud.linking = None; s.cloud.error = Some("The code expired. Choose Link this Mac again.".into()); }
                }
                Some(Err(e)) => { s.cloud.linking = None; s.cloud.error = Some(e.to_string()); }
                None => s.cloud.linking = None,
            }
        });
    }

    /// The owner allowed the account asking: confirm on the server, then serve.
    pub fn cloud_allow(&mut self) {
        let Some(token) = self.cloud.token.clone().filter(|_| self.cloud.confirm.is_some()) else { return };
        self.cloud.busy = true;
        self.bg.future(move || async move { tc::cloud::confirm(&token).await }, |s, r| {
            s.cloud.busy = false;
            match r {
                Some(Ok(())) => {
                    let login = s.cloud.confirm.take().map(|u| u.login).unwrap_or_default();
                    s.cloud.error = None;
                    s.toast(format!("This Mac is linked to Tensile Cloud as @{}.", tc::cloud::display_text(&login, 39)), false);
                    s.cloud_refresh();
                }
                Some(Err(tc::cloud::CloudError::Unlinked)) => s.cloud_forget("That link expired before it was allowed. Choose Link this Mac again."),
                Some(Err(e)) => s.cloud.error = Some(e.to_string()),
                None => {}
            }
        });
    }

    /// The owner refused the account asking: the token is wiped here at once and the link deleted on the server.
    pub fn cloud_deny(&mut self) {
        if let Some(h) = self.cloud.host.take() { h.stop(); }
        let (token, acc) = (self.cloud.token.take(), self.cloud.account.take());
        self.cloud.confirm = None;
        self.cloud.me = None;
        self.cloud.status = None;
        let Some((token, acc)) = token.zip(acc) else { self.bg.blocking(tc::cloud::forget_account, |_, _| {}); return };
        self.bg.future(move || async move { tc::cloud::deny(&token, &acc.host.id).await }, |s, r| match r {
            Some(Ok(())) => s.toast("Link refused. This Mac isn't linked to any account.", false),
            _ => s.toast("Link refused and removed from this Mac. Tensile Cloud couldn't be told now; the link lapses there in 15 minutes.", false),
        });
    }

    pub fn cloud_cancel_link(&mut self) { self.cloud.generation += 1; self.cloud.linking = None; }

    pub fn cloud_unlink(&mut self) {
        let (Some(token), Some(acc)) = (self.cloud.token.clone(), self.cloud.account.clone()) else { return };
        if let Some(h) = self.cloud.host.take() { h.stop(); }
        self.cloud.status = None;
        self.cloud.busy = true;
        self.bg.future(move || async move { tc::cloud::unlink(&token, &acc.host.id).await }, |s, r| {
            s.cloud.busy = false;
            match r {
                Some(Ok(())) => { s.cloud.account = None; s.cloud.token = None; s.cloud.me = None; s.toast("This Mac is unlinked from Tensile Cloud.", false); }
                Some(Err(e)) => { s.cloud.error = Some(e.to_string()); s.cloud_sync_host(); }
                None => {}
            }
        });
    }

    pub fn cloud_set_remote(&mut self, on: bool) {
        self.settings.cloud_remote = on;
        self.cloud_sync_host();
    }

    pub fn cloud_set_terminal(&mut self, on: bool) {
        self.settings.cloud_terminal = on;
        self.cloud.allow_terminal.store(on, Ordering::Relaxed);
        if !on { if let Some(h) = &self.cloud.host { h.terms.close_owner(None); } }
    }

    // MARK: billing

    pub fn cloud_open_billing(&mut self, now: f64) {
        self.cloud.sheet = true;
        self.cloud.billing = if self.cloud.plan_active() { Billing::Done } else { Billing::Offer };
        self.cloud.billing_t = now;
    }

    fn ctx_time(&self) -> f64 { self.bg.ctx.input(|i| i.time) }

    fn set_billing(&mut self, b: Billing) {
        self.cloud.billing = b;
        self.cloud.billing_t = self.ctx_time();
    }

    /// Opens Dodo's checkout in the browser, then waits for the plan to turn active (webhook), up to 20 minutes.
    pub fn cloud_subscribe(&mut self) {
        let Some(token) = self.cloud.token.clone() else { self.set_billing(Billing::Failed("Link this Mac first.".into())); return };
        self.set_billing(Billing::Opening);
        self.cloud.generation += 1;
        let gen = self.cloud.generation;
        self.bg.future(move || async move { tc::cloud::checkout_url(&token).await }, move |s, r| {
            if s.cloud.generation != gen { return; }
            match r {
                Some(Ok(url)) => { let _ = open::that(&url); s.set_billing(Billing::Waiting); s.cloud_wait_for_plan(gen, Instant::now() + Duration::from_secs(20 * 60)); }
                Some(Err(tc::cloud::CloudError::Server(409, _))) => { s.set_billing(Billing::Done); s.cloud_refresh(); }
                Some(Err(e)) => s.set_billing(Billing::Failed(e.to_string())),
                None => s.set_billing(Billing::Failed("The checkout didn't open.".into())),
            }
        });
    }

    fn cloud_wait_for_plan(&mut self, gen: u64, until: Instant) {
        let Some(token) = self.cloud.token.clone() else { return };
        self.bg.future(move || async move { tokio::time::sleep(Duration::from_secs(3)).await; tc::cloud::me(&token).await }, move |s, r| {
            if s.cloud.generation != gen || s.cloud.billing != Billing::Waiting { return; }
            if let Some(Ok(me)) = r {
                let active = me.plan.active;
                s.cloud.me = Some(me);
                if active { s.set_billing(Billing::Done); s.cloud_sync_host(); return; }
            }
            if Instant::now() < until { s.cloud_wait_for_plan(gen, until); }
            else { s.set_billing(Billing::Failed("No payment arrived yet. If you paid, it can take a few minutes; reopen this to check again.".into())); }
        });
    }

    pub fn cloud_cancel_wait(&mut self) { self.cloud.generation += 1; self.set_billing(Billing::Offer); }

    /// Billing is managed on the website (signed in there); a Mac's token can't open the customer portal.
    pub fn cloud_manage_billing(&mut self) { let _ = open::that(tc::cloud::dashboard_url()); }

    // MARK: serving the browser

    /// Answers the browser's requests that need the app, and pushes live runs. Called every frame from `poll`.
    pub fn cloud_poll(&mut self) {
        while let Ok(call) = self.cloud.app_rx.try_recv() { self.cloud_answer(call); }
        if !self.cloud.pending.is_empty() {
            let pending = std::mem::take(&mut self.cloud.pending);
            for (call, since) in pending {
                if since.elapsed() > Duration::from_secs(20) { let _ = call.reply.send(Err("The project took too long to open on the Mac.".into())); continue; }
                if self.cloud_project_ready(&call.params) { self.cloud_answer(call); } else { self.cloud.pending.push((call, since)); }
            }
        }
        self.cloud_push_runs();
    }

    /// The project's chats are in memory: it is open on the Mac, or loaded into `away` for the iPhone.
    fn cloud_project_ready(&self, params: &Value) -> bool {
        let Some(p) = params.get("project").and_then(|v| v.as_str()) else { return true };
        let open = self.is_open(Path::new(p));
        let runs: Option<&Vec<tc::Run>> = if open { Some(&self.runs) } else { self.away.get(&canon(Path::new(p))) };
        let Some(runs) = runs else { return false };
        params.get("thread").and_then(|t| t.as_str()).is_none_or(|t| runs.iter().any(|r| r.thread() == t))
    }

    /// Loads a project that isn't open on the Mac into `away` (off the UI thread), once.
    fn load_away(&mut self, project: &Path) {
        let key = canon(project);
        if self.away.contains_key(&key) || !self.cloud.loading.insert(key.clone()) { return; }
        let ws = key.clone();
        self.bg.blocking(move || {
            let _ = crate::bridge::g("workspace::prepare", || tc::workspace::prepare(&ws));
            crate::bridge::g("workspace::load_runs", || tc::workspace::load_runs(&ws)).unwrap_or_default()
        }, move |s, runs| {
            s.cloud.loading.remove(&key);
            if s.is_open(&key) { return; }
            let mut runs = runs.unwrap_or_default();
            // Live runs started meanwhile stay.
            if let Some(cur) = s.away.remove(&key) { for live in cur { if !runs.iter().any(|x| x.id == live.id) { runs.insert(0, live); } } }
            s.away.insert(key, runs);
        });
    }

    fn projects(&self) -> Vec<Value> {
        let cur = self.workspace.clone();
        let mut seen: Vec<PathBuf> = vec![];
        let mut out = vec![];
        for p in cur.iter().cloned().chain(self.settings.recent_workspaces.iter().map(PathBuf::from)) {
            if !p.is_dir() || seen.iter().any(|q| same_dir(q, &p)) { continue; }
            let name = p.file_name().map(|n| n.to_string_lossy().to_string()).unwrap_or_else(|| p.to_string_lossy().to_string());
            out.push(json!({"path": p.to_string_lossy(), "name": name, "current": cur.as_deref().is_some_and(|c| same_dir(c, &p))}));
            seen.push(p);
        }
        out
    }

    fn cloud_answer(&mut self, call: AppCall) {
        let p = &call.params;
        let result: Result<Value, String> = match call.method.as_str() {
            "projects.list" => Ok(Value::Array(self.projects())),
            "projects.add" => self.cloud_add_project(p.get("path").and_then(|v| v.as_str()).unwrap_or("")),
            "workspace.current" => Ok(self.workspace.as_ref().map(|w| json!(w.to_string_lossy())).unwrap_or(Value::Null)),
            "agents.list" => Ok(Value::Array(self.agents.iter().map(|a| json!({"id": a.id, "name": a.name, "family": a.family, "model": a.model, "available": a.available})).collect())),
            // The open project's chats, or those of a project the iPhone is working in (`away`, with its live runs).
            // Null: neither, so the relay task reads it from disk.
            "threads.list" => Ok(match self.project_runs(p) { Some(runs) => tc::cloud::serve::threads(runs), None => Value::Null }),
            "thread.get" => Ok(match self.project_runs(p) {
                Some(runs) => match tc::cloud::serve::thread(runs, p.get("thread").and_then(|t| t.as_str()).unwrap_or("")) { Some(v) => v, None => { let _ = call.reply.send(Err("No such chat.".into())); return; } },
                None => Value::Null,
            }),
            "run.stop" => {
                let id = p.get("runId").and_then(|v| v.as_str()).unwrap_or("").to_string();
                if self.all_runs().any(|r| r.id == id && r.status.is_active()) { self.cancel_run(&id); Ok(json!({"ok": true})) } else { Err("That run isn't running.".into()) }
            }
            "thread.send" => { self.cloud_send(call); return; }
            m => Err(format!("Unknown method {m}")),
        };
        let _ = call.reply.send(result);
    }

    /// A folder chosen on the iPhone becomes one of Tensile's projects (a recent), without opening it: the Mac keeps its
    /// screen. Only folders inside the home folder, and not the home folder itself.
    pub(crate) fn cloud_add_project(&mut self, path: &str) -> Result<Value, String> {
        let home = tc::paths::home().canonicalize().unwrap_or_else(|_| tc::paths::home());
        let dir = Path::new(path).canonicalize().map_err(|_| "That folder isn't on this Mac.".to_string())?;
        if !dir.is_dir() { return Err("That isn't a folder.".into()); }
        if !dir.starts_with(&home) || dir == home { return Err("Choose a folder inside your home folder.".into()); }
        let s = dir.to_string_lossy().to_string();
        if !self.settings.recent_workspaces.iter().any(|q| same_dir(Path::new(q), &dir)) {
            // After the open project, so the Mac still reopens what it had open at the next launch.
            let at = usize::from(self.workspace.is_some() && !self.settings.recent_workspaces.is_empty());
            self.settings.recent_workspaces.insert(at, s.clone());
            self.settings.recent_workspaces.truncate(12);
        }
        if let Some(h) = &self.cloud.host { h.event("project.changed", json!({"project": s})); }
        let name = dir.file_name().map(|n| n.to_string_lossy().to_string()).unwrap_or_else(|| s.clone());
        Ok(json!({"path": s, "name": name, "current": self.is_open(&dir)}))
    }

    /// The runs held for `params.project`: the open project's, or the `away` copy of another project.
    fn project_runs(&self, params: &Value) -> Option<&Vec<tc::Run>> {
        let pr = Path::new(params.get("project").and_then(|v| v.as_str())?);
        if self.is_open(pr) { Some(&self.runs) } else { self.away.get(&canon(pr)) }
    }

    /// A message from the iPhone or browser: a new chat, or the next turn of one, in any of Tensile's projects. It runs
    /// in the background: the Mac keeps its open project, screen, composer and attachments.
    fn cloud_send(&mut self, call: AppCall) {
        let p = call.params.clone();
        let Some(project) = p.get("project").and_then(|v| v.as_str()).map(PathBuf::from) else { let _ = call.reply.send(Err("Missing project.".into())); return };
        let message = p.get("message").and_then(|v| v.as_str()).unwrap_or("").trim().to_string();
        if message.is_empty() { let _ = call.reply.send(Err("Type a message first.".into())); return; }
        if !self.projects().iter().any(|x| x["path"].as_str().is_some_and(|q| same_dir(Path::new(q), &project))) {
            let _ = call.reply.send(Err("That project isn't one of Tensile Studio's projects.".into()));
            return;
        }
        let open = self.is_open(&project);
        if !open { self.load_away(&project); }
        if !self.cloud_project_ready(&p) {
            if open || self.away.contains_key(&canon(&project)) {
                // Loaded, but no such chat (it was deleted on the Mac).
                if p.get("thread").and_then(|t| t.as_str()).is_some() && !self.cloud.loading.contains(&canon(&project)) { let _ = call.reply.send(Err("No such chat.".into())); return; }
            }
            self.cloud.pending.push((call, Instant::now()));
            return;
        }
        let agent = p.get("agent").and_then(|v| v.as_str()).filter(|a| self.agent(Some(a)).is_some_and(|x| x.available)).map(String::from);
        // While Grok Bot works for Tensile, a message from outside can't give it more: it may be its own, and would go round.
        let who = agent.clone().or_else(|| match p.get("thread").and_then(|v| v.as_str()) {
            Some(t) => self.project_runs(&p).and_then(|rs| rs.iter().filter(|r| r.thread() == t).max_by_key(|r| r.started_at)).map(|r| r.agent.id.clone()),
            None => self.agent_for(None, &message).map(|a| a.id),
        });
        if who.as_deref() == Some(tc::exec::grok_bot::AGENT_ID) && tc::exec::grok_bot::busy() {
            let _ = call.reply.send(Err("Grok Bot is already working for Tensile Studio. Wait for its answer, or pick another agent.".into()));
            return;
        }
        let before: HashSet<String> = self.all_runs().map(|r| r.id.clone()).collect();
        let thread = p.get("thread").and_then(|v| v.as_str()).map(String::from);
        let result: Result<(), String> = match &thread {
            Some(t) => {
                // Never takes the Mac's own pending attachments.
                let atts = std::mem::take(&mut self.composer_attachments);
                let ok = self.send_follow_up_in(&project, t, tc::FollowUpKind::FollowUp, &message, agent);
                self.composer_attachments = atts;
                if ok { Ok(()) } else { Err("Tensile Studio couldn't send that. The chat may still be working; check the Mac.".into()) }
            }
            None => self.start_remote(&project, message, agent).map(|_| ()),
        };
        if let Err(e) = result { let _ = call.reply.send(Err(e)); return; }
        // A follow-up past the context limit starts a compaction first: that run is the one to follow.
        let started = self.all_runs().find(|r| !before.contains(&r.id) && r.status.is_active()).map(|r| (r.thread().to_string(), r.id.clone()));
        if let Some((_, _)) = &started { if !open { self.toast(format!("Working in {} for your iPhone.", project.file_name().unwrap_or_default().to_string_lossy()), false); } }
        let _ = call.reply.send(match started {
            Some((thread, run)) => Ok(json!({"thread": thread, "runId": run})),
            None => Err("Tensile Studio couldn't start that run. Check the Mac for a message.".into()),
        });
    }

    /// Sends `runs.changed` for live runs in every project (twice a second), and each run once more when it ends.
    fn cloud_push_runs(&mut self) {
        let Some(host) = &self.cloud.host else { return };
        if !matches!(host.status(), Status::Online) || host.clients.lock().is_empty() { self.cloud.was_live.clear(); return; }
        let live: HashSet<String> = self.all_runs().filter(|r| r.status.is_active()).map(|r| r.id.clone()).collect();
        // While something runs: every 500 ms (answers stream in); then once more so the browser sees how it ended.
        if live.is_empty() && self.cloud.was_live.is_empty() { return; }
        if !live.is_empty() && self.cloud.pushed_at.is_some_and(|t| t.elapsed() < Duration::from_millis(500)) { return; }
        // One event per project.
        let mut by: std::collections::BTreeMap<String, Vec<Value>> = Default::default();
        for r in self.all_runs().filter(|r| live.contains(&r.id) || self.cloud.was_live.contains(&r.id)) {
            let mut t = tc::cloud::serve::turn(r);
            t["thread"] = json!(r.thread());
            t["title"] = json!(r.title);
            by.entry(r.workspace_path.clone()).or_default().push(t);
        }
        for (project, runs) in by { host.event("runs.changed", json!({"project": project, "runs": runs})); }
        self.cloud.pushed_at = Some(Instant::now());
        self.cloud.was_live = live;
    }
}

/// Plain words for the relay state (Settings > Cloud, sidebar dot).
pub fn status_line(s: &State) -> (String, egui_color::Kind) {
    use egui_color::Kind::*;
    if s.cloud.account.is_none() { return ("Not linked".into(), Muted); }
    if s.cloud.confirm.is_some() { return ("Waiting for you to allow this link".into(), Warn); }
    if !s.cloud.plan_active() { return ("Needs the Tensile Cloud plan".into(), Warn); }
    if !s.settings.cloud_remote { return ("Remote access is off".into(), Muted); }
    match &s.cloud.status {
        Some(Status::Online) => {
            let n = s.cloud.host.as_ref().map(|h| h.clients.lock().len()).unwrap_or(0);
            (if n > 0 { format!("Online, {n} browser{} connected", if n == 1 { "" } else { "s" }) } else { "Online, reachable from your browser".into() }, Good)
        }
        Some(Status::Connecting) | None => ("Connecting…".into(), Warn),
        Some(Status::Retrying(why)) => (format!("Reconnecting ({why})"), Warn),
        Some(Status::PlanInactive) => ("The plan isn't active".into(), Warn),
        Some(Status::Unlinked) => ("Unlinked".into(), Bad),
        Some(Status::Unconfirmed) => ("Waiting for you to allow this link".into(), Warn),
        Some(Status::Replaced) => ("Paused: another copy of Tensile Studio is using this link. Quit it, then press ⟳".into(), Warn),
        Some(Status::Stopped) => ("Stopped".into(), Muted),
    }
}

pub mod egui_color {
    #[derive(Clone, Copy, PartialEq, Eq)]
    pub enum Kind { Good, Warn, Bad, Muted }
}
