//! The seam between the UI and tensile-core: panic-safe calls (core functions may still be `todo!()` while the
//! engine is being built), background runners on the tokio runtime that hand results back to the UI thread, and
//! small fallbacks so the UI stays usable (settings, runs, file tree, skills, memory) until core lands.
use crate::state::State;
use eframe::egui;
use parking_lot::Mutex;
use std::collections::HashSet;
use std::panic::{catch_unwind, AssertUnwindSafe};
use std::path::{Path, PathBuf};
use std::sync::mpsc::Sender;
use std::sync::{Arc, OnceLock};
use tensile_core as tc;
use tc::{Run, RunStatus, Skill, SkillOrigin};

/// A closure run on the UI thread with the app state.
pub type Job = Box<dyn FnOnce(&mut State) + Send>;

static MISSING: OnceLock<Mutex<HashSet<&'static str>>> = OnceLock::new();
fn missing() -> &'static Mutex<HashSet<&'static str>> { MISSING.get_or_init(|| Mutex::new(HashSet::new())) }

/// Calls a core function; None when it panicked (not implemented yet). After one panic the function is skipped
/// for the rest of the session, so a missing function costs nothing per frame.
pub fn g<T>(key: &'static str, f: impl FnOnce() -> T) -> Option<T> {
    if missing().lock().contains(key) { return None; }
    match catch_unwind(AssertUnwindSafe(f)) {
        Ok(v) => Some(v),
        Err(_) => { missing().lock().insert(key); None }
    }
}

/// Core first, the fallback when core panicked.
pub fn or<T>(key: &'static str, f: impl FnOnce() -> T, fallback: impl FnOnce() -> T) -> T { g(key, f).unwrap_or_else(fallback) }

/// Names of core functions that panicked this session (shown in the status bar tooltip).
pub fn missing_list() -> Vec<&'static str> { let mut v: Vec<_> = missing().lock().iter().copied().collect(); v.sort(); v }

/// Quiet `todo!()` panics (they are expected while the engine is incomplete); everything else prints normally.
pub fn install_panic_hook() {
    let default = std::panic::take_hook();
    std::panic::set_hook(Box::new(move |info| {
        let msg = info.payload().downcast_ref::<&str>().map(|s| s.to_string())
            .or_else(|| info.payload().downcast_ref::<String>().cloned()).unwrap_or_default();
        if msg.contains("not yet implemented") || msg.contains("not implemented") {
            if let Some(loc) = info.location() { eprintln!("[tensile] core not implemented yet: {}:{}", loc.file(), loc.line()); }
            return;
        }
        default(info);
    }));
}

/// Background work. Results come back as jobs applied on the UI thread before the next frame.
#[derive(Clone)]
pub struct Bg {
    pub rt: Arc<tokio::runtime::Runtime>,
    pub tx: Sender<Job>,
    pub ctx: egui::Context,
}

impl Bg {
    /// Sends a job to the UI thread (from any thread).
    pub fn send(&self, job: Job) { let _ = self.tx.send(job); self.ctx.request_repaint(); }

    /// Runs blocking work on the blocking pool; `done` gets None if it panicked.
    pub fn blocking<T: Send + 'static>(&self, f: impl FnOnce() -> T + Send + 'static, done: impl FnOnce(&mut State, Option<T>) + Send + 'static) {
        let tx = self.tx.clone();
        let ctx = self.ctx.clone();
        self.rt.spawn(async move {
            let r = tokio::task::spawn_blocking(move || catch_unwind(AssertUnwindSafe(f)).ok()).await.ok().flatten();
            let _ = tx.send(Box::new(move |s: &mut State| done(s, r)));
            ctx.request_repaint();
        });
    }

    /// Runs a future built inside a worker thread (so it need not be Send) and hands the result back.
    pub fn future<T: Send + 'static, F: std::future::Future<Output = T> + 'static>(
        &self, make: impl FnOnce() -> F + Send + 'static, done: impl FnOnce(&mut State, Option<T>) + Send + 'static) {
        let h = self.rt.handle().clone();
        self.blocking(move || h.block_on(make()), done)
    }
}

// MARK: - formatting (Fmt in Theme.swift)

