//! Processes: the login-shell PATH, `which`, and an async runner with streaming lines, timeout, cancellation
//! and NODE_ENV dropped. Port of Shell.swift.
use parking_lot::Mutex;
use std::collections::{BTreeMap, HashSet};
use std::io::Read;
use std::os::unix::fs::PermissionsExt;
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::time::{Duration, Instant};
use tokio::io::{AsyncBufReadExt, AsyncWriteExt, BufReader};

static PATH_CACHE: Mutex<Option<String>> = Mutex::new(None);

fn home_dir() -> String {
    std::env::var("HOME").ok().filter(|h| !h.is_empty()).unwrap_or_else(|| "/Users/Shared".into())
}

/// PATH from the user's login shell (cached), plus common bins (~/.cargo/bin, /opt/homebrew/bin, ~/.local/bin).
pub fn path() -> String {
    let mut g = PATH_CACHE.lock();
    if let Some(p) = g.as_ref() { return p.clone(); }
    let p = resolve_path();
    *g = Some(p.clone());
    p
}

pub fn reset_cache() { *PATH_CACHE.lock() = None; }

fn resolve_path() -> String {
    let home = home_dir();
    let mut parts: Vec<String> = vec![];
    if let Some(login) = login_shell_path() { parts.extend(login.split(':').map(String::from)); }
    if let Ok(cur) = std::env::var("PATH") { parts.extend(cur.split(':').map(String::from)); }
    let extra = [
        format!("{home}/.local/bin"), "/opt/homebrew/bin".into(), "/opt/homebrew/sbin".into(), "/usr/local/bin".into(),
        format!("{home}/.lmstudio/bin"), format!("{home}/.opencode/bin"), format!("{home}/.grok/bin"), format!("{home}/.bun/bin"), format!("{home}/.cargo/bin"),
        format!("{home}/.npm-global/bin"), format!("{home}/.volta/bin"), format!("{home}/Library/pnpm"), "/usr/bin".into(), "/bin".into(),
        "/usr/sbin".into(), "/sbin".into(),
    ];
    parts.extend(extra);
    let mut seen = HashSet::new();
    parts.into_iter().filter(|p| !p.is_empty() && seen.insert(p.clone())).collect::<Vec<_>>().join(":")
}

/// `$SHELL -ilc` printing PATH between markers; given up after 6 s (a slow rc file must not hang the app).
fn login_shell_path() -> Option<String> {
    let shell = std::env::var("SHELL").unwrap_or_else(|_| "/bin/zsh".into());
    let mut child = std::process::Command::new(shell)
        .args(["-ilc", "printf '__TS_PATH__%s__TS_PATH__' \"$PATH\""])
        .stdin(std::process::Stdio::null()).stderr(std::process::Stdio::null()).stdout(std::process::Stdio::piped())
        .spawn().ok()?;
    let mut out = child.stdout.take()?;
    // Read on a thread so a chatty rc file can't fill the pipe and stall the shell.
    let reader = std::thread::spawn(move || { let mut s = String::new(); let _ = out.read_to_string(&mut s); s });
    let deadline = Instant::now() + Duration::from_secs(6);
    loop {
        match child.try_wait() {
            Ok(Some(_)) => break,
            Ok(None) if Instant::now() < deadline => std::thread::sleep(Duration::from_millis(20)),
            _ => { let _ = child.kill(); let _ = child.wait(); return None; }
        }
    }
    let s = reader.join().ok()?;
    let a = s.find("__TS_PATH__")? + "__TS_PATH__".len();
    let b = s[a..].find("__TS_PATH__")? + a;
    Some(s[a..b].to_string())
}

fn is_executable(p: &Path) -> bool {
    std::fs::metadata(p).map(|m| m.is_file() && m.permissions().mode() & 0o111 != 0).unwrap_or(false)
}

pub fn which(name: &str) -> Option<String> {
    if name.is_empty() { return None; }
    if name.starts_with('/') { return if is_executable(Path::new(name)) { Some(name.to_string()) } else { None }; }
    for dir in path().split(':') {
        let c = format!("{dir}/{name}");
        if is_executable(Path::new(&c)) { return Some(c); }
    }
    None
}

