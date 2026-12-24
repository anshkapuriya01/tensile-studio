//! One connection to an MCP server: JSON-RPC over a program's stdin and stdout, or over streamable HTTP.
use super::{check_url, expand, fail, oauth, Connector, McpError, Secrets, Transport};
use futures_util::StreamExt;
use parking_lot::Mutex;
use reqwest::header::{HeaderMap, HeaderName, HeaderValue};
use serde_json::{json, Value};
use std::collections::{BTreeMap, HashMap, VecDeque};
use std::path::Path;
use std::sync::atomic::{AtomicBool, AtomicI64, Ordering};
use std::sync::Arc;
use std::time::Duration;
use tokio::io::{AsyncBufReadExt, AsyncWriteExt, BufReader};
use tokio::sync::oneshot;

pub const PROTOCOL: &str = "2025-06-18";
/// `npx` and `uvx` download the server the first time.
const START_WAIT: Duration = Duration::from_secs(120);
const LIST_WAIT: Duration = Duration::from_secs(30);
const CALL_WAIT: Duration = Duration::from_secs(600);
/// Largest answer read from a server.
const ANSWER_LIMIT: usize = 20_000_000;

#[derive(Clone, Debug, PartialEq)]
pub struct Tool {
    pub name: String,
    pub title: Option<String>,
    pub description: String,
    /// JSON Schema of the arguments; always an object schema.
    pub schema: Value,
    /// The server says it changes nothing.
    pub read_only: bool,
}
impl Tool {
    /// The name shown to people: its title, or the name with spaces.
    pub fn label(&self) -> String {
        if let Some(t) = self.title.as_ref().filter(|t| !t.trim().is_empty()) { return t.clone(); }
        let s = self.name.replace(['_', '-'], " ");
        let mut c = s.chars();
        c.next().map(|f| f.to_uppercase().collect::<String>() + c.as_str()).unwrap_or(s)
    }
    fn parse(v: &Value) -> Option<Tool> {
        let s = |v: &Value, k: &str| v.get(k).and_then(|x| x.as_str()).map(String::from);
        let ann = v.get("annotations").cloned().unwrap_or(Value::Null);
        let mut schema = v.get("inputSchema").filter(|x| x.is_object()).cloned().unwrap_or_else(|| json!({}));
        // Model APIs refuse a tool whose schema isn't an object with properties.
        if schema.get("type").and_then(|t| t.as_str()) != Some("object") { schema["type"] = json!("object"); }
        if !schema.get("properties").is_some_and(|p| p.is_object()) { schema["properties"] = json!({}); }
        Some(Tool { name: s(v, "name")?, title: s(v, "title").or_else(|| s(&ann, "title")), description: s(v, "description").unwrap_or_default(), schema,
                    read_only: ann.get("readOnlyHint").and_then(|b| b.as_bool()).unwrap_or(false) })
    }
}

type Pending = Arc<Mutex<HashMap<i64, oneshot::Sender<Value>>>>;

struct Program {
    stdin: tokio::sync::Mutex<tokio::process::ChildStdin>,
    pending: Pending,
    alive: Arc<AtomicBool>,
    errors: Arc<Mutex<VecDeque<String>>>,
    pid: i32,
}
impl Drop for Program {
    /// The whole process group: `npx` starts the server as its own child.
    fn drop(&mut self) {
        let pid = self.pid;
        if pid <= 0 { return; }
        unsafe { libc::killpg(pid, libc::SIGTERM); }
        std::thread::spawn(move || { std::thread::sleep(Duration::from_secs(2)); unsafe { libc::killpg(pid, libc::SIGKILL); } });
    }
}

struct Remote {
    id: String,
    url: reqwest::Url,
    http: reqwest::Client,
    secrets: Mutex<Secrets>,
    session: Mutex<Option<String>>,
    version: Mutex<Option<String>>,
    alive: AtomicBool,
}

enum Link { Program(Program), Remote(Box<Remote>) }

pub struct Client { link: Link, next: AtomicI64 }

