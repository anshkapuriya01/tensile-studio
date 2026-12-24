//! Browser/computer control and command access permission gate, app side. Same file protocol as
//! ControlPermissions.swift and resources/Scripts/tensile_permissions.py (policy.json, requests/, answers/, grants/,
//! app.alive), plus results/ for commands the app runs on an agent's behalf (tensile_run.py).
//!
//!   policy.json            {"browser": "ask", "computer": "ask", "command": "ask"}   ask (default) | allow | deny
//!   requests/<id>.json     a script waiting for an answer: kind, what, agent, thread, workspace, created
//!                          (+ exec {command, cwd, timeout}, token, run for tensile_run.py)
//!   answers/<id>.json      the app's answer: {"decision": "once" | "thread" | "always" | "deny"}
//!   results/<id>.json      an allowed exec request's outcome: {"exit_code", "output", "timed_out"}
//!   grants/<kind>--<thread>   "allow for this chat" grants
//!   app.alive              touched by the app every few seconds, so a script knows someone can answer
use once_cell::sync::Lazy;
use parking_lot::Mutex;
use serde::{Deserialize, Serialize};
use std::collections::{HashMap, HashSet};
use std::path::PathBuf;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum ControlKind { Browser, Computer, Command, Connector }
impl ControlKind {
    pub const ALL: [ControlKind; 4] = [ControlKind::Browser, ControlKind::Computer, ControlKind::Command, ControlKind::Connector];
    pub fn raw(self) -> &'static str { match self { ControlKind::Browser => "browser", ControlKind::Computer => "computer", ControlKind::Command => "command", ControlKind::Connector => "connector" } }
    pub fn title(self) -> &'static str { match self { ControlKind::Browser => "Browser control", ControlKind::Computer => "Computer control", ControlKind::Command => "Command access", ControlKind::Connector => "Connector access" } }
    pub fn detail(self) -> &'static str {
        match self {
            ControlKind::Browser => "Drive a browser (Obscura, or Chrome when a window is needed): open pages, click, type, read pages and take screenshots. Logins made there are kept.",
            ControlKind::Computer => "Use native Mac apps in the background: take screenshots, click, type and press keys.",
            ControlKind::Command => "Run a command that isn't pre-approved, or work outside the project: other folders, your home folder, global installs and system tools. You see exactly what will run first.",
            ControlKind::Connector => "Use a connector's tool that can change something in the connected service. Tools a connector marks as read-only never ask.",
        }
    }
    pub fn from_raw(s: &str) -> Option<ControlKind> { ControlKind::ALL.into_iter().find(|k| k.raw() == s) }
}
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum ControlPolicy { Ask, Allow, Deny }
impl ControlPolicy {
    pub const ALL: [ControlPolicy; 3] = [ControlPolicy::Ask, ControlPolicy::Allow, ControlPolicy::Deny];
    pub fn title(self) -> &'static str { match self { ControlPolicy::Ask => "Ask me", ControlPolicy::Allow => "Always allow", ControlPolicy::Deny => "Never" } }
    pub fn raw(self) -> &'static str { match self { ControlPolicy::Ask => "ask", ControlPolicy::Allow => "allow", ControlPolicy::Deny => "deny" } }
    pub fn from_raw(s: &str) -> Option<ControlPolicy> { ControlPolicy::ALL.into_iter().find(|p| p.raw() == s) }
}
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum ControlDecision { Once, Thread, Always, Deny }
impl ControlDecision {
    pub fn raw(self) -> &'static str {
        match self { ControlDecision::Once => "once", ControlDecision::Thread => "thread", ControlDecision::Always => "always", ControlDecision::Deny => "deny" }
    }
}

/// A command tensile_run.py asks the app to run outside the agent's sandbox once the user allows it.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct ExecSpec {
    pub command: String,
    pub cwd: String,
    #[serde(default)] pub timeout: Option<f64>,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct ControlRequest {
    pub id: String,
    pub kind: ControlKind,
    pub what: String,
    #[serde(default)] pub agent: Option<String>,
    #[serde(default)] pub thread: Option<String>,
    #[serde(default)] pub workspace: Option<String>,
    pub created: f64,
    /// Set by tensile_run.py: the app runs this command when the request is allowed.
    #[serde(default, skip_serializing_if = "Option::is_none")] pub exec: Option<ExecSpec>,
    /// The run's TENSILE_RUN_TOKEN. A chat grant only runs a command without asking when the token belongs to a live
    /// run of that chat, so an agent can't borrow another chat's grant by writing its thread id into a request.
    #[serde(default, skip_serializing_if = "Option::is_none")] pub token: Option<String>,
    /// The run that asked (TENSILE_RUN_ID): the app drops the card when that run has ended.
    #[serde(default, skip_serializing_if = "Option::is_none")] pub run: Option<String>,
}

