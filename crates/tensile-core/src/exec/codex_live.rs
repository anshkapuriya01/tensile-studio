//! Codex through its app server (`codex app-server`, JSON-RPC over stdio), used for chats because `codex exec` reads
//! nothing after its prompt while the app server takes a note mid-turn (`turn/steer`). Its items are the ones
//! `exec --json` prints under other names, so they are translated and go through the same `CodexState`. When the server
//! can't start the turn, the caller uses `codex exec`.
use super::cli::{codex_config, stream_live, CliCtx, CodexState};
use super::steer::Steer;
use super::{j, RunRequest};
use crate::model::PermissionMode;
use crate::recorder::RunRecorder;
use crate::shell::ProcessResult;
use parking_lot::Mutex;
use serde_json::{json, Value};
use std::collections::{HashMap, HashSet};
use std::sync::Arc;
use std::time::Duration;
use tokio::sync::{mpsc, watch};

/// Notifications Tensile has no use for (they would only fill the run log).
const QUIET: [&str; 10] = ["hook/started", "hook/completed", "mcpServer/startupStatus/updated", "thread/status/changed", "skills/changed", "account/updated",
    "item/commandExecution/outputDelta", "item/fileChange/outputDelta", "item/reasoning/textDelta", "turn/diff/updated"];
/// How long the server gets to accept the turn before `codex exec` takes over.
const START_WAIT: Duration = Duration::from_secs(45);

const START: i64 = 2;
const TURN: i64 = 3;
/// Request ids from here on are notes.
const FIRST_NOTE: i64 = 10;

fn rpc(id: i64, method: &str, params: Value) -> String { format!("{}\n", json!({"jsonrpc": "2.0", "id": id, "method": method, "params": params})) }

/// Opens or resumes the thread. The folder isn't named here: that makes Codex write the project into the user's config as
/// trusted. A new thread takes the server's working directory; `turn_request` sets it for a resumed one.
fn thread_request(req: &RunRequest) -> String {
    let sandbox = match req.permission { PermissionMode::ReadOnly => "read-only", PermissionMode::WorkspaceWrite => "workspace-write", PermissionMode::FullAuto => "danger-full-access" };
    let mut p = json!({"sandbox": sandbox, "approvalPolicy": "never"});
    if req.agent.model != "default" { p["model"] = json!(req.agent.model); }
    match &req.resume_session_id {
        Some(id) => { p["threadId"] = json!(id); p["excludeTurns"] = json!(true); rpc(START, "thread/resume", p) }
        None => rpc(START, "thread/start", p),
    }
}

fn turn_request(req: &RunRequest, thread: &str) -> String {
    let text = if req.resume_session_id.is_none() { req.combined_prompt() } else { req.prompt.clone() };
    let mut input = vec![json!({"type": "text", "text": text})];
    input.extend(req.image_files.iter().map(|f| json!({"type": "localImage", "path": f})));
    let mut p = json!({"threadId": thread, "input": input, "cwd": req.ws()});
    if let Some(e) = &req.effort { p["effort"] = json!(e); }
    rpc(TURN, "turn/start", p)
}

/// An app-server item as `exec --json` prints it; None for items that have no counterpart there.
fn exec_item(it: &Value) -> Option<Value> {
    let status = match j::s(it, "status") { Some("inProgress") => "in_progress", Some(s) => s, None => "" };
    let lines = |k: &str| j::arr(it, k).iter().filter_map(|x| x.as_str()).collect::<Vec<_>>().join("\n\n");
    let mut out = match j::s(it, "type")? {
        "agentMessage" => json!({"type": "agent_message", "text": j::s(it, "text").unwrap_or("")}),
        "reasoning" => {
            let t = lines("summary");
            let t = if t.trim().is_empty() { lines("content") } else { t };
            if t.trim().is_empty() { return None; }
            json!({"type": "reasoning", "text": t})
        }
        "commandExecution" => json!({"type": "command_execution", "command": it["command"], "aggregated_output": it["aggregatedOutput"], "exit_code": it["exitCode"]}),
        "fileChange" => json!({"type": "file_change", "changes": j::arr(it, "changes").iter()
            .map(|c| json!({"path": c["path"], "kind": j::s(j::obj(c, "kind"), "type").unwrap_or("update")})).collect::<Vec<_>>()}),
        "mcpToolCall" => json!({"type": "mcp_tool_call", "server": it["server"], "tool": it["tool"], "arguments": it["arguments"], "result": it["result"], "error": it["error"]}),
        "webSearch" => json!({"type": "web_search", "query": it["query"]}),
        _ => return None,
    };
    out["id"] = it["id"].clone();
    out["status"] = json!(status);
    Some(out)
}

