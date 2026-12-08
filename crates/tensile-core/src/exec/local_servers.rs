//! Local model servers started on demand: LM Studio (`lms server start`), llama-server for GGUF files, mlx_lm.server for
//! MLX folders and Colibri; they stay up for later runs. Port of LocalServers/Runtimes (Runtimes.swift).
use super::{err, ExecResult};
use crate::model::AgentDescriptor;
use crate::recorder::RunRecorder;
use crate::shell;
use once_cell::sync::Lazy;
use parking_lot::Mutex;
use serde_json::Value;
use std::collections::HashMap;
use std::io::BufRead;
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::time::{Duration, Instant};

#[derive(Clone, Debug, PartialEq)]
pub struct Endpoint {
    pub base: String,
    /// The model the server actually serves, when it decides (Colibri).
    pub model: Option<String>,
}

struct Managed {
    child: std::process::Child,
    port: u16,
    tail: Arc<Mutex<Vec<String>>>,
}
impl Managed {
    fn running(&mut self) -> bool { matches!(self.child.try_wait(), Ok(None)) }
    fn tail(&self) -> String { let t = self.tail.lock(); t[t.len().saturating_sub(8)..].join("\n") }
}

static MANAGED: Lazy<Mutex<HashMap<String, Managed>>> = Lazy::new(|| Mutex::new(HashMap::new()));
/// One start at a time (the Swift actor serialised them), so two runs don't launch the same model twice.
static STARTING: Lazy<tokio::sync::Mutex<()>> = Lazy::new(|| tokio::sync::Mutex::new(()));
static COLIBRI_DIR: Mutex<Option<PathBuf>> = Mutex::new(None);

pub fn set_colibri_dir(dir: PathBuf) { *COLIBRI_DIR.lock() = Some(dir); }
fn colibri_dir() -> PathBuf {
    COLIBRI_DIR.lock().clone().unwrap_or_else(|| crate::settings::StudioSettings::load().colibri_path())
}

pub fn mlx_server_binary() -> Option<String> {
    let tool = crate::paths::home().join(".local/bin/mlx_lm.server").to_string_lossy().to_string();
    if crate::paths::is_executable(&tool) { return Some(tool); }
    shell::which("mlx_lm.server")
}

// MARK: - Colibri

#[derive(Clone, Debug, Default, PartialEq)]
pub struct ColibriStatus {
    pub configured: bool,
    pub server_state: Option<String>,
    pub openai_base: Option<String>,
    pub model_id: Option<String>,
    pub install_phase: Option<String>,
    pub install_running: bool,
    pub tokens_per_second: Option<f64>,
}

impl ColibriStatus {
    pub fn parse(text: &str) -> Option<ColibriStatus> {
        use super::j;
        let o: Value = serde_json::from_str(text).ok().filter(|v: &Value| v.is_object())?;
        let server = j::obj(&o, "server");
        let setup = j::obj(&o, "setup");
        let install = j::obj(&o, "install");
        Some(ColibriStatus {
            configured: j::b(&o, "configured").unwrap_or(false),
            server_state: j::s(server, "state").map(String::from),
            openai_base: j::s(j::obj(server, "urls"), "openai_base_url").map(String::from),
            model_id: j::s(server, "model_id").or_else(|| j::s(setup, "model_id")).or_else(|| j::s(setup, "model")).map(String::from),
            install_phase: j::s(install, "phase").map(String::from),
            install_running: j::b(install, "running").unwrap_or(false),
            tokens_per_second: j::f(server, "tokens_per_second"),
        })
    }
}

pub fn colibri_cli(dir: &Path) -> PathBuf { dir.join("c/coli") }

pub async fn colibri_status(dir: &Path) -> Option<ColibriStatus> {
    let py = shell::which("python3")?;
    let cli = colibri_cli(dir);
    if !cli.exists() { return None; }
    let r = shell::capture(&py, &[&cli.to_string_lossy(), "status", "--json"], Some(dir), 30.0).await;
    ColibriStatus::parse(&r.stdout)
}

