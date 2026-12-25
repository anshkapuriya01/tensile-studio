//! Tensile's agent loop for chat models. The model gets the system prompt, the earlier turns, the user's message and
//! Tensile's tools. Each step streams text, thinking and tool calls; tool calls run, their results go back, and the
//! loop continues until the model answers without calling a tool. Port of Agent/AgentLoop.swift.
use super::http::{self, openai_messages, openai_usage, post_json, sse_data, stream_lines, ANTHROPIC_VERSION};
use super::tools::{self, ToolContext, ToolOutput};
use super::{err, j, steer, ExecError, ExecResult, RunRequest};
use crate::model::{AgentKind, TokenUsage};
use crate::recorder::{RunRecorder, ThinkSplitter, UsagePatch};
use serde_json::{json, Map, Value};
use std::collections::BTreeMap;

/// Sent when a model ends a turn with no reply after using tools (small local models do this after a failed call).
pub const EMPTY_REPLY_NUDGE: &str = "You stopped without replying. If the task isn't finished, continue it with your tools (check paths with search_files when a file isn't found). If it is finished, reply to the user with what you did.";

fn context(req: &RunRequest, rec: &RunRecorder) -> ToolContext {
    ToolContext { workspace: req.workspace.clone(), permission: req.permission, env: req.extra_env.clone(), recorder: Some(rec.clone()),
                  optional_tools: req.optional_tools.clone(), hub: req.hub.clone() }
}

async fn run_tool(id: &str, name: &str, arguments: &str, req: &RunRequest, rec: &RunRecorder) -> ToolOutput {
    let parsed: Option<Value> = if arguments.trim().is_empty() { Some(json!({})) } else { serde_json::from_str::<Value>(arguments).ok().filter(|v| v.is_object()) };
    match &parsed {
        Some(v) => rec.tool_start_json(id, name, tools::kind_of(name), v),
        None => rec.tool_start(id, name, tools::kind_of(name), arguments),
    }
    let Some(args) = parsed else {
        let text = format!("The arguments were not valid JSON: {}", arguments.chars().take(300).collect::<String>());
        rec.tool_end(id, &text, true);
        return ToolOutput { text, is_error: true, image: None };
    };
    let out = tools::run(name, &args, &context(req, rec)).await;
    let shown = if out.image.is_some() { format!("{}\n[screenshot attached for the model]", out.text) } else { out.text.clone() };
    rec.tool_end(id, &shown, out.is_error);
    out
}

fn is_tool_rejection(status: u16, message: &str) -> bool {
    [400, 404, 422, 500].contains(&status) && { let m = message.to_lowercase(); m.contains("tool") || m.contains("function") }
}

/// One line naming what a tool step did (ToolCall.summary).
pub fn tool_summary(input: &str) -> String {
    let obj: Map<String, Value> = serde_json::from_str::<Value>(input).ok().and_then(|v| v.as_object().cloned()).unwrap_or_default();
    let mut parts: Vec<String> = vec![];
    for k in ["command", "path", "file_path", "notebook_path", "pattern", "query", "url", "action", "name", "description", "prompt"] {
        if let Some(v) = obj.get(k).and_then(|v| v.as_str()).filter(|v| !v.is_empty()) { parts.push(v.into()); break; }
    }
    if parts.is_empty() { if let Some(urls) = obj.get("urls").and_then(|v| v.as_array()) { parts.push(urls.iter().filter_map(|u| u.as_str()).collect::<Vec<_>>().join(", ")); } }
    if let Some(app) = obj.get("app").and_then(|v| v.as_str()) { parts.push(app.into()); }
    if parts.is_empty() { if let Some(code) = obj.get("code").and_then(|v| v.as_str()) { parts.push(code.lines().next().unwrap_or(code).into()); } }
    if parts.is_empty() { parts.push(if obj.is_empty() { input.to_string() } else { obj.keys().take(3).cloned().collect::<Vec<_>>().join(", ") }); }
    let line = parts.join(" · ").replace('\n', " ");
    if line.chars().count() > 140 { line.chars().take(137).collect::<String>() + "…" } else { line }
}

/// When a model ends without writing anything, the turn shows what it actually did instead of a blank.
fn silent_summary(rec: &RunRecorder) -> String {
    let calls = rec.snapshot().tool_calls;
    if calls.is_empty() { return String::new(); }
    let steps: Vec<String> = calls[calls.len().saturating_sub(12)..].iter()
        .map(|c| format!("- {}{}: {}", c.name, if c.is_error { " (failed)" } else { "" }, tool_summary(&c.input))).collect();
    format!("The model finished without writing a reply. Its steps:\n{}", steps.join("\n"))
}

/// Generation time = summed windows from first token to end of each model request.
pub(crate) fn set_generation_from_calls(rec: &RunRecorder) {
    let ms: f64 = rec.snapshot().api_calls.iter().filter_map(|c| match (c.t_first_token, c.t_end) { (Some(f), Some(e)) if e > f => Some((e - f) * 1000.0), _ => None }).sum();
    rec.set_generation_ms(ms);
}

// MARK: - OpenAI-compatible SSE step

/// Parses one streamed Chat Completions response (incrementally, one SSE data payload at a time).
pub struct OaStep {
    pub call: i64,
    /// Plain chat (no tool loop): content goes through the recorder's <think> splitter as it arrives.
    pub plain: bool,
    pub text: String,
    pub finish: Option<String>,
    pub usage: Option<Value>,
    /// index -> (id, name, arguments)
    pub calls: BTreeMap<i64, (String, String, String)>,
    splitter: ThinkSplitter,
}

impl OaStep {
    pub fn new(call: i64, plain: bool) -> Self { OaStep { call, plain, text: String::new(), finish: None, usage: None, calls: BTreeMap::new(), splitter: ThinkSplitter::new() } }

