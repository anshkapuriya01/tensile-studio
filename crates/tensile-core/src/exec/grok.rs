//! Grok Build (xAI's `grok` CLI). Signed in with cursor.com it also serves Cursor's whole model catalogue.
//! `grok -p --output-format streaming-messages-json --include-partial-messages` writes the Messages API stream: a
//! system/init line, raw stream_event framing (thinking/text deltas, tool_use blocks), whole assistant messages, user
//! messages with tool_result blocks and a terminal result line with usage per model.
use super::cli::{binary, failure, relative, stream, strip_ansi};
use super::{dev_tools_allowed_bash, err, j, ExecError, ExecResult, RunRequest};
use crate::model::{FileChangeKind, PermissionMode};
use crate::recorder::{RunRecorder, UsagePatch};
use parking_lot::Mutex;
use serde_json::Value;
use std::collections::{BTreeSet, HashMap};
use std::sync::Arc;

/// Grok's built-in edit tools, removed for read-only runs.
pub const EDIT_TOOLS: &str = "search_replace,write,Delete";
/// Tool names Grok's permission rules understand; Claude-only names (MultiEdit, LS, Task...) are dropped.
const RULE_TOOLS: [&str; 9] = ["Bash", "Read", "Edit", "Write", "Grep", "Glob", "WebFetch", "WebSearch", "MCPTool"];

fn s(v: &[&str]) -> Vec<String> { v.iter().map(|x| x.to_string()).collect() }

/// The grok argument list for a request. The prompt itself goes on stdin (`-p` with no value reads it).
pub fn grok_args(req: &RunRequest) -> Vec<String> {
    let mut args = s(&["-p", "--output-format", "streaming-messages-json", "--include-partial-messages", "--cwd"]);
    args.push(req.ws());
    if let Some(sid) = &req.resume_session_id { args.extend(["--resume".into(), sid.clone()]); }
    if req.agent.model != "default" { args.extend(["--model".into(), req.agent.model.clone()]); }
    if let Some(e) = &req.effort { args.extend(["--reasoning-effort".into(), e.clone()]); }
    if let Some(sys) = req.system.as_ref().filter(|x| !x.is_empty()) { args.extend(["--rules".into(), sys.clone()]); }
    match req.permission {
        // Permission modes alone don't stop a headless shell from writing (a signed-in account can carry its own
        // defaults), so the read-only sandbox enforces it in the kernel: reads everywhere, writes only to ~/.grok and
        // temp. The edit tools are removed outright and anything that isn't read-only is refused.
        PermissionMode::ReadOnly => args.extend(s(&["--permission-mode", "dontAsk", "--sandbox", "read-only", "--disallowed-tools", EDIT_TOOLS])),
        PermissionMode::WorkspaceWrite => args.extend(s(&["--permission-mode", "acceptEdits"])),
        PermissionMode::FullAuto => args.push("--always-approve".into()),
    }
    // A resumed session keeps the folders it was created with; Grok refuses --add-dir with --resume.
    if req.resume_session_id.is_none() { for d in &req.extra_read_dirs { args.extend(["--add-dir".into(), d.clone()]); } }
    if req.permission != PermissionMode::FullAuto {
        let mut allowed: Vec<String> = req.allowed_tools.iter()
            .filter(|r| RULE_TOOLS.iter().any(|t| r.as_str() == *t || r.starts_with(&format!("{t}(")))).cloned().collect();
        if req.permission == PermissionMode::WorkspaceWrite {
            // Headless runs can't approve anything: pre-approve normal development work for "Edit workspace", and let
            // the agent update Tensile's memory and skills (not the permission gate).
            let mut dev: Vec<String> = s(&["WebFetch", "WebSearch"]);
            dev.extend(dev_tools_allowed_bash());
            for p in crate::home::agent_writable() {
                let p = p.to_string_lossy();
                dev.push(format!("Edit({p}/**)"));
                dev.push(format!("Write({p}/**)"));
            }
            allowed = dev.iter().cloned().chain(allowed.into_iter().filter(|a| !dev.contains(a))).collect();
        }
        for a in allowed { args.extend(["--allow".into(), a]); }
    }
    args
}

#[derive(Clone)]
pub struct GrokCtx { pub workspace: String, pub model: Option<String> }