/// What a server inherits from Tensile's environment. The rest (your shell's API keys) stays out.
const INHERIT: [&str; 11] = ["HOME", "PATH", "USER", "LOGNAME", "SHELL", "TMPDIR", "LANG", "LC_ALL", "TERM", "SSH_AUTH_SOCK", "__CF_USER_TEXT_ENCODING"];

impl Client {
    /// Starts or reaches the server and does the MCP handshake.
    pub async fn connect(c: &Connector, cwd: &Path) -> Result<Client, McpError> {
        c.check().map_err(McpError::Failed)?;
        let link = match &c.transport {
            Transport::Stdio { command, args } => Link::Program(start(command, args, &Secrets::load(&c.id), cwd)?),
            Transport::Http { url } => {
                let url = check_url(url).map_err(McpError::Failed)?;
                Link::Remote(Box::new(Remote { id: c.id.clone(), http: http_client(&url)?, url, secrets: Mutex::new(Secrets::load(&c.id)), session: Mutex::new(None),
                    version: Mutex::new(None), alive: AtomicBool::new(true) }))
            }
        };
        let client = Client { link, next: AtomicI64::new(1) };
        let hello = client.request("initialize", json!({"protocolVersion": PROTOCOL, "capabilities": {},
            "clientInfo": {"name": "Tensile Studio", "version": env!("CARGO_PKG_VERSION")}}), START_WAIT).await?;
        if let Link::Remote(r) = &client.link { *r.version.lock() = hello.get("protocolVersion").and_then(|v| v.as_str()).map(String::from); }
        client.send(&json!({"jsonrpc": "2.0", "method": "notifications/initialized"})).await?;
        Ok(client)
    }

    pub fn alive(&self) -> bool { match &self.link { Link::Program(p) => p.alive.load(Ordering::Relaxed), Link::Remote(r) => r.alive.load(Ordering::Relaxed) } }

    pub async fn tools(&self) -> Result<Vec<Tool>, McpError> {
        let (mut out, mut cursor) = (vec![], None::<String>);
        // Pages, with an end in case a server keeps handing out cursors.
        for _ in 0..50 {
            let params = match &cursor { Some(c) => json!({"cursor": c}), None => json!({}) };
            let r = self.request("tools/list", params, LIST_WAIT).await?;
            out.extend(r.get("tools").and_then(|t| t.as_array()).into_iter().flatten().filter_map(Tool::parse));
            cursor = r.get("nextCursor").and_then(|c| c.as_str()).filter(|c| !c.is_empty()).map(String::from);
            if cursor.is_none() { break; }
        }
        Ok(out)
    }

    /// Runs a tool; the result is the server's `CallToolResult`.
    pub async fn call(&self, tool: &str, args: Value) -> Result<Value, McpError> { self.request("tools/call", json!({"name": tool, "arguments": args}), CALL_WAIT).await }

    async fn request(&self, method: &str, params: Value, wait: Duration) -> Result<Value, McpError> {
        let id = self.next.fetch_add(1, Ordering::Relaxed);
        let msg = json!({"jsonrpc": "2.0", "id": id, "method": method, "params": params});
        let answer = async {
            match &self.link {
                Link::Program(p) => p.request(id, &msg).await,
                Link::Remote(r) => r.post(&msg, Some(id)).await,
            }
        };
        let v = match tokio::time::timeout(wait, answer).await {
            Ok(v) => v?,
            Err(_) => {
                if let Link::Program(p) = &self.link { p.pending.lock().remove(&id); }
                let _ = tokio::time::timeout(Duration::from_secs(5), self.send(&json!({"jsonrpc": "2.0", "method": "notifications/cancelled", "params": {"requestId": id}}))).await;
                return fail(format!("It didn't answer within {} seconds.", wait.as_secs()));
            }
        };
        if let Some(e) = v.get("error").filter(|e| !e.is_null()) {
            return fail(e.get("message").and_then(|m| m.as_str()).unwrap_or("The server reported an error.").to_string());
        }
        Ok(v.get("result").cloned().unwrap_or(Value::Null))
    }

