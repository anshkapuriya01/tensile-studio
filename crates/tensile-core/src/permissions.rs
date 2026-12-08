//! Browser/computer control permission gate, app side. Same file protocol as ControlPermissions.swift and
//! resources/Scripts/tensile_permissions.py (policy.json, requests/, answers/, grants/, app.alive).
//!
//!   policy.json            {"browser": "ask", "computer": "ask"}   ask (default) | allow | deny
//!   requests/<id>.json     a script waiting for an answer: kind, what, agent, thread, workspace, created
//!   answers/<id>.json      the app's answer: {"decision": "once" | "thread" | "always" | "deny"}
//!   grants/<kind>--<thread>   "allow for this chat" grants
//!   app.alive              touched by the app every few seconds, so a script knows someone can answer
use serde::{Deserialize, Serialize};
use std::path::PathBuf;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum ControlKind { Browser, Computer }
impl ControlKind {
    pub const ALL: [ControlKind; 2] = [ControlKind::Browser, ControlKind::Computer];
    pub fn raw(self) -> &'static str { match self { ControlKind::Browser => "browser", ControlKind::Computer => "computer" } }
    pub fn title(self) -> &'static str { match self { ControlKind::Browser => "Browser control", ControlKind::Computer => "Computer control" } }
    pub fn detail(self) -> &'static str {
        match self {
            ControlKind::Browser => "Drive a browser (Obscura, or Chrome when a window is needed): open pages, click, type, read pages and take screenshots. Logins made there are kept.",
            ControlKind::Computer => "Use native Mac apps in the background: take screenshots, click, type and press keys.",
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

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct ControlRequest {
    pub id: String,
    pub kind: ControlKind,
    pub what: String,
    #[serde(default)] pub agent: Option<String>,
    #[serde(default)] pub thread: Option<String>,
    #[serde(default)] pub workspace: Option<String>,
    pub created: f64,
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

/// Requests still waiting for an answer, oldest first. Stale ones (older than 10 minutes) are removed.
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
        if t - r.created > 600.0 { let _ = std::fs::remove_file(&u); continue; }
        if ans_dir.join(n).exists() { continue; }
        out.push(r);
    }
    // Answers whose script is gone (it could not remove them, e.g. from Codex's sandbox).
    if let Ok(r) = std::fs::read_dir(&ans_dir) {
        for e in r.flatten() {
            let n = e.file_name().to_string_lossy().to_string();
            if names.contains(&n) { continue; }
            let old = e.metadata().ok().and_then(|m| m.modified().ok()).and_then(|m| m.elapsed().ok()).map(|d| d.as_secs_f64() > 60.0).unwrap_or(false);
            if old { let _ = std::fs::remove_file(e.path()); }
        }
    }
    out.sort_by(|a, b| a.created.partial_cmp(&b.created).unwrap_or(std::cmp::Ordering::Equal));
    out
}

/// Writes the user's answer and applies its scope (a chat grant or a standing policy).
pub fn answer(r: &ControlRequest, d: ControlDecision) {
    match d {
        ControlDecision::Thread => if let Some(t) = &r.thread { grant(r.kind, t) },
        ControlDecision::Always => set_policy(r.kind, ControlPolicy::Allow),
        ControlDecision::Once | ControlDecision::Deny => {}
    }
    let body = serde_json::json!({ "decision": d.raw() });
    write_atomic(&sub("answers").join(format!("{}.json", safe(&r.id))), body.to_string().as_bytes());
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
    format!("Browser control ({}) and computer control ({}) need the user's permission. Tensile shows the user \
             a permission prompt on first use; wait for it. If the answer is \"denied\", don't retry or work around it: carry on \
             without that tool, or say what you needed it for.", state(policy(ControlKind::Browser)), state(policy(ControlKind::Computer)))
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
                                                            thread: Some(thread.into()), workspace: None, created: now() };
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
}