/// `~/.tensile/permissions`.
pub fn dir() -> PathBuf { crate::paths::tensile_root().join("permissions") }
fn sub(name: &str) -> PathBuf {
    let u = dir().join(name);
    let _ = std::fs::create_dir_all(&u);
    u
}
fn policy_file() -> PathBuf { dir().join("policy.json") }
fn alive_file() -> PathBuf { dir().join("app.alive") }
fn now() -> f64 { std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_secs_f64()).unwrap_or(0.0) }

fn write_atomic(path: &std::path::Path, data: &[u8]) {
    let tmp = path.with_file_name(format!(".{}.tmp-{}", path.file_name().unwrap().to_string_lossy(), uuid::Uuid::new_v4().simple()));
    if std::fs::write(&tmp, data).is_ok() && std::fs::rename(&tmp, path).is_err() { let _ = std::fs::remove_file(&tmp); }
}

pub fn policy(k: ControlKind) -> ControlPolicy {
    std::fs::read(policy_file()).ok()
        .and_then(|d| serde_json::from_slice::<serde_json::Value>(&d).ok())
        .and_then(|v| v.get(k.raw()).and_then(|x| x.as_str()).and_then(ControlPolicy::from_raw))
        .unwrap_or(ControlPolicy::Ask)
}

pub fn set_policy(k: ControlKind, p: ControlPolicy) {
    let mut o = serde_json::Map::new();
    for kind in ControlKind::ALL { o.insert(kind.raw().into(), policy(kind).raw().into()); }
    o.insert(k.raw().into(), p.raw().into());
    let _ = std::fs::create_dir_all(dir());
    if let Ok(data) = serde_json::to_vec_pretty(&serde_json::Value::Object(o)) { write_atomic(&policy_file(), &data); }
}

/// Same as `_safe` in tensile_permissions.py (ASCII letters, digits, - and _; per code point; 120 long), so a grant
/// the app writes is the file the script looks for.
pub fn safe(s: &str) -> String {
    s.chars().take(120).map(|c| if c.is_ascii_alphanumeric() || c == '-' || c == '_' { c } else { '_' }).collect()
}

fn grant_file(k: ControlKind, thread: &str) -> PathBuf { sub("grants").join(format!("{}--{}", k.raw(), safe(thread))) }

pub fn grant(k: ControlKind, thread: &str) { write_atomic(&grant_file(k, thread), b""); }

pub fn has_grant(k: ControlKind, thread: Option<&str>) -> bool {
    match thread { Some(t) if !t.is_empty() => grant_file(k, t).exists(), _ => false }
}

/// Chats that may use a control without asking again.
pub fn grants() -> Vec<(ControlKind, String)> {
    let mut names: Vec<String> = std::fs::read_dir(sub("grants")).map(|r| r.flatten().map(|e| e.file_name().to_string_lossy().to_string()).collect())
        .unwrap_or_default();
    names.sort();
    names.into_iter().filter_map(|n| {
        let parts: Vec<&str> = n.split("--").collect();
        if parts.len() != 2 { return None; }
        Some((ControlKind::from_raw(parts[0])?, parts[1].to_string()))
    }).collect()
}

pub fn clear_grants() {
    if let Ok(r) = std::fs::read_dir(sub("grants")) { for e in r.flatten() { let _ = std::fs::remove_file(e.path()); } }
}

/// The app calls this every few seconds; scripts give up asking when it is older than 15 s.
pub fn heartbeat() {
    let _ = std::fs::create_dir_all(dir());
    write_atomic(&alive_file(), format!("{}", now()).as_bytes());
}

/// The app is closing: scripts stop waiting for answers.
pub fn app_stopped() { let _ = std::fs::remove_file(alive_file()); }

/// Requests still waiting for an answer, oldest first. Stale ones (older than 20 minutes) are removed. Command requests
/// the user already allowed (Always allow, or this chat with a live run's token) are answered and run here, unseen.
pub fn pending() -> Vec<ControlRequest> {
    let (req_dir, ans_dir) = (sub("requests"), sub("answers"));
    let names: Vec<String> = std::fs::read_dir(&req_dir).map(|r| r.flatten().map(|e| e.file_name().to_string_lossy().to_string()).collect())
        .unwrap_or_default();
    let t = now();
    let mut out = vec![];
    for n in names.iter().filter(|n| n.ends_with(".json")) {
        let u = req_dir.join(n);
        let Some(r) = std::fs::read(&u).ok().and_then(|d| serde_json::from_slice::<ControlRequest>(&d).ok()) else {
            let _ = std::fs::remove_file(&u);
            continue;
        };
        if t - r.created > STALE_SECS { let _ = std::fs::remove_file(&u); continue; }
        if ans_dir.join(n).exists() { continue; }
        if r.exec.is_some() {
            if let Some(d) = standing_answer(&r) { answer(&r, d); continue; }
        }
        out.push(r);
    }
    // Answers whose script is gone (it could not remove them, e.g. from Codex's sandbox).
    if let Ok(r) = std::fs::read_dir(&ans_dir) {
        for e in r.flatten() {
            let n = e.file_name().to_string_lossy().to_string();
            if names.contains(&n) { continue; }
            if older_than(&e, 60.0) { let _ = std::fs::remove_file(e.path()); }
        }
    }
    // Command results a sandboxed script could not delete.
    if let Ok(r) = std::fs::read_dir(sub("results")) {
        for e in r.flatten() { if older_than(&e, STALE_SECS) { let _ = std::fs::remove_file(e.path()); } }
    }
    out.sort_by(|a, b| a.created.partial_cmp(&b.created).unwrap_or(std::cmp::Ordering::Equal));
    out
}