    /// Sends a message that has no answer.
    async fn send(&self, msg: &Value) -> Result<(), McpError> {
        match &self.link { Link::Program(p) => p.write(msg).await, Link::Remote(r) => r.post(msg, None).await.map(|_| ()) }
    }
}

// MARK: programs

fn start(command: &str, args: &[String], secrets: &Secrets, cwd: &Path) -> Result<Program, McpError> {
    let command = match command.strip_prefix("~/") { Some(r) => crate::paths::home().join(r).to_string_lossy().to_string(), None => command.to_string() };
    let bin = if command.contains('/') { Some(cwd.join(&command).to_string_lossy().to_string()).filter(|p| crate::paths::is_executable(p)) } else { crate::shell::which(&command) };
    let Some(bin) = bin else {
        return fail(match command.as_str() {
            "npx" | "node" => "Node.js isn't installed. Install it in Library > Tools, then try again.".to_string(),
            "uvx" | "uv" => "uv isn't installed. Install it with `brew install uv`, then try again.".into(),
            "docker" => "Docker isn't installed or isn't on your PATH.".into(),
            _ => format!("{command} was not found on this Mac."),
        });
    };
    let mut env: BTreeMap<String, String> = crate::shell::child_env(&Default::default()).into_iter().filter(|(k, _)| INHERIT.contains(&k.as_str())).collect();
    env.extend(secrets.env.iter().map(|(k, v)| (k.clone(), expand(v))));
    let mut child = tokio::process::Command::new(&bin).args(args.iter().map(|a| expand(a))).current_dir(if cwd.is_dir() { cwd.into() } else { crate::paths::home() })
        .env_clear().envs(env).stdin(std::process::Stdio::piped()).stdout(std::process::Stdio::piped()).stderr(std::process::Stdio::piped())
        .process_group(0).spawn().map_err(|e| McpError::Failed(format!("Couldn't start {command}: {e}")))?;
    let (stdin, stdout, stderr) = (child.stdin.take().unwrap(), child.stdout.take().unwrap(), child.stderr.take().unwrap());
    let pid = child.id().map(|p| p as i32).unwrap_or(0);
    let pending: Pending = Default::default();
    let alive = Arc::new(AtomicBool::new(true));
    let errors: Arc<Mutex<VecDeque<String>>> = Default::default();
    let e2 = errors.clone();
    let err_task = tokio::spawn(async move {
        let mut lines = BufReader::new(stderr).lines();
        while let Ok(Some(l)) = lines.next_line().await {
            let mut e = e2.lock();
            if e.len() >= 8 { e.pop_front(); }
            e.push_back(l.chars().take(300).collect());
        }
    });
    let (p2, a2) = (pending.clone(), alive.clone());
    tokio::spawn(async move {
        let mut lines = BufReader::new(stdout).lines();
        loop {
            match lines.next_line().await {
                Ok(Some(l)) => {
                    // Servers sometimes print a banner on stdout: anything that isn't JSON-RPC is skipped.
                    let Ok(v) = serde_json::from_str::<Value>(&l) else { continue };
                    if v.get("method").is_some() { continue; }
                    if let Some(tx) = v.get("id").and_then(|i| i.as_i64()).and_then(|i| p2.lock().remove(&i)) { let _ = tx.send(v); }
                }
                Err(e) if e.kind() == std::io::ErrorKind::InvalidData => continue,
                _ => break,
            }
        }
        // Let the last error lines arrive before the waiting requests are told it stopped.
        let _ = tokio::time::timeout(Duration::from_millis(500), err_task).await;
        a2.store(false, Ordering::Relaxed);
        p2.lock().clear();
        let _ = child.wait().await;
    });
    Ok(Program { stdin: tokio::sync::Mutex::new(stdin), pending, alive, errors, pid })
}