    /// Returns false at `[DONE]`.
    pub fn on_data(&mut self, data: &str, rec: &RunRecorder) -> ExecResult<bool> {
        if data == "[DONE]" { return Ok(false); }
        let Ok(ev) = serde_json::from_str::<Value>(data) else { return Ok(true) };
        if let Some(e) = ev.get("error").filter(|e| !e.is_null()) {
            return Err(err(http::error_message(&json!({"error": e}).to_string())));
        }
        if let Some(ch) = j::arr(&ev, "choices").first() {
            let d = j::obj(ch, "delta");
            let mut reasoning = j::s(d, "reasoning_content").or_else(|| j::s(d, "reasoning")).map(String::from);
            if reasoning.is_none() {
                if let Some(details) = d.get("reasoning_details").and_then(|v| v.as_array()) {
                    reasoning = Some(details.iter().filter_map(|x| j::s(x, "text").or_else(|| j::s(x, "summary"))).collect());
                }
            }
            if let Some(r) = reasoning.filter(|r| !r.is_empty()) { rec.api_first_token(self.call); rec.append_thinking(&r); }
            if let Some(c) = j::s(d, "content").filter(|c| !c.is_empty()) {
                rec.api_first_token(self.call);
                if self.plain { rec.mixed_delta(c); } else {
                    let (t, th) = self.splitter.feed(c);
                    rec.append_thinking(&th);
                    if !t.is_empty() { self.text.push_str(&t); rec.append_text(&t); }
                }
            }
            for tc in j::arr(d, "tool_calls") {
                let i = j::i(tc, "index").unwrap_or(self.calls.len() as i64);
                let cur = self.calls.entry(i).or_default();
                if let Some(id) = j::s(tc, "id").filter(|s| !s.is_empty()) { cur.0 = id.into(); }
                let f = j::obj(tc, "function");
                if let Some(n) = j::s(f, "name").filter(|s| !s.is_empty()) {
                    if cur.1.is_empty() || cur.1 == n { cur.1 = n.into(); } else { cur.1.push_str(n); }
                }
                if let Some(a) = j::s(f, "arguments") { cur.2.push_str(a); }
                rec.api_first_token(self.call);
            }
            if let Some(f) = j::s(ch, "finish_reason") { self.finish = Some(f.into()); }
        }
        if ev.get("usage").map(|u| u.is_object()).unwrap_or(false) { self.usage = ev.get("usage").cloned(); }
        if let Some(t) = ev.get("timings").filter(|t| t.is_object()) {
            if let Some(tps) = j::f(t, "predicted_per_second") { rec.set_reported_tps(tps); }
            if self.plain { if let Some(pps) = j::f(t, "prompt_per_second") { rec.set_env("prompt tokens/s", &format!("{pps:.1}")); } }
        }
        Ok(true)
    }

    /// Flushes a held-back partial <think> tag (tool-loop mode).
    pub fn flush(&mut self, rec: &RunRecorder) {
        let (t, th) = self.splitter.flush();
        rec.append_thinking(&th);
        if !t.is_empty() { self.text.push_str(&t); rec.append_text(&t); }
    }

    /// Tool calls with a name, in index order, ids filled in.
    pub fn tool_calls(&self, step: usize) -> Vec<(String, String, String)> {
        self.calls.values().filter(|c| !c.1.is_empty()).enumerate()
            .map(|(i, c)| (if c.0.is_empty() { format!("call_{step}_{i}") } else { c.0.clone() }, c.1.clone(), c.2.clone())).collect()
    }
}

/// Tools in the OpenAI function format.
pub fn openai_tools(req: &RunRequest) -> Vec<Value> {
    tools::for_run(req).into_iter()
        .map(|t| json!({"type": "function", "function": {"name": t.name, "description": t.description, "parameters": t.parameters}})).collect()
}

/// Returns false when the server rejected tool calling before anything ran (the caller falls back to plain chat).
pub async fn openai(req: &RunRequest, rec: &RunRecorder, base: &str, model: &str, headers: BTreeMap<String, String>) -> ExecResult<bool> {
    let url = format!("{}/chat/completions", base.trim_end_matches('/'));
    let mut messages = openai_messages(req);
    let tools = openai_tools(req);
    rec.set_command(&format!("POST {url}  model={model}  tools={}", tools.len()));
    rec.set_env("endpoint", &url);
    rec.set_env("tools", "on");
    let mut last_text: String;
    let (mut nudged, mut effort) = (false, true);
    let budget = crate::compaction::loop_budget(&req.agent);
    // No step cap: the loop ends when the model stops calling tools, or when the run is stopped (the task is dropped).
    let mut step = 0usize;
    loop {
        step += 1;
        if crate::compaction::approx_tokens(&messages, None) > budget {
            let n = crate::compaction::trim_tool_results_openai(&mut messages, crate::compaction::KEEP_RECENT);
            if n > 0 { rec.event("note", "Cleared old tool output", Some(&format!("{n} older tool results were replaced with a short note to keep the request under about {budget} tokens."))); }
        }
        let mut body = json!({"model": model, "messages": messages, "stream": true, "stream_options": {"include_usage": true},
                              "tools": tools, "tool_choice": "auto"});
        if let Some(m) = req.max_tokens { body[if req.agent.provider_id == "openai" { "max_completion_tokens" } else { "max_tokens" }] = json!(m); }
        if effort { http::openai_effort(req, &mut body); }
        let mut h = headers.clone();
        if req.agent.provider_id == "openrouter" { body["usage"] = json!({"include": true}); h.insert("X-Title".into(), "Tensile Studio".into()); }
        let call = rec.api_start(&format!("POST /chat/completions (step {step})"), "POST", &url, Some(model));
        let mut st = OaStep::new(call, false);
        let res = stream_lines(post_json(&url, &body, &h), |_| { rec.first_byte(); rec.api_first_byte(call); }, |line| {
            let Some(data) = sse_data(line) else { return Ok(true) };
            rec.raw("sse", data);
            st.on_data(data, rec)
        }).await;
        match res {
            Ok(()) => {}
            Err(ExecError::Http { status, message }) => {
                rec.api_end(call, Some(status as i64), None, None, Some(&message));
                if effort && status == 400 && req.effort.is_some() && ["effort", "reasoning", "think"].iter().any(|w| message.to_lowercase().contains(w)) {
                    rec.event("note", "Effort not applied", Some(&format!("{model} didn't accept it: {message}")));
                    rec.set_env("effort", "model default");
                    effort = false;
                    step -= 1;
                    continue;
                }
                if step == 1 && is_tool_rejection(status, &message) { return Ok(false); }
                return Err(err(format!("{} {status}: {message}", req.agent.family)));
            }
            Err(e) => { rec.api_end(call, None, None, None, Some(&e.to_string())); return Err(e); }
        }
        st.flush(rec);
        let mut step_usage: Option<TokenUsage> = None;
        if let Some(u) = &st.usage {
            let tu = openai_usage(u);
            rec.set_usage(&UsagePatch::from_usage(&tu), true);
            if let Some(c) = j::f(u, "cost") { rec.add_cost(c, "provider"); }
            step_usage = Some(tu);
        }
        rec.api_end(call, Some(200), step_usage, st.finish.as_deref(), None);
        last_text = st.text.clone();
        let calls = st.tool_calls(step);
        if calls.is_empty() {
            // A model that used tools and then stopped without a word gets nudged once to finish or report.
            if st.text.trim().is_empty() && step > 1 && !nudged {
                nudged = true;
                messages.push(json!({"role": "user", "content": EMPTY_REPLY_NUDGE}));
                continue;
            }
            rec.set_stop_reason(st.finish.as_deref());
            break;
        }
        if !st.text.is_empty() { rec.append_text("\n\n"); }
        messages.push(json!({"role": "assistant", "content": if st.text.is_empty() { Value::Null } else { json!(st.text) },
            "tool_calls": calls.iter().map(|(id, name, args)| json!({"id": id, "type": "function", "function": {"name": name, "arguments": if args.is_empty() { "{}" } else { args.as_str() }}})).collect::<Vec<_>>()}));
        let mut images = vec![];
        for (id, name, args) in &calls {
            let out = run_tool(id, name, args, req, rec).await;
            messages.push(json!({"role": "tool", "tool_call_id": id, "content": out.text}));
            if let Some(img) = out.image { images.push((name.clone(), img)); }
        }
        if !images.is_empty() {
            // Tool messages carry text only in this API: show screenshots in a user message.
            let mut parts: Vec<Value> = images.iter().map(|(n, i)| json!({"type": "text", "text": format!("Screenshot from {n} ({}):", i.label)})).collect();
            parts.extend(images.iter().map(|(_, i)| json!({"type": "image_url", "image_url": {"url": format!("data:{};base64,{}", i.mime, super::b64(&i.data))}})));
            messages.push(json!({"role": "user", "content": parts}));
        }
        // What the user said meanwhile goes in with the tool results. (A note that arrives after the last tool call goes
        // out as the next message.)
        let notes = req.steer.as_ref().map(|s| s.take(rec)).unwrap_or_default();
        if !notes.is_empty() { messages.push(json!({"role": "user", "content": steer::for_model(&notes)})); }
    }
    if req.agent.kind == AgentKind::Local { rec.set_cost(0.0, "local"); }
    // The last step's text is the answer; when it wrote none, the steps stand in.
    let fin = last_text.trim();
    if !fin.is_empty() { rec.set_final_answer(fin) } else { rec.set_final_answer(&silent_summary(rec)) }
    set_generation_from_calls(rec);
    Ok(true)
}