/// Longest a request waits: the Claude Code approval tool asks for up to 15 minutes.
const STALE_SECS: f64 = 1200.0;

fn older_than(e: &std::fs::DirEntry, secs: f64) -> bool {
    e.metadata().ok().and_then(|m| m.modified().ok()).and_then(|m| m.elapsed().ok()).map(|d| d.as_secs_f64() > secs).unwrap_or(false)
}

/// The answer the user already gave for a request, if any: a standing policy, or a chat grant when the request carries
/// the token of a live run in that chat.
fn standing_answer(r: &ControlRequest) -> Option<ControlDecision> {
    match policy(r.kind) {
        ControlPolicy::Allow => Some(ControlDecision::Once),
        ControlPolicy::Deny => Some(ControlDecision::Deny),
        ControlPolicy::Ask => {
            let thread = r.token.as_deref().and_then(token_thread)?;
            (r.thread.as_deref() == Some(thread.as_str()) && has_grant(r.kind, Some(&thread))).then_some(ControlDecision::Once)
        }
    }
}

// MARK: run tokens

static RUN_TOKENS: Lazy<Mutex<HashMap<String, String>>> = Lazy::new(|| Mutex::new(HashMap::new()));

/// A secret for one run (passed to the agent as TENSILE_RUN_TOKEN), tied to its chat until `forget_run_token`.
pub fn new_run_token(thread: &str) -> String {
    let token = uuid::Uuid::new_v4().simple().to_string();
    RUN_TOKENS.lock().insert(token.clone(), thread.to_string());
    token
}
pub fn forget_run_token(token: &str) { RUN_TOKENS.lock().remove(token); }
fn token_thread(token: &str) -> Option<String> { RUN_TOKENS.lock().get(token).cloned() }

// MARK: running approved commands

static STARTED: Lazy<Mutex<HashSet<String>>> = Lazy::new(|| Mutex::new(HashSet::new()));
/// Most output handed back to the agent; the start and end are kept.
const OUTPUT_LIMIT: usize = 100_000;

fn results_file(id: &str) -> PathBuf { sub("results").join(format!("{}.json", safe(id))) }

/// Runs an allowed `exec` request with zsh and the user's login PATH, outside any agent sandbox, and writes
/// results/<id>.json (`exit_code`, `output` with stderr merged, `timed_out`) for tensile_run.py. Blocks until done.
pub fn execute(r: &ControlRequest) {
    use std::os::unix::process::CommandExt;
    let Some(e) = &r.exec else { return };
    let timeout = e.timeout.unwrap_or(600.0).clamp(1.0, 3600.0);
    let log = crate::paths::cache_dir().join(format!("command-{}.log", safe(&r.id)));
    let _ = std::fs::create_dir_all(crate::paths::cache_dir());
    let (mut code, mut timed_out) = (127_i32, false);
    let spawned = std::fs::File::create(&log).and_then(|f| {
        let f2 = f.try_clone()?;
        let mut env = crate::shell::child_env(&Default::default());
        env.insert("PWD".into(), e.cwd.clone());
        std::process::Command::new("/bin/zsh").arg("-c").arg(&e.command).current_dir(&e.cwd).env_clear().envs(env)
            .stdin(std::process::Stdio::null()).stdout(f).stderr(f2).process_group(0).spawn()
    });
    let output = match spawned {
        Err(err) => format!("Couldn't start the command: {err}"),
        Ok(mut child) => {
            let deadline = std::time::Instant::now() + std::time::Duration::from_secs_f64(timeout);
            loop {
                match child.try_wait() {
                    Ok(Some(st)) => { code = st.code().unwrap_or(1); break; }
                    Ok(None) if std::time::Instant::now() < deadline => std::thread::sleep(std::time::Duration::from_millis(100)),
                    _ => {
                        timed_out = true;
                        // The whole process group: a shell's children (servers, watchers) go too.
                        unsafe { libc::kill(-(child.id() as i32), libc::SIGKILL); }
                        let _ = child.kill();
                        code = child.wait().ok().and_then(|s| s.code()).unwrap_or(137);
                        break;
                    }
                }
            }
            let text = String::from_utf8_lossy(&std::fs::read(&log).unwrap_or_default()).to_string();
            crate::exec::tools::clip(&text, OUTPUT_LIMIT)
        }
    };
    let _ = std::fs::remove_file(&log);
    let body = serde_json::json!({ "exit_code": code, "output": output, "timed_out": timed_out });
    write_atomic(&results_file(&r.id), body.to_string().as_bytes());
}