impl Program {
    async fn write(&self, msg: &Value) -> Result<(), McpError> {
        let mut w = self.stdin.lock().await;
        let r = async { w.write_all(format!("{msg}\n").as_bytes()).await?; w.flush().await }.await;
        r.map_err(|_| self.stopped())
    }
    fn stopped(&self) -> McpError {
        self.alive.store(false, Ordering::Relaxed);
        let tail = self.errors.lock().iter().cloned().collect::<Vec<_>>().join("\n");
        McpError::Failed(if tail.is_empty() { "The server stopped without a message.".into() } else { format!("The server stopped:\n{tail}") })
    }
    async fn request(&self, id: i64, msg: &Value) -> Result<Value, McpError> {
        let (tx, rx) = oneshot::channel();
        self.pending.lock().insert(id, tx);
        // It may have stopped before the line above: nobody would ever answer then.
        if !self.alive.load(Ordering::Relaxed) { self.pending.lock().remove(&id); return Err(self.stopped()); }
        if self.write(msg).await.is_err() { let _ = tokio::time::timeout(Duration::from_secs(1), rx).await; return Err(self.stopped()); }
        rx.await.map_err(|_| self.stopped())
    }
}

// MARK: remote servers

/// Redirects are followed only on the same site, so a key is never sent to another one.
pub(crate) fn http_client(url: &reqwest::Url) -> Result<reqwest::Client, McpError> {
    let origin = url.origin();
    let policy = reqwest::redirect::Policy::custom(move |a| if a.previous().len() > 5 || a.url().origin() != origin { a.stop() } else { a.follow() });
    reqwest::Client::builder().redirect(policy).connect_timeout(Duration::from_secs(15)).build().map_err(|e| McpError::Failed(e.to_string()))
}

impl Remote {
    fn headers(&self) -> Result<HeaderMap, McpError> {
        let mut h = HeaderMap::new();
        let mut put = |k: &str, v: &str| -> Result<(), McpError> {
            let bad = |_| McpError::Failed(format!("The header {k} has characters that can't be sent."));
            let name = HeaderName::from_bytes(k.trim().as_bytes()).map_err(|_| McpError::Failed(format!("{k} isn't a valid header name.")))?;
            let mut value = HeaderValue::from_str(v.trim()).map_err(bad)?;
            value.set_sensitive(true);
            h.insert(name, value);
            Ok(())
        };
        put("Accept", "application/json, text/event-stream")?;
        let s = self.secrets.lock();
        if let Some(o) = &s.oauth { put("Authorization", &format!("Bearer {}", o.access))?; }
        for (k, v) in &s.headers { put(k, &expand(v))?; }
        if let Some(v) = &*self.session.lock() { put("Mcp-Session-Id", v)?; }
        if let Some(v) = &*self.version.lock() { put("MCP-Protocol-Version", v)?; }
        Ok(h)
    }

    /// New tokens when the old ones are about to run out, or were just refused (`refused` is the one that was).
    async fn refresh(&self, refused: Option<&str>) -> Result<bool, McpError> {
        // One refresh at a time: a refresh token usually works once.
        static ONE: tokio::sync::Mutex<()> = tokio::sync::Mutex::const_new(());
        let Some(now) = self.secrets.lock().oauth.clone() else { return Ok(false) };
        if refused.is_none() && !now.expiring() { return Ok(false); }
        let _one = ONE.lock().await;
        // Another connection may have refreshed them while this one waited.
        let mut stored = Secrets::load(&self.id);
        if let Some(o) = stored.oauth.clone().filter(|o| o.access != now.access) { self.secrets.lock().oauth = Some(o); return Ok(true); }
        let fresh = oauth::refresh(&now).await?;
        stored.oauth = Some(fresh.clone());
        stored.save(&self.id);
        self.secrets.lock().oauth = Some(fresh);
        Ok(true)
    }