pub fn fmt_ms(v: Option<f64>) -> String {
    match v {
        None => "–".into(),
        Some(v) if v < 1000.0 => format!("{:.0} ms", v),
        Some(v) if v < 60_000.0 => format!("{:.1} s", v / 1000.0),
        Some(v) => { let s = (v / 1000.0) as i64; format!("{}m {}s", s / 60, s % 60) }
    }
}
pub fn fmt_tokens(n: i64) -> String {
    if n >= 1_000_000 { format!("{:.2}M", n as f64 / 1e6) } else if n >= 10_000 { format!("{:.1}k", n as f64 / 1e3) } else {
        let s = n.to_string();
        let mut out = String::new();
        for (i, c) in s.chars().enumerate() { if i > 0 && (s.len() - i) % 3 == 0 && c != '-' { out.push(','); } out.push(c); }
        out
    }
}
pub fn fmt_cost(v: Option<f64>) -> String {
    match v { None => "–".into(), Some(v) if v == 0.0 => "$0".into(), Some(v) if v < 0.01 => format!("${:.4}", v), Some(v) => format!("${:.2}", v) }
}
pub fn fmt_bytes(n: i64) -> String {
    let n = n as f64;
    if n <= 0.0 { "0 B".into() } else if n < 1000.0 { format!("{} bytes", n as i64) } else if n < 1e6 { format!("{:.0} KB", n / 1e3) } else if n < 1e9 { format!("{:.1} MB", n / 1e6) } else { format!("{:.2} GB", n / 1e9) }
}
pub fn fmt_relative(d: chrono::DateTime<chrono::Utc>) -> String {
    let s = (chrono::Utc::now() - d).num_seconds();
    if s < 0 { return "now".into(); }
    if s < 60 { format!("{s} sec. ago") } else if s < 3600 { format!("{} min. ago", s / 60) } else if s < 86400 { format!("{} hr. ago", s / 3600) } else if s < 86400 * 7 { format!("{} days ago", s / 86400) } else { d.with_timezone(&chrono::Local).format("%b %-d").to_string() }
}
pub fn elapsed_ms(d: chrono::DateTime<chrono::Utc>) -> f64 { (chrono::Utc::now() - d).num_milliseconds() as f64 }

pub fn tilde(p: &str) -> String {
    or("shell::tilde", || tc::shell::tilde(p), || {
        let home = std::env::var("HOME").unwrap_or_default();
        if !home.is_empty() && p.starts_with(&home) { format!("~{}", &p[home.len()..]) } else { p.to_string() }
    })
}

pub fn home() -> PathBuf { or("paths::home", tc::paths::home, || PathBuf::from(std::env::var("HOME").unwrap_or_else(|_| "/".into()))) }
pub fn tensile_root() -> PathBuf {
    or("paths::tensile_root", tc::paths::tensile_root, || std::env::var("TENSILE_HOME").map(PathBuf::from).unwrap_or_else(|_| home().join(".tensile")))
}
pub fn app_support() -> PathBuf { or("paths::app_support", tc::paths::app_support, || home().join("Library/Application Support/TensileStudio")) }
pub fn skills_dir() -> PathBuf { or("paths::skills_dir", tc::paths::skills_dir, || tensile_root().join("skills")) }

/// Run's agent and model label: "Claude Code · claude-opus" (Run.modelLabel).
pub fn model_label(r: &Run) -> String {
    let reported = r.environment.get("model").filter(|m| !m.is_empty());
    let model = if r.agent.model == "default" { reported.cloned().unwrap_or_else(|| "default model".into()) } else { r.agent.model.clone() };
    format!("{} · {}", r.agent.family, model)
}

