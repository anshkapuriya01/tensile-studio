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
/// The relay's frame limit is 1 MiB; anything bigger is refused by the WebSocket layer before it's parsed.
const MAX_INBOUND: usize = 1 << 20;
/// Requests being answered at once; more are refused until some finish.
const MAX_IN_FLIGHT: usize = 64;
/// A chat message from the browser.
const MAX_MESSAGE: usize = 256_000;
/// One `terminal.input` (keystrokes or a paste).
const MAX_TERM_INPUT: usize = 64 * 1024;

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
    /// The server refused: the owner hasn't allowed this link on this Mac yet. Not retried; the app asks the owner.
    Unconfirmed,
    /// Another copy of Tensile Studio connected with this same link, so the relay closed this one (4000 "replaced").
    /// Not retried: two copies reconnecting would knock each other off every few seconds. The app can take it back.
    Replaced,
    Stopped,
}

pub struct Options { pub token: String, pub name: String, pub version: String, pub allow_terminal: Arc<AtomicBool>, pub wake: Option<Arc<dyn Fn() + Send + Sync>> }

pub struct Host {
    pub status: Arc<Mutex<Status>>,
    events: mpsc::UnboundedSender<Value>,
    stop: watch::Sender<bool>,
    pub terms: Terms,
    /// Browsers connected right now (from the relay's routing ids seen recently).
    pub clients: Arc<Mutex<std::collections::HashSet<String>>>,
    /// True only while a relay session is up and not stopped; checked again before anything long-lived is started.
    serving: Arc<AtomicBool>,
}

impl Host {
    /// Sends an event to every connected browser (or one, with `"to"` in the value).
    pub fn event(&self, name: &str, data: Value) { let _ = self.events.send(json!({"event": name, "data": data})); }
    pub fn stop(&self) { self.serving.store(false, Ordering::SeqCst); let _ = self.stop.send(true); self.terms.close_owner(None); }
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
    let serving = Arc::new(AtomicBool::new(false));
    crate::exec::grok_bot::set_relay(serving.clone());
    let ctx = Ctx { opts: Arc::new(opts), app, terms: terms.clone(), events: ev_tx.clone(), clients: clients.clone(), serving: serving.clone() };
    let st = status.clone();
    let set = Arc::new(move |s: Status| { let changed = { let mut g = st.lock(); let c = *g != s; *g = s.clone(); c }; if changed { on_change(s); } });
    rt.spawn(run(ctx, ev_rx, stop_rx, set));
    Host { status, events: ev_tx, stop: stop_tx, terms, clients, serving }
}

#[derive(Clone)]
struct Ctx { opts: Arc<Options>, app: mpsc::UnboundedSender<AppCall>, terms: Terms, events: mpsc::UnboundedSender<Value>, clients: Arc<Mutex<std::collections::HashSet<String>>>, serving: Arc<AtomicBool> }

impl Ctx {
    fn serving(&self) -> bool { self.serving.load(Ordering::SeqCst) }
    fn terminal_allowed(&self) -> bool { self.serving() && self.opts.allow_terminal.load(Ordering::SeqCst) }
}