#[derive(Default)]
pub struct GrokState {
    call: Option<i64>,
    blocks: HashMap<i64, String>,
    streamed: BTreeSet<String>,
    pub final_answer: Option<String>,
    pub session_id: Option<String>,
    pub is_error: bool,
    pub error_text: Option<String>,
}

pub async fn grok_build(req: &RunRequest, rec: &RunRecorder) -> ExecResult<()> {
    let bin = binary(req, "grok")?;
    let args = grok_args(req);
    rec.set_env("agent", "Grok Build");
    let st = Arc::new(Mutex::new(GrokState::default()));
    let ctx = GrokCtx { workspace: req.ws(), model: (req.agent.model != "default").then(|| req.agent.model.clone()) };
    let (s2, r2) = (st.clone(), rec.clone());
    let result = stream(&bin, &args, req, rec, Some(req.prompt.clone()), &[("GROK_DISABLE_AUTOUPDATER", "1")], move |line| {
        if let Some(ev) = serde_json::from_str::<Value>(line).ok().filter(|v| v.is_object()) { s2.lock().handle(&ev, &r2, &ctx); }
    }).await;
    rec.close_open_tools("no result (interrupted or denied)");
    super::agent_loop::set_generation_from_calls(rec);
    refresh_quota(bin.clone());
    if result.cancelled { return Err(ExecError::Cancelled); }
    let st = st.lock();
    if st.is_error { return Err(err(st.error_text.clone().unwrap_or_else(|| "Grok Build reported an error".into()))); }
    if !result.succeeded() && st.final_answer.is_none() { return Err(failure("Grok Build", &result)); }
    Ok(())
}

/// `grok usage` prints the plan's limit; record it so the status bar and Usage view show it.
fn refresh_quota(bin: String) {
    if cfg!(test) { return; }
    tokio::spawn(async move {
        let r = crate::shell::capture(&bin, &["usage"], None, 20.0).await;
        if r.succeeded() {
            if let Some(q) = crate::usage::grok_quota_from_usage(&r.stdout, chrono::Utc::now()) { crate::usage::record_quota(&q); }
        }
    });
}

fn kind_of(name: &str, server: bool) -> &'static str {
    if server { "server" }
    else if name == "spawn_subagent" || name == "task" { "subagent" }
    else if name.contains("__") || name == "use_tool" { "mcp" }
    else if name == "run_terminal_command" || name == "run_terminal_cmd" { "command" }
    else { "tool" }
}

/// Grok's tool results are its own JSON (`{"type":"Bash","output_for_prompt":…}`); show the readable part.
pub fn tool_output(content: Option<&Value>) -> String {
    match content {
        Some(Value::Array(a)) => a.iter().filter_map(|x| j::s(x, "text")).collect::<Vec<_>>().join("\n"),
        Some(Value::String(text)) => {
            let Some(obj) = serde_json::from_str::<Value>(text).ok().filter(|v| v.is_object()) else { return text.clone() };
            if let Some(out) = j::s(&obj, "output_for_prompt") {
                return match j::i(&obj, "exit_code") { Some(c) if c != 0 => format!("{out}\n(exit {c})"), _ => out.to_string() };
            }
            let file = j::obj(&obj, "FileContent");
            if let Some(t) = j::s(file, "raw_output").or_else(|| j::s(file, "content")) { return t.to_string(); }
            let mut trimmed = obj.clone();
            if let Some(m) = trimmed.as_object_mut() { m.remove("output"); } // raw bytes as a number array
            crate::recorder::render_json(&trimmed)
        }
        Some(other) => crate::recorder::render_json(other),
        None => String::new(),
    }
}

impl GrokState {
    fn open_call(&mut self, rec: &RunRecorder, ctx: &GrokCtx, sub: bool) -> i64 {
        if let Some(c) = self.call { if rec.open_call_ids().contains(&c) { return c; } }
        let label = format!("Grok model request{}", if sub { " (subagent)" } else { "" });
        let c = rec.api_start(&label, "POST", "grok → model", ctx.model.as_deref());
        self.call = Some(c);
        c
    }

