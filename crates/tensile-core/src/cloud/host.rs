//! The Mac's relay connection: one outbound WebSocket to Tensile Cloud (no port is opened on the Mac). Requests from the
//! owner's browser arrive as `{from, id, method, params}`; replies go back as `{to, id, result|error}`. Chats and files
//! are served here (`serve`), terminals by `term`, and what needs the app's live state (projects, agents, sending a
//! message, stopping a run, the open project's chats) is handed to the app as an `AppCall`.
use super::serve;
use super::term::{TermEvent, Terms};
use futures_util::{SinkExt, StreamExt};
use parking_lot::Mutex;
use serde_json::{json, Value};
use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Arc;
use std::time::Duration;
use tokio::sync::{mpsc, oneshot, watch};
use tokio_tungstenite::tungstenite::{self, client::IntoClientRequest, Message};

const MAX_REPLY: usize = 900_000;

/// A request the app answers on its UI thread.
pub struct AppCall { pub from: String, pub method: String, pub params: Value, pub reply: oneshot::Sender<Result<Value, String>> }

#[derive(Clone, Debug, PartialEq)]
pub enum Status {
    Connecting,
    Online,
    /// Disconnected; trying again (the reason is shown).
    Retrying(String),
    /// The server refused: no active plan. Tried again every few minutes (or when the app asks).
    PlanInactive,
    /// The token was refused: unlinked on the website.
    Unlinked,
    Stopped,
}

pub struct Options { pub token: String, pub name: String, pub version: String, pub allow_terminal: Arc<AtomicBool> }

pub struct Host {
    pub status: Arc<Mutex<Status>>,
    events: mpsc::UnboundedSender<Value>,
    stop: watch::Sender<bool>,
    pub terms: Terms,
    /// Browsers connected right now (from the relay's routing ids seen recently).
    pub clients: Arc<Mutex<std::collections::HashSet<String>>>,
}

impl Host {
    /// Sends an event to every connected browser (or one, with `"to"` in the value).
    pub fn event(&self, name: &str, data: Value) { let _ = self.events.send(json!({"event": name, "data": data})); }
    pub fn stop(&self) { let _ = self.stop.send(true); self.terms.close_owner(None); }
    pub fn status(&self) -> Status { self.status.lock().clone() }
}

impl Drop for Host { fn drop(&mut self) { self.stop(); } }

/// Starts the connection on `rt`. `on_change` runs (on a worker thread) whenever the status changes.
pub fn spawn(rt: &tokio::runtime::Handle, opts: Options, app: mpsc::UnboundedSender<AppCall>, on_change: impl Fn(Status) + Send + Sync + 'static) -> Host {
    let status = Arc::new(Mutex::new(Status::Connecting));
    let (ev_tx, ev_rx) = mpsc::unbounded_channel();
    let (stop_tx, stop_rx) = watch::channel(false);
    let terms = Terms::default();
    let clients = Arc::new(Mutex::new(std::collections::HashSet::new()));
    let ctx = Ctx { opts: Arc::new(opts), app, terms: terms.clone(), events: ev_tx.clone(), clients: clients.clone() };
    let st = status.clone();
    let set = Arc::new(move |s: Status| { let changed = { let mut g = st.lock(); let c = *g != s; *g = s.clone(); c }; if changed { on_change(s); } });
    rt.spawn(run(ctx, ev_rx, stop_rx, set));
    Host { status, events: ev_tx, stop: stop_tx, terms, clients }
}

#[derive(Clone)]
struct Ctx { opts: Arc<Options>, app: mpsc::UnboundedSender<AppCall>, terms: Terms, events: mpsc::UnboundedSender<Value>, clients: Arc<Mutex<std::collections::HashSet<String>>> }

async fn run(ctx: Ctx, mut ev_rx: mpsc::UnboundedReceiver<Value>, mut stop: watch::Receiver<bool>, set: Arc<dyn Fn(Status) + Send + Sync>) {
    let mut backoff = 2u64;
    loop {
        if *stop.borrow() { break; }
        set(Status::Connecting);
        let outcome = session(&ctx, &mut ev_rx, &mut stop, &set).await;
        ctx.terms.close_owner(None);
        ctx.clients.lock().clear();
        let wait = match outcome {
            End::Stopped => break,
            End::Unlinked => { set(Status::Unlinked); break; }
            End::PlanInactive => { set(Status::PlanInactive); 300 }
            End::Lost(why, was_online) => {
                if was_online { backoff = 2; }
                set(Status::Retrying(why));
                let w = backoff;
                backoff = (backoff * 2).min(60);
                w
            }
        };
        tokio::select! {
            _ = tokio::time::sleep(Duration::from_secs(wait)) => {}
            _ = stop.changed() => {}
        }
    }
    set(Status::Stopped);
}

