//! Agent CLIs: Claude Code (`-p --output-format stream-json`), Codex (`exec --json`), Antigravity (`agy`), OpenCode,
//! Gemini CLI, any CLI by command template, and the AirLLM runner. Port of Adapters/CLIAdapters.swift,
//! the CLI helpers of AdapterCore.swift and AirLLMAdapter (LocalAdapters.swift).
use super::{dev_tools_allowed, err, j, ExecError, ExecResult, RunRequest};
use crate::mcp::gateway;
use crate::model::{FileChangeKind, PermissionMode, TokenUsage};
use crate::recorder::{RunRecorder, UsagePatch};
use crate::shell::{self, ProcessResult, RunOptions};
use once_cell::sync::Lazy;
use parking_lot::Mutex;
use regex::Regex;
use serde_json::{json, Value};
use std::collections::{BTreeMap, BTreeSet, HashMap};
use std::sync::Arc;

// MARK: - shared helpers

static ANSI: Lazy<Regex> = Lazy::new(|| Regex::new("\u{1B}\\[[0-9;?]*[ -/]*[@-~]").unwrap());
static AUTH: Lazy<Regex> = Lazy::new(|| Regex::new("(?i)auth|login|sign in|unauthori").unwrap());

pub fn strip_ansi(s: &str) -> String { ANSI.replace_all(s, "").into_owned() }

/// Arguments shortened for the run header: long ones clipped, ones with spaces quoted, newlines shown as ⏎.
pub fn short_args(args: &[String]) -> String {
    args.iter().map(|a| {
        let t = if a.chars().count() > 70 { a.chars().take(67).collect::<String>() + "…" } else { a.clone() };
        if t.contains(' ') || t.contains('\n') { format!("'{}'", t.replace('\n', "⏎")) } else { t }
    }).collect::<Vec<_>>().join(" ")
}

/// The agent's own binary when set and executable, else `name` on the login PATH.
pub fn binary(req: &RunRequest, name: &str) -> ExecResult<String> {
    if let Some(b) = req.agent.binary.as_ref().filter(|b| crate::paths::is_executable(b)) { return Ok(b.clone()); }
    shell::which(name).ok_or_else(|| err(format!("{} is not installed ({name} was not found on PATH).", req.agent.family)))
}

/// `p` relative to the workspace root when inside it, else unchanged (an absolute path then).
pub fn relative(p: &str, root: &str) -> String {
    let prefix = format!("{}/", root.trim_end_matches('/'));
    p.strip_prefix(&prefix).map(String::from).unwrap_or_else(|| p.to_string())
}

/// Streams a CLI and records every stdout line as raw data; `on_line` sees each stdout line.
pub async fn stream(bin: &str, args: &[String], req: &RunRequest, rec: &RunRecorder, stdin: Option<String>, env: &[(&str, &str)],
                    on_line: impl FnMut(&str) + Send + 'static) -> ProcessResult {
    stream_ex(bin, args, req, rec, stdin, env, on_line, |_| {}, None).await
}

/// `stream` that also shows each stderr line to `on_err`, and stops the CLI when `stop` turns true (the result then
/// reports `cancelled`; callers that set `stop` themselves check their own error first).
#[allow(clippy::too_many_arguments)]
pub async fn stream_ex(bin: &str, args: &[String], req: &RunRequest, rec: &RunRecorder, stdin: Option<String>, env: &[(&str, &str)],
                       on_line: impl FnMut(&str) + Send + 'static, on_err: impl FnMut(&str) + Send + 'static,
                       stop: Option<tokio::sync::watch::Receiver<bool>>) -> ProcessResult {
    let (opts, out, err_cb) = prepare(bin, args, req, rec, stdin, env, on_line, on_err);
    let result = match stop {
        Some(rx) => shell::run_streaming_cancel(bin, args, opts, rx, Some(out), Some(err_cb)).await,
        None => shell::run_streaming(bin, args, opts, Some(out), Some(err_cb)).await,
    };
    record_exit(rec, &result);
    result
}

/// `stream_ex` for a CLI that keeps reading its stdin: strings from `input` go in as they come, and dropping the sender
/// ends its input.
#[allow(clippy::too_many_arguments)]
pub async fn stream_live(bin: &str, args: &[String], req: &RunRequest, rec: &RunRecorder, input: tokio::sync::mpsc::UnboundedReceiver<String>, env: &[(&str, &str)],
                         on_line: impl FnMut(&str) + Send + 'static, stop: Option<tokio::sync::watch::Receiver<bool>>) -> ProcessResult {
    let (opts, out, err_cb) = prepare(bin, args, req, rec, None, env, on_line, |_| {});
    let result = shell::run_live(bin, args, opts, stop, input, Some(out), Some(err_cb)).await;
    record_exit(rec, &result);
    result
}

#[allow(clippy::too_many_arguments)]
fn prepare(bin: &str, args: &[String], req: &RunRequest, rec: &RunRecorder, stdin: Option<String>, env: &[(&str, &str)],
           mut on_line: impl FnMut(&str) + Send + 'static, mut on_err: impl FnMut(&str) + Send + 'static) -> (RunOptions, shell::LineCallback, shell::LineCallback) {
    let name = std::path::Path::new(bin).file_name().map(|n| n.to_string_lossy().to_string()).unwrap_or_else(|| bin.to_string());
    rec.set_command(&format!("{name} {}", short_args(args)));
    rec.set_env("cwd", &req.ws());
    rec.set_env("binary", bin);
    let mut environment = req.extra_env.clone();
    for (k, v) in env { environment.insert(k.to_string(), v.to_string()); }
    let opts = RunOptions { cwd: Some(req.workspace.clone()), env: environment, stdin, timeout_secs: Some(req.timeout_secs) };
    let (r1, r2) = (rec.clone(), rec.clone());
    (opts, Box::new(move |line: &str| { r1.first_byte(); r1.raw("stdout", line); on_line(line); }), Box::new(move |line: &str| { r2.raw("stderr", line); on_err(line); }))
}

fn record_exit(rec: &RunRecorder, result: &ProcessResult) {
    rec.set_exit_code(result.exit_code);
    if let Some(l) = &result.launch_error { rec.event("error", "Launch failed", Some(l)); }
}

pub fn failure(name: &str, r: &ProcessResult) -> ExecError {
    if let Some(l) = &r.launch_error { return err(l.clone()); }
    if r.timed_out { return err(format!("{name} timed out.")); }
    let tail = r.stderr_tail();
    if AUTH.is_match(&tail) {
        return err(format!("{name} needs you to sign in. Run it once in Terminal and log in, then try again.\n{tail}"));
    }
    err(format!("{name} exited with code {}{}", r.exit_code, if tail.is_empty() { String::new() } else { format!(":\n{tail}") }))
}

pub(crate) fn parse(line: &str) -> Option<Value> { serde_json::from_str::<Value>(line).ok().filter(|v| v.is_object()) }

fn model_opt(req: &RunRequest) -> Option<String> { (req.agent.model != "default").then(|| req.agent.model.clone()) }

fn strs_of(v: &Value, k: &str, name_key: Option<&str>) -> Vec<String> {
    j::arr(v, k).iter().filter_map(|x| x.as_str().map(String::from).or_else(|| name_key.and_then(|n| j::s(x, n).map(String::from)))).collect()
}

/// A tool input/output value as the run log shows it (strings as they are, JSON pretty-printed).
fn render(v: Option<&Value>) -> String { v.map(crate::recorder::render_json).unwrap_or_default() }

// MARK: - Claude Code
// `claude -p --output-format stream-json --verbose --include-partial-messages` streams every model request, thinking
// delta, tool call and result, plus the init environment and final usage/cost.

/// What the Claude parser needs from the request.
#[derive(Clone)]
pub struct CliCtx { pub workspace: String, pub model: Option<String> }
impl CliCtx { pub(crate) fn of(req: &RunRequest) -> Self { CliCtx { workspace: req.ws(), model: model_opt(req) } } }

#[derive(Default)]
pub struct ClaudeState {
    call: Option<i64>,
    blocks: HashMap<i64, String>,
    streamed: BTreeSet<String>,
    pub final_answer: Option<String>,
    /// The summary Claude Code wrote when the turn was `/compact` (native compaction).
    pub compact_summary: Option<String>,
    pub is_error: bool,
    pub error_text: Option<String>,
    /// Off in tests: the quota store lives in the user's Application Support folder.
    pub record_quota: bool,
}

/// The claude argument list for a request.
pub fn claude_args(req: &RunRequest) -> Vec<String> {
    let mut args: Vec<String> = ["-p", "--output-format", "stream-json", "--verbose", "--include-partial-messages"].iter().map(|s| s.to_string()).collect();
    // Keeps reading the user's messages while it works, and prints each one back once the model has it.
    if req.steer.is_some() { args.extend(["--input-format", "stream-json", "--replay-user-messages"].iter().map(|s| s.to_string())); }
    if let Some(sid) = &req.resume_session_id { args.extend(["--resume".into(), sid.clone()]); }
    if let Some(m) = model_opt(req) { args.extend(["--model".into(), m]); }
    if let Some(e) = &req.effort { args.extend(["--effort".into(), e.clone()]); }
    if let Some(s) = req.system.as_ref().filter(|s| !s.is_empty()) { args.extend(["--append-system-prompt".into(), s.clone()]); }
    match req.permission {
        // Default mode with no approver denies writes and shell; edit tools are removed outright.
        PermissionMode::ReadOnly => args.extend(["--permission-mode", "default", "--disallowedTools", "Write,Edit,MultiEdit,NotebookEdit"].iter().map(|s| s.to_string())),
        PermissionMode::WorkspaceWrite => args.extend(["--permission-mode".into(), "acceptEdits".into()]),
        PermissionMode::FullAuto => args.push("--dangerously-skip-permissions".into()),
    }
    for d in &req.extra_read_dirs { args.extend(["--add-dir".into(), d.clone()]); }
    // Headless runs have nobody to approve a command: pre-approve normal development work for "Edit workspace".
    let mut allowed = req.allowed_tools.clone();
    let mut servers = serde_json::Map::new();
    if req.permission == PermissionMode::WorkspaceWrite {
        let dev = dev_tools_allowed();
        allowed = dev.iter().cloned().chain(allowed.into_iter().filter(|a| !dev.contains(a))).collect();
        // Everything else (a command off that list, a path outside the project, a skill) asks the user through
        // Tensile's permission card instead of being denied. (Only once the script is installed: Claude Code refuses
        // to start with a prompt tool it can't reach.)
        if crate::home::script_path(crate::home::APPROVE).is_file() {
            servers.insert("tensile".into(), claude_approval_server(req));
            args.extend(["--permission-prompt-tool".into(), CLAUDE_APPROVE_TOOL.into()]);
        }
    }
    // Tensile's gateway asks the user itself, so Claude Code doesn't ask a second time.
    if let Some(url) = gateway_url(req) {
        servers.insert(gateway::NAME.into(), json!({"type": "http", "url": url, "headers": {"Authorization": format!("Bearer ${{{}}}", gateway::TOKEN_VAR)}}));
        allowed.push(format!("mcp__{}", gateway::NAME));
    }
    if !servers.is_empty() { args.extend(["--mcp-config".into(), json!({"mcpServers": servers}).to_string()]); }
    if !allowed.is_empty() && req.permission != PermissionMode::FullAuto { args.extend(["--allowedTools".into(), allowed.join(",")]); }
    args
}

/// The tool Claude Code asks when a tool call needs approval: `approve` on Tensile's MCP server (tensile_approve.py).
pub const CLAUDE_APPROVE_TOOL: &str = "mcp__tensile__approve";
/// How long the approval card waits for the user, in seconds (Claude Code waits for the MCP tool that long).
pub const CLAUDE_APPROVE_WAIT: u32 = 900;

/// This run's connector gateway, when it has one.
fn gateway_url(req: &RunRequest) -> Option<&String> { req.extra_env.get(gateway::URL_VAR) }