/// One line naming what a tool step did (ToolCall.summary in AgentLoop.swift).
pub fn tool_summary(input: &str) -> String {
    let obj = serde_json::from_str::<serde_json::Value>(input).ok().and_then(|v| v.as_object().cloned()).unwrap_or_default();
    let keys = ["command", "path", "file_path", "notebook_path", "pattern", "query", "url", "action", "name", "description", "prompt"];
    let mut parts: Vec<String> = vec![];
    for k in keys { if let Some(v) = obj.get(k).and_then(|v| v.as_str()) { if !v.is_empty() { parts.push(v.to_string()); break; } } }
    if parts.is_empty() { if let Some(u) = obj.get("urls").and_then(|v| v.as_array()) { parts.push(u.iter().filter_map(|x| x.as_str()).collect::<Vec<_>>().join(", ")); } }
    if let Some(a) = obj.get("app").and_then(|v| v.as_str()) { parts.push(a.to_string()); }
    if parts.is_empty() { if let Some(c) = obj.get("code").and_then(|v| v.as_str()) { parts.push(c.lines().next().unwrap_or(c).to_string()); } }
    if parts.is_empty() { parts.push(if obj.is_empty() { input.to_string() } else { let mut k: Vec<_> = obj.keys().cloned().collect(); k.sort(); k.truncate(3); k.join(", ") }); }
    let line = parts.join(" · ").replace('\n', " ");
    if line.chars().count() > 140 { format!("{}…", line.chars().take(137).collect::<String>()) } else { line }
}

/// The report minus the `Title:` line (leading or trailing) the agent added for the chat's name.
pub fn without_title_line(s: &str) -> String { tc::text::without_title_line(s) }

pub fn needs_input(answer: &str) -> Option<String> {
    or("text::needs_input_question", || tc::text::needs_input_question(answer), || {
        answer.lines().rev().find_map(|l| {
            let t = l.trim().trim_start_matches(['*', '_', '#', ' ']);
            t.strip_prefix("Needs input:").map(|q| q.trim().trim_end_matches(['*', '_']).trim().to_string()).filter(|q| !q.is_empty())
        })
    })
}

pub fn run_title(prompt: &str) -> String {
    or("text::run_title", || tc::text::run_title(prompt), || {
        let words: Vec<&str> = prompt.split_whitespace().take(8).collect();
        let mut t = words.join(" ");
        if t.chars().count() > 48 { t = format!("{}…", t.chars().take(47).collect::<String>()); }
        if t.is_empty() { "Untitled".into() } else { t }
    })
}

pub fn title_from_answer(answer: &str) -> Option<String> {
    or("text::title_from_answer", || tc::text::title_from_answer(answer), || {
        let first = answer.trim().lines().next()?.trim().to_string();
        let lower = first.to_lowercase();
        lower.starts_with("title:").then(|| first[6..].trim().trim_matches(['*', '"']).to_string()).filter(|t| !t.is_empty() && t.len() < 80)
    })
}

/// Project folder name from a title (Projects.slug).
pub fn slug(s: &str) -> String {
    let mut out = String::new();
    for c in s.to_lowercase().chars() {
        if c.is_ascii_alphanumeric() { out.push(c) } else if !out.ends_with('-') && !out.is_empty() { out.push('-') }
    }
    let out: String = out.trim_matches('-').chars().take(40).collect();
    if out.is_empty() { "project".into() } else { out.trim_end_matches('-').to_string() }
}
pub fn free_folder(parent: &Path, name: &str) -> PathBuf {
    let mut p = parent.join(name);
    let mut i = 2;
    while p.exists() { p = parent.join(format!("{name}-{i}")); i += 1; }
    p
}

// MARK: - fallbacks (used only while the matching core function is missing)

pub mod fallback {
    use super::*;

    pub fn settings_file() -> PathBuf { app_support().join("settings.json") }

    pub fn load_settings() -> tc::settings::StudioSettings {
        std::fs::read(settings_file()).ok().and_then(|b| serde_json::from_slice(&b).ok()).unwrap_or_default()
    }
    pub fn save_settings(s: &tc::settings::StudioSettings) {
        let _ = std::fs::create_dir_all(app_support());
        if let Ok(b) = serde_json::to_vec_pretty(s) { let _ = std::fs::write(settings_file(), b); }
    }
    pub fn projects_path(s: &tc::settings::StudioSettings) -> PathBuf {
        s.projects_dir.clone().map(PathBuf::from).unwrap_or_else(|| home().join("TensileProjects"))
    }

    pub fn prepare_ws(ws: &Path) {
        let dir = ws.join(".tensile");
        let _ = std::fs::create_dir_all(dir.join("runs"));
        let ig = dir.join(".gitignore");
        if !ig.exists() { let _ = std::fs::write(ig, "*\n"); }
    }