/// Process environment for children: user env + resolved PATH + extra, without NODE_ENV=production.
pub fn child_env(extra: &BTreeMap<String, String>) -> BTreeMap<String, String> {
    let mut env: BTreeMap<String, String> = std::env::vars().collect();
    env.insert("PATH".into(), path());
    env.insert("NO_COLOR".into(), "1".into());
    env.insert("FORCE_COLOR".into(), "0".into());
    env.entry("HOME".into()).or_insert_with(home_dir);
    // A shell-wide NODE_ENV=production makes npm skip devDependencies, so vite/tsc/next go missing and projects
    // can't build or run. Tools set the mode they need themselves.
    if env.get("NODE_ENV").map(|v| v == "production").unwrap_or(false) { env.remove("NODE_ENV"); }
    for (k, v) in extra { env.insert(k.clone(), v.clone()); }
    env
}

pub fn tilde(path: &str) -> String {
    let home = home_dir();
    match path.strip_prefix(&home) { Some(rest) => format!("~{rest}"), None => path.to_string() }
}

#[derive(Clone, Debug, Default)]
pub struct RunOptions {
    pub cwd: Option<PathBuf>,
    pub env: BTreeMap<String, String>,
    pub stdin: Option<String>,
    pub timeout_secs: Option<f64>,
}
#[derive(Clone, Debug, Default)]
pub struct ProcessResult {
    pub stdout: String,
    pub stderr: String,
    pub exit_code: i32,
    pub timed_out: bool,
    pub cancelled: bool,
    pub launch_error: Option<String>,
}
impl ProcessResult {
    pub fn succeeded(&self) -> bool { self.exit_code == 0 && !self.timed_out && self.launch_error.is_none() }
    /// The last six stderr lines.
    pub fn stderr_tail(&self) -> String {
        let lines: Vec<&str> = self.stderr.split('\n').filter(|l| !l.is_empty()).collect();
        lines[lines.len().saturating_sub(6)..].join("\n")
    }
}

/// Kills the child's process group when dropped while armed (the future was cancelled): SIGTERM, then SIGKILL
/// after three seconds.
struct GroupKill { pid: i32, armed: bool }
impl Drop for GroupKill {
    fn drop(&mut self) {
        if !self.armed || self.pid <= 0 { return; }
        let pid = self.pid;
        unsafe { libc::killpg(pid, libc::SIGTERM); }
        std::thread::spawn(move || {
            std::thread::sleep(Duration::from_secs(3));
            unsafe { libc::killpg(pid, libc::SIGKILL); }
        });
    }
}

const STDOUT_CAP: usize = 4_000_000;
const STDERR_CAP: usize = 1_000_000;

pub type LineCallback = Box<dyn FnMut(&str) + Send>;

/// Runs a program; `on_stdout`/`on_stderr` get each line as it arrives. Cancelling the future kills the process
/// group.
pub async fn run(program: &str, args: &[String], opts: RunOptions,
                 on_stdout: Option<Box<dyn FnMut(&str) + Send>>, on_stderr: Option<Box<dyn FnMut(&str) + Send>>) -> ProcessResult {
    run_inner(program, args, opts, on_stdout, on_stderr, None, true, None).await
}

/// Like `run`, but also stops (and reports `cancelled`) when `cancel` turns true.
pub async fn run_with_cancel(program: &str, args: &[String], opts: RunOptions, cancel: tokio::sync::watch::Receiver<bool>,
                             on_stdout: Option<LineCallback>, on_stderr: Option<LineCallback>) -> ProcessResult {
    run_inner(program, args, opts, on_stdout, on_stderr, Some(cancel), true, None).await
}

/// Streams stdout to the callback without keeping it in the result (agent CLIs print megabytes of JSON).
pub async fn run_streaming(program: &str, args: &[String], opts: RunOptions,
                           on_stdout: Option<LineCallback>, on_stderr: Option<LineCallback>) -> ProcessResult {
    run_inner(program, args, opts, on_stdout, on_stderr, None, false, None).await
}