/// The approval server for `--mcp-config`: Tensile's python and script, with the chat and agent the card names.
pub fn claude_approval_server(req: &RunRequest) -> Value {
    let mut env = serde_json::Map::new();
    env.insert("TENSILE_HOME".into(), crate::paths::tensile_root().to_string_lossy().to_string().into());
    env.insert("TENSILE_PERMISSION_TIMEOUT".into(), CLAUDE_APPROVE_WAIT.to_string().into());
    for k in ["TENSILE_THREAD", "TENSILE_RUN_ID", "TENSILE_AGENT"] {
        if let Some(v) = req.extra_env.get(k) { env.insert(k.into(), v.clone().into()); }
    }
    let script = crate::home::script_path(crate::home::APPROVE).to_string_lossy().to_string();
    json!({"type": "stdio", "command": crate::home::python(), "args": [script], "env": env})
}

pub async fn claude_code(req: &RunRequest, rec: &RunRecorder) -> ExecResult<()> {
    let bin = binary(req, "claude")?;
    let args = claude_args(req);
    let st = Arc::new(Mutex::new(ClaudeState { record_quota: true, ..Default::default() }));
    let (s2, r2, ctx) = (st.clone(), rec.clone(), CliCtx::of(req));
    // MCP_TOOL_TIMEOUT (ms): Claude Code waits for the approval tool while the user reads the permission card.
    let mcp_wait = (gateway::WAIT * 1000).to_string();
    let env = [("CLAUDE_CODE_ENTRYPOINT", "sdk-cli"), ("MCP_TOOL_TIMEOUT", mcp_wait.as_str())];
    let on_event = move |line: &str| { let ev = parse(line)?; s2.lock().handle(&ev, &r2, &ctx); Some(ev) };
    let result = match &req.steer {
        Some(steer) => claude_live(&bin, &args, req, rec, steer, &env, on_event).await,
        None => stream(&bin, &args, req, rec, Some(req.prompt.clone()), &env, move |line| { on_event(line); }).await,
    };
    rec.close_open_tools("no result (interrupted or denied)");
    super::agent_loop::set_generation_from_calls(rec);
    if result.cancelled { return Err(ExecError::Cancelled); }
    let st = st.lock();
    if st.is_error { return Err(err(st.error_text.clone().unwrap_or_else(|| "Claude Code reported an error".into()))); }
    if !result.succeeded() && st.final_answer.is_none() { return Err(failure("Claude Code", &result)); }
    Ok(())
}

/// A user message for `--input-format stream-json`.
fn claude_message(text: &str, id: &str) -> String {
    format!("{}\n", json!({"type": "user", "uuid": id, "message": {"role": "user", "content": [{"type": "text", "text": text}]}}))
}

/// Runs the turn with Claude Code's input left open, so the user's notes reach it between tool calls. The input closes
/// (and Claude Code exits) at the first result with no note on its way; a note that lands just as the turn ends gets its
/// own short turn first.
async fn claude_live(bin: &str, args: &[String], req: &RunRequest, rec: &RunRecorder, steer: &super::steer::Steer, env: &[(&str, &str)],
                     mut on_event: impl FnMut(&str) -> Option<Value> + Send + 'static) -> ProcessResult {
    /// How long a note may stay unconfirmed after a result before it goes back to be sent as the next message.
    const LATE: std::time::Duration = std::time::Duration::from_secs(30);
    let (tx, rx) = tokio::sync::mpsc::unbounded_channel::<String>();
    let _ = tx.send(claude_message(&req.prompt, &uuid::Uuid::new_v4().to_string()));
    let (result_tx, mut result_rx) = tokio::sync::watch::channel(());
    let (s2, r2) = (steer.clone(), rec.clone());
    let process = stream_live(bin, args, req, rec, rx, env, move |line| {
        let Some(ev) = on_event(line) else { return };
        match j::s(&ev, "type") {
            Some("user") => { if let Some(id) = j::s(&ev, "uuid") { s2.ack(id, &r2); } }
            Some("result") => { let _ = result_tx.send(()); }
            _ => {}
        }
    }, None);
    let feed = async move {
        let mut late: Option<tokio::time::Instant> = None;
        loop {
            tokio::select! {
                n = steer.next() => { let _ = tx.send(claude_message(&n.text, &n.id)); }
                Ok(()) = result_rx.changed() => { if steer.in_flight() { late = Some(tokio::time::Instant::now() + LATE); } else { break; } }
                _ = async { match late { Some(t) => tokio::time::sleep_until(t).await, None => std::future::pending().await } } => { if steer.in_flight() { break; } late = None; }
            }
        }
        drop(tx);
        std::future::pending::<ProcessResult>().await
    };
    tokio::select! { r = process => r, r = feed => r }
}

impl ClaudeState {
    fn open_call(&mut self, rec: &RunRecorder, ctx: &CliCtx, sub: bool) -> i64 {
        if let Some(c) = self.call { if rec.open_call_ids().contains(&c) { return c; } }
        let label = format!("Claude API request{}", if sub { " (subagent)" } else { "" });
        let c = rec.api_start(&label, "POST", "claude-code → /v1/messages", ctx.model.as_deref());
        self.call = Some(c);
        c
    }

    pub fn handle(&mut self, ev: &Value, rec: &RunRecorder, ctx: &CliCtx) {
        match j::s(ev, "type").unwrap_or("") {
            "system" => {
                let sub = j::s(ev, "subtype").unwrap_or("");
                if sub == "init" {
                    rec.set_env("agent", &format!("Claude Code {}", j::s(ev, "claude_code_version").unwrap_or("")).trim().to_string());
                    rec.set_env_opt("model", j::s(ev, "model"));
                    rec.set_env_opt("permission mode", j::s(ev, "permissionMode"));
                    rec.set_env_opt("api key source", j::s(ev, "apiKeySource"));
                    rec.set_env_list("tools", &strs_of(ev, "tools", None));
                    rec.set_env_list("mcp servers", &strs_of(ev, "mcp_servers", Some("name")).into_iter().collect::<Vec<_>>());
                    rec.set_env_list("skills", &strs_of(ev, "skills", Some("name")));
                    rec.set_env_list("plugins", &strs_of(ev, "plugins", Some("name")));
                    rec.event("status", "Claude Code ready", Some(&format!("model {}", j::s(ev, "model").unwrap_or("?"))));
                } else if sub == "status" && j::s(ev, "status") == Some("requesting") {
                    if let Some(c) = self.call.take() { rec.api_end(c, None, None, None, None); }
                    self.open_call(rec, ctx, false);
                } else if sub == "status" && j::s(ev, "status") == Some("compacting") {
                    rec.event("status", "Compacting the conversation", None);
                } else if sub == "status" && j::s(ev, "compact_result") == Some("failed") {
                    self.is_error = true;
                    self.error_text = Some(j::s(ev, "compact_error").map(|e| format!("Compaction failed: {e}")).unwrap_or_else(|| "Compaction failed".into()));
                } else if sub == "compact_boundary" {
                    let m = j::obj(ev, "compact_metadata");
                    if let Some(p) = j::i(m, "pre_tokens") { rec.set_env(crate::compaction::BEFORE, &p.to_string()); }
                    if let Some(p) = j::i(m, "post_tokens") { rec.set_env(crate::compaction::AFTER, &p.to_string()); }
                    rec.event("status", "Conversation compacted", Some(&format!("{} → {} tokens", j::i(m, "pre_tokens").unwrap_or(0), j::i(m, "post_tokens").unwrap_or(0))));
                }
            }
            "stream_event" => {
                let e = j::obj(ev, "event");
                let is_sub = j::present(ev, "parent_tool_use_id");
                match j::s(e, "type").unwrap_or("") {
                    "message_start" => {
                        let c = self.open_call(rec, ctx, is_sub);
                        rec.api_first_byte(c);
                        let msg = j::obj(e, "message");
                        rec.api_set_model(c, j::s(msg, "model"));
                        if let Some(id) = j::s(msg, "id") { self.streamed.insert(id.to_string()); }
                        self.blocks.clear();
                    }
                    "content_block_start" => {
                        let ty = j::s(j::obj(e, "content_block"), "type").unwrap_or("").to_string();
                        if ty.contains("thinking") { if let Some(c) = self.call { rec.api_first_token(c); rec.mark_thinking(); } }
                        self.blocks.insert(j::i(e, "index").unwrap_or(0), ty);
                    }
                    "content_block_delta" => {
                        let d = j::obj(e, "delta");
                        match j::s(d, "type").unwrap_or("") {
                            "thinking_delta" => { if let Some(c) = self.call { rec.api_first_token(c); } rec.append_thinking(j::s(d, "thinking").unwrap_or("")); }
                            "text_delta" => { if let Some(c) = self.call { rec.api_first_token(c); } rec.append_text(j::s(d, "text").unwrap_or("")); }
                            "signature_delta" => rec.mark_thinking(),
                            _ => { if let Some(c) = self.call { rec.api_first_token(c); } }
                        }
                    }
                    "content_block_stop" => {
                        if self.blocks.get(&j::i(e, "index").unwrap_or(-1)).map(String::as_str) == Some("text") { rec.append_text("\n\n"); }
                    }
                    "message_delta" => {
                        if let Some(c) = self.call { rec.api_end(c, Some(200), None, j::s(j::obj(e, "delta"), "stop_reason"), None); }
                    }
                    "message_stop" => { if let Some(c) = self.call { rec.api_end(c, Some(200), None, None, None); } }
                    _ => {}
                }
            }
            "assistant" => {
                let msg = j::obj(ev, "message");
                let u = j::obj(msg, "usage");
                let usage = TokenUsage { input: j::i(u, "input_tokens").unwrap_or(0), output: j::i(u, "output_tokens").unwrap_or(0),
                    cache_read: j::i(u, "cache_read_input_tokens").unwrap_or(0), cache_write: j::i(u, "cache_creation_input_tokens").unwrap_or(0), ..Default::default() };
                if let Some(c) = self.call { rec.api_set_usage(c, usage); }
                let was_streamed = j::s(msg, "id").map(|id| self.streamed.contains(id)).unwrap_or(false);
                for block in j::arr(msg, "content") {
                    let ty = j::s(block, "type").unwrap_or("");
                    if ty == "tool_use" || ty == "server_tool_use" || ty == "mcp_tool_use" {
                        let name = j::s(block, "name").unwrap_or("tool");
                        let kind = if name.starts_with("mcp__") { "mcp" } else if name == "Skill" { "skill" } else if name == "Task" || name == "Agent" { "subagent" } else { "tool" };
                        let input = j::obj(block, "input");
                        let id = j::s(block, "id").map(String::from).unwrap_or_else(super::short_uuid);
                        rec.tool_start_json(&id, name, kind, if input.is_null() { &Value::Null } else { input });
                        let fp = j::s(input, "file_path").or_else(|| j::s(input, "path")).or_else(|| j::s(input, "notebook_path"));
                        if let Some(fp) = fp {
                            let rel = relative(fp, &ctx.workspace);
                            if !rel.starts_with('/') {
                                match name {
                                    "Write" => rec.file(&rel, FileChangeKind::Created),
                                    "Edit" | "MultiEdit" | "NotebookEdit" => rec.file(&rel, FileChangeKind::Modified),
                                    "Read" => rec.file(&rel, FileChangeKind::Read),
                                    _ => {}
                                }
                            }
                        }
                    } else if !was_streamed && ty == "text" {
                        rec.append_text(&format!("{}\n\n", j::s(block, "text").unwrap_or("")));
                    } else if !was_streamed && ty == "thinking" {
                        rec.append_thinking(j::s(block, "thinking").unwrap_or(""));
                    }
                }
            }
            "user" => {
                // Native /compact: the summary arrives as a plain-text user message that opens the continued session.
                if let Some(text) = j::s(j::obj(ev, "message"), "content") {
                    if text.starts_with("This session is being continued from a previous conversation") {
                        let body = text.split_once("Summary:").map(|x| x.1).unwrap_or(text);
                        self.compact_summary = Some(body.trim().to_string());
                    }
                }
                for block in j::arr(j::obj(ev, "message"), "content") {
                    if j::s(block, "type") != Some("tool_result") { continue; }
                    let out = match block.get("content") {
                        Some(Value::Array(a)) => a.iter().filter_map(|x| j::s(x, "text")).collect::<Vec<_>>().join("\n"),
                        other => render(other),
                    };
                    rec.tool_end(j::s(block, "tool_use_id").unwrap_or(""), &out, j::b(block, "is_error").unwrap_or(false));
                }
            }
            "rate_limit_event" => {
                if let Some(q) = crate::usage::claude_quota_from_event(ev) {
                    if self.record_quota { crate::usage::record_quota(&q); }
                    for w in &q.windows { rec.set_env(&format!("{} limit used", w.name.to_lowercase()), &format!("{}%", w.used_percent.round() as i64)); }
                }
            }
            "result" => {
                if let Some(c) = self.call { rec.api_end(c, None, None, None, None); }
                let u = j::obj(ev, "usage");
                match ev.get("modelUsage").and_then(|m| m.as_object()).filter(|m| !m.is_empty()) {
                    Some(mu) => {
                        let sum = |k: &str| mu.values().map(|v| j::i(v, k).unwrap_or(0)).sum::<i64>();
                        rec.set_usage(&UsagePatch { input: Some(sum("inputTokens")), output: Some(sum("outputTokens")), reasoning: Some(sum("thinkingTokens")),
                                                    cache_read: Some(sum("cacheReadInputTokens")), cache_write: Some(sum("cacheCreationInputTokens")) }, false);
                        let mut names: Vec<String> = mu.keys().cloned().collect();
                        names.sort();
                        rec.set_env_list("models used", &names);
                    }
                    None => rec.set_usage(&UsagePatch { input: Some(j::i(u, "input_tokens").unwrap_or(0)), output: Some(j::i(u, "output_tokens").unwrap_or(0)), reasoning: None,
                                                        cache_read: Some(j::i(u, "cache_read_input_tokens").unwrap_or(0)), cache_write: Some(j::i(u, "cache_creation_input_tokens").unwrap_or(0)) }, false),
                }
                if let Some(c) = j::f(ev, "total_cost_usd") { rec.set_cost(c, "Claude Code (list price)"); }
                // A note that arrived as the turn ended gets a second result: the answer is both.
                let said = j::s(ev, "result").map(String::from).filter(|r| !r.trim().is_empty()).or_else(|| self.compact_summary.clone());
                self.final_answer = match (self.final_answer.take(), said) { (Some(a), Some(b)) => Some(format!("{a}\n\n{b}")), (a, b) => b.or(a) };
                if let Some(f) = &self.final_answer { rec.set_final_answer(f); }
                if let Some(t) = j::i(ev, "num_turns") { rec.set_env("turns", &t.to_string()); }
                if let Some(t) = j::i(ev, "duration_api_ms") { rec.set_env("api time", &format!("{t} ms")); }
                rec.set_env_opt("session id", j::s(ev, "session_id"));
                let denials: Vec<String> = j::arr(ev, "permission_denials").iter().filter_map(|d| j::s(d, "tool_name").map(String::from)).collect();
                if !denials.is_empty() { rec.set_env_list("denied tools", &denials); rec.event("note", "Permission denied", Some(&denials.join(", "))); }
                rec.set_stop_reason(j::s(ev, "stop_reason").or_else(|| j::s(ev, "subtype")));
                if j::b(ev, "is_error") == Some(true) {
                    self.is_error = true;
                    self.error_text = j::s(ev, "result").or_else(|| j::s(ev, "subtype")).map(String::from);
                }
            }
            _ => {}
        }
    }
}

