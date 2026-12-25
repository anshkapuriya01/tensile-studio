//! State and background work for the palette, guide and first-run sheets, pull requests, usage limits and the
//! suggested agent. Everything slow runs through `Bg` (off the UI thread); core calls that may still be `todo!()`
//! are wrapped so a panic only disables that feature.
use crate::bridge::{self, g};
use crate::state::State;
use std::collections::{HashMap, HashSet};
use std::path::PathBuf;
use std::time::{Duration, Instant};
use tensile_core as tc;
use tc::advisor::{MachineInfo, TaskSize};
use tc::github::PullRequest;
use tc::skills::SkillCategory;
use tc::{AgentKind, RunStatus};

#[derive(Default)]
pub struct Overlays {
    pub palette: bool,
    pub palette_query: String,
    pub palette_index: usize,
    /// Set when the selection moved by keyboard, so the list scrolls to it.
    pub palette_scroll: bool,
    pub guide: bool,
    pub first_run: bool,
    /// Working and waiting chats (/tasks).
    pub tasks: bool,
    /// Dressing up the character on the message box (/pet).
    pub pet: bool,
    /// Codex's saved limit resets (/resets).
    pub resets: Option<Resets>,
}

/// The saved-resets sheet: what Codex answered, and the reset the user is about to use.
#[derive(Default)]
pub struct Resets {
    pub found: Option<Result<tc::usage::SavedResets, String>>,
    /// Chosen, waiting for "Yes": its id (None = Codex picks) under a key that makes a retry count once.
    pub confirm: Option<(Option<String>, String)>,
    pub using: bool,
}

/// The suggested agent for the composer text: computed off the UI thread, debounced while typing.
#[derive(Clone, Debug, PartialEq)]
pub struct Sugg { pub agent_id: String, pub reason: String, pub is_local: bool, pub size: Option<TaskSize> }

pub struct SuggestState {
    seen: String,
    changed: Instant,
    /// Key (default agent + text) the result belongs to.
    pub for_key: String,
    pub result: Option<Sugg>,
    pub pending: bool,
    speeds: (u64, HashMap<String, f64>),
}
impl Default for SuggestState {
    fn default() -> Self { SuggestState { seen: String::new(), changed: Instant::now(), for_key: String::new(), result: None, pending: false, speeds: (0, HashMap::new()) } }
}
impl SuggestState { pub fn invalidate(&mut self) { self.for_key.clear(); } }

pub const PR_FILTERS: [&str; 4] = ["Open", "Merged", "Closed", "All"];
pub const MERGE_METHODS: [(&str, &str, &str); 3] = [
    ("Squash and merge", "squash", "is merged into {base} as one commit."),
    ("Create a merge commit", "merge", "is merged into {base} with a merge commit that keeps every commit."),
    ("Rebase and merge", "rebase", "is replayed on top of {base}, one commit at a time."),
];

#[derive(Default)]
pub struct PrState {
    /// None until checked; Some(None) when gh is not installed.
    pub gh_path: Option<Option<String>>,
    /// None until checked; Some(None) when gh is not signed in.
    pub login: Option<Option<String>>,
    pub checking: bool,
    pub list: Vec<PullRequest>,
    pub loading: bool,
    pub error: Option<String>,
    pub loaded_key: Option<(PathBuf, usize)>,
    pub filter: usize,
    pub selected: Option<i64>,
    pub detail_for: Option<i64>,
    pub full: Option<PullRequest>,
    pub full_error: Option<String>,
    pub files: Option<Result<Vec<tc::git::FileDiff>, String>>,
    pub open_files: HashSet<String>,
    pub review_text: String,
    pub confirm_merge: Option<i64>,
    pub merge_method: usize,
    pub new_open: bool,
    pub new_title: String,
    pub new_body: String,
    pub new_base: String,
    pub new_head: String,
    pub new_branch: String,
    pub new_draft: bool,
    pub branches: Vec<String>,
    pub publish_open: bool,
    pub publish_name: String,
    pub publish_private: bool,
    pub busy: Option<String>,
}

impl State {
    // MARK: usage limits