const COUNTS: [(&str, &str); 4] = [("inputTokens", "input_tokens"), ("cachedInputTokens", "cached_input_tokens"), ("outputTokens", "output_tokens"), ("reasoningOutputTokens", "reasoning_output_tokens")];

/// One turn's conversation with the server.
struct Live {
    out: mpsc::UnboundedSender<String>,
    first_turn: Box<dyn Fn(&str) -> String + Send>,
    steer: Steer,
    /// (thread, turn) once the turn runs: notes can go in.
    running: watch::Sender<Option<(String, String)>>,
    over: watch::Sender<bool>,
    thread: String,
    /// Items whose text already arrived piece by piece.
    streamed: HashSet<String>,
    /// The message being written and where it starts in the run's text. A note makes Codex drop a half-written one.
    writing: Option<(String, usize)>,
    /// Token totals of the thread before this turn (a resumed thread starts with its earlier ones).
    before: Option<HashMap<&'static str, i64>>,
    usage: Value,
    notes: Arc<Mutex<HashMap<i64, String>>>,
    accepted: Arc<Mutex<bool>>,
}

impl Live {
    fn end(&self) { let _ = self.running.send(None); let _ = self.over.send(true); }

    fn on(&mut self, v: &Value, st: &mut CodexState, rec: &RunRecorder, ctx: &CliCtx) {
        match (j::s(v, "method"), v.get("id")) {
            (Some(m), None) => self.notification(m, j::obj(v, "params"), st, rec, ctx),
            // Codex asks the client something (an approval, a form). Nobody is there to answer: say so, or it waits forever.
            (Some(m), Some(id)) => { let _ = self.out.send(format!("{}\n", json!({"jsonrpc": "2.0", "id": id, "error": {"code": -32601, "message": format!("{m} isn't available in this client")}}))); }
            (None, Some(id)) => self.reply(id.as_i64().unwrap_or(0), v, st, rec, ctx),
            _ => {}
        }
    }

    fn reply(&mut self, id: i64, v: &Value, st: &mut CodexState, rec: &RunRecorder, ctx: &CliCtx) {
        let error = v.get("error").filter(|e| !e.is_null()).map(|e| j::s(e, "message").unwrap_or("refused").to_string());
        let result = j::obj(v, "result");
        match id {
            START => match j::s(j::obj(result, "thread"), "id") {
                Some(t) if error.is_none() => {
                    self.thread = t.to_string();
                    st.handle(&json!({"type": "thread.started", "thread_id": t}), rec, ctx);
                    let _ = self.out.send((self.first_turn)(t));
                }
                _ => self.end(),
            },
            TURN => match j::s(j::obj(result, "turn"), "id") {
                Some(t) if error.is_none() => { *self.accepted.lock() = true; let _ = self.running.send(Some((self.thread.clone(), t.to_string()))); }
                _ => self.end(),
            },
            // The turn no longer takes notes (it is ending): this one and the rest go out as the next message.
            _ if id >= FIRST_NOTE && error.is_some() => { let _ = self.running.send(None); if let Some(n) = self.notes.lock().get(&id) { self.steer.refuse(n); } }
            _ => {}
        }
    }