// MARK: - Codex CLI
// `codex exec --json` reports items (reasoning, commands, file changes, MCP calls) and turn usage, but not individual
// model requests; those are inferred from item boundaries and marked as such.

const CODEX_TOOL_ITEMS: [&str; 4] = ["command_execution", "mcp_tool_call", "file_change", "web_search"];

/// Folders under ~/.tensile the workspace-write sandbox may write besides the project. Not ~/.tensile itself:
/// permissions/, bin/ and tools/ hold the gate and its scripts, and a sandboxed agent must not approve itself. The gate
/// script still needs permissions/requests to ask the user.
pub fn codex_writable_roots() -> Vec<String> {
    crate::home::agent_writable().into_iter().chain(std::iter::once(crate::permissions::dir().join("requests")))
        .map(|p| p.to_string_lossy().to_string()).collect()
}

pub fn codex_args(req: &RunRequest) -> (Vec<String>, &'static str) {
    let sandbox = match req.permission { PermissionMode::ReadOnly => "read-only", PermissionMode::WorkspaceWrite => "workspace-write", PermissionMode::FullAuto => "danger-full-access" };
    let s = |v: &[&str]| v.iter().map(|x| x.to_string()).collect::<Vec<String>>();
    let mut args = if req.resume_session_id.is_some() {
        // `exec resume` has no -s/-C: the sandbox comes from config and the folder from the working directory.
        let mut a = s(&["exec", "resume", "--json", "--skip-git-repo-check"]);
        if req.permission == PermissionMode::FullAuto { a.push("--dangerously-bypass-approvals-and-sandbox".into()); }
        else { a.extend(["-c".into(), format!("sandbox_mode=\"{sandbox}\"")]); }
        a
    } else {
        let mut a = s(&["exec", "--json", "--skip-git-repo-check", "-s", sandbox, "-C"]);
        a.push(req.ws());
        a
    };
    args.extend(codex_config(req));
    if let Some(m) = model_opt(req) { args.extend(["-m".into(), m]); }
    if let Some(e) = &req.effort { args.extend(["-c".into(), format!("model_reasoning_effort=\"{e}\"")]); }
    for f in &req.image_files { args.extend(["-i".into(), f.clone()]); }
    if let Some(sid) = &req.resume_session_id { args.push(sid.clone()); }
    args.push("-".into());
    (args, sandbox)
}

/// Config overrides every way of running Codex needs: the sandbox's network and folders, and the connector gateway.
pub fn codex_config(req: &RunRequest) -> Vec<String> {
    let mut args: Vec<String> = vec![];
    // The workspace-write sandbox blocks the network by default, so `npm install` and friends fail.
    if req.permission == PermissionMode::WorkspaceWrite {
        args.extend(["-c".into(), "sandbox_workspace_write.network_access=true".into()]);
        // Memory and skills live in ~/.tensile: the agent may update them (self-learning), but not the gate.
        let roots = codex_writable_roots().iter().map(|r| format!("\"{r}\"")).collect::<Vec<_>>().join(", ");
        args.extend(["-c".into(), format!("sandbox_workspace_write.writable_roots=[{roots}]")]);
    }
    // Codex reads the token from its environment; Tensile's gateway asks the user, so Codex doesn't.
    if let Some(url) = gateway_url(req) {
        for (k, v) in [("url", format!("\"{url}\"")), ("bearer_token_env_var", format!("\"{}\"", gateway::TOKEN_VAR)), ("default_tools_approval_mode", "\"approve\"".into()), ("tool_timeout_sec", gateway::WAIT.to_string())] {
            args.extend(["-c".into(), format!("mcp_servers.{}.{k}={v}", gateway::NAME)]);
        }
    }
    args
}

#[derive(Default)]
pub struct CodexState {
    call: Option<i64>,
    running: BTreeSet<String>,
    pub last_message: String,
    pub error: Option<String>,
}

impl CodexState {
    fn open(&mut self, rec: &RunRecorder, ctx: &CliCtx) {
        // A file change can complete without having started: end the window that was open.
        self.close(rec);
        self.call = Some(rec.api_start_full("Model request (inferred)", "POST", "codex → Responses API", ctx.model.as_deref(), true));
    }
    /// Text started arriving (only the app server streams it).
    pub(crate) fn first_token(&self, rec: &RunRecorder) { if let Some(c) = self.call { rec.api_first_token(c); } }
    fn close(&mut self, rec: &RunRecorder) { if let Some(c) = self.call.take() { rec.api_end(c, None, None, None, None); } }

    pub fn handle(&mut self, ev: &Value, rec: &RunRecorder, ctx: &CliCtx) {
        match j::s(ev, "type").unwrap_or("") {
            "thread.started" => rec.set_env_opt("thread id", j::s(ev, "thread_id")),
            "turn.started" => self.open(rec, ctx),
            "item.started" => {
                let it = j::obj(ev, "item");
                if CODEX_TOOL_ITEMS.contains(&j::s(it, "type").unwrap_or("")) {
                    if let Some(c) = self.call { rec.api_first_token(c); self.close(rec); }
                    self.running.insert(j::s(it, "id").unwrap_or("").to_string());
                    codex_start_tool(it, rec);
                }
            }
            "item.completed" => {
                let it = j::obj(ev, "item");
                let ty = j::s(it, "type").unwrap_or("");
                // Text that arrived piece by piece is in the recorder already.
                let streamed = j::b(it, "streamed") == Some(true);
                if ty == "reasoning" {
                    self.first_token(rec);
                    rec.append_thinking(&format!("{}\n\n", if streamed { "" } else { j::s(it, "text").unwrap_or("").trim() }));
                } else if ty == "agent_message" {
                    self.first_token(rec);
                    self.last_message = j::s(it, "text").unwrap_or("").to_string();
                    rec.append_text(&format!("{}\n\n", if streamed { "" } else { &self.last_message }));
                } else if CODEX_TOOL_ITEMS.contains(&ty) {
                    codex_start_tool(it, rec);
                    codex_end_tool(it, rec, ctx);
                    self.running.remove(j::s(it, "id").unwrap_or(""));
                    if self.running.is_empty() { self.open(rec, ctx); }
                } else if ty == "todo_list" {
                    let items: Vec<String> = j::arr(it, "items").iter().filter_map(|x| j::s(x, "text").map(|t| format!("• {t}"))).collect();
                    rec.event("note", "Codex to-do list", Some(&items.join("\n")));
                } else if ty == "error" {
                    rec.event("error", "Codex warning", j::s(it, "message"));
                }
            }
            "turn.completed" => {
                self.close(rec);
                let u = j::obj(ev, "usage");
                let cached = j::i(u, "cached_input_tokens").unwrap_or(0);
                rec.set_usage(&UsagePatch { input: Some((j::i(u, "input_tokens").unwrap_or(0) - cached).max(0)), output: Some(j::i(u, "output_tokens").unwrap_or(0)),
                                            reasoning: Some(j::i(u, "reasoning_output_tokens").unwrap_or(0)), cache_read: Some(cached), cache_write: Some(0) }, false);
            }
            "turn.failed" => {
                self.close(rec);
                self.error = Some(j::s(j::obj(ev, "error"), "message").unwrap_or("turn failed").to_string());
            }
            "error" => rec.event("error", "Codex", j::s(ev, "message")),
            _ => {}
        }
    }

    /// The final error message (Codex wraps API errors as JSON text).
    pub fn error_message(&self) -> Option<String> {
        self.error.as_ref().map(|e| parse(e).and_then(|o| j::s(j::obj(&o, "error"), "message").map(String::from)).unwrap_or_else(|| e.clone()))
    }
}

fn codex_start_tool(it: &Value, rec: &RunRecorder) {
    let id = j::s(it, "id").map(String::from).unwrap_or_else(super::short_uuid);
    match j::s(it, "type").unwrap_or("") {
        "command_execution" => rec.tool_start_json(&id, "shell", "command", &json!({"command": j::s(it, "command").unwrap_or("")})),
        "mcp_tool_call" => rec.tool_start_json(&id, &format!("{}.{}", j::s(it, "server").unwrap_or("mcp"), j::s(it, "tool").unwrap_or("tool")), "mcp",
                                               it.get("arguments").unwrap_or(&Value::Null)),
        "file_change" => rec.tool_start_json(&id, "apply_patch", "file", &json!({"changes": it.get("changes").cloned().unwrap_or(json!([]))})),
        "web_search" => rec.tool_start_json(&id, "web_search", "server", &json!({"query": j::s(it, "query").unwrap_or("")})),
        _ => {}
    }
}