async fn run(ctx: Ctx, mut ev_rx: mpsc::UnboundedReceiver<Value>, mut stop: watch::Receiver<bool>, set: Arc<dyn Fn(Status) + Send + Sync>) {
    let mut backoff = 2u64;
    loop {
        if *stop.borrow() { break; }
        set(Status::Connecting);
        let outcome = session(&ctx, &mut ev_rx, &mut stop, &set).await;
        ctx.serving.store(false, Ordering::SeqCst);
        ctx.terms.close_owner(None);
        ctx.clients.lock().clear();
        let wait = match outcome {
            End::Stopped => break,
            End::Unlinked => { set(Status::Unlinked); break; }
            End::Unconfirmed => { set(Status::Unconfirmed); break; }
            // Stays Replaced (not Stopped) so the app can say why it stopped serving.
            End::Replaced => { set(Status::Replaced); return; }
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

#[derive(Debug, PartialEq)]
enum End { Stopped, Unlinked, Unconfirmed, PlanInactive, Replaced, Lost(String, bool) }

/// The relay refused the connection with an HTTP status (and maybe a JSON body with a `code`).
fn refused(status: u16, body: Option<&[u8]>) -> End {
    let code = body.and_then(|b| serde_json::from_slice::<Value>(b).ok()).and_then(|v| v.get("code").and_then(|c| c.as_str()).map(String::from));
    match (status, code.as_deref()) {
        (401, _) => End::Unlinked,
        (402, _) => End::PlanInactive,
        (403, Some("unconfirmed")) => End::Unconfirmed,
        (s, _) => End::Lost(format!("the server answered {s}"), false),
    }
}

/// A browser's request as the relay forwards it.
#[derive(Debug, Clone, PartialEq)]
pub struct Request { pub from: String, pub id: Value, pub method: String, pub params: Value }

/// A text frame from the relay. Anything not well-formed is `Ignore`d: no reply, no side effect.
#[derive(Debug, Clone, PartialEq)]
pub enum Frame { Pong, ClientClosed(String), Request(Request), Ignore }

/// The relay's routing id for one browser connection.
fn conn_id(v: Option<&Value>) -> Option<String> {
    v.and_then(|v| v.as_str()).filter(|s| (1..=128).contains(&s.len()) && s.bytes().all(|b| b.is_ascii_graphic())).map(String::from)
}

pub fn parse_frame(t: &str) -> Frame {
    if t == "pong" { return Frame::Pong; }
    if t.len() > MAX_INBOUND { return Frame::Ignore; }
    let Ok(Value::Object(v)) = serde_json::from_str::<Value>(t) else { return Frame::Ignore };
    if let Some(ev) = v.get("event") {
        return match (ev.as_str(), conn_id(v.get("data").and_then(|d| d.get("from")))) {
            (Some("client.closed"), Some(from)) => Frame::ClientClosed(from),
            _ => Frame::Ignore,
        };
    }
    let Some(from) = conn_id(v.get("from")) else { return Frame::Ignore };
    let Some(method) = v.get("method").and_then(|m| m.as_str())
        .filter(|m| (1..=64).contains(&m.len()) && m.bytes().all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || b == b'.' || b == b'_')) else { return Frame::Ignore };
    let id = match v.get("id") {
        None | Some(Value::Null) => Value::Null,
        Some(Value::String(s)) if s.len() <= 128 => Value::String(s.clone()),
        Some(Value::Number(n)) => Value::Number(n.clone()),
        _ => return Frame::Ignore,
    };
    let params = match v.get("params") { None | Some(Value::Null) => json!({}), Some(p @ Value::Object(_)) => p.clone(), _ => return Frame::Ignore };
    Frame::Request(Request { from, id, method: method.to_string(), params })
}

async fn session(ctx: &Ctx, ev_rx: &mut mpsc::UnboundedReceiver<Value>, stop: &mut watch::Receiver<bool>, set: &Arc<dyn Fn(Status) + Send + Sync>) -> End {
    let mut req = match super::relay_url().into_client_request() { Ok(r) => r, Err(e) => return End::Lost(e.to_string(), false) };
    match format!("Bearer {}", ctx.opts.token).parse() { Ok(v) => { req.headers_mut().insert("Authorization", v); } Err(_) => return End::Unlinked }
    let config = tungstenite::protocol::WebSocketConfig::default().max_message_size(Some(MAX_INBOUND + 1024)).max_frame_size(Some(MAX_INBOUND + 1024));
    let ws = match tokio::time::timeout(Duration::from_secs(20), tokio_tungstenite::connect_async_with_config(req, Some(config), true)).await {
        Err(_) => return End::Lost("timed out".into(), false),
        Ok(Err(tungstenite::Error::Http(resp))) => return refused(resp.status().as_u16(), resp.body().as_deref()),
        Ok(Err(e)) => return End::Lost(e.to_string(), false),
        Ok(Ok((ws, _))) => ws,
    };
    if *stop.borrow() { return End::Stopped; }
    ctx.serving.store(true, Ordering::SeqCst);
    set(Status::Online);
    let (mut sink, mut stream) = ws.split();
    // Handlers in flight; dropped (aborted) with the session, so nothing answers or starts after it ends.
    let mut tasks = tokio::task::JoinSet::new();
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
            Some(_) = tasks.join_next(), if !tasks.is_empty() => {}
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
                            (4003, "unconfirmed") => End::Unconfirmed,
                            // Another copy of Tensile with this link connected (the relay keeps one Mac per link).
                            (4000, "replaced") => End::Replaced,
                            _ => End::Lost(format!("closed ({code})"), true),
                        };
                    }
                    Some(Ok(Message::Text(t))) => {
                        let req = match parse_frame(t.as_str()) {
                            Frame::Pong | Frame::Ignore => continue,
                            Frame::ClientClosed(from) => { ctx.terms.close_owner(Some(&from)); ctx.clients.lock().remove(&from); continue; }
                            Frame::Request(r) => r,
                        };
                        ctx.clients.lock().insert(req.from.clone());
                        if tasks.len() >= MAX_IN_FLIGHT {
                            let _ = out_tx.send(json!({"to": req.from, "id": req.id, "error": {"message": "This Mac is busy. Try again in a moment."}}).to_string());
                            continue;
                        }
                        let (ctx2, out) = (ctx.clone(), out_tx.clone());
                        tasks.spawn(async move {
                            let Request { from, id, method, params } = req;
                            let r = handle(&ctx2, &from, &method, params).await;
                            if !ctx2.serving() { return; }
                            // Replies go only to the connection that asked.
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
    // egui only renders a frame (and so only drains this channel) when something asks it to. A minimized or fully
    // occluded window stops ticking on its own, so a phone request would sit unanswered until the user touched the
    // Mac. Nudging the UI thread here is what lets the app answer while minimized.
    if let Some(wake) = &ctx.opts.wake { wake(); }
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
        "thread.send" if str_param(&params, "message").is_some_and(|m| m.len() > MAX_MESSAGE) => Err("That message is too long.".into()),
        "thread.send" if str_param(&params, "message").is_some_and(|m| m.contains("TENSILE-REPLY")) => match crate::exec::grok_bot::deliver(str_param(&params, "message").unwrap_or("")) {
            Some(r) => r,
            None => ask_app(ctx, from, method, params).await,
        },
        "projects.list" | "projects.add" | "agents.list" | "thread.send" | "run.stop" => ask_app(ctx, from, method, params).await,
        "folders.list" => {
            let path = str_param(&params, "path").unwrap_or("").to_string();
            tokio::task::spawn_blocking(move || serve::list_folders(&crate::paths::home(), &path)).await.map_err(|e| e.to_string())?
        }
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
            if !ctx.terminal_allowed() {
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
                    // The setting may have been turned off (or remote access stopped) while the project was checked.
                    if !ctx.terminal_allowed() { let _ = ctx.terms.close(from, &id); return Err("The terminal is turned off on this Mac.".into()); }
                    Ok(json!({"term": id}))
                }
                "terminal.input" if str_param(&params, "data").is_some_and(|d| d.len() > MAX_TERM_INPUT) => Err("That's too much input at once.".into()),
                "terminal.input" => ctx.terms.input(from, term, str_param(&params, "data").unwrap_or("")).map(|_| json!({"ok": true})),
                "terminal.resize" => ctx.terms.resize(from, term, num("cols", 100), num("rows", 30)).map(|_| json!({"ok": true})),
                "terminal.close" => ctx.terms.close(from, term).map(|_| json!({"ok": true})),
                _ => Err(format!("Unknown method {m}")),
            }
        }
        m => Err(format!("Unknown method {m}")),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use tokio::io::{AsyncReadExt, AsyncWriteExt};

    fn opts(terminal: bool) -> Options {
        Options { token: "tch_abcdefghijklmnop".into(), name: "Mac".into(), version: "1".into(), allow_terminal: Arc::new(AtomicBool::new(terminal)), wake: None }
    }

    #[test]
    fn only_well_formed_frames_are_requests() {
        let ok = |t: &str| match parse_frame(t) { Frame::Request(r) => r, f => panic!("{t}: {f:?}") };
        let r = ok(r#"{"from":"c1","id":"r1","method":"files.read","params":{"project":"/p","path":"a"}}"#);
        assert_eq!((r.from.as_str(), r.id.clone(), r.method.as_str(), r.params["path"].as_str()), ("c1", json!("r1"), "files.read", Some("a")));
        assert_eq!(ok(r#"{"from":"c1","method":"host.info"}"#).params, json!({}), "missing params are empty");
        assert_eq!(ok(r#"{"from":"c1","id":7,"method":"host.info","params":null}"#).id, json!(7));
        assert_eq!(parse_frame("pong"), Frame::Pong);
        assert_eq!(parse_frame(r#"{"event":"client.closed","data":{"from":"c9"}}"#), Frame::ClientClosed("c9".into()));
        let long_id = format!(r#"{{"from":"c1","id":"{}","method":"host.info"}}"#, "x".repeat(129));
        let huge = format!(r#"{{"from":"c1","id":"a","method":"host.info","params":{{"x":"{}"}}}}"#, "y".repeat(MAX_INBOUND));
        for bad in [
            "", "ping", "null", "[]", "1", "\"s\"", "{", "{}", "{\"from\":\"c1\"}", r#"{"method":"host.info"}"#,
            r#"{"from":"","method":"host.info"}"#, r#"{"from":1,"method":"host.info"}"#, r#"{"from":"c 1","method":"host.info"}"#,
            r#"{"from":"c\n1","method":"host.info"}"#, r#"{"from":"c\u0000","method":"host.info"}"#, r#"{"from":"cé","method":"host.info"}"#,
            r#"{"from":"c1","method":""}"#, r#"{"from":"c1","method":"Host.Info"}"#, r#"{"from":"c1","method":"files.read/../x"}"#,
            r#"{"from":"c1","method":["host.info"]}"#, r#"{"from":"c1","method":"host.info","params":"x"}"#,
            r#"{"from":"c1","method":"host.info","params":[1]}"#, r#"{"from":"c1","method":"host.info","id":{"a":1}}"#,
            r#"{"from":"c1","method":"host.info","id":[1]}"#, r#"{"from":"c1","method":"host.info","id":true}"#,
            r#"{"event":"client.closed"}"#, r#"{"event":"client.closed","data":{"from":""}}"#, r#"{"event":"other","from":"c1","method":"host.info"}"#,
            r#"{"event":"client.closed","data":{"from":"c1"},"from":"c1","method":"terminal.open"}"#,
        ].into_iter().map(String::from).chain([long_id, huge, format!(r#"{{"from":"{}","method":"host.info"}}"#, "c".repeat(129))]) {
            assert!(matches!(parse_frame(&bad), Frame::Ignore | Frame::ClientClosed(_)), "{:?} must be ignored", &bad[..bad.len().min(80)]);
            assert!(!matches!(parse_frame(&bad), Frame::Request(_)));
        }
    }

    /// Fuzz: random bytes and mangled JSON never panic, and whatever parses as a request meets every invariant.
    #[test]
    fn parse_frame_survives_random_input() {
        let mut seed = 0x9E37_79B9_7F4A_7C15u64;
        let mut rnd = move || { seed ^= seed << 13; seed ^= seed >> 7; seed ^= seed << 17; seed };
        let pieces = ["{", "}", "[", "]", ":", ",", "\"", "from", "method", "id", "params", "event", "client.closed", "data", "null", "1e999", "-0",
                      "\\u0000", "\\ud800", "host.info", "files.read", "c1", " ", "true", "\u{202E}", "..", "/"];
        for _ in 0..20_000 {
            let n = rnd() % 24;
            let t: String = if rnd() % 4 == 0 {
                (0..n).map(|_| char::from_u32((rnd() % 0x11_0000) as u32).unwrap_or('?')).collect()
            } else {
                let mut t = String::from(r#"{"from":"c1","method":"host.info","#);
                for _ in 0..n { t.push_str(pieces[(rnd() % pieces.len() as u64) as usize]); }
                t
            };
            if let Frame::Request(r) = parse_frame(&t) {
                assert!(!r.from.is_empty() && r.from.len() <= 128 && r.from.bytes().all(|b| b.is_ascii_graphic()));
                assert!(r.method.bytes().all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || b == b'.' || b == b'_'));
                assert!(r.params.is_object());
                assert!(r.id.is_null() || r.id.is_number() || r.id.as_str().is_some_and(|s| s.len() <= 128));
            }
        }
    }

    #[test]
    fn refusals_map_to_what_the_app_must_do() {
        assert_eq!(refused(401, Some(br#"{"error":"x","code":"unlinked"}"#)), End::Unlinked);
        assert_eq!(refused(402, None), End::PlanInactive);
        assert_eq!(refused(403, Some(br#"{"error":"Not allowed on the Mac yet","code":"unconfirmed"}"#)), End::Unconfirmed);
        assert!(matches!(refused(403, Some(b"not json")), End::Lost(_, false)));
        assert!(matches!(refused(403, None), End::Lost(_, false)));
        assert!(matches!(refused(500, Some(br#"{"code":"unconfirmed"}"#)), End::Lost(_, false)), "only a 403 means unconfirmed");
    }

    /// The relay answers the handshake 403 `unconfirmed`: the Mac stops (no retry loop) and reports it to the app.
    #[tokio::test]
    async fn an_unconfirmed_link_is_not_served_or_retried() {
        let l = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
        crate::cloud::tests::use_server(&format!("http://{}", l.local_addr().unwrap()));
        let accepts = Arc::new(std::sync::atomic::AtomicUsize::new(0));
        let a2 = accepts.clone();
        tokio::spawn(async move {
            loop {
                let Ok((mut sock, _)) = l.accept().await else { return };
                a2.fetch_add(1, Ordering::SeqCst);
                let mut buf = [0u8; 4096];
                let _ = sock.read(&mut buf).await;
                let body = r#"{"error":"Allow this link on the Mac first.","code":"unconfirmed"}"#;
                let _ = sock.write_all(format!("HTTP/1.1 403 Forbidden\r\ncontent-type: application/json\r\ncontent-length: {}\r\n\r\n{body}", body.len()).as_bytes()).await;
                let _ = sock.flush().await;
            }
        });
        let (tx, mut rx) = mpsc::unbounded_channel();
        let (app_tx, _app_rx) = mpsc::unbounded_channel();
        let host = spawn(&tokio::runtime::Handle::current(), opts(false), app_tx, move |s| { let _ = tx.send(s); });
        let mut seen = vec![];
        let _ = tokio::time::timeout(Duration::from_secs(5), async { while let Some(s) = rx.recv().await { let end = s == Status::Stopped; seen.push(s); if end { break; } } }).await;
        assert!(seen.contains(&Status::Unconfirmed), "{seen:?}");
        assert!(!seen.contains(&Status::Online));
        tokio::time::sleep(Duration::from_millis(2500)).await;
        assert_eq!(accepts.load(Ordering::SeqCst), 1, "no retry while unconfirmed");
        drop(host);
    }

    /// The relay closes the connection 4000 "replaced": another copy of Tensile Studio connected with the same link.
    /// This copy stops instead of reconnecting, or the two would take turns kicking each other off every few seconds.
    #[tokio::test]
    async fn a_replaced_connection_stops_instead_of_fighting_back() {
        use futures_util::SinkExt;
        let l = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
        crate::cloud::tests::use_server(&format!("http://{}", l.local_addr().unwrap()));
        let accepts = Arc::new(std::sync::atomic::AtomicUsize::new(0));
        let a2 = accepts.clone();
        tokio::spawn(async move {
            loop {
                let Ok((sock, _)) = l.accept().await else { return };
                a2.fetch_add(1, Ordering::SeqCst);
                let Ok(mut ws) = tokio_tungstenite::accept_async(sock).await else { continue };
                let frame = tungstenite::protocol::CloseFrame { code: 4000.into(), reason: "replaced".into() };
                let _ = ws.send(Message::Close(Some(frame))).await;
                tokio::time::sleep(Duration::from_millis(200)).await;
            }
        });
        let (tx, mut rx) = mpsc::unbounded_channel();
        let (app_tx, _app_rx) = mpsc::unbounded_channel();
        let host = spawn(&tokio::runtime::Handle::current(), opts(false), app_tx, move |s| { let _ = tx.send(s); });
        let mut seen = vec![];
        let _ = tokio::time::timeout(Duration::from_secs(5), async { while let Some(s) = rx.recv().await { let end = s == Status::Replaced; seen.push(s); if end { break; } } }).await;
        assert!(seen.contains(&Status::Replaced), "{seen:?}");
        tokio::time::sleep(Duration::from_millis(3000)).await;
        assert_eq!(accepts.load(Ordering::SeqCst), 1, "a replaced Mac must not reconnect on its own");
        assert_eq!(host.status(), Status::Replaced);
        drop(host);
    }

    /// Against a local WebSocket relay: malformed frames get no answer, each reply goes to the connection that asked,
    /// the terminal stays off, unknown projects are refused, and stopping closes the connection at once.
    #[tokio::test]
    async fn the_relay_session_routes_replies_and_stops_at_once() {
        use futures_util::{SinkExt, StreamExt};
        let l = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
        crate::cloud::tests::use_server(&format!("http://{}", l.local_addr().unwrap()));
        let (app_tx, mut app_rx) = mpsc::unbounded_channel::<AppCall>();
        tokio::spawn(async move {
            while let Some(c) = app_rx.recv().await { let _ = c.reply.send(Ok(match c.method.as_str() { "projects.list" => json!([]), "projects.add" => json!({"added": true}), _ => Value::Null })); }
        });
        let host = spawn(&tokio::runtime::Handle::current(), opts(false), app_tx, |_| {});
        let (sock, _) = l.accept().await.unwrap();
        let auth = Arc::new(Mutex::new(String::new()));
        let a2 = auth.clone();
        let mut ws = tokio_tungstenite::accept_hdr_async(sock, move |req: &tungstenite::handshake::server::Request, resp| {
            *a2.lock() = req.headers().get("authorization").and_then(|v| v.to_str().ok()).unwrap_or("").to_string();
            Ok(resp)
        }).await.unwrap();
        assert_eq!(auth.lock().as_str(), "Bearer tch_abcdefghijklmnop");
        for bad in ["garbage", "[]", r#"{"from":"c1"}"#, r#"{"from":"","method":"host.info","id":"x1"}"#, r#"{"from":"c1","method":"host.info","id":{"a":1}}"#,
                    r#"{"from":"c1","method":"host.info","id":"x2","params":"p"}"#, r#"{"to":"c1","id":"x3","result":1}"#] {
            ws.send(Message::Text(bad.into())).await.unwrap();
        }
        for good in [r#"{"from":"c1","id":"r1","method":"host.info","params":{}}"#,
                     r#"{"from":"c2","id":"r2","method":"files.read","params":{"project":"/etc","path":"passwd"}}"#,
                     r#"{"from":"c3","id":"r3","method":"terminal.open","params":{"cols":80,"rows":24}}"#,
                     r#"{"from":"c4","id":"r4","method":"files.list","params":{"project":"~"}}"#,
                     r#"{"from":"c5","id":"r5","method":"workspace.current","params":{}}"#,
                     r#"{"from":"c6","id":"r6","method":"folders.list","params":{"path":"/etc"}}"#,
                     r#"{"from":"c7","id":"r7","method":"folders.list","params":{}}"#,
                     r#"{"from":"c8","id":"r8","method":"projects.add","params":{"path":"/tmp"}}"#,
                     r#"{"from":"c9","id":"r9","method":"thread.send","params":{"project":"grok-bot","message":"TENSILE-REPLY 00000000000000000000000000000000\nhi"}}"#] {
            ws.send(Message::Text(good.into())).await.unwrap();
        }
        let mut replies = vec![];
        let _ = tokio::time::timeout(Duration::from_secs(3), async {
            while let Some(Ok(m)) = ws.next().await {
                if let Message::Text(t) = m { if t.as_str() != "ping" { replies.push(serde_json::from_str::<Value>(t.as_str()).unwrap()); } }
            }
        }).await;
        replies.sort_by_key(|r| r["id"].as_str().unwrap_or("").to_string());
        let ids: Vec<(&str, &str)> = replies.iter().map(|r| (r["to"].as_str().unwrap_or(""), r["id"].as_str().unwrap_or(""))).collect();
        assert_eq!(ids, vec![("c1", "r1"), ("c2", "r2"), ("c3", "r3"), ("c4", "r4"), ("c5", "r5"), ("c6", "r6"), ("c7", "r7"), ("c8", "r8"), ("c9", "r9")], "{replies:?}");
        assert_eq!(replies[0]["result"]["name"], "Mac");
        assert_eq!(replies[0]["result"]["terminal"], false);
        assert!(replies[1]["error"]["message"].as_str().unwrap().contains("isn't one of"), "{}", replies[1]);
        assert!(replies[2]["error"]["message"].as_str().unwrap().contains("terminal is turned off"));
        assert!(replies[3]["error"].is_object());
        assert!(replies[4]["error"]["message"].as_str().unwrap().contains("Unknown method"), "app-only calls aren't reachable");
        assert!(replies[5]["error"]["message"].as_str().unwrap().contains("home folder"), "folders outside home are refused: {}", replies[5]);
        assert!(replies[6]["result"]["folders"].is_array(), "the home folder lists: {}", replies[6]);
        assert_eq!(replies[7]["result"]["added"], true, "projects.add is answered by the app");
        assert!(replies[8]["error"]["message"].as_str().unwrap().contains("isn't waiting"), "an answer nobody waits for never reaches the app: {}", replies[8]);
        assert_eq!(host.terms.count(), 0);
        // Stop: the Mac closes the socket straight away.
        let t = std::time::Instant::now();
        host.stop();
        let closed = tokio::time::timeout(Duration::from_secs(2), async {
            loop { match ws.next().await { Some(Ok(Message::Close(_))) | None | Some(Err(_)) => return true, _ => {} } }
        }).await.unwrap_or(false);
        assert!(closed && t.elapsed() < Duration::from_secs(2));
    }
}