/// `run_streaming` that also stops (and reports `cancelled`) when `cancel` turns true.
pub async fn run_streaming_cancel(program: &str, args: &[String], opts: RunOptions, cancel: tokio::sync::watch::Receiver<bool>,
                                  on_stdout: Option<LineCallback>, on_stderr: Option<LineCallback>) -> ProcessResult {
    run_inner(program, args, opts, on_stdout, on_stderr, Some(cancel), false, None).await
}

/// `run_streaming_cancel` for a program that is talked to while it runs: each string from `input` goes to its stdin at
/// once, and stdin closes when the sender is dropped.
pub async fn run_live(program: &str, args: &[String], opts: RunOptions, cancel: Option<tokio::sync::watch::Receiver<bool>>,
                      input: tokio::sync::mpsc::UnboundedReceiver<String>, on_stdout: Option<LineCallback>, on_stderr: Option<LineCallback>) -> ProcessResult {
    run_inner(program, args, opts, on_stdout, on_stderr, cancel, false, Some(input)).await
}

/// Run and collect output.
pub async fn capture(program: &str, args: &[&str], cwd: Option<&Path>, timeout_secs: f64) -> ProcessResult {
    let args: Vec<String> = args.iter().map(|s| s.to_string()).collect();
    run(program, &args, RunOptions { cwd: cwd.map(|p| p.to_path_buf()), timeout_secs: Some(timeout_secs), ..Default::default() }, None, None).await
}

async fn pump<R: tokio::io::AsyncRead + Unpin>(r: R, store: Arc<Mutex<String>>, cap: usize, keep: bool, mut cb: Option<LineCallback>) {
    let mut reader = BufReader::with_capacity(64 * 1024, r);
    let mut buf: Vec<u8> = Vec::with_capacity(4096);
    loop {
        buf.clear();
        match reader.read_until(b'\n', &mut buf).await {
            Ok(0) | Err(_) => break,
            Ok(_) => {
                if buf.last() == Some(&b'\n') { buf.pop(); if buf.last() == Some(&b'\r') { buf.pop(); } }
                let line = String::from_utf8_lossy(&buf);
                if keep {
                    let mut s = store.lock();
                    if s.len() < cap { s.push_str(&line); s.push('\n'); }
                }
                if let Some(cb) = cb.as_mut() { cb(&line); }
            }
        }
    }
}

async fn wait_cancel(cancel: &mut Option<tokio::sync::watch::Receiver<bool>>) {
    match cancel.as_mut() {
        Some(rx) => loop {
            if *rx.borrow() { return; }
            if rx.changed().await.is_err() { std::future::pending::<()>().await; }
        },
        None => std::future::pending().await,
    }
}