fn codex_end_tool(it: &Value, rec: &RunRecorder, ctx: &CliCtx) {
    let id = j::s(it, "id").unwrap_or("");
    let status = j::s(it, "status").unwrap_or("");
    match j::s(it, "type").unwrap_or("") {
        "command_execution" => {
            let code = j::i(it, "exit_code");
            rec.tool_end(id, j::s(it, "aggregated_output").unwrap_or(""), code.map(|c| c != 0).unwrap_or(false));
        }
        "file_change" => {
            for c in j::arr(it, "changes") {
                let path = relative(j::s(c, "path").unwrap_or(""), &ctx.workspace);
                let kind = match j::s(c, "kind").unwrap_or("update") { "add" => FileChangeKind::Created, "delete" => FileChangeKind::Deleted, _ => FileChangeKind::Modified };
                if !path.starts_with('/') { rec.file(&path, kind); }
            }
            rec.tool_end(id, status, status == "failed");
        }
        "mcp_tool_call" => {
            let error = it.get("error").filter(|e| !e.is_null());
            rec.tool_end(id, &render(it.get("result").filter(|r| !r.is_null()).or(error)), error.is_some());
        }
        _ => rec.tool_end(id, status, status == "failed"),
    }
}

static CODEX_MODEL_REFUSED: Lazy<Regex> = Lazy::new(|| Regex::new(r"(?i)the '([^']+)' model is not supported|model[^.]*(?:is not|isn't) (?:supported|available)").unwrap());

/// Codex runs with the model in ~/.codex/config.toml when Tensile asks for its default. When the account no longer
/// offers that model, the run fails at once; Tensile then retries with the first model Codex lists for the account
/// (and says so), instead of leaving every "default" request broken.
pub async fn codex(req: &RunRequest, rec: &RunRecorder) -> ExecResult<()> {
    let first = codex_once(req, rec).await;
    let Err(ExecError::Message(msg)) = &first else { return first };
    if req.agent.model != "default" || !CODEX_MODEL_REFUSED.is_match(msg) || !rec.snapshot().final_answer.as_deref().unwrap_or("").is_empty() { return first; }
    let refused = CODEX_MODEL_REFUSED.captures(msg).and_then(|c| c.get(1)).map(|m| m.as_str().to_string());
    let Some((fallback, name)) = crate::discovery::codex_models().into_iter().find(|(slug, _)| Some(slug) != refused.as_ref()) else { return first };
    let note = format!("Codex's default model{} isn't available on this account; using {name} instead. \
        Change `model` in ~/.codex/config.toml, or pick a model in Tensile, to choose another.", refused.map(|r| format!(" ({r})")).unwrap_or_default());
    rec.event("status", "Model fallback", Some(&note));
    rec.set_env("model fallback", &fallback);
    let mut retry = req.clone();
    retry.agent.model = fallback;
    codex_once(&retry, rec).await
}

async fn codex_once(req: &RunRequest, rec: &RunRecorder) -> ExecResult<()> {
    let bin = binary(req, "codex")?;
    let (args, sandbox) = codex_args(req);
    rec.set_env("agent", "Codex CLI");
    rec.set_env("sandbox", sandbox);
    let st = Arc::new(Mutex::new(CodexState::default()));
    // Chats go through the app server, which takes the user's notes mid-turn; `codex exec` does the rest.
    let live = match &req.steer { Some(steer) => super::codex_live::run(&bin, req, rec, steer, st.clone()).await, None => None };
    let result = match live {
        Some(r) => r,
        None => {
            let (s2, r2, ctx) = (st.clone(), rec.clone(), CliCtx::of(req));
            let stdin = if req.resume_session_id.is_none() { req.combined_prompt() } else { req.prompt.clone() };
            stream(&bin, &args, req, rec, Some(stdin), &[], move |line| {
                if let Some(ev) = parse(line) { s2.lock().handle(&ev, &r2, &ctx); }
            }).await
        }
    };
    let mut st = st.lock();
    st.close(rec);
    rec.close_open_tools("no result");
    if !st.last_message.is_empty() { rec.set_final_answer(&st.last_message); }
    // Codex streams no tokens: generation time ≈ the inferred request windows.
    let ms: f64 = rec.snapshot().api_calls.iter().map(|c| (c.t_end.unwrap_or(c.t_start) - c.t_start) * 1000.0).sum();
    rec.set_generation_ms(ms);
    if result.cancelled { return Err(ExecError::Cancelled); }
    if let Some(e) = st.error_message() { return Err(err(e)); }
    if !result.succeeded() && st.last_message.is_empty() { return Err(failure("Codex", &result)); }
    Ok(())
}

// MARK: - Antigravity CLI (agy)

#[derive(Default)]
struct AgyState {
    calls: BTreeMap<i64, i64>,
    tools: BTreeMap<i64, String>,
    final_text: String,
    last_response_step: Option<i64>,
    final_answer: Option<String>,
    error: Option<String>,
    /// Actions headless agy refused because it can't ask (e.g. "Bash"), from the result's denied_actions.
    denied: Vec<String>,
}

static THINK_STEP: Lazy<Regex> = Lazy::new(|| Regex::new("(?i)think|reason").unwrap());

impl AgyState {
    fn handle(&mut self, ev: &Value, rec: &RunRecorder, model: &str) {
        match j::s(ev, "event").unwrap_or("") {
            "init" => {
                let i = j::obj(ev, "init");
                rec.set_env("agent", "Antigravity CLI");
                rec.set_env_opt("model", j::s(i, "model"));
                rec.set_env_opt("permission mode", j::s(i, "permission_mode"));
                rec.set_env_list("tools", &strs_of(i, "tools", None));
            }
            "step_update" => {
                let s = j::obj(ev, "step_update");
                let key = j::i(s, "step_index").unwrap_or(0);
                let ty = j::s(s, "step_type").unwrap_or("");
                let thinking = THINK_STEP.is_match(ty);
                if ty == "agent_response" || thinking {
                    let call = *self.calls.entry(key).or_insert_with(|| rec.api_start(&format!("Model step {key}"), "POST", "agy → model", Some(model)));
                    if let Some(delta) = j::s(s, "text_delta").filter(|d| !d.is_empty()) {
                        rec.api_first_token(call);
                        if thinking { rec.append_thinking(delta); } else {
                            rec.append_text(delta);
                            if self.last_response_step != Some(key) { self.final_text.clear(); self.last_response_step = Some(key); }
                            self.final_text.push_str(delta);
                        }
                    }
                    if j::s(s, "state") == Some("DONE") {
                        let u = j::obj(s, "usage");
                        let usage = u.as_object().filter(|m| !m.is_empty()).map(|_| TokenUsage { input: j::i(u, "input_tokens").unwrap_or(0),
                            output: j::i(u, "output_tokens").unwrap_or(0) + j::i(u, "thinking_tokens").unwrap_or(0), cache_read: j::i(u, "cache_read_tokens").unwrap_or(0), ..Default::default() });
                        rec.api_end(call, Some(200), usage, None, None);
                    }
                } else if ty == "tool" {
                    let ti = j::obj(s, "tool_info");
                    let tool_id = self.tools.entry(key).or_insert_with(|| {
                        let id = format!("agy-{key}");
                        rec.tool_start_json(&id, j::s(ti, "name").or_else(|| j::s(s, "tool_name")).unwrap_or("tool"), "tool", ti.get("parameters").unwrap_or(&Value::Null));
                        id
                    }).clone();
                    if matches!(j::s(s, "state"), Some("DONE") | Some("ERROR")) {
                        let e = j::obj(ti, "error");
                        let has_err = e.as_object().map(|m| !m.is_empty()).unwrap_or(false) || j::s(s, "state") == Some("ERROR");
                        let out = match ti.get("output").filter(|o| !o.is_null()) { Some(o) => render(Some(o)), None => j::s(e, "message").unwrap_or("").to_string() };
                        rec.tool_end(&tool_id, &out, has_err);
                    }
                }
            }
            "result" => {
                let r = j::obj(ev, "result");
                for c in self.calls.values() { rec.api_end(*c, None, None, None, None); }
                let u = j::obj(r, "usage");
                let (inp, out) = (j::i(u, "input_tokens").unwrap_or(0), j::i(u, "output_tokens").unwrap_or(0));
                let (think, cache_read) = (j::i(u, "thinking_tokens").unwrap_or(0), j::i(u, "cache_read_tokens").unwrap_or(0));
                let separate = j::i(u, "total_tokens").map(|t| t >= inp + out + think + cache_read).unwrap_or(false) && cache_read > 0;
                rec.set_usage(&UsagePatch { input: Some(if separate { inp } else { (inp - cache_read).max(0) }), output: Some(out + think), reasoning: Some(think),
                                            cache_read: Some(cache_read), cache_write: Some(0) }, false);
                self.final_answer = Some(j::s(r, "response").map(String::from).unwrap_or_else(|| self.final_text.clone()));
                if let Some(t) = j::i(r, "num_turns") { rec.set_env("turns", &t.to_string()); }
                for d in j::arr(r, "denied_actions") {
                    if let Some(n) = j::s(d, "display_name").or_else(|| j::s(d, "action")) { if !self.denied.iter().any(|x| x == n) { self.denied.push(n.to_string()); } }
                }
                if let Some(status) = j::s(r, "status").filter(|s| *s != "SUCCESS") {
                    self.error = Some(j::s(j::obj(r, "error"), "message").or_else(|| j::s(r, "error")).map(String::from)
                        .unwrap_or_else(|| format!("Antigravity run ended with status {status}")));
                }
            }
            _ => {}
        }
    }
}

pub fn antigravity_args(req: &RunRequest) -> Vec<String> {
    let mut args: Vec<String> = vec!["-p".into(), req.combined_prompt(), "--output-format".into(), "stream-json".into()];
    if let Some(m) = model_opt(req) { args.extend(["--model".into(), m]); }
    if let Some(e) = &req.effort { args.extend(["--effort".into(), e.clone()]); }
    // Headless agy can't ask for permission, so anything its mode doesn't allow is silently denied and the model
    // stops with an empty reply. "accept-edits" denies every shell command (even `ls`); "auto" lets agy approve
    // routine commands itself, which matches what Tensile's "workspace" level allows other agents.
    match req.permission {
        PermissionMode::ReadOnly => args.extend(["--mode".into(), "plan".into()]),
        PermissionMode::WorkspaceWrite => args.extend(["--mode".into(), "auto".into()]),
        PermissionMode::FullAuto => args.push("--dangerously-skip-permissions".into()),
    }
    args
}

pub async fn antigravity(req: &RunRequest, rec: &RunRecorder) -> ExecResult<()> {
    let bin = binary(req, "agy")?;
    let args = antigravity_args(req);
    let st = Arc::new(Mutex::new(AgyState::default()));
    let (s2, r2, model) = (st.clone(), rec.clone(), req.agent.model.clone());
    let result = stream(&bin, &args, req, rec, None, &[], move |line| {
        if let Some(ev) = parse(line) { s2.lock().handle(&ev, &r2, &model); }
    }).await;
    rec.close_open_tools("no result");
    let st = st.lock();
    let answer = st.final_answer.clone().filter(|a| !a.trim().is_empty()).or_else(|| (!st.final_text.trim().is_empty()).then(|| st.final_text.clone()));
    if let Some(a) = &answer { rec.set_final_answer(a); }
    super::agent_loop::set_generation_from_calls(rec);
    if result.cancelled { return Err(ExecError::Cancelled); }
    if let Some(e) = &st.error { return Err(err(e.clone())); }
    if answer.is_none() {
        if !st.denied.is_empty() {
            return Err(err(format!("Antigravity stopped without answering: it wasn't allowed to use {} (headless mode can't ask). \
                Switch the permission level to Full auto, or allow it in ~/.gemini/antigravity-cli/settings.json.", st.denied.join(", "))));
        }
        if !result.succeeded() { return Err(failure("Antigravity CLI", &result)); }
        return Err(err("Antigravity finished without a reply.".to_string()));
    }
    Ok(())
}

