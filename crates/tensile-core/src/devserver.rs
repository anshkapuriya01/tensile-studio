//! Detects how a project starts (package.json dev/start/serve/preview with npm/pnpm/yarn/bun, Django,
//! static index.html), installs deps if missing, starts it, finds the URL, stops it. Port of DevServer.swift and
//! the dev server parts of AppStore.swift.
use once_cell::sync::Lazy;
use parking_lot::Mutex;
use regex::Regex;
use std::collections::BTreeMap;
use std::io::{BufRead, BufReader, Read, Write};
use std::path::{Path, PathBuf};
use std::process::{Child, Command, Stdio};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Arc;
use std::time::Duration;

#[derive(Clone, Debug, PartialEq)]
pub struct DevLaunch {
    pub title: String,
    pub program: String,
    pub args: Vec<String>,
    /// Runs first, to completion (`npm install` when node_modules is missing).
    pub install: Option<(String, Vec<String>)>,
    /// Set when Tensile picked the port itself (static and Django servers), so the URL is known up front.
    pub url_hint: Option<String>,
    /// Folder the install step and the server run in (the project, or its frontend/, public/... sub-folder).
    pub cwd: PathBuf,
}

impl DevLaunch {
    pub fn command_line(&self) -> String {
        let prog = Path::new(&self.program).file_name().map(|s| s.to_string_lossy().into_owned()).unwrap_or_else(|| self.program.clone());
        std::iter::once(prog).chain(self.args.iter().cloned()).collect::<Vec<_>>().join(" ")
    }
}

const SCRIPT_ORDER: [&str; 4] = ["dev", "start", "serve", "preview"];
const SUBFOLDERS: [&str; 6] = ["frontend", "web", "client", "app", "site", "www"];

/// How to run the project in `ws`, or None when Tensile can't tell.
pub fn detect(ws: &Path) -> Option<DevLaunch> { detect_with_port(ws, &mut free_port) }

/// `detect` with a chosen port for servers whose port Tensile picks.
pub fn detect_with_port(ws: &Path, port: &mut dyn FnMut() -> u16) -> Option<DevLaunch> {
    if let Some(l) = node(ws) {
        return Some(l);
    }
    if ws.join("manage.py").exists() {
        let p = port();
        return Some(DevLaunch {
            title: format!("python3 manage.py runserver {p}"),
            program: "python3".into(),
            args: vec!["manage.py".into(), "runserver".into(), format!("127.0.0.1:{p}")],
            install: None,
            url_hint: Some(format!("http://localhost:{p}/")),
            cwd: ws.to_path_buf(),
        });
    }
    let mut dirs = vec![ws.to_path_buf()];
    dirs.extend(SUBFOLDERS.iter().map(|s| ws.join(s)));
    dirs.push(ws.join("public"));
    dirs.push(ws.join("dist"));
    for dir in dirs {
        if dir.join("index.html").is_file() {
            let p = port();
            let rel = if dir == ws { String::new() } else { format!(" ({}/)", dir.file_name().unwrap_or_default().to_string_lossy()) };
            return Some(DevLaunch {
                title: format!("Static server on port {p}{rel}"),
                program: "python3".into(),
                args: vec!["-m".into(), "http.server".into(), p.to_string(), "--bind".into(), "127.0.0.1".into()],
                install: None,
                url_hint: Some(format!("http://localhost:{p}/")),
                cwd: dir,
            });
        }
    }
    // A Node project in a single sub-folder (frontend/, web/...).
    SUBFOLDERS.iter().find_map(|s| node(&ws.join(s)))
}