    fn record_file(name: &str, input: &Value, rec: &RunRecorder, ctx: &GrokCtx) {
        let Some(fp) = ["target_file", "file_path", "path", "filePath"].iter().find_map(|k| j::s(input, k)) else { return };
        let rel = relative(fp, &ctx.workspace);
        if rel.starts_with('/') { return; }
        match name {
            "write" => {
                let exists = std::path::Path::new(&ctx.workspace).join(&rel).exists();
                rec.file(&rel, if exists { FileChangeKind::Modified } else { FileChangeKind::Created })
            }
            "search_replace" | "hashline_edit" | "edit" => rec.file(&rel, FileChangeKind::Modified),
            "Delete" | "delete" => rec.file(&rel, FileChangeKind::Deleted),
            "read_file" | "hashline_read" => rec.file(&rel, FileChangeKind::Read),
            _ => {}
        }
    }

    pub fn handle(&mut self, ev: &Value, rec: &RunRecorder, ctx: &GrokCtx) {
        match j::s(ev, "type").unwrap_or("") {
            "system" => {
                if j::s(ev, "subtype") != Some("init") { return; }
                if let Some(sid) = j::s(ev, "session_id") { self.session_id = Some(sid.to_string()); }
                rec.set_env_opt("model", j::s(ev, "model"));
                rec.set_env_opt("permission mode", j::s(ev, "permissionMode"));
                rec.set_env_opt("auth", j::s(ev, "apiKeySource"));
                rec.set_env_list("tools", &j::strs(ev, "tools"));
                rec.set_env_list("mcp servers", &j::arr(ev, "mcp_servers").iter().filter_map(|m| j::s(m, "name").map(String::from)).collect::<Vec<_>>());
                rec.set_env_list("skills", &j::strs(ev, "skills"));
                rec.set_env_opt("session id", self.session_id.as_deref());
                rec.event("status", "Grok Build ready", Some(&format!("model {}", j::s(ev, "model").unwrap_or("?"))));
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
                    "message_delta" => { if let Some(c) = self.call { rec.api_end(c, Some(200), None, j::s(j::obj(e, "delta"), "stop_reason"), None); } }
                    "message_stop" => { if let Some(c) = self.call.take() { rec.api_end(c, Some(200), None, None, None); } }
                    _ => {}
                }
            }
            "assistant" => {
                let msg = j::obj(ev, "message");
                let was_streamed = j::s(msg, "id").map(|id| self.streamed.contains(id)).unwrap_or(false);
                for block in j::arr(msg, "content") {
                    let ty = j::s(block, "type").unwrap_or("");
                    if ty == "tool_use" || ty == "server_tool_use" {
                        let name = j::s(block, "name").unwrap_or("tool");
                        let input = j::obj(block, "input");
                        let id = j::s(block, "id").map(String::from).unwrap_or_else(super::short_uuid);
                        rec.tool_start_json(&id, name, kind_of(name, ty == "server_tool_use"), input);
                        Self::record_file(name, input, rec, ctx);
                    } else if ty == "web_search_tool_result" {
                        let hits: Vec<&str> = j::arr(block, "content").iter().filter_map(|h| j::s(h, "url")).collect();
                        rec.tool_end(j::s(block, "tool_use_id").unwrap_or(""), &hits.join("\n"), false);
                    } else if !was_streamed && ty == "text" {
                        rec.append_text(&format!("{}\n\n", j::s(block, "text").unwrap_or("")));
                    } else if !was_streamed && ty == "thinking" {
                        rec.append_thinking(j::s(block, "thinking").unwrap_or(""));
                    }
                }
            }
            "user" => {
                for block in j::arr(j::obj(ev, "message"), "content") {
                    if j::s(block, "type") != Some("tool_result") { continue; }
                    rec.tool_end(j::s(block, "tool_use_id").unwrap_or(""), &tool_output(block.get("content")), j::b(block, "is_error").unwrap_or(false));
                }
            }
            "result" => {
                if let Some(c) = self.call.take() { rec.api_end(c, None, None, None, None); }
                let u = j::obj(ev, "usage");
                match ev.get("modelUsage").and_then(|m| m.as_object()).filter(|m| !m.is_empty()) {
                    Some(mu) => {
                        let sum = |k: &str| mu.values().map(|v| j::i(v, k).unwrap_or(0)).sum::<i64>();
                        rec.set_usage(&UsagePatch { input: Some(sum("inputTokens")), output: Some(sum("outputTokens")), reasoning: Some(j::i(u, "reasoning_tokens").unwrap_or(0)),
                                                    cache_read: Some(sum("cacheReadInputTokens")), cache_write: Some(sum("cacheCreationInputTokens")) }, false);
                        let mut names: Vec<String> = mu.keys().cloned().collect();
                        names.sort();
                        rec.set_env_list("models used", &names);
                    }
                    None => rec.set_usage(&UsagePatch { input: Some(j::i(u, "input_tokens").unwrap_or(0)), output: Some(j::i(u, "output_tokens").unwrap_or(0)), reasoning: None,
                                                        cache_read: Some(j::i(u, "cache_read_input_tokens").unwrap_or(0)), cache_write: Some(j::i(u, "cache_creation_input_tokens").unwrap_or(0)) }, false),
                }
                // Grok writes 0 when the cost is unknown (plan and OAuth traffic): absence, not free.
                if let Some(c) = j::f(ev, "total_cost_usd").filter(|c| *c > 0.0) { rec.set_cost(c, "Grok Build"); }
                self.final_answer = j::s(ev, "result").map(String::from);
                if let Some(f) = &self.final_answer { rec.set_final_answer(f); }
                if let Some(t) = j::i(ev, "num_turns") { rec.set_env("turns", &t.to_string()); }
                if let Some(sid) = j::s(ev, "session_id") { self.session_id = Some(sid.to_string()); }
                rec.set_env_opt("session id", self.session_id.as_deref());
                rec.set_stop_reason(j::s(ev, "stop_reason").or_else(|| j::s(ev, "subtype")));
                if j::b(ev, "is_error") == Some(true) {
                    self.is_error = true;
                    let errs = j::strs(ev, "errors");
                    self.error_text = if errs.is_empty() { j::s(ev, "result").or_else(|| j::s(ev, "subtype")).map(String::from) } else { Some(errs.join("\n")) };
                }
            }
            "error" => {
                self.is_error = true;
                self.error_text = Some(j::s(ev, "message").unwrap_or("Grok Build error").to_string());
            }
            _ => {}
        }
    }
}