    pub fn load_runs(ws: &Path) -> Vec<Run> {
        let dir = ws.join(".tensile/runs");
        let mut out: Vec<Run> = std::fs::read_dir(dir).into_iter().flatten().flatten()
            .filter(|e| e.path().extension().is_some_and(|x| x == "json"))
            .filter_map(|e| std::fs::read(e.path()).ok())
            .filter_map(|b| serde_json::from_slice::<Run>(&b).ok())
            .map(|mut r| { if r.status.is_active() { r.status = RunStatus::Cancelled; if r.error.is_none() { r.error = Some("Interrupted (the app quit during the run)".into()); } } r })
            .collect();
        out.sort_by(|a, b| b.started_at.cmp(&a.started_at));
        out
    }
    pub fn save_run(r: &Run) {
        let dir = Path::new(&r.workspace_path).join(".tensile/runs");
        let _ = std::fs::create_dir_all(&dir);
        if let Ok(b) = serde_json::to_vec_pretty(r) { let _ = std::fs::write(dir.join(format!("{}.json", r.id)), b); }
    }
    pub fn delete_run(ws: &Path, id: &str) { let _ = std::fs::remove_file(ws.join(format!(".tensile/runs/{id}.json"))); }

    pub const SKIP: [&str; 9] = [".git", "node_modules", ".build", "target", ".tensile", "dist", ".next", "__pycache__", ".DS_Store"];

    pub fn list_dir(dir: &Path) -> Vec<tc::workspace::TreeEntry> {
        let mut v: Vec<tc::workspace::TreeEntry> = std::fs::read_dir(dir).into_iter().flatten().flatten().filter_map(|e| {
            let name = e.file_name().to_string_lossy().to_string();
            if SKIP.contains(&name.as_str()) { return None; }
            let is_dir = e.file_type().map(|t| t.is_dir()).unwrap_or(false);
            Some(tc::workspace::TreeEntry { name, path: e.path().to_string_lossy().to_string(), is_dir, depth: 0 })
        }).collect();
        v.sort_by(|a, b| b.is_dir.cmp(&a.is_dir).then(a.name.to_lowercase().cmp(&b.name.to_lowercase())));
        v
    }

    pub fn read_text(p: &Path, limit: usize) -> Option<String> {
        let b = std::fs::read(p).ok()?;
        let b = &b[..b.len().min(limit)];
        if b.iter().take(8000).any(|&c| c == 0) { return None; }
        Some(String::from_utf8_lossy(b).to_string())
    }

    /// Every file under `root` (relative paths), for the explorer filter.
    pub fn walk(root: &Path, limit: usize) -> Vec<String> {
        let mut out = vec![];
        let mut stack = vec![root.to_path_buf()];
        while let Some(d) = stack.pop() {
            for e in std::fs::read_dir(&d).into_iter().flatten().flatten() {
                let name = e.file_name().to_string_lossy().to_string();
                if SKIP.contains(&name.as_str()) { continue; }
                let p = e.path();
                // Build output folders (Cargo's target-* dirs and other caches mark themselves with CACHEDIR.TAG).
                if e.file_type().map(|t| t.is_dir()).unwrap_or(false) { if !p.join("CACHEDIR.TAG").exists() { stack.push(p); } } else {
                    out.push(p.strip_prefix(root).unwrap_or(&p).to_string_lossy().to_string());
                    if out.len() >= limit { return out; }
                }
            }
        }
        out.sort();
        out
    }

    fn frontmatter(raw: &str) -> Vec<(String, String)> {
        let mut out = vec![];
        let mut lines = raw.lines();
        if lines.next().map(|l| l.trim()) != Some("---") { return out; }
        for l in lines {
            if l.trim() == "---" { break; }
            if let Some((k, v)) = l.split_once(':') {
                if !k.starts_with(' ') { out.push((k.trim().to_string(), v.trim().trim_matches(['"', '\'']).to_string())); }
            }
        }
        out
    }

    pub fn skill_body(raw: &str) -> String {
        let t = raw.trim_start();
        if let Some(rest) = t.strip_prefix("---") { if let Some(i) = rest.find("\n---") { return rest[i + 4..].trim_start().to_string(); } }
        raw.to_string()
    }