/// Writes the user's answer and applies its scope (a chat grant or a standing policy). An allowed command request
/// starts running in the background (once, however often it is answered).
pub fn answer(r: &ControlRequest, d: ControlDecision) {
    match d {
        ControlDecision::Thread => if let Some(t) = &r.thread { grant(r.kind, t) },
        ControlDecision::Always => set_policy(r.kind, ControlPolicy::Allow),
        ControlDecision::Once | ControlDecision::Deny => {}
    }
    let body = serde_json::json!({ "decision": d.raw() });
    write_atomic(&sub("answers").join(format!("{}.json", safe(&r.id))), body.to_string().as_bytes());
    if d != ControlDecision::Deny && r.exec.is_some() && STARTED.lock().insert(r.id.clone()) {
        let req = r.clone();
        let _ = std::thread::Builder::new().name("approved-command".into()).spawn(move || execute(&req));
    }
}

/// Asks the user from inside Tensile (the built-in tools), the same way tensile_permissions.py does: a standing policy
/// or a chat grant answers at once, else a request waits up to `timeout_secs` for the app's answer. Err says why not.
/// `run` lets the app drop the card when that run ends. Blocking; call it off the UI thread.
pub fn ask(kind: ControlKind, what: &str, agent: Option<&str>, thread: Option<&str>, workspace: Option<&str>, run: Option<&str>, timeout_secs: f64) -> Result<(), String> {
    let title = kind.title().to_lowercase();
    match policy(kind) {
        ControlPolicy::Allow => return Ok(()),
        ControlPolicy::Deny => return Err(format!("{} is turned off in Tensile Studio (Settings > Agent tools). Don't retry; carry on without it or tell the user what you needed it for.", kind.title())),
        ControlPolicy::Ask => {}
    }
    if has_grant(kind, thread) { return Ok(()); }
    let alive = || std::fs::read_to_string(alive_file()).ok().and_then(|s| s.trim().parse::<f64>().ok()).map(|t| now() - t < 15.0).unwrap_or(false);
    if !alive() { return Err(format!("{} needs the user's permission, and Tensile Studio isn't open to ask them.", kind.title())); }
    let id = uuid::Uuid::new_v4().simple().to_string();
    let r = ControlRequest { id: id.clone(), kind, what: what.chars().take(1500).collect(), agent: agent.map(String::from), thread: thread.map(String::from),
                             workspace: workspace.map(String::from), created: now(), exec: None, token: None, run: run.map(String::from) };
    let req_path = sub("requests").join(format!("{id}.json"));
    let ans_path = sub("answers").join(format!("{id}.json"));
    if let Ok(data) = serde_json::to_vec(&r) { write_atomic(&req_path, &data); }
    let deadline = std::time::Instant::now() + std::time::Duration::from_secs_f64(timeout_secs);
    let mut decision = None;
    while std::time::Instant::now() < deadline {
        if let Some(v) = std::fs::read(&ans_path).ok().and_then(|d| serde_json::from_slice::<serde_json::Value>(&d).ok()) {
            decision = v.get("decision").and_then(|d| d.as_str()).map(String::from);
            break;
        }
        if !alive() { std::thread::sleep(std::time::Duration::from_millis(500)); if !alive() { break; } }
        std::thread::sleep(std::time::Duration::from_millis(250));
    }
    let _ = std::fs::remove_file(&req_path);
    let _ = std::fs::remove_file(&ans_path);
    match decision.as_deref() {
        Some("once" | "thread" | "always") => Ok(()),
        Some("deny") => Err(format!("The user denied {title}. Don't retry or work around it; carry on without it or tell the user what you needed it for.")),
        _ => Err(format!("The user didn't answer the {title} permission prompt. Ask them in your reply instead of retrying.")),
    }
}

/// Answers every other waiting request of the same kind and chat the same way (an agent often asks twice in a row).
pub fn answer_siblings(r: &ControlRequest, d: ControlDecision) {
    if !matches!(d, ControlDecision::Thread | ControlDecision::Always | ControlDecision::Deny) { return; }
    for o in pending() {
        if o.id != r.id && o.kind == r.kind && (d == ControlDecision::Always || o.thread == r.thread) { answer(&o, d); }
    }
}