async fn colibri_endpoint(rec: Option<&RunRecorder>) -> ExecResult<Endpoint> {
    let dir = colibri_dir();
    if let Some(s) = colibri_status(&dir).await {
        if s.server_state.as_deref() == Some("ready") { if let Some(b) = s.openai_base { return Ok(Endpoint { base: b, model: s.model_id }); } }
    }
    let Some(py) = shell::which("python3") else { return Err(err("Colibri needs Python 3.")) };
    let cli = colibri_cli(&dir).to_string_lossy().to_string();
    if let Some(r) = rec { r.event("status", "Starting Colibri", Some(&format!("{py} {cli} start --background --no-browser"))); }
    let _ = shell::capture(&py, &[&cli, "start", "--background", "--no-browser"], Some(&dir), 600.0).await;
    let deadline = Instant::now() + Duration::from_secs(900);
    while Instant::now() < deadline {
        if let Some(s) = colibri_status(&dir).await {
            if s.server_state.as_deref() == Some("ready") { if let Some(b) = s.openai_base { return Ok(Endpoint { base: b, model: s.model_id }); } }
            if s.server_state.is_none() && !s.configured { return Err(err("Colibri has no model installed yet. Install one from Runtimes.")); }
        }
        tokio::time::sleep(Duration::from_secs(2)).await;
    }
    Err(err(format!("Colibri did not become ready within 15 minutes. See `coli logs` in {}.", dir.display())))
}

// MARK: - endpoints

/// Where to send requests for this agent, starting its server first when needed.
pub async fn endpoint(agent: &AgentDescriptor, rec: Option<&RunRecorder>) -> ExecResult<Endpoint> {
    match agent.provider_id.as_str() {
        "lmstudio" => {
            let base = agent.base_url.clone().unwrap_or_else(|| "http://127.0.0.1:1234/v1".into());
            let models = format!("{}/models", base.trim_end_matches('/'));
            if super::http::reachable(&models, 3.0).await { return Ok(Endpoint { base, model: None }); }
            let Some(lms) = shell::which("lms") else { return Err(err("LM Studio's server is off and the lms CLI was not found.")) };
            if let Some(r) = rec { r.event("status", "Starting LM Studio server", Some("lms server start")); }
            let r = shell::capture(&lms, &["server", "start"], None, 90.0).await;
            if !r.succeeded() { if let Some(rec) = rec { rec.event("error", "lms server start failed", Some(&r.stderr_tail())); } }
            if wait_reachable(&models, 45.0).await { return Ok(Endpoint { base, model: None }); }
            Err(err("LM Studio's server did not start. Open LM Studio and start the server."))
        }
        "gguf" => {
            let Some(path) = agent.model_path.clone() else { return Err(err("No GGUF file for this model.")) };
            let Some(bin) = shell::which("llama-server") else { return Err(err("llama.cpp is not installed. Install it from Runtimes to run GGUF files.")) };
            let base = managed_server(&format!("gguf:{path}"), rec, "llama-server", |port| {
                (bin.clone(), vec!["-m".into(), path.clone(), "--host".into(), "127.0.0.1".into(), "--port".into(), port.to_string(), "-c".into(), "16384".into(), "--jinja".into()])
            }).await?;
            Ok(Endpoint { base, model: None })
        }
        "mlx" => {
            let Some(path) = agent.model_path.clone() else { return Err(err("No MLX model folder for this model.")) };
            let Some(bin) = mlx_server_binary() else { return Err(err("MLX-LM is not installed. Install it from Runtimes.")) };
            let base = managed_server(&format!("mlx:{path}"), rec, "mlx_lm.server", |port| {
                (bin.clone(), vec!["--model".into(), path.clone(), "--host".into(), "127.0.0.1".into(), "--port".into(), port.to_string()])
            }).await?;
            Ok(Endpoint { base, model: None })
        }
        "colibri" => colibri_endpoint(rec).await,
        _ => match &agent.base_url {
            Some(b) => Ok(Endpoint { base: b.clone(), model: None }),
            None => Err(err(format!("No server URL configured for {}.", agent.family))),
        },
    }
}