    /// Re-reads every CLI's limits once a minute on its own thread; sends a job only when they changed.
    pub fn start_quota_poller(&mut self) {
        let bg = self.bg.clone();
        std::thread::Builder::new().name("quotas".into()).spawn(move || {
            let mut last: Option<Vec<tc::usage::CliQuota>> = None;
            loop {
                if let Some(q) = g("usage::quotas", tc::usage::quotas) {
                    if last.as_ref() != Some(&q) { last = Some(q.clone()); bg.send(Box::new(move |s: &mut State| s.quotas = q)); }
                } else { return; }
                std::thread::sleep(Duration::from_secs(60));
            }
        }).ok();
    }

    pub fn refresh_quotas(&mut self) {
        if self.quotas_loading { return; }
        self.quotas_loading = true;
        self.bg.blocking(|| g("usage::quotas", tc::usage::quotas), |s, r| { s.quotas_loading = false; if let Some(Some(q)) = r { s.quotas = q; } });
    }

    /// Asks every installed agent CLI for its plan limits now (Claude Code's usage endpoint, `codex app-server`,
    /// `grok usage`): at launch, when the app comes back to the front after a while, and from Refresh.
    pub fn refresh_quotas_live(&mut self) {
        if self.quotas_loading { return; }
        self.quotas_loading = true;
        self.quotas_live_at = Some(std::time::Instant::now());
        self.bg.blocking(|| g("usage::refresh_live", tc::usage::refresh_live), |s, r| {
            s.quotas_loading = false;
            s.quotas_live_at = Some(std::time::Instant::now());
            if let Some(Some(q)) = r { s.quotas = q; }
        });
    }

    /// Called every frame: refreshes the limits when the window gains focus and the last ask is over 5 minutes old.
    pub fn quotas_on_focus(&mut self, focused: bool) {
        if focused && !self.was_focused && self.quotas_live_at.is_none_or(|t| t.elapsed() > Duration::from_secs(300)) { self.refresh_quotas_live(); }
        if focused && !self.was_focused && self.agents_found_at.is_some_and(|t| t.elapsed() > Duration::from_secs(1800)) { self.refresh_agents(); }
        self.was_focused = focused;
    }

    // MARK: suggested agent

    /// Called every frame the composer is visible: after ~300 ms without typing, computes the suggestion for the
    /// current text on the blocking pool.
    pub fn tick_suggestion(&mut self) {
        let text = self.composer.trim().to_string();
        if text != self.sug.seen { self.sug.seen = text.clone(); self.sug.changed = Instant::now(); }
        if text.is_empty() { self.sug.result = None; self.sug.for_key.clear(); return; }
        let pref = self.settings.default_agent_id.clone().unwrap_or_default();
        let key = format!("{pref}\u{1}{text}");
        if self.sug.for_key == key || self.sug.pending || self.agents.is_empty() { return; }
        let waited = self.sug.changed.elapsed();
        let debounce = Duration::from_millis(300);
        if waited < debounce { self.bg.ctx.request_repaint_after(debounce - waited); return; }
        self.sug.pending = true;
        let agents: Vec<tc::AgentDescriptor> = self.available_agents().cloned().collect();
        let preferred = self.settings.default_agent_id.clone();
        let version = self.runs_version();
        let local_runs: Option<Vec<tc::Run>> = (self.sug.speeds.0 != version)
            .then(|| self.runs.iter().filter(|r| r.status == RunStatus::Succeeded && r.agent.kind == AgentKind::Local).cloned().collect());
        let cached = self.sug.speeds.1.clone();
        let t2 = text.clone();
        self.bg.blocking(move || {
            let speeds = match local_runs { Some(r) => g("advisor::measured_speeds", || tc::advisor::measured_speeds(&r)).unwrap_or_default(), None => cached };
            let out = (|| {
                let size = g("advisor::TaskSize::from_prompt", || TaskSize::from_prompt(&t2))?;
                let cat = g("skills::task_category_for_prompt", || SkillCategory::task_category_for_prompt(&t2)).unwrap_or_else(|| "general".into());
                let machine = g("advisor::MachineInfo::current", MachineInfo::current)?;
                let sg = g("advisor::suggest", || tc::advisor::suggest(size, &cat, &agents, &machine, preferred.as_deref(), &speeds))?;
                Some(sg.map(|x| Sugg { agent_id: x.agent_id, reason: x.reason, is_local: x.is_local, size: Some(x.size) }))
            })();
            (out, speeds)
        }, move |s, r| {
            s.sug.pending = false;
            let (adv, speeds) = r.unwrap_or((None, HashMap::new()));
            s.sug.speeds = (version, speeds);
            s.sug.for_key = key;
            // The advisor's answer; when it is missing (engine not ready) or found nothing, the simple rule.
            s.sug.result = adv.flatten().filter(|x| s.agent(Some(&x.agent_id)).is_some()).or_else(|| s.simple_suggestion(&text));
        });
    }