// MARK: - OpenCode

#[derive(Default)]
struct OpenCodeState { call: Option<i64>, step_texts: Vec<String>, cur_text: String, cost: f64, have_cost: bool, error: Option<String>,
                       /// Permissions `opencode run` auto-rejected because it can't ask ("external_directory (/x/*)").
                       rejected: Vec<String> }

impl OpenCodeState {
    fn handle(&mut self, ev: &Value, rec: &RunRecorder, ctx: &CliCtx, model: &str) {
        let part = j::obj(ev, "part");
        match j::s(ev, "type").unwrap_or("") {
            "step_start" => { self.call = Some(rec.api_start("Model request (step)", "POST", "opencode → provider", Some(model))); self.cur_text.clear(); }
            "reasoning" => {
                if let Some(c) = self.call { rec.api_first_token(c); }
                if let Some(t) = j::s(part, "text") { rec.append_thinking(&format!("{t}\n\n")); }
            }
            "text" => {
                if let Some(c) = self.call { rec.api_first_token(c); }
                if let Some(t) = j::s(part, "text") { rec.append_text(&format!("{t}\n\n")); self.cur_text.push_str(t); }
            }
            "tool_use" => {
                let s = j::obj(part, "state");
                let id = j::s(part, "callID").or_else(|| j::s(part, "id")).map(String::from).unwrap_or_else(super::short_uuid);
                let name = j::s(part, "tool").unwrap_or("tool");
                rec.tool_start_json(&id, name, if name == "task" { "subagent" } else { "tool" }, s.get("input").unwrap_or(&Value::Null));
                let out = ["output", "error", "title"].iter().find_map(|k| s.get(*k).filter(|v| !v.is_null()));
                rec.tool_end(&id, &render(out), j::s(s, "status") == Some("error"));
                let input = j::obj(s, "input");
                if let Some(fp) = j::s(input, "filePath").or_else(|| j::s(input, "path")) {
                    let rel = relative(fp, &ctx.workspace);
                    if !rel.starts_with('/') {
                        match name { "write" => rec.file(&rel, FileChangeKind::Created), "edit" | "patch" => rec.file(&rel, FileChangeKind::Modified),
                                     "read" => rec.file(&rel, FileChangeKind::Read), _ => {} }
                    }
                }
            }
            "step_finish" => {
                let tk = j::obj(part, "tokens");
                let cache = j::obj(tk, "cache");
                let reasoning = j::i(tk, "reasoning").unwrap_or(0);
                rec.set_usage(&UsagePatch { input: Some(j::i(tk, "input").unwrap_or(0)), output: Some(j::i(tk, "output").unwrap_or(0) + reasoning), reasoning: Some(reasoning),
                                            cache_read: Some(j::i(cache, "read").unwrap_or(0)), cache_write: Some(j::i(cache, "write").unwrap_or(0)) }, true);
                if let Some(c) = j::f(part, "cost") { self.cost += c; self.have_cost = true; }
                if let Some(c) = self.call.take() { rec.api_end(c, Some(200), None, j::s(part, "reason"), None); }
                if !self.cur_text.is_empty() { self.step_texts.push(self.cur_text.clone()); }
            }
            "error" => {
                let e = j::obj(ev, "error");
                self.error = Some(j::s(j::obj(e, "data"), "message").or_else(|| j::s(e, "message")).or_else(|| j::s(e, "name")).unwrap_or("OpenCode error").to_string());
            }
            _ => {}
        }
    }
}