    pub fn load_skills() -> Vec<Skill> {
        let root = skills_dir();
        let mut out = vec![];
        let mut stack = vec![(root.clone(), 0usize)];
        while let Some((d, depth)) = stack.pop() {
            let md = d.join("SKILL.md");
            if md.is_file() {
                let raw = std::fs::read_to_string(&md).unwrap_or_default();
                let fm = frontmatter(&raw);
                let get = |k: &str| fm.iter().find(|x| x.0 == k).map(|x| x.1.clone());
                let folder = d.file_name().map(|x| x.to_string_lossy().to_string()).unwrap_or_default();
                let rel = d.strip_prefix(&root).map(|x| x.to_string_lossy().to_string()).unwrap_or_default();
                let group = rel.split('/').next().filter(|g| rel.contains('/') && !g.is_empty()).map(String::from);
                let tags = get("tags").map(|t| t.trim_matches(['[', ']']).split(',').map(|x| x.trim().trim_matches(['"', '\'']).to_string()).filter(|x| !x.is_empty()).collect()).unwrap_or_default();
                let mut files: Vec<String> = vec![];
                for sub in ["references", "templates", "scripts", "assets"] {
                    for e in std::fs::read_dir(d.join(sub)).into_iter().flatten().flatten() { files.push(format!("{sub}/{}", e.file_name().to_string_lossy())); }
                }
                files.insert(0, "SKILL.md".into());
                out.push(Skill {
                    name: get("name").unwrap_or_else(|| folder.clone()), folder, description: get("description").unwrap_or_default(), tags,
                    always: get("always").is_some_and(|v| v == "true"), origin: SkillOrigin::Installed, path: d.to_string_lossy().to_string(),
                    files, imported_from: None, declared_category: get("category"), source_ref: None, priority: None, group,
                    relative_path: Some(rel),
                });
                continue;
            }
            if depth < 3 {
                for e in std::fs::read_dir(&d).into_iter().flatten().flatten() {
                    if e.file_type().map(|t| t.is_dir()).unwrap_or(false) && !e.file_name().to_string_lossy().starts_with('.') { stack.push((e.path(), depth + 1)); }
                }
            }
        }
        out.sort_by(|a, b| a.name.to_lowercase().cmp(&b.name.to_lowercase()));
        out
    }

    pub fn memory_file(user: bool) -> PathBuf { tensile_root().join("memories").join(if user { "USER.md" } else { "MEMORY.md" }) }
    pub fn memory_entries(user: bool) -> Vec<String> {
        std::fs::read_to_string(memory_file(user)).unwrap_or_default().split("\n§\n").map(|s| s.trim().to_string()).filter(|s| !s.is_empty()).collect()
    }
    pub fn save_memory(user: bool, entries: &[String]) -> anyhow::Result<()> {
        let f = memory_file(user);
        if let Some(p) = f.parent() { std::fs::create_dir_all(p)?; }
        std::fs::write(f, entries.join("\n§\n"))?;
        Ok(())
    }

    pub fn which(name: &str) -> Option<String> {
        let path = std::env::var("PATH").unwrap_or_default();
        let home = home();
        let extra = [home.join(".cargo/bin"), PathBuf::from("/opt/homebrew/bin"), PathBuf::from("/usr/local/bin"), home.join(".local/bin")];
        path.split(':').map(PathBuf::from).chain(extra).map(|d| d.join(name)).find(|p| p.is_file()).map(|p| p.to_string_lossy().to_string())
    }
}

/// Settings helpers that go through core when it is ready.
pub trait SettingsIo { fn load_any() -> Self; fn save_any(&self); fn projects_any(&self) -> PathBuf; }
impl SettingsIo for tc::settings::StudioSettings {
    fn load_any() -> Self { or("settings::load", tc::settings::StudioSettings::load, fallback::load_settings) }
    fn save_any(&self) { let s = self.clone(); if g("settings::save", || s.save()).is_none() { fallback::save_settings(self) } }
    fn projects_any(&self) -> PathBuf { or("settings::projects_path", || self.projects_path(), || fallback::projects_path(self)) }
}