    /// Posts one message; with `want`, returns the response to that request id.
    async fn post(&self, msg: &Value, want: Option<i64>) -> Result<Value, McpError> {
        self.refresh(None).await?;
        let mut retried = false;
        loop {
            let used = self.secrets.lock().oauth.as_ref().map(|o| o.access.clone());
            let sent = self.http.post(self.url.clone()).headers(self.headers()?).json(msg).send().await;
            let resp = match sent {
                Ok(r) => r,
                Err(e) => { self.alive.store(false, Ordering::Relaxed); return fail(if e.is_connect() { format!("Couldn't reach {}.", self.url.host_str().unwrap_or("the server")) } else { "The connection to the server broke.".to_string() }); }
            };
            let status = resp.status().as_u16();
            if status == 401 && !retried && self.refresh(used.as_deref()).await? { retried = true; continue; }
            if status == 401 { self.alive.store(false, Ordering::Relaxed); return Err(McpError::SignIn); }
            if let Some(s) = resp.headers().get("mcp-session-id").and_then(|v| v.to_str().ok()) { *self.session.lock() = Some(s.to_string()); }
            if !resp.status().is_success() {
                // A 404 with a session means the session ended: the next call opens a new one.
                self.alive.store(false, Ordering::Relaxed);
                let text = read_text(resp, 4000).await;
                let said = serde_json::from_str::<Value>(&text).ok().and_then(|v| {
                    v.pointer("/error/message").or_else(|| v.get("error_description")).or_else(|| v.get("message")).or_else(|| v.get("error")).and_then(|m| m.as_str()).map(String::from)
                }).unwrap_or_default();
                return fail(match status {
                    403 => format!("The server refused access (403). {said}").trim().to_string(),
                    404 | 405 if self.session.lock().is_none() => "There is no MCP server at this address. Check the address; many end in /mcp.".into(),
                    300..=399 => "The address moved to another site. Use the new address.".into(),
                    _ => format!("The server answered {status}. {said}").trim().to_string(),
                });
            }
            let Some(id) = want else { return Ok(Value::Null) };
            let sse = resp.headers().get("content-type").and_then(|v| v.to_str().ok()).is_some_and(|v| v.contains("text/event-stream"));
            return if sse { read_events(resp, id).await } else {
                let text = read_text(resp, ANSWER_LIMIT).await;
                find(&serde_json::from_str(&text).unwrap_or(Value::Null), id).ok_or_else(|| McpError::Failed("The address answered, but not as an MCP server.".into()))
            };
        }
    }
}

/// The response to `id` in a message or a batch of them.
fn find(v: &Value, id: i64) -> Option<Value> {
    match v { Value::Array(a) => a.iter().find_map(|v| find(v, id)), v => (v.get("id").and_then(|i| i.as_i64()) == Some(id) && v.get("method").is_none()).then(|| v.clone()) }
}

pub(crate) async fn read_text(resp: reqwest::Response, limit: usize) -> String {
    let (mut buf, mut s) = (vec![], resp.bytes_stream());
    while let Some(Ok(b)) = s.next().await { buf.extend_from_slice(&b); if buf.len() > limit { buf.truncate(limit); break; } }
    String::from_utf8_lossy(&buf).into_owned()
}

/// Reads server-sent events until the response to `id` arrives.
async fn read_events(resp: reqwest::Response, id: i64) -> Result<Value, McpError> {
    let (mut buf, mut data, mut total) = (Vec::<u8>::new(), String::new(), 0usize);
    let mut s = resp.bytes_stream();
    while let Some(Ok(b)) = s.next().await {
        total += b.len();
        if total > ANSWER_LIMIT { return fail("The answer is too large."); }
        buf.extend_from_slice(&b);
        while let Some(i) = buf.iter().position(|c| *c == b'\n') {
            let line: Vec<u8> = buf.drain(..=i).collect();
            let line = String::from_utf8_lossy(&line);
            let line = line.trim_end_matches(['\n', '\r']);
            if let Some(d) = line.strip_prefix("data:") { if !data.is_empty() { data.push('\n'); } data.push_str(d.strip_prefix(' ').unwrap_or(d)); }
            else if line.is_empty() { if let Some(v) = serde_json::from_str(&data).ok().and_then(|v| find(&v, id)) { return Ok(v); } data.clear(); }
        }
    }
    // The last event may end without a blank line.
    serde_json::from_str(&data).ok().and_then(|v| find(&v, id)).ok_or_else(|| McpError::Failed("The server closed the connection before it answered.".into()))
}