async fn wait_reachable(url: &str, seconds: f64) -> bool {
    let deadline = Instant::now() + Duration::from_secs_f64(seconds);
    while Instant::now() < deadline {
        if super::http::reachable(url, 2.0).await { return true; }
        tokio::time::sleep(Duration::from_millis(600)).await;
    }
    false
}

async fn json_ok(url: &str) -> bool { super::http::get_json(url, &[], 2.0).await.map(|v| v.is_object()).unwrap_or(false) }

fn running_port(key: &str) -> Option<u16> {
    let mut g = MANAGED.lock();
    let m = g.get_mut(key)?;
    if m.running() { Some(m.port) } else { g.remove(key); None }
}

/// Exited while loading: forget it and return its last output.
fn exited(key: &str) -> Option<String> {
    let mut g = MANAGED.lock();
    let m = g.get_mut(key)?;
    if m.running() { return None; }
    let tail = m.tail();
    g.remove(key);
    Some(tail)
}

async fn managed_server(key: &str, rec: Option<&RunRecorder>, label: &str, command: impl Fn(u16) -> (String, Vec<String>)) -> ExecResult<String> {
    let _serial = STARTING.lock().await;
    if let Some(port) = running_port(key) {
        let base = format!("http://127.0.0.1:{port}/v1");
        if super::http::reachable(&format!("{base}/models"), 3.0).await { return Ok(base); }
    }
    let port = free_port();
    let (bin, args) = command(port);
    if let Some(r) = rec {
        let name = Path::new(&bin).file_name().map(|n| n.to_string_lossy().to_string()).unwrap_or_else(|| bin.clone());
        r.event("status", &format!("Starting {label}"), Some(&format!("{name} {}", args.join(" "))));
    }
    let mut cmd = std::process::Command::new(&bin);
    cmd.args(&args).env_clear().envs(shell::child_env(&Default::default()))
        .stdin(std::process::Stdio::null()).stdout(std::process::Stdio::piped()).stderr(std::process::Stdio::piped());
    let mut child = cmd.spawn().map_err(|e| err(format!("Could not start {label}: {e}")))?;
    let tail: Arc<Mutex<Vec<String>>> = Arc::new(Mutex::new(vec![]));
    let pipes: Vec<Box<dyn std::io::Read + Send>> = [child.stdout.take().map(|o| Box::new(o) as Box<dyn std::io::Read + Send>),
                                                      child.stderr.take().map(|e| Box::new(e) as Box<dyn std::io::Read + Send>)].into_iter().flatten().collect();
    for p in pipes {
        let t = tail.clone();
        std::thread::spawn(move || {
            for line in std::io::BufReader::new(p).lines().map_while(Result::ok) {
                let mut g = t.lock();
                g.push(line);
                if g.len() > 40 { g.remove(0); }
            }
        });
    }
    MANAGED.lock().insert(key.to_string(), Managed { child, port, tail });
    let base = format!("http://127.0.0.1:{port}/v1");
    let deadline = Instant::now() + Duration::from_secs(600);
    while Instant::now() < deadline {
        if let Some(t) = exited(key) { return Err(err(format!("{label} exited while loading the model:\n{t}"))); }
        if json_ok(&format!("{base}/models")).await { break; }
        tokio::time::sleep(Duration::from_millis(700)).await;
    }
    // llama-server answers /v1/models before the weights are loaded; /health turns 200 when ready.
    if label == "llama-server" {
        let deadline = Instant::now() + Duration::from_secs(600);
        while Instant::now() < deadline {
            if let Some(t) = exited(key) { return Err(err(format!("{label} exited while loading the model:\n{t}"))); }
            if super::http::get_json(&format!("http://127.0.0.1:{port}/health"), &[], 2.0).await.is_ok() { break; }
            tokio::time::sleep(Duration::from_millis(700)).await;
        }
    }
    if let Some(r) = rec { r.event("status", &format!("{label} ready"), Some(&base)); }
    Ok(base)
}