// MARK: - Anthropic Messages SSE step

/// Parses one streamed Messages response, keeping every content block (thinking with its signature, text,
/// tool_use with its streamed JSON input) so the assistant turn can be sent back exactly.
pub struct AnStep {
    pub call: i64,
    /// Plain chat: usage goes straight to the recorder and tool_use blocks are recorded as tool calls.
    pub plain: bool,
    pub blocks: BTreeMap<i64, Value>,
    pub inputs: BTreeMap<i64, String>,
    pub stop: Option<String>,
    pub usage: TokenUsage,
    pub text: String,
}

impl AnStep {
    pub fn new(call: i64, plain: bool) -> Self {
        AnStep { call, plain, blocks: BTreeMap::new(), inputs: BTreeMap::new(), stop: None, usage: TokenUsage::default(), text: String::new() }
    }

    fn append(&mut self, i: i64, key: &str, s: &str) {
        if let Some(b) = self.blocks.get_mut(&i).and_then(|b| b.as_object_mut()) {
            let prev = b.get(key).and_then(|v| v.as_str()).unwrap_or("").to_string();
            b.insert(key.into(), json!(prev + s));
        }
    }

    pub fn on_data(&mut self, data: &str, rec: &RunRecorder) -> ExecResult<bool> {
        let Ok(ev) = serde_json::from_str::<Value>(data) else { return Ok(true) };
        match j::s(&ev, "type").unwrap_or("") {
            "message_start" => {
                let u = j::obj(j::obj(&ev, "message"), "usage");
                self.usage.input = j::i(u, "input_tokens").unwrap_or(0);
                self.usage.cache_read = j::i(u, "cache_read_input_tokens").unwrap_or(0);
                self.usage.cache_write = j::i(u, "cache_creation_input_tokens").unwrap_or(0);
                if self.plain {
                    rec.set_usage(&UsagePatch { input: j::i(u, "input_tokens"), output: j::i(u, "output_tokens"), reasoning: None,
                        cache_read: Some(self.usage.cache_read), cache_write: Some(self.usage.cache_write) }, false);
                }
            }
            "content_block_start" => {
                let i = j::i(&ev, "index").unwrap_or(0);
                let b = ev.get("content_block").cloned().unwrap_or(json!({}));
                let ty = j::s(&b, "type").unwrap_or("").to_string();
                if ty.contains("thinking") { rec.api_first_token(self.call); rec.mark_thinking(); }
                if ty == "tool_use" { self.inputs.insert(i, String::new()); }
                if self.plain && (ty == "tool_use" || ty == "server_tool_use") {
                    rec.tool_start_json(j::s(&b, "id").map(String::from).unwrap_or_else(super::short_uuid).as_str(), j::s(&b, "name").unwrap_or("tool"), "tool",
                                        b.get("input").unwrap_or(&Value::Null));
                }
                self.blocks.insert(i, b);
            }
            "content_block_delta" => {
                let i = j::i(&ev, "index").unwrap_or(0);
                let d = j::obj(&ev, "delta");
                rec.api_first_token(self.call);
                match j::s(d, "type").unwrap_or("") {
                    "thinking_delta" => { let t = j::s(d, "thinking").unwrap_or(""); self.append(i, "thinking", t); rec.append_thinking(t); }
                    "signature_delta" => { let s = j::s(d, "signature").unwrap_or(""); self.append(i, "signature", s); rec.mark_thinking(); }
                    "text_delta" => { let t = j::s(d, "text").unwrap_or(""); self.append(i, "text", t); self.text.push_str(t); rec.append_text(t); }
                    "input_json_delta" => { self.inputs.entry(i).or_default().push_str(j::s(d, "partial_json").unwrap_or("")); }
                    _ => {}
                }
            }
            "message_delta" => {
                if let Some(s) = j::s(j::obj(&ev, "delta"), "stop_reason") { self.stop = Some(s.into()); }
                let u = j::obj(&ev, "usage");
                if let Some(o) = j::i(u, "output_tokens") { self.usage.output = o; }
                if self.plain {
                    rec.set_usage(&UsagePatch { input: j::i(u, "input_tokens"), output: j::i(u, "output_tokens"), reasoning: None,
                        cache_read: j::i(u, "cache_read_input_tokens"), cache_write: j::i(u, "cache_creation_input_tokens") }, false);
                }
            }
            "error" => {
                let m = j::s(j::obj(&ev, "error"), "message").map(String::from).unwrap_or_else(|| data.to_string());
                return Err(err(format!("Anthropic stream error: {m}")));
            }
            _ => {}
        }
        Ok(true)
    }