    fn notification(&mut self, method: &str, p: &Value, st: &mut CodexState, rec: &RunRecorder, ctx: &CliCtx) {
        match method {
            "turn/started" => st.handle(&json!({"type": "turn.started"}), rec, ctx),
            "item/started" | "item/completed" => {
                let it = j::obj(p, "item");
                if j::s(it, "type") == Some("userMessage") { if let Some(id) = j::s(it, "clientId") { self.steer.ack(id, rec); } return; }
                if method == "item/completed" && self.writing.as_ref().is_some_and(|w| Some(w.0.as_str()) == j::s(it, "id")) { self.writing = None; }
                let Some(mut e) = exec_item(it) else { return };
                if self.streamed.contains(j::s(it, "id").unwrap_or("")) { e["streamed"] = json!(true); }
                st.handle(&json!({"type": if method == "item/started" { "item.started" } else { "item.completed" }, "item": e}), rec, ctx);
            }
            "item/agentMessage/delta" | "item/reasoning/summaryTextDelta" => {
                let (id, d) = (j::s(p, "itemId").unwrap_or(""), j::s(p, "delta").unwrap_or(""));
                self.streamed.insert(id.to_string());
                st.first_token(rec);
                if method != "item/agentMessage/delta" { return rec.append_thinking(d); }
                if self.writing.as_ref().is_none_or(|w| w.0 != id) {
                    if let Some((_, start)) = self.writing.take() { rec.truncate_text(start); }
                    self.writing = Some((id.to_string(), rec.text_len()));
                }
                rec.append_text(d);
            }
            "item/reasoning/summaryPartAdded" => { if j::i(p, "summaryIndex").unwrap_or(0) > 0 { rec.append_thinking("\n\n"); } }
            "turn/plan/updated" => {
                let items: Vec<Value> = j::arr(p, "plan").iter().map(|s| json!({"text": s["step"]})).collect();
                st.handle(&json!({"type": "item.completed", "item": {"type": "todo_list", "items": items}}), rec, ctx);
            }
            "thread/tokenUsage/updated" => {
                let (total, last) = (j::obj(j::obj(p, "tokenUsage"), "total"), j::obj(j::obj(p, "tokenUsage"), "last"));
                if !*self.accepted.lock() { return; } // a resumed thread reports its old totals first
                let n = |v: &Value, k: &str| j::i(v, k).unwrap_or(0);
                let before = self.before.get_or_insert_with(|| COUNTS.iter().map(|(k, _)| (*k, n(total, k) - n(last, k))).collect());
                self.usage = Value::Object(COUNTS.iter().map(|(k, out)| (out.to_string(), json!(n(total, k) - before[k]))).collect());
            }
            "warning" => st.handle(&json!({"type": "item.completed", "item": {"type": "error", "message": p["message"]}}), rec, ctx),
            "error" => st.handle(&json!({"type": "error", "message": j::obj(p, "error")["message"]}), rec, ctx),
            "turn/completed" => {
                let turn = j::obj(p, "turn");
                match j::s(turn, "status") {
                    Some("failed") | Some("interrupted") => st.handle(&json!({"type": "turn.failed", "error": {"message": j::s(j::obj(turn, "error"), "message").unwrap_or("The turn was interrupted.")}}), rec, ctx),
                    _ => st.handle(&json!({"type": "turn.completed", "usage": self.usage}), rec, ctx),
                }
                self.end();
            }
            _ => {}
        }
    }
}