enum End { Stopped, Unlinked, PlanInactive, Lost(String, bool) }

async fn session(ctx: &Ctx, ev_rx: &mut mpsc::UnboundedReceiver<Value>, stop: &mut watch::Receiver<bool>, set: &Arc<dyn Fn(Status) + Send + Sync>) -> End {
    let mut req = match super::relay_url().into_client_request() { Ok(r) => r, Err(e) => return End::Lost(e.to_string(), false) };
    match format!("Bearer {}", ctx.opts.token).parse() { Ok(v) => { req.headers_mut().insert("Authorization", v); } Err(_) => return End::Unlinked }
    let ws = match tokio::time::timeout(Duration::from_secs(20), tokio_tungstenite::connect_async(req)).await {
        Err(_) => return End::Lost("timed out".into(), false),
        Ok(Err(tungstenite::Error::Http(resp))) => return match resp.status().as_u16() { 401 => End::Unlinked, 402 => End::PlanInactive, s => End::Lost(format!("the server answered {s}"), false) },
        Ok(Err(e)) => return End::Lost(e.to_string(), false),
        Ok(Ok((ws, _))) => ws,
    };
    set(Status::Online);
    let (mut sink, mut stream) = ws.split();
    let (out_tx, mut out_rx) = mpsc::unbounded_channel::<String>();
    let mut ping = tokio::time::interval(Duration::from_secs(25));
    ping.tick().await;
    let mut last_rx = tokio::time::Instant::now();
    loop {
        tokio::select! {
            _ = stop.changed() => { let _ = sink.send(Message::Close(None)).await; return End::Stopped; }
            _ = ping.tick() => {
                if last_rx.elapsed() > Duration::from_secs(70) { return End::Lost("the connection went quiet".into(), true); }
                if sink.send(Message::Text("ping".into())).await.is_err() { return End::Lost("send failed".into(), true); }
            }
            Some(ev) = ev_rx.recv() => {
                let text = ev.to_string();
                if text.len() <= MAX_REPLY && sink.send(Message::Text(text.into())).await.is_err() { return End::Lost("send failed".into(), true); }
            }
            Some(text) = out_rx.recv() => {
                if sink.send(Message::Text(text.into())).await.is_err() { return End::Lost("send failed".into(), true); }
            }
            msg = stream.next() => {
                last_rx = tokio::time::Instant::now();
                match msg {
                    None => return End::Lost("the server closed the connection".into(), true),
                    Some(Err(e)) => return End::Lost(e.to_string(), true),
                    Some(Ok(Message::Close(frame))) => {
                        let (code, reason) = frame.map(|f| (u16::from(f.code), f.reason.to_string())).unwrap_or((1000, String::new()));
                        return match (code, reason.as_str()) {
                            (4003, "unlinked") => End::Unlinked,
                            (4003, "plan_inactive") => End::PlanInactive,
                            _ => End::Lost(format!("closed ({code})"), true),
                        };
                    }
                    Some(Ok(Message::Text(t))) => {
                        if t.as_str() == "pong" { continue; }
                        let Ok(v) = serde_json::from_str::<Value>(t.as_str()) else { continue };
                        if v.get("event").and_then(|e| e.as_str()) == Some("client.closed") {
                            if let Some(from) = v.pointer("/data/from").and_then(|f| f.as_str()) { ctx.terms.close_owner(Some(from)); ctx.clients.lock().remove(from); }
                            continue;
                        }
                        let (Some(from), Some(method)) = (v.get("from").and_then(|f| f.as_str()), v.get("method").and_then(|m| m.as_str())) else { continue };
                        ctx.clients.lock().insert(from.to_string());
                        let (from, method, id, params) = (from.to_string(), method.to_string(), v.get("id").cloned().unwrap_or(Value::Null), v.get("params").cloned().unwrap_or(Value::Null));
                        let (ctx2, out) = (ctx.clone(), out_tx.clone());
                        tokio::spawn(async move {
                            let r = handle(&ctx2, &from, &method, params).await;
                            let mut reply = match r { Ok(result) => json!({"to": from, "id": id, "result": result}), Err(e) => json!({"to": from, "id": id, "error": {"message": e}}) };
                            let mut text = reply.to_string();
                            if text.len() > MAX_REPLY {
                                reply = json!({"to": from, "id": id, "error": {"message": "That's too large to send over the relay."}});
                                text = reply.to_string();
                            }
                            let _ = out.send(text);
                        });
                    }
                    Some(Ok(_)) => {}
                }
            }
        }
    }
}