    /// The suggestion for `goal`: the computed one when it belongs to this text, else the simple rule.
    pub fn suggested_for(&self, goal: &str) -> Option<Sugg> {
        let pref = self.settings.default_agent_id.clone().unwrap_or_default();
        if self.sug.for_key == format!("{pref}\u{1}{}", goal.trim()) { return self.sug.result.clone(); }
        self.simple_suggestion(goal)
    }

    pub fn simple_suggestion(&self, prompt: &str) -> Option<Sugg> {
        self.suggestion(prompt).map(|(agent_id, reason)| Sugg { is_local: self.agent(Some(&agent_id)).is_some_and(|a| a.kind == AgentKind::Local), agent_id, reason, size: None })
    }

    /// True when the picked agent already matches the suggestion: the same agent, or any strong agent (CLI or
    /// cloud) when no local model was suggested (AppStore.agrees).
    pub fn agrees(&self, sg: &Sugg, chosen: Option<&str>) -> bool {
        if Some(sg.agent_id.as_str()) == chosen { return true; }
        if sg.is_local { return false; }
        self.agent(chosen).is_some_and(|a| matches!(a.kind, AgentKind::CliAgent | AgentKind::Cloud))
    }

    /// Each local model's fit on this Mac (Library > Models), computed once per discovery.
    pub fn ensure_assessments(&mut self) {
        if self.assessments.is_some() || self.assessing || self.agents.is_empty() { return; }
        self.assessing = true;
        let agents: Vec<tc::AgentDescriptor> = self.agents.iter().filter(|a| a.kind == AgentKind::Local).cloned().collect();
        let runs: Vec<tc::Run> = self.runs.iter().filter(|r| r.status == RunStatus::Succeeded && r.agent.kind == AgentKind::Local).cloned().collect();
        self.bg.blocking(move || {
            let speeds = g("advisor::measured_speeds", || tc::advisor::measured_speeds(&runs)).unwrap_or_default();
            let machine = g("advisor::MachineInfo::current", MachineInfo::current);
            let mut out = HashMap::new();
            if let Some(m) = &machine {
                for a in &agents {
                    if let Some(x) = g("advisor::assess", || tc::advisor::assess(a, m, speeds.get(&a.id).copied())) { out.insert(a.id.clone(), x); }
                }
            }
            (machine, out)
        }, |s, r| { s.assessing = false; s.assessments = Some(r.unwrap_or((None, HashMap::new()))); });
    }

    // MARK: pull requests

    pub fn check_github(&mut self) {
        if self.pr.checking { return; }
        self.pr.checking = true;
        self.bg.future(|| async {
            let path = State::which("gh");
            let login = if path.is_some() { tc::github::login().await } else { None };
            (path, login)
        }, |s, r| {
            match r {
                Some((path, login)) => { s.pr.checking = false; s.pr.gh_path = Some(path); s.pr.login = Some(login); }
                None => {
                    // tensile-core github::login not ready: the older git::github::login does the same.
                    s.bg.future(|| async { let path = State::which("gh"); let login = if path.is_some() { tc::git::github::login().await } else { None }; (path, login) },
                        |s, r| { s.pr.checking = false; let (p, l) = r.unwrap_or((None, None)); s.pr.gh_path = Some(p); s.pr.login = Some(l); });
                }
            }
        });
    }

    /// Called every frame the Pull requests section is visible.
    pub fn pulls_appeared(&mut self) {
        if self.pr.gh_path.is_none() && !self.pr.checking { self.check_github(); }
        let Some(ws) = self.workspace.clone() else { return };
        let github = self.git_status.as_ref().is_some_and(|g| g.is_github());
        if github && self.pr.login.as_ref().is_some_and(|l| l.is_some()) && !self.pr.loading && self.pr.loaded_key.as_ref() != Some(&(ws.clone(), self.pr.filter)) {
            self.load_prs();
        }
    }