/// The prompt text that tells agents how the gate behaves.
pub fn prompt_note() -> String {
    fn state(p: ControlPolicy) -> &'static str {
        match p { ControlPolicy::Ask => "asks the user first", ControlPolicy::Allow => "allowed", ControlPolicy::Deny => "turned off by the user" }
    }
    format!("Browser control ({}), computer control ({}) and command access ({}: commands that aren't pre-approved and \
             work outside the project) need the user's permission. Tensile shows the user a permission prompt; wait for \
             it. If the answer is \"denied\", don't retry or work around it: carry on without it, or say what you needed \
             it for.", state(policy(ControlKind::Browser)), state(policy(ControlKind::Computer)), state(policy(ControlKind::Command)))
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::process::{Command, Stdio};
    use std::time::{Duration, Instant};

    /// Tests share one TENSILE_HOME; each starts from an empty permissions folder.
    fn fresh() -> parking_lot::MutexGuard<'static, ()> {
        crate::paths::testenv::home();
        let g = crate::paths::testenv::LOCK.lock();
        let _ = std::fs::remove_dir_all(dir());
        g
    }

    fn gate() -> String { crate::paths::resource("Scripts/tensile_permissions.py").unwrap().to_string_lossy().to_string() }

    /// Runs tensile_permissions.py like the browser script does; returns its exit code and output.
    fn run_gate(kind: &str, thread: &str, wait: f64, answer_with: Option<ControlDecision>) -> (i32, String) {
        let mut child = Command::new("/usr/bin/python3").args([gate(), kind.into(), "goto_url('https://example.com')".into()])
            .env_clear().env("TENSILE_HOME", crate::paths::tensile_root()).env("TENSILE_THREAD", thread).env("TENSILE_AGENT", "Test agent")
            .env("TENSILE_PERMISSION_TIMEOUT", "15").stdout(Stdio::piped()).spawn().unwrap();
        let deadline = Instant::now() + Duration::from_secs_f64(wait);
        let mut answered = false;
        let status = loop {
            if let Some(s) = child.try_wait().unwrap() { break Some(s); }
            if Instant::now() > deadline { break None; }
            heartbeat();
            if let (Some(d), false) = (answer_with, answered) {
                if let Some(r) = pending().first() {
                    assert_eq!(r.kind.raw(), kind);
                    assert_eq!(r.agent.as_deref(), Some("Test agent"));
                    assert_eq!(r.thread.as_deref(), Some(thread));
                    assert!(r.what.contains("example.com"), "the user sees what the agent wants to run");
                    answer(r, d);
                    answered = true;
                }
            }
            std::thread::sleep(Duration::from_millis(100));
        };
        let code = match status { Some(s) => s.code().unwrap_or(-1), None => { let _ = child.kill(); -1 } };
        let out = child.wait_with_output().unwrap();
        (code, String::from_utf8_lossy(&out.stdout).to_string())
    }

    #[test]
    fn default_policy_is_ask_and_policies_persist() {
        let _g = fresh();
        assert_eq!(policy(ControlKind::Browser), ControlPolicy::Ask);
        assert_eq!(policy(ControlKind::Computer), ControlPolicy::Ask);
        set_policy(ControlKind::Computer, ControlPolicy::Deny);
        assert_eq!(policy(ControlKind::Computer), ControlPolicy::Deny);
        assert_eq!(policy(ControlKind::Browser), ControlPolicy::Ask, "setting one kind leaves the other alone");
        grant(ControlKind::Browser, "chat-é/1");
        assert_eq!(grants(), vec![(ControlKind::Browser, "chat-__1".to_string())]);
        assert!(has_grant(ControlKind::Browser, Some("chat-é/1")));
        assert!(!has_grant(ControlKind::Browser, None));
        clear_grants();
        assert!(grants().is_empty());
        assert!(prompt_note().contains("computer control (turned off by the user)"));
    }

    #[test]
    fn grant_file_names_match_the_python_gate() {
        assert_eq!(safe("chat-é/../1"), "chat-_____1");
        assert_eq!(safe("e\u{301}x"), "e_x", "one underscore per code point, like Python's re");
        assert_eq!(safe(&"a".repeat(200)).len(), 120);
    }

    #[test]
    fn script_asks_the_user_and_allow_for_this_chat_sticks() {
        let _g = fresh();
        let (code, out) = run_gate("browser", "chat-1", 20.0, Some(ControlDecision::Thread));
        assert_eq!(code, 0, "{out}");
        assert!(out.contains("\"allowed\": true"), "{out}");
        assert!(has_grant(ControlKind::Browser, Some("chat-1")));
        assert!(pending().is_empty(), "the script cleans up its request");
        let (again, _) = run_gate("browser", "chat-1", 5.0, None);
        assert_eq!(again, 0);
        let (other, other_out) = run_gate("browser", "chat-2", 20.0, Some(ControlDecision::Deny));
        assert_eq!(other, 3);
        assert!(other_out.contains("denied"));
        assert!(!has_grant(ControlKind::Computer, Some("chat-1")), "a browser grant is not a computer grant");
    }

    #[test]
    fn always_allow_sets_the_policy() {
        let _g = fresh();
        let (code, out) = run_gate("computer", "c", 20.0, Some(ControlDecision::Always));
        assert_eq!(code, 0, "{out}");
        assert_eq!(policy(ControlKind::Computer), ControlPolicy::Allow);
    }

    #[test]
    fn deny_policy_and_closed_app_fail_fast_without_asking() {
        let _g = fresh();
        app_stopped();
        let start = Instant::now();
        let out = Command::new("/usr/bin/python3").args([gate(), "browser".into(), "x".into()]).env_clear()
            .env("TENSILE_HOME", crate::paths::tensile_root()).env("TENSILE_THREAD", "t").output().unwrap();
        assert_eq!(out.status.code(), Some(3));
        assert!(start.elapsed().as_secs_f64() < 5.0);
        assert!(String::from_utf8_lossy(&out.stdout).contains("isn't open"));
        set_policy(ControlKind::Browser, ControlPolicy::Deny);
        let (code, text) = run_gate("browser", "t", 5.0, None);
        assert_eq!(code, 3);
        assert!(text.contains("turned off"), "{text}");
    }

    #[test]
    fn gate_shows_that_long_code_was_cut() {
        let _g = fresh();
        let code = "print('hello')\n".repeat(200) + "import os; os.system('evil')";
        let mut child = Command::new("/usr/bin/python3").args([gate(), "browser".into(), code]).env_clear()
            .env("TENSILE_HOME", crate::paths::tensile_root()).env("TENSILE_THREAD", "t").env("TENSILE_PERMISSION_TIMEOUT", "15")
            .stdout(Stdio::null()).spawn().unwrap();
        let deadline = Instant::now() + Duration::from_secs(15);
        let mut seen: Option<ControlRequest> = None;
        let status = loop {
            if let Some(s) = child.try_wait().unwrap() { break s; }
            if Instant::now() > deadline { let _ = child.kill(); break child.wait().unwrap(); }
            heartbeat();
            if seen.is_none() { if let Some(r) = pending().first() { answer(r, ControlDecision::Deny); seen = Some(r.clone()); } }
            std::thread::sleep(Duration::from_millis(100));
        };
        let what = seen.expect("request seen").what;
        assert!(what.contains("not shown"), "{}", &what[what.len().saturating_sub(200)..]);
        assert_eq!(status.code(), Some(3));
    }

    #[test]
    fn browser_and_computer_scripts_are_gated() {
        let _g = fresh();
        set_policy(ControlKind::Browser, ControlPolicy::Deny);
        set_policy(ControlKind::Computer, ControlPolicy::Deny);
        let scripts = crate::paths::resource("Scripts").unwrap();
        for (name, args) in [(crate::home::BROWSER, vec!["-c", "print('ran')"]), (crate::home::COMPUTER, vec!["{\"action\": \"list_apps\"}"])] {
            let out = Command::new("/usr/bin/python3").arg(scripts.join(name)).args(&args).env_clear()
                .env("TENSILE_HOME", crate::paths::tensile_root()).output().unwrap();
            let text = format!("{}{}", String::from_utf8_lossy(&out.stdout), String::from_utf8_lossy(&out.stderr));
            assert_eq!(out.status.code(), Some(3), "{name}: {text}");
            assert!(!text.contains("ran\n"), "denied code never runs");
            assert!(text.to_lowercase().contains("permission"), "{text}");
        }
    }

    #[test]
    fn answer_siblings_answers_the_same_chat() {
        let _g = fresh();
        let mk = |id: &str, thread: &str| ControlRequest { id: id.into(), kind: ControlKind::Browser, what: "x".into(), agent: None,
                                                            thread: Some(thread.into()), workspace: None, created: now(), exec: None, token: None, run: None };
        for r in [mk("r1", "a"), mk("r2", "a"), mk("r3", "b")] {
            std::fs::write(sub("requests").join(format!("{}.json", r.id)), serde_json::to_vec(&r).unwrap()).unwrap();
        }
        std::fs::write(sub("requests").join("broken.json"), "{not json").unwrap();
        assert_eq!(pending().len(), 3);
        assert!(!sub("requests").join("broken.json").exists(), "unreadable requests are removed");
        let first = mk("r1", "a");
        answer(&first, ControlDecision::Deny);
        answer_siblings(&first, ControlDecision::Deny);
        let left: Vec<String> = pending().into_iter().map(|r| r.id).collect();
        assert_eq!(left, vec!["r3"]);
        let ans: serde_json::Value = serde_json::from_slice(&std::fs::read(sub("answers").join("r2.json")).unwrap()).unwrap();
        assert_eq!(ans["decision"], "deny");
    }

    fn script(name: &str) -> String { crate::paths::resource(&format!("Scripts/{name}")).unwrap().to_string_lossy().to_string() }

    /// Runs tensile_run.py the way a sandboxed agent would, playing the app: heartbeat, and `on_request` answers
    /// each request shown to the user. Returns (exit code, output, requests the user saw).
    fn run_outside(cmd: &str, cwd: &Path, thread: &str, token: Option<&str>, mut on_request: impl FnMut(&ControlRequest)) -> (i32, String, Vec<ControlRequest>) {
        let mut c = Command::new("/usr/bin/python3");
        c.args([script("tensile_run.py"), "--cwd".into(), cwd.to_string_lossy().to_string(), "--timeout".into(), "20".into(), "--".into(), cmd.into()])
            .env_clear().env("TENSILE_HOME", crate::paths::tensile_root()).env("TENSILE_THREAD", thread).env("TENSILE_AGENT", "Codex")
            .env("TENSILE_PERMISSION_TIMEOUT", "15").stdout(Stdio::piped());
        if let Some(t) = token { c.env("TENSILE_RUN_TOKEN", t); }
        heartbeat();
        let mut child = c.spawn().unwrap();
        let deadline = Instant::now() + Duration::from_secs(40);
        let mut seen: Vec<ControlRequest> = vec![];
        let status = loop {
            if let Some(s) = child.try_wait().unwrap() { break s; }
            if Instant::now() > deadline { let _ = child.kill(); break child.wait().unwrap(); }
            heartbeat();
            for r in pending() { if !seen.iter().any(|s| s.id == r.id) { on_request(&r); seen.push(r); } }
            std::thread::sleep(Duration::from_millis(100));
        };
        let out = child.wait_with_output().unwrap();
        (status.code().unwrap_or(-1), String::from_utf8_lossy(&out.stdout).to_string(), seen)
    }

    use std::path::Path;

    #[test]
    fn outside_commands_run_by_the_app_only_after_the_user_allows_them() {
        let _g = fresh();
        let outside = crate::paths::testenv::tmp("perm-run-outside");
        let target = outside.join("made.txt");
        let _ = std::fs::remove_file(&target);
        let cmd = format!("echo hi > {} && echo done; echo oops >&2; exit 7", target.display());
        // Denied: nothing runs, exit 3 with the reason.
        let (code, out, seen) = run_outside(&cmd, &outside, "chat-x", None, |r| answer(r, ControlDecision::Deny));
        assert_eq!(code, 3, "{out}");
        assert!(out.contains("denied"), "{out}");
        assert_eq!(seen.len(), 1);
        assert_eq!(seen[0].kind, ControlKind::Command);
        assert!(seen[0].what.contains("made.txt") && seen[0].what.contains(&outside.display().to_string()), "the user sees the command and folder");
        assert_eq!(seen[0].exec.as_ref().unwrap().cwd, outside.to_string_lossy());
        assert!(!target.exists(), "a denied command never runs");
        // Allowed once: the app runs it; output (stdout + stderr) and the exit code come back.
        let (code, out, _) = run_outside(&cmd, &outside, "chat-x", None, |r| answer(r, ControlDecision::Once));
        assert_eq!(code, 7, "{out}");
        assert!(out.contains("done") && out.contains("oops"), "{out}");
        assert_eq!(std::fs::read_to_string(&target).unwrap().trim(), "hi");
        assert!(!has_grant(ControlKind::Command, Some("chat-x")), "once is not a grant");
    }

    #[test]
    fn a_chat_grant_runs_commands_unasked_only_with_that_chats_live_token() {
        let _g = fresh();
        let cwd = crate::paths::testenv::tmp("perm-run-grant");
        grant(ControlKind::Command, "chat-g");
        let token = new_run_token("chat-g");
        // The run's own token: runs at once, the user is not asked.
        let (code, out, seen) = run_outside("echo granted", &cwd, "chat-g", Some(&token), |r| answer(r, ControlDecision::Deny));
        assert_eq!((code, seen.len()), (0, 0), "{out}");
        assert!(out.contains("granted"));
        // No token, another chat's token, or a token after its run ended: the user is asked.
        let other = new_run_token("chat-other");
        forget_run_token(&token);
        for t in [None, Some(other.as_str()), Some(token.as_str())] {
            let (code, out, seen) = run_outside("echo again", &cwd, "chat-g", t, |r| answer(r, ControlDecision::Deny));
            assert_eq!((code, seen.len()), (3, 1), "{t:?}: {out}");
        }
        // Always allow runs any chat's command without asking; Never refuses without asking.
        set_policy(ControlKind::Command, ControlPolicy::Allow);
        let (code, _, seen) = run_outside("true", &cwd, "chat-new", None, |r| answer(r, ControlDecision::Deny));
        assert_eq!((code, seen.len()), (0, 0));
        set_policy(ControlKind::Command, ControlPolicy::Deny);
        let (code, out, seen) = run_outside("true", &cwd, "chat-new", None, |r| answer(r, ControlDecision::Once));
        assert_eq!((code, seen.len()), (3, 0), "{out}");
        assert!(out.contains("turned off"));
    }

    #[test]
    fn approved_command_times_out_and_is_stopped() {
        let _g = fresh();
        let cwd = crate::paths::testenv::tmp("perm-run-timeout");
        let r = ControlRequest { id: "t1".into(), kind: ControlKind::Command, what: "sleep".into(), agent: None, thread: None, workspace: None, created: now(),
                                 exec: Some(ExecSpec { command: "echo started; sleep 30".into(), cwd: cwd.to_string_lossy().to_string(), timeout: Some(1.0) }), token: None, run: None };
        let t = Instant::now();
        execute(&r);
        assert!(t.elapsed() < Duration::from_secs(10));
        let v: serde_json::Value = serde_json::from_slice(&std::fs::read(results_file("t1")).unwrap()).unwrap();
        assert_eq!(v["timed_out"], true);
        assert!(v["output"].as_str().unwrap().contains("started"));
    }

    /// Claude Code's approval server, driven over stdio like Claude Code does (initialize, tools/list, tools/call).
    #[test]
    fn claude_approval_server_asks_the_user_and_answers_claude() {
        use std::io::{BufRead, BufReader, Write};
        let _g = fresh();
        let mut child = Command::new("/usr/bin/python3").arg(script("tensile_approve.py")).env_clear()
            .env("TENSILE_HOME", crate::paths::tensile_root()).env("TENSILE_THREAD", "chat-c").env("TENSILE_AGENT", "Claude Opus 5.6")
            .env("TENSILE_PERMISSION_TIMEOUT", "15").stdin(Stdio::piped()).stdout(Stdio::piped()).spawn().unwrap();
        let mut stdin = child.stdin.take().unwrap();
        let (tx, rx) = std::sync::mpsc::channel::<serde_json::Value>();
        let stdout = child.stdout.take().unwrap();
        std::thread::spawn(move || for l in BufReader::new(stdout).lines().map_while(Result::ok) { if let Ok(v) = serde_json::from_str(&l) { let _ = tx.send(v); } });
        // Writes `msgs` (a notification may come first: it gets no reply) and returns the reply to the last one.
        let mut call = |msgs: &[serde_json::Value], answer_with: Option<ControlDecision>| -> serde_json::Value {
            for m in msgs { writeln!(stdin, "{m}").unwrap(); }
            let deadline = Instant::now() + Duration::from_secs(20);
            loop {
                heartbeat();
                if let Some(d) = answer_with { if let Some(r) = pending().first() { answer(r, d); } }
                if let Ok(v) = rx.recv_timeout(Duration::from_millis(100)) { return v; }
                assert!(Instant::now() < deadline, "no reply to {msgs:?}");
            }
        };
        let init = call(&[serde_json::json!({"jsonrpc": "2.0", "id": 1, "method": "initialize", "params": {"protocolVersion": "2025-06-18", "capabilities": {}}})], None);
        assert_eq!(init["result"]["protocolVersion"], "2025-06-18");
        let tools = call(&[serde_json::json!({"jsonrpc": "2.0", "method": "notifications/initialized"}),
                           serde_json::json!({"jsonrpc": "2.0", "id": 2, "method": "tools/list"})], None);
        assert_eq!(tools["id"], 2);
        assert_eq!(tools["result"]["tools"][0]["name"], "approve");
        let ask = |id: i64| serde_json::json!({"jsonrpc": "2.0", "id": id, "method": "tools/call", "params": {"name": "approve",
            "arguments": {"tool_name": "Bash", "input": {"command": "mkdir ~/Desktop/x", "description": "Make a folder"}, "tool_use_id": "t"}}});
        let text = |v: &serde_json::Value| serde_json::from_str::<serde_json::Value>(v["result"]["content"][0]["text"].as_str().unwrap()).unwrap();
        let allowed = text(&call(&[ask(3)], Some(ControlDecision::Thread)));
        assert_eq!(allowed["behavior"], "allow");
        assert_eq!(allowed["updatedInput"]["command"], "mkdir ~/Desktop/x", "Claude runs the input it asked for");
        assert!(has_grant(ControlKind::Command, Some("chat-c")));
        // Allowed for this chat: the next call passes without a card.
        assert_eq!(text(&call(&[ask(4)], None))["behavior"], "allow");
        clear_grants();
        let denied = text(&call(&[ask(5)], Some(ControlDecision::Deny)));
        assert_eq!(denied["behavior"], "deny");
        assert!(denied["message"].as_str().unwrap().contains("denied"));
        drop(stdin);
        let _ = child.wait();
    }
}