/// `grok models`: "Available models:" then one "  - id" or "  * id (default)" line per model. Every model the
/// signed-in account offers: xAI's own and, with a cursor.com login, Cursor's whole catalogue.
pub fn parse_models(out: &str) -> Vec<(String, String)> {
    let mut list = vec![];
    let mut in_list = false;
    for raw in out.lines() {
        let t = strip_ansi(raw);
        let t = t.trim();
        if t.to_lowercase().starts_with("available models") { in_list = true; continue; }
        if !in_list || !(t.starts_with("- ") || t.starts_with("* ")) { continue; }
        let rest = t[2..].trim();
        let Some(id) = rest.split(' ').next() else { continue };
        let valid = !id.is_empty() && id.chars().next().is_some_and(|c| c.is_ascii_alphanumeric())
            && id.chars().all(|c| c.is_ascii_alphanumeric() || "._:/@-".contains(c));
        if id == "default" || !valid { continue; }
        list.push((id.to_string(), if rest.ends_with("(default)") { format!("{id} (default)") } else { id.to_string() }));
    }
    list
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::model::{AgentDescriptor, AgentKind, Backend, Run, RunKind};

    fn agent(model: &str) -> AgentDescriptor {
        AgentDescriptor::new(&format!("grok-build:{model}"), model, "Grok Build", AgentKind::CliAgent, Backend::GrokBuild, model, "grok-build")
    }

    #[test]
    fn models_list_parses_every_model() {
        let out = "You are logged in with cursor.com.\n\nDefault model: grok-4.7\n\nAvailable models:\n  - default\n  * grok-4.7 (default)\n  - composer-2.5\n  - claude-opus-5-5\n  - gpt-6.2-sol\n  - deepseek-v41-flash-1017\n";
        let m = parse_models(out);
        assert_eq!(m.iter().map(|x| x.0.as_str()).collect::<Vec<_>>(), ["grok-4.7", "composer-2.5", "claude-opus-5-5", "gpt-6.2-sol", "deepseek-v41-flash-1017"]);
        assert_eq!(m[0].1, "grok-4.7 (default)");
        assert!(parse_models("Default model: grok-4.7\n").is_empty(), "lines before the list are not models");
    }

    #[test]
    fn arguments_per_permission() {
        let mut req = RunRequest::new(agent("grok-4.7"), "p".into(), Some("SYS".into()), "/w".into(), PermissionMode::WorkspaceWrite);
        req.extra_read_dirs = vec!["/skills".into()];
        req.allowed_tools = vec!["Bash(ffmpeg:*)".into(), "MultiEdit".into()];
        let a = grok_args(&req);
        let after = |a: &[String], k: &str| a[a.iter().position(|x| x == k).unwrap() + 1].clone();
        assert_eq!(&a[..4], ["-p", "--output-format", "streaming-messages-json", "--include-partial-messages"]);
        assert_eq!(after(&a, "--model"), "grok-4.7");
        assert_eq!(after(&a, "--rules"), "SYS");
        assert_eq!(after(&a, "--cwd"), "/w");
        assert_eq!(after(&a, "--permission-mode"), "acceptEdits");
        assert_eq!(after(&a, "--add-dir"), "/skills");
        let allowed: Vec<&String> = a.iter().enumerate().filter(|(_, x)| *x == "--allow").map(|(i, _)| &a[i + 1]).collect();
        for r in ["Bash(npm:*)", "Bash(git:*)", "Bash(ffmpeg:*)", "WebFetch"] { assert!(allowed.iter().any(|x| *x == r), "{r}"); }
        assert!(!allowed.iter().any(|x| *x == "MultiEdit"), "Claude-only tool names are dropped");
        assert_eq!(allowed.iter().filter(|x| **x == "Bash(ffmpeg:*)").count(), 1);

        req.permission = PermissionMode::ReadOnly;
        let a = grok_args(&req);
        assert_eq!(after(&a, "--permission-mode"), "dontAsk");
        assert_eq!(after(&a, "--sandbox"), "read-only", "the kernel sandbox is what actually stops writes");
        assert_eq!(after(&a, "--disallowed-tools"), EDIT_TOOLS);

        req.permission = PermissionMode::FullAuto;
        req.resume_session_id = Some("abc".into());
        let a = grok_args(&req);
        assert!(a.contains(&"--always-approve".to_string()) && !a.contains(&"--allow".to_string()));
        assert_eq!(after(&a, "--resume"), "abc");
        assert!(!a.contains(&"--add-dir".to_string()), "Grok refuses --add-dir on a resumed session");

        req.agent = agent("default");
        assert!(!grok_args(&req).contains(&"--model".to_string()));
    }

    #[test]
    fn stream_populates_run() {
        let ws = std::env::temp_dir().join(format!("grokws-{}", uuid::Uuid::new_v4()));
        std::fs::create_dir_all(&ws).unwrap();
        let w = ws.to_string_lossy().to_string();
        let a = agent("grok-4.7");
        let rec = RunRecorder::new(Run::new(RunKind::Task, "t", "p", "p", None, a, &w, None, None, PermissionMode::WorkspaceWrite));
        let ctx = GrokCtx { workspace: w.clone(), model: Some("grok-4.7".into()) };
        let mut st = GrokState::default();
        // Shapes copied from a real `grok -p --output-format streaming-messages-json --include-partial-messages` run.
        let lines = [
            r#"{"type":"system","subtype":"init","session_id":"sess-1","apiKeySource":"oauth","model":"grok-4.7","permissionMode":"acceptEdits","tools":["run_terminal_command","read_file","write"],"mcp_servers":[{"name":"code-search","status":"pending"}],"skills":["animate"]}"#.to_string(),
            r#"{"type":"stream_event","event":{"type":"message_start","message":{"id":"msg_0","model":"grok-4.7","content":[]}},"parent_tool_use_id":null}"#.into(),
            r#"{"type":"stream_event","event":{"type":"content_block_start","index":0,"content_block":{"type":"thinking","thinking":""}},"parent_tool_use_id":null}"#.into(),
            r#"{"type":"stream_event","event":{"type":"content_block_delta","index":0,"delta":{"type":"thinking_delta","thinking":"Plan it."}},"parent_tool_use_id":null}"#.into(),
            r#"{"type":"stream_event","event":{"type":"content_block_start","index":1,"content_block":{"type":"text","text":""}},"parent_tool_use_id":null}"#.into(),
            r#"{"type":"stream_event","event":{"type":"content_block_delta","index":1,"delta":{"type":"text_delta","text":"Writing it."}},"parent_tool_use_id":null}"#.into(),
            r#"{"type":"stream_event","event":{"type":"content_block_stop","index":1},"parent_tool_use_id":null}"#.into(),
            r#"{"type":"stream_event","event":{"type":"message_delta","delta":{"stop_reason":"tool_use"}},"parent_tool_use_id":null}"#.into(),
            r#"{"type":"stream_event","event":{"type":"message_stop"},"parent_tool_use_id":null}"#.into(),
            format!(r#"{{"type":"assistant","message":{{"id":"msg_0","model":"grok-4.7","content":[{{"type":"thinking","thinking":"Plan it."}},{{"type":"text","text":"Writing it."}},{{"type":"tool_use","id":"c1","name":"write","input":{{"file_path":"{w}/src/a.ts","content":"x"}}}},{{"type":"tool_use","id":"c2","name":"run_terminal_command","input":{{"command":"ls"}}}}]}},"parent_tool_use_id":null}}"#),
            r#"{"type":"user","message":{"role":"user","content":[{"type":"tool_result","tool_use_id":"c1","content":"ok","is_error":false},{"type":"tool_result","tool_use_id":"c2","content":"{\"type\":\"Bash\",\"output\":[97,10],\"output_for_prompt\":\"a.txt\\n\",\"exit_code\":0,\"command\":\"ls\"}","is_error":false}]},"parent_tool_use_id":null}"#.into(),
            r#"{"type":"result","subtype":"success","is_error":false,"num_turns":2,"result":"DONE","stop_reason":"end_turn","total_cost_usd":0.0,"usage":{"input_tokens":47312,"output_tokens":136,"cache_read_input_tokens":10752,"cache_creation_input_tokens":0},"modelUsage":{"grok-4.7":{"inputTokens":47312,"outputTokens":136,"cacheReadInputTokens":10752,"cacheCreationInputTokens":0,"costUSD":0.0}},"session_id":"sess-1"}"#.into(),
        ];
        for l in &lines { st.handle(&serde_json::from_str(l).expect(l), &rec, &ctx); }
        rec.finish();
        let run = rec.snapshot();
        assert_eq!(run.text.trim(), "Writing it.", "whole messages don't repeat streamed text");
        assert!(run.thinking.contains("Plan it."));
        assert_eq!(run.final_answer.as_deref(), Some("DONE"));
        assert_eq!(run.tool_calls.iter().map(|t| t.name.as_str()).collect::<Vec<_>>(), ["write", "run_terminal_command"]);
        assert_eq!(run.tool_calls[1].kind, "command");
        assert_eq!(run.tool_calls[1].output.as_deref(), Some("a.txt\n"), "Grok's JSON tool result shows its readable output");
        assert_eq!(run.files[0].path, "src/a.ts");
        assert_eq!(run.files[0].kind, FileChangeKind::Created);
        assert_eq!((run.usage.input, run.usage.cache_read), (47312, 10752));
        assert_eq!(run.cost_usd, None, "a 0 cost from Grok means unknown");
        assert_eq!(run.resumable_session().as_deref(), Some("sess-1"));
        assert_eq!(run.environment.get("model").map(String::as_str), Some("grok-4.7"));
        let _ = std::fs::remove_dir_all(&ws);
    }

    #[test]
    fn error_result_fails_the_run() {
        let rec = RunRecorder::new(Run::new(RunKind::Task, "t", "p", "p", None, agent("grok-4.7"), "/w", None, None, PermissionMode::WorkspaceWrite));
        let ctx = GrokCtx { workspace: "/w".into(), model: None };
        let mut st = GrokState::default();
        st.handle(&serde_json::from_str(r#"{"type":"result","subtype":"error_max_turns","is_error":true,"errors":["hit the turn limit"]}"#).unwrap(), &rec, &ctx);
        assert!(st.is_error);
        assert_eq!(st.error_text.as_deref(), Some("hit the turn limit"));
    }
}