/// Runs one turn. None when the server never accepted it (nothing has happened yet: use `codex exec`).
pub async fn run(bin: &str, req: &RunRequest, rec: &RunRecorder, steer: &Steer, state: Arc<Mutex<CodexState>>) -> Option<ProcessResult> {
    let (tx, rx) = mpsc::unbounded_channel::<String>();
    let (running_tx, mut running) = watch::channel(None);
    let (over_tx, mut over) = watch::channel(false);
    let (stop_tx, stop_rx) = watch::channel(false);
    let notes: Arc<Mutex<HashMap<i64, String>>> = Default::default();
    let accepted: Arc<Mutex<bool>> = Default::default();
    let _ = tx.send(rpc(1, "initialize", json!({"clientInfo": {"name": "tensile-studio", "title": "Tensile Studio", "version": env!("CARGO_PKG_VERSION")},
        "capabilities": {"optOutNotificationMethods": QUIET}})));
    let _ = tx.send(format!("{}\n", json!({"jsonrpc": "2.0", "method": "initialized", "params": {}})));
    let _ = tx.send(thread_request(req));

    let (ctx, r2, turn_req) = (CliCtx::of(req), rec.clone(), req.clone());
    // The server ends when its input does, so the line handler gets a relay instead of a sender of its own.
    let (relay_tx, mut relay) = mpsc::unbounded_channel::<String>();
    let mut live = Live { out: relay_tx, first_turn: Box::new(move |t| turn_request(&turn_req, t)), steer: steer.clone(), running: running_tx, over: over_tx, thread: String::new(),
                          streamed: HashSet::new(), writing: None, before: None, usage: json!({}), notes: notes.clone(), accepted: accepted.clone() };
    let mut args = vec!["app-server".to_string()];
    args.extend(codex_config(req));
    let process = stream_live(bin, &args, req, rec, rx, &[], move |line| {
        if let Some(v) = super::cli::parse(line) { live.on(&v, &mut state.lock(), &r2, &ctx); }
    }, Some(stop_rx));

    let a2 = accepted.clone();
    let feed = async move {
        let start = tokio::time::Instant::now() + START_WAIT;
        let mut id = FIRST_NOTE;
        loop {
            let turn = running.borrow_and_update().clone();
            tokio::select! {
                _ = over.changed() => break,
                Some(m) = relay.recv() => { let _ = tx.send(m); }
                _ = running.changed() => {}
                n = steer.next(), if turn.is_some() => {
                    let (thread, turn) = turn.unwrap_or_default();
                    notes.lock().insert(id, n.id.clone());
                    let _ = tx.send(rpc(id, "turn/steer", json!({"threadId": thread, "expectedTurnId": turn, "clientUserMessageId": n.id, "input": [{"type": "text", "text": n.text}]})));
                    id += 1;
                }
                _ = tokio::time::sleep_until(start), if !*a2.lock() => break,
            }
        }
        drop(tx);
        tokio::time::sleep(Duration::from_secs(3)).await;
        let _ = stop_tx.send(true);
        std::future::pending::<ProcessResult>().await
    };
    let result = tokio::select! { r = process => r, r = feed => r };
    let ok = *accepted.lock();
    // `cancelled` here only means Tensile ended the server after the turn.
    ok.then_some(ProcessResult { cancelled: false, ..result })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::model::*;

    fn agent() -> AgentDescriptor { AgentDescriptor::new("codex:gpt-6-luna", "Codex", "Codex CLI", AgentKind::CliAgent, Backend::Codex, "gpt-6-luna", "codex") }
    fn rec() -> RunRecorder { RunRecorder::new(Run::new(RunKind::Task, "t", "p", "p", None, agent(), "/w", None, None, PermissionMode::WorkspaceWrite)) }

    /// Lines recorded from codex-cli 0.179 (shortened), with a note sent while a command ran.
    #[tokio::test]
    async fn a_recorded_turn_reads_like_exec_and_confirms_the_note() {
        let (out, mut sent) = mpsc::unbounded_channel();
        let (running, turn) = watch::channel(None);
        let (over, done) = watch::channel(false);
        let steer = Steer::new();
        steer.send("the word is BANANA");
        let note = steer.next().await;
        let notes: Arc<Mutex<HashMap<i64, String>>> = Default::default();
        notes.lock().insert(FIRST_NOTE, note.id.clone());
        let mut l = Live { out, first_turn: Box::new(|t| format!("TURN {t}")), steer: steer.clone(), running, over, thread: String::new(), streamed: HashSet::new(), writing: None, before: None, usage: json!({}),
                           notes, accepted: Default::default() };
        let (mut st, r, ctx) = (CodexState::default(), rec(), CliCtx { workspace: "/w".into(), model: None });
        let usage = |total: i64, last: i64| json!({"method": "thread/tokenUsage/updated", "params": {"tokenUsage": {"total": {"inputTokens": total, "cachedInputTokens": 10, "outputTokens": 5}, "last": {"inputTokens": last, "cachedInputTokens": 0, "outputTokens": 5}}}});
        for v in [
            json!({"id": 1, "result": {"userAgent": "x"}}),
            json!({"id": 2, "result": {"thread": {"id": "T1"}}}),
            usage(900, 900), // the resumed thread's old totals
            json!({"id": 3, "result": {"turn": {"id": "U1"}}}),
            json!({"method": "turn/started", "params": {}}),
            json!({"id": 77, "method": "item/tool/requestUserInput", "params": {}}),
            json!({"method": "item/started", "params": {"item": {"type": "commandExecution", "id": "c1", "command": "/bin/zsh -lc 'ls'", "status": "inProgress"}}}),
            json!({"method": "item/completed", "params": {"item": {"type": "userMessage", "id": "m2", "clientId": note.id}}}),
            json!({"method": "item/completed", "params": {"item": {"type": "commandExecution", "id": "c1", "command": "/bin/zsh -lc 'ls'", "status": "completed", "aggregatedOutput": "a.txt", "exitCode": 0}}}),
            json!({"method": "item/completed", "params": {"item": {"type": "fileChange", "id": "f1", "status": "completed", "changes": [{"path": "/w/b.txt", "kind": {"type": "add"}, "diff": "+"}]}}}),
            usage(1100, 200),
            json!({"method": "item/agentMessage/delta", "params": {"itemId": "a0", "delta": "Dropped when the no"}}),
            json!({"method": "item/agentMessage/delta", "params": {"itemId": "a1", "delta": "It is "}}),
            json!({"method": "item/agentMessage/delta", "params": {"itemId": "a1", "delta": "BANANA."}}),
            json!({"method": "item/completed", "params": {"item": {"type": "agentMessage", "id": "a1", "text": "It is BANANA."}}}),
            usage(1300, 200),
            json!({"method": "turn/completed", "params": {"turn": {"id": "U1", "status": "completed"}}}),
        ] {
            if j::i(&v, "id") == Some(3) { assert!(turn.borrow().is_none()); }
            l.on(&v, &mut st, &r, &ctx);
            if j::i(&v, "id") == Some(3) { assert_eq!(*turn.borrow(), Some(("T1".into(), "U1".into()))); }
        }
        assert_eq!(sent.try_recv().unwrap(), "TURN T1");
        assert!(sent.try_recv().unwrap().contains("\"id\":77"), "a request from the server is answered");
        assert!(*done.borrow() && !steer.in_flight());
        let run = r.snapshot();
        assert_eq!((run.text.trim(), st.last_message.as_str()), ("It is BANANA.", "It is BANANA."), "streamed text isn't written twice");
        assert_eq!((run.tool_calls[0].output.as_deref(), run.files[0].path.as_str(), run.files[0].kind), (Some("a.txt"), "b.txt", FileChangeKind::Created));
        assert_eq!((run.usage.input, run.usage.cache_read, run.usage.output), (400, 0, 5), "only this turn's tokens");
        assert_eq!(run.environment["thread id"], "T1");
        assert!(run.events.iter().any(|e| e.kind == super::super::steer::EVENT && e.body.as_deref() == Some("the word is BANANA")));
    }

    #[test]
    fn a_failed_turn_keeps_its_message() {
        let (out, _s) = mpsc::unbounded_channel();
        let mut l = Live { out, first_turn: Box::new(|_| String::new()), steer: Steer::new(), running: watch::channel(None).0, over: watch::channel(false).0, thread: "T".into(), streamed: HashSet::new(), writing: None,
                           before: None, usage: json!({}), notes: Default::default(), accepted: Arc::new(Mutex::new(true)) };
        let (mut st, r, ctx) = (CodexState::default(), rec(), CliCtx { workspace: "/w".into(), model: None });
        l.on(&json!({"method": "turn/completed", "params": {"turn": {"status": "failed", "error": {"message": "The 'gpt-x' model is not supported when using Codex with a ChatGPT account."}}}}), &mut st, &r, &ctx);
        assert!(st.error_message().unwrap().contains("not supported"));
    }

    #[test]
    fn requests_carry_the_run() {
        let mut q = RunRequest::new(agent(), "hi".into(), Some("SYS".into()), "/w".into(), PermissionMode::WorkspaceWrite);
        q.effort = Some("low".into());
        q.image_files = vec!["/w/a.png".into()];
        let p = |s: String| serde_json::from_str::<Value>(&s).unwrap();
        let v = p(thread_request(&q));
        assert_eq!((v["method"].as_str(), v["params"]["sandbox"].as_str(), v["params"]["model"].as_str()), (Some("thread/start"), Some("workspace-write"), Some("gpt-6-luna")));
        assert!(v["params"].get("cwd").is_none(), "naming the folder would add it to the user's trusted projects");
        let v = p(turn_request(&q, "T"));
        assert_eq!((v["params"]["input"][0]["text"].as_str(), v["params"]["input"][1]["path"].as_str(), v["params"]["effort"].as_str()), (Some("SYS\n\nhi"), Some("/w/a.png"), Some("low")));
        q.resume_session_id = Some("T9".into());
        assert_eq!(p(thread_request(&q))["params"]["threadId"], "T9");
        assert_eq!(p(turn_request(&q, "T9"))["params"]["cwd"], "/w", "a resumed thread works in the project, not where it was made");
        assert_eq!(p(turn_request(&q, "T9"))["params"]["input"][0]["text"], "hi", "the session already has the system prompt");
    }
}