fn node(dir: &Path) -> Option<DevLaunch> {
    let data = std::fs::read(dir.join("package.json")).ok()?;
    let pkg: serde_json::Value = serde_json::from_slice(&data).ok()?;
    let scripts = pkg.get("scripts")?.as_object()?;
    let script = SCRIPT_ORDER.iter().find(|s| scripts.contains_key(**s))?;
    let pm = package_manager(dir);
    let install = (!dir.join("node_modules").exists()).then(|| (pm.clone(), vec!["install".to_string()]));
    let run_args: Vec<String> = if pm == "yarn" { vec![script.to_string()] } else { vec!["run".into(), script.to_string()] };
    let name = dir.file_name().map(|s| s.to_string_lossy().into_owned()).unwrap_or_default();
    let suffix = if SUBFOLDERS.contains(&name.as_str()) { format!(" in {name}/") } else { String::new() };
    Some(DevLaunch { title: format!("{pm} {}{suffix}", run_args.join(" ")), program: pm, args: run_args, install, url_hint: None, cwd: dir.to_path_buf() })
}

fn package_manager(dir: &Path) -> String {
    let has = |f: &str| dir.join(f).exists() || dir.parent().is_some_and(|p| p.join(f).exists());
    if has("pnpm-lock.yaml") && crate::shell::which("pnpm").is_some() {
        return "pnpm".into();
    }
    if (has("bun.lockb") || has("bun.lock")) && crate::shell::which("bun").is_some() {
        return "bun".into();
    }
    if has("yarn.lock") && crate::shell::which("yarn").is_some() {
        return "yarn".into();
    }
    "npm".into()
}