async fn ask_app(ctx: &Ctx, from: &str, method: &str, params: Value) -> Result<Value, String> {
    let (tx, rx) = oneshot::channel();
    ctx.app.send(AppCall { from: from.into(), method: method.into(), params, reply: tx }).map_err(|_| "Tensile Studio is closing.".to_string())?;
    match tokio::time::timeout(Duration::from_secs(30), rx).await {
        Ok(Ok(r)) => r,
        Ok(Err(_)) => Err("Tensile Studio didn't answer.".into()),
        Err(_) => Err("Tensile Studio took too long to answer.".into()),
    }
}

fn str_param<'a>(p: &'a Value, k: &str) -> Option<&'a str> { p.get(k).and_then(|v| v.as_str()) }

/// The project folder named in `params.project`, only if it's one of the app's projects (so a browser can't open an
/// arbitrary folder).
async fn known_project(ctx: &Ctx, from: &str, params: &Value) -> Result<PathBuf, String> {
    let want = str_param(params, "project").ok_or("Missing project.")?;
    let list = ask_app(ctx, from, "projects.list", Value::Null).await?;
    let want_c = std::fs::canonicalize(want).map_err(|_| "That project isn't on this Mac.".to_string())?;
    list.as_array().into_iter().flatten().filter_map(|p| p.get("path").and_then(|x| x.as_str()))
        .filter_map(|p| std::fs::canonicalize(p).ok()).find(|p| *p == want_c)
        .ok_or_else(|| "That project isn't one of Tensile Studio's projects.".to_string())
}

async fn handle(ctx: &Ctx, from: &str, method: &str, params: Value) -> Result<Value, String> {
    match method {
        "host.info" => {
            let ws = ask_app(ctx, from, "workspace.current", Value::Null).await.unwrap_or(Value::Null);
            Ok(json!({"name": ctx.opts.name, "version": ctx.opts.version, "terminal": ctx.opts.allow_terminal.load(Ordering::Relaxed), "workspace": ws}))
        }
        "projects.list" | "agents.list" | "thread.send" | "run.stop" => ask_app(ctx, from, method, params).await,
        "threads.list" | "thread.get" => {
            let project = known_project(ctx, from, &params).await?;
            // The open project's chats come from the app (they include live runs); others are read from disk.
            let live = ask_app(ctx, from, method, params.clone()).await?;
            if !live.is_null() { return Ok(live); }
            let thread = str_param(&params, "thread").map(String::from);
            let list = method == "threads.list";
            tokio::task::spawn_blocking(move || {
                let runs = crate::workspace::load_runs(&project);
                if list { Ok(serve::threads(&runs)) } else { serve::thread(&runs, thread.as_deref().unwrap_or("")).ok_or_else(|| "No such chat.".to_string()) }
            }).await.map_err(|e| e.to_string())?
        }
        "files.list" | "files.read" => {
            let project = known_project(ctx, from, &params).await?;
            let path = str_param(&params, "path").unwrap_or("").to_string();
            let read = method == "files.read";
            tokio::task::spawn_blocking(move || if read { serve::read_file(&project, &path) } else { serve::list_files(&project, &path) })
                .await.map_err(|e| e.to_string())?
        }
        m if m.starts_with("terminal.") => {
            if !ctx.opts.allow_terminal.load(Ordering::Relaxed) {
                return Err("The terminal is turned off on this Mac (Tensile Studio > Settings > Cloud > Allow terminal).".into());
            }
            let num = |k: &str, d: u16| params.get(k).and_then(|v| v.as_u64()).map(|v| v.min(u16::MAX as u64) as u16).unwrap_or(d);
            let term = str_param(&params, "term").unwrap_or("");
            match m {
                "terminal.open" => {
                    let cwd = if params.get("project").and_then(|p| p.as_str()).is_some() { known_project(ctx, from, &params).await? } else { crate::paths::home() };
                    let events = ctx.events.clone();
                    let id = ctx.terms.open(from, &cwd, num("cols", 100), num("rows", 30), move |e| {
                        let v = match e {
                            TermEvent::Output(term, to, data) => json!({"to": to, "event": "terminal.output", "data": {"term": term, "data": data}}),
                            TermEvent::Exit(term, to, code) => json!({"to": to, "event": "terminal.exit", "data": {"term": term, "code": code}}),
                        };
                        let _ = events.send(v);
                    })?;
                    Ok(json!({"term": id}))
                }
                "terminal.input" => ctx.terms.input(from, term, str_param(&params, "data").unwrap_or("")).map(|_| json!({"ok": true})),
                "terminal.resize" => ctx.terms.resize(from, term, num("cols", 100), num("rows", 30)).map(|_| json!({"ok": true})),
                "terminal.close" => ctx.terms.close(from, term).map(|_| json!({"ok": true})),
                _ => Err(format!("Unknown method {m}")),
            }
        }
        m => Err(format!("Unknown method {m}")),
    }
}