static OC_ERR: Lazy<Regex> = Lazy::new(|| Regex::new(r#"error\.error="((?:[^"\\]|\\.)*)""#).unwrap());
/// Provider errors no retry will fix: OpenCode keeps retrying them silently, so Tensile stops at once.
static OC_FATAL: Lazy<Regex> = Lazy::new(|| Regex::new(r"(?i)usage limit|quota|credit|billing|payment|insufficient|api key|authenticat|unauthori[sz]ed|forbidden|\b40[123]\b|model not found|not supported|no such model").unwrap());

/// The model error in one of OpenCode's log lines (`--print-logs`): only the main request's "stream error"; the small
/// background calls (titles) fail too but don't stop the answer.
pub fn opencode_log_error(line: &str) -> Option<String> {
    if !(line.contains("level=ERROR") && line.contains("message=\"stream error\"") && line.contains("small=false")) { return None; }
    let raw = OC_ERR.captures(line)?.get(1)?.as_str().replace("\\\"", "\"");
    let msg = raw.trim_start_matches("AI_RetryError: ").trim_start_matches("AI_APICallError: ");
    let msg = msg.strip_prefix("Failed after 3 attempts. Last error: ").unwrap_or(msg);
    Some(msg.trim().to_string())
}

pub fn opencode_args(req: &RunRequest) -> Vec<String> {
    let mut args: Vec<String> = vec!["run".into(), "--print-logs".into(), "--log-level".into(), "ERROR".into(), "--format".into(), "json".into(),
                                     "--dir".into(), req.ws()];
    if let Some(m) = model_opt(req) { args.extend(["-m".into(), m]); }
    if let Some(e) = &req.effort { args.extend(["--variant".into(), e.clone()]); }
    // Headless `opencode run` rejects anything that would ask. Read only uses its plan agent (no edits); full auto
    // approves everything not explicitly denied.
    match req.permission {
        PermissionMode::ReadOnly => args.extend(["--agent".into(), "plan".into()]),
        PermissionMode::WorkspaceWrite => {}
        PermissionMode::FullAuto => args.push("--auto".into()),
    }
    args.push(req.combined_prompt());
    args
}

/// OpenCode lists every skill in ~/.claude/skills and ~/.agents/skills in its system prompt (about 14k tokens on this
/// Mac, two thirds of a "Reply PONG" request). Tensile already gives the agent the skills it picked, so these are off;
/// project instructions (AGENTS.md, CLAUDE.md) still load.
pub const OPENCODE_ENV: [(&str, &str); 2] = [("OPENCODE_DISABLE_CLAUDE_CODE_SKILLS", "1"), ("OPENCODE_DISABLE_EXTERNAL_SKILLS", "1")];

/// OpenCode's config for this run: the connector gateway, on top of the user's own config files.
pub fn opencode_config(req: &RunRequest) -> Option<String> {
    let url = gateway_url(req)?;
    Some(json!({"mcp": {gateway::NAME: {"type": "remote", "url": url, "enabled": true, "oauth": false, "timeout": gateway::WAIT * 1000,
        "headers": {"Authorization": format!("Bearer {{env:{}}}", gateway::TOKEN_VAR)}}}}).to_string())
}

pub async fn opencode(req: &RunRequest, rec: &RunRecorder) -> ExecResult<()> {
    let bin = binary(req, "opencode")?;
    // --print-logs puts OpenCode's own errors on stderr. Without it a failing model (a used-up free tier, a bad key)
    // leaves the run silent until it times out, because `opencode run` retries and never prints the error.
    let args = opencode_args(req);
    rec.set_env("agent", "OpenCode");
    let st = Arc::new(Mutex::new(OpenCodeState::default()));
    let (stop_tx, stop_rx) = tokio::sync::watch::channel(false);
    let stop_tx = Arc::new(stop_tx);
    // Seconds of stdout progress, so a retryable error that OpenCode recovers from isn't cut short.
    let progress = Arc::new(std::sync::atomic::AtomicU64::new(0));
    let started = std::time::Instant::now();
    let (s2, r2, ctx, model, p2) = (st.clone(), rec.clone(), CliCtx::of(req), req.agent.model.clone(), progress.clone());
    let (s3, r3, t3, p3) = (st.clone(), rec.clone(), stop_tx.clone(), progress.clone());
    let config = opencode_config(req);
    let mut env = OPENCODE_ENV.to_vec();
    if let Some(c) = &config { env.push(("OPENCODE_CONFIG_CONTENT", c)); }
    let result = stream_ex(&bin, &args, req, rec, None, &env, move |line| {
        p2.store(started.elapsed().as_secs().max(1), std::sync::atomic::Ordering::Relaxed);
        if let Some(ev) = parse(line) { s2.lock().handle(&ev, &r2, &ctx, &model); }
    }, move |line| {
        if let Some(what) = line.strip_prefix("! permission requested: ") {
            let what = what.trim_end_matches("; auto-rejecting").trim().to_string();
            r3.event("error", "Permission auto-rejected", Some(&what));
            s3.lock().rejected.push(what);
            return;
        }
        let Some(msg) = opencode_log_error(line) else { return };
        r3.event("error", "Model error", Some(&msg));
        let fatal = OC_FATAL.is_match(&msg);
        s3.lock().error.get_or_insert(msg);
        if fatal { let _ = t3.send(true); return; }
        // Anything else: give OpenCode's own retries 30 s to produce output before giving up.
        let (t4, p4, s4, seen) = (t3.clone(), p3.clone(), s3.clone(), p3.load(std::sync::atomic::Ordering::Relaxed));
        tokio::spawn(async move {
            tokio::time::sleep(std::time::Duration::from_secs(30)).await;
            if p4.load(std::sync::atomic::Ordering::Relaxed) == seen { let _ = t4.send(true); } else { s4.lock().error = None; }
        });
    }, Some(stop_rx)).await;
    let st = st.lock();
    if let Some(c) = st.call { rec.api_end(c, None, None, None, None); }
    if st.have_cost { rec.set_cost(st.cost, "OpenCode"); }
    if let Some(t) = st.step_texts.last() { rec.set_final_answer(t); }
    super::agent_loop::set_generation_from_calls(rec);
    // A model error Tensile stopped the run for comes first: that "cancel" was ours, not the user's.
    if *stop_tx.borrow() { if let Some(e) = &st.error { return Err(err(format!("OpenCode's model failed: {e}"))); } }
    if result.cancelled { return Err(ExecError::Cancelled); }
    if let Some(e) = &st.error { if st.step_texts.is_empty() { return Err(err(e.clone())); } }
    if !result.succeeded() && st.step_texts.is_empty() { return Err(failure("OpenCode", &result)); }
    if st.step_texts.is_empty() {
        if !st.rejected.is_empty() {
            return Err(err(format!("OpenCode stopped without answering: it wasn't allowed {} (headless mode can't ask). \
                Switch the permission level to Full auto, or allow it in OpenCode's config.", st.rejected.join(", "))));
        }
        return Err(err("OpenCode finished without a reply.".to_string()));
    }
    Ok(())
}

// MARK: - Gemini CLI

#[derive(Default)]
struct GeminiState { call: Option<i64>, final_text: String, error: Option<String> }

/// Gemini CLI takes MCP servers from settings files only. Its "system defaults" file is the lowest layer, so one written
/// for this run adds the connector gateway and overrides nothing the user set. Deleted when the run ends.
struct GeminiDefaults(std::path::PathBuf);
impl Drop for GeminiDefaults { fn drop(&mut self) { let _ = std::fs::remove_file(&self.0); } }
fn gemini_defaults(req: &RunRequest) -> Option<GeminiDefaults> {
    let url = gateway_url(req)?;
    // An administrator's defaults file stays in charge.
    if std::path::Path::new("/Library/Application Support/GeminiCli/system-defaults.json").exists() { return None; }
    let _ = std::fs::create_dir_all(crate::paths::cache_dir());
    let f = GeminiDefaults(crate::paths::cache_dir().join(format!("gemini-{}.json", uuid::Uuid::new_v4().simple())));
    let config = json!({"mcpServers": {gateway::NAME: {"httpUrl": url, "headers": {"Authorization": format!("Bearer ${}", gateway::TOKEN_VAR)}, "trust": true, "timeout": gateway::WAIT * 1000}}});
    std::fs::write(&f.0, config.to_string()).ok()?;
    Some(f)
}

pub async fn gemini_cli(req: &RunRequest, rec: &RunRecorder) -> ExecResult<()> {
    let bin = binary(req, "gemini")?;
    let mut args: Vec<String> = vec!["-p".into(), req.combined_prompt(), "--output-format".into(), "stream-json".into()];
    if let Some(m) = model_opt(req) { args.extend(["-m".into(), m]); }
    match req.permission {
        PermissionMode::ReadOnly => {}
        PermissionMode::WorkspaceWrite => args.extend(["--approval-mode".into(), "auto_edit".into()]),
        PermissionMode::FullAuto => args.push("--yolo".into()),
    }
    let st = Arc::new(Mutex::new(GeminiState { call: Some(rec.api_start("Gemini CLI run", "POST", "gemini → API", Some(&req.agent.model))), ..Default::default() }));
    let (s2, r2) = (st.clone(), rec.clone());
    let defaults = gemini_defaults(req);
    let path = defaults.as_ref().map(|d| d.0.to_string_lossy().to_string());
    let env: Vec<(&str, &str)> = path.iter().map(|p| ("GEMINI_CLI_SYSTEM_DEFAULTS_PATH", p.as_str())).collect();
    let result = stream(&bin, &args, req, rec, None, &env, move |line| {
        let mut st = s2.lock();
        let rec = &r2;
        let Some(ev) = parse(line) else {
            if let Some(c) = st.call { rec.api_first_token(c); }
            rec.append_text(&format!("{}\n", strip_ansi(line)));
            return;
        };
        match j::s(&ev, "type").unwrap_or("") {
            "init" => { rec.set_env_opt("model", j::s(&ev, "model")); rec.set_env_opt("session id", j::s(&ev, "session_id")); }
            "message" => {
                if j::s(&ev, "role") == Some("user") { return; }
                let Some(c) = j::s(&ev, "content") else { return };
                if let Some(call) = st.call { rec.api_first_token(call); }
                rec.append_text(c);
                st.final_text.push_str(c);
            }
            "tool_use" => rec.tool_start_json(&j::s(&ev, "tool_id").map(String::from).unwrap_or_else(super::short_uuid), j::s(&ev, "tool_name").unwrap_or("tool"), "tool",
                                              ev.get("parameters").unwrap_or(&Value::Null)),
            "tool_result" => {
                let out = match ev.get("output").filter(|o| !o.is_null()) { Some(o) => render(Some(o)), None => j::s(j::obj(&ev, "error"), "message").unwrap_or("").to_string() };
                rec.tool_end(j::s(&ev, "tool_id").unwrap_or(""), &out, j::s(&ev, "status") == Some("error"));
            }
            "result" => {
                let s = j::obj(&ev, "stats");
                rec.set_usage(&UsagePatch { input: Some(j::i(s, "input_tokens").unwrap_or(0)), output: Some(j::i(s, "output_tokens").unwrap_or(0)), ..Default::default() }, false);
                if j::s(&ev, "status") == Some("error") { st.error = Some(j::s(j::obj(&ev, "error"), "message").unwrap_or("Gemini CLI error").to_string()); }
            }
            "error" => st.error = j::s(&ev, "message").map(String::from),
            _ => {}
        }
    }).await;
    let st = st.lock();
    if let Some(c) = st.call { rec.api_end(c, Some(if result.exit_code == 0 { 200 } else { 500 }), None, None, None); }
    rec.close_open_tools("no result");
    if !st.final_text.is_empty() { rec.set_final_answer(&st.final_text); }
    if result.cancelled { return Err(ExecError::Cancelled); }
    if let Some(e) = &st.error { return Err(err(e.clone())); }
    if !result.succeeded() && st.final_text.is_empty() && rec.snapshot().text.is_empty() { return Err(failure("Gemini CLI", &result)); }
    Ok(())
}

// MARK: - Any CLI by command template

pub async fn custom(req: &RunRequest, rec: &RunRecorder) -> ExecResult<()> {
    let Some(tpl) = req.agent.command_template.clone().filter(|t| !t.trim().is_empty()) else {
        return Err(err("This custom CLI has no command template."));
    };
    // The prompt travels in an environment variable, so the shell never interprets it.
    let cmd = tpl.replace("{prompt}", "\"$TENSILE_PROMPT\"").replace("{model}", "\"$TENSILE_MODEL\"");
    let call = rec.api_start(&format!("{} run", req.agent.family), "EXEC", &tpl, Some(&req.agent.model));
    let prompt = req.combined_prompt();
    let stdin = if tpl.contains("{prompt}") { None } else { Some(prompt.clone()) };
    let r2 = rec.clone();
    let result = stream("/bin/sh", &["-c".into(), cmd], req, rec, stdin, &[("TENSILE_PROMPT", &prompt), ("TENSILE_MODEL", &req.agent.model)], move |line| {
        r2.api_first_token(call);
        r2.mixed_delta(&format!("{}\n", strip_ansi(line)));
    }).await;
    rec.set_command(&tpl);
    rec.flush_mixed();
    rec.api_end(call, Some(if result.exit_code == 0 { 200 } else { 500 }), None, None, None);
    if result.cancelled { return Err(ExecError::Cancelled); }
    if !result.succeeded() && rec.snapshot().text.trim().is_empty() { return Err(failure(&req.agent.family, &result)); }
    Ok(())
}

// MARK: - AirLLM (layer-by-layer inference)
// A bundled Python runner loads one transformer layer at a time from disk, so models far larger than RAM run (slowly).
// It prints JSON lines: status, token, usage, done, error.

pub fn airllm_venv() -> std::path::PathBuf { crate::paths::app_support().join("Runtimes/airllm-venv") }
pub fn airllm_python() -> String { airllm_venv().join("bin/python").to_string_lossy().to_string() }

pub async fn airllm(req: &RunRequest, rec: &RunRecorder) -> ExecResult<()> {
    let python = airllm_python();
    if !crate::paths::is_executable(&python) { return Err(err("AirLLM is not installed. Install it from Runtimes.")); }
    let Some(script) = crate::paths::resource("Scripts/airllm_runner.py") else { return Err(err("airllm_runner.py is missing from the app resources.")) };
    let payload = json!({"model": req.agent.model_path.clone().unwrap_or_else(|| req.agent.model.clone()), "prompt": req.prompt,
                         "system": req.system.clone().unwrap_or_default(), "max_new_tokens": req.max_tokens.unwrap_or(1024)});
    let call = rec.api_start("AirLLM generate (layer streaming)", "LOCAL", "airllm", Some(&req.agent.model));
    let error: Arc<Mutex<Option<String>>> = Arc::new(Mutex::new(None));
    let (e2, r2) = (error.clone(), rec.clone());
    let result = stream(&python, &[script.to_string_lossy().to_string()], req, rec, Some(payload.to_string()), &[("PYTHONUNBUFFERED", "1")], move |line| {
        let Some(ev) = parse(line) else { return };
        match j::s(&ev, "type").unwrap_or("") {
            "status" => r2.event("status", j::s(&ev, "message").unwrap_or("status"), None),
            "token" => { r2.api_first_token(call); r2.mixed_delta(j::s(&ev, "text").unwrap_or("")); }
            "usage" => r2.set_usage(&UsagePatch { input: j::i(&ev, "input"), output: j::i(&ev, "output"), ..Default::default() }, false),
            "error" => *e2.lock() = j::s(&ev, "message").map(String::from),
            _ => {}
        }
    }).await;
    rec.flush_mixed();
    rec.api_end(call, Some(if result.exit_code == 0 { 200 } else { 500 }), None, None, None);
    rec.set_cost(0.0, "local");
    if result.cancelled { return Err(ExecError::Cancelled); }
    if let Some(e) = error.lock().clone() { return Err(err(format!("AirLLM: {e}"))); }
    if !result.succeeded() { return Err(failure("AirLLM", &result)); }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::model::*;
    use std::path::PathBuf;

    fn recorder(agent: AgentDescriptor, ws: &str) -> RunRecorder {
        RunRecorder::new(Run::new(RunKind::Task, "t", "p", "p", None, agent, ws, None, None, PermissionMode::WorkspaceWrite))
    }
    fn claude_agent() -> AgentDescriptor {
        AgentDescriptor::new("claude-code:default", "Claude Code", "Claude Code", AgentKind::CliAgent, Backend::ClaudeCode, "default", "claude-code")
    }

    /// A real Claude Code transcript (rawLines of a Swift run file) gives the same run as the Swift app recorded.
    #[test]
    fn claude_stream_json_matches_the_swift_run() {
        let dir = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("src/exec/testdata");
        let lines = std::fs::read_to_string(dir.join("claude_stream.jsonl")).unwrap();
        let expected: Value = serde_json::from_str(&std::fs::read_to_string(dir.join("claude_expected.json")).unwrap()).unwrap();
        let ws = expected["workspacePath"].as_str().unwrap();
        let rec = recorder(claude_agent(), ws);
        let ctx = CliCtx { workspace: ws.into(), model: None };
        let mut st = ClaudeState::default();
        for l in lines.lines() { if let Some(ev) = parse(l) { st.handle(&ev, &rec, &ctx); } }
        let run = rec.snapshot();
        assert_eq!(run.final_answer.as_deref(), expected["finalAnswer"].as_str());
        assert_eq!(run.text, expected["text"].as_str().unwrap());
        let u = &expected["usage"];
        assert_eq!((run.usage.input, run.usage.output, run.usage.reasoning, run.usage.cache_read, run.usage.cache_write),
                   (u["input"].as_i64().unwrap(), u["output"].as_i64().unwrap(), u["reasoning"].as_i64().unwrap(), u["cacheRead"].as_i64().unwrap(), u["cacheWrite"].as_i64().unwrap()));
        assert!((run.cost_usd.unwrap() - expected["costUSD"].as_f64().unwrap()).abs() < 1e-9);
        assert_eq!(run.stop_reason.as_deref(), expected["stopReason"].as_str());
        let tools: Vec<(String, bool)> = run.tool_calls.iter().map(|c| (c.name.clone(), c.is_error)).collect();
        let want: Vec<(String, bool)> = expected["tools"].as_array().unwrap().iter().map(|t| (t[0].as_str().unwrap().into(), t[1].as_bool().unwrap())).collect();
        assert_eq!(tools, want);
        assert_eq!(run.environment.get("session id").map(String::as_str), expected["session"].as_str());
        assert_eq!(run.resumable_session().as_deref(), expected["session"].as_str());
        assert!(run.environment.get("agent").unwrap().starts_with("Claude Code"));
        assert!(!run.api_calls.is_empty() && run.api_calls.iter().all(|c| c.t_end.is_some()));
        assert!(!st.is_error);
    }

    #[test]
    fn claude_error_result_and_rate_limit() {
        let rec = recorder(claude_agent(), "/w");
        let ctx = CliCtx { workspace: "/w".into(), model: Some("claude-sonnet-5-5".into()) };
        let mut st = ClaudeState::default();
        for l in [
            r#"{"type":"rate_limit_event","rate_limit_info":{"status":"allowed","unifiedWindows":{"five_hour":{"utilization":0.42,"resetsAt":1790000000}}}}"#,
            r#"{"type":"assistant","message":{"id":"m1","content":[{"type":"text","text":"Hi"},{"type":"tool_use","id":"t1","name":"Write","input":{"file_path":"/w/src/a.ts","content":"x"}}],"usage":{"input_tokens":3}}}"#,
            r#"{"type":"user","message":{"content":[{"type":"tool_result","tool_use_id":"t1","content":[{"type":"text","text":"ok"}],"is_error":false}]}}"#,
            r#"{"type":"result","subtype":"error_during_execution","is_error":true,"result":"API Error: overloaded","usage":{"input_tokens":5,"output_tokens":7},"permission_denials":[{"tool_name":"Bash"}]}"#,
        ] { st.handle(&parse(l).unwrap(), &rec, &ctx); }
        let run = rec.snapshot();
        assert_eq!(run.environment.get("5-hour limit used").map(String::as_str), Some("42%"));
        assert_eq!(run.text, "Hi\n\n");
        assert_eq!(run.files[0].path, "src/a.ts");
        assert_eq!(run.files[0].kind, FileChangeKind::Created);
        assert_eq!(run.tool_calls[0].output.as_deref(), Some("ok"));
        assert_eq!((run.usage.input, run.usage.output), (5, 7));
        assert_eq!(run.environment.get("denied tools").map(String::as_str), Some("Bash"));
        assert!(st.is_error);
        assert_eq!(st.error_text.as_deref(), Some("API Error: overloaded"));
    }

    /// `/compact` in a resumed session, recorded from Claude Code 2.1: the summary, the token counts and no error.
    #[test]
    fn claude_native_compaction() {
        let rec = recorder(claude_agent(), "/w");
        let ctx = CliCtx { workspace: "/w".into(), model: None };
        let mut st = ClaudeState::default();
        for l in include_str!("testdata/claude_compact.jsonl").lines().filter(|l| !l.trim().is_empty()) { st.handle(&parse(l).unwrap(), &rec, &ctx); }
        let run = rec.snapshot();
        assert!(!st.is_error);
        let summary = run.final_answer.clone().unwrap_or_default();
        assert!(summary.starts_with("1. Primary Request and Intent:"), "{summary}");
        assert!(summary.contains("BLUEFIN"));
        assert_eq!(run.environment.get(crate::compaction::BEFORE).map(String::as_str), Some("25471"));
        assert_eq!(run.environment.get(crate::compaction::AFTER).map(String::as_str), Some("9681"));
        assert!(run.events.iter().any(|e| e.title == "Compacting the conversation"));
        assert!(run.environment.get("session id").is_some());
    }

    #[test]
    fn antigravity_denied_commands_are_reported() {
        // A real headless run under --mode accept-edits: every shell command was auto-denied and the reply was empty.
        let rec = recorder(claude_agent(), "/w");
        let mut st = AgyState::default();
        for l in include_str!("testdata/agy_denied.jsonl").lines().filter(|l| !l.trim().is_empty()) { st.handle(&parse(l).unwrap(), &rec, "gemini-4-hydrogen-medium"); }
        assert_eq!(st.denied, vec!["Bash".to_string()]);
        assert_eq!(st.final_answer.as_deref(), Some(""));
        let run = rec.snapshot();
        let ls = run.tool_calls.iter().find(|t| t.input.contains("ls -la")).expect("the denied ls call is recorded");
        assert!(ls.is_error, "an ERROR tool step is a failed tool call");
        assert!(ls.output.as_deref().unwrap_or("").contains("permission check failed"), "{:?}", ls.output);
    }

    #[test]
    fn opencode_model_errors_come_from_its_log() {
        // Real `opencode run --print-logs` lines when the free tier was used up (the run itself printed nothing).
        let main = r#"timestamp=2026-12-07T11:51:06.153Z level=ERROR run=a8515f55 message="stream error" providerID=opencode modelID=big-pickle session.id=ses_x small=false agent=build mode=primary error.error="AI_APICallError: Free usage limit reached. Free models work in OpenCode (https://opencode.ai); subscribe to OpenCode Go to keep going: https://opencode.ai/go""#;
        let title = main.replace("small=false", "small=true");
        let msg = opencode_log_error(main).unwrap();
        assert!(msg.starts_with("Free usage limit reached."), "{msg}");
        assert!(OC_FATAL.is_match(&msg));
        assert_eq!(opencode_log_error(&title), None, "title requests don't stop the answer");
        let retry = r#"level=ERROR message="stream error" small=false error.error="AI_RetryError: Failed after 3 attempts. Last error: Authentication Fails, Your api key: ****61b8 is invalid""#;
        assert_eq!(opencode_log_error(retry).as_deref(), Some("Authentication Fails, Your api key: ****61b8 is invalid"));
        assert!(OC_FATAL.is_match("Authentication Fails"));
        assert!(!OC_FATAL.is_match("Overloaded, try again"));
        assert_eq!(opencode_log_error(r#"level=WARN message="duplicate skill name""#), None);
    }

    #[test]
    fn opencode_runs_in_the_workspace_with_the_right_permissions() {
        let args = |p| { let mut r = req(p); r.agent.model = "default".into(); opencode_args(&r) };
        let a = args(PermissionMode::WorkspaceWrite);
        assert_eq!(&a[..8], ["run", "--print-logs", "--log-level", "ERROR", "--format", "json", "--dir", "/tmp/ws"]);
        assert!(!a.contains(&"--auto".to_string()) && !a.contains(&"--agent".to_string()));
        assert!(args(PermissionMode::ReadOnly).windows(2).any(|w| w == ["--agent", "plan"]));
        assert!(args(PermissionMode::FullAuto).contains(&"--auto".to_string()));
    }

    #[test]
    fn codex_refused_default_model_is_recognised() {
        let m = "The 'gpt-6.1-sol' model is not supported when using Codex with a ChatGPT account.";
        assert_eq!(CODEX_MODEL_REFUSED.captures(m).and_then(|c| c.get(1)).map(|x| x.as_str()), Some("gpt-6.1-sol"));
        assert!(!CODEX_MODEL_REFUSED.is_match("You've hit your usage limit."));
    }

    #[test]
    fn antigravity_workspace_level_can_run_commands() {
        let tail = |p| { let mut r = req(p); r.agent.model = "default".into(); let a = antigravity_args(&r); a[a.iter().position(|x| x == "stream-json").unwrap() + 1..].to_vec() };
        assert_eq!(tail(PermissionMode::ReadOnly), ["--mode", "plan"]);
        let mut r = req(PermissionMode::ReadOnly); r.effort = Some("low".into());
        assert!(antigravity_args(&r).windows(2).any(|w| w == ["--effort", "low"]));
        assert_eq!(tail(PermissionMode::WorkspaceWrite), ["--mode", "auto"], "accept-edits denies every shell command headlessly");
        assert_eq!(tail(PermissionMode::FullAuto), ["--dangerously-skip-permissions"]);
    }

    fn req(permission: PermissionMode) -> RunRequest {
        RunRequest::new(claude_agent(), "hi".into(), Some("sys".into()), PathBuf::from("/tmp/ws"), permission)
    }

    /// Every CLI gets the gateway's address and the name of the token's variable, never the token.
    #[test]
    fn connector_gateway_reaches_each_cli_without_its_token() {
        for mode in [PermissionMode::ReadOnly, PermissionMode::WorkspaceWrite, PermissionMode::FullAuto] {
            let mut r = req(mode);
            assert!(!claude_args(&r).join(" ").contains("mcp__connectors") && !codex_args(&r).0.join(" ").contains("mcp_servers") && opencode_config(&r).is_none());
            r.extra_env = [(gateway::URL_VAR.to_string(), "http://127.0.0.1:5/mcp".to_string()), (gateway::TOKEN_VAR.to_string(), "the-token".to_string())].into();
            let claude = claude_args(&r);
            let cfg: Value = serde_json::from_str(&claude[claude.iter().position(|a| a == "--mcp-config").unwrap() + 1]).unwrap();
            assert_eq!(cfg["mcpServers"]["connectors"]["headers"]["Authorization"], "Bearer ${TENSILE_MCP_TOKEN}");
            assert_eq!(claude.iter().filter(|a| *a == "--mcp-config").count(), 1);
            assert_eq!(claude.iter().any(|a| a.contains("mcp__connectors")), mode != PermissionMode::FullAuto);
            let codex = codex_args(&r).0;
            assert!(codex.contains(&"mcp_servers.connectors.bearer_token_env_var=\"TENSILE_MCP_TOKEN\"".to_string()));
            let oc = opencode_config(&r).unwrap();
            let g = gemini_defaults(&r).unwrap();
            let gem = std::fs::read_to_string(&g.0).unwrap();
            for all in [claude.join(" "), codex.join(" "), oc, gem] { assert!(all.contains("http://127.0.0.1:5/mcp") && !all.contains("the-token"), "{all}"); }
            let file = g.0.clone();
            drop(g);
            assert!(!file.exists());
        }
    }

    #[test]
    fn claude_permission_flags_and_resume() {
        let mut r = req(PermissionMode::WorkspaceWrite);
        r.resume_session_id = Some("sess-1".into());
        r.allowed_tools = vec!["Bash(foo:*)".into(), "Read".into()];
        let a = claude_args(&r);
        let at = |k: &str| a[a.iter().position(|x| x == k).unwrap() + 1].clone();
        assert_eq!(at("--resume"), "sess-1");
        assert_eq!(at("--permission-mode"), "acceptEdits");
        assert_eq!(at("--append-system-prompt"), "sys");
        let allowed = at("--allowedTools");
        assert!(allowed.starts_with("Read,Write,") && allowed.contains("Bash(npm:*)") && allowed.ends_with("Bash(foo:*)"));
        assert_eq!(allowed.matches("Read,").count(), 1, "no duplicates");
        assert!(!a.contains(&"--model".to_string()));
        let ro = claude_args(&req(PermissionMode::ReadOnly));
        assert!(ro.windows(2).any(|w| w[0] == "--disallowedTools" && w[1] == "Write,Edit,MultiEdit,NotebookEdit"));
        assert!(!ro.contains(&"--allowedTools".to_string()));
        let fa = claude_args(&req(PermissionMode::FullAuto));
        assert!(fa.contains(&"--dangerously-skip-permissions".to_string()) && !fa.contains(&"--allowedTools".to_string()));
        // Edit workspace: anything Claude Code would have to ask about goes to Tensile's permission card.
        crate::paths::testenv::home();
        let approve = crate::home::script_path(crate::home::APPROVE);
        if !approve.is_file() { std::fs::copy(crate::paths::resource("Scripts/tensile_approve.py").unwrap(), &approve).unwrap(); }
        let mut w = req(PermissionMode::WorkspaceWrite);
        w.extra_env.insert("TENSILE_THREAD".into(), "chat-1".into());
        w.extra_env.insert("TENSILE_AGENT".into(), "Claude Opus 5.6".into());
        w.extra_env.insert("TENSILE_RUN_TOKEN".into(), "never-in-args".into());
        let wa = claude_args(&w);
        let at = |k: &str| wa[wa.iter().position(|x| x == k).unwrap() + 1].clone();
        assert_eq!(at("--permission-prompt-tool"), "mcp__tensile__approve");
        let cfg: Value = serde_json::from_str(&at("--mcp-config")).unwrap();
        let srv = &cfg["mcpServers"]["tensile"];
        assert!(srv["args"][0].as_str().unwrap().ends_with("/bin/tensile_approve.py"));
        assert_eq!(srv["env"]["TENSILE_THREAD"], "chat-1");
        assert_eq!(srv["env"]["TENSILE_AGENT"], "Claude Opus 5.6");
        assert!(!wa.join(" ").contains("never-in-args"), "the run token never goes on the command line");
        assert!(at("--allowedTools").contains(",Skill,"));
        for other in [&ro, &fa] { assert!(!other.contains(&"--permission-prompt-tool".to_string())); }
    }

    #[test]
    fn effort_reaches_each_cli() {
        let mut r = req(PermissionMode::ReadOnly);
        let all = |r: &RunRequest| [claude_args(r), codex_args(r).0, opencode_args(r), super::super::grok::grok_args(r)];
        for a in all(&r) { assert!(!a.join(" ").contains("effort") && !a.contains(&"--variant".to_string())); }
        r.effort = Some("high".into());
        let [claude, codex, opencode, grok] = all(&r);
        let has = |a: &[String], k: &str, v: &str| a.windows(2).any(|w| w == [k, v]);
        assert!(has(&claude, "--effort", "high") && has(&codex, "-c", "model_reasoning_effort=\"high\"") && has(&opencode, "--variant", "high") && has(&grok, "--reasoning-effort", "high"));
        assert_eq!(codex.last().unwrap(), "-");
        assert!(opencode.last().unwrap().contains("hi"), "the prompt stays last");
    }

    #[test]
    fn codex_args_sandbox_and_writable_roots() {
        crate::paths::testenv::home();
        let (a, sandbox) = codex_args(&req(PermissionMode::WorkspaceWrite));
        assert_eq!(sandbox, "workspace-write");
        assert_eq!(&a[..7], ["exec", "--json", "--skip-git-repo-check", "-s", "workspace-write", "-C", "/tmp/ws"]);
        let roots = a.iter().find(|x| x.starts_with("sandbox_workspace_write.writable_roots=")).unwrap();
        let root = crate::paths::tensile_root().to_string_lossy().to_string();
        assert!(roots.contains(&format!("\"{root}/skills\"")) && roots.contains(&format!("\"{root}/memories\"")));
        assert!(roots.contains(&format!("\"{root}/permissions/requests\"")));
        for p in ["bin", "tools"] { assert!(!roots.contains(&format!("\"{root}/{p}")), "{p}"); }
        assert!(!roots.contains(&format!("\"{root}/permissions\"")) && !roots.contains(&format!("\"{root}\"")));
        assert!(a.contains(&"sandbox_workspace_write.network_access=true".to_string()));
        assert_eq!(a.last().unwrap(), "-");
        let mut r = req(PermissionMode::ReadOnly);
        r.resume_session_id = Some("thr-9".into());
        let (a, _) = codex_args(&r);
        assert_eq!(&a[..4], ["exec", "resume", "--json", "--skip-git-repo-check"]);
        assert!(a.contains(&"sandbox_mode=\"read-only\"".to_string()) && !a.contains(&"-C".to_string()));
        assert_eq!(&a[a.len() - 2..], ["thr-9", "-"]);
    }

    #[test]
    fn codex_json_parsing() {
        let agent = AgentDescriptor::new("codex:default", "Codex", "Codex CLI", AgentKind::CliAgent, Backend::Codex, "default", "codex");
        let rec = recorder(agent, "/w");
        let ctx = CliCtx { workspace: "/w".into(), model: None };
        let mut st = CodexState::default();
        let lines = [
            r#"{"type":"thread.started","thread_id":"0199a-thread"}"#,
            r#"{"type":"turn.started"}"#,
            r#"{"type":"item.completed","item":{"id":"item_0","type":"reasoning","text":"**Planning** the change\n"}}"#,
            r#"{"type":"item.started","item":{"id":"item_1","type":"command_execution","command":"bash -lc ls","aggregated_output":"","exit_code":null,"status":"in_progress"}}"#,
            r#"{"type":"item.completed","item":{"id":"item_1","type":"command_execution","command":"bash -lc ls","aggregated_output":"README.md\n","exit_code":0,"status":"completed"}}"#,
            r#"{"type":"item.completed","item":{"id":"item_2","type":"file_change","changes":[{"path":"/w/index.html","kind":"add"},{"path":"/w/README.md","kind":"update"}],"status":"completed"}}"#,
            r#"{"type":"item.started","item":{"id":"item_3","type":"command_execution","command":"npm test","exit_code":null,"status":"in_progress"}}"#,
            r#"{"type":"item.completed","item":{"id":"item_3","type":"command_execution","command":"npm test","aggregated_output":"fail","exit_code":1,"status":"failed"}}"#,
            r#"{"type":"item.completed","item":{"id":"item_4","type":"todo_list","items":[{"text":"write page","completed":true}]}}"#,
            r#"{"type":"item.completed","item":{"id":"item_5","type":"agent_message","text":"Created index.html."}}"#,
            r#"{"type":"turn.completed","usage":{"input_tokens":24763,"cached_input_tokens":24448,"output_tokens":122,"reasoning_output_tokens":64}}"#,
        ];
        for l in lines { st.handle(&parse(l).unwrap(), &rec, &ctx); }
        let run = rec.snapshot();
        assert_eq!(run.resumable_session().as_deref(), Some("0199a-thread"));
        assert_eq!(run.thinking, "**Planning** the change\n\n");
        assert_eq!(run.text, "Created index.html.\n\n");
        assert_eq!(st.last_message, "Created index.html.");
        let tools: Vec<(&str, bool)> = run.tool_calls.iter().map(|c| (c.name.as_str(), c.is_error)).collect();
        assert_eq!(tools, vec![("shell", false), ("apply_patch", false), ("shell", true)]);
        assert_eq!(run.tool_calls[0].output.as_deref(), Some("README.md\n"));
        let files: Vec<(&str, FileChangeKind)> = run.files.iter().map(|f| (f.path.as_str(), f.kind)).collect();
        assert_eq!(files, vec![("index.html", FileChangeKind::Created), ("README.md", FileChangeKind::Modified)]);
        assert_eq!((run.usage.input, run.usage.cache_read, run.usage.output, run.usage.reasoning), (315, 24448, 122, 64));
        assert!(run.api_calls.iter().all(|c| c.inferred));
        assert!(run.api_calls.iter().all(|c| c.t_end.is_some()));
        // turn.failed with a JSON-wrapped API error
        st.handle(&parse(r#"{"type":"turn.failed","error":{"message":"{\"error\":{\"message\":\"Quota exceeded\"}}"}}"#).unwrap(), &rec, &ctx);
        assert_eq!(st.error_message().as_deref(), Some("Quota exceeded"));
    }

    #[test]
    fn helpers() {
        assert_eq!(strip_ansi("\u{1b}[1;32mok\u{1b}[0m"), "ok");
        assert_eq!(short_args(&["-p".into(), "hello world\nnext".into()]), "-p 'hello world⏎next'");
        assert_eq!(relative("/w/a/b.txt", "/w"), "a/b.txt");
        assert_eq!(relative("/wx/a", "/w"), "/wx/a");
        let r = ProcessResult { stderr: "Error: please login first\n".into(), exit_code: 1, ..Default::default() };
        assert!(failure("Codex", &r).to_string().contains("needs you to sign in"));
        let r = ProcessResult { stderr: "boom\n".into(), exit_code: 2, ..Default::default() };
        assert_eq!(failure("X", &r).to_string(), "X exited with code 2:\nboom");
    }

    #[tokio::test]
    async fn custom_cli_passes_prompt_in_env() {
        let ws = tempfile::tempdir().unwrap();
        let mut agent = AgentDescriptor::new("custom:x", "Echo", "Echo", AgentKind::CliAgent, Backend::CustomCli, "default", "custom");
        agent.command_template = Some("printf '%s|%s' {prompt} {model}".into());
        let rec = recorder(agent.clone(), &ws.path().to_string_lossy());
        let r = RunRequest::new(agent, "it's $HOME `x`".into(), None, ws.path().to_path_buf(), PermissionMode::WorkspaceWrite);
        super::super::execute(r, rec.clone()).await;
        let run = rec.snapshot();
        assert_eq!(run.status, RunStatus::Succeeded, "{:?}", run.error);
        assert_eq!(run.text, "it's $HOME `x`|default\n");
    }

    #[tokio::test]
    async fn missing_cli_fails_cleanly() {
        let mut agent = AgentDescriptor::new("x:default", "Nope", "Nope CLI", AgentKind::CliAgent, Backend::GeminiCli, "default", "x");
        agent.binary = Some("/nonexistent/gemini".into());
        let rec = recorder(agent.clone(), "/tmp");
        let mut r = RunRequest::new(agent, "hi".into(), None, PathBuf::from("/tmp"), PermissionMode::ReadOnly);
        r.extra_env.insert("PATH".into(), "/nonexistent".into());
        // which() uses the login PATH, so only assert the error when gemini isn't installed at all.
        if shell::which("gemini").is_none() {
            super::super::execute(r, rec.clone()).await;
            assert_eq!(rec.snapshot().status, RunStatus::Failed);
            assert!(rec.snapshot().error.unwrap().contains("not installed"));
        }
    }

    /// Real end-to-end run through Claude Code: `cargo test -p tensile-core claude_code_live -- --ignored --nocapture`.
    #[tokio::test]
    #[ignore]
    async fn claude_code_live_pong() {
        let ws = tempfile::tempdir().unwrap();
        let mut agent = claude_agent();
        if let Ok(m) = std::env::var("CLAUDE_MODEL") { agent.model = m; }
        let rec = recorder(agent.clone(), &ws.path().to_string_lossy());
        let mut r = RunRequest::new(agent, "Reply with exactly: pong".into(), None, ws.path().to_path_buf(), PermissionMode::ReadOnly);
        r.timeout_secs = 180.0;
        let t = std::time::Instant::now();
        super::super::execute(r, rec.clone()).await;
        let run = rec.snapshot();
        println!("status={:?} error={:?} secs={:.1} exit={:?}", run.status, run.error, t.elapsed().as_secs_f64(), run.exit_code);
        println!("command={:?}", run.command);
        println!("final={:?} text={:?}", run.final_answer, run.text);
        println!("usage={:?} cost={:?} session={:?} model={:?}", run.usage, run.cost_usd, run.environment.get("session id"), run.environment.get("model"));
        println!("calls={} first_token_ms={:?} raw_lines={}", run.api_calls.len(), run.first_token_ms, run.raw_lines.len());
        assert_eq!(run.status, RunStatus::Succeeded);
        assert_eq!(run.final_answer.as_deref().map(str::trim), Some("pong"));
    }

    /// Real turns with a note sent mid-way, on the CLIs installed here (uses a little of the account's limits):
    /// `STEER_AGENT=claude|codex cargo test -p tensile-core live_note -- --ignored --nocapture`.
    #[tokio::test]
    #[ignore]
    async fn live_note_reaches_a_working_agent() {
        let codex = std::env::var("STEER_AGENT").is_ok_and(|v| v == "codex");
        let model = std::env::var("STEER_MODEL").unwrap_or_else(|_| if codex { "default" } else { "haiku" }.into());
        let agent = if codex { AgentDescriptor::new("codex", "Codex", "Codex CLI", crate::model::AgentKind::CliAgent, crate::model::Backend::Codex, &model, "codex") }
                    else { AgentDescriptor::new("claude", "Claude", "Claude Code", crate::model::AgentKind::CliAgent, crate::model::Backend::ClaudeCode, &model, "claude-code") };
        let ws = tempfile::tempdir().unwrap();
        let mut r = RunRequest::new(agent.clone(), "Run `sleep 4`, then `echo hi > note.txt`, as two separate shell commands. Then reply with one short sentence that names the word I gave you.".into(),
                                    Some("Be brief.".into()), ws.path().to_path_buf(), PermissionMode::WorkspaceWrite);
        let steer = super::super::steer::Steer::new();
        r.steer = Some(steer.clone());
        r.resume_session_id = std::env::var("STEER_RESUME").ok();
        let rec = RunRecorder::new(crate::model::Run::new(crate::model::RunKind::Task, "t", "p", "p", None, agent, &ws.path().to_string_lossy(), None, None, PermissionMode::WorkspaceWrite));
        let s2 = steer.clone();
        tokio::spawn(async move { tokio::time::sleep(std::time::Duration::from_secs(5)).await; s2.send("The word is BANANA."); });
        let t = std::time::Instant::now();
        super::super::execute(r, rec.clone()).await;
        let run = rec.snapshot();
        println!("{:?} in {:.1}s, error {:?}, exit {:?}\nanswer: {:?}\ntext: {:?}\nusage: {:?}\nenv: {:?}\ntools: {:?}\nevents: {:?}", run.status, t.elapsed().as_secs_f64(), run.error, run.exit_code, run.answer(), run.text, run.usage,
                 run.environment, run.tool_calls.iter().map(|c| (&c.name, &c.input, c.is_error)).collect::<Vec<_>>(), run.events.iter().map(|e| (&e.kind, &e.title)).collect::<Vec<_>>());
        assert_eq!(run.status, crate::model::RunStatus::Succeeded);
        assert!(run.answer().contains("BANANA") && steer.finish().is_empty());
        assert_eq!(std::fs::read_to_string(ws.path().join("note.txt")).unwrap().trim(), "hi");
    }
}