/// Keys of the servers Tensile started that are still running.
pub fn running_servers() -> Vec<String> {
    let mut g = MANAGED.lock();
    let mut out: Vec<String> = g.iter_mut().filter_map(|(k, m)| m.running().then(|| k.clone())).collect();
    out.sort();
    out
}

/// Stops every server Tensile started (on quit).
pub fn stop_all() {
    let mut g = MANAGED.lock();
    for (_, m) in g.iter_mut() {
        if m.running() {
            unsafe { libc::kill(m.child.id() as i32, libc::SIGTERM); }
            let _ = m.child.wait();
        }
    }
    g.clear();
}

pub fn free_port() -> u16 {
    std::net::TcpListener::bind("127.0.0.1:0").and_then(|l| l.local_addr()).map(|a| a.port()).unwrap_or(18_080)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::model::*;

    #[test]
    fn colibri_status_parsing() {
        let s = ColibriStatus::parse(r#"{"configured":true,"server":{"state":"ready","model_id":"qwen3-moe","urls":{"openai_base_url":"http://127.0.0.1:8765/v1"},"tokens_per_second":12.5},"install":{"phase":"done","running":false}}"#).unwrap();
        assert!(s.configured);
        assert_eq!(s.server_state.as_deref(), Some("ready"));
        assert_eq!(s.openai_base.as_deref(), Some("http://127.0.0.1:8765/v1"));
        assert_eq!(s.model_id.as_deref(), Some("qwen3-moe"));
        assert_eq!(s.tokens_per_second, Some(12.5));
        let s = ColibriStatus::parse(r#"{"setup":{"model":"m2"}}"#).unwrap();
        assert_eq!(s.model_id.as_deref(), Some("m2"));
        assert!(ColibriStatus::parse("not json").is_none());
    }

    #[tokio::test]
    async fn endpoints_without_servers() {
        let mut a = AgentDescriptor::new("openai:x", "x", "OpenAI", AgentKind::Cloud, Backend::OpenAiCompatible, "x", "openai");
        assert!(endpoint(&a, None).await.is_err());
        a.base_url = Some("https://api.openai.com/v1".into());
        assert_eq!(endpoint(&a, None).await.unwrap(), Endpoint { base: "https://api.openai.com/v1".into(), model: None });
        let g = AgentDescriptor::new("gguf:/x", "x", "llama.cpp", AgentKind::Local, Backend::OpenAiCompatible, "x", "gguf");
        assert!(endpoint(&g, None).await.unwrap_err().to_string().contains("No GGUF file"));
        assert!(free_port() > 0);
    }

    /// A fake model server (a shell script serving /v1/models with nc is fiddly), so start a real tiny Python HTTP
    /// server through managed_server and check reuse and stop.
    #[tokio::test]
    async fn managed_server_starts_reuses_and_stops() {
        let Some(py) = shell::which("python3") else { return };
        let dir = tempfile::tempdir().unwrap();
        std::fs::create_dir_all(dir.path().join("v1")).unwrap();
        std::fs::write(dir.path().join("v1/models"), r#"{"data":[]}"#).unwrap();
        let d = dir.path().to_string_lossy().to_string();
        let key = format!("test:{d}");
        let base = managed_server(&key, None, "test-server", |port| (py.clone(), vec!["-m".into(), "http.server".into(), port.to_string(), "--bind".into(), "127.0.0.1".into(), "-d".into(), d.clone()]))
            .await.unwrap();
        assert!(base.starts_with("http://127.0.0.1:"));
        assert!(running_servers().contains(&key));
        let again = managed_server(&key, None, "test-server", |_| panic!("must reuse the running server")).await.unwrap();
        assert_eq!(again, base);
        // stop only ours (other tests may not run servers, but be precise anyway)
        if let Some(mut m) = MANAGED.lock().remove(&key) { let _ = m.child.kill(); let _ = m.child.wait(); }
        assert!(!running_servers().contains(&key));
    }
}