    pub fn load_prs(&mut self) {
        let Some(ws) = self.workspace.clone() else { return };
        self.pr.loading = true;
        let filter = self.pr.filter;
        self.pr.loaded_key = Some((ws.clone(), filter));
        let state = PR_FILTERS[filter].to_lowercase();
        self.bg.future(move || async move { tc::github::pull_requests(&ws, &state).await }, move |s, r| {
            s.pr.loading = false;
            if s.pr.filter != filter { return; }
            match r {
                Some(Ok(list)) => {
                    s.pr.list = list;
                    s.pr.error = None;
                    if !s.pr.selected.is_some_and(|n| s.pr.list.iter().any(|p| p.number == n)) {
                        if let Some(n) = s.pr.list.first().map(|p| p.number) { s.select_pr(n); } else { s.pr.selected = None; }
                    }
                }
                Some(Err(e)) => s.pr.error = Some(e),
                None => s.pr.error = Some("Pull requests aren't available yet (tensile-core github::pull_requests).".into()),
            }
        });
    }

    pub fn select_pr(&mut self, n: i64) {
        self.pr.selected = Some(n);
        if self.pr.detail_for == Some(n) { return; }
        let Some(ws) = self.workspace.clone() else { return };
        self.pr.detail_for = Some(n);
        self.pr.full = None;
        self.pr.full_error = None;
        self.pr.files = None;
        self.pr.open_files.clear();
        self.pr.review_text.clear();
        let w2 = ws.clone();
        self.bg.future(move || async move { tc::github::pull_request(&w2, n).await }, move |s, r| {
            if s.pr.detail_for != Some(n) { return; }
            match r {
                Some(Ok(p)) => s.pr.full = Some(p),
                Some(Err(e)) => s.pr.full_error = Some(format!("Couldn't load the description and checks: {e}")),
                None => s.pr.full_error = Some("The description and checks aren't available yet (tensile-core github::pull_request).".into()),
            }
        });
        self.bg.future(move || async move { tc::github::pull_request_diff(&ws, n).await }, move |s, r| {
            if s.pr.detail_for != Some(n) { return; }
            let r = r.unwrap_or_else(|| Err("The diff isn't available yet (tensile-core github::pull_request_diff).".into()));
            if let Ok(files) = &r { s.pr.open_files = files.iter().take(3).map(|f| f.path.clone()).collect(); }
            s.pr.files = Some(r);
        });
    }

    fn pr_action(&mut self, label: &str, f: impl FnOnce(PathBuf) -> std::pin::Pin<Box<dyn std::future::Future<Output = Result<String, String>>>> + Send + 'static,
                 after: impl FnOnce(&mut State, bool) + Send + 'static) {
        let Some(ws) = self.workspace.clone() else { return };
        if self.pr.busy.is_some() { return; }
        self.pr.busy = Some(label.to_string());
        self.bg.future(move || f(ws), move |s, r| {
            s.pr.busy = None;
            let ok = matches!(r, Some(Ok(_)));
            match r {
                Some(Ok(m)) => { if !m.is_empty() { s.toast(m, false) } }
                Some(Err(e)) => s.toast(e, true),
                None => s.toast("GitHub actions aren't available yet (tensile-core github).", true),
            }
            s.refresh_git();
            after(s, ok);
        });
    }

    fn reload_pr(&mut self, n: i64) {
        self.pr.detail_for = None;
        self.pr.loaded_key = None;
        self.select_pr(n);
    }

    pub fn checkout_pr(&mut self, pr: &PullRequest) {
        let (n, head) = (pr.number, pr.head_ref.clone());
        self.pr_action(&format!("Checking out #{n}"), move |ws| Box::pin(async move { tc::github::checkout(&ws, n).await.map(|_| format!("Checked out {head}.")) }), |s, _| { s.tree.clear(); });
    }

    pub fn merge_pr(&mut self, n: i64, method: usize) {
        let m = MERGE_METHODS[method.min(2)].1.to_string();
        self.pr_action(&format!("Merging #{n}"), move |ws| Box::pin(async move { tc::github::merge(&ws, n, &m).await.map(|_| format!("Merged #{n}.")) }), move |s, _| s.reload_pr(n));
    }