    /// The assistant content exactly as streamed, and the tool uses (id, name, raw JSON input).
    pub fn assistant_content(&self, step: usize) -> (Vec<Value>, Vec<(String, String, String)>) {
        let mut content = vec![];
        let mut uses = vec![];
        for (i, b) in &self.blocks {
            let mut b = b.clone();
            match j::s(&b, "type").unwrap_or("") {
                "tool_use" => {
                    let raw = self.inputs.get(i).cloned().unwrap_or_default();
                    let input = if raw.trim().is_empty() { json!({}) } else { serde_json::from_str::<Value>(&raw).ok().filter(|v| v.is_object()).unwrap_or(json!({})) };
                    b["input"] = input;
                    uses.push((j::s(&b, "id").map(String::from).unwrap_or_else(|| format!("tool_{step}_{i}")), j::s(&b, "name").unwrap_or("").to_string(), raw));
                    content.push(b);
                }
                "text" => { if !j::s(&b, "text").unwrap_or("").is_empty() { content.push(b); } }
                "thinking" | "redacted_thinking" => content.push(b),
                _ => {}
            }
        }
        (content, uses)
    }
}

pub async fn anthropic(req: &RunRequest, rec: &RunRecorder, key: &str) -> ExecResult<()> {
    let base = req.agent.base_url.clone().unwrap_or_else(|| "https://api.anthropic.com".into()).trim_matches('/').to_string();
    let url = format!("{base}/v1/messages");
    let mut messages: Vec<Value> = req.history.iter().map(|t| json!({"role": t.role, "content": t.text})).collect();
    messages.push(json!({"role": "user", "content": http::anthropic_content(req)}));
    let mut tools: Vec<Value> = tools::for_run(req).into_iter()
        .map(|t| json!({"name": t.name, "description": t.description, "input_schema": t.parameters})).collect();
    // Prompt caching: the tools and the system prompt are the stable prefix of every step.
    if let Some(last) = tools.last_mut() { last["cache_control"] = json!({"type": "ephemeral"}); }
    let max_tokens = req.max_tokens.unwrap_or(16_000).max(8_000);
    let m = req.agent.model.to_lowercase();
    let mut thinking = m.contains("opus") || m.contains("sonnet");
    rec.set_command(&format!("POST {url}  model={}  tools={}", req.agent.model, tools.len()));
    rec.set_env("tools", "on");
    let headers: BTreeMap<String, String> = [("x-api-key".to_string(), key.to_string()), ("anthropic-version".to_string(), ANTHROPIC_VERSION.to_string())].into();
    let mut last_text: String;
    let (mut step, mut nudged) = (0usize, false);
    let budget = crate::compaction::loop_budget(&req.agent);
    loop {
        step += 1;
        if crate::compaction::approx_tokens(&messages, req.system.as_deref()) > budget {
            let n = crate::compaction::trim_tool_results_anthropic(&mut messages, crate::compaction::KEEP_RECENT);
            if n > 0 { rec.event("note", "Cleared old tool output", Some(&format!("{n} older tool results were replaced with a short note to keep the request under about {budget} tokens."))); }
        }
        let mut body = json!({"model": req.agent.model, "max_tokens": max_tokens, "stream": true, "messages": messages, "tools": tools});
        if let Some(s) = req.system.as_ref().filter(|s| !s.is_empty()) { body["system"] = json!([{"type": "text", "text": s, "cache_control": {"type": "ephemeral"}}]); }
        if let Some(e) = &req.effort { body["output_config"] = json!({"effort": e}); }
        if thinking { body["thinking"] = json!({"type": "enabled", "budget_tokens": 6_000.min(max_tokens / 2)}); }
        let call = rec.api_start(&format!("POST /v1/messages (step {step})"), "POST", &url, Some(&req.agent.model));
        let mut st = AnStep::new(call, false);
        let res = stream_lines(post_json(&url, &body, &headers), |resp| {
            rec.first_byte(); rec.api_first_byte(call);
            if let Some(rid) = resp.headers().get("request-id").and_then(|v| v.to_str().ok()) { rec.set_env("request id", rid); }
        }, |line| {
            let Some(data) = sse_data(line) else { return Ok(true) };
            rec.raw("sse", data);
            st.on_data(data, rec)
        }).await;
        match res {
            Ok(()) => {}
            Err(ExecError::Http { status, message }) => {
                rec.api_end(call, Some(status as i64), None, None, Some(&message));
                if thinking && status == 400 && message.to_lowercase().contains("thinking") { thinking = false; step -= 1; continue; }
                return Err(err(format!("Anthropic {status}: {message}")));
            }
            Err(e) => { rec.api_end(call, None, None, None, Some(&e.to_string())); return Err(e); }
        }
        let u = st.usage.clone();
        rec.set_usage(&UsagePatch { input: Some(u.input), output: Some(u.output), reasoning: None, cache_read: Some(u.cache_read), cache_write: Some(u.cache_write) }, true);
        rec.api_end(call, Some(200), Some(u), st.stop.as_deref(), None);
        last_text = st.text.clone();
        let (content, uses) = st.assistant_content(step);
        if st.stop.as_deref() != Some("tool_use") || uses.is_empty() {
            if st.text.trim().is_empty() && step > 1 && !nudged && st.stop.as_deref() != Some("max_tokens") {
                nudged = true;
                if !content.is_empty() { messages.push(json!({"role": "assistant", "content": content})); }
                messages.push(json!({"role": "user", "content": EMPTY_REPLY_NUDGE}));
                continue;
            }
            rec.set_stop_reason(st.stop.as_deref());
            break;
        }
        if !st.text.is_empty() { rec.append_text("\n\n"); }
        messages.push(json!({"role": "assistant", "content": content}));
        let mut results = vec![];
        for (id, name, input) in &uses {
            let out = run_tool(id, name, if input.trim().is_empty() { "{}" } else { input }, req, rec).await;
            let mut r = json!({"type": "tool_result", "tool_use_id": id, "is_error": out.is_error});
            r["content"] = match &out.image {
                Some(img) => json!([{"type": "text", "text": out.text}, {"type": "image", "source": {"type": "base64", "media_type": img.mime, "data": super::b64(&img.data)}}]),
                None => json!(out.text),
            };
            results.push(r);
        }
        // What the user said meanwhile goes in with the tool results (text after them, as the API asks).
        let notes = req.steer.as_ref().map(|s| s.take(rec)).unwrap_or_default();
        if !notes.is_empty() { results.push(json!({"type": "text", "text": steer::for_model(&notes)})); }
        messages.push(json!({"role": "user", "content": results}));
    }
    let fin = last_text.trim();
    if !fin.is_empty() { rec.set_final_answer(fin) } else { rec.set_final_answer(&silent_summary(rec)) }
    set_generation_from_calls(rec);
    Ok(())
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;
    use crate::model::*;
    use crate::recorder::RunRecorder;
    use tokio::io::{AsyncReadExt, AsyncWriteExt};

    pub(crate) fn recorder(agent: AgentDescriptor, ws: &str) -> RunRecorder {
        RunRecorder::new(Run::new(RunKind::Task, "t", "p", "p", None, agent, ws, None, None, PermissionMode::WorkspaceWrite))
    }
    fn lm_agent() -> AgentDescriptor {
        AgentDescriptor::new("lmstudio:q", "Q", "LM Studio", AgentKind::Local, Backend::OpenAiCompatible, "qwen/qwen3.5-9b", "lmstudio")
    }

    /// Feeds a recorded SSE body through the same line splitter the network path uses, in odd-sized chunks.
    fn feed(body: &str, chunk: usize, mut f: impl FnMut(&str) -> ExecResult<bool>) {
        let mut sp = http::LineSplitter::default();
        for c in body.as_bytes().chunks(chunk) {
            if !sp.push(c, |line| match sse_data(line) { Some(d) => f(d), None => Ok(true) }).unwrap() { return; }
        }
        sp.finish(|line| match sse_data(line) { Some(d) => f(d), None => Ok(true) }).unwrap();
    }

    #[test]
    fn openai_sse_tool_call_step_from_lm_studio_recording() {
        let body = include_str!("testdata/openai_step1.sse");
        for chunk in [1, 7, 64, 4096] {
            let rec = recorder(lm_agent(), "/w");
            let call = rec.api_start("s", "POST", "u", None);
            let mut st = OaStep::new(call, false);
            let mut done = false;
            feed(body, chunk, |d| { let r = st.on_data(d, &rec); if matches!(r, Ok(false)) { done = true; } r });
            st.flush(&rec);
            assert!(done, "[DONE] seen");
            let run = rec.snapshot();
            assert!(run.thinking.starts_with("The user wants all code deleted"), "{}", run.thinking);
            assert!(st.text.contains("I'll help you delete all the code"));
            assert_eq!(st.finish.as_deref(), Some("tool_calls"));
            let calls = st.tool_calls(1);
            assert_eq!(calls.len(), 1);
            assert_eq!(calls[0].1, "terminal");
            let args: Value = serde_json::from_str(&calls[0].2).unwrap();
            assert!(args["command"].as_str().unwrap().starts_with("find . -type f -name \"*.js\""));
            let u = openai_usage(st.usage.as_ref().unwrap());
            assert_eq!((u.input, u.output, u.reasoning), (7059, 191, 30));
        }
    }

    #[test]
    fn openai_sse_final_answer_and_errors() {
        let rec = recorder(lm_agent(), "/w");
        let mut st = OaStep::new(rec.api_start("s", "POST", "u", None), false);
        feed(include_str!("testdata/openai_step4.sse"), 13, |d| st.on_data(d, &rec));
        st.flush(&rec);
        assert!(st.text.contains("There's no actual code to delete in the Yogi Brass project."));
        assert!(st.tool_calls(4).is_empty());
        assert_eq!(st.finish.as_deref(), Some("stop"));
        // Inline <think> tags split across chunks go to thinking.
        let mut st = OaStep::new(1, false);
        for c in ["<thi", "nk>hidden</th", "ink>shown"] { st.on_data(&json!({"choices": [{"delta": {"content": c}}]}).to_string(), &rec).unwrap(); }
        st.flush(&rec);
        assert_eq!(st.text, "shown");
        let e = st.on_data(r#"{"error":{"message":"context length exceeded"}}"#, &rec).unwrap_err();
        assert_eq!(e.to_string(), "context length exceeded");
    }

    /// Anthropic Messages stream in the documented format (event + data lines): thinking with signature, text,
    /// then a tool_use whose JSON input arrives in pieces.
    pub(crate) const ANTHROPIC_TOOL_STREAM: &str = concat!(
        "event: message_start\n",
        "data: {\"type\":\"message_start\",\"message\":{\"id\":\"msg_1\",\"type\":\"message\",\"role\":\"assistant\",\"model\":\"claude-sonnet-5-5\",\"content\":[],\"stop_reason\":null,\"usage\":{\"input_tokens\":12,\"cache_creation_input_tokens\":2048,\"cache_read_input_tokens\":0,\"output_tokens\":1}}}\n\n",
        "event: content_block_start\n",
        "data: {\"type\":\"content_block_start\",\"index\":0,\"content_block\":{\"type\":\"thinking\",\"thinking\":\"\",\"signature\":\"\"}}\n\n",
        "event: content_block_delta\n",
        "data: {\"type\":\"content_block_delta\",\"index\":0,\"delta\":{\"type\":\"thinking_delta\",\"thinking\":\"I should create \"}}\n\n",
        "event: content_block_delta\n",
        "data: {\"type\":\"content_block_delta\",\"index\":0,\"delta\":{\"type\":\"thinking_delta\",\"thinking\":\"the file.\"}}\n\n",
        "event: content_block_delta\n",
        "data: {\"type\":\"content_block_delta\",\"index\":0,\"delta\":{\"type\":\"signature_delta\",\"signature\":\"EqQBCgIYAhIM\"}}\n\n",
        "event: content_block_stop\n",
        "data: {\"type\":\"content_block_stop\",\"index\":0}\n\n",
        "event: content_block_start\n",
        "data: {\"type\":\"content_block_start\",\"index\":1,\"content_block\":{\"type\":\"text\",\"text\":\"\"}}\n\n",
        "event: ping\n",
        "data: {\"type\":\"ping\"}\n\n",
        "event: content_block_delta\n",
        "data: {\"type\":\"content_block_delta\",\"index\":1,\"delta\":{\"type\":\"text_delta\",\"text\":\"Creating hello.txt\"}}\n\n",
        "event: content_block_stop\n",
        "data: {\"type\":\"content_block_stop\",\"index\":1}\n\n",
        "event: content_block_start\n",
        "data: {\"type\":\"content_block_start\",\"index\":2,\"content_block\":{\"type\":\"tool_use\",\"id\":\"toolu_01\",\"name\":\"write_file\",\"input\":{}}}\n\n",
        "event: content_block_delta\n",
        "data: {\"type\":\"content_block_delta\",\"index\":2,\"delta\":{\"type\":\"input_json_delta\",\"partial_json\":\"{\\\"path\\\": \\\"hel\"}}\n\n",
        "event: content_block_delta\n",
        "data: {\"type\":\"content_block_delta\",\"index\":2,\"delta\":{\"type\":\"input_json_delta\",\"partial_json\":\"lo.txt\\\", \\\"content\\\": \\\"hi\\\\n\\\"}\"}}\n\n",
        "event: content_block_stop\n",
        "data: {\"type\":\"content_block_stop\",\"index\":2}\n\n",
        "event: message_delta\n",
        "data: {\"type\":\"message_delta\",\"delta\":{\"stop_reason\":\"tool_use\",\"stop_sequence\":null},\"usage\":{\"output_tokens\":87}}\n\n",
        "event: message_stop\n",
        "data: {\"type\":\"message_stop\"}\n\n",
    );
    pub(crate) const ANTHROPIC_FINAL_STREAM: &str = concat!(
        "event: message_start\n",
        "data: {\"type\":\"message_start\",\"message\":{\"id\":\"msg_2\",\"usage\":{\"input_tokens\":30,\"cache_read_input_tokens\":2048,\"output_tokens\":1}}}\n\n",
        "event: content_block_start\n",
        "data: {\"type\":\"content_block_start\",\"index\":0,\"content_block\":{\"type\":\"text\",\"text\":\"\"}}\n\n",
        "event: content_block_delta\n",
        "data: {\"type\":\"content_block_delta\",\"index\":0,\"delta\":{\"type\":\"text_delta\",\"text\":\"Done: hello.txt created.\"}}\n\n",
        "event: message_delta\n",
        "data: {\"type\":\"message_delta\",\"delta\":{\"stop_reason\":\"end_turn\"},\"usage\":{\"output_tokens\":9}}\n\n",
        "event: message_stop\n",
        "data: {\"type\":\"message_stop\"}\n\n",
    );

    #[test]
    fn anthropic_sse_thinking_text_and_tool_use() {
        for chunk in [1, 5, 300] {
            let rec = recorder(lm_agent(), "/w");
            let mut st = AnStep::new(rec.api_start("s", "POST", "u", None), false);
            feed(ANTHROPIC_TOOL_STREAM, chunk, |d| st.on_data(d, &rec));
            assert_eq!(st.stop.as_deref(), Some("tool_use"));
            assert_eq!((st.usage.input, st.usage.cache_write, st.usage.output), (12, 2048, 87));
            assert_eq!(st.text, "Creating hello.txt");
            let run = rec.snapshot();
            assert_eq!(run.thinking, "I should create the file.");
            let (content, uses) = st.assistant_content(1);
            assert_eq!(content.len(), 3);
            assert_eq!(content[0]["signature"], "EqQBCgIYAhIM", "thinking keeps its signature");
            assert_eq!(content[2]["input"], json!({"path": "hello.txt", "content": "hi\n"}));
            assert_eq!(uses, vec![("toolu_01".to_string(), "write_file".to_string(), "{\"path\": \"hello.txt\", \"content\": \"hi\\n\"}".to_string())]);
        }
        let rec = recorder(lm_agent(), "/w");
        let mut st = AnStep::new(1, false);
        let e = st.on_data(r#"{"type":"error","error":{"type":"overloaded_error","message":"Overloaded"}}"#, &rec).unwrap_err();
        assert_eq!(e.to_string(), "Anthropic stream error: Overloaded");
    }

    // MARK: - full loops against a local mock server

    /// Serves canned responses in order (status, content-type, body) and records the request bodies.
    pub(crate) async fn mock_server(responses: Vec<(u16, &'static str, String)>) -> (String, std::sync::Arc<parking_lot::Mutex<Vec<Value>>>) {
        let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
        let addr = listener.local_addr().unwrap();
        let bodies = std::sync::Arc::new(parking_lot::Mutex::new(vec![]));
        let b2 = bodies.clone();
        tokio::spawn(async move {
            for (status, ctype, body) in responses {
                let Ok((mut sock, _)) = listener.accept().await else { return };
                let mut buf = vec![];
                let mut tmp = [0u8; 65536];
                let (head_end, len) = loop {
                    let n = sock.read(&mut tmp).await.unwrap();
                    if n == 0 { return; }
                    buf.extend_from_slice(&tmp[..n]);
                    if let Some(p) = buf.windows(4).position(|w| w == b"\r\n\r\n") {
                        let head = String::from_utf8_lossy(&buf[..p]).to_lowercase();
                        let len = head.lines().find_map(|l| l.strip_prefix("content-length:").map(|v| v.trim().parse::<usize>().unwrap())).unwrap_or(0);
                        break (p + 4, len);
                    }
                };
                while buf.len() < head_end + len { let n = sock.read(&mut tmp).await.unwrap(); if n == 0 { break; } buf.extend_from_slice(&tmp[..n]); }
                b2.lock().push(serde_json::from_slice(&buf[head_end..head_end + len]).unwrap_or(Value::Null));
                let resp = format!("HTTP/1.1 {status} X\r\ncontent-type: {ctype}\r\ncontent-length: {}\r\nconnection: close\r\n\r\n{body}", body.len());
                // Write in small pieces so the client parses a genuinely incremental stream.
                for c in resp.as_bytes().chunks(37) { sock.write_all(c).await.unwrap(); sock.flush().await.unwrap(); }
            }
        });
        (format!("http://{addr}"), bodies)
    }

    fn sse(events: &[Value]) -> String { events.iter().map(|e| format!("data: {e}\n\n")).collect::<String>() + "data: [DONE]\n\n" }

    #[tokio::test]
    async fn openai_loop_runs_tools_nudges_and_finishes() {
        let ws = tempfile::tempdir().unwrap();
        let step1 = sse(&[
            json!({"choices": [{"delta": {"content": "Writing."}}]}),
            json!({"choices": [{"delta": {"tool_calls": [{"index": 0, "id": "c1", "function": {"name": "write_file", "arguments": "{\"path\":\"a.txt\","}}]}}]}),
            json!({"choices": [{"delta": {"tool_calls": [{"index": 0, "function": {"arguments": "\"content\":\"hi\"}"}}]}, "finish_reason": "tool_calls"}]}),
            json!({"choices": [], "usage": {"prompt_tokens": 100, "completion_tokens": 10, "prompt_tokens_details": {"cached_tokens": 40}}}),
        ]);
        let empty = sse(&[json!({"choices": [{"delta": {}, "finish_reason": "stop"}]})]);
        let fin = sse(&[json!({"choices": [{"delta": {"content": "Created a.txt."}, "finish_reason": "stop"}]}),
                        json!({"choices": [], "usage": {"prompt_tokens": 120, "completion_tokens": 5}})]);
        let (base, bodies) = mock_server(vec![(200, "text/event-stream", step1), (200, "text/event-stream", empty), (200, "text/event-stream", fin)]).await;
        let mut agent = lm_agent();
        agent.provider_id = "custom".into();
        let rec = recorder(agent.clone(), &ws.path().to_string_lossy());
        let req = RunRequest::new(agent, "make a.txt".into(), Some("sys".into()), ws.path().to_path_buf(), PermissionMode::WorkspaceWrite);
        assert!(openai(&req, &rec, &format!("{base}/v1"), "m", BTreeMap::new()).await.unwrap());
        assert_eq!(std::fs::read_to_string(ws.path().join("a.txt")).unwrap(), "hi");
        let run = rec.snapshot();
        assert_eq!(run.final_answer.as_deref(), Some("Created a.txt."));
        assert_eq!(run.api_calls.len(), 3);
        assert_eq!(run.tool_calls.len(), 1);
        assert_eq!((run.usage.input, run.usage.cache_read, run.usage.output), (180, 40, 15));
        assert_eq!(run.files[0].path, "a.txt");
        let b = bodies.lock();
        assert_eq!(b[0]["tools"].as_array().unwrap().len(), tools::available(PermissionMode::WorkspaceWrite, &Default::default()).len());
        let msgs = b[1]["messages"].as_array().unwrap();
        assert_eq!(msgs[2]["tool_calls"][0]["function"]["name"], "write_file");
        assert_eq!(msgs[3]["role"], "tool");
        assert_eq!(b[2]["messages"].as_array().unwrap().last().unwrap()["content"], EMPTY_REPLY_NUDGE);
    }

    /// Runs have no step cap: 120 tool steps (the old cap was 90) and the model's own finish ends the run.
    #[tokio::test]
    async fn openai_loop_has_no_step_limit() {
        let ws = tempfile::tempdir().unwrap();
        std::fs::write(ws.path().join("n.txt"), "1").unwrap();
        let tool_step = |i: usize| sse(&[json!({"choices": [{"delta": {"tool_calls": [{"index": 0, "id": format!("c{i}"), "function": {"name": "read_file", "arguments": "{\"path\":\"n.txt\"}"}}]}, "finish_reason": "tool_calls"}]})]);
        let mut responses: Vec<(u16, &'static str, String)> = (0..120).map(|i| (200, "text/event-stream", tool_step(i))).collect();
        responses.push((200, "text/event-stream", sse(&[json!({"choices": [{"delta": {"content": "All done."}, "finish_reason": "stop"}]})])));
        let (base, _) = mock_server(responses).await;
        let mut agent = lm_agent();
        agent.provider_id = "custom".into();
        let rec = recorder(agent.clone(), &ws.path().to_string_lossy());
        let req = RunRequest::new(agent, "count".into(), None, ws.path().to_path_buf(), PermissionMode::ReadOnly);
        assert_eq!(req.timeout_secs, 0.0, "no wall-clock cap by default");
        assert!(openai(&req, &rec, &format!("{base}/v1"), "m", BTreeMap::new()).await.unwrap());
        let run = rec.snapshot();
        assert_eq!(run.api_calls.len(), 121);
        assert_eq!(run.tool_calls.len(), 120);
        assert_eq!(run.final_answer.as_deref(), Some("All done."));
    }

    /// A note left while tools run goes in with their results; one left after the last tool call is handed back.
    #[tokio::test]
    async fn notes_reach_the_model_between_tool_calls() {
        let ws = tempfile::tempdir().unwrap();
        let (base, bodies) = mock_server(vec![(200, "text/event-stream", ANTHROPIC_TOOL_STREAM.into()), (200, "text/event-stream", ANTHROPIC_FINAL_STREAM.into())]).await;
        let mut agent = AgentDescriptor::new("anthropic:s", "S", "Anthropic", AgentKind::Cloud, Backend::Anthropic, "claude-sonnet-5-5", "anthropic");
        agent.base_url = Some(base);
        let rec = recorder(agent.clone(), &ws.path().to_string_lossy());
        let mut req = RunRequest::new(agent, "make hello".into(), None, ws.path().to_path_buf(), PermissionMode::WorkspaceWrite);
        let steer = steer::Steer::new();
        steer.send("in French, please");
        req.steer = Some(steer.clone());
        anthropic(&req, &rec, "sk-ant-test-key-123").await.unwrap();
        let b = bodies.lock();
        let last = b[1]["messages"].as_array().unwrap().last().unwrap()["content"].as_array().unwrap().clone();
        assert_eq!(last[0]["type"], "tool_result");
        assert!(last.last().unwrap()["text"].as_str().unwrap().ends_with("in French, please"));
        assert!(rec.snapshot().events.iter().any(|e| e.kind == steer::EVENT && e.body.as_deref() == Some("in French, please")));
        assert!(steer.finish().is_empty());

        // The OpenAI-style loop: this answer uses no tools, so the note is still waiting when it ends.
        let answer = sse(&[json!({"choices": [{"delta": {"content": "Hi."}, "finish_reason": "stop"}]})]);
        let (base, _) = mock_server(vec![(200, "text/event-stream", answer)]).await;
        let mut req = RunRequest::new(lm_agent(), "hi".into(), None, "/tmp".into(), PermissionMode::ReadOnly);
        let steer = steer::Steer::new();
        steer.send("and hello");
        req.steer = Some(steer.clone());
        assert!(openai(&req, &recorder(lm_agent(), "/w"), &base, "m", BTreeMap::new()).await.unwrap());
        assert_eq!(steer.finish(), ["and hello"]);
    }

    #[tokio::test]
    async fn a_refused_effort_is_dropped_and_the_run_goes_on() {
        let answer = sse(&[json!({"choices": [{"delta": {"content": "Hi."}, "finish_reason": "stop"}]})]);
        let (base, bodies) = mock_server(vec![(400, "application/json", r#"{"error":{"message":"Unsupported value: reasoning_effort"}}"#.into()), (200, "text/event-stream", answer)]).await;
        let rec = recorder(lm_agent(), "/w");
        let mut req = RunRequest::new(lm_agent(), "hi".into(), None, "/tmp".into(), PermissionMode::ReadOnly);
        req.effort = Some("xhigh".into());
        assert!(openai(&req, &rec, &base, "m", BTreeMap::new()).await.unwrap());
        assert_eq!(bodies.lock()[0]["reasoning_effort"], "xhigh");
        assert!(bodies.lock()[1].get("reasoning_effort").is_none());
        let run = rec.snapshot();
        assert_eq!((run.final_answer.as_deref(), run.environment["effort"].as_str()), (Some("Hi."), "model default"));
    }

    #[tokio::test]
    async fn openai_loop_reports_tool_rejection_for_fallback() {
        let (base, _) = mock_server(vec![(400, "application/json", r#"{"error":{"message":"This model does not support tools"}}"#.into())]).await;
        let rec = recorder(lm_agent(), "/w");
        let req = RunRequest::new(lm_agent(), "hi".into(), None, "/tmp".into(), PermissionMode::WorkspaceWrite);
        assert!(!openai(&req, &rec, &base, "m", BTreeMap::new()).await.unwrap());
        assert_eq!(rec.snapshot().api_calls[0].status, Some(400));
    }

    #[tokio::test]
    async fn anthropic_loop_with_tool_use_and_caching() {
        let ws = tempfile::tempdir().unwrap();
        let (base, bodies) = mock_server(vec![(200, "text/event-stream", ANTHROPIC_TOOL_STREAM.into()), (200, "text/event-stream", ANTHROPIC_FINAL_STREAM.into())]).await;
        let mut agent = AgentDescriptor::new("anthropic:s", "S", "Anthropic", AgentKind::Cloud, Backend::Anthropic, "claude-sonnet-5-5", "anthropic");
        agent.base_url = Some(base);
        let rec = recorder(agent.clone(), &ws.path().to_string_lossy());
        let mut req = RunRequest::new(agent, "make hello".into(), Some("sys".into()), ws.path().to_path_buf(), PermissionMode::WorkspaceWrite);
        req.effort = Some("max".into());
        anthropic(&req, &rec, "sk-ant-test-key-123").await.unwrap();
        assert_eq!(std::fs::read_to_string(ws.path().join("hello.txt")).unwrap(), "hi\n");
        let run = rec.snapshot();
        assert_eq!(run.final_answer.as_deref(), Some("Done: hello.txt created."));
        assert_eq!((run.usage.input, run.usage.output, run.usage.cache_read, run.usage.cache_write), (42, 96, 2048, 2048));
        let b = bodies.lock();
        assert_eq!(b[0]["thinking"]["type"], "enabled");
        assert_eq!(b[0]["output_config"]["effort"], "max");
        assert_eq!(b[0]["system"][0]["cache_control"]["type"], "ephemeral");
        assert_eq!(b[0]["tools"].as_array().unwrap().last().unwrap()["cache_control"]["type"], "ephemeral");
        let msgs = b[1]["messages"].as_array().unwrap();
        assert_eq!(msgs[1]["content"][0]["type"], "thinking");
        assert_eq!(msgs[1]["content"][0]["signature"], "EqQBCgIYAhIM");
        assert_eq!(msgs[2]["content"][0]["type"], "tool_result");
        assert_eq!(msgs[2]["content"][0]["tool_use_id"], "toolu_01");
    }

    /// Real end-to-end run against LM Studio on this Mac: `cargo test -p tensile-core lm_studio_live -- --ignored --nocapture`.
    #[tokio::test]
    #[ignore]
    async fn lm_studio_live_tool_loop() {
        let model = std::env::var("LMS_MODEL").unwrap_or_else(|_| "qwen/qwen3.5-9b".into());
        let ws = tempfile::tempdir().unwrap();
        std::fs::write(ws.path().join("notes.txt"), "The secret number is 4217.\n").unwrap();
        let mut agent = AgentDescriptor::new(&format!("lmstudio:{model}"), &model, "LM Studio", AgentKind::Local, Backend::OpenAiCompatible, &model, "lmstudio");
        agent.base_url = Some("http://127.0.0.1:1234/v1".into());
        let rec = recorder(agent.clone(), &ws.path().to_string_lossy());
        let req = RunRequest::new(agent, "Read notes.txt with read_file, then create answer.txt containing only the secret number using write_file. Reply with one short sentence.".into(),
                                  Some("You are a coding agent. Use the tools.".into()), ws.path().to_path_buf(), PermissionMode::WorkspaceWrite);
        let t = std::time::Instant::now();
        super::super::execute(req, rec.clone()).await;
        let run = rec.snapshot();
        println!("status={:?} error={:?} secs={:.1}", run.status, run.error, t.elapsed().as_secs_f64());
        println!("first token ms={:?} tps={:?}", run.first_token_ms, run.tokens_per_second());
        for c in &run.api_calls { println!("call {} {} status={:?} stop={:?} usage={:?}", c.id, c.label, c.status, c.stop_reason, c.usage.as_ref().map(|u| (u.input, u.output))); }
        for c in &run.tool_calls { println!("tool {} err={} in={} out={}", c.name, c.is_error, tool_summary(&c.input), c.output.as_deref().unwrap_or("").chars().take(120).collect::<String>()); }
        println!("final={:?}", run.final_answer);
        println!("answer.txt={:?}", std::fs::read_to_string(ws.path().join("answer.txt")).ok());
        assert_eq!(run.status, RunStatus::Succeeded);
    }
}