static ANSI: Lazy<Regex> = Lazy::new(|| Regex::new(r"\x1B\[[0-9;?]*[ -/]*[@-~]").unwrap());
static LOCAL_URL: Lazy<Regex> =
    Lazy::new(|| Regex::new(r#"https?://(localhost|127\.0\.0\.1|0\.0\.0\.0|\[::1?\]|\[::\]):\d{2,5}[^\s'"),]*"#).unwrap());

/// The first local URL printed in a line of server output, normalised to localhost.
pub fn url_in(line: &str) -> Option<String> {
    let clean = ANSI.replace_all(line, "");
    let m = LOCAL_URL.find(&clean)?;
    let mut u = m.as_str().to_string();
    for host in ["127.0.0.1", "0.0.0.0", "[::1]", "[::]"] {
        u = u.replace(&format!("//{host}:"), "//localhost:");
    }
    while u.ends_with('.') || u.ends_with(';') {
        u.pop();
    }
    Some(u)
}

/// Port of a localhost URL.
pub fn port_of(url: &str) -> Option<u16> {
    let rest = url.split_once("://")?.1;
    let authority = rest.split(['/', '?', '#']).next()?;
    let port = authority.rsplit_once(':')?.1;
    port.parse().ok()
}

/// A TCP port nothing listens on, from the OS.
pub fn free_port() -> u16 {
    std::net::TcpListener::bind("127.0.0.1:0").and_then(|l| l.local_addr()).map(|a| a.port()).unwrap_or(8080)
}

/// Process ids listening on a TCP port (for stopping servers whose children outlive the parent).
pub fn listeners(port: u16) -> Vec<i32> {
    let Ok(out) = Command::new("/usr/sbin/lsof").args(["-nP", "-t", &format!("-iTCP:{port}"), "-sTCP:LISTEN"]).stderr(Stdio::null()).output() else {
        return vec![];
    };
    String::from_utf8_lossy(&out.stdout).lines().filter_map(|l| l.trim().parse().ok()).collect()
}

/// True when a GET to the URL answers with a status below 500 within 1.5 s (HTTPStream.reachable).
pub fn reachable(url: &str) -> bool {
    use std::net::{TcpStream, ToSocketAddrs};
    let Some(rest) = url.strip_prefix("http://") else { return false };
    let (authority, path) = match rest.find('/') { Some(i) => (&rest[..i], &rest[i..]), None => (rest, "/") };
    let Some(port) = port_of(url) else { return false };
    let host = authority.rsplit_once(':').map(|(h, _)| h.trim_matches(['[', ']'])).unwrap_or("localhost");
    let Ok(addrs) = (host, port).to_socket_addrs() else { return false };
    for addr in addrs {
        let Ok(mut s) = TcpStream::connect_timeout(&addr, Duration::from_millis(1500)) else { continue };
        let _ = s.set_read_timeout(Some(Duration::from_millis(1500)));
        let _ = s.set_write_timeout(Some(Duration::from_millis(1500)));
        if s.write_all(format!("GET {path} HTTP/1.0\r\nHost: {authority}\r\nConnection: close\r\n\r\n").as_bytes()).is_err() {
            continue;
        }
        let mut buf = [0u8; 64];
        let mut got = Vec::new();
        while got.len() < 16 {
            match s.read(&mut buf) {
                Ok(0) | Err(_) => break,
                Ok(n) => got.extend_from_slice(&buf[..n]),
            }
        }
        let head = String::from_utf8_lossy(&got);
        if let Some(code) = head.strip_prefix("HTTP/").and_then(|r| r.split_whitespace().nth(1)).and_then(|c| c.parse::<u16>().ok()) {
            return code < 500;
        }
    }
    false
}

static RUN_PATTERNS: Lazy<Vec<Regex>> = Lazy::new(|| {
    let lead = r"^(please\s+)?((can|could|would) you\s+)?";
    let object = r"(it|this( code| app| project| site| website)?|the (app|site|website|project|code|server|frontend|page|dev server))";
    [
        format!(r"{lead}(run|start|launch|serve|open|preview)(\s+{object})?\s+(on\s+(my\s+)?)?(local\s?host|locally|in (the |my )?browser)(\s+please)?$"),
        format!(r"{lead}(run|start|launch)\s+{object}(\s+please)?$"),
        format!(r"{lead}(start|run|launch)\s+(the\s+|a\s+)?(dev|development|local)\s+server(\s+please)?$"),
    ]
    .iter()
    .map(|p| Regex::new(p).unwrap())
    .collect()
});

/// Unicode punctuation as Foundation's `punctuationCharacters` sees it (ASCII P* plus common typographic marks).
fn is_punct(c: char) -> bool { "!\"#%&'()*,-./:;?@[\\]_{}…“”‘’¿¡«»–—·".contains(c) }

/// True when a prompt only asks to run the project locally (handled by Tensile, no model needed).
pub fn is_run_request(text: &str) -> bool {
    let lower = text.to_lowercase();
    let p = lower.trim_matches(|c: char| c.is_whitespace() || is_punct(c));
    if p.chars().count() > 90 {
        return false;
    }
    RUN_PATTERNS.iter().any(|r| r.is_match(p))
}

// MARK: - running

pub enum DevEvent { Log(String), Phase(String), Url(String), Exited(i32) }

struct Inner {
    stopped: AtomicBool,
    pgid: Mutex<Option<u32>>,
    url: Mutex<Option<String>>,
}

/// A running dev server; dropping it or calling stop() kills the process group and frees the port.
pub struct DevServerHandle { inner: Arc<Inner>, stopped: bool }

fn signal_group(pgid: u32, sig: &str) {
    let _ = Command::new("/bin/kill").args([&format!("-{sig}"), "--", &format!("-{pgid}")]).stdout(Stdio::null()).stderr(Stdio::null()).status();
}
fn signal_pid(pid: i32, sig: &str) {
    let _ = Command::new("/bin/kill").args([&format!("-{sig}"), &pid.to_string()]).stdout(Stdio::null()).stderr(Stdio::null()).status();
}

impl DevServerHandle {
    /// Stops the server without blocking (the port is freed ~1.5 s later from a background thread).
    pub fn stop(&mut self) { self.stop_inner(false) }
    /// Stops the server and waits until its process group and port listeners are gone (for CLIs about to exit).
    pub fn stop_blocking(&mut self) { self.stop_inner(true) }

    fn stop_inner(&mut self, wait: bool) {
        if self.stopped {
            return;
        }
        self.stopped = true;
        self.inner.stopped.store(true, Ordering::SeqCst);
        let pgid = *self.inner.pgid.lock();
        if let Some(g) = pgid {
            signal_group(g, "TERM");
        }
        // npm/pnpm start the real server as a child that can outlive the parent: free the port too.
        let port = self.inner.url.lock().as_deref().and_then(port_of);
        let t = std::thread::spawn(move || {
            std::thread::sleep(Duration::from_millis(1500));
            if let Some(g) = pgid {
                signal_group(g, "KILL");
            }
            if let Some(p) = port {
                for pid in listeners(p) {
                    signal_pid(pid, "TERM");
                }
            }
        });
        if wait {
            let _ = t.join();
        }
    }
    pub fn url(&self) -> Option<String> { self.inner.url.lock().clone() }
    pub fn is_stopped(&self) -> bool { self.stopped }
}

impl Drop for DevServerHandle {
    fn drop(&mut self) { self.stop(); }
}

type Sink = Arc<dyn Fn(DevEvent) + Send + Sync>;

fn environment() -> BTreeMap<String, String> {
    let mut extra = BTreeMap::new();
    for (k, v) in [("BROWSER", "none"), ("PYTHONUNBUFFERED", "1"), ("CI", ""), ("NO_COLOR", "1")] {
        extra.insert(k.to_string(), v.to_string());
    }
    crate::shell::child_env(&extra)
}

fn spawn(program: &str, args: &[String], cwd: &Path, env: &BTreeMap<String, String>) -> std::io::Result<Child> {
    use std::os::unix::process::CommandExt;
    let exe = if program.contains('/') { program.to_string() } else { crate::shell::which(program).unwrap_or_else(|| program.to_string()) };
    Command::new(exe).args(args).current_dir(cwd).env_clear().envs(env).stdin(Stdio::null()).stdout(Stdio::piped()).stderr(Stdio::piped())
        .process_group(0).spawn()
}

/// Streams the child's output lines to the sink (and to `on_line`); returns the reader threads.
fn pump(child: &mut Child, sink: &Sink, on_line: Arc<dyn Fn(&str) + Send + Sync>) -> Vec<std::thread::JoinHandle<()>> {
    let mut threads = Vec::new();
    let readers: Vec<Box<dyn Read + Send>> = [child.stdout.take().map(|s| Box::new(s) as Box<dyn Read + Send>), child.stderr.take().map(|s| Box::new(s) as _)]
        .into_iter().flatten().collect();
    for r in readers {
        let sink = sink.clone();
        let on_line = on_line.clone();
        threads.push(std::thread::spawn(move || {
            let mut br = BufReader::new(r);
            let mut buf = Vec::new();
            loop {
                buf.clear();
                match br.read_until(b'\n', &mut buf) {
                    Ok(0) | Err(_) => break,
                    Ok(_) => {
                        let line = String::from_utf8_lossy(&buf).trim_end_matches(['\n', '\r']).to_string();
                        on_line(&line);
                        sink(DevEvent::Log(line));
                    }
                }
            }
        }));
    }
    threads
}

/// Installs (if needed) and starts the server; events stream to `on_event` from a background thread/task.
/// Phases: "installing", "starting", "running" (URL reachable/printed), "stopped", "failed: <why>".
pub fn start(ws: &Path, launch: DevLaunch, on_event: Box<dyn Fn(DevEvent) + Send + Sync>) -> anyhow::Result<DevServerHandle> {
    let cwd = if launch.cwd.as_os_str().is_empty() { ws.to_path_buf() } else { launch.cwd.clone() };
    anyhow::ensure!(cwd.is_dir(), "{} is not a folder", cwd.display());
    let sink: Sink = Arc::from(on_event);
    let inner = Arc::new(Inner { stopped: AtomicBool::new(false), pgid: Mutex::new(None), url: Mutex::new(None) });
    let env = environment();
    let thread_inner = inner.clone();
    std::thread::Builder::new().name("tensile-devserver".into()).spawn(move || {
        let inner = thread_inner;
        let found = {
            let inner = inner.clone();
            let sink = sink.clone();
            Arc::new(move |u: &str| {
                let mut g = inner.url.lock();
                if g.is_none() && !inner.stopped.load(Ordering::SeqCst) {
                    *g = Some(u.to_string());
                    drop(g);
                    sink(DevEvent::Url(u.to_string()));
                    sink(DevEvent::Phase("running".into()));
                }
            })
        };
        if let Some((prog, args)) = &launch.install {
            sink(DevEvent::Phase("installing".into()));
            sink(DevEvent::Log(format!("▸ Install dependencies\n  $ {prog} {}", args.join(" "))));
            let mut child = match spawn(prog, args, &cwd, &env) {
                Ok(c) => c,
                Err(e) => {
                    sink(DevEvent::Phase(format!("failed: {prog}: {e}")));
                    sink(DevEvent::Exited(-1));
                    return;
                }
            };
            *inner.pgid.lock() = Some(child.id());
            let readers = pump(&mut child, &sink, Arc::new(|_| {}));
            let status = child.wait();
            for r in readers { let _ = r.join(); }
            let code = status.ok().and_then(|s| s.code()).unwrap_or(-1);
            if inner.stopped.load(Ordering::SeqCst) {
                sink(DevEvent::Phase("stopped".into()));
                sink(DevEvent::Exited(code));
                return;
            }
            if code != 0 {
                sink(DevEvent::Phase(format!("failed: Install dependencies failed (exit {code})")));
                sink(DevEvent::Exited(code));
                return;
            }
        }
        if inner.stopped.load(Ordering::SeqCst) {
            return;
        }
        sink(DevEvent::Phase("starting".into()));
        sink(DevEvent::Log(format!("▸ {}\n  $ {}", launch.title, launch.command_line())));
        let mut child = match spawn(&launch.program, &launch.args, &cwd, &env) {
            Ok(c) => c,
            Err(e) => {
                sink(DevEvent::Phase(format!("failed: {}: {e}", launch.program)));
                sink(DevEvent::Exited(-1));
                return;
            }
        };
        *inner.pgid.lock() = Some(child.id());
        let known = launch.url_hint.clone();
        if let Some(k) = known.clone() {
            let inner = inner.clone();
            let found = found.clone();
            std::thread::spawn(move || {
                for _ in 0..120 {
                    std::thread::sleep(Duration::from_millis(500));
                    if inner.stopped.load(Ordering::SeqCst) || inner.url.lock().is_some() {
                        return;
                    }
                    if reachable(&k) {
                        found(&k);
                        return;
                    }
                }
            });
        }
        let on_line: Arc<dyn Fn(&str) + Send + Sync> = {
            let found = found.clone();
            Arc::new(move |l: &str| {
                if known.is_none() {
                    if let Some(u) = url_in(l) {
                        found(&u);
                    }
                }
            })
        };
        let readers = pump(&mut child, &sink, on_line);
        let status = child.wait();
        for r in readers { let _ = r.join(); }
        let code = status.ok().and_then(|s| s.code()).unwrap_or(-1);
        if inner.stopped.load(Ordering::SeqCst) {
            sink(DevEvent::Phase("stopped".into()));
        } else {
            sink(DevEvent::Phase(format!("failed: The server stopped (exit {code}). See the log.")));
        }
        sink(DevEvent::Exited(code));
    })?;
    Ok(DevServerHandle { inner, stopped: false })
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::fs;

    #[test]
    fn detects_node_dev_script_and_installs_first() {
        let t = tempfile::tempdir().unwrap();
        fs::write(t.path().join("package.json"), r#"{"scripts":{"build":"vite build","dev":"vite"}}"#).unwrap();
        let l = detect(t.path()).unwrap();
        assert_eq!(l.program, "npm");
        assert_eq!(l.args, ["run", "dev"]);
        assert_eq!(l.install, Some(("npm".to_string(), vec!["install".to_string()])));
        assert_eq!(l.title, "npm run dev");
        assert_eq!(l.url_hint, None);
        fs::create_dir(t.path().join("node_modules")).unwrap();
        assert_eq!(detect(t.path()).unwrap().install, None, "no install when node_modules exists");
    }

    #[test]
    fn package_json_variants() {
        let t = tempfile::tempdir().unwrap();
        let pj = t.path().join("package.json");
        fs::create_dir(t.path().join("node_modules")).unwrap();
        // script order: dev > start > serve > preview
        fs::write(&pj, r#"{"scripts":{"preview":"vite preview","start":"node server.js"}}"#).unwrap();
        assert_eq!(detect(t.path()).unwrap().args, ["run", "start"]);
        fs::write(&pj, r#"{"scripts":{"preview":"vite preview","serve":"x"}}"#).unwrap();
        assert_eq!(detect(t.path()).unwrap().args, ["run", "serve"]);
        fs::write(&pj, r#"{"scripts":{"preview":"vite preview"}}"#).unwrap();
        assert_eq!(detect(t.path()).unwrap().args, ["run", "preview"]);
        // no runnable script, no scripts, broken json: nothing (no index.html either)
        fs::write(&pj, r#"{"scripts":{"build":"tsc","test":"jest"}}"#).unwrap();
        assert!(detect(t.path()).is_none());
        fs::write(&pj, r#"{"name":"x"}"#).unwrap();
        assert!(detect(t.path()).is_none());
        fs::write(&pj, "{oops").unwrap();
        assert!(detect(t.path()).is_none());
        // a lockfile whose tool is missing falls back to npm; when present it is used
        fs::write(&pj, r#"{"scripts":{"dev":"vite"}}"#).unwrap();
        fs::write(t.path().join("yarn.lock"), "").unwrap();
        let l = detect(t.path()).unwrap();
        if crate::shell::which("yarn").is_some() {
            assert_eq!((l.program.as_str(), l.args.clone()), ("yarn", vec!["dev".to_string()]));
            assert_eq!(l.title, "yarn dev");
        } else {
            assert_eq!(l.program, "npm");
        }
    }

    #[test]
    fn node_project_in_a_subfolder() {
        let t = tempfile::tempdir().unwrap();
        fs::create_dir(t.path().join("frontend")).unwrap();
        fs::write(t.path().join("frontend/package.json"), r#"{"scripts":{"dev":"vite"}}"#).unwrap();
        let l = detect(t.path()).unwrap();
        assert_eq!(l.title, "npm run dev in frontend/");
        assert_eq!(l.cwd, t.path().join("frontend"));
        assert!(l.install.is_some());
    }

    #[test]
    fn django_gets_runserver_on_a_known_port() {
        let t = tempfile::tempdir().unwrap();
        fs::write(t.path().join("manage.py"), "").unwrap();
        fs::write(t.path().join("index.html"), "").unwrap();
        let l = detect_with_port(t.path(), &mut || 51235).unwrap();
        assert_eq!(l.program, "python3");
        assert_eq!(l.args, ["manage.py", "runserver", "127.0.0.1:51235"]);
        assert_eq!(l.url_hint.as_deref(), Some("http://localhost:51235/"));
    }

    #[test]
    fn static_site_gets_a_python_server_on_a_free_port() {
        let t = tempfile::tempdir().unwrap();
        fs::write(t.path().join("index.html"), "<h1>hi</h1>").unwrap();
        let l = detect_with_port(t.path(), &mut || 51234).unwrap();
        assert_eq!(l.url_hint.as_deref(), Some("http://localhost:51234/"));
        assert_eq!(l.args, ["-m", "http.server", "51234", "--bind", "127.0.0.1"]);
        assert_eq!(l.title, "Static server on port 51234");
        assert_eq!(l.cwd, t.path());
        assert!(free_port() > 1023);
        // in public/
        let t2 = tempfile::tempdir().unwrap();
        fs::create_dir(t2.path().join("public")).unwrap();
        fs::write(t2.path().join("public/index.html"), "x").unwrap();
        let l = detect_with_port(t2.path(), &mut || 5000).unwrap();
        assert_eq!(l.title, "Static server on port 5000 (public/)");
        assert_eq!(l.cwd, t2.path().join("public"));
    }

    #[test]
    fn nothing_to_run() {
        let t = tempfile::tempdir().unwrap();
        assert!(detect(t.path()).is_none());
    }

    #[test]
    fn finds_urls_in_server_output() {
        assert_eq!(url_in("  \u{1B}[32m➜\u{1B}[39m  Local:   http://localhost:5173/").as_deref(), Some("http://localhost:5173/"));
        assert_eq!(url_in("Serving HTTP on 127.0.0.1 port 8000 (http://127.0.0.1:8000/) ...").as_deref(), Some("http://localhost:8000/"));
        assert_eq!(url_in("- Local: http://0.0.0.0:3000.").as_deref(), Some("http://localhost:3000"));
        assert_eq!(url_in("See https://vitejs.dev for docs"), None);
        assert_eq!(port_of("http://localhost:5173/"), Some(5173));
        assert_eq!(port_of("http://localhost:3000"), Some(3000));
    }

    #[test]
    fn run_requests_are_recognised_but_build_requests_are_not() {
        for p in ["Run this code on local host", "run it on localhost", "start the dev server", "Can you run the app locally?", "run the project",
                  "please open it in my browser", "Launch the site."] {
            assert!(is_run_request(p), "{p}");
        }
        for p in ["Build a landing page and run it on localhost to check the hero animation and fix the nav overlap", "Fix the login redirect",
                  "Add a run button", "run the tests locally", ""] {
            assert!(!is_run_request(p), "{p}");
        }
    }

    #[test]
    fn reachable_is_false_for_a_closed_port() {
        assert!(!reachable(&format!("http://localhost:{}/", free_port())));
        assert!(!reachable("https://localhost:1/"));
    }

    #[test]
    fn starts_a_static_site_finds_the_url_and_stops_it() {
        let t = tempfile::tempdir().unwrap();
        fs::write(t.path().join("index.html"), "<h1>hi</h1>").unwrap();
        let launch = detect(t.path()).unwrap();
        let hint = launch.url_hint.clone().unwrap();
        let events: Arc<Mutex<Vec<String>>> = Arc::new(Mutex::new(vec![]));
        let ev = events.clone();
        let mut h = start(t.path(), launch, Box::new(move |e| {
            ev.lock().push(match e {
                DevEvent::Log(l) => format!("log {l}"),
                DevEvent::Phase(p) => format!("phase {p}"),
                DevEvent::Url(u) => format!("url {u}"),
                DevEvent::Exited(c) => format!("exit {c}"),
            })
        })).unwrap();
        let deadline = std::time::Instant::now() + Duration::from_secs(20);
        while h.url().is_none() && std::time::Instant::now() < deadline {
            std::thread::sleep(Duration::from_millis(100));
        }
        assert_eq!(h.url().as_deref(), Some(hint.as_str()), "events: {:?}", events.lock());
        assert!(reachable(&hint));
        h.stop_blocking();
        std::thread::sleep(Duration::from_millis(300));
        assert!(!reachable(&hint), "server still answering after stop");
        assert!(listeners(port_of(&hint).unwrap()).is_empty());
        let ev = events.lock().clone();
        assert!(ev.contains(&"phase starting".to_string()) && ev.contains(&"phase running".to_string()), "{ev:?}");
        assert!(ev.contains(&"phase stopped".to_string()), "{ev:?}");
    }
}