    /// event: "approve", "request-changes" or "comment" (a plain comment).
    pub fn review_pr(&mut self, n: i64, event: &'static str) {
        let body = self.pr.review_text.trim().to_string();
        if event != "approve" && body.is_empty() { self.toast("Write something first.", true); return; }
        let label = match event { "approve" => "Approving", "request-changes" => "Requesting changes", _ => "Commenting" };
        self.pr_action(label, move |ws| Box::pin(async move {
            match event {
                "comment" => tc::github::comment(&ws, n, &body).await.map(|_| format!("Commented on #{n}.")),
                "approve" => tc::github::review(&ws, n, "approve", &body).await.map(|_| format!("Approved #{n}.")),
                _ => tc::github::review(&ws, n, "request-changes", &body).await.map(|_| format!("Requested changes on #{n}.")),
            }
        }), move |s, ok| { if ok { s.pr.review_text.clear(); s.reload_pr(n); } });
    }

    pub fn open_new_pr(&mut self) {
        let Some(ws) = self.workspace.clone() else { return };
        let g = self.git_status.clone();
        self.pr.new_open = true;
        self.pr.new_head = g.as_ref().map(|g| g.branch.clone()).unwrap_or_default();
        self.pr.new_title = self.git_log.first().map(|c| c.subject.clone()).unwrap_or_else(|| self.pr.new_head.clone());
        self.pr.new_body = self.git_log.iter().take(10).map(|c| format!("- {}", c.subject)).collect::<Vec<_>>().join("\n");
        self.pr.new_branch = format!("tensile/{}", bridge::slug(&self.pr.new_title).split('-').take(4).collect::<Vec<_>>().join("-"));
        self.pr.new_draft = false;
        if self.pr.new_base.is_empty() { self.pr.new_base = "main".into(); }
        self.bg.future(move || async move { (tc::git::default_branch(&ws).await, tc::git::branches(&ws).await) }, |s, r| {
            if let Some((base, branches)) = r { s.pr.new_base = base; s.pr.branches = branches; }
        });
    }

    pub fn create_pr(&mut self) {
        let (title, body, base, draft) = (self.pr.new_title.trim().to_string(), self.pr.new_body.clone(), self.pr.new_base.clone(), self.pr.new_draft);
        let on_base = self.pr.new_head == base;
        let new_branch = on_base.then(|| self.pr.new_branch.trim().to_string());
        let mut head = self.pr.new_head.clone();
        if title.is_empty() { self.toast("Give the pull request a title.", true); return; }
        if new_branch.as_ref().is_some_and(|b| b.is_empty()) { self.toast("Name the new branch for this pull request.", true); return; }
        self.pr_action("Opening pull request", move |ws| Box::pin(async move {
            if let Some(b) = &new_branch { tc::git::checkout(&ws, b, true).await?; head = b.clone(); }
            tc::git::push(&ws).await?;
            let url = tc::github::create_pull_request(&ws, &title, &body, &base, &head, draft).await?;
            Ok(format!("Opened {url}"))
        }), |s, ok| {
            if ok { s.pr.new_open = false; s.pr.loaded_key = None; s.pr.filter = 0; }
        });
    }

    pub fn publish_repo(&mut self) {
        let name = self.pr.publish_name.trim().to_string();
        if name.is_empty() { self.toast("Name the repository first.", true); return; }
        let private = self.pr.publish_private;
        let gs = self.git_status.clone();
        let desc = self.threads().last().map(|t| views_cut(&self.runs[t.runs[0]].prompt, 300));
        self.pr_action("Publishing to GitHub", move |ws| Box::pin(async move {
            if !tc::git::is_repo(&ws) { tc::git::init(&ws).await?; }
            let has_commits = gs.as_ref().is_some_and(|g| g.has_commits);
            if !has_commits || gs.as_ref().is_some_and(|g| !g.files.is_empty()) {
                let _ = tc::git::commit_with(&ws, if has_commits { "Save work before publishing" } else { "Initial commit" }, true).await;
            }
            let url = tc::github::publish(&ws, &name, private, desc.as_deref()).await?;
            Ok(if url.is_empty() { "Published to GitHub.".into() } else { format!("Published: {url}") })
        }), |s, ok| { if ok { s.pr.publish_open = false; s.pr.loaded_key = None; } });
    }
}

fn views_cut(s: &str, n: usize) -> String { crate::views::cut(s, n).to_string() }