#[allow(clippy::too_many_arguments)]
async fn run_inner(program: &str, args: &[String], opts: RunOptions, on_stdout: Option<LineCallback>, on_stderr: Option<LineCallback>,
                   mut cancel: Option<tokio::sync::watch::Receiver<bool>>, keep_stdout: bool,
                   live: Option<tokio::sync::mpsc::UnboundedReceiver<String>>) -> ProcessResult {
    let resolved = if program.starts_with('/') { program.to_string() } else { which(program).unwrap_or_else(|| program.to_string()) };
    let mut cmd = tokio::process::Command::new(&resolved);
    cmd.args(args).env_clear().envs(child_env(&opts.env))
        .stdout(std::process::Stdio::piped()).stderr(std::process::Stdio::piped())
        .stdin(if opts.stdin.is_some() || live.is_some() { std::process::Stdio::piped() } else { std::process::Stdio::null() })
        .process_group(0);
    // PWD must match the directory: tools such as OpenCode take their project root from $PWD, and an inherited one
    // (the app's or the terminal's) made them work in, and refuse files outside, the wrong folder.
    if let Some(cwd) = &opts.cwd { cmd.current_dir(cwd).env("PWD", cwd); }
    let mut child = match cmd.spawn() {
        Ok(c) => c,
        Err(e) => return ProcessResult { exit_code: -1, launch_error: Some(format!("Could not start {program}: {e}")), ..Default::default() },
    };
    let pid = child.id().map(|p| p as i32).unwrap_or(0);
    let mut guard = GroupKill { pid, armed: true };

    let out_store = Arc::new(Mutex::new(String::new()));
    let err_store = Arc::new(Mutex::new(String::new()));
    let mut out_task = child.stdout.take().map(|o| tokio::spawn(pump(o, out_store.clone(), STDOUT_CAP, keep_stdout, on_stdout)));
    let mut err_task = child.stderr.take().map(|e| tokio::spawn(pump(e, err_store.clone(), STDERR_CAP, true, on_stderr)));
    if let Some(mut sin) = child.stdin.take() {
        let first = opts.stdin.clone();
        tokio::spawn(async move {
            if let Some(input) = first { let _ = sin.write_all(input.as_bytes()).await; }
            if let Some(mut live) = live {
                while let Some(s) = live.recv().await { if sin.write_all(s.as_bytes()).await.is_err() || sin.flush().await.is_err() { break; } }
            }
            let _ = sin.shutdown().await;
        });
    }

    let mut timed_out = false;
    let mut cancelled = false;
    let deadline = opts.timeout_secs.filter(|t| *t > 0.0).map(|t| tokio::time::Instant::now() + Duration::from_secs_f64(t));
    let first = {
        let sleep = async { match deadline { Some(d) => tokio::time::sleep_until(d).await, None => std::future::pending().await } };
        tokio::select! {
            s = child.wait() => Some(s.ok()),
            _ = sleep => { timed_out = true; None }
            _ = wait_cancel(&mut cancel) => { cancelled = true; None }
        }
    };
    let status = match first {
        Some(s) => s,
        None => {
            // Timed out or cancelled: SIGTERM the whole group, SIGKILL after 3 s.
            unsafe { libc::killpg(pid, libc::SIGTERM); }
            match tokio::time::timeout(Duration::from_secs(3), child.wait()).await {
                Ok(s) => s.ok(),
                Err(_) => { unsafe { libc::killpg(pid, libc::SIGKILL); } child.wait().await.ok() }
            }
        }
    };
    guard.armed = false;
    // A background child can keep the pipes open after the parent exits; stop waiting after 2 s.
    let readers = async {
        if let Some(t) = out_task.as_mut() { let _ = t.await; }
        if let Some(t) = err_task.as_mut() { let _ = t.await; }
    };
    if tokio::time::timeout(Duration::from_secs(2), readers).await.is_err() {
        if let Some(t) = &out_task { t.abort(); }
        if let Some(t) = &err_task { t.abort(); }
    }
    use std::os::unix::process::ExitStatusExt;
    let exit_code = status.map(|s| s.code().unwrap_or_else(|| s.signal().unwrap_or(-1))).unwrap_or(-1);
    let stdout = std::mem::take(&mut *out_store.lock());
    let stderr = std::mem::take(&mut *err_store.lock());
    ProcessResult { stdout, stderr, exit_code, timed_out, cancelled, launch_error: None }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[tokio::test]
    async fn streams_lines_and_captures() {
        let lines = Arc::new(Mutex::new(Vec::<String>::new()));
        let l2 = lines.clone();
        let r = run("/bin/sh", &["-c".into(), "printf 'a\\nb\\r\\nc'; echo err >&2; exit 3".into()], RunOptions::default(),
                    Some(Box::new(move |l| l2.lock().push(l.to_string()))), None).await;
        assert_eq!(*lines.lock(), vec!["a", "b", "c"]);
        assert_eq!(r.stdout, "a\nb\nc\n");
        assert_eq!(r.stderr, "err\n");
        assert_eq!(r.exit_code, 3);
        assert!(!r.succeeded());
        assert_eq!(r.stderr_tail(), "err");
    }

    #[tokio::test]
    async fn stdin_env_and_node_env_dropped() {
        let mut env = BTreeMap::new();
        env.insert("FOO".into(), "bar".into());
        std::env::set_var("NODE_ENV", "production");
        let r = run("/bin/sh", &["-c".into(), "read x; echo \"$x $FOO [${NODE_ENV:-unset}]\"".into()],
                    RunOptions { stdin: Some("hello\n".into()), env, ..Default::default() }, None, None).await;
        assert_eq!(r.stdout.trim(), "hello bar [unset]");
    }

    #[tokio::test]
    async fn live_input_reaches_a_running_program() {
        let (tx, rx) = tokio::sync::mpsc::unbounded_channel::<String>();
        let lines = Arc::new(Mutex::new(Vec::<String>::new()));
        let l2 = lines.clone();
        tx.send("one\n".into()).unwrap();
        let mut tx = Some(tx);
        // `cat` echoes each line; the second goes in after the first came back, and dropping the sender ends it.
        let r = run_live("/bin/cat", &[], RunOptions { timeout_secs: Some(10.0), ..Default::default() }, None, rx, Some(Box::new(move |l| {
            l2.lock().push(l.to_string());
            if l == "one" { let _ = tx.as_ref().unwrap().send("two\n".into()); } else { tx = None; }
        })), None).await;
        assert!(r.succeeded(), "{r:?}");
        assert_eq!(*lines.lock(), ["one", "two"]);
    }

    #[tokio::test]
    async fn timeout_kills_the_process_group() {
        let t = Instant::now();
        // The background grandchild would keep the pipe open; the group kill takes it down too.
        let r = run("/bin/sh", &["-c".into(), "sleep 30 & sleep 30; echo never".into()],
                    RunOptions { timeout_secs: Some(0.5), ..Default::default() }, None, None).await;
        assert!(r.timed_out);
        assert!(!r.succeeded());
        assert!(!r.stdout.contains("never"));
        assert!(t.elapsed() < Duration::from_secs(5), "{:?}", t.elapsed());
    }

    fn alive(pid: i32) -> bool {
        let out = std::process::Command::new("/bin/ps").args(["-o", "stat=", "-p", &pid.to_string()]).output().unwrap();
        let st = String::from_utf8_lossy(&out.stdout).trim().to_string();
        !(st.is_empty() || st.starts_with('Z'))
    }

    #[tokio::test]
    async fn dropping_the_future_kills_the_child() {
        let dir = tempfile::tempdir().unwrap();
        let pidfile = dir.path().join("pid");
        let script = format!("echo $$ > '{}'; exec sleep 30", pidfile.display());
        let h = tokio::spawn(async move { run("/bin/sh", &["-c".into(), script], RunOptions::default(), None, None).await });
        let mut pid = 0;
        for _ in 0..200 {
            if let Ok(s) = std::fs::read_to_string(&pidfile) { if let Ok(p) = s.trim().parse() { pid = p; break; } }
            tokio::time::sleep(Duration::from_millis(20)).await;
        }
        assert!(pid > 0 && alive(pid), "running");
        h.abort();
        let _ = h.await;
        let mut gone = false;
        for _ in 0..100 {
            tokio::time::sleep(Duration::from_millis(20)).await;
            if !alive(pid) { gone = true; break; }
        }
        assert!(gone, "child still running after cancel");
    }

    #[tokio::test]
    async fn child_pwd_matches_its_directory() {
        let dir = std::env::temp_dir();
        let r = run("/bin/sh", &["-c".into(), "printf %s \"$PWD\"".into()], RunOptions { cwd: Some(dir.clone()), ..Default::default() }, None, None).await;
        assert_eq!(r.stdout.trim_end(), dir.to_string_lossy());
    }

    #[tokio::test]
    async fn cancel_token_reports_cancelled() {
        let (tx, rx) = tokio::sync::watch::channel(false);
        tokio::spawn(async move { tokio::time::sleep(Duration::from_millis(300)).await; let _ = tx.send(true); });
        let t = Instant::now();
        let r = run_with_cancel("/bin/sleep", &["30".into()], RunOptions::default(), rx, None, None).await;
        assert!(r.cancelled);
        assert!(t.elapsed() < Duration::from_secs(5));
    }

    #[tokio::test]
    async fn launch_error_and_which() {
        let r = run("/nonexistent/tool", &[], RunOptions::default(), None, None).await;
        assert!(r.launch_error.unwrap().starts_with("Could not start /nonexistent/tool"));
        assert_eq!(which("sh").as_deref(), Some("/bin/sh"));
        assert!(which("definitely-not-a-binary-xyz").is_none());
        assert!(path().contains("/opt/homebrew/bin"));
        let home = home_dir();
        assert_eq!(tilde(&format!("{home}/x")), "~/x");
    }
}
